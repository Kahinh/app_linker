//! Fenêtre cachée, icône de notification et boucle de messages du résident.
//!
//! Aucun minuteur : le thread dort dans `GetMessageW` jusqu'au prochain message.
//! Le menu est construit à l'affichage puis détruit ; seule l'icône courante reste en mémoire.

use std::cell::Cell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetCursorPos,
    GetMessageW, GetWindowLongPtrW, HICON, HMENU, LR_DEFAULTCOLOR, MF_DEFAULT, MF_SEPARATOR,
    MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW,
    SetForegroundWindow, SetWindowLongPtrW, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP,
    WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_NULL, WM_SETTINGCHANGE, WNDCLASSEXW, WS_EX_TOOLWINDOW,
    WS_POPUP,
};
use windows::core::{PCWSTR, w};

use super::system::{small_icon_px, taskbar};
use super::{Error, MSG_OPEN, WINDOW_CLASS};
use crate::icons;
use crate::shell::{Flow, ShellEvent, ShellHandler, TrayView};

const MSG_TRAY: u32 = WM_APP + 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
/// Version du format d'icône attendue par `CreateIconFromResourceEx`.
const ICON_FORMAT: u32 = 0x0003_0000;
const CMD_OPEN: usize = 1;
const CMD_TOGGLE: usize = 2;
const CMD_QUIT: usize = 3;

/// État accessible depuis la procédure de fenêtre.
struct Context<'a> {
    handler: &'a mut dyn ShellHandler,
    taskbar_created: u32,
    icon: Option<HICON>,
    shown: Option<TrayView>,
}

/// Crée l'icône et traite les messages jusqu'à « Quitter ».
///
/// # Errors
/// Création de la fenêtre impossible ou boucle de messages en échec.
pub fn run(handler: &mut dyn ShellHandler) -> Result<(), Error> {
    let hwnd = create_window()?;
    // SAFETY: nom constant terminé par NUL.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    let mut ctx = Context {
        handler,
        taskbar_created,
        icon: None,
        shown: None,
    };
    let ptr: *mut Context = &raw mut ctx;
    // SAFETY: `ctx` vit jusqu'à la fin de cette fonction et n'est plus accédé que par `ptr` ;
    // le pointeur est retiré avant sa destruction et la fenêtre n'est utilisée que sur ce thread.
    unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize) };
    // À l'ouverture de session, la barre des tâches peut ne pas être prête : l'icône sera
    // ajoutée à la réception de `TaskbarCreated`, la surveillance continue en attendant.
    if let Err(e) = with_context(ptr, |ctx| add_icon(hwnd, ctx)) {
        log::warn!("zone de notification indisponible, icône différée : {e}");
    }
    let result = pump();
    with_context(ptr, |ctx| remove_icon(hwnd, ctx));
    // SAFETY: on retire le pointeur avant que `ctx` ne soit détruit.
    unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
    // SAFETY: fenêtre créée par ce thread.
    if let Err(e) = unsafe { DestroyWindow(hwnd) } {
        log::warn!("destruction de la fenêtre : {e}");
    }
    result
}

fn create_window() -> Result<HWND, Error> {
    // SAFETY: module courant.
    let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }?.into();
    let class = WNDCLASSEXW {
        cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or_default(),
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        lpszClassName: WINDOW_CLASS,
        ..Default::default()
    };
    // SAFETY: structure initialisée, nom de classe statique.
    if unsafe { RegisterClassExW(&raw const class) } == 0 {
        return Err(Error::from_thread());
    }
    // Fenêtre de premier niveau jamais affichée (et non « message-only ») : seules celles-ci
    // reçoivent `TaskbarCreated` après un redémarrage de l'Explorateur.
    // SAFETY: classe enregistrée ci-dessus ; aucun paramètre de création.
    unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            WINDOW_CLASS,
            w!("App Linker"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }
}

fn pump() -> Result<(), Error> {
    let mut msg = MSG::default();
    loop {
        // SAFETY: `msg` est un tampon valide ; toutes les fenêtres du thread.
        let status = unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0;
        match status {
            0 => return Ok(()),
            -1 => return Err(Error::from_thread()),
            _ => {
                // SAFETY: message reçu de GetMessageW. Pas de TranslateMessage : aucune saisie clavier.
                unsafe { DispatchMessageW(&raw const msg) };
            }
        }
    }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: lecture du pointeur posé par `run` sur ce thread (nul hors de sa durée de vie).
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut Context;
    if ptr.is_null() || BUSY.get() {
        // SAFETY: transmission inchangée des paramètres reçus.
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let event = match (msg, tray_event(msg, lparam)) {
        (MSG_OPEN, _) => Some(ShellEvent::Open),
        (_, Some(WM_LBUTTONDBLCLK | NIN_KEYSELECT)) => Some(ShellEvent::Open),
        (_, Some(WM_CONTEXTMENU)) => {
            // Le menu a sa propre boucle modale, qui rappelle cette procédure :
            // aucune référence à `Context` n'est tenue pendant son affichage.
            let view = with_context(ptr, |ctx| ctx.handler.view());
            show_menu(hwnd, &view)
        }
        _ => None,
    };
    with_context(ptr, |ctx| {
        if let Some(event) = event {
            dispatch(hwnd, ctx, event);
        } else if msg == ctx.taskbar_created {
            ctx.shown = None;
            if let Err(e) = add_icon(hwnd, ctx) {
                log::error!("réaffichage de l'icône après redémarrage de l'Explorateur : {e}");
            }
        } else if msg == WM_SETTINGCHANGE && is_theme_change(lparam) {
            reload_icon(hwnd, ctx);
        }
    });
    // SAFETY: transmission inchangée ; sans effet pour nos messages privés.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

thread_local! {
    /// Vrai pendant qu'un traitement tient `Context` : un message reçu de façon réentrante
    /// (envoi synchrone pendant `Shell_NotifyIconW`) est alors laissé au traitement par défaut.
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

fn with_context<T>(ptr: *mut Context, f: impl FnOnce(&mut Context) -> T) -> T {
    BUSY.set(true);
    // SAFETY: `ptr` non nul, posé par `run` ; `BUSY` garantit l'absence d'autre référence vivante.
    let result = f(unsafe { &mut *ptr });
    BUSY.set(false);
    result
}

/// Avec NOTIFYICON_VERSION_4, l'événement de l'icône est dans le mot bas de `lparam`.
fn tray_event(msg: u32, lparam: LPARAM) -> Option<u32> {
    (msg == MSG_TRAY).then_some((lparam.0 & 0xFFFF) as u32)
}

fn dispatch(hwnd: HWND, ctx: &mut Context, event: ShellEvent) {
    match ctx.handler.on_event(event) {
        // SAFETY: fin de la boucle de messages de ce thread.
        Flow::Exit => unsafe { PostQuitMessage(0) },
        Flow::Continue => refresh(hwnd, ctx),
    }
}

fn show_menu(hwnd: HWND, view: &TrayView) -> Option<ShellEvent> {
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
        _ => None,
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

fn add_icon(hwnd: HWND, ctx: &mut Context) -> Result<(), Error> {
    let view = ctx.handler.view();
    let icon = load_icon(&view)?;
    let mut data = notify_data(hwnd, &view, icon);
    data.uFlags |= NIF_MESSAGE;
    data.uCallbackMessage = MSG_TRAY;
    // SAFETY: structure initialisée, valide pendant l'appel.
    unsafe {
        Shell_NotifyIconW(NIM_ADD, &raw const data).ok()?;
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &raw const data).ok()?;
    }
    replace_icon(ctx, icon);
    ctx.shown = Some(view);
    Ok(())
}

/// Met l'icône à jour seulement si l'état affiché a changé.
fn refresh(hwnd: HWND, ctx: &mut Context) {
    let view = ctx.handler.view();
    if ctx.shown.as_ref() == Some(&view) {
        return;
    }
    let state_changed = ctx.shown.as_ref().map(|v| v.state) != Some(view.state);
    if let Err(e) = modify(hwnd, ctx, &view, state_changed) {
        log::error!("mise à jour de l'icône : {e}");
    }
}

fn reload_icon(hwnd: HWND, ctx: &mut Context) {
    let view = ctx.handler.view();
    if let Err(e) = modify(hwnd, ctx, &view, true) {
        log::error!("changement de thème de l'icône : {e}");
    }
}

fn modify(hwnd: HWND, ctx: &mut Context, view: &TrayView, new_icon: bool) -> Result<(), Error> {
    let icon = if new_icon {
        load_icon(view)?
    } else {
        ctx.icon.unwrap_or_default()
    };
    let data = notify_data(hwnd, view, icon);
    // SAFETY: structure initialisée, valide pendant l'appel.
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const data) }.ok()?;
    if new_icon {
        replace_icon(ctx, icon);
    }
    ctx.shown = Some(view.clone());
    Ok(())
}

fn remove_icon(hwnd: HWND, ctx: &mut Context) {
    let data = NOTIFYICONDATAW {
        cbSize: notify_size(),
        hWnd: hwnd,
        ..Default::default()
    };
    // SAFETY: structure initialisée ; un échec signifie que l'icône n'existe plus.
    let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &raw const data) };
    replace_icon(ctx, HICON::default());
    ctx.icon = None;
}

fn replace_icon(ctx: &mut Context, icon: HICON) {
    if let Some(old) = ctx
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

fn load_icon(view: &TrayView) -> Result<HICON, Error> {
    let wanted = small_icon_px();
    let size = icons::best_size(wanted);
    let png = icons::png(view.state, taskbar(), size);
    let px = i32::try_from(wanted).unwrap_or(16);
    // SAFETY: données PNG statiques et complètes ; format d'icône Win32.
    unsafe { CreateIconFromResourceEx(png, true, ICON_FORMAT, px, px, LR_DEFAULTCOLOR) }
}

fn notify_data(hwnd: HWND, view: &TrayView, icon: HICON) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: notify_size(),
        hWnd: hwnd,
        uFlags: NIF_ICON | NIF_TIP | NIF_SHOWTIP,
        hIcon: icon,
        ..Default::default()
    };
    copy_truncated(&mut data.szTip, &view.tooltip);
    data
}

fn notify_size() -> u32 {
    u32::try_from(size_of::<NOTIFYICONDATAW>()).unwrap_or_default()
}

fn is_theme_change(lparam: LPARAM) -> bool {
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
