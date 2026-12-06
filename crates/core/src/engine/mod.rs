//! RuleEngine : `handle(événement, maintenant) -> [commandes]`, pur et déterministe.
//!
//! Aucune I/O ni horloge : le temps est fourni par l'appelant, qui arme un seul minuteur
//! ponctuel sur [`Engine::next_deadline`]. Sémantique : skill `domain-model`, `docs/spec.md` §4–6.

mod folders;
mod instances;
mod launch;
mod manual;
pub mod signature;

use std::collections::HashMap;

use crate::model::{AppId, Config, FolderId};
use crate::trigger::Environment;
use folders::Phase;
use instances::{Instance, Instances, apps_matching};
use launch::Launches;

pub use launch::{MAX_ATTEMPTS, RETRY_STEP_MS};

/// Temps monotone en millisecondes, fourni par l'appelant.
pub type Millis = u64;

/// Durée maximale d'une fermeture : au-delà, le dossier redevient inactif même si une app refuse de se fermer.
pub const CLOSING_TIMEOUT_MS: Millis = 60_000;

/// Identité d'un processus : le PID seul peut être réutilisé, la date de création non.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProcessKey {
    pub pid: u32,
    /// Date de création (FILETIME, 100 ns).
    pub created: u64,
}

/// Un processus observé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessInfo {
    pub key: ProcessKey,
    /// Chemin complet de l'image.
    pub image: String,
}

/// Qui a ouvert un processus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    User,
    AppLinker,
    /// Lancé par App Linker à la demande explicite de l'utilisateur (« Ouvrir le dossier ») :
    /// déclenche comme une ouverture par l'utilisateur, se ferme comme ce qu'App Linker a ouvert.
    Requested,
}

impl Origin {
    /// Vaut une ouverture par l'utilisateur : peut déclencher un dossier.
    #[must_use]
    pub fn is_users_choice(self) -> bool {
        self != Self::AppLinker
    }

    /// Démarré par App Linker : fermé par défaut, arrêt forcé possible si l'app l'autorise.
    #[must_use]
    pub fn is_launched_by_app_linker(self) -> bool {
        self != Self::User
    }
}

/// Entrée du moteur.
#[derive(Debug, Clone)]
pub enum Event {
    Started(ProcessInfo),
    Exited(ProcessKey),
    /// La cible de lancement a été démarrée (la signature de détection reste à observer).
    Launched(AppId),
    LaunchFailed {
        app: AppId,
        reason: String,
    },
    /// État complet des processus : au démarrage, à la reprise de veille, au déverrouillage.
    Reconcile {
        processes: Vec<ProcessInfo>,
        startup: bool,
    },
    ConfigChanged(Config),
    /// « Ouvrir le dossier » : comme si l'utilisateur ouvrait son déclencheur ; lance ce qui manque.
    OpenFolder(FolderId),
    /// « Fermer le dossier » : ferme ce qu'App Linker a ouvert, principale comprise.
    CloseFolder(FolderId),
    Pause,
    Resume,
    /// L'échéance demandée par [`Engine::next_deadline`] est atteinte.
    Tick,
}

/// Sortie du moteur, exécutée par le contrôleur de processus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Launch(AppId),
    /// Fermeture propre ; `force` autorise l'arrêt forcé après le délai (apps ouvertes par App Linker seulement).
    Close {
        process: ProcessInfo,
        app: AppId,
        force: bool,
    },
    Notify(Notice),
    /// Ouvrir les liens du dossier (#46) : une fois par activation, après ses apps.
    OpenLinks(FolderId),
    /// Fermer la fenêtre réservée aux liens du dossier (`linksWindow = dedicated`), s'il en a
    /// ouvert une : elle part avec ses apps (#182). Des onglets ajoutés à une fenêtre existante
    /// ne sont jamais fermés.
    CloseLinks(FolderId),
    /// Placer les fenêtres du dossier et mettre son app choisie au premier plan (#69, #160),
    /// une fois par activation, sans toucher à la fenêtre de l'app déclencheuse `trigger`.
    Arrange {
        folder: FolderId,
        trigger: Option<AppId>,
    },
}

/// Information à présenter à l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    LaunchFailed {
        app: AppId,
        reason: String,
    },
    /// Lancé, mais la signature de détection n'est pas apparue dans la fenêtre de grâce.
    NotDetected {
        app: AppId,
    },
}

/// Phase visible d'un dossier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderPhase {
    Idle,
    Active,
    PendingClose,
    Closing,
}

/// État du moteur.
#[derive(Debug)]
pub struct Engine {
    config: Config,
    instances: Instances,
    launches: Launches,
    phases: HashMap<FolderId, Phase>,
    paused: bool,
    /// Processus lancés par une exécution précédente du résident, à reconnaître à la
    /// prochaine réconciliation (chemin d'image et origine).
    remembered: HashMap<ProcessKey, (String, Origin)>,
    /// État du poste relevé juste avant l'événement en cours (#66) ; absent : conditions réunies.
    environment: Option<Environment>,
    /// « Ouvrir le dossier » en attente de son déclencheur (dossier → déclencheur lancé) : son
    /// apparition active le dossier même hors conditions ou sans lancement auto (#169).
    requested: HashMap<FolderId, AppId>,
}

/// Un processus qu'App Linker a lancé : de quoi le reconnaître après un redémarrage du résident.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launched {
    pub process: ProcessInfo,
    pub origin: Origin,
}

impl Engine {
    #[must_use]
    pub fn new(config: Config) -> Self {
        Self {
            config,
            instances: Instances::default(),
            launches: Launches::default(),
            phases: HashMap::new(),
            paused: false,
            remembered: HashMap::new(),
            environment: None,
            requested: HashMap::new(),
        }
    }

    /// État du poste pour les conditions d'activation, à relever avant `handle` (#66).
    pub fn set_environment(&mut self, environment: Option<Environment>) {
        self.environment = environment;
    }

    /// Au moins un dossier pris en charge a des conditions : l'environnement est utile.
    #[must_use]
    pub fn needs_environment(&self) -> bool {
        self.config
            .folders
            .iter()
            .any(|f| f.enabled && f.conditions.as_ref().is_some_and(|c| !c.is_empty()))
    }

    /// Traite un événement et renvoie les commandes à exécuter, dans l'ordre.
    pub fn handle(&mut self, event: Event, now: Millis) -> Vec<Command> {
        let mut out = Vec::new();
        match event {
            Event::Started(info) => self.on_started(info, now, &mut out),
            Event::Exited(key) => self.on_exited(key, now, &mut out),
            Event::Launched(app) => {
                let grace = self
                    .config
                    .app(&app)
                    .map_or(0, |a| Millis::from(a.grace_ms));
                self.launches.launched(&app, grace, now);
            }
            Event::LaunchFailed { app, reason } => {
                self.launches.failed(&app, reason, now, &mut out);
                if !self.launches.is_pending(&app) {
                    self.requested.retain(|_, trigger| *trigger != app);
                }
            }
            Event::Reconcile { processes, startup } => {
                self.reconcile(processes, startup, now, &mut out)
            }
            Event::ConfigChanged(config) => self.on_config(config, now),
            Event::OpenFolder(id) if !self.paused => self.open_folder(&id, now, &mut out),
            Event::CloseFolder(id) if !self.paused => self.close_folder(&id, now, &mut out),
            // Suspendu : les actions manuelles sont ignorées, comme les autres événements.
            Event::OpenFolder(_) | Event::CloseFolder(_) => {}
            Event::Pause => self.pause(),
            Event::Resume => {
                self.paused = false;
                self.sync_phases(false, now, &mut out);
            }
            Event::Tick => self.on_tick(now, &mut out),
        }
        out
    }

    /// Prochaine échéance à laquelle envoyer [`Event::Tick`], s'il y en a une.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Millis> {
        let folders = self.phases.values().filter_map(Phase::deadline);
        folders.chain(self.launches.next_deadline()).min()
    }

    /// Phase d'un dossier (inactif s'il est inconnu ou désactivé).
    #[must_use]
    pub fn phase(&self, folder: &FolderId) -> FolderPhase {
        self.phases
            .get(folder)
            .map_or(FolderPhase::Idle, Phase::visible)
    }

    /// Au moins un processus de l'app est en cours.
    #[must_use]
    pub fn is_running(&self, app: &AppId) -> bool {
        self.instances.is_running(app)
    }

    /// Un lancement de l'app est programmé ou attend sa détection.
    #[must_use]
    pub fn is_launching(&self, app: &AppId) -> bool {
        self.launches.is_pending(app)
    }

    /// Processus suivis qu'App Linker a lancés, pour les retrouver après un redémarrage.
    pub fn launched(&self) -> impl Iterator<Item = (ProcessKey, &str, Origin)> + '_ {
        self.instances
            .iter()
            .filter(|(_, i)| i.origin.is_launched_by_app_linker())
            .map(|(k, i)| (k, i.image.as_str(), i.origin))
    }

    /// Retient les lancements d'une exécution précédente : la prochaine réconciliation leur
    /// rend leur origine si la clé (PID et date de création) et le chemin concordent.
    pub fn remember(&mut self, launched: Vec<Launched>) {
        self.remembered = launched
            .into_iter()
            .map(|l| (l.process.key, (l.process.image, l.origin)))
            .collect();
    }

    #[must_use]
    pub fn config(&self) -> &Config {
        &self.config
    }

    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    fn on_started(&mut self, info: ProcessInfo, now: Millis, out: &mut Vec<Command>) {
        let apps = apps_matching(&self.config, &info.image);
        if apps.is_empty() {
            return;
        }
        let (origin, unwanted) = self.claim_origin(&apps);
        let instance = Instance {
            image: info.image.clone(),
            apps: apps.clone(),
            origin,
        };
        self.instances.insert(info.key, instance);
        if self.paused {
            return;
        }
        // Lancé pour un dossier refermé entre-temps (fenêtre de grâce d'un launcher) : sans
        // dossier pour le fermer plus tard, il est refermé dès son apparition (#139).
        if unwanted && origin.is_launched_by_app_linker() && !self.is_wanted(&apps) {
            out.push(self.close_command(info, &apps[0]));
            return;
        }
        for app in &apps {
            self.on_app_started(app, origin, now, out);
        }
    }

    fn on_exited(&mut self, key: ProcessKey, now: Millis, out: &mut Vec<Command>) {
        let Some(instance) = self.instances.remove(key) else {
            return;
        };
        if self.paused {
            return;
        }
        for app in &instance.apps {
            self.on_app_exited(app, now);
        }
        // Après : un dossier rouvert pendant sa fermeture ne doit pas réévaluer, comme s'il
        // était actif, la sortie d'une app qu'il venait de fermer.
        self.closing_progress(key, now, out);
    }

    fn on_tick(&mut self, now: Millis, out: &mut Vec<Command>) {
        self.launches.tick(now, out);
        // Ordre de la configuration : le résultat ne dépend pas de l'ordre d'une table de hachage.
        let due: Vec<FolderId> = self
            .config
            .folders
            .iter()
            .filter(|f| {
                self.phases
                    .get(&f.id)
                    .and_then(Phase::deadline)
                    .is_some_and(|d| d <= now)
            })
            .map(|f| f.id.clone())
            .collect();
        for id in due {
            self.on_folder_deadline(&id, now, out);
        }
    }

    fn reconcile(
        &mut self,
        processes: Vec<ProcessInfo>,
        startup: bool,
        now: Millis,
        out: &mut Vec<Command>,
    ) {
        let mut fresh = Instances::default();
        for info in processes {
            let apps = apps_matching(&self.config, &info.image);
            if apps.is_empty() {
                continue;
            }
            // Déjà connu : on garde son origine ; sinon il était là avant nous (ou vient d'être lancé).
            let origin = match self.instances.get(info.key) {
                Some(known) => known.origin,
                None => match self.remembered.remove(&info.key) {
                    Some((image, origin)) if image.eq_ignore_ascii_case(&info.image) => origin,
                    // La réconciliation ne ferme jamais rien : un lancement abandonné reste ouvert.
                    _ => self.claim_origin(&apps).0,
                },
            };
            fresh.insert(
                info.key,
                Instance {
                    image: info.image,
                    apps,
                    origin,
                },
            );
        }
        self.instances = fresh;
        // Ceux qui n'ont pas reparu sont terminés : leur PID pourra servir à un autre processus.
        self.remembered.clear();
        if !self.paused {
            let launch = startup && self.config.settings.launch_on_startup_reconcile;
            self.sync_phases(launch, now, out);
        }
    }

    /// Origine d'un nouveau processus : `AppLinker` si un lancement de l'une de ses apps était en
    /// cours, et si ce lancement n'était plus voulu. Dans tous les cas, l'app tourne : ses
    /// lancements en attente sont soldés.
    fn claim_origin(&mut self, apps: &[AppId]) -> (Origin, bool) {
        let pending = apps.iter().filter_map(|a| self.launches.pending_origin(a));
        // Une demande explicite l'emporte : le processus vaut alors une ouverture par l'utilisateur.
        let origin = pending.fold(Origin::User, |found, o| match (found, o) {
            (Origin::Requested, _) | (_, Origin::Requested) => Origin::Requested,
            _ => Origin::AppLinker,
        });
        let mut unwanted = false;
        for app in apps {
            unwanted |= self.launches.detected(app);
        }
        (origin, unwanted)
    }

    fn on_config(&mut self, config: Config, now: Millis) {
        self.config = config;
        self.instances.rematch(&self.config);
        let mut ignored = Vec::new();
        if !self.paused {
            self.sync_phases(false, now, &mut ignored);
        }
    }

    fn pause(&mut self) {
        self.paused = true;
        self.phases.clear();
        self.requested.clear();
        self.launches.cancel_unless(|_| false);
    }
}
