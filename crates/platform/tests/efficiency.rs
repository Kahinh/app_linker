//! Mode efficacité du résident (#39) : il ne doit jamais s'étendre aux apps lancées.
//! Fichier de test à part : le mode s'applique à tout le processus de test.
#![cfg(windows)]

use applinker_core::LaunchTarget;
use applinker_platform::{launch, terminate, use_efficiency_mode};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessInformation, OpenProcess,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    PROCESS_QUERY_INFORMATION, ProcessPowerThrottling,
};

fn throttled(process: windows::Win32::Foundation::HANDLE) -> bool {
    let mut state = PROCESS_POWER_THROTTLING_STATE {
        Version: 1,
        ..Default::default()
    };
    // SAFETY: handle valide ; structure et taille cohérentes.
    let read = unsafe {
        GetProcessInformation(
            process,
            ProcessPowerThrottling,
            (&raw mut state).cast(),
            u32::try_from(size_of_val(&state)).unwrap_or(12),
        )
    };
    assert!(read.is_ok(), "lecture de l'état : {read:?}");
    state.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0
}

#[test]
fn efficiency_mode_is_not_inherited_by_launched_apps() {
    use_efficiency_mode();
    // SAFETY: pseudo-handle du processus courant.
    let current = unsafe { GetCurrentProcess() };
    assert!(throttled(current), "résident en mode efficacité");

    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let target = LaunchTarget::Exe {
        exe: format!(r"{root}\System32\PING.EXE"),
        args: ["-n", "10", "127.0.0.1"].map(String::from).to_vec(),
        working_dir: None,
    };
    let Ok(Some(child)) = launch(&target, true) else {
        panic!("lancement de PING.EXE");
    };
    // SAFETY: lecture seule ; handle fermé ci-dessous.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION, false, child.key.pid) };
    assert!(handle.is_ok(), "ouverture de l'app lancée : {handle:?}");
    let handle = handle.unwrap_or_default();
    let inherited = throttled(handle);
    // SAFETY: handle ouvert ci-dessus, fermé une seule fois.
    let _ = unsafe { CloseHandle(handle) };
    let _ = terminate(&child);
    assert!(!inherited, "l'app lancée tourne à pleine vitesse");
}
