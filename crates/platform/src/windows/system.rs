//! Réglages système lus ponctuellement : thème de la barre des tâches, langue, échelle.

use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetSystemMetricsForDpi,
    SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::SM_CXSMICON;
use windows::core::w;

use crate::icons::Taskbar;

/// Icônes nettes à toutes les échelles ; à appeler avant de créer la moindre fenêtre.
pub fn use_per_monitor_dpi() {
    // SAFETY: constante documentée ; échoue sans effet si la sensibilité est déjà fixée.
    let result =
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    if let Err(e) = result {
        log::debug!("sensibilité DPI déjà fixée : {e}");
    }
}

/// Langue d'affichage de Windows : français ou non.
#[must_use]
pub fn prefers_french() -> bool {
    const LANG_FRENCH: u16 = 0x0C;
    // SAFETY: fonction sans paramètre.
    let lang = unsafe { GetUserDefaultUILanguage() };
    lang & 0x3FF == LANG_FRENCH
}

/// Thème de la barre des tâches (clé lue à la demande, jamais surveillée).
pub(super) fn taskbar() -> Taskbar {
    let mut value = 0u32;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(4);
    // SAFETY: tampon de 4 octets pour une valeur DWORD, taille transmise.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&raw mut size),
        )
    };
    // Valeur absente (Windows 10 ancien) : barre sombre, le défaut historique.
    if status.is_ok() && value == 1 {
        Taskbar::Light
    } else {
        Taskbar::Dark
    }
}

/// Taille en pixels d'une petite icône à l'échelle actuelle.
pub(super) fn small_icon_px() -> u32 {
    // SAFETY: fonctions sans pointeur.
    let px = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()) };
    u32::try_from(px).unwrap_or(16)
}
