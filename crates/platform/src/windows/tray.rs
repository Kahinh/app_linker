//! Icône de la zone de notification et menu contextuel.
//!
//! Le menu est construit à l'affichage puis détruit ; seule l'icône courante reste en mémoire.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_RESPECT_QUIET_TIME, NIIF_WARNING,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_BALLOONUSERCLICK, NIN_SELECT,
    NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    HICON, HMENU, LR_DEFAULTCOLOR, MF_CHECKED, MF_DEFAULT, MF_ENABLED, MF_GRAYED, MF_POPUP,
    MF_SEPARATOR, MF_STRING, MF_UNCHECKED, PostMessageW, SetForegroundWindow, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP, WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_NULL,
};
use windows::core::PCWSTR;

use super::Error;
use super::system::{small_icon_px, taskbar};
use crate::icons;
use crate::shell::{FolderAction, FolderOrder, ShellEvent, TrayState, TrayStatus, TrayView};

/// Message de rappel de l'icône.
pub(super) const MSG_TRAY: u32 = WM_APP + 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
/// Version du format d'icône attendue par `CreateIconFromResourceEx`.
const ICON_FORMAT: u32 = 0x0003_0000;
const CMD_OPEN: usize = 1;
const CMD_TOGGLE: usize = 2;
const CMD_QUIT: usize = 3;
/// Identifiants des profils : `CMD_PROFILE + rang`, jusqu'à `CMD_FOLDER`.
const CMD_PROFILE: usize = 0x10;
/// Identifiants des dossiers : `CMD_FOLDER + rang`.
const CMD_FOLDER: usize = 0x100;

/// Ce que demande un clic sur l'icône (NOTIFYICON_VERSION_4 : événement dans le mot bas de `lparam`).
pub(super) enum Click {
    Open,
    /// Mini-menu (#174) ; `keyboard` : ouvert au clavier, le focus va au premier bouton.
    Flyout {
        keyboard: bool,
    },
    Menu,
}

pub(super) fn click(lparam: LPARAM) -> Option<Click> {
    match (lparam.0 & 0xFFFF) as u32 {
        WM_LBUTTONDBLCLK | NIN_BALLOONUSERCLICK => Some(Click::Open),
        NIN_SELECT => Some(Click::Flyout { keyboard: false }),
        NIN_KEYSELECT => Some(Click::Flyout { keyboard: true }),
        WM_CONTEXTMENU => Some(Click::Menu),
        _ => None,
    }
}

/// Icône affichée et état correspondant.
#[derive(Default)]
pub(super) struct TrayIcon {
    icon: Option<HICON>,
    shown: Option<TrayStatus>,
}

impl TrayIcon {
    pub fn add(&mut self, hwnd: HWND, status: TrayStatus) -> Result<(), Error> {
        let icon = load_icon(status.state)?;
        let mut data = notify_data(hwnd, &status, icon);
        data.uFlags |= NIF_MESSAGE;
        data.uCallbackMessage = MSG_TRAY;
        // SAFETY: structure initialisée, valide pendant l'appel.
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &raw const data).ok()?;
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &raw const data).ok()?;
        }
        self.replace(icon);
        self.shown = Some(status);
        Ok(())
    }

    /// Après un redémarrage de l'Explorateur, l'icône est à recréer entièrement.
    pub fn readd(&mut self, hwnd: HWND, status: TrayStatus) {
        self.shown = None;
        if let Err(e) = self.add(hwnd, status) {
            log::error!("réaffichage de l'icône après redémarrage de l'Explorateur : {e}");
        }
    }

    /// Met l'icône à jour seulement si l'état affiché a changé.
    pub fn refresh(&mut self, hwnd: HWND, status: TrayStatus) {
        if self.shown.as_ref() == Some(&status) {
            return;
        }
        let state_changed = self.shown.as_ref().map(|v| v.state) != Some(status.state);
        if let Err(e) = self.modify(hwnd, status, state_changed) {
            log::error!("mise à jour de l'icône : {e}");
        }
    }

    /// Thème de la barre des tâches changé : nouvelle icône.
    pub fn reload(&mut self, hwnd: HWND, status: TrayStatus) {
        if let Err(e) = self.modify(hwnd, status, true) {
            log::error!("changement de thème de l'icône : {e}");
        }
    }

    pub fn remove(&mut self, hwnd: HWND) {
        let data = NOTIFYICONDATAW {
            cbSize: notify_size(),
            hWnd: hwnd,
            ..Default::default()
        };
        // SAFETY: structure initialisée ; un échec signifie que l'icône n'existe plus.
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &raw const data) };
        self.replace(HICON::default());
        self.icon = None;
    }

    fn modify(&mut self, hwnd: HWND, status: TrayStatus, new_icon: bool) -> Result<(), Error> {
        let icon = if new_icon {
            load_icon(status.state)?
        } else {
            self.icon.unwrap_or_default()
        };
        let data = notify_data(hwnd, &status, icon);
        // SAFETY: structure initialisée, valide pendant l'appel.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const data) }.ok()?;
        if new_icon {
            self.replace(icon);
        }
        self.shown = Some(status);
        Ok(())
    }

    fn replace(&mut self, icon: HICON) {
        if let Some(old) = self
            .icon
            .replace(icon)
            .filter(|old| *old != icon && !old.is_invalid())
        {
            // SAFETY: icône créée par `load_icon`, plus référencée par la zone de notification.
            if let Err(e) = unsafe { DestroyIcon(old) } {
                log::warn!("libération d'une icône : {e}");
            }
        }
    }
}

pub(super) fn show_menu(hwnd: HWND, view: &TrayView) -> Option<ShellEvent> {
    let chosen = match track_menu(hwnd, view) {
        Ok(id) => id,
        Err(e) => {
            log::error!("affichage du menu : {e}");
            return None;
        }
    };
    match chosen {
        CMD_OPEN => Some(ShellEvent::Open),
        CMD_TOGGLE => Some(ShellEvent::TogglePause),
        CMD_QUIT => Some(ShellEvent::Quit),
        id if (CMD_PROFILE..CMD_FOLDER).contains(&id) => view
            .profiles
            .get(id - CMD_PROFILE)
            .filter(|p| !p.active)
            .map(|p| ShellEvent::Profile(p.profile.clone())),
        id => {
            let (rank, action) = FolderAction::from_command(CMD_FOLDER, view.toggles.len(), id)?;
            let shown = view.toggles.get(rank)?;
            let order = match action {
                FolderAction::Open => FolderOrder::Open,
                FolderAction::Close => FolderOrder::Close,
                FolderAction::ToggleEnabled => FolderOrder::SetEnabled(!shown.enabled),
            };
            Some(ShellEvent::Folder {
                folder: shown.folder.clone(),
                order,
            })
        }
    }
}

fn track_menu(hwnd: HWND, view: &TrayView) -> Result<usize, Error> {
    // SAFETY: menu créé, rempli, affiché puis détruit dans cette fonction.
    unsafe {
        let menu = CreatePopupMenu()?;
        let chosen = fill_and_track(hwnd, menu, view);
        DestroyMenu(menu)?;
        chosen
    }
}

/// # Safety
/// `menu` est un menu valide, détruit par l'appelant.
unsafe fn fill_and_track(hwnd: HWND, menu: HMENU, view: &TrayView) -> Result<usize, Error> {
    let open = wide(&view.open_label);
    let toggle = wide(&view.toggle_label);
    let quit = wide(&view.quit_label);
    let mut pos = POINT::default();
    // SAFETY: tampons UTF-16 vivants jusqu'au retour de TrackPopupMenu (copiés par AppendMenuW).
    unsafe {
        AppendMenuW(
            menu,
            MF_STRING | MF_DEFAULT,
            CMD_OPEN,
            PCWSTR(open.as_ptr()),
        )?;
        append_folders(menu, view)?;
        append_profiles(menu, view)?;
        AppendMenuW(menu, MF_STRING, CMD_TOGGLE, PCWSTR(toggle.as_ptr()))?;
        AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null())?;
        AppendMenuW(menu, MF_STRING, CMD_QUIT, PCWSTR(quit.as_ptr()))?;
        GetCursorPos(&raw mut pos)?;
        // Sans premier plan, le menu ne se ferme pas quand on clique ailleurs.
        let _ = SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD,
            pos.x,
            pos.y,
            None,
            hwnd,
            None,
        );
        // Contournement documenté (KB135788) : force le retrait du premier plan.
        PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0))?;
        Ok(usize::try_from(chosen.0).unwrap_or(0))
    }
}

/// Actions directes sur les dossiers, puis le sous-menu des cases « Activé ». Le sous-menu est
/// rattaché à `menu` dès sa création : la destruction de `menu` le libère, même en cas d'erreur.
///
/// # Safety
/// `menu` est un menu valide.
unsafe fn append_folders(menu: HMENU, view: &TrayView) -> Result<(), Error> {
    if view.toggles.is_empty() {
        return Ok(());
    }
    // SAFETY: menu valide ; tampons copiés par AppendMenuW.
    unsafe {
        AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null())?;
        for item in &view.actions {
            let state = if item.enabled { MF_ENABLED } else { MF_GRAYED };
            let id = item.action.command(CMD_FOLDER, item.rank);
            let text = wide(&item.menu_text());
            AppendMenuW(menu, MF_STRING | state, id, PCWSTR(text.as_ptr()))?;
        }
        if !view.actions.is_empty() {
            AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null())?;
        }
        let sub = CreatePopupMenu()?;
        let title = wide(&view.toggles_label);
        if let Err(e) = AppendMenuW(menu, MF_POPUP, sub.0 as usize, PCWSTR(title.as_ptr())) {
            DestroyMenu(sub)?;
            return Err(e);
        }
        for (rank, toggle) in view.toggles.iter().enumerate() {
            let check = if toggle.enabled {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
            let id = FolderAction::ToggleEnabled.command(CMD_FOLDER, rank);
            let label = wide(&toggle.label.replace('&', "&&"));
            AppendMenuW(sub, MF_STRING | check, id, PCWSTR(label.as_ptr()))?;
        }
    }
    Ok(())
}

/// Sous-menu des profils, le profil actif coché (#159). Rattaché à `menu` dès sa création.
///
/// # Safety
/// `menu` est un menu valide.
unsafe fn append_profiles(menu: HMENU, view: &TrayView) -> Result<(), Error> {
    if view.profiles.is_empty() {
        return Ok(());
    }
    // SAFETY: menu valide ; tampons copiés par AppendMenuW.
    unsafe {
        if view.toggles.is_empty() {
            AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null())?;
        }
        let sub = CreatePopupMenu()?;
        let title = wide(&view.profiles_label);
        if let Err(e) = AppendMenuW(menu, MF_POPUP, sub.0 as usize, PCWSTR(title.as_ptr())) {
            DestroyMenu(sub)?;
            return Err(e);
        }
        let ids = CMD_PROFILE..CMD_FOLDER;
        for (id, profile) in ids.zip(&view.profiles) {
            let check = if profile.active {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
            let label = wide(&profile.label.replace('&', "&&"));
            AppendMenuW(sub, MF_STRING | check, id, PCWSTR(label.as_ptr()))?;
        }
    }
    Ok(())
}

fn load_icon(state: TrayState) -> Result<HICON, Error> {
    let wanted = small_icon_px();
    let size = icons::best_size(wanted);
    let png = icons::png(state, taskbar(), size);
    let px = i32::try_from(wanted).unwrap_or(16);
    // SAFETY: données PNG statiques et complètes ; format d'icône Win32.
    unsafe { CreateIconFromResourceEx(png, true, ICON_FORMAT, px, px, LR_DEFAULTCOLOR) }
}

fn notify_data(hwnd: HWND, status: &TrayStatus, icon: HICON) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: notify_size(),
        hWnd: hwnd,
        uFlags: NIF_ICON | NIF_TIP | NIF_SHOWTIP,
        hIcon: icon,
        ..Default::default()
    };
    copy_truncated(&mut data.szTip, &status.tooltip);
    data
}

/// Notification de l'icône (affichée en toast par Windows 10/11, jamais pendant les heures calmes
/// ni en plein écran).
pub(super) fn balloon(hwnd: HWND, title: &str, body: &str) {
    let mut data = NOTIFYICONDATAW {
        cbSize: notify_size(),
        hWnd: hwnd,
        uFlags: NIF_INFO,
        dwInfoFlags: NIIF_WARNING | NIIF_RESPECT_QUIET_TIME,
        ..Default::default()
    };
    copy_truncated(&mut data.szInfoTitle, title);
    copy_truncated(&mut data.szInfo, body);
    // SAFETY: structure complète, icône existante de cette fenêtre.
    if let Err(e) = unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const data) }.ok() {
        log::warn!("notification non affichée : {e}");
    }
}

fn notify_size() -> u32 {
    u32::try_from(size_of::<NOTIFYICONDATAW>()).unwrap_or_default()
}

pub(super) fn is_theme_change(lparam: LPARAM) -> bool {
    if lparam.0 == 0 {
        return false;
    }
    // SAFETY: pour WM_SETTINGCHANGE, un lparam non nul pointe une chaîne UTF-16 terminée par NUL.
    let area = unsafe { PCWSTR(lparam.0 as *const u16).to_string() };
    area.is_ok_and(|a| a == "ImmersiveColorSet")
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_truncated(dst: &mut [u16], s: &str) {
    let max = dst.len() - 1;
    for (slot, unit) in dst.iter_mut().zip(s.encode_utf16().take(max)) {
        *slot = unit;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::{SIZES, Taskbar};
    use crate::shell::TrayState;

    #[test]
    fn every_icon_loads_at_every_size() {
        for state in [TrayState::Active, TrayState::Paused, TrayState::Error] {
            for taskbar in [Taskbar::Light, Taskbar::Dark] {
                for size in SIZES {
                    let px = i32::try_from(size).unwrap_or(16);
                    let png = icons::png(state, taskbar, size);
                    // SAFETY: données PNG statiques ; icône détruite aussitôt.
                    let icon = unsafe {
                        CreateIconFromResourceEx(png, true, ICON_FORMAT, px, px, LR_DEFAULTCOLOR)
                    };
                    assert!(icon.is_ok(), "{state:?} {taskbar:?} {size}");
                    if let Ok(icon) = icon {
                        // SAFETY: icône créée ci-dessus.
                        assert!(unsafe { DestroyIcon(icon) }.is_ok());
                    }
                }
            }
        }
    }

    #[test]
    fn tooltip_is_truncated_and_nul_terminated() {
        let mut tip = [0u16; 8];
        copy_truncated(&mut tip, "App Linker — suspendu");
        assert_eq!(tip[7], 0);
        assert_eq!(String::from_utf16_lossy(&tip[..7]), "App Lin");
    }
}
