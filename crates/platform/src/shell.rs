//! Contrat entre la boucle de messages Windows et le résident.

use std::collections::HashSet;

use applinker_core::LaunchTarget;
use applinker_core::engine::{Millis, ProcessInfo, ProcessKey};

/// État affiché par l'icône de la zone de notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    Active,
    Paused,
    Error,
}

/// Ce que l'icône et son menu doivent montrer, recalculé après chaque événement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayView {
    pub state: TrayState,
    pub tooltip: String,
    pub open_label: String,
    pub toggle_label: String,
    pub quit_label: String,
    /// Titre du sous-menu des dossiers ; sans dossier, le sous-menu n'est pas affiché.
    pub folders_label: String,
    pub folders: Vec<FolderEntry>,
}

/// Un dossier dans le menu : cocher l'active, décocher la désactive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderEntry {
    pub label: String,
    pub enabled: bool,
}

/// Événement remonté par la boucle de messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellEvent {
    /// Double-clic, Entrée sur l'icône, « Ouvrir » ou seconde exécution du programme.
    Open,
    /// « Suspendre » / « Reprendre ».
    TogglePause,
    /// « Quitter ».
    Quit,
    /// Activer / désactiver le dossier de rang donné dans [`TrayView::folders`].
    ToggleFolder(usize),
    /// Un processus surveillé (nom d'image retenu par [`System::set_watched_names`]) est apparu.
    ProcessStarted(ProcessInfo),
    /// Un processus surveillé s'est terminé.
    ProcessExited(ProcessKey),
    /// Il faut reconstruire l'état depuis un instantané : démarrage, reprise de veille, déverrouillage.
    Reconcile { startup: bool },
    /// L'échéance demandée par [`System::set_deadline`] est atteinte.
    Deadline,
}

/// Suite à donner après un événement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Exit,
}

/// Résultat d'une demande de fermeture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseOutcome {
    /// `WM_CLOSE` envoyé ; l'arrêt forcé suivra au besoin s'il est autorisé.
    Requested,
    /// Aucune fenêtre à fermer : arrêté de force, comme l'autorise l'app.
    Forced,
    /// Aucune fenêtre et arrêt forcé non autorisé : l'app reste ouverte.
    NoWindow,
    /// Déjà terminé, ou ce n'est plus le processus attendu : rien n'a été fait.
    Gone,
    /// Échec système (journalisé).
    Failed,
}

/// Services système offerts au résident pendant le traitement d'un événement.
pub trait System {
    /// Temps monotone en millisecondes.
    fn now(&self) -> Millis;
    /// Lance une cible. Renvoie le processus créé (exécutable) et le surveille s'il porte un nom retenu.
    ///
    /// # Errors
    /// Message pour l'utilisateur.
    fn launch(
        &mut self,
        target: &LaunchTarget,
        minimized: bool,
    ) -> Result<Option<ProcessInfo>, String>;
    /// Fermeture propre ; arrêt forcé après `force_after_ms` si fourni (et immédiat sans fenêtre).
    fn close(&mut self, process: &ProcessInfo, force_after_ms: Option<u32>) -> CloseOutcome;
    /// Processus en cours portant un nom retenu, désormais surveillés.
    fn snapshot(&mut self) -> Vec<ProcessInfo>;
    /// Noms d'image (minuscules, ex. `dofus.exe`) dont les processus doivent être surveillés.
    fn set_watched_names(&mut self, names: HashSet<String>);
    /// Une seule échéance à la fois ; `None` l'annule.
    fn set_deadline(&mut self, at: Option<Millis>);
}

/// Le résident, vu par la boucle de messages.
pub trait ShellHandler {
    fn view(&self) -> TrayView;
    fn on_event(&mut self, event: ShellEvent, system: &mut dyn System) -> Flow;
}
