//! Lancement d'une app : exécutable (`CreateProcessW`, R-P4), URI ou app du Store (`ShellExecuteExW`).
//! Jamais d'élévation (R-P3).

use std::fmt;
use std::path::Path;

use applinker_core::LaunchTarget;
use applinker_core::engine::ProcessInfo;
use applinker_core::validate::{is_allowed_uri, is_rooted_windows_path, is_valid_aumid};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_DIRECTORY, ERROR_ELEVATION_REQUIRED,
    ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, WIN32_ERROR,
};
use windows::Win32::System::Threading::{
    CREATE_DEFAULT_ERROR_MODE, CreateProcessW, PROCESS_INFORMATION, STARTF_USESHOWWINDOW,
    STARTUPINFOW,
};
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, SW_SHOWNORMAL,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use super::process::Process;
use crate::cmdline;

/// Échec de lancement, avec un message pour l'utilisateur.
#[derive(Debug)]
pub enum LaunchError {
    NotFound,
    /// L'app exige des droits d'administrateur : App Linker ne les demande jamais.
    ElevationRequired,
    AccessDenied,
    /// Adresse refusée par la règle R-L1.
    UnsafeUri,
    /// Chemin encore relatif une fois les variables développées (variable inconnue, #141).
    UnresolvedPath,
    Other(windows::core::Error),
}

impl fmt::Display for LaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("programme introuvable"),
            Self::ElevationRequired => f.write_str("droits d'administrateur requis"),
            Self::AccessDenied => f.write_str("accès refusé"),
            Self::UnsafeUri => f.write_str("adresse refusée"),
            Self::UnresolvedPath => {
                f.write_str("chemin incomplet (variable d'environnement inconnue ?)")
            }
            Self::Other(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LaunchError {}

impl From<windows::core::Error> for LaunchError {
    fn from(e: windows::core::Error) -> Self {
        match WIN32_ERROR::from_error(&e) {
            Some(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND | ERROR_DIRECTORY) => Self::NotFound,
            Some(ERROR_ELEVATION_REQUIRED) => Self::ElevationRequired,
            Some(ERROR_ACCESS_DENIED) => Self::AccessDenied,
            _ => Self::Other(e),
        }
    }
}

/// Lance la cible. Pour un exécutable, renvoie l'identité du processus créé ;
/// pour une URI ou une app du Store, le processus réel sera observé par la surveillance.
///
/// # Errors
/// Voir [`LaunchError`].
pub fn launch(target: &LaunchTarget, minimized: bool) -> Result<Option<ProcessInfo>, LaunchError> {
    match target {
        LaunchTarget::Exe {
            exe,
            args,
            working_dir,
        } => launch_exe(exe, args, working_dir.as_deref(), minimized).map(Some),
        LaunchTarget::Uri { uri } if !is_allowed_uri(uri) => Err(LaunchError::UnsafeUri),
        LaunchTarget::Uri { uri } => shell_open(uri, minimized).map(|()| None),
        LaunchTarget::Aumid { aumid } if !is_valid_aumid(aumid) => Err(LaunchError::UnsafeUri),
        LaunchTarget::Aumid { aumid } => {
            shell_open(&format!(r"shell:AppsFolder\{aumid}"), minimized).map(|()| None)
        }
    }
}

fn launch_exe(
    exe: &str,
    args: &[String],
    working_dir: Option<&str>,
    minimized: bool,
) -> Result<ProcessInfo, LaunchError> {
    let working_dir = working_dir.filter(|d| !d.trim().is_empty());
    // Revalidé après expansion : jamais de résolution depuis le dossier du résident.
    if !is_rooted_windows_path(exe) || working_dir.is_some_and(|d| !is_rooted_windows_path(d)) {
        return Err(LaunchError::UnresolvedPath);
    }
    let mut line: Vec<u16> = cmdline::build(exe, args)
        .encode_utf16()
        .chain([0])
        .collect();
    // Par défaut, le dossier de l'exécutable : beaucoup d'apps y cherchent leurs fichiers.
    let dir = working_dir.map(str::to_owned).or_else(|| {
        Path::new(exe)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
    });
    let created = create_process(exe, &mut line, dir.as_deref(), show(minimized))?;
    let process = Process::from_owned(created.hProcess);
    Ok(process.info(created.dwProcessId)?)
}

/// Lance un programme d'App Linker (interface, Explorateur) au premier plan, sans en suivre
/// le processus. Remplace `std::process::Command`, dont la gestion de l'environnement et des
/// flux standard pèserait ~30 Ko dans le résident.
///
/// # Errors
/// Chemin relatif ou création du processus refusée.
pub fn spawn(exe: &str, args: &[String]) -> Result<(), LaunchError> {
    if !is_rooted_windows_path(exe) {
        return Err(LaunchError::UnresolvedPath);
    }
    let mut line: Vec<u16> = cmdline::build(exe, args)
        .encode_utf16()
        .chain([0])
        .collect();
    let created = create_process(exe, &mut line, None, SW_SHOWNORMAL.0)?;
    // SAFETY: handle renvoyé par CreateProcessW, plus utilisé.
    let _ = unsafe { CloseHandle(created.hProcess) };
    Ok(())
}

/// `CreateProcessW` sans recherche dans le PATH ni handle hérité ; le handle de thread est
/// fermé, celui du processus rendu à l'appelant.
fn create_process(
    exe: &str,
    line: &mut [u16],
    dir: Option<&str>,
    show: i32,
) -> Result<PROCESS_INFORMATION, LaunchError> {
    let dir = dir.map(HSTRING::from);
    let startup = STARTUPINFOW {
        cb: u32::try_from(size_of::<STARTUPINFOW>()).unwrap_or(0),
        dwFlags: STARTF_USESHOWWINDOW,
        wShowWindow: u16::try_from(show).unwrap_or(1),
        ..Default::default()
    };
    let mut created = PROCESS_INFORMATION::default();
    // SAFETY: chemin explicite (pas de recherche dans le PATH), ligne de commande modifiable
    // terminée par NUL, structures initialisées ; aucun handle hérité.
    unsafe {
        CreateProcessW(
            &HSTRING::from(exe),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_DEFAULT_ERROR_MODE,
            None,
            dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
            &raw const startup,
            &raw mut created,
        )
    }?;
    // SAFETY: handle de thread renvoyé par CreateProcessW, inutile ici.
    let _ = unsafe { CloseHandle(created.hThread) };
    Ok(created)
}

fn shell_open(target: &str, minimized: bool) -> Result<(), LaunchError> {
    let file = HSTRING::from(target);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: u32::try_from(size_of::<SHELLEXECUTEINFOW>()).unwrap_or(0),
        // Pas de boîte de dialogue d'erreur : l'échec est remonté et notifié par App Linker.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("open"),
        lpFile: PCWSTR(file.as_ptr()),
        nShow: show(minimized),
        ..Default::default()
    };
    // SAFETY: structure initialisée, chaînes vivantes pendant l'appel.
    unsafe { ShellExecuteExW(&raw mut info) }?;
    Ok(())
}

/// Jamais d'activation : l'utilisateur garde le focus sur l'app qu'il vient d'ouvrir (#57).
/// Windows le garantit déjà en partie (un processus d'arrière-plan ne donne pas le premier
/// plan à ce qu'il lance) ; l'état demandé le rend explicite pour la première fenêtre.
fn show(minimized: bool) -> i32 {
    if minimized {
        SW_SHOWMINNOACTIVE.0
    } else {
        SW_SHOWNOACTIVATE.0
    }
}
