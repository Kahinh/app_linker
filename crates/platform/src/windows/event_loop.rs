//! Fenêtre cachée du résident et boucle de messages : un seul thread, tout est sérialisé.
//!
//! Le thread dort dans `GetMessageW`. Il est réveillé par l'icône, le shell hook (nouvelle fenêtre),
//! la fin d'un processus suivi (attente noyau), l'unique minuteur ponctuel du moteur, la reprise
//! de veille ou le déverrouillage de session.

use std::cell::{Cell, RefCell};
use std::collections::{HashSet, VecDeque};

use applinker_core::engine::{Millis, ProcessInfo};
use applinker_core::{FolderId, LaunchTarget};
use windows::Win32::Foundation::{ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DeregisterShellHookWindow, DestroyWindow, DispatchMessageW,
    GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, HSHELL_WINDOWCREATED, KillTimer, MSG,
    PBT_APMRESUMEAUTOMATIC, PostQuitMessage, RegisterClassExW, RegisterShellHookWindow,
    RegisterWindowMessageW, SPI_SETLOGICALDPIOVERRIDE, SetTimer, SetWindowLongPtrW, WM_APP,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_HOTKEY, WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_TIMER,
    WM_WTSSESSION_CHANGE, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_POPUP, WTS_SESSION_UNLOCK,
};
use windows::core::{PCWSTR, w};

use super::flyout::{self, MSG_FLYOUT};
use super::link_windows::LinkWindows;
use super::monitor::Monitor;
use super::pipe::{MSG_PIPE, PipeServer};
use super::placement::Placer;
use super::tray::{self, Click, MSG_TRAY, TrayIcon};
use super::waits::{self, MSG_WAIT_DONE};
use super::{Error, MSG_OPEN, WINDOW_CLASS};
use crate::shell::{CloseOutcome, Flow, ShellEvent, ShellHandler, System};

const TIMER_ID: usize = 1;

/// État accessible depuis la procédure de fenêtre.
struct Context<'a> {
    handler: &'a mut dyn ShellHandler,
    tray: TrayIcon,
    monitor: Monitor,
    /// IPC avec l'interface ; absent si le pipe n'a pas pu être créé (journalisé).
    pipe: Option<PipeServer>,
    taskbar_created: u32,
    shell_hook: u32,
    /// Nombre de raccourcis globaux inscrits (#66).
    hotkeys: usize,
    /// Fenêtres attendues pour être placées (#69) ; vide au repos.
    placer: Placer,
    /// Fenêtres de liens attendues ou ouvertes, à fermer avec leur dossier (#182) ; vide au repos.
    links: LinkWindows,
    /// Mini-menu affiché (#174) ; absent au repos.
    flyout: Option<HWND>,
}

/// Services système offerts au résident (voir [`System`]).
struct Services<'a> {
    hwnd: HWND,
    monitor: &'a mut Monitor,
    hotkeys: &'a mut usize,
    placer: &'a mut Placer,
    links: &'a mut LinkWindows,
}

impl System for Services<'_> {
    fn now(&self) -> Millis {
        // SAFETY: fonction sans paramètre.
        unsafe { GetTickCount64() }
    }

    fn launch(
        &mut self,
        target: &LaunchTarget,
        minimized: bool,
    ) -> Result<Option<ProcessInfo>, String> {
        let created = super::launch(target, minimized).map_err(|e| e.to_string())?;
        if let Some(info) = &created {
            self.monitor.track(info);
        }
        Ok(created)
    }

    fn close(&mut self, process: &ProcessInfo, force_after_ms: Option<u32>) -> CloseOutcome {
        self.monitor.close(process, force_after_ms)
    }

    fn snapshot(&mut self) -> Vec<ProcessInfo> {
        self.monitor.snapshot()
    }

    fn set_watched_names(&mut self, names: HashSet<String>) {
        self.monitor.set_names(names);
    }

    fn set_deadline(&mut self, at: Option<Millis>) {
        let Some(at) = at else {
            // SAFETY: minuteur de cette fenêtre ; l'absence de minuteur fait seulement échouer l'appel.
            let _ = unsafe { KillTimer(Some(self.hwnd), TIMER_ID) };
            return;
        };
        let delay = u32::try_from(at.saturating_sub(self.now()))
            .unwrap_or(u32::MAX)
            .max(1);
        // SAFETY: fenêtre de ce thread ; un minuteur existant de même identifiant est remplacé.
        if unsafe { SetTimer(Some(self.hwnd), TIMER_ID, delay, None) } == 0 {
            log::error!("échéance non armée : {}", Error::from_thread());
        }
    }

    fn notify(&mut self, title: &str, body: &str) {
        tray::balloon(self.hwnd, title, body);
    }

    fn cancel_forced_closes(&mut self) {
        self.monitor.cancel_forced_closes();
    }

    fn open_links(
        &mut self,
        links: &[crate::links::Request<'_>],
        dedicated: bool,
    ) -> crate::links::Outcome {
        super::browsers::open_links(links, dedicated)
    }

    fn expect_links_window(&mut self, folder: &FolderId, browsers: &[String], wait_ms: u32) {
        self.links.expect(folder, browsers, wait_ms);
    }

    fn close_links_window(&mut self, folder: &FolderId) -> usize {
        self.links.close(folder)
    }

    fn environment(&self) -> applinker_core::trigger::Environment {
        super::environment::environment()
    }

    fn set_hotkeys(&mut self, hotkeys: &[applinker_core::trigger::Hotkey]) -> Vec<usize> {
        let refused = super::environment::set_hotkeys(self.hwnd, *self.hotkeys, hotkeys);
        *self.hotkeys = hotkeys.len();
        refused
    }

    fn arrange(
        &mut self,
        requests: &[crate::placement::Request],
        front: Option<Vec<String>>,
    ) -> Vec<String> {
        self.placer.arrange(self.hwnd, requests, front)
    }
}

/// Crée la fenêtre, l'icône et la surveillance, puis traite les messages jusqu'à « Quitter ».
///
/// # Errors
/// Création de la fenêtre impossible ou boucle de messages en échec.
pub fn run(handler: &mut dyn ShellHandler) -> Result<(), Error> {
    // `ShellExecuteExW` (URI, apps Store) attend un thread COM en STA ; sinon il peut pomper les
    // messages de façon inattendue (#138).
    let _com = super::Com::init();
    let hwnd = create_window()?;
    waits::set_target(hwnd);
    // SAFETY: noms constants terminés par NUL.
    let (taskbar_created, shell_hook) = unsafe {
        (
            RegisterWindowMessageW(w!("TaskbarCreated")),
            RegisterWindowMessageW(w!("SHELLHOOK")),
        )
    };
    let mut ctx = Context {
        handler,
        tray: TrayIcon::default(),
        monitor: Monitor::default(),
        pipe: PipeServer::start()
            .inspect_err(|e| log::error!("IPC indisponible : {e}"))
            .ok(),
        taskbar_created,
        shell_hook,
        hotkeys: 0,
        placer: Placer::default(),
        links: LinkWindows::default(),
        flyout: None,
    };
    let ptr: *mut Context = &raw mut ctx;
    // SAFETY: `ctx` vit jusqu'à la fin de cette fonction et n'est plus accédé que par `ptr` ;
    // le pointeur est retiré avant sa destruction et la fenêtre n'est utilisée que sur ce thread.
    unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize) };
    subscribe(hwnd);
    with_context(ptr, |ctx| {
        // À l'ouverture de session, la barre des tâches peut ne pas être prête : l'icône sera
        // ajoutée à la réception de `TaskbarCreated`, la surveillance continue en attendant.
        if let Err(e) = ctx.tray.add(hwnd, ctx.handler.status()) {
            log::warn!("zone de notification indisponible, icône différée : {e}");
        }
        dispatch(hwnd, ctx, ShellEvent::Reconcile { startup: true });
    });
    replay_deferred(hwnd, ptr);
    // Démarrage fini : le processus va dormir dans `GetMessageW`.
    super::system::trim_working_set();
    let result = pump();
    unsubscribe(hwnd);
    with_context(ptr, |ctx| {
        close_flyout(ctx);
        ctx.tray.remove(hwnd);
    });
    // SAFETY: on retire le pointeur avant que `ctx` ne soit détruit.
    unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
    // SAFETY: fenêtre créée par ce thread.
    if let Err(e) = unsafe { DestroyWindow(hwnd) } {
        log::warn!("destruction de la fenêtre : {e}");
    }
    result
}

/// Shell hook (nouvelles fenêtres) et changements de session (déverrouillage).
fn subscribe(hwnd: HWND) {
    // SAFETY: fenêtre de premier niveau de ce thread.
    if !unsafe { RegisterShellHookWindow(hwnd) }.as_bool() {
        log::error!("shell hook indisponible : {}", Error::from_thread());
    }
    // SAFETY: fenêtre de ce thread.
    if let Err(e) = unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) } {
        log::warn!("notifications de session indisponibles : {e}");
    }
}

fn unsubscribe(hwnd: HWND) {
    // SAFETY: fenêtre de ce thread ; sans effet si elle n'était pas abonnée.
    unsafe {
        let _ = DeregisterShellHookWindow(hwnd);
        let _ = WTSUnRegisterSessionNotification(hwnd);
    }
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
        // Classe déjà enregistrée par un `run` précédent du même processus : elle est réutilisable.
        let error = Error::from_thread();
        if error.code() != ERROR_CLASS_ALREADY_EXISTS.to_hresult() {
            return Err(error);
        }
    }
    // Fenêtre de premier niveau jamais affichée (et non « message-only ») : seules celles-ci
    // reçoivent `TaskbarCreated` et peuvent s'abonner au shell hook.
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
    if ptr.is_null() {
        // SAFETY: transmission inchangée.
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    if BUSY.get() {
        // Reçu pendant un traitement (boucle imbriquée de `ShellExecuteExW`, envoi synchrone
        // de `Shell_NotifyIconW`) : mis de côté pour être traité juste après (#138).
        if must_not_be_lost(msg) {
            DEFERRED.with_borrow_mut(|queue| queue.push_back((msg, wparam, lparam)));
        }
    } else {
        let click = (msg == MSG_TRAY).then(|| tray::click(lparam)).flatten();
        if let Some(Click::Menu) = click {
            show_menu(hwnd, ptr);
        } else if let Some(Click::Flyout { keyboard }) = click {
            show_flyout(hwnd, ptr, keyboard);
        } else {
            with_context(ptr, |ctx| route(hwnd, ctx, msg, wparam, lparam));
        }
        replay_deferred(hwnd, ptr);
    }
    // SAFETY: transmission inchangée ; sans effet pour nos messages privés.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Menu contextuel de l'icône. Il a sa propre boucle modale, qui rappelle cette procédure :
/// aucune référence à `Context` n'est tenue pendant son affichage.
fn show_menu(hwnd: HWND, ptr: *mut Context) {
    let view = with_context(ptr, |ctx| {
        close_flyout(ctx);
        ctx.handler.view()
    });
    if let Some(event) = tray::show_menu(hwnd, &view) {
        with_context(ptr, |ctx| dispatch(hwnd, ctx, event));
    }
}

/// Mini-menu au clic sur l'icône (#174) ; le menu contextuel si le résident n'en fournit pas.
fn show_flyout(hwnd: HWND, ptr: *mut Context, keyboard: bool) {
    let (view, shown) = with_context(ptr, |ctx| {
        let shown = ctx.flyout.is_some_and(flyout::is_open);
        (ctx.handler.flyout(), shown)
    });
    // SAFETY: fonction sans paramètre.
    let now = unsafe { GetTickCount64() };
    // Déjà ouvert (clavier : la sélection est parfois notifiée deux fois) ou fermé à l'instant
    // par ce même clic sur l'icône : rien à rouvrir.
    if shown || flyout::just_closed(now) {
        return;
    }
    let Some(view) = view else {
        show_menu(hwnd, ptr);
        return;
    };
    let opened = flyout::show(hwnd, view, keyboard);
    with_context(ptr, |ctx| ctx.flyout = opened);
}

fn close_flyout(ctx: &mut Context) {
    if let Some(window) = ctx.flyout.take() {
        flyout::close(window);
    }
}

/// Contenu du mini-menu après un événement (état d'un dossier, pause, profil).
fn refresh_flyout(ctx: &mut Context) {
    let Some(window) = ctx.flyout else {
        return;
    };
    if !flyout::is_open(window) {
        ctx.flyout = None;
        return;
    }
    match ctx.handler.flyout() {
        Some(view) => flyout::update(window, view),
        None => close_flyout(ctx),
    }
}

/// Pipe indisponible (nom pris par un autre compte, échec) : nouvelle tentative au réveil
/// ou au déverrouillage, sans minuteur (#141).
fn revive_pipe(ctx: &mut Context) {
    if ctx.pipe.as_ref().is_some_and(|p| !p.is_stopped()) {
        return;
    }
    // L'ancien pipe est fermé d'abord : le nouveau en est la première instance.
    ctx.pipe = None;
    ctx.pipe = PipeServer::start()
        .inspect(|_| log::info!("IPC rétablie"))
        .inspect_err(|e| log::warn!("IPC toujours indisponible : {e}"))
        .ok();
}

/// Traduit un message en événement pour le résident, ou le traite sur place.
/// Nouvelle fenêtre de premier niveau : à placer, fenêtre de liens, ou processus surveillé.
fn on_window_created(hwnd: HWND, ctx: &mut Context, window: HWND) -> Option<ShellEvent> {
    ctx.placer.on_window_created(hwnd, window);
    ctx.links.on_window_created(window);
    ctx.monitor
        .on_window_created(window)
        .map(ShellEvent::ProcessStarted)
}

fn route(hwnd: HWND, ctx: &mut Context, msg: u32, wparam: WPARAM, lparam: LPARAM) {
    let event = match msg {
        MSG_OPEN => Some(ShellEvent::Open),
        MSG_TRAY if matches!(tray::click(lparam), Some(Click::Open)) => {
            close_flyout(ctx);
            Some(ShellEvent::Open)
        }
        MSG_FLYOUT => {
            for event in flyout::take_events() {
                dispatch(hwnd, ctx, event);
            }
            None
        }
        MSG_WAIT_DONE => ctx.monitor.on_wait_done(wparam.0, lparam.0 != 0),
        MSG_PIPE => {
            answer(hwnd, ctx);
            None
        }
        WM_TIMER if ctx.placer.on_timer(hwnd, wparam.0) => None,
        WM_TIMER if wparam.0 == TIMER_ID => {
            // SAFETY: minuteur ponctuel : arrêté avant de traiter l'échéance (le résident le réarme).
            let _ = unsafe { KillTimer(Some(hwnd), TIMER_ID) };
            Some(ShellEvent::Deadline)
        }
        WM_POWERBROADCAST if wparam.0 == PBT_APMRESUMEAUTOMATIC as usize => {
            revive_pipe(ctx);
            Some(ShellEvent::Reconcile { startup: false })
        }
        WM_WTSSESSION_CHANGE if wparam.0 == WTS_SESSION_UNLOCK as usize => {
            revive_pipe(ctx);
            Some(ShellEvent::Reconcile { startup: false })
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            on_appearance_changed(hwnd, ctx);
            None
        }
        WM_SETTINGCHANGE
            if tray::is_theme_change(lparam)
                || wparam.0 == SPI_SETLOGICALDPIOVERRIDE.0 as usize =>
        {
            on_appearance_changed(hwnd, ctx);
            None
        }
        WM_HOTKEY => super::environment::place_of(wparam.0, ctx.hotkeys).map(ShellEvent::Hotkey),
        m if m == ctx.shell_hook && wparam.0 & 0x7FFF == HSHELL_WINDOWCREATED as usize => {
            on_window_created(hwnd, ctx, HWND(lparam.0 as *mut _))
        }
        // Explorateur redémarré : icône et abonnements à refaire, et ce qui a démarré sans shell
        // hook entre-temps à retrouver (audit #128).
        m if m == ctx.taskbar_created => {
            ctx.tray.readd(hwnd, ctx.handler.status());
            unsubscribe(hwnd);
            subscribe(hwnd);
            Some(ShellEvent::Reconcile { startup: false })
        }
        _ => None,
    };
    if let Some(event) = event {
        dispatch(hwnd, ctx, event);
    }
}

/// Thème, échelle ou définition changés : l'icône est redessinée (couleur, taille) et le
/// mini-menu, dessiné pour l'ancien affichage, est fermé.
fn on_appearance_changed(hwnd: HWND, ctx: &mut Context) {
    close_flyout(ctx);
    ctx.tray.reload(hwnd, ctx.handler.status());
}

fn dispatch(hwnd: HWND, ctx: &mut Context, event: ShellEvent) {
    let mut services = Services {
        hwnd,
        monitor: &mut ctx.monitor,
        hotkeys: &mut ctx.hotkeys,
        placer: &mut ctx.placer,
        links: &mut ctx.links,
    };
    match ctx.handler.on_event(event, &mut services) {
        // SAFETY: fin de la boucle de messages de ce thread.
        Flow::Exit => unsafe { PostQuitMessage(0) },
        Flow::Continue => {
            ctx.tray.refresh(hwnd, ctx.handler.status());
            refresh_flyout(ctx);
        }
    }
}

/// Demande de l'interface : traitée par le résident comme un événement, puis réponse.
fn answer(hwnd: HWND, ctx: &mut Context) {
    let Some(pipe) = ctx.pipe.as_mut() else {
        return;
    };
    let Some(request) = pipe.on_signaled() else {
        return;
    };
    let mut services = Services {
        hwnd,
        monitor: &mut ctx.monitor,
        hotkeys: &mut ctx.hotkeys,
        placer: &mut ctx.placer,
        links: &mut ctx.links,
    };
    let (response, flow) = ctx.handler.on_request(&request, &mut services);
    pipe.reply(&response);
    ctx.tray.refresh(hwnd, ctx.handler.status());
    refresh_flyout(ctx);
    if flow == Flow::Exit {
        log::info!("arrêt demandé par un client du pipe");
        // SAFETY: appel sans paramètre pointeur, sur le thread de la boucle.
        unsafe { PostQuitMessage(0) };
    }
}

thread_local! {
    /// Vrai pendant qu'un traitement tient `Context` : un message reçu de façon réentrante
    /// ne peut pas être traité sur place.
    static BUSY: Cell<bool> = const { Cell::new(false) };
    /// Messages reçus pendant un traitement, dans leur ordre d'arrivée.
    static DEFERRED: RefCell<VecDeque<(u32, WPARAM, LPARAM)>> = const { RefCell::new(VecDeque::new()) };
}

/// Traite les messages mis de côté, y compris ceux reçus pendant leur propre traitement.
fn replay_deferred(hwnd: HWND, ptr: *mut Context) {
    while let Some((msg, wparam, lparam)) = DEFERRED.with_borrow_mut(VecDeque::pop_front) {
        with_context(ptr, |ctx| route(hwnd, ctx, msg, wparam, lparam));
    }
}

/// Messages porteurs d'un événement : les nôtres (fin d'attente, pipe, ouverture…), les
/// messages enregistrés (shell hook, `TaskbarCreated`), l'échéance, la reprise de veille et le
/// déverrouillage. Les autres (dessin, thème…) n'ont pas à être rejoués.
fn must_not_be_lost(msg: u32) -> bool {
    msg >= WM_APP
        || matches!(
            msg,
            WM_TIMER | WM_POWERBROADCAST | WM_WTSSESSION_CHANGE | WM_HOTKEY
        )
}

fn with_context<T>(ptr: *mut Context, f: impl FnOnce(&mut Context) -> T) -> T {
    BUSY.set(true);
    // SAFETY: `ptr` non nul, posé par `run` ; `BUSY` garantit l'absence d'autre référence vivante.
    let result = f(unsafe { &mut *ptr });
    BUSY.set(false);
    result
}
