//! Machine à états des dossiers : Idle → Active → PendingClose → Closing → Idle.
//!
//! Mode App principale (#17). Le mode Groupe arrive avec #21 : ses dossiers restent inactifs.

use std::collections::HashSet;

use super::{
    CLOSING_TIMEOUT_MS, Command, Engine, FolderPhase, Millis, Origin, ProcessInfo, ProcessKey,
};
use crate::model::{AppId, ClosePolicy, CloseScope, Folder, FolderId, Mode};

/// Phase d'un dossier non inactif (un dossier inactif est absent de la table).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Phase {
    Active,
    PendingClose {
        until: Millis,
    },
    Closing {
        remaining: HashSet<ProcessKey>,
        until: Millis,
    },
}

impl Phase {
    pub fn deadline(&self) -> Option<Millis> {
        match self {
            Self::Active => None,
            Self::PendingClose { until } | Self::Closing { until, .. } => Some(*until),
        }
    }

    pub fn visible(&self) -> FolderPhase {
        match self {
            Self::Active => FolderPhase::Active,
            Self::PendingClose { .. } => FolderPhase::PendingClose,
            Self::Closing { .. } => FolderPhase::Closing,
        }
    }

    /// Le dossier requiert encore ses apps (comptage de références entre dossiers).
    fn holds_apps(&self) -> bool {
        matches!(self, Self::Active | Self::PendingClose { .. })
    }
}

/// Dossiers pris en charge par le moteur : activés, en mode App principale.
fn handled(folder: &Folder) -> Option<&AppId> {
    match (folder.enabled, folder.mode, &folder.main_app) {
        (true, Mode::Main, Some(main)) => Some(main),
        _ => None,
    }
}

impl Engine {
    /// Mode App principale : l'origine de la principale est indifférente (`docs/spec.md` §4.1).
    pub(super) fn on_app_started(&mut self, app: &AppId, now: Millis, out: &mut Vec<Command>) {
        for id in self.folders_with_main(app) {
            match self.phases.get(&id) {
                None => self.activate(&id, true, now, out),
                Some(Phase::PendingClose { .. }) => {
                    // Réouverture pendant le délai : on annule la fermeture, sans rien relancer.
                    self.phases.insert(id, Phase::Active);
                }
                Some(Phase::Active | Phase::Closing { .. }) => {}
            }
        }
    }

    pub(super) fn on_app_exited(&mut self, app: &AppId, now: Millis) {
        if self.instances.is_running(app) {
            return; // multicompte : une autre instance tourne encore
        }
        for id in self.folders_with_main(app) {
            if self.phases.get(&id) != Some(&Phase::Active) {
                continue;
            }
            let Some(folder) = self.folder(&id) else {
                continue;
            };
            if folder.effective_close_policy() == ClosePolicy::Never {
                self.phases.remove(&id);
            } else {
                let until =
                    now + Millis::from(folder.effective_close_delay_ms(&self.config.settings));
                self.phases.insert(id, Phase::PendingClose { until });
            }
        }
        self.cancel_unwanted_launches();
    }

    /// Une app fermée par le dossier vient de se terminer : sa sortie ne déclenche rien d'autre.
    pub(super) fn closing_progress(&mut self, key: ProcessKey) {
        self.phases.retain(|_, phase| match phase {
            Phase::Closing { remaining, .. } => {
                remaining.remove(&key);
                !remaining.is_empty()
            }
            _ => true,
        });
    }

    pub(super) fn on_folder_deadline(
        &mut self,
        id: &FolderId,
        now: Millis,
        out: &mut Vec<Command>,
    ) {
        match self.phases.get(id) {
            Some(Phase::PendingClose { .. }) => self.begin_close(id, now, out),
            // Une app refuse de se fermer : on n'insiste pas, le dossier redevient inactif.
            Some(Phase::Closing { .. }) => {
                self.phases.remove(id);
            }
            _ => {}
        }
    }

    /// Recalcule les phases depuis les processus connus, sans fermer quoi que ce soit
    /// (réconciliation, reprise, changement de configuration). Lance les éléments manquants
    /// seulement si `launch`.
    pub(super) fn sync_phases(&mut self, launch: bool, now: Millis, out: &mut Vec<Command>) {
        let handled: Vec<(FolderId, AppId)> = self
            .config
            .folders
            .iter()
            .filter_map(|f| handled(f).map(|main| (f.id.clone(), main.clone())))
            .collect();
        self.phases
            .retain(|id, _| handled.iter().any(|(h, _)| h == id));
        for (id, main) in handled {
            let running = self.instances.is_running(&main);
            match (self.phases.get(&id), running) {
                (None, true) => self.activate(&id, launch, now, out),
                (Some(Phase::PendingClose { .. }), true) => {
                    self.phases.insert(id, Phase::Active);
                }
                (Some(Phase::Active | Phase::PendingClose { .. }), false) => {
                    self.phases.remove(&id);
                }
                (Some(Phase::Closing { .. }), _) => self.prune_closing(&id),
                (Some(Phase::Active), true) | (None, false) => {}
            }
        }
        self.cancel_unwanted_launches();
    }

    fn activate(&mut self, id: &FolderId, launch: bool, now: Millis, out: &mut Vec<Command>) {
        self.phases.insert(id.clone(), Phase::Active);
        if !launch {
            return;
        }
        let Some(folder) = self.folder(id) else {
            return;
        };
        let main = folder.main_app.clone();
        let items: Vec<AppId> = folder.items.clone();
        for item in items.iter().filter(|i| Some(*i) != main.as_ref()) {
            if self.instances.is_running(item) {
                continue; // jamais de doublon
            }
            let delay = self
                .config
                .app(item)
                .map_or(0, |a| Millis::from(a.launch_delay_ms));
            self.launches.request(item, now + delay, now, out);
        }
    }

    fn begin_close(&mut self, id: &FolderId, now: Millis, out: &mut Vec<Command>) {
        // Le dossier ne requiert plus ses apps : il ne doit pas se protéger lui-même.
        self.phases.remove(id);
        let targets = self.close_targets(id);
        if !targets.is_empty() {
            let remaining = targets.iter().map(|c| c.0.key).collect();
            let until = now + CLOSING_TIMEOUT_MS;
            self.phases
                .insert(id.clone(), Phase::Closing { remaining, until });
            out.extend(
                targets
                    .into_iter()
                    .map(|(process, app, force)| Command::Close {
                        process,
                        app,
                        force,
                    }),
            );
        }
        self.cancel_unwanted_launches();
    }

    fn close_targets(&self, id: &FolderId) -> Vec<(ProcessInfo, AppId, bool)> {
        let Some(folder) = self.folder(id) else {
            return Vec::new();
        };
        let scope = folder.effective_close_scope();
        let main = folder.main_app.as_ref();
        let mut seen = HashSet::new();
        let mut targets = Vec::new();
        for item in folder.items.iter().filter(|i| Some(*i) != main) {
            if self.required_elsewhere(item, id) {
                continue;
            }
            let force_kill = self.config.app(item).is_some_and(|a| a.force_kill);
            for (key, instance) in self.instances.of(item) {
                let allowed = scope == CloseScope::All || instance.origin == Origin::AppLinker;
                let is_main = main.is_some_and(|m| instance.apps.contains(m));
                if allowed && !is_main && seen.insert(key) {
                    let process = ProcessInfo {
                        key,
                        image: instance.image.clone(),
                    };
                    // Une app ouverte par l'utilisateur n'est jamais tuée.
                    let force = force_kill && instance.origin == Origin::AppLinker;
                    targets.push((process, item.clone(), force));
                }
            }
        }
        targets.sort_by_key(|t| t.0.key);
        targets
    }

    fn required_elsewhere(&self, app: &AppId, except: &FolderId) -> bool {
        self.phases.iter().any(|(id, phase)| {
            id != except
                && phase.holds_apps()
                && self.folder(id).is_some_and(|f| f.items.contains(app))
        })
    }

    fn prune_closing(&mut self, id: &FolderId) {
        let alive: HashSet<ProcessKey> = self.instances.keys().collect();
        if let Some(Phase::Closing { remaining, .. }) = self.phases.get_mut(id) {
            remaining.retain(|k| alive.contains(k));
            if remaining.is_empty() {
                self.phases.remove(id);
            }
        }
    }

    fn cancel_unwanted_launches(&mut self) {
        let wanted: HashSet<AppId> = self
            .phases
            .iter()
            .filter(|(_, p)| matches!(p, Phase::Active))
            .filter_map(|(id, _)| self.folder(id))
            .flat_map(|f| f.items.iter().cloned())
            .collect();
        self.launches.cancel_unless(|app| wanted.contains(app));
    }

    fn folders_with_main(&self, app: &AppId) -> Vec<FolderId> {
        self.config
            .folders
            .iter()
            .filter(|f| handled(f) == Some(app))
            .map(|f| f.id.clone())
            .collect()
    }

    fn folder(&self, id: &FolderId) -> Option<&Folder> {
        self.config.folders.iter().find(|f| &f.id == id)
    }
}
