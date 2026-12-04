//! État du poste pour les conditions d'activation et raccourcis globaux (#66). Rien n'est
//! surveillé : l'environnement est relevé au déclenchement, les raccourcis arrivent en `WM_HOTKEY`.

use applinker_core::trigger::{Environment, Hotkey};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};

/// Premier identifiant de raccourci : `WM_HOTKEY` porte `HOTKEY_BASE + place`.
pub const HOTKEY_BASE: i32 = 0x100;

#[must_use]
pub fn environment() -> Environment {
    // SAFETY: fonction sans paramètre pointeur.
    let time = unsafe { GetLocalTime() };
    let mut power = SYSTEM_POWER_STATUS::default();
    // SAFETY: structure de sortie valide. État inconnu (255, ou appel en échec) : sur secteur,
    // comme un poste fixe, pour ne pas bloquer un dossier par erreur.
    let read = unsafe { GetSystemPowerStatus(&raw mut power) }.is_ok();
    // SAFETY: fonction sans paramètre pointeur.
    let displays = unsafe { GetSystemMetrics(SM_CMONITORS) };
    Environment {
        minute: time.wHour * 60 + time.wMinute,
        // `wDayOfWeek` : 0 = dimanche.
        weekday: u8::try_from((time.wDayOfWeek + 6) % 7 + 1).unwrap_or(1),
        on_ac_power: !read || power.ACLineStatus != 0,
        displays: u32::try_from(displays).unwrap_or(1),
    }
}

/// Remplace les `previous` raccourcis de la fenêtre par `hotkeys`. Renvoie la place de ceux
/// que Windows refuse (combinaison déjà prise par une autre app).
pub fn set_hotkeys(hwnd: HWND, previous: usize, hotkeys: &[Hotkey]) -> Vec<usize> {
    for place in 0..previous {
        // SAFETY: raccourci de cette fenêtre ; un identifiant inconnu fait seulement échouer l'appel.
        let _ = unsafe { UnregisterHotKey(Some(hwnd), id(place)) };
    }
    hotkeys
        .iter()
        .enumerate()
        .filter_map(|(place, key)| {
            let modifiers = HOT_KEY_MODIFIERS(key.modifiers) | MOD_NOREPEAT;
            // SAFETY: fenêtre de ce thread ; `WM_HOTKEY` lui est posté.
            let done = unsafe { RegisterHotKey(Some(hwnd), id(place), modifiers, key.key) };
            done.inspect_err(|e| log::warn!("raccourci {key} indisponible : {e}"))
                .err()
                .map(|_| place)
        })
        .collect()
}

/// Place d'un raccourci d'après l'identifiant reçu avec `WM_HOTKEY`.
#[must_use]
pub fn place_of(id: usize, count: usize) -> Option<usize> {
    id.checked_sub(HOTKEY_BASE as usize).filter(|p| *p < count)
}

fn id(place: usize) -> i32 {
    HOTKEY_BASE + i32::try_from(place).unwrap_or(0)
}
