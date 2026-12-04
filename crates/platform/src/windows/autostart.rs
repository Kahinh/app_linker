//! Démarrage avec Windows par `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (sans droits d'administrateur).

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::Error;
use crate::autostart::{Autostart, VALUE_NAME, approval_blocks, command_line};

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const APPROVED: PCWSTR =
    w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");

/// Aligne l'entrée de démarrage sur le réglage ; n'écrit que si elle diffère
/// (chemin changé après une mise à jour, réglage modifié).
///
/// # Errors
/// Accès au registre impossible.
pub fn sync_autostart(enabled: bool, exe: &str) -> Result<Autostart, Error> {
    let name = HSTRING::from(VALUE_NAME);
    if !enabled {
        // SAFETY: clé et nom terminés par NUL.
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, &name) };
        ok_or_missing(status)?;
        return Ok(Autostart::Off);
    }
    let wanted = command_line(exe);
    if read_string(RUN, &name)?.as_deref() != Some(wanted.as_str()) {
        write_string(RUN, &name, &wanted)?;
    }
    Ok(if user_blocked(&name)? {
        Autostart::BlockedByUser
    } else {
        Autostart::On
    })
}

/// Désinstallation : retire l'entrée de démarrage et le choix mémorisé par Windows pour elle.
///
/// # Errors
/// Accès au registre impossible (une entrée absente n'est pas une erreur).
pub fn remove_autostart() -> Result<(), Error> {
    let name = HSTRING::from(VALUE_NAME);
    for key in [RUN, APPROVED] {
        // SAFETY: clé et nom terminés par NUL.
        ok_or_missing(unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, &name) })?;
    }
    Ok(())
}

fn user_blocked(name: &HSTRING) -> Result<bool, Error> {
    let mut data = [0u8; 12];
    let mut size = u32::try_from(data.len()).unwrap_or(12);
    // SAFETY: tampon de `size` octets ; une valeur plus longue renvoie ERROR_MORE_DATA sans écrire au-delà.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            APPROVED,
            name,
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(false);
    }
    status.ok()?;
    let len = usize::try_from(size).unwrap_or(0).min(data.len());
    Ok(approval_blocks(&data[..len]))
}

fn read_string(key: PCWSTR, name: &HSTRING) -> Result<Option<String>, Error> {
    let mut buf = [0u16; 1024];
    let mut size = u32::try_from(size_of_val(&buf)).unwrap_or(0);
    // SAFETY: tampon de `size` octets ; RRF_RT_REG_SZ garantit une chaîne terminée par NUL.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND => Ok(None),
        // Valeur trop longue ou d'un autre type : ce n'est pas la nôtre, elle sera remplacée.
        s if s.is_err() => Ok(Some(String::new())),
        _ => {
            let units = usize::try_from(size).unwrap_or(0) / 2;
            let text = &buf[..units.min(buf.len())];
            let end = text.iter().position(|&u| u == 0).unwrap_or(text.len());
            Ok(Some(String::from_utf16_lossy(&text[..end])))
        }
    }
}

fn write_string(key: PCWSTR, name: &HSTRING, value: &str) -> Result<(), Error> {
    let data: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = u32::try_from(data.len() * 2)
        .map_err(|_| Error::from(windows::Win32::Foundation::E_INVALIDARG))?;
    // SAFETY: `data` est une chaîne UTF-16 terminée par NUL de `bytes` octets.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            REG_SZ.0,
            Some(data.as_ptr().cast()),
            bytes,
        )
    };
    status.ok()
}

fn ok_or_missing(status: WIN32_ERROR) -> Result<(), Error> {
    if status == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        status.ok()
    }
}
