//! Le résident : relie la boucle de messages, le moteur de règles et le contrôleur de processus.

use std::collections::{HashSet, VecDeque};

use applinker_core::engine::{
    Command, Engine, Event, FolderPhase, Millis, Notice, ProcessKey, signature,
};
use applinker_core::placement::PlacementTarget;
use applinker_core::trigger::Hotkey;
use applinker_core::{AppId, Config, FolderId, LaunchTarget, LinksWindow, ProfileId};
use applinker_platform::flyout::FlyoutView;
use applinker_platform::links::Request;
use applinker_platform::placement::Request as PlaceRequest;
use applinker_platform::shell::{
    CloseOutcome, Flow, FolderOrder, ShellEvent, ShellHandler, System, TrayState, TrayStatus,
    TrayView,
};

use applinker_ipc::ActivityKind;

use crate::activity::Journal;
use crate::flyout;
use crate::launched;
use crate::menu;
use crate::strings::Strings;

/// Délai entre `WM_CLOSE` et l'arrêt forcé, quand celui-ci est autorisé.
pub const FORCE_AFTER_MS: u32 = 10_000;
/// Période du filet de sécurité, actif seulement si une app peut démarrer sans fenêtre.
pub const SAFETY_NET_MS: Millis = 60_000;

/// Une cible ouverte par le shell (URI, app Store) ne donne pas de processus à suivre :
/// un instantané est pris peu avant la fin de la fenêtre de grâce pour la reconnaître à temps
/// (origine App Linker), même si sa fenêtre appartient à un autre processus (`ApplicationFrameHost`).
pub const SHELL_CHECK_BEFORE_GRACE_END_MS: Millis = 2_000;

/// Services du poste utilisés par le résident.
pub trait Host {
    /// Ouvre l'interface (ou ce qui en tient lieu).
    fn open(&mut self);
    /// Enregistre l'activation d'un dossier et renvoie la configuration à appliquer
    /// (relue sur disque, variables développées).
    ///
    /// # Errors
    /// Message pour le journal ; rien n'a changé.
    fn set_folder_enabled(&mut self, folder: &FolderId, enabled: bool) -> Result<Config, String>;
    /// Enregistre le profil choisi dans le menu (#159) et renvoie la configuration à appliquer.
    ///
    /// # Errors
    /// Message pour le journal ; rien n'a changé.
    fn switch_profile(&mut self, profile: &ProfileId) -> Result<Config, String>;
    /// Relit la configuration enregistrée par l'interface et renvoie celle à appliquer.
    ///
    /// # Errors
    /// Message pour l'interface ; la configuration en cours est conservée.
    fn reload(&mut self) -> Result<Config, String>;
    /// Enregistre la mémoire des processus lancés ([`crate::launched`]) ; un échec est journalisé.
    fn save_launched(&mut self, text: &str);
    /// Lance la recherche de mise à jour (`applinker-ui.exe --update`, sans fenêtre), qui
    /// installe une version plus récente et redémarre App Linker (ADR 0002).
    fn check_update(&mut self);
}

pub struct Resident<H> {
    strings: &'static Strings,
    config_unreadable: bool,
    host: H,
    engine: Engine,
    /// Prochain instantané de sécurité, si une app surveillée peut démarrer sans fenêtre.
    safety_net: Option<Millis>,
    needs_safety_net: bool,
    /// Instantanés ponctuels après un lancement par le shell.
    shell_checks: Vec<Millis>,
    /// Dernières actions, pour l'interface.
    journal: Journal,
    /// Le lancement précédent s'est terminé par un plantage : à dire une fois au démarrage.
    crashed: bool,
    /// Processus lancés tels qu'enregistrés en dernier : on n'écrit que s'ils changent.
    saved_launched: HashSet<ProcessKey>,
    /// Dernière réconciliation : la sortie de veille et le déverrouillage qui la suit n'en
    /// font qu'une (#143).
    last_reconcile: Option<Millis>,
    /// Dossier de chaque raccourci global inscrit, dans l'ordre d'inscription (#66).
    hotkeys: Vec<FolderId>,
    /// Navigateurs qui viennent d'ouvrir une fenêtre de liens, pour la placer (#69).
    link_browsers: Vec<String>,
}

/// Attente de la fenêtre de liens d'un navigateur (lancement à froid compris).
const LINKS_WAIT_MS: u32 = 15_000;

/// En deçà, une réconciliation n'apprendrait rien de plus que la précédente.
const RECONCILE_GAP_MS: Millis = 5_000;

impl<H: Host> Resident<H> {
    /// `config` doit avoir ses variables d'environnement développées.
    pub fn new(
        strings: &'static Strings,
        config: Config,
        config_unreadable: bool,
        host: H,
    ) -> Self {
        let needs_safety_net = needs_safety_net(&config);
        Self {
            strings,
            config_unreadable,
            host,
            engine: Engine::new(config),
            safety_net: None,
            needs_safety_net,
            shell_checks: Vec::new(),
            journal: Journal::default(),
            crashed: false,
            saved_launched: HashSet::new(),
            last_reconcile: None,
            hotkeys: Vec::new(),
            link_browsers: Vec::new(),
        }
    }

    /// Mémoire des processus lancés par l'exécution précédente, à appeler avant la boucle :
    /// la réconciliation de démarrage les reconnaît et ils restent à fermer.
    pub fn remember(&mut self, text: &str) {
        let launched = launched::decode(text);
        self.saved_launched = launched.iter().map(|l| l.process.key).collect();
        self.engine.remember(launched);
    }

    /// Le lancement précédent a planté (rapport local non encore signalé) : l'utilisateur en est
    /// averti une fois, au démarrage de la boucle.
    pub fn announce_crash(&mut self) {
        self.crashed = true;
    }

    fn state(&self) -> TrayState {
        if self.config_unreadable {
            TrayState::Error
        } else if self.engine.is_paused() {
            TrayState::Paused
        } else {
            TrayState::Active
        }
    }

    /// Fait traiter `first` par le moteur et exécute ses commandes, dont les résultats
    /// (lancé, échec, processus créé) sont réinjectés dans l'ordre.
    fn run(&mut self, first: Event, system: &mut dyn System) {
        // Suspendu : plus rien n'est tué, même un arrêt forcé déjà programmé (#139).
        if matches!(first, Event::Pause) {
            system.cancel_forced_closes();
        }
        // Conditions d'activation (#66) : relevé à l'événement, jamais sur minuterie.
        let environment = self
            .engine
            .needs_environment()
            .then(|| system.environment());
        self.engine.set_environment(environment);
        let mut events = VecDeque::from([first]);
        let mut notices = Vec::new();
        // Seul le moteur change l'ensemble des dossiers ouverts : un calcul par événement.
        let mut open = self.open_set();
        while let Some(event) = events.pop_front() {
            // Ouvertures et fermetures de dossiers notées avant les actions qu'elles entraînent.
            let commands = self.engine.handle(event, system.now());
            open = self.record_folders(&open);
            for command in commands {
                match command {
                    Command::Notify(notice) => notices.push(notice),
                    command => self.execute(command, system, &mut events),
                }
            }
        }
        self.announce(&notices, system);
        self.save_launched();
    }

    fn save_launched(&mut self) {
        let keys: HashSet<ProcessKey> = self.engine.launched().map(|(k, ..)| k).collect();
        if keys != self.saved_launched {
            self.host
                .save_launched(&launched::encode(self.engine.launched()));
            self.saved_launched = keys;
        }
    }

    /// Dossiers ouverts (phase autre que repos).
    fn open_set(&self) -> HashSet<FolderId> {
        self.open_folders().map(|f| f.id.clone()).collect()
    }

    /// Nombre de dossiers ouverts, sans rien allouer : calculé après chaque événement.
    fn open_count(&self) -> usize {
        self.open_folders().count()
    }

    fn open_folders(&self) -> impl Iterator<Item = &applinker_core::Folder> {
        self.engine
            .config()
            .folders
            .iter()
            .filter(|f| self.engine.phase(&f.id) != FolderPhase::Idle)
    }

    /// Ouvertures et fermetures de dossiers survenues pendant le traitement d'un événement ;
    /// renvoie les dossiers ouverts après lui.
    fn record_folders(&mut self, before: &HashSet<FolderId>) -> HashSet<FolderId> {
        let after = self.open_set();
        let config = self.engine.config();
        let changes: Vec<(ActivityKind, String)> = config
            .folders
            .iter()
            .filter_map(|f| match (before.contains(&f.id), after.contains(&f.id)) {
                (false, true) => Some((ActivityKind::FolderOpened, f.name.clone())),
                (true, false) => Some((ActivityKind::FolderClosed, f.name.clone())),
                _ => None,
            })
            .collect();
        for (what, name) in changes {
            self.journal.record(what, &name, None, None);
        }
        after
    }

    fn execute(&mut self, command: Command, system: &mut dyn System, events: &mut VecDeque<Event>) {
        match command {
            Command::Launch(id) => {
                let Some(app) = self.engine.config().app(&id) else {
                    return;
                };
                match system.launch(&app.launch, app.start_minimized) {
                    Ok(created) => {
                        if created.is_none() {
                            let grace = Millis::from(app.grace_ms);
                            let delay = grace.saturating_sub(SHELL_CHECK_BEFORE_GRACE_END_MS);
                            self.shell_checks.push(system.now() + delay);
                        }
                        self.journal
                            .record(ActivityKind::Launched, &app.name, Some(&id.0), None);
                        events.push_back(Event::Launched(id));
                        events.extend(created.map(Event::Started));
                    }
                    Err(reason) => events.push_back(Event::LaunchFailed { app: id, reason }),
                }
            }
            Command::Close {
                process,
                app,
                force,
            } => {
                log::info!("fermeture de « {} » ({})", app.0, process.key.pid);
                let name = self.app_name(&app);
                self.journal
                    .record(ActivityKind::Closed, &name, Some(&app.0), None);
                let outcome = system.close(&process, force.then_some(FORCE_AFTER_MS));
                if outcome == CloseOutcome::NoWindow {
                    // État explicite (#56) : sans fenêtre, seul l'arrêt forcé, choisi par app, ferme.
                    log::warn!(
                        "« {} » n'a pas de fenêtre à fermer et reste ouverte ; activer l'arrêt forcé pour cette app",
                        self.app_name(&app)
                    );
                }
            }
            Command::OpenLinks(folder) => self.open_links(&folder, system),
            Command::CloseLinks(folder) => {
                // Fenêtre déjà fermée par l'utilisateur, ou jamais ouverte : rien à faire.
                let closed = system.close_links_window(&folder);
                if closed > 0 {
                    log::info!("fermeture des liens de « {} »", folder.0);
                }
            }
            Command::Arrange { folder, trigger } => self.arrange(&folder, trigger.as_ref(), system),
            Command::Notify(_) => {} // regroupées par `run`
        }
    }

    /// Place les fenêtres du dossier (#69) sauf celle du déclencheur ouvert par l'utilisateur,
    /// puis met l'app choisie au premier plan (#160).
    fn arrange(&mut self, id: &FolderId, trigger: Option<&AppId>, system: &mut dyn System) {
        let config = self.engine.config();
        let Some(folder) = config.folder(id) else {
            return;
        };
        let link_browsers = std::mem::take(&mut self.link_browsers);
        let requests: Vec<PlaceRequest> = folder
            .placements
            .iter()
            .filter_map(|placement| {
                let (names, reuse, wait_ms) = match &placement.target {
                    PlacementTarget::App(app) if Some(app) != trigger => {
                        let app = config.app(app)?;
                        (signature::file_names(app), true, app.grace_ms)
                    }
                    PlacementTarget::App(_) => return None,
                    // Seule une fenêtre réservée au dossier est à lui : on ne déplace jamais
                    // celle où les liens arrivent en onglets.
                    PlacementTarget::Links if folder.links_window == LinksWindow::Dedicated => {
                        (link_browsers.clone(), false, LINKS_WAIT_MS)
                    }
                    PlacementTarget::Links => return None,
                };
                (!names.is_empty()).then(|| PlaceRequest {
                    names,
                    placement: placement.clone(),
                    reuse,
                    wait_ms,
                })
            })
            .collect();
        let front = folder
            .foreground
            .as_ref()
            .and_then(|app| config.app(app))
            .map(signature::file_names)
            .filter(|names| !names.is_empty());
        log::info!(
            "placement de « {} » : {} fenêtre(s)",
            folder.name,
            requests.len()
        );
        for display in system.arrange(&requests, front) {
            log::warn!(
                "« {} » : écran {display} absent, écran principal utilisé",
                folder.name
            );
        }
    }

    /// Ouvre les liens d'un dossier ; un navigateur introuvable ou un échec est signalé.
    fn open_links(&mut self, folder: &FolderId, system: &mut dyn System) {
        let config = self.engine.config();
        let Some(folder) = config.folder(folder) else {
            return;
        };
        let requests: Vec<Request<'_>> = folder
            .links
            .iter()
            .filter_map(|id| config.link(id))
            .map(|link| Request {
                url: &link.url,
                browser: link.browser.as_deref(),
            })
            .collect();
        log::info!(
            "ouverture des liens de « {} » ({})",
            folder.name,
            requests.len()
        );
        let outcome = system.open_links(&requests, folder.links_window == LinksWindow::Dedicated);
        self.link_browsers = outcome
            .browsers
            .iter()
            .map(|exe| applinker_platform::placement::file_name(exe))
            .collect();
        if folder.links_window == LinksWindow::Dedicated && !self.link_browsers.is_empty() {
            system.expect_links_window(&folder.id, &self.link_browsers, LINKS_WAIT_MS);
        }
        let s = self.strings;
        let notice = if let Some(failure) = &outcome.failure {
            log::warn!("liens de « {} » non ouverts : {failure}", folder.name);
            Some((s.links_failed, failure.clone()))
        } else if outcome.missing.is_empty() {
            None
        } else {
            let names = outcome.missing.join(", ");
            log::warn!("navigateur introuvable pour « {} » : {names}", folder.name);
            Some((
                s.links_fallback,
                s.links_fallback_body.replace("{}", &names),
            ))
        };
        if let Some((title, body)) = notice.filter(|_| config.settings.notify_errors) {
            system.notify(&title.replace("{}", &folder.name), &body);
        }
    }

    fn app_name(&self, id: &AppId) -> String {
        self.engine
            .config()
            .app(id)
            .map_or_else(|| id.0.clone(), |a| a.name.clone())
    }

    /// Journalise chaque problème et le signale par une seule notification par événement
    /// (un dossier de cinq apps en échec ne produit pas cinq notifications).
    fn announce(&mut self, notices: &[Notice], system: &mut dyn System) {
        for notice in notices {
            let (what, app, reason) = match notice {
                Notice::LaunchFailed { app, reason } => {
                    (ActivityKind::LaunchFailed, app, Some(reason.as_str()))
                }
                Notice::NotDetected { app } => (ActivityKind::NotDetected, app, None),
            };
            let name = self.app_name(app);
            match reason {
                Some(reason) => log::warn!("« {name} » n'a pas pu être ouverte : {reason}"),
                None => log::warn!("« {name} » a été lancée mais n'a pas été détectée"),
            }
            self.journal.record(what, &name, Some(&app.0), reason);
        }
        if !self.engine.config().settings.notify_errors {
            return;
        }
        let s = self.strings;
        match notices {
            [] => {}
            [Notice::LaunchFailed { app, reason }] => {
                system.notify(&s.launch_failed.replace("{}", &self.app_name(app)), reason);
            }
            [Notice::NotDetected { app }] => {
                system.notify(
                    &s.not_detected.replace("{}", &self.app_name(app)),
                    s.not_detected_body,
                );
            }
            several => system.notify(
                &s.several_failed.replace("{}", &several.len().to_string()),
                s.several_failed_body,
            ),
        }
    }

    fn reconcile(&mut self, startup: bool, system: &mut dyn System) {
        let now = system.now();
        let recent = self
            .last_reconcile
            .is_some_and(|last| now.saturating_sub(last) < RECONCILE_GAP_MS);
        if recent && !startup {
            log::debug!("réconciliation ignorée : la précédente est toute récente");
            return;
        }
        self.last_reconcile = Some(now);
        if startup {
            system.set_watched_names(watched_names(self.engine.config()));
            self.sync_hotkeys(system);
            // Une fois par démarrage, jamais sur minuterie : le résident reste sans réseau.
            if self.engine.config().settings.check_for_updates {
                self.host.check_update();
            }
        }
        let processes = system.snapshot();
        self.run(Event::Reconcile { processes, startup }, system);
        if std::mem::take(&mut self.crashed) && self.engine.config().settings.notify_errors {
            system.notify(self.strings.crashed, self.strings.crashed_body);
        }
    }

    fn on_folder(&mut self, id: FolderId, order: FolderOrder, system: &mut dyn System) {
        match order {
            FolderOrder::Open => self.run(Event::OpenFolder(id), system),
            FolderOrder::Close => self.run(Event::CloseFolder(id), system),
            FolderOrder::SetEnabled(enabled) => self.set_enabled(id, enabled, system),
        }
    }

    /// Case « Activé » : enregistrée, puis appliquée sans rien lancer.
    fn set_enabled(&mut self, id: FolderId, enabled: bool, system: &mut dyn System) {
        match self.host.set_folder_enabled(&id, enabled) {
            Ok(config) => {
                log::info!("dossier « {} » : activé = {enabled}", id.0);
                self.apply_config(config, system);
            }
            Err(e) => log::error!("dossier « {} » non modifié : {e}", id.0),
        }
    }

    /// Changement de profil (#159) : comme toute nouvelle configuration, il ne lance ni ne ferme
    /// rien ; les dossiers du profil dont un déclencheur tourne déjà deviennent actifs.
    fn switch_profile(&mut self, id: &ProfileId, system: &mut dyn System) {
        match self.host.switch_profile(id) {
            Ok(config) => {
                log::info!("profil « {} » activé", id.0);
                self.apply_config(config, system);
            }
            Err(e) => log::error!("profil « {} » non activé : {e}", id.0),
        }
    }

    /// Nouvelle configuration : surveillance ajustée, puis réconciliation (aucun lancement).
    fn apply_config(&mut self, config: Config, system: &mut dyn System) {
        self.needs_safety_net = needs_safety_net(&config);
        system.set_watched_names(watched_names(&config));
        self.run(Event::ConfigChanged(config), system);
        self.sync_hotkeys(system);
        self.reconcile(false, system);
    }

    /// Inscrit les raccourcis des dossiers activés ; un raccourci déjà pris par une autre app
    /// est signalé.
    fn sync_hotkeys(&mut self, system: &mut dyn System) {
        let (folders, keys): (Vec<FolderId>, Vec<Hotkey>) = self
            .engine
            .config()
            .folders
            .iter()
            .filter(|f| f.enabled)
            .filter_map(|f| Some((f.id.clone(), Hotkey::parse(f.hotkey.as_deref()?)?)))
            .unzip();
        if folders.is_empty() && self.hotkeys.is_empty() {
            return;
        }
        let refused = system.set_hotkeys(&keys);
        self.hotkeys = folders;
        let taken: Vec<String> = refused
            .iter()
            .filter_map(|&i| keys.get(i).map(ToString::to_string))
            .collect();
        if !taken.is_empty() && self.engine.config().settings.notify_errors {
            let s = self.strings;
            system.notify(
                s.hotkey_taken,
                &s.hotkey_taken_body.replace("{}", &taken.join(", ")),
            );
        }
    }

    /// Raccourci global : ouvre le dossier fermé, ferme le dossier ouvert.
    fn on_hotkey(&mut self, place: usize, system: &mut dyn System) {
        let Some(id) = self.hotkeys.get(place).cloned() else {
            return;
        };
        let event = if self.engine.phase(&id) == FolderPhase::Idle {
            Event::OpenFolder(id)
        } else {
            Event::CloseFolder(id)
        };
        self.run(event, system);
    }

    fn on_deadline(&mut self, system: &mut dyn System) {
        let now = system.now();
        let pending = self.shell_checks.len();
        self.shell_checks.retain(|&at| at > now);
        let net_due = self.safety_net.is_some_and(|at| at <= now);
        if net_due || self.shell_checks.len() < pending {
            self.safety_net = None;
            self.reconcile(false, system);
        }
        self.run(Event::Tick, system);
    }

    /// Le filet ne sert que tant qu'une app sans fenêtre à elle n'est pas déjà suivie, et
    /// jamais en suspension (#128) : sinon, aucun instantané périodique.
    fn wants_safety_net(&self) -> bool {
        self.needs_safety_net
            && !self.engine.is_paused()
            && unseen_by_shell(self.engine.config()).any(|a| !self.engine.is_running(&a.id))
    }

    fn arm(&mut self, system: &mut dyn System) {
        if !self.wants_safety_net() {
            self.safety_net = None;
        } else if self.safety_net.is_none() {
            self.safety_net = Some(system.now() + SAFETY_NET_MS);
        }
        let next = [self.engine.next_deadline(), self.safety_net]
            .into_iter()
            .flatten()
            .chain(self.shell_checks.iter().copied())
            .min();
        system.set_deadline(next);
    }
}

impl<H: Host> ShellHandler for Resident<H> {
    fn status(&self) -> TrayStatus {
        let s = self.strings;
        let state = self.state();
        let tooltip = match state {
            TrayState::Active => s.tooltip(s.tooltip_active, self.open_count()),
            TrayState::Paused => s.tooltip_paused.to_owned(),
            TrayState::Error => s.tooltip_error.to_owned(),
        };
        TrayStatus { state, tooltip }
    }

    fn view(&self) -> TrayView {
        let s = self.strings;
        let TrayStatus { state, tooltip } = self.status();
        TrayView {
            state,
            tooltip,
            open_label: s.open.to_owned(),
            toggle_label: if self.engine.is_paused() {
                s.resume
            } else {
                s.pause
            }
            .to_owned(),
            quit_label: s.quit.to_owned(),
            actions: menu::actions(&self.engine, s),
            toggles_label: s.enabled_folders.to_owned(),
            toggles: menu::toggles(&self.engine),
            profiles_label: s.profiles.to_owned(),
            profiles: menu::profiles(&self.engine),
        }
    }

    fn flyout(&self) -> Option<FlyoutView> {
        Some(flyout::view(
            &self.engine,
            self.strings,
            self.state(),
            self.open_count(),
        ))
    }

    fn on_request(&mut self, request: &[u8], system: &mut dyn System) -> (Vec<u8>, Flow) {
        let (response, flow) = self.answer(request, system);
        self.arm(system);
        (requests::encode(&response), flow)
    }

    fn on_event(&mut self, event: ShellEvent, system: &mut dyn System) -> Flow {
        match event {
            ShellEvent::Open => self.host.open(),
            ShellEvent::Folder { folder, order } => self.on_folder(folder, order, system),
            ShellEvent::Profile(id) => self.switch_profile(&id, system),
            ShellEvent::TogglePause => {
                let toggle = if self.engine.is_paused() {
                    Event::Resume
                } else {
                    Event::Pause
                };
                self.run(toggle, system);
            }
            // Quitter n'arrête pas les apps gérées : on se contente de sortir.
            ShellEvent::Quit => return Flow::Exit,
            ShellEvent::ProcessStarted(info) => self.run(Event::Started(info), system),
            ShellEvent::ProcessExited(key) => self.run(Event::Exited(key), system),
            ShellEvent::Reconcile { startup } => self.reconcile(startup, system),
            ShellEvent::Deadline => self.on_deadline(system),
            ShellEvent::Hotkey(place) => self.on_hotkey(place, system),
        }
        self.arm(system);
        Flow::Continue
    }
}

/// Apps référencées par au moins un dossier activé.
fn enabled_apps(config: &Config) -> impl Iterator<Item = &applinker_core::App> {
    config.apps.iter().filter(|a| {
        config
            .folders
            .iter()
            .any(|f| f.enabled && f.items.contains(&a.id))
    })
}

/// Filet de sécurité utile si une app peut démarrer sans fenêtre à elle : app sans fenêtre,
/// ou app Store (sa fenêtre appartient au cadre partagé `ApplicationFrameHost`).
fn needs_safety_net(config: &Config) -> bool {
    unseen_by_shell(config).next().is_some()
}

/// Apps de dossiers activés dont le démarrage peut échapper au shell hook.
fn unseen_by_shell(config: &Config) -> impl Iterator<Item = &applinker_core::App> {
    enabled_apps(config)
        .filter(|a| a.starts_without_window || matches!(a.launch, LaunchTarget::Aumid { .. }))
}

/// Filtre au plus tôt : seuls ces noms d'image sont examinés par la surveillance.
fn watched_names(config: &Config) -> HashSet<String> {
    enabled_apps(config)
        .flat_map(signature::file_names)
        .collect()
}

#[path = "requests.rs"]
mod requests;

#[cfg(test)]
#[path = "resident_tests.rs"]
mod tests;
