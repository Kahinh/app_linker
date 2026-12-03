//! Le résident : relie la boucle de messages, le moteur de règles et le contrôleur de processus.

use std::collections::{HashSet, VecDeque};

use applinker_core::engine::{Command, Engine, Event, Millis, Notice, signature};
use applinker_core::{AppId, Config, LaunchTarget};
use applinker_platform::shell::{
    CloseOutcome, Flow, ShellEvent, ShellHandler, System, TrayState, TrayView,
};

use crate::strings::Strings;

/// Délai entre `WM_CLOSE` et l'arrêt forcé, quand celui-ci est autorisé.
pub const FORCE_AFTER_MS: u32 = 10_000;
/// Période du filet de sécurité, actif seulement si une app peut démarrer sans fenêtre.
pub const SAFETY_NET_MS: Millis = 60_000;

/// Une cible ouverte par le shell (URI, app Store) ne donne pas de processus à suivre :
/// un instantané est pris peu avant la fin de la fenêtre de grâce pour la reconnaître à temps
/// (origine App Linker), même si sa fenêtre appartient à un autre processus (`ApplicationFrameHost`).
pub const SHELL_CHECK_BEFORE_GRACE_END_MS: Millis = 2_000;

/// Ouvre l'interface (ou ce qui en tient lieu).
pub trait Opener {
    fn open(&mut self);
}

pub struct Resident<O> {
    strings: &'static Strings,
    config_unreadable: bool,
    opener: O,
    engine: Engine,
    /// Prochain instantané de sécurité, si une app surveillée peut démarrer sans fenêtre.
    safety_net: Option<Millis>,
    needs_safety_net: bool,
    /// Instantanés ponctuels après un lancement par le shell.
    shell_checks: Vec<Millis>,
}

impl<O: Opener> Resident<O> {
    /// `config` doit avoir ses variables d'environnement développées.
    pub fn new(
        strings: &'static Strings,
        config: Config,
        config_unreadable: bool,
        opener: O,
    ) -> Self {
        let needs_safety_net = enabled_apps(&config).any(|a| {
            // Une app Store ouverte par l'utilisateur n'a pas de fenêtre à elle (cadre partagé).
            a.starts_without_window || matches!(a.launch, LaunchTarget::Aumid { .. })
        });
        Self {
            strings,
            config_unreadable,
            opener,
            engine: Engine::new(config),
            safety_net: None,
            needs_safety_net,
            shell_checks: Vec::new(),
        }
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
        let mut events = VecDeque::from([first]);
        while let Some(event) = events.pop_front() {
            for command in self.engine.handle(event, system.now()) {
                self.execute(command, system, &mut events);
            }
        }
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
                let outcome = system.close(&process, force.then_some(FORCE_AFTER_MS));
                if outcome == CloseOutcome::NoWindow {
                    // État explicite (#56) : sans fenêtre, seul l'arrêt forcé, choisi par app, ferme.
                    log::warn!(
                        "« {} » n'a pas de fenêtre à fermer et reste ouverte ; activer l'arrêt forcé pour cette app",
                        self.app_name(&app)
                    );
                }
            }
            Command::Notify(notice) => self.notify(&notice),
        }
    }

    fn app_name(&self, id: &AppId) -> String {
        self.engine
            .config()
            .app(id)
            .map_or_else(|| id.0.clone(), |a| a.name.clone())
    }

    /// En attendant les notifications (#30, V0.4), le journal.
    fn notify(&self, notice: &Notice) {
        let name = |id: &AppId| self.app_name(id);
        match notice {
            Notice::LaunchFailed { app, reason } => {
                log::warn!("« {} » n'a pas pu être ouverte : {reason}", name(app))
            }
            Notice::NotDetected { app } => {
                log::warn!("« {} » a été lancée mais n'a pas été détectée", name(app))
            }
        }
    }

    fn reconcile(&mut self, startup: bool, system: &mut dyn System) {
        if startup {
            system.set_watched_names(watched_names(self.engine.config()));
        }
        let processes = system.snapshot();
        self.run(Event::Reconcile { processes, startup }, system);
        if self.needs_safety_net {
            self.safety_net = Some(system.now() + SAFETY_NET_MS);
        }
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

    fn arm(&self, system: &mut dyn System) {
        let next = [self.engine.next_deadline(), self.safety_net]
            .into_iter()
            .flatten()
            .chain(self.shell_checks.iter().copied())
            .min();
        system.set_deadline(next);
    }
}

impl<O: Opener> ShellHandler for Resident<O> {
    fn view(&self) -> TrayView {
        let s = self.strings;
        let state = self.state();
        let tooltip = match state {
            TrayState::Active => s.tooltip_active,
            TrayState::Paused => s.tooltip_paused,
            TrayState::Error => s.tooltip_error,
        };
        TrayView {
            state,
            tooltip: tooltip.to_owned(),
            open_label: s.open.to_owned(),
            toggle_label: if self.engine.is_paused() {
                s.resume
            } else {
                s.pause
            }
            .to_owned(),
            quit_label: s.quit.to_owned(),
        }
    }

    fn on_event(&mut self, event: ShellEvent, system: &mut dyn System) -> Flow {
        match event {
            ShellEvent::Open => self.opener.open(),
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

/// Filtre au plus tôt : seuls ces noms d'image sont examinés par la surveillance.
fn watched_names(config: &Config) -> HashSet<String> {
    enabled_apps(config)
        .flat_map(signature::file_names)
        .collect()
}

#[cfg(test)]
#[path = "resident_tests.rs"]
mod tests;
