//! Contrat entre la boucle de messages Windows et le résident.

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
}

/// Événement remonté par la boucle de messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellEvent {
    /// Double-clic, Entrée sur l'icône, « Ouvrir » ou seconde exécution du programme.
    Open,
    /// « Suspendre » / « Reprendre ».
    TogglePause,
    /// « Quitter ».
    Quit,
}

/// Suite à donner après un événement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Continue,
    Exit,
}

/// Le résident, vu par la boucle de messages.
pub trait ShellHandler {
    fn view(&self) -> TrayView;
    fn on_event(&mut self, event: ShellEvent) -> Flow;
}
