//! Identité, fermeture et énumération des processus (règles R-P1 à R-P3 de `docs/security.md`).

use applinker_core::engine::{ProcessInfo, ProcessKey};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW,
    TerminateProcess,
};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetWindow, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
    WM_CLOSE,
};
use windows::core::{BOOL, PWSTR};

use super::Error;
use super::window::is_app_window;
use crate::tree;

/// Handle de processus possédé, fermé à la destruction.
#[derive(Debug)]
pub(crate) struct Process(HANDLE);

impl Process {
    /// # Errors
    /// Processus terminé, ou inaccessible (processus élevé, autre session).
    pub fn open(pid: u32, access: PROCESS_ACCESS_RIGHTS) -> Result<Self, Error> {
        // SAFETY: appel sans pointeur ; le handle renvoyé est possédé par `Process`.
        let handle =
            unsafe { OpenProcess(access | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }?;
        Ok(Self(handle))
    }

    /// Prend possession d'un handle obtenu ailleurs (`CreateProcessW`).
    pub(super) fn from_owned(handle: HANDLE) -> Self {
        Self(handle)
    }

    pub fn handle(&self) -> HANDLE {
        self.0
    }

    /// Identité complète : PID, date de création, chemin de l'image.
    ///
    /// # Errors
    /// Informations illisibles (processus en cours d'arrêt).
    pub fn info(&self, pid: u32) -> Result<ProcessInfo, Error> {
        self.info_with(pid, self.image()?)
    }

    /// Identité complète, l'image étant déjà lue.
    ///
    /// # Errors
    /// Date de création illisible (processus en cours d'arrêt).
    pub fn info_with(&self, pid: u32, image: String) -> Result<ProcessInfo, Error> {
        Ok(ProcessInfo {
            key: ProcessKey {
                pid,
                created: self.created()?,
            },
            image,
        })
    }

    pub fn image(&self) -> Result<String, Error> {
        let mut buf = [0u16; 1024];
        let mut len = u32::try_from(buf.len()).unwrap_or(0);
        // SAFETY: tampon de `len` caractères ; `len` reçoit la longueur écrite.
        unsafe {
            QueryFullProcessImageNameW(
                self.0,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &raw mut len,
            )
        }?;
        let len = usize::try_from(len).unwrap_or(0).min(buf.len());
        Ok(String::from_utf16_lossy(&buf[..len]))
    }

    fn created(&self) -> Result<u64, Error> {
        let (mut created, mut exited, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        // SAFETY: quatre structures FILETIME valides et distinctes.
        unsafe {
            GetProcessTimes(
                self.0,
                &raw mut created,
                &raw mut exited,
                &raw mut kernel,
                &raw mut user,
            )
        }?;
        Ok(u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime))
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: handle possédé, fermé une seule fois.
        if let Err(e) = unsafe { CloseHandle(self.0) } {
            log::warn!("fermeture d'un handle de processus : {e}");
        }
    }
}

/// Ouvre le processus seulement s'il est toujours celui attendu (PID réutilisable, R-P1).
///
/// # Errors
/// Accès refusé à un processus pourtant présent.
pub(crate) fn verify(
    expected: &ProcessInfo,
    access: PROCESS_ACCESS_RIGHTS,
) -> Result<Option<Process>, Error> {
    let Ok(process) = Process::open(expected.key.pid, access) else {
        return Ok(None); // déjà terminé
    };
    let actual = process.info(expected.key.pid)?;
    let same = actual.key == expected.key && actual.image.eq_ignore_ascii_case(&expected.image);
    Ok(same.then_some(process))
}

/// Résultat d'une demande de fermeture propre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseRequest {
    /// `WM_CLOSE` envoyé à ce nombre de fenêtres principales.
    Sent(usize),
    /// Aucune fenêtre visible : fermeture propre impossible.
    NoWindow,
    /// Le processus n'est plus celui attendu (terminé ou PID réutilisé) : rien n'a été fait.
    Gone,
}

/// Demande poliment la fermeture : `WM_CLOSE` aux fenêtres d'app du processus, comme un clic
/// sur leur croix. Ses fenêtres techniques n'en reçoivent jamais (#180).
///
/// # Errors
/// Processus présent mais inaccessible.
pub fn request_close(expected: &ProcessInfo) -> Result<CloseRequest, Error> {
    // Handle gardé jusqu'aux envois : tant qu'il est ouvert, Windows ne réattribue pas ce PID à
    // un autre processus, qui recevrait sinon `WM_CLOSE` (audit #128).
    let Some(_held) = verify(expected, PROCESS_ACCESS_RIGHTS(0))? else {
        return Ok(CloseRequest::Gone);
    };
    let windows = main_windows(expected.key.pid);
    for hwnd in &windows {
        // SAFETY: message sans pointeur ; une fenêtre disparue fait seulement échouer l'envoi.
        if let Err(e) = unsafe { PostMessageW(Some(*hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) } {
            log::debug!("WM_CLOSE non envoyé : {e}");
        }
    }
    Ok(if windows.is_empty() {
        CloseRequest::NoWindow
    } else {
        CloseRequest::Sent(windows.len())
    })
}

/// Processus propriétaire d'une fenêtre, avec son identité complète.
pub(super) fn window_owner(window: HWND) -> Option<ProcessInfo> {
    let pid = window_pid(window)?;
    Process::open(pid, PROCESS_ACCESS_RIGHTS(0))
        .and_then(|p| p.info(pid))
        .ok()
}

/// `WM_CLOSE` à une fenêtre précise, seulement si elle existe encore et appartient toujours à
/// `owner` (même PID, même date de création, même image) : une fenêtre déjà fermée par
/// l'utilisateur, ou un handle réattribué, ne reçoit rien. Renvoie `true` si la demande est partie.
pub(super) fn close_window(window: HWND, owner: &ProcessInfo) -> bool {
    // Handle gardé jusqu'à l'envoi : le PID ne peut pas être réattribué entre-temps.
    let Ok(Some(_held)) = verify(owner, PROCESS_ACCESS_RIGHTS(0)) else {
        return false;
    };
    if window_pid(window) != Some(owner.key.pid) {
        return false;
    }
    // SAFETY: message sans pointeur ; une fenêtre disparue fait seulement échouer l'envoi.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()
}

/// PID du propriétaire d'une fenêtre ; `None` si elle n'existe plus.
fn window_pid(window: HWND) -> Option<u32> {
    let mut pid = 0u32;
    // SAFETY: `pid` est un tampon valide ; une fenêtre détruite renvoie 0.
    let thread = unsafe { GetWindowThreadProcessId(window, Some(&raw mut pid)) };
    (thread != 0 && pid != 0).then_some(pid)
}

/// L'app attend une réponse de l'utilisateur : boîte de dialogue visible (« Enregistrer les
/// modifications ? ») ou fenêtre principale désactivée par une fenêtre modale. On ne l'arrête
/// pas : ce serait perdre ce qu'elle propose d'enregistrer.
pub(super) fn is_asking_user(pid: u32) -> bool {
    struct Search {
        pid: u32,
        asking: bool,
    }
    extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` pointe la `Search` de l'appelant, vivante pendant EnumWindows.
        let search = unsafe { &mut *(lparam.0 as *mut Search) };
        if window_pid(hwnd) != Some(search.pid) {
            return BOOL(1);
        }
        // SAFETY: lectures sur une fenêtre fournie par EnumWindows.
        let (dialog, blocked) = unsafe {
            let visible = IsWindowVisible(hwnd).as_bool();
            (
                visible && GetWindow(hwnd, GW_OWNER).is_ok(),
                is_app_window(hwnd) && !IsWindowEnabled(hwnd).as_bool(),
            )
        };
        search.asking = dialog || blocked;
        BOOL::from(!search.asking)
    }
    let mut search = Search { pid, asking: false };
    // SAFETY: rappel synchrone ; `search` survit à l'appel. Interrompue dès la réponse trouvée,
    // l'énumération « échoue » sans conséquence.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM((&raw mut search) as isize)) };
    search.asking
}

/// Arrêt forcé, après vérification d'identité. L'appelant garantit R-P2
/// (`forceKill` actif et instance ouverte par App Linker).
///
/// # Errors
/// Accès refusé ou arrêt impossible.
pub fn terminate(expected: &ProcessInfo) -> Result<bool, Error> {
    let Some(process) = verify(expected, PROCESS_TERMINATE)? else {
        return Ok(false);
    };
    // SAFETY: handle valide ouvert avec PROCESS_TERMINATE.
    unsafe { TerminateProcess(process.handle(), 1) }?;
    Ok(true)
}

/// Fenêtres d'app d'un processus ([`is_app_window`]).
fn main_windows(pid: u32) -> Vec<HWND> {
    struct Search {
        pid: u32,
        found: Vec<HWND>,
    }
    extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` pointe la `Search` de l'appelant, vivante pendant EnumWindows.
        let search = unsafe { &mut *(lparam.0 as *mut Search) };
        let mut pid = 0u32;
        // SAFETY: fenêtre fournie par EnumWindows ; `pid` est un tampon valide.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
        if pid == search.pid && is_app_window(hwnd) {
            search.found.push(hwnd);
        }
        BOOL(1)
    }
    let mut search = Search {
        pid,
        found: Vec::new(),
    };
    // SAFETY: rappel synchrone ; `search` survit à l'appel.
    if let Err(e) = unsafe { EnumWindows(Some(visit), LPARAM((&raw mut search) as isize)) } {
        log::debug!("énumération des fenêtres : {e}");
    }
    search.found
}

/// Processus en cours dont le nom d'image passe `keep` (nom seul, ex. `Dofus.exe`),
/// avec leur identité complète. Seule la racine d'une app multi-processus est rendue.
/// Les processus inaccessibles sont ignorés.
///
/// # Errors
/// Instantané impossible.
pub fn snapshot(keep: impl Fn(&str) -> bool) -> Result<Vec<ProcessInfo>, Error> {
    let found = tree::roots(list(keep)?)
        .into_iter()
        .filter_map(|e| {
            let info = Process::open(e.pid, PROCESS_ACCESS_RIGHTS(0)).and_then(|p| p.info(e.pid));
            info.map_err(|err| log::debug!("{} ({}) inaccessible : {err}", e.name, e.pid))
                .ok()
        })
        .collect();
    Ok(found)
}

/// `pid` est un processus enfant d'une app multi-processus (parent de même nom d'image) :
/// comme dans [`snapshot`], seule la racine compte. En cas de doute, il est gardé.
pub(super) fn is_child_process(pid: u32, name: &str) -> bool {
    let Ok(entries) = list(|n| n.eq_ignore_ascii_case(name)) else {
        return false;
    };
    entries
        .iter()
        .find(|e| e.pid == pid)
        .is_some_and(|e| tree::is_child(e, &entries))
}

/// Processus en cours dont le nom d'image passe `keep`, sans les ouvrir.
fn list(keep: impl Fn(&str) -> bool) -> Result<Vec<tree::Entry>, Error> {
    // SAFETY: instantané des processus, handle possédé par `Process` (fermé par Drop).
    let snap = Process::from_owned(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }?);
    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).unwrap_or(0),
        ..Default::default()
    };
    let mut found = Vec::new();
    // SAFETY: `entry` initialisée avec sa taille ; handle d'instantané valide.
    let mut more = unsafe { Process32FirstW(snap.handle(), &raw mut entry) }.is_ok();
    while more {
        let len = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
        if keep(&name) {
            found.push(tree::Entry {
                pid: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                name,
            });
        }
        // SAFETY: mêmes invariants que Process32FirstW.
        more = unsafe { Process32NextW(snap.handle(), &raw mut entry) }.is_ok();
    }
    Ok(found)
}
