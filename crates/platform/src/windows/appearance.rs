//! Lecture de l'apparence de Windows (registre, version) : à la demande, jamais surveillée.

use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW};
use windows::core::w;

use crate::appearance::{Accent, WINDOWS_11_BUILD};

/// Accent système, ou `None` si la palette est absente (l'interface garde celui des tokens).
#[must_use]
pub fn system_accent() -> Option<Accent> {
    let mut palette = [0u8; 32];
    let mut size = u32::try_from(palette.len()).unwrap_or(32);
    // SAFETY: tampon de 32 octets dont la taille est transmise ; valeur binaire attendue.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent"),
            w!("AccentPalette"),
            RRF_RT_REG_BINARY,
            None,
            Some(palette.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if status.is_err() {
        return None;
    }
    Accent::from_palette(&palette[..usize::try_from(size).unwrap_or(0).min(palette.len())])
}

/// Mica est disponible (Windows 11).
#[must_use]
pub fn supports_mica() -> bool {
    super::system::build_number() >= WINDOWS_11_BUILD
}
