//! Placement des fenêtres d'un dossier et premier plan (#69, #160).
//!
//! Aucun hook supplémentaire : la fenêtre attendue est reconnue au message
//! `HSHELL_WINDOWCREATED` du shell hook déjà en place ; une fenêtre déjà ouverte est placée tout
//! de suite. Deux minuteurs ponctuels seulement pendant un placement (fin d'attente, seconde
//! application) ; rien au repos.

use applinker_core::placement::{Rect, WindowState};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    DISPLAY_DEVICEW, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOEXW, MonitorFromWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EDD_GET_DEVICE_INTERFACE_NAME, EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW,
    GetWindowPlacement, GetWindowRect, GetWindowThreadProcessId, HWND_TOP, IsIconic,
    IsWindowVisible, IsZoomed, KillTimer, MONITORINFOF_PRIMARY, SW_HIDE, SW_SHOWMAXIMIZED,
    SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetForegroundWindow, SetTimer, SetWindowPlacement, SetWindowPos, ShowWindow, WINDOWPLACEMENT,
    WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, PCWSTR};

use super::process::Process;
use crate::placement::{Display, Request, file_name, resolve};

/// Fin de l'attente des fenêtres d'un placement.
pub const TIMER_WAIT: usize = 2;
/// Seconde application : beaucoup d'apps restaurent leur position juste après s'être ouvertes.
pub const TIMER_AGAIN: usize = 3;
const AGAIN_MS: u32 = 1_500;

/// Fenêtre attendue.
struct Pending {
    names: Vec<String>,
    rect: Rect,
    state: WindowState,
}

/// Placements en cours ; vide au repos.
#[derive(Default)]
pub struct Placer {
    pending: Vec<Pending>,
    /// Fenêtres placées, à replacer une fois après `AGAIN_MS`.
    placed: Vec<(HWND, Rect, WindowState)>,
    /// App à mettre au premier plan quand tout est placé (#160).
    front: Option<Vec<String>>,
    displays: Vec<Display>,
}

impl Placer {
    /// Place les fenêtres demandées, puis met `front` au premier plan quand toutes sont là.
    /// Renvoie les écrans demandés mais absents (repli sur l'écran principal).
    pub fn arrange(
        &mut self,
        hwnd: HWND,
        requests: &[Request],
        front: Option<Vec<String>>,
    ) -> Vec<String> {
        self.displays = displays();
        let mut missing = Vec::new();
        let mut wait = 0;
        for request in requests {
            let Some((rect, state, absent)) = resolve(&request.placement, &self.displays) else {
                continue;
            };
            if absent {
                missing.extend(request.placement.display.clone());
            }
            let open = if request.reuse {
                windows_of(&request.names)
            } else {
                Vec::new()
            };
            if open.is_empty() {
                wait = wait.max(request.wait_ms);
                self.pending.push(Pending {
                    names: request.names.clone(),
                    rect,
                    state,
                });
            }
            for window in open {
                self.apply(window, rect, state);
            }
        }
        self.front = front;
        if self.pending.is_empty() {
            self.bring_front();
        } else {
            set_timer(hwnd, TIMER_WAIT, wait);
        }
        if !self.placed.is_empty() {
            set_timer(hwnd, TIMER_AGAIN, AGAIN_MS);
        }
        missing
    }

    /// Nouvelle fenêtre de premier niveau (shell hook) : est-ce l'une de celles attendues ?
    pub fn on_window_created(&mut self, hwnd: HWND, window: HWND) {
        if self.pending.is_empty() || !is_main_window(window) {
            return;
        }
        let Some(name) = image_name(window) else {
            return;
        };
        let Some(index) = self.pending.iter().position(|p| p.names.contains(&name)) else {
            return;
        };
        let pending = self.pending.swap_remove(index);
        self.apply(window, pending.rect, pending.state);
        set_timer(hwnd, TIMER_AGAIN, AGAIN_MS);
        if self.pending.is_empty() {
            kill_timer(hwnd, TIMER_WAIT);
            self.bring_front();
        }
    }

    /// Minuteur de placement ; `false` s'il n'est pas à nous.
    pub fn on_timer(&mut self, hwnd: HWND, id: usize) -> bool {
        match id {
            TIMER_WAIT => {
                kill_timer(hwnd, TIMER_WAIT);
                if !self.pending.is_empty() {
                    log::info!(
                        "placement : {} fenêtre(s) jamais apparue(s)",
                        self.pending.len()
                    );
                }
                self.pending.clear();
                self.bring_front();
                true
            }
            TIMER_AGAIN => {
                kill_timer(hwnd, TIMER_AGAIN);
                for (window, rect, state) in std::mem::take(&mut self.placed) {
                    place(window, rect, state, &self.displays);
                }
                if self.pending.is_empty() && self.front.is_none() {
                    self.displays = Vec::new();
                }
                true
            }
            _ => false,
        }
    }

    fn apply(&mut self, window: HWND, rect: Rect, state: WindowState) {
        place(window, rect, state, &self.displays);
        self.placed.push((window, rect, state));
    }

    /// Premier plan (#160) : activation si Windows l'accepte, sinon la fenêtre passe seulement
    /// devant les autres, sans « toujours au-dessus ».
    fn bring_front(&mut self) {
        let Some(names) = self.front.take() else {
            return;
        };
        let Some(window) = windows_of(&names).into_iter().next() else {
            return;
        };
        // SAFETY: fenêtre d'un autre processus, seulement activée ou remontée.
        unsafe {
            if !SetForegroundWindow(window).as_bool() {
                log::debug!("premier plan refusé par Windows : fenêtre remontée sans activation");
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                let _ = SetWindowPos(window, Some(HWND_TOP), 0, 0, 0, 0, flags);
            }
        }
    }
}

/// Place une fenêtre : état, puis bordures invisibles compensées pour que le cadre visible
/// occupe exactement la zone. Échoue sans bruit pour une app élevée (UIPI).
fn place(window: HWND, rect: Rect, state: WindowState, displays: &[Display]) {
    if state == WindowState::Hidden {
        // Ni zone ni écran : l'app la réaffiche elle-même depuis son icône de notification.
        // SAFETY: fenêtre d'un autre processus, seulement masquée.
        let _ = unsafe { ShowWindow(window, SW_HIDE) };
        return;
    }
    let mut placement = WINDOWPLACEMENT {
        length: u32::try_from(size_of::<WINDOWPLACEMENT>()).unwrap_or(0),
        ..WINDOWPLACEMENT::default()
    };
    // SAFETY: structure de la bonne taille.
    if unsafe { GetWindowPlacement(window, &raw mut placement) }.is_err() {
        return;
    }
    let (dx, dy) = workspace_offset(window, displays);
    placement.rcNormalPosition = RECT {
        left: rect.x - dx,
        top: rect.y - dy,
        right: rect.x + rect.w - dx,
        bottom: rect.y + rect.h - dy,
    };
    placement.showCmd = match state {
        WindowState::Normal => SW_SHOWNOACTIVATE,
        WindowState::Maximized => SW_SHOWMAXIMIZED,
        WindowState::Minimized => SW_SHOWMINNOACTIVE,
        WindowState::Hidden => SW_HIDE,
    }
    .0 as u32;
    // SAFETY: structure initialisée par GetWindowPlacement puis modifiée.
    if let Err(e) = unsafe { SetWindowPlacement(window, &raw const placement) } {
        log::debug!("placement refusé : {e}");
        return;
    }
    if state == WindowState::Normal {
        fit_visible_frame(window, rect);
    }
}

/// `SetWindowPlacement` compte en coordonnées « espace de travail » : décalées de la barre des
/// tâches de l'écran principal, sauf pour une fenêtre outil.
fn workspace_offset(window: HWND, displays: &[Display]) -> (i32, i32) {
    // SAFETY: lecture d'un style.
    let tool = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32 & WS_EX_TOOLWINDOW.0 != 0;
    let primary = displays.iter().find(|d| d.primary);
    match primary {
        Some(d) if !tool => (d.work.x - d.bounds.x, d.work.y - d.bounds.y),
        _ => (0, 0),
    }
}

fn fit_visible_frame(window: HWND, rect: Rect) {
    let mut outer = RECT::default();
    let mut visible = RECT::default();
    // SAFETY: tampons de la bonne taille.
    let read = unsafe {
        GetWindowRect(window, &raw mut outer).is_ok()
            && DwmGetWindowAttribute(
                window,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut visible).cast(),
                u32::try_from(size_of::<RECT>()).unwrap_or(0),
            )
            .is_ok()
    };
    if !read {
        return;
    }
    let (left, top) = (visible.left - outer.left, visible.top - outer.top);
    let (right, bottom) = (outer.right - visible.right, outer.bottom - visible.bottom);
    if (left, top, right, bottom) == (0, 0, 0, 0) {
        return;
    }
    // SAFETY: déplacement d'une fenêtre, sans activation ni changement d'ordre.
    let _ = unsafe {
        SetWindowPos(
            window,
            None,
            rect.x - left,
            rect.y - top,
            rect.w + left + right,
            rect.h + top + bottom,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

/// Écrans actuels, dans l'ordre de Windows.
#[must_use]
pub fn displays() -> Vec<Display> {
    extern "system" fn visit(monitor: HMONITOR, _: HDC, _: *mut RECT, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` pointe le vecteur de l'appelant, vivant pendant l'énumération.
        let found = unsafe { &mut *(lparam.0 as *mut Vec<Display>) };
        found.extend(describe(monitor));
        BOOL(1)
    }
    let mut found: Vec<Display> = Vec::new();
    // SAFETY: rappel synchrone ; `found` survit à l'appel.
    let _ =
        unsafe { EnumDisplayMonitors(None, None, Some(visit), LPARAM((&raw mut found) as isize)) };
    found
}

fn describe(monitor: HMONITOR) -> Option<Display> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = u32::try_from(size_of::<MONITORINFOEXW>()).unwrap_or(0);
    // SAFETY: MONITORINFOEXW commence par MONITORINFO ; cbSize annonce la taille étendue.
    if !unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>()) }.as_bool() {
        return None;
    }
    let device = PCWSTR(info.szDevice.as_ptr());
    let mut adapter = DISPLAY_DEVICEW {
        cb: u32::try_from(size_of::<DISPLAY_DEVICEW>()).unwrap_or(0),
        ..DISPLAY_DEVICEW::default()
    };
    // SAFETY: nom d'écran terminé par NUL ; structure de la bonne taille.
    let named =
        unsafe { EnumDisplayDevicesW(device, 0, &raw mut adapter, EDD_GET_DEVICE_INTERFACE_NAME) }
            .as_bool();
    let text = |buf: &[u16]| {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    };
    let gdi_name = text(&info.szDevice);
    let (id, name) = if named {
        (text(&adapter.DeviceID), text(&adapter.DeviceString))
    } else {
        (gdi_name.clone(), gdi_name)
    };
    let rect = |r: RECT| Rect {
        x: r.left,
        y: r.top,
        w: r.right - r.left,
        h: r.bottom - r.top,
    };
    Some(Display {
        id,
        name,
        primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        bounds: rect(info.monitorInfo.rcMonitor),
        work: rect(info.monitorInfo.rcWork),
    })
}

/// Disposition actuelle d'une app (capture) : écran, rectangle et état de sa fenêtre principale.
#[must_use]
pub fn window_layout(names: &[String]) -> Option<(Display, Rect, WindowState)> {
    let window = windows_of(names).into_iter().next()?;
    let mut outer = RECT::default();
    // SAFETY: lectures sur une fenêtre existante.
    let (zoomed, iconic) = unsafe {
        GetWindowRect(window, &raw mut outer).ok()?;
        (IsZoomed(window).as_bool(), IsIconic(window).as_bool())
    };
    // Rectangle restauré pour une fenêtre agrandie ou réduite.
    let rect = if zoomed || iconic {
        let mut placement = WINDOWPLACEMENT {
            length: u32::try_from(size_of::<WINDOWPLACEMENT>()).unwrap_or(0),
            ..WINDOWPLACEMENT::default()
        };
        // SAFETY: structure de la bonne taille.
        unsafe { GetWindowPlacement(window, &raw mut placement) }.ok()?;
        placement.rcNormalPosition
    } else {
        outer
    };
    // SAFETY: fenêtre existante ; repli sur l'écran le plus proche.
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    let display = describe(monitor)?;
    let state = if zoomed {
        WindowState::Maximized
    } else if iconic {
        WindowState::Minimized
    } else {
        WindowState::Normal
    };
    let rect = Rect {
        x: rect.left,
        y: rect.top,
        w: rect.right - rect.left,
        h: rect.bottom - rect.top,
    };
    Some((display, rect, state))
}

/// Fenêtres principales des processus portant l'un de ces noms d'image.
fn windows_of(names: &[String]) -> Vec<HWND> {
    struct Search<'a> {
        names: &'a [String],
        found: Vec<HWND>,
    }
    extern "system" fn visit(window: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` pointe la `Search` de l'appelant, vivante pendant l'énumération.
        let search = unsafe { &mut *(lparam.0 as *mut Search) };
        if is_main_window(window) && image_name(window).is_some_and(|n| search.names.contains(&n)) {
            search.found.push(window);
        }
        BOOL(1)
    }
    let mut search = Search {
        names,
        found: Vec::new(),
    };
    // SAFETY: rappel synchrone ; `search` survit à l'appel.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM((&raw mut search) as isize)) };
    search.found
}

/// Fenêtre de premier niveau visible et sans propriétaire.
fn is_main_window(window: HWND) -> bool {
    // SAFETY: lectures sur une fenêtre fournie par Windows.
    unsafe { IsWindowVisible(window).as_bool() && GetWindow(window, GW_OWNER).is_err() }
}

fn image_name(window: HWND) -> Option<String> {
    let mut pid = 0u32;
    // SAFETY: `pid` est un tampon valide.
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut pid)) };
    let image = Process::open(pid, Default::default()).ok()?.image().ok()?;
    Some(file_name(&image))
}

fn set_timer(hwnd: HWND, id: usize, ms: u32) {
    // SAFETY: fenêtre de ce thread ; un minuteur de même identifiant est remplacé.
    if unsafe { SetTimer(Some(hwnd), id, ms.max(1), None) } == 0 {
        log::warn!("minuteur de placement non armé");
    }
}

fn kill_timer(hwnd: HWND, id: usize) {
    // SAFETY: minuteur de cette fenêtre ; absent, l'appel échoue sans effet.
    let _ = unsafe { KillTimer(Some(hwnd), id) };
}
