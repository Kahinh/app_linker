//! Réglages système lus ponctuellement : thème de la barre des tâches, langue, échelle.

use windows::Win32::Foundation::POINT;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    ProcessPowerThrottling, SetProcessInformation, SetProcessWorkingSetSize,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, GetDpiForSystem,
    GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MessageBoxW,
    SM_CXSMICON,
};
use windows::core::{HSTRING, w};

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

/// Question Oui/Non bloquante, « Non » par défaut (ex. à la désinstallation).
#[must_use]
pub fn confirm(title: &str, text: &str) -> bool {
    let style = MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND | MB_TOPMOST;
    // SAFETY: chaînes HSTRING vivantes pendant l'appel ; aucune fenêtre propriétaire.
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(title), style) == IDYES }
}

/// Numéro de build de Windows (0 s'il est illisible). `GetVersionEx` ment sans manifeste :
/// la valeur du registre est fiable et ne demande aucun droit.
#[must_use]
pub fn build_number() -> u32 {
    let mut text = [0u16; 16];
    let mut size = u32::try_from(size_of_val(&text)).unwrap_or(32);
    // SAFETY: tampon UTF-16 dont la taille en octets est transmise ; chaîne terminée par la fonction.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if status.is_err() {
        return 0;
    }
    let len = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..len]).parse().unwrap_or(0)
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
    // Valeur absente (Windows 10 ancien) : barre sombre, le défaut historique.
    if personalize_flag(w!("SystemUsesLightTheme")) == Some(true) {
        Taskbar::Light
    } else {
        Taskbar::Dark
    }
}

/// Thème des applications (clair par défaut si la valeur manque), lu à la demande.
pub(super) fn apps_use_dark_theme() -> bool {
    personalize_flag(w!("AppsUseLightTheme")) == Some(false)
}

fn personalize_flag(name: windows::core::PCWSTR) -> Option<bool> {
    let mut value = 0u32;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(4);
    // SAFETY: tampon de 4 octets pour une valeur DWORD, taille transmise ; nom constant.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            name,
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&raw mut size),
        )
    };
    status.is_ok().then_some(value != 0)
}

/// Taille en pixels d'une petite icône à l'échelle actuelle.
/// Taille d'une petite icône à l'échelle actuelle de l'écran principal (celui de la zone de
/// notification) ; contrairement à `GetDpiForSystem`, suit un changement d'échelle sans fermer
/// la session.
pub(super) fn small_icon_px() -> u32 {
    let dpi = primary_dpi();
    // SAFETY: fonction sans pointeur.
    let px = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) };
    u32::try_from(px).unwrap_or(16)
}

fn primary_dpi() -> u32 {
    let (mut x, mut y) = (0, 0);
    // SAFETY: l'écran principal existe toujours (MONITOR_DEFAULTTOPRIMARY) ; sorties locales.
    let read = unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut x, &raw mut y)
    };
    match read {
        Ok(()) if x > 0 => x,
        // SAFETY: fonction sans pointeur.
        _ => unsafe { GetDpiForSystem() },
    }
}

/// Mode efficacité (EcoQoS) : le résident, qui ne fait que réagir, accepte d'être planifié sur
/// les cœurs économes, à fréquence réduite. Sa classe de priorité ne change pas : abaissée, elle
/// serait héritée par les apps qu'il lance. L'état EcoQoS, lui, n'est pas hérité (testé).
pub fn use_efficiency_mode() {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    };
    // SAFETY: pseudo-handle du processus courant ; structure et taille cohérentes.
    let result = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&raw const state).cast(),
            u32::try_from(size_of_val(&state)).unwrap_or(12),
        )
    };
    if let Err(e) = result {
        log::debug!("mode efficacité indisponible : {e}");
    }
}

/// Rend au système les pages touchées au démarrage (lecture de la configuration, instantané des
/// processus, icône) : elles reviennent à la demande, depuis la mémoire de réserve, si besoin.
pub fn trim_working_set() {
    // SAFETY: pseudo-handle du processus courant ; `usize::MAX` deux fois = vider l'ensemble de travail.
    if let Err(e) = unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) }
    {
        log::debug!("ensemble de travail conservé : {e}");
    }
}
