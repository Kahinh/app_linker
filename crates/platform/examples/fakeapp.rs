//! App factice au mauvais comportement, pour les tests de robustesse sur Windows (#40).
//!
//! Une vraie fenêtre de premier niveau, et des options qui imitent les apps difficiles :
//!
//! ```text
//! fakeapp [--start-delay MS] [--refuse-close] [--crash-after MS] [--exit-after MS]
//! ```
//!
//! - `--start-delay` : attend avant de créer sa fenêtre (démarrage lent) ;
//! - `--refuse-close` : ignore `WM_CLOSE` (« Voulez-vous enregistrer ? » sans réponse) ;
//! - `--crash-after` : se termine brutalement, code d'accès mémoire illégal, sans rien fermer ;
//! - `--exit-after` : se ferme normalement.
//!
//! Construite par `cargo test --workspace` (dossier `examples` à côté de `deps`).

#[cfg(windows)]
fn main() {
    let options = Options::parse(std::env::args().skip(1));
    std::process::exit(app::run(&options));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("fakeapp : Windows uniquement");
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Default)]
struct Options {
    start_delay_ms: u32,
    refuse_close: bool,
    crash_after_ms: Option<u32>,
    exit_after_ms: Option<u32>,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Options {
    fn parse(mut args: impl Iterator<Item = String>) -> Self {
        let mut options = Self::default();
        while let Some(arg) = args.next() {
            let mut ms = || args.next().and_then(|v| v.parse::<u32>().ok());
            match arg.as_str() {
                "--start-delay" => options.start_delay_ms = ms().unwrap_or(0),
                "--refuse-close" => options.refuse_close = true,
                "--crash-after" => options.crash_after_ms = ms(),
                "--exit-after" => options.exit_after_ms = ms(),
                other => eprintln!("fakeapp : option inconnue {other}"),
            }
        }
        options
    }
}

#[cfg(windows)]
mod app {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, KillTimer,
        MSG, PostQuitMessage, RegisterClassExW, SW_SHOWNOACTIVATE, SetTimer, ShowWindow,
        WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WM_TIMER, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::{PCWSTR, w};

    use super::Options;

    const CRASH: usize = 1;
    const EXIT: usize = 2;
    /// Code de fin d'un plantage réel (`STATUS_ACCESS_VIOLATION`), sans boîte de rapport d'erreur.
    const ACCESS_VIOLATION: i32 = 0xC000_0005_u32.cast_signed();

    static REFUSE_CLOSE: AtomicBool = AtomicBool::new(false);

    pub fn run(options: &Options) -> i32 {
        REFUSE_CLOSE.store(options.refuse_close, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(options.start_delay_ms.into()));
        let Some(hwnd) = create_window() else {
            return 2;
        };
        // SAFETY: fenêtre de ce thread ; un échec rend seulement l'option sans effet.
        unsafe {
            if let Some(ms) = options.crash_after_ms {
                SetTimer(Some(hwnd), CRASH, ms, None);
            }
            if let Some(ms) = options.exit_after_ms {
                SetTimer(Some(hwnd), EXIT, ms, None);
            }
        }
        let mut msg = MSG::default();
        // SAFETY: `msg` est un tampon valide ; toutes les fenêtres du thread.
        while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.0 > 0 {
            // SAFETY: message reçu de GetMessageW.
            unsafe { DispatchMessageW(&raw const msg) };
        }
        0
    }

    fn create_window() -> Option<HWND> {
        // SAFETY: module courant.
        let instance = unsafe { GetModuleHandleW(PCWSTR::null()) }.ok()?.into();
        let class = WNDCLASSEXW {
            cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or_default(),
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            lpszClassName: w!("AppLinkerFakeApp"),
            ..Default::default()
        };
        // SAFETY: structure initialisée, nom de classe statique.
        if unsafe { RegisterClassExW(&raw const class) } == 0 {
            return None;
        }
        // SAFETY: classe enregistrée ci-dessus.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("AppLinkerFakeApp"),
                w!("App factice"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                320,
                200,
                None,
                None,
                Some(instance),
                None,
            )
        }
        .ok()?;
        // SAFETY: fenêtre créée ci-dessus. Visible, comme une vraie app : App Linker ne ferme
        // proprement que les fenêtres principales visibles.
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        Some(hwnd)
    }

    extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_CLOSE if REFUSE_CLOSE.load(Ordering::Relaxed) => LRESULT(0),
            WM_CLOSE => {
                // SAFETY: fenêtre de ce thread.
                let _ = unsafe { DestroyWindow(hwnd) };
                LRESULT(0)
            }
            WM_DESTROY => {
                // SAFETY: appel sans condition préalable.
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == CRASH => std::process::exit(ACCESS_VIOLATION),
            WM_TIMER if wparam.0 == EXIT => {
                // SAFETY: minuteur de cette fenêtre ; la fermeture passe par le chemin normal.
                unsafe {
                    let _ = KillTimer(Some(hwnd), EXIT);
                    let _ = DestroyWindow(hwnd);
                }
                LRESULT(0)
            }
            // SAFETY: traitement par défaut des autres messages.
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }
}
