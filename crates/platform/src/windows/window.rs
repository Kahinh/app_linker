//! Fenêtres d'app : celles que l'utilisateur voit et manipule, à l'exclusion des fenêtres
//! techniques qu'un framework garde visibles (#180).

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW, IsWindowVisible, WS_EX_APPWINDOW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

/// Fenêtre principale d'une app, selon la règle de la barre des tâches : visible, sans
/// propriétaire, et ni fenêtre d'outil ni fenêtre non activable, sauf si elle s'y déclare.
///
/// Tauri, par exemple, garde visibles des fenêtres d'outil de 16 × 16 px (instance unique,
/// boucle d'événements) : leur envoyer `WM_CLOSE` laisse l'app vivante mais figée.
pub(super) fn is_app_window(window: HWND) -> bool {
    // SAFETY: lectures sur une fenêtre fournie par Windows ; disparue, elles échouent sans effet.
    let (visible, owned, style) = unsafe {
        (
            IsWindowVisible(window).as_bool(),
            GetWindow(window, GW_OWNER).is_ok(),
            GetWindowLongW(window, GWL_EXSTYLE) as u32,
        )
    };
    visible && !owned && is_app_style(style)
}

fn is_app_style(style: u32) -> bool {
    style & WS_EX_APPWINDOW.0 != 0 || style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) == 0
}

#[cfg(test)]
mod tests {
    use super::is_app_style;

    #[test]
    fn keeps_app_windows_and_drops_framework_helpers() {
        // Styles relevés sur MapTraveller (Tauri) : fenêtre principale, puis fenêtres
        // « app.maptraveller-sic » et « Tao Thread Event Target ».
        assert!(is_app_style(0x0004_0118));
        assert!(!is_app_style(0x0808_00A0));
        assert!(is_app_style(0x0000_0100), "fenêtre ordinaire");
        assert!(is_app_style(0x0004_0080), "fenêtre d'outil déclarée app");
    }
}
