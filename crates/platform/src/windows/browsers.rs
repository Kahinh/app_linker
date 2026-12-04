//! Navigateurs installés et ouverture des liens (#46). Registre lu à la demande, jamais surveillé.

use applinker_core::LaunchTarget;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ,
    RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

use super::launch::{LaunchError, launch};
use crate::links::{self, Batch, Browser, Outcome, Request};

const CLIENTS: &str = r"SOFTWARE\Clients\StartMenuInternet";

/// Navigateurs déclarés à Windows (utilisateur puis machine), sans doublon.
#[must_use]
pub fn installed_browsers() -> Vec<Browser> {
    let mut found: Vec<Browser> = Vec::new();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for id in subkeys(root, CLIENTS) {
            if found.iter().any(|b| b.id.eq_ignore_ascii_case(&id)) {
                continue;
            }
            let key = format!(r"{CLIENTS}\{id}");
            let command = read_string(root, &format!(r"{key}\shell\open\command"), None);
            let Some(exe) = command.as_deref().and_then(links::exe_of_command) else {
                continue;
            };
            let name = read_string(root, &key, None).unwrap_or_else(|| id.clone());
            found.push(Browser { id, name, exe });
        }
    }
    found
}

/// Exécutable du navigateur par défaut (gestionnaire de `https`), s'il est connu.
#[must_use]
pub fn default_browser_exe() -> Option<String> {
    const ASSOCIATION: &str =
        r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https";
    // `UserChoiceLatest` remplace `UserChoice` sur les Windows 11 récents.
    let prog_id = ["UserChoiceLatest", "UserChoice"]
        .iter()
        .find_map(|choice| {
            read_string(
                HKEY_CURRENT_USER,
                &format!(r"{ASSOCIATION}\{choice}"),
                Some("ProgId"),
            )
        })?;
    let command = read_string(
        HKEY_CLASSES_ROOT,
        &format!(r"{prog_id}\shell\open\command"),
        None,
    )?;
    links::exe_of_command(&command)
}

/// Ouvre les liens : une fenêtre par navigateur, un onglet par lien.
#[must_use]
pub fn open_links(requests: &[Request<'_>], dedicated: bool) -> Outcome {
    let (batches, missing) = links::plan(
        requests,
        &installed_browsers(),
        default_browser_exe().as_deref(),
    );
    let failure = batches
        .iter()
        .filter_map(|batch| open_batch(batch, dedicated).err())
        .map(|e| e.to_string())
        .next();
    let browsers = batches.iter().filter_map(|b| b.exe.clone()).collect();
    Outcome {
        missing,
        failure,
        browsers,
    }
}

fn open_batch(batch: &Batch, dedicated: bool) -> Result<(), LaunchError> {
    match &batch.exe {
        Some(exe) => {
            let args = links::arguments(links::family(exe), &batch.urls, dedicated);
            let target = LaunchTarget::Exe {
                exe: exe.clone(),
                args,
                working_dir: None,
            };
            launch(&target, false).map(|_| ())
        }
        // Chaque adresse par son gestionnaire (règle R-L1 vérifiée par `launch`).
        None => batch
            .urls
            .iter()
            .try_for_each(|uri| launch(&LaunchTarget::Uri { uri: uri.clone() }, false).map(|_| ())),
    }
}

fn subkeys(root: HKEY, path: &str) -> Vec<String> {
    let mut key = HKEY::default();
    // SAFETY: chemin valide pendant l'appel ; la clé ouverte est fermée ci-dessous.
    if unsafe { RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &raw mut key) }
        != ERROR_SUCCESS
    {
        return Vec::new();
    }
    let mut names = Vec::new();
    for index in 0.. {
        let mut buf = [0u16; 256];
        let mut len = u32::try_from(buf.len()).unwrap_or(0);
        // SAFETY: tampon de `len` caractères ; clé ouverte ci-dessus.
        let status = unsafe {
            RegEnumKeyExW(
                key,
                index,
                Some(PWSTR(buf.as_mut_ptr())),
                &raw mut len,
                None,
                None,
                None,
                None,
            )
        };
        if status != ERROR_SUCCESS {
            break;
        }
        let len = usize::try_from(len).unwrap_or(0).min(buf.len());
        names.push(String::from_utf16_lossy(&buf[..len]));
    }
    // SAFETY: clé ouverte par RegOpenKeyExW, fermée une fois.
    let _ = unsafe { RegCloseKey(key) };
    names
}

/// Valeur texte (`None` : valeur par défaut de la clé).
fn read_string(root: HKEY, key: &str, name: Option<&str>) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut size = u32::try_from(size_of_val(&buf)).unwrap_or(0);
    let name = name.map(HSTRING::from);
    // SAFETY: tampon de `size` octets ; RRF_RT_REG_SZ garantit une chaîne terminée par NUL.
    let status = unsafe {
        RegGetValueW(
            root,
            &HSTRING::from(key),
            name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr())),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let units = usize::try_from(size).unwrap_or(0) / 2;
    let text = &buf[..units.min(buf.len())];
    let end = text.iter().position(|&u| u == 0).unwrap_or(text.len());
    Some(String::from_utf16_lossy(&text[..end])).filter(|s| !s.is_empty())
}
