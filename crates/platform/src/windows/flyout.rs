//! Fenêtre du mini-menu (#174), dessinée en GDI par le résident : créée au clic sur l'icône,
//! détruite dès qu'elle perd le focus. Aucun minuteur, aucune animation.
//!
//! Son état vit dans la fenêtre elle-même ; les actions sont remises à la fenêtre du résident
//! par un message posté (jamais d'appel direct), pour rester hors de ses traitements.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleBitmap,
    CreateCompatibleDC, CreateFontW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET,
    DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW, EndPaint, FW_NORMAL, FW_SEMIBOLD, GetDC,
    GetMonitorInfoW, GetStockObject, GetTextExtentPoint32W, HDC, HFONT, HGDIOBJ, InvalidateRect,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, NULL_BRUSH, OUT_DEFAULT_PRECIS,
    PAINTSTRUCT, PS_SOLID, Polygon, ReleaseDC, RoundRect, SRCCOPY, SelectObject, SetBkMode,
    SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_ESCAPE, VK_RETURN,
    VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::{NOTIFYICONIDENTIFIER, SHDefExtractIconW, Shell_NotifyIconGetRect};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CS_DROPSHADOW, CreatePopupMenu, CreateWindowExW, DI_NORMAL, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DrawIconEx, GWLP_USERDATA, GetCursorPos,
    GetWindowLongPtrW, HICON, IDC_ARROW, IDC_HAND, IMAGE_ICON, IsWindow, LR_DEFAULTCOLOR,
    LoadCursorW, LoadImageW, MF_CHECKED, MF_STRING, MF_UNCHECKED, PostMessageW, RegisterClassExW,
    SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOZORDER, SetCursor, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WA_INACTIVE,
    WM_ACTIVATE, WM_APP, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCDESTROY, WM_PAINT,
    WM_SETCURSOR, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use super::system::{apps_use_dark_theme, build_number};
use crate::appearance::WINDOWS_11_BUILD;
use crate::flyout::{
    FlyoutRow, FlyoutView, Font, Layout, Rect, RowAction, RowLayout, Target, Tone, place, scale,
};
use crate::palette::{DARK, LIGHT, Palette};
use crate::shell::{FolderOrder, ShellEvent};

/// Posté à la fenêtre du résident : des événements attendent dans [`take_events`].
pub(super) const MSG_FLYOUT: u32 = WM_APP + 6;
const CLASS: PCWSTR = w!("AppLinker.Flyout");
/// Groupe d'icônes de l'exe (`MAKEINTRESOURCE`, voir `crates/daemon/build.rs`).
const LOGO_ID: usize = 1;
/// `WM_MOUSELEAVE` (déclaré dans `Win32_UI_Controls`, fonctionnalité non activée).
const WM_MOUSELEAVE: u32 = 0x02A3;
/// Clic sur l'icône qui a fait perdre le focus au mini-menu : il ne doit pas le rouvrir.
const REOPEN_GUARD_MS: u64 = 400;

thread_local! {
    static EVENTS: RefCell<VecDeque<ShellEvent>> = const { RefCell::new(VecDeque::new()) };
    static CLOSED_AT: Cell<u64> = const { Cell::new(0) };
}

/// Événements choisis dans le mini-menu depuis le dernier appel.
pub(super) fn take_events() -> Vec<ShellEvent> {
    EVENTS.with_borrow_mut(|queue| queue.drain(..).collect())
}

/// Le mini-menu vient de se fermer (le clic sur l'icône qui suit ne le rouvre pas).
pub(super) fn just_closed(now: u64) -> bool {
    now.saturating_sub(CLOSED_AT.get()) < REOPEN_GUARD_MS
}

/// Ouvre le mini-menu près de l'icône de `owner`. `keyboard` : le focus va au premier bouton.
pub(super) fn show(owner: HWND, view: FlyoutView, keyboard: bool) -> Option<HWND> {
    let spot = Spot::near_icon(owner);
    let state = State::new(owner, view, spot, keyboard);
    let (x, y) = state.position();
    let (w, h) = (state.layout.width, state.layout.height);
    register_class();
    // SAFETY: module courant ; classe enregistrée ; état transféré à la fenêtre ci-dessous.
    let hwnd = unsafe {
        let instance = GetModuleHandleW(PCWSTR::null()).ok()?;
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS,
            w!("App Linker"),
            WS_POPUP,
            x,
            y,
            w,
            h,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
    .inspect_err(|e| log::error!("mini-menu non créé : {e}"))
    .ok()?;
    let boxed = Box::into_raw(Box::new(RefCell::new(state)));
    // SAFETY: pointeur repris et libéré à WM_NCDESTROY ; fenêtre de ce thread.
    unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, boxed as isize) };
    decorate(hwnd);
    // SAFETY: fenêtre créée ci-dessus ; le premier plan est accordé après un clic sur l'icône.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = SetForegroundWindow(hwnd);
    }
    Some(hwnd)
}

/// Nouveau contenu (après un événement) : taille et position recalculées, puis redessin.
pub(super) fn update(hwnd: HWND, view: FlyoutView) {
    let Some(cell) = state_of(hwnd) else {
        return;
    };
    let Ok(mut state) = cell.try_borrow_mut() else {
        return;
    };
    // La plupart des événements (processus étrangers aux dossiers) ne changent rien à l'affichage.
    if state.view == view {
        return;
    }
    state.set_view(view);
    let (x, y) = state.position();
    let (w, h) = (state.layout.width, state.layout.height);
    drop(state);
    // SAFETY: fenêtre vivante de ce thread ; aucun emprunt de l'état pendant les appels.
    unsafe {
        let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

pub(super) fn close(hwnd: HWND) {
    // SAFETY: fenêtre de ce thread ; une fenêtre déjà détruite fait seulement échouer l'appel.
    unsafe {
        if IsWindow(Some(hwnd)).as_bool() {
            let _ = DestroyWindow(hwnd);
        }
    }
}

pub(super) fn is_open(hwnd: HWND) -> bool {
    // SAFETY: simple vérification de handle.
    unsafe { IsWindow(Some(hwnd)) }.as_bool()
}

/// Où s'ouvre le mini-menu : écran, zone de travail, icône et échelle.
#[derive(Clone, Copy)]
struct Spot {
    work: Rect,
    screen: Rect,
    anchor: Rect,
    dpi: u32,
}

impl Spot {
    fn near_icon(owner: HWND) -> Self {
        let id = NOTIFYICONIDENTIFIER {
            cbSize: u32::try_from(size_of::<NOTIFYICONIDENTIFIER>()).unwrap_or_default(),
            hWnd: owner,
            ..Default::default()
        };
        // SAFETY: structure initialisée ; icône ajoutée par `tray` (identifiant 0).
        let anchor = unsafe { Shell_NotifyIconGetRect(&raw const id) }.unwrap_or_else(|_| {
            let mut p = POINT::default();
            // SAFETY: sortie locale.
            let _ = unsafe { GetCursorPos(&raw mut p) };
            RECT {
                left: p.x,
                top: p.y,
                right: p.x + 1,
                bottom: p.y + 1,
            }
        });
        let mut info = MONITORINFO {
            cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or_default(),
            ..Default::default()
        };
        let (mut dpi, mut unused) = (96, 96);
        // SAFETY: rectangle local ; l'écran le plus proche existe toujours ; sorties locales.
        unsafe {
            let monitor = MonitorFromRect(&raw const anchor, MONITOR_DEFAULTTONEAREST);
            let _ = GetMonitorInfoW(monitor, &raw mut info);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi, &raw mut unused);
        }
        Self {
            work: rect(info.rcWork),
            screen: rect(info.rcMonitor),
            anchor: rect(anchor),
            dpi: dpi.max(96),
        }
    }
}

fn rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

fn win_rect(r: Rect) -> RECT {
    RECT {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}

/// Polices aux tailles de l'échelle, libérées avec l'état.
struct Fonts {
    strong: HFONT,
    caption: HFONT,
    small: HFONT,
    mono: HFONT,
}

impl Fonts {
    fn new(dpi: u32) -> Self {
        let face = if build_number() >= WINDOWS_11_BUILD {
            w!("Segoe UI Variable Text")
        } else {
            w!("Segoe UI")
        };
        let font = |px: i32, weight: i32, face: PCWSTR| {
            // SAFETY: paramètres constants, nom terminé par NUL.
            unsafe {
                CreateFontW(
                    -scale(px, dpi),
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY,
                    0,
                    face,
                )
            }
        };
        let (normal, semibold) = (FW_NORMAL.0 as i32, FW_SEMIBOLD.0 as i32);
        Self {
            strong: font(13, semibold, face),
            caption: font(12, normal, face),
            small: font(11, semibold, face),
            mono: font(11, normal, w!("Consolas")),
        }
    }

    fn get(&self, font: Font) -> HFONT {
        match font {
            Font::Strong => self.strong,
            Font::Caption => self.caption,
            Font::Small => self.small,
            Font::Mono => self.mono,
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for font in [self.strong, self.caption, self.small, self.mono] {
            // SAFETY: polices créées par `Fonts::new`, plus sélectionnées dans aucun contexte.
            let _ = unsafe { DeleteObject(font.into()) };
        }
    }
}

struct State {
    owner: HWND,
    view: FlyoutView,
    spot: Spot,
    fonts: Fonts,
    layout: Layout,
    colors: Palette,
    logo: Option<HICON>,
    /// Icônes des exécutables, par chemin, le temps de l'affichage.
    icons: HashMap<String, Option<HICON>>,
    hover: Option<Target>,
    /// Cible choisie au clavier (rang dans `layout.targets()`), entourée.
    focus: Option<usize>,
    tracking: bool,
}

impl State {
    fn new(owner: HWND, view: FlyoutView, spot: Spot, keyboard: bool) -> Self {
        let fonts = Fonts::new(spot.dpi);
        let layout = measure_layout(&view, spot.dpi, &fonts);
        let mut colors = if apps_use_dark_theme() { DARK } else { LIGHT };
        if let Some(accent) = super::system_accent() {
            let hex = if colors == DARK {
                accent.dark
            } else {
                accent.light
            };
            if let Ok(c) = u32::from_str_radix(hex.trim_start_matches('#'), 16) {
                colors.accent_default = c;
            }
        }
        let size = scale(28, spot.dpi);
        let mut state = Self {
            owner,
            view,
            spot,
            fonts,
            layout,
            colors,
            logo: load_logo(size),
            icons: HashMap::new(),
            hover: None,
            focus: keyboard.then_some(0),
            tracking: false,
        };
        state.load_icons();
        state
    }

    fn set_view(&mut self, view: FlyoutView) {
        self.view = view;
        self.layout = measure_layout(&self.view, self.spot.dpi, &self.fonts);
        let count = self.layout.targets().len();
        self.focus = self.focus.map(|f| f.min(count.saturating_sub(1)));
        self.load_icons();
    }

    fn position(&self) -> (i32, i32) {
        let size = (self.layout.width, self.layout.height);
        let s = self.spot;
        place(s.work, s.screen, s.anchor, size, scale(12, s.dpi))
    }

    fn load_icons(&mut self) {
        let size = scale(22, self.spot.dpi);
        for exe in self
            .view
            .rows
            .iter()
            .flat_map(|r| &r.apps)
            .filter_map(|a| a.exe.clone())
        {
            self.icons
                .entry(exe)
                .or_insert_with_key(|exe| exe_icon(exe, size));
        }
    }

    fn targets(&self) -> Vec<(Target, Rect)> {
        self.layout.targets()
    }

    /// Action d'une cible, remise au résident ; `true` si le mini-menu doit se fermer.
    fn activate(&self, hwnd: HWND, target: Target) -> bool {
        let event = match target {
            Target::Pause => Some(ShellEvent::TogglePause),
            Target::OpenApp => Some(ShellEvent::Open),
            Target::Profiles => self.pick_profile(hwnd),
            Target::Row(i) => self.view.rows.get(i).filter(|r| r.enabled).and_then(|row| {
                let order = match row.action? {
                    RowAction::Open => FolderOrder::Open,
                    RowAction::Close => FolderOrder::Close,
                };
                Some(ShellEvent::Folder {
                    folder: row.folder.clone(),
                    order,
                })
            }),
        };
        let Some(event) = event else {
            return false;
        };
        EVENTS.with_borrow_mut(|queue| queue.push_back(event));
        // SAFETY: fenêtre du résident, vivante tant que le mini-menu existe.
        if let Err(e) = unsafe { PostMessageW(Some(self.owner), MSG_FLYOUT, WPARAM(0), LPARAM(0)) }
        {
            log::error!("action du mini-menu non transmise : {e}");
        }
        target == Target::OpenApp
    }

    /// Menu des profils sous le bouton ; le profil actif est coché.
    fn pick_profile(&self, hwnd: HWND) -> Option<ShellEvent> {
        let profiles = self.view.profiles.as_ref()?;
        let button = self.layout.profiles?;
        let mut origin = POINT {
            x: button.x,
            y: button.bottom(),
        };
        // SAFETY: point local converti depuis la zone cliente de cette fenêtre.
        let _ = unsafe { windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &raw mut origin) };
        // SAFETY: menu créé, rempli, affiché puis détruit ici ; tampons copiés par AppendMenuW.
        let chosen = unsafe {
            let menu = CreatePopupMenu().ok()?;
            for (i, item) in profiles.items.iter().enumerate() {
                let check = if item.active {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
                let label = wide(&item.label.replace('&', "&&"));
                let _ = AppendMenuW(menu, MF_STRING | check, i + 1, PCWSTR(label.as_ptr()));
            }
            let id = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_RETURNCMD,
                origin.x,
                origin.y,
                None,
                hwnd,
                None,
            );
            let _ = DestroyMenu(menu);
            usize::try_from(id.0).unwrap_or(0)
        };
        let item = profiles.items.get(chosen.checked_sub(1)?)?;
        (!item.active).then(|| ShellEvent::Profile(item.profile.clone()))
    }
}

impl Drop for State {
    fn drop(&mut self) {
        for icon in self
            .logo
            .into_iter()
            .chain(self.icons.values().flatten().copied())
        {
            // SAFETY: icônes créées pour cet affichage, plus dessinées.
            let _ = unsafe { DestroyIcon(icon) };
        }
    }
}

fn measure_layout(view: &FlyoutView, dpi: u32, fonts: &Fonts) -> Layout {
    // SAFETY: contexte de l'écran, rendu à la fin de la mesure.
    let dc = unsafe { GetDC(None) };
    let measure = |text: &str, font: Font| {
        let text = wide_text(text);
        let mut size = SIZE::default();
        // SAFETY: contexte valide ; police vivante, désélectionnée ensuite.
        unsafe {
            let old = SelectObject(dc, fonts.get(font).into());
            let _ = GetTextExtentPoint32W(dc, &text, &raw mut size);
            SelectObject(dc, old);
        }
        size.cx
    };
    let layout = Layout::new(view, dpi, &measure);
    // SAFETY: contexte obtenu ci-dessus.
    unsafe { ReleaseDC(None, dc) };
    layout
}

/// Icône de l'application intégrée à l'exe (groupe 1, voir `crates/daemon/build.rs`).
fn load_logo(size: i32) -> Option<HICON> {
    // SAFETY: module courant ; ressource numérique ; une absence renvoie une erreur.
    unsafe {
        let module = GetModuleHandleW(PCWSTR::null()).ok()?;
        LoadImageW(
            Some(module.into()),
            PCWSTR(std::ptr::without_provenance(LOGO_ID)),
            IMAGE_ICON,
            size,
            size,
            LR_DEFAULTCOLOR,
        )
        .ok()
        .map(|h| HICON(h.0))
    }
}

fn exe_icon(exe: &str, size: i32) -> Option<HICON> {
    let path = wide(exe);
    let px = u32::try_from(size).unwrap_or(32);
    let mut icon = HICON::default();
    // SAFETY: chemin terminé par NUL ; seule la grande icône est demandée, à la taille voulue.
    let found = unsafe {
        SHDefExtractIconW(
            PCWSTR(path.as_ptr()),
            0,
            0,
            Some(&raw mut icon),
            None,
            px | (px << 16),
        )
    };
    (found.is_ok() && !icon.is_invalid()).then_some(icon)
}

fn decorate(hwnd: HWND) {
    if build_number() < WINDOWS_11_BUILD {
        return;
    }
    let round = DWMWCP_ROUND;
    // SAFETY: attributs documentés, valeurs locales de la taille transmise.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const round).cast(),
            u32::try_from(size_of_val(&round)).unwrap_or(4),
        );
    }
    if let Some(cell) = state_of(hwnd)
        && let Ok(state) = cell.try_borrow()
    {
        let border = colorref(state.colors.stroke_card);
        // SAFETY: idem.
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                (&raw const border).cast(),
                u32::try_from(size_of_val(&border)).unwrap_or(4),
            );
        }
    }
}

fn register_class() {
    // SAFETY: module courant ; curseur système.
    let class = unsafe {
        WNDCLASSEXW {
            cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or_default(),
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(wndproc),
            hInstance: GetModuleHandleW(PCWSTR::null()).unwrap_or_default().into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        }
    };
    // SAFETY: structure initialisée ; une classe déjà enregistrée fait seulement échouer l'appel.
    unsafe { RegisterClassExW(&raw const class) };
}

fn state_of<'a>(hwnd: HWND) -> Option<&'a RefCell<State>> {
    // SAFETY: pointeur posé par `show`, nul avant et après la vie de l'état.
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<State>;
    // SAFETY: non nul : boîte vivante jusqu'à WM_NCDESTROY, sur ce seul thread.
    (!ptr.is_null()).then(|| unsafe { &*ptr })
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            return LRESULT(0);
        }
        WM_ACTIVATE if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE => close(hwnd),
        WM_MOUSEMOVE => on_move(hwnd, lparam),
        WM_MOUSELEAVE => set_hover(hwnd, None, false),
        WM_LBUTTONUP => {
            let target = state_of(hwnd).and_then(|c| {
                c.try_borrow()
                    .ok()
                    .and_then(|s| s.layout.hit(x_of(lparam), y_of(lparam)))
            });
            activate(hwnd, target);
        }
        WM_SETCURSOR if hovering(hwnd) => {
            // SAFETY: curseur système partagé.
            unsafe { SetCursor(LoadCursorW(None, IDC_HAND).ok()) };
            return LRESULT(1);
        }
        WM_KEYDOWN => on_key(hwnd, wparam),
        WM_NCDESTROY => {
            // SAFETY: fonction sans paramètre.
            CLOSED_AT.set(unsafe { windows::Win32::System::SystemInformation::GetTickCount64() });
            // SAFETY: reprise de la boîte posée par `show`, une seule fois ; le pointeur est effacé.
            unsafe {
                let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut RefCell<State>;
                if !ptr.is_null() {
                    drop(Box::from_raw(ptr));
                }
            }
        }
        _ => {}
    }
    // SAFETY: transmission inchangée.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn x_of(lparam: LPARAM) -> i32 {
    i32::from((lparam.0 & 0xFFFF) as u16 as i16)
}

fn y_of(lparam: LPARAM) -> i32 {
    i32::from(((lparam.0 >> 16) & 0xFFFF) as u16 as i16)
}

fn hovering(hwnd: HWND) -> bool {
    state_of(hwnd).is_some_and(|c| c.try_borrow().is_ok_and(|s| s.hover.is_some()))
}

fn on_move(hwnd: HWND, lparam: LPARAM) {
    let Some(target) = state_of(hwnd).map(|c| {
        c.try_borrow()
            .ok()
            .and_then(|s| s.layout.hit(x_of(lparam), y_of(lparam)))
    }) else {
        return;
    };
    set_hover(hwnd, target, true);
}

fn set_hover(hwnd: HWND, target: Option<Target>, inside: bool) {
    let Some(cell) = state_of(hwnd) else {
        return;
    };
    let Ok(mut state) = cell.try_borrow_mut() else {
        return;
    };
    let track = inside && !state.tracking;
    state.tracking = inside;
    let changed = state.hover != target;
    state.hover = target;
    drop(state);
    if track {
        let mut event = TRACKMOUSEEVENT {
            cbSize: u32::try_from(size_of::<TRACKMOUSEEVENT>()).unwrap_or_default(),
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        // SAFETY: structure locale ; demande une seule notification WM_MOUSELEAVE.
        let _ = unsafe { TrackMouseEvent(&raw mut event) };
    }
    if changed {
        // SAFETY: fenêtre de ce thread.
        let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
    }
}

fn activate(hwnd: HWND, target: Option<Target>) {
    let Some(target) = target else {
        return;
    };
    let Some(cell) = state_of(hwnd) else {
        return;
    };
    // Emprunt partagé : le menu des profils pompe des messages, qui ne modifient pas l'état.
    let close_now = cell
        .try_borrow()
        .is_ok_and(|state| state.activate(hwnd, target));
    if close_now {
        close(hwnd);
    }
}

fn on_key(hwnd: HWND, wparam: WPARAM) {
    let key = u16::try_from(wparam.0).unwrap_or_default();
    if key == VK_ESCAPE.0 {
        close(hwnd);
        return;
    }
    let Some(cell) = state_of(hwnd) else {
        return;
    };
    if key == VK_RETURN.0 || key == VK_SPACE.0 {
        let target = cell.try_borrow().ok().and_then(|s| {
            let focus = s.focus?;
            s.targets().get(focus).map(|(t, _)| *t)
        });
        activate(hwnd, target);
        return;
    }
    // SAFETY: lecture de l'état d'une touche pour ce thread.
    let back =
        key == VK_UP.0 || (key == VK_TAB.0 && unsafe { GetKeyState(i32::from(VK_SHIFT.0)) } < 0);
    if !(back || key == VK_DOWN.0 || key == VK_TAB.0) {
        return;
    }
    let Ok(mut state) = cell.try_borrow_mut() else {
        return;
    };
    let count = state.targets().len();
    if count == 0 {
        return;
    }
    state.focus = Some(match (state.focus, back) {
        (None, false) => 0,
        (None, true) => count - 1,
        (Some(f), false) => (f + 1) % count,
        (Some(f), true) => (f + count - 1) % count,
    });
    drop(state);
    // SAFETY: fenêtre de ce thread.
    let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
}

fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    // SAFETY: fenêtre de ce thread ; BeginPaint/EndPaint appariés.
    let dc = unsafe { BeginPaint(hwnd, &raw mut ps) };
    if let Some(cell) = state_of(hwnd)
        && let Ok(state) = cell.try_borrow()
    {
        let (w, h) = (state.layout.width, state.layout.height);
        // SAFETY: tampon hors écran de la taille de la fenêtre, libéré ici ; recopie en une fois.
        unsafe {
            let memory = CreateCompatibleDC(Some(dc));
            let bitmap = CreateCompatibleBitmap(dc, w, h);
            let old = SelectObject(memory, bitmap.into());
            Painter {
                dc: memory,
                state: &state,
            }
            .draw();
            let _ = BitBlt(dc, 0, 0, w, h, Some(memory), 0, 0, SRCCOPY);
            SelectObject(memory, old);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
        }
    }
    // SAFETY: apparié à BeginPaint.
    let _ = unsafe { EndPaint(hwnd, &raw const ps) };
}

#[derive(Clone, Copy)]
enum Paint {
    Fill(u32),
    /// Couleur et épaisseur du trait.
    Stroke(u32, i32),
}

/// Dessin du mini-menu dans un contexte hors écran.
struct Painter<'a> {
    dc: HDC,
    state: &'a State,
}

impl Painter<'_> {
    fn draw(&self) {
        let (l, c) = (&self.state.layout, &self.state.colors);
        let whole = Rect::new(0, 0, l.width, l.height);
        self.fill(whole, c.bg_layer, 0);
        if build_number() < WINDOWS_11_BUILD {
            // Sans coins ni bordure DWM (Windows 10) : un filet dessiné.
            self.frame(whole, c.stroke_card, 0);
        }
        self.header();
        self.folders();
        self.footer();
        self.focus_ring();
    }

    fn header(&self) {
        let (view, l, c) = (&self.state.view, &self.state.layout, &self.state.colors);
        let s = |v: i32| l.scale(v);
        match self.state.logo {
            Some(icon) => self.icon(icon, l.logo),
            None => self.fill(l.logo, c.accent_default, s(8)),
        }
        self.text(l.title, &view.title, Font::Strong, c.fg_primary);
        let dot = s(6);
        let mid = l.status.y + (l.status.h - dot) / 2;
        let color = tone(c, view.status_tone).0;
        self.fill(Rect::new(l.status.x, mid, dot, dot), color, dot);
        let status = shift(l.status, dot + s(6));
        self.text(status, &view.status, Font::Caption, c.fg_secondary);
        self.pause_button(view.paused);
        if let (Some(r), Some(text)) = (l.banner, &view.banner) {
            self.fill(r, c.status_warning_bg, s(6));
            let inner = Rect::new(r.x + s(10), r.y + s(7), r.w - s(20), r.h - s(14));
            self.paragraph(inner, text, Font::Caption, c.fg_primary);
        }
    }

    /// Titre de section, profil, lignes de dossiers, suite ou état vide.
    fn folders(&self) {
        let (view, l, c) = (&self.state.view, &self.state.layout, &self.state.colors);
        let s = |v: i32| l.scale(v);
        let section = view.section.to_uppercase();
        self.text(l.section, &section, Font::Small, c.fg_secondary);
        if let (Some(r), Some(p)) = (l.profiles, &view.profiles) {
            self.button(r, Target::Profiles, c.bg_control, Some(c.stroke_control));
            let label = Rect::new(r.x + s(8), r.y, r.w - s(26), r.h);
            self.text(label, &p.label, Font::Caption, c.fg_primary);
            let arrow = Rect::new(r.right() - s(18), r.y, s(12), r.h);
            self.chevron(arrow, c.fg_secondary);
        }
        for (i, row) in l.rows.iter().enumerate() {
            self.row(i, row);
        }
        if let (Some(r), Some(more)) = (l.more, &view.more) {
            self.hover_fill(r, Target::OpenApp);
            let label = format!("{more} ›");
            self.text(pad(r, s(12)), &label, Font::Caption, c.accent_default);
        }
        if let (Some(r), Some((title, body))) = (l.empty, &view.empty) {
            let head = Rect::new(r.x, r.y + s(12), r.w, s(20));
            self.text(head, title, Font::Strong, c.fg_primary);
            let text = Rect::new(r.x, r.y + s(34), r.w, s(36));
            self.paragraph(text, body, Font::Caption, c.fg_secondary);
        }
    }

    fn footer(&self) {
        let (view, l, c) = (&self.state.view, &self.state.layout, &self.state.colors);
        let s = |v: i32| l.scale(v);
        self.fill(l.footer, c.bg_panel, 0);
        let divider = Rect::new(0, l.footer.y, l.width, s(1).max(1));
        self.fill(divider, c.stroke_divider, 0);
        self.text(l.note, &view.note, Font::Caption, c.fg_secondary);
        self.hover_fill(l.open, Target::OpenApp);
        let label = format!("{} ↗", view.open_label);
        self.text(pad(l.open, s(12)), &label, Font::Strong, c.fg_primary);
    }

    fn row(&self, i: usize, r: &RowLayout) {
        let (view, c) = (&self.state.view, &self.state.colors);
        let s = |v: i32| self.state.layout.scale(v);
        let Some(row) = view.rows.get(i) else {
            return;
        };
        if self.state.hover == Some(Target::Row(i)) {
            self.fill(r.bounds, c.bg_subtle_hover, s(6));
        }
        self.app_icons(r, row);
        self.text(r.name, &row.name, Font::Strong, c.fg_primary);
        if let (Some(b), Some(badge)) = (r.badge, &row.badge) {
            self.frame(b, c.stroke_control, s(4));
            self.text_centered(b, badge, Font::Small, c.fg_secondary);
        }
        self.chip(r.chip, row);
        if let Some(h) = r.hotkey {
            self.text(h, &row.hotkey, Font::Mono, c.fg_secondary);
        }
        if let (Some(a), Some(action)) = (r.action, row.action) {
            self.row_action(a, Target::Row(i), row, action);
        }
    }

    /// Icônes empilées (la première au-dessus), entourées du fond pour les détacher.
    fn app_icons(&self, r: &RowLayout, row: &FlyoutRow) {
        let c = &self.state.colors;
        let s = |v: i32| self.state.layout.scale(v);
        for (slot, app) in r.icons.iter().zip(&row.apps).rev() {
            let ring = Rect::new(slot.x - s(2), slot.y - s(2), slot.w + s(4), slot.h + s(4));
            self.fill(ring, c.bg_layer, s(8));
            let icon = app
                .exe
                .as_ref()
                .and_then(|e| self.state.icons.get(e).copied().flatten());
            if let Some(icon) = icon {
                self.icon(icon, *slot);
            } else {
                self.fill(*slot, c.bg_well, s(6));
                let initial = app.initial().to_string();
                self.text_centered(*slot, &initial, Font::Small, c.fg_secondary);
            }
        }
    }

    /// État du dossier : texte seul au repos, pastille colorée sinon.
    fn chip(&self, r: Rect, row: &FlyoutRow) {
        let c = &self.state.colors;
        let s = |v: i32| self.state.layout.scale(v);
        if row.tone == Tone::Neutral {
            self.text(r, &row.state, Font::Caption, c.fg_secondary);
            return;
        }
        let (fg, bg) = tone(c, row.tone);
        self.fill(r, bg, s(4));
        let dot = s(6);
        self.fill(
            Rect::new(r.x + s(6), r.y + (r.h - dot) / 2, dot, dot),
            fg,
            dot,
        );
        self.text(shift(r, s(17)), &row.state, Font::Caption, fg);
    }

    fn row_action(&self, r: Rect, target: Target, row: &FlyoutRow, action: RowAction) {
        let c = &self.state.colors;
        let radius = self.state.layout.scale(6);
        let hovered = self.state.hover == Some(target);
        let (fill, stroke, ink) = match (row.enabled, action) {
            (false, _) => (c.bg_control, Some(c.stroke_control), c.fg_disabled),
            (true, RowAction::Open) => (c.accent_default, None, c.accent_fg),
            (true, RowAction::Close) if hovered => {
                (c.bg_control_hover, Some(c.stroke_control), c.fg_primary)
            }
            (true, RowAction::Close) => (c.bg_control, Some(c.stroke_control), c.fg_primary),
        };
        self.fill(r, fill, radius);
        if let Some(stroke) = stroke {
            self.frame(r, stroke, radius);
        }
        self.text_centered(r, &row.action_label, Font::Strong, ink);
    }

    fn pause_button(&self, paused: bool) {
        let (l, c) = (&self.state.layout, &self.state.colors);
        let s = |v: i32| l.scale(v);
        let r = l.pause;
        if paused {
            self.fill(r, c.accent_default, s(6));
            let tri = Rect::new(r.x + s(12), r.y + s(10), s(8), s(10));
            self.triangle(tri, c.accent_fg);
            let text = Rect::new(r.x + s(26), r.y, r.w - s(32), r.h);
            self.text(
                text,
                &self.state.view.pause_label,
                Font::Strong,
                c.accent_fg,
            );
        } else {
            self.hover_fill(r, Target::Pause);
            let bar = |x: i32| Rect::new(r.x + s(x), r.y + s(9), s(3), s(12));
            self.fill(bar(10), c.fg_secondary, 0);
            self.fill(bar(17), c.fg_secondary, 0);
        }
    }

    fn hover_fill(&self, r: Rect, target: Target) {
        if self.state.hover == Some(target) {
            self.fill(
                r,
                self.state.colors.bg_subtle_hover,
                self.state.layout.scale(6),
            );
        }
    }

    fn button(&self, r: Rect, target: Target, fill: u32, stroke: Option<u32>) {
        let c = &self.state.colors;
        let fill = if self.state.hover == Some(target) {
            c.bg_control_hover
        } else {
            fill
        };
        let radius = self.state.layout.scale(6);
        self.fill(r, fill, radius);
        if let Some(stroke) = stroke {
            self.frame(r, stroke, radius);
        }
    }

    fn focus_ring(&self) {
        let Some(focus) = self.state.focus else {
            return;
        };
        let Some((_, r)) = self.state.targets().get(focus).copied() else {
            return;
        };
        let s = |v: i32| self.state.layout.scale(v);
        let ring = Rect::new(r.x - s(2), r.y - s(2), r.w + s(4), r.h + s(4));
        self.frame_width(ring, self.state.colors.accent_default, s(8), s(2).max(2));
    }

    fn fill(&self, r: Rect, color: u32, radius: i32) {
        self.shape(r, Paint::Fill(color), radius);
    }

    fn frame(&self, r: Rect, color: u32, radius: i32) {
        self.frame_width(r, color, radius, self.state.layout.scale(1).max(1));
    }

    fn frame_width(&self, r: Rect, color: u32, radius: i32, width: i32) {
        self.shape(r, Paint::Stroke(color, width), radius);
    }

    /// Rectangle arrondi (`radius` 0 : droit), plein ou seulement entouré.
    fn shape(&self, r: Rect, paint: Paint, radius: i32) {
        let (color, width, fill) = match paint {
            Paint::Fill(color) => (color, 1, true),
            Paint::Stroke(color, width) => (color, width, false),
        };
        // Le trait est centré sur le contour : décalé d'un demi-trait pour rester dedans.
        let inset = if fill { 0 } else { width / 2 };
        let end = 1 - width % 2;
        // SAFETY: objets GDI créés, sélectionnés, puis rendus et supprimés ici.
        unsafe {
            let pen = CreatePen(PS_SOLID, width, colorref(color));
            let brush: HGDIOBJ = if fill {
                CreateSolidBrush(colorref(color)).into()
            } else {
                GetStockObject(NULL_BRUSH)
            };
            let old_pen = SelectObject(self.dc, pen.into());
            let old_brush = SelectObject(self.dc, brush);
            let _ = RoundRect(
                self.dc,
                r.x + inset,
                r.y + inset,
                r.right() - inset + end,
                r.bottom() - inset + end,
                radius,
                radius,
            );
            SelectObject(self.dc, old_pen);
            SelectObject(self.dc, old_brush);
            let _ = DeleteObject(pen.into());
            if fill {
                let _ = DeleteObject(brush);
            }
        }
    }

    fn triangle(&self, r: Rect, color: u32) {
        let points = [
            POINT { x: r.x, y: r.y },
            POINT {
                x: r.right(),
                y: r.y + r.h / 2,
            },
            POINT {
                x: r.x,
                y: r.bottom(),
            },
        ];
        // SAFETY: objets GDI créés, sélectionnés, puis rendus et supprimés ici.
        unsafe {
            let pen = CreatePen(PS_SOLID, 1, colorref(color));
            let brush = CreateSolidBrush(colorref(color));
            let old_pen = SelectObject(self.dc, pen.into());
            let old_brush = SelectObject(self.dc, brush.into());
            let _ = Polygon(self.dc, &points);
            SelectObject(self.dc, old_pen);
            SelectObject(self.dc, old_brush);
            let _ = DeleteObject(pen.into());
            let _ = DeleteObject(brush.into());
        }
    }

    fn chevron(&self, r: Rect, color: u32) {
        let s = |v: i32| self.state.layout.scale(v);
        let mid = r.y + r.h / 2;
        let tri = Rect::new(r.x + s(2), mid - s(2), s(8), s(4));
        let points = [
            POINT { x: tri.x, y: tri.y },
            POINT {
                x: tri.right(),
                y: tri.y,
            },
            POINT {
                x: tri.x + tri.w / 2,
                y: tri.bottom(),
            },
        ];
        // SAFETY: objets GDI créés, sélectionnés, puis rendus et supprimés ici.
        unsafe {
            let pen = CreatePen(PS_SOLID, 1, colorref(color));
            let brush = CreateSolidBrush(colorref(color));
            let old_pen = SelectObject(self.dc, pen.into());
            let old_brush = SelectObject(self.dc, brush.into());
            let _ = Polygon(self.dc, &points);
            SelectObject(self.dc, old_pen);
            SelectObject(self.dc, old_brush);
            let _ = DeleteObject(pen.into());
            let _ = DeleteObject(brush.into());
        }
    }

    fn icon(&self, icon: HICON, r: Rect) {
        // SAFETY: icône vivante, dessinée à la taille de sa case.
        let _ = unsafe { DrawIconEx(self.dc, r.x, r.y, icon, r.w, r.h, 0, None, DI_NORMAL) };
    }

    fn text(&self, r: Rect, text: &str, font: Font, color: u32) {
        let flags = DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX;
        self.draw_text(r, text, (font, color), flags);
    }

    fn paragraph(&self, r: Rect, text: &str, font: Font, color: u32) {
        self.draw_text(r, text, (font, color), DT_LEFT | DT_WORDBREAK | DT_NOPREFIX);
    }

    fn text_centered(&self, r: Rect, text: &str, font: Font, color: u32) {
        self.draw_text(
            r,
            text,
            (font, color),
            DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
    }

    fn draw_text(&self, r: Rect, text: &str, (font, color): (Font, u32), flags: DRAW_TEXT_FORMAT) {
        if text.is_empty() || r.w <= 0 {
            return;
        }
        let mut buffer = wide_text(text);
        let mut area = win_rect(r);
        // SAFETY: contexte hors écran valide ; police vivante, désélectionnée ensuite.
        unsafe {
            let old = SelectObject(self.dc, self.state.fonts.get(font).into());
            SetBkMode(self.dc, TRANSPARENT);
            SetTextColor(self.dc, colorref(color));
            DrawTextW(self.dc, &mut buffer, &raw mut area, flags);
            SelectObject(self.dc, old);
        }
    }
}

/// `r` réduit de `dx` à gauche.
fn shift(r: Rect, dx: i32) -> Rect {
    Rect::new(r.x + dx, r.y, r.w - dx, r.h)
}

/// `r` réduit de `dx` de chaque côté.
fn pad(r: Rect, dx: i32) -> Rect {
    Rect::new(r.x + dx, r.y, r.w - 2 * dx, r.h)
}

/// Couleur du texte et du fond d'un état.
fn tone(c: &Palette, tone: Tone) -> (u32, u32) {
    match tone {
        Tone::Neutral => (c.fg_secondary, c.bg_layer),
        Tone::Running => (c.status_running, c.status_running_bg),
        Tone::Warning => (c.status_warning, c.status_warning_bg),
        Tone::Accent => (c.accent_default, c.bg_selected),
        Tone::Critical => (c.status_critical, c.status_warning_bg),
    }
}

/// `0xRRGGBB` vers `COLORREF` (`0x00BBGGRR`).
fn colorref(rgb: u32) -> COLORREF {
    COLORREF(((rgb & 0xFF) << 16) | (rgb & 0xFF00) | ((rgb >> 16) & 0xFF))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Texte sans NUL final, pour les API qui prennent une longueur.
fn wide_text(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
