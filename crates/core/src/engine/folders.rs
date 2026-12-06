//! Machine à états des dossiers : Idle → Active → PendingClose → Closing → Idle.
//!
//! Mode App principale (#17) et mode Groupe (#21) : seuls changent le déclencheur et la
//! condition de fermeture ; activation, anti-rebond et fermeture sont communs.

use std::collections::HashSet;

use super::{
    CLOSING_TIMEOUT_MS, Command, Engine, FolderPhase, Millis, Origin, ProcessInfo, ProcessKey,
};
use crate::model::{AppId, ClosePolicy, CloseScope, Folder, FolderId, LinksWindow, Mode};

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
        /// L'utilisateur a rouvert le dossier pendant la fermeture : il redevient actif à la fin
        /// de celle-ci si son déclencheur tourne encore (audit #128).
        reopened: bool,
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

/// Dossiers pris en charge par le moteur : activés et bien formés.
pub(super) fn handled(folder: &Folder) -> bool {
    folder.enabled && (folder.mode == Mode::Group || folder.main_app.is_some())
}

/// `app` déclenche-t-il `folder` ? Mode App principale : la principale ; mode Groupe :
/// n'importe quel élément.
fn is_trigger_app(folder: &Folder, app: &AppId) -> bool {
    match folder.mode {
        Mode::Main => folder.main_app.as_ref() == Some(app),
        Mode::Group => folder.items.contains(app),
    }
}

impl Engine {
    pub(super) fn on_app_started(
        &mut self,
        app: &AppId,
        origin: Origin,
        now: Millis,
        out: &mut Vec<Command>,
    ) {
        for id in self.folders_triggered_by(app, origin) {
            let wanted = self.claim_request(&id, app) || self.opens_by_itself(&id);
            match self.phases.get(&id) {
                None if wanted => self.activate_for_user(&id, now, out),
                Some(Phase::PendingClose { .. }) => {
                    // Réouverture pendant le délai : on annule la fermeture, sans rien relancer.
                    self.phases.insert(id, Phase::Active);
                }
                Some(Phase::Closing { .. }) if wanted => self.mark_reopened(&id),
                _ => {}
            }
        }
    }

    pub(super) fn mark_reopened(&mut self, id: &FolderId) {
        if let Some(Phase::Closing { reopened, .. }) = self.phases.get_mut(id) {
            *reopened = true;
        }
    }

    /// Fin de la fermeture : inactif, sauf s'il a été rouvert entre-temps et que son
    /// déclencheur tourne : il est alors réactivé et complète ce qui manque.
    fn end_closing(&mut self, id: &FolderId, now: Millis, out: &mut Vec<Command>) {
        let Some(Phase::Closing { reopened, .. }) = self.phases.remove(id) else {
            return;
        };
        if reopened
            && self
                .folder(id)
                .is_some_and(|f| handled(f) && self.has_trigger(f))
        {
            self.activate_for_user(id, now, out);
        }
    }

    /// Une instance de `app` s'est terminée : chaque dossier actif qui la contient
    /// évalue sa condition de fermeture (`closePolicy`).
    pub(super) fn on_app_exited(&mut self, app: &AppId, now: Millis) {
        // Multicompte : l'app n'est « fermée » qu'avec sa dernière instance.
        let gone = !self.instances.is_running(app);
        let active: Vec<FolderId> = self
            .phases
            .iter()
            .filter(|(_, p)| **p == Phase::Active)
            .map(|(id, _)| id.clone())
            .collect();
        for id in active {
            let Some(folder) = self.folder(&id).filter(|f| f.items.contains(app)) else {
                continue;
            };
            let policy = folder.effective_close_policy();
            let ends = match policy {
                ClosePolicy::WithMain => gone && folder.main_app.as_ref() == Some(app),
                ClosePolicy::AnyApp => gone,
                ClosePolicy::LastTrigger | ClosePolicy::Never => !self.has_trigger(folder),
            };
            if !ends {
                continue;
            }
            if policy == ClosePolicy::Never {
                self.phases.remove(&id);
            } else {
                let until =
                    now + Millis::from(folder.effective_close_delay_ms(&self.config.settings));
                self.phases.insert(id, Phase::PendingClose { until });
            }
        }
        self.cancel_unwanted_launches();
    }

    pub(super) fn closing_progress(
        &mut self,
        key: ProcessKey,
        now: Millis,
        out: &mut Vec<Command>,
    ) {
        let mut any_ended = false;
        for phase in self.phases.values_mut() {
            if let Phase::Closing { remaining, .. } = phase {
                any_ended |= remaining.remove(&key) && remaining.is_empty();
            }
        }
        if !any_ended {
            return;
        }
        // Ordre de la configuration : le résultat ne dépend pas de l'ordre d'une table de hachage.
        let ended: Vec<FolderId> = self
            .config
            .folders
            .iter()
            .filter(|f| {
                matches!(self.phases.get(&f.id), Some(Phase::Closing { remaining, .. }) if remaining.is_empty())
            })
            .map(|f| f.id.clone())
            .collect();
        for id in ended {
            self.end_closing(&id, now, out);
        }
    }

    pub(super) fn on_folder_deadline(
        &mut self,
        id: &FolderId,
        now: Millis,
        out: &mut Vec<Command>,
    ) {
        match self.phases.get(id) {
            Some(Phase::PendingClose { .. }) => self.begin_close(id, false, now, out),
            // Une app refuse de se fermer : on n'insiste pas, le dossier redevient inactif.
            Some(Phase::Closing { .. }) => self.end_closing(id, now, out),
            _ => {}
        }
    }

    /// Recalcule les phases depuis les processus connus, sans fermer quoi que ce soit
    /// (réconciliation, reprise, changement de configuration). Lance les éléments manquants
    /// seulement si `launch`.
    pub(super) fn sync_phases(&mut self, launch: bool, now: Millis, out: &mut Vec<Command>) {
        let handled: Vec<(FolderId, bool)> = self
            .config
            .folders
            .iter()
            .filter(|f| handled(f))
            .map(|f| (f.id.clone(), self.has_trigger(f)))
            .collect();
        self.phases
            .retain(|id, _| handled.iter().any(|(h, _)| h == id));
        for (id, triggered) in handled {
            match (self.phases.get(&id), triggered) {
                (None, true) if self.opens_by_itself(&id) => self.activate(&id, launch, now, out),
                (Some(Phase::PendingClose { .. }), true) => {
                    self.phases.insert(id, Phase::Active);
                }
                (Some(Phase::Active | Phase::PendingClose { .. }), false) => {
                    self.phases.remove(&id);
                }
                (Some(Phase::Closing { .. }), _) => self.prune_closing(&id, now, out),
                (Some(Phase::Active), true) | (None, _) => {}
            }
        }
        self.cancel_unwanted_launches();
    }

    pub(super) fn activate(
        &mut self,
        id: &FolderId,
        launch: bool,
        now: Millis,
        out: &mut Vec<Command>,
    ) {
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

    /// Activation voulue par l'utilisateur (déclencheur ouvert, « Ouvrir le dossier ») : les apps
    /// manquantes sont lancées, puis les liens ouverts. Jamais lors d'une réconciliation : un
    /// redémarrage d'App Linker ne rouvre pas les pages (une fois par activation).
    pub(super) fn activate_for_user(&mut self, id: &FolderId, now: Millis, out: &mut Vec<Command>) {
        self.activate(id, true, now, out);
        let Some(folder) = self.folder(id) else {
            return;
        };
        if !folder.links.is_empty() {
            out.push(Command::OpenLinks(id.clone()));
        }
        // Après les lancements et les liens : les fenêtres attendues sont connues (#69, #160).
        if !folder.placements.is_empty() || folder.foreground.is_some() {
            let trigger = self.user_trigger(folder);
            out.push(Command::Arrange {
                folder: id.clone(),
                trigger,
            });
        }
    }

    /// App déclencheuse ouverte par l'utilisateur lui-même : sa fenêtre n'est jamais déplacée.
    fn user_trigger(&self, folder: &Folder) -> Option<AppId> {
        crate::trigger::trigger_apps(folder)
            .into_iter()
            .find(|app| {
                self.instances
                    .of(app)
                    .any(|(_, i)| i.origin == Origin::User)
            })
            .cloned()
    }

    /// `manual` : « Fermer le dossier », qui ferme ce qu'App Linker a ouvert, principale comprise,
    /// quel que soit `closeScope`.
    pub(super) fn begin_close(
        &mut self,
        id: &FolderId,
        manual: bool,
        now: Millis,
        out: &mut Vec<Command>,
    ) {
        // Le dossier ne requiert plus ses apps : il ne doit pas se protéger lui-même.
        self.phases.remove(id);
        if self
            .folder(id)
            .is_some_and(|f| !f.links.is_empty() && f.links_window == LinksWindow::Dedicated)
        {
            out.push(Command::CloseLinks(id.clone()));
        }
        let targets = self.close_targets(id, manual);
        if !targets.is_empty() {
            let remaining = targets.iter().map(|c| c.0.key).collect();
            let until = now + CLOSING_TIMEOUT_MS;
            self.phases.insert(
                id.clone(),
                Phase::Closing {
                    remaining,
                    until,
                    reopened: false,
                },
            );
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

    fn close_targets(&self, id: &FolderId, manual: bool) -> Vec<(ProcessInfo, AppId, bool)> {
        let Some(folder) = self.folder(id) else {
            return Vec::new();
        };
        let (scope, main) = if manual {
            (CloseScope::OpenedByAppLinker, None)
        } else {
            (folder.effective_close_scope(), folder.main_app.as_ref())
        };
        let mut seen = HashSet::new();
        let mut targets = Vec::new();
        for item in folder.items.iter().filter(|i| Some(*i) != main) {
            if self.required_elsewhere(item, id) {
                continue;
            }
            let force_kill = self.config.app(item).is_some_and(|a| a.force_kill);
            for (key, instance) in self.instances.of(item) {
                let ours = instance.origin.is_launched_by_app_linker();
                let allowed = scope == CloseScope::All || ours;
                let is_main = main.is_some_and(|m| instance.apps.contains(m));
                if allowed && !is_main && seen.insert(key) {
                    let process = ProcessInfo {
                        key,
                        image: instance.image.clone(),
                    };
                    // Une app ouverte par l'utilisateur n'est jamais tuée.
                    let force = force_kill && ours;
                    targets.push((process, item.clone(), force));
                }
            }
        }
        targets.sort_by_key(|t| t.0.key);
        targets
    }

    /// Fermeture d'un processus lancé par App Linker : arrêt forcé permis si l'app l'autorise.
    pub(super) fn close_command(&self, process: ProcessInfo, app: &AppId) -> Command {
        Command::Close {
            process,
            app: app.clone(),
            force: self.config.app(app).is_some_and(|a| a.force_kill),
        }
    }

    fn required_elsewhere(&self, app: &AppId, except: &FolderId) -> bool {
        self.phases.iter().any(|(id, phase)| {
            id != except
                && phase.holds_apps()
                && self.folder(id).is_some_and(|f| f.items.contains(app))
        })
    }

    fn prune_closing(&mut self, id: &FolderId, now: Millis, out: &mut Vec<Command>) {
        let alive: HashSet<ProcessKey> = self.instances.keys().collect();
        if let Some(Phase::Closing { remaining, .. }) = self.phases.get_mut(id) {
            remaining.retain(|k| alive.contains(k));
            if remaining.is_empty() {
                self.end_closing(id, now, out);
            }
        }
    }

    /// Apps des dossiers actifs : celles dont les lancements restent voulus.
    fn wanted_apps(&self) -> HashSet<AppId> {
        self.phases
            .iter()
            .filter(|(_, p)| matches!(p, Phase::Active))
            .filter_map(|(id, _)| self.folder(id))
            .flat_map(|f| f.items.iter().cloned())
            .collect()
    }

    pub(super) fn is_wanted(&self, apps: &[AppId]) -> bool {
        let wanted = self.wanted_apps();
        apps.iter().any(|a| wanted.contains(a))
    }

    fn cancel_unwanted_launches(&mut self) {
        let wanted = self.wanted_apps();
        self.launches.cancel_unless(|app| wanted.contains(app));
    }

    fn folders_triggered_by(&self, app: &AppId, origin: Origin) -> Vec<FolderId> {
        self.config
            .folders
            .iter()
            .filter(|f| handled(f) && self.triggers(f, app, origin))
            .map(|f| f.id.clone())
            .collect()
    }

    /// Une instance de `app`, d'origine `origin`, déclenche-t-elle `folder` ? L'utilisateur, oui ;
    /// App Linker, seulement en cascade (#66) : l'app appartient à un autre dossier actif qui
    /// l'autorise. Sans cascade, ce qu'App Linker lance n'active aucun dossier.
    fn triggers(&self, folder: &Folder, app: &AppId, origin: Origin) -> bool {
        is_trigger_app(folder, app) && (origin.is_users_choice() || self.cascades_into(folder, app))
    }

    fn cascades_into(&self, folder: &Folder, app: &AppId) -> bool {
        self.phases.iter().any(|(id, phase)| {
            *id != folder.id
                && phase.holds_apps()
                && self
                    .folder(id)
                    .is_some_and(|source| source.cascade && source.items.contains(app))
        })
    }

    /// Un déclencheur ouvert par l'utilisateur active le dossier de lui-même : lancement auto
    /// (#169) et conditions réunies (#66). Sinon, seul « Ouvrir le dossier » l'active.
    fn opens_by_itself(&self, id: &FolderId) -> bool {
        self.folder(id).is_some_and(|f| f.auto_launch) && self.conditions_met(id)
    }

    /// « Ouvrir le dossier » attendait ce déclencheur : la demande est soldée.
    fn claim_request(&mut self, id: &FolderId, app: &AppId) -> bool {
        let claimed = self.requested.get(id) == Some(app);
        if claimed {
            self.requested.remove(id);
        }
        claimed
    }

    /// Conditions d'activation réunies (#66) ; sans relevé de l'environnement, elles le sont.
    fn conditions_met(&self, id: &FolderId) -> bool {
        let conditions = self.folder(id).and_then(|f| f.conditions.as_ref());
        match (conditions, &self.environment) {
            (Some(c), Some(env)) => c.allow(env),
            _ => true,
        }
    }

    /// Un déclencheur du dossier tourne encore.
    fn has_trigger(&self, folder: &Folder) -> bool {
        folder.items.iter().any(|app| {
            self.instances
                .of(app)
                .any(|(_, i)| self.triggers(folder, app, i.origin))
        })
    }

    pub(super) fn folder(&self, id: &FolderId) -> Option<&Folder> {
        self.config.folders.iter().find(|f| &f.id == id)
    }
}
