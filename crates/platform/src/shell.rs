//! Contrat entre la boucle de messages Windows et le résident.

use std::collections::HashSet;

use applinker_core::engine::{Millis, ProcessInfo, ProcessKey};
use applinker_core::{FolderId, LaunchTarget, ProfileId};

/// État affiché par l'icône de la zone de notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    Active,
    Paused,
    Error,
}

/// Ce que l'icône et son menu doivent montrer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayView {
    pub state: TrayState,
    pub tooltip: String,
    pub open_label: String,
    pub toggle_label: String,
    pub quit_label: String,
    /// Actions directes sur les dossiers activés (#129), dans l'ordre de la configuration.
    pub actions: Vec<FolderItem>,
    /// Sous-menu des cases « Activé », une par dossier.
    pub toggles_label: String,
    pub toggles: Vec<FolderToggle>,
    /// Sous-menu des profils (#159) ; vide : un seul profil, pas de sous-menu.
    pub profiles_label: String,
    pub profiles: Vec<ProfileItem>,
}

impl TrayView {
    /// La part de la vue qui concerne l'icône.
    #[must_use]
    pub fn status(&self) -> TrayStatus {
        TrayStatus {
            state: self.state,
            tooltip: self.tooltip.clone(),
        }
    }
}

/// Ce que montre l'icône (image et info-bulle), seul recalculé après chaque événement : le menu
/// ([`TrayView`]) n'est construit qu'à son ouverture (#143).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayStatus {
    pub state: TrayState,
    pub tooltip: String,
}

/// Entrée du menu qui agit sur un dossier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderItem {
    /// Rang du dossier dans la configuration.
    pub rank: usize,
    pub action: FolderAction,
    pub label: String,
    /// Aligné à droite (« 1/3 ») ; vide sinon.
    pub status: String,
    /// Grisée : action déjà en cours, ou surveillance suspendue.
    pub enabled: bool,
}

impl FolderItem {
    /// Texte de l'entrée : `&` doublé (sinon pris pour un raccourci clavier), état aligné à
    /// droite par la tabulation.
    #[must_use]
    pub fn menu_text(&self) -> String {
        let label = self.label.replace('&', "&&").replace('\t', " ");
        if self.status.is_empty() {
            label
        } else {
            format!("{label}\t{}", self.status)
        }
    }
}

/// Case « Activé » d'un dossier, au rang de la configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderToggle {
    /// Dossier désigné par l'événement, même si la configuration change pendant que le menu
    /// est affiché (audit #128).
    pub folder: FolderId,
    pub label: String,
    pub enabled: bool,
}

/// Entrée du sous-menu des profils (#159).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileItem {
    pub profile: ProfileId,
    pub label: String,
    pub active: bool,
}

/// Action du menu d'un dossier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderAction {
    Open,
    Close,
    ToggleEnabled,
}

impl FolderAction {
    const ALL: [Self; 3] = [Self::Open, Self::Close, Self::ToggleEnabled];

    /// Identifiant de commande de menu à partir de `base`, et l'inverse.
    #[must_use]
    pub fn command(self, base: usize, rank: usize) -> usize {
        base + rank * Self::ALL.len() + self as usize
    }

    #[must_use]
    pub fn from_command(base: usize, folders: usize, id: usize) -> Option<(usize, Self)> {
        let offset = id.checked_sub(base)?;
        let rank = offset / Self::ALL.len();
        (rank < folders).then(|| (rank, Self::ALL[offset % Self::ALL.len()]))
    }
}

/// Ordre donné à un dossier depuis le menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderOrder {
    Open,
    Close,
    /// Valeur voulue pour « Activé » (celle que montrait le menu, inversée), pas une bascule.
    SetEnabled(bool),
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
    /// Profil choisi dans le menu (#159).
    Profile(ProfileId),
    /// Action du menu sur un dossier.
    Folder {
        folder: FolderId,
        order: FolderOrder,
    },
    /// Un processus surveillé (nom d'image retenu par [`System::set_watched_names`]) est apparu.
    ProcessStarted(ProcessInfo),
    /// Un processus surveillé s'est terminé.
    ProcessExited(ProcessKey),
    /// Il faut reconstruire l'état depuis un instantané : démarrage, reprise de veille, déverrouillage.
    Reconcile { startup: bool },
    /// L'échéance demandée par [`System::set_deadline`] est atteinte.
    Deadline,
    /// Raccourci global, par sa place dans la liste passée à [`System::set_hotkeys`] (#66).
    Hotkey(usize),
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
    /// Notification Windows (erreur à signaler) ; un clic dessus ouvre l'interface.
    fn notify(&mut self, title: &str, body: &str);
    /// Abandonne les arrêts forcés programmés (suspension) ; les fermetures propres suivent leur cours.
    fn cancel_forced_closes(&mut self);
    /// Ouvre les liens d'un dossier : une fenêtre (ou des onglets) par navigateur.
    fn open_links(
        &mut self,
        links: &[crate::links::Request<'_>],
        dedicated: bool,
    ) -> crate::links::Outcome;
    /// Retient la prochaine fenêtre de chacun de ces navigateurs (noms d'image en minuscules)
    /// apparue dans les `wait_ms` : la fenêtre réservée aux liens de `folder` (#182).
    fn expect_links_window(&mut self, folder: &FolderId, browsers: &[String], wait_ms: u32);
    /// Ferme la fenêtre réservée aux liens de `folder` si elle est encore ouverte ; renvoie le
    /// nombre de fenêtres auxquelles la fermeture a été demandée (0 si déjà fermées).
    fn close_links_window(&mut self, folder: &FolderId) -> usize;
    /// Heure locale, secteur et écrans, relevés à l'instant (conditions d'activation, #66).
    fn environment(&self) -> applinker_core::trigger::Environment;
    /// Remplace les raccourcis globaux. Renvoie la place de ceux que Windows refuse (déjà pris).
    fn set_hotkeys(&mut self, hotkeys: &[applinker_core::trigger::Hotkey]) -> Vec<usize>;
    /// Place les fenêtres demandées à leur apparition (ou tout de suite si elles sont ouvertes),
    /// puis met `front` au premier plan (#69, #160). Renvoie les écrans demandés mais absents.
    fn arrange(
        &mut self,
        requests: &[crate::placement::Request],
        front: Option<Vec<String>>,
    ) -> Vec<String>;
}

/// Le résident, vu par la boucle de messages.
pub trait ShellHandler {
    /// Icône et menu complets, à l'ouverture du menu.
    fn view(&self) -> TrayView;
    /// Icône seule, après chaque événement ; à fournir quand le menu coûte à construire.
    fn status(&self) -> TrayStatus {
        self.view().status()
    }
    /// Contenu du mini-menu (#174), à son ouverture et après chaque événement tant qu'il est
    /// affiché ; `None` : le clic gauche ouvre le menu contextuel à la place.
    fn flyout(&self) -> Option<crate::flyout::FlyoutView> {
        None
    }
    fn on_event(&mut self, event: ShellEvent, system: &mut dyn System) -> Flow;
    /// Demande d'un client (trame `ipc` complète) ; renvoie la trame de réponse, envoyée avant
    /// d'appliquer la suite (`Flow::Exit` : arrêt demandé).
    fn on_request(&mut self, request: &[u8], system: &mut dyn System) -> (Vec<u8>, Flow);
}

#[cfg(test)]
mod tests {
    use super::{FolderAction, FolderItem};

    #[test]
    fn folder_menu_text_escapes_ampersands_and_shows_status() {
        let entry = |label: &str, status: &str| FolderItem {
            rank: 0,
            action: FolderAction::Open,
            label: label.into(),
            status: status.into(),
            enabled: true,
        };
        assert_eq!(entry("Jeux & stream", "").menu_text(), "Jeux && stream");
        assert_eq!(
            entry("Ouvrir Dofus", "1/2").menu_text(),
            "Ouvrir Dofus\t1/2"
        );
        assert_eq!(entry("a\tb", "").menu_text(), "a b");
    }

    #[test]
    fn folder_commands_round_trip() {
        for rank in 0..3 {
            for action in FolderAction::ALL {
                let id = action.command(0x100, rank);
                assert_eq!(
                    FolderAction::from_command(0x100, 3, id),
                    Some((rank, action))
                );
            }
        }
        assert_eq!(FolderAction::from_command(0x100, 3, 0x100 + 9), None);
        assert_eq!(FolderAction::from_command(0x100, 3, 3), None);
    }
}
