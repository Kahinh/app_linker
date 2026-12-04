//! Attentes noyau sur des processus, sans thread dédié ni polling.
//!
//! `RegisterWaitForSingleObject` réveille le pool de threads quand le processus se termine
//! (ou à l'expiration) ; le rappel ne fait que poster un message à la fenêtre du résident,
//! qui traite tout sur son propre thread.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};

use windows::Win32::Foundation::{HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, WPARAM};
use windows::Win32::System::Threading::{
    RegisterWaitForSingleObject, UnregisterWait, UnregisterWaitEx, WT_EXECUTEONLYONCE,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::Error;
use super::process::Process;

/// Message posté à la fenêtre quand une attente se termine : `wparam` = identifiant, `lparam` = expirée.
pub(super) const MSG_WAIT_DONE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 3;

/// Fenêtre destinataire des rappels (une seule par processus).
static TARGET: AtomicIsize = AtomicIsize::new(0);
/// Identifiants uniques dans le processus : un message d'une boucle précédente ne peut pas
/// être pris pour une attente en cours.
static NEXT_ID: AtomicUsize = AtomicUsize::new(1);

pub(super) fn set_target(hwnd: HWND) {
    TARGET.store(hwnd.0 as isize, Ordering::Release);
}

struct Entry<T> {
    wait: HANDLE,
    /// Gardé ouvert jusqu'à la fin de l'attente : son PID ne peut pas être réutilisé entre-temps.
    _process: Process,
    tag: T,
}

/// Attentes en cours, chacune associée à une étiquette.
pub(super) struct Waits<T> {
    entries: HashMap<usize, Entry<T>>,
}

impl<T> Default for Waits<T> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }
}

impl<T> Drop for Waits<T> {
    fn drop(&mut self) {
        for entry in self.entries.values() {
            // SAFETY: attente enregistrée et pas encore désenregistrée. `INVALID_HANDLE_VALUE` :
            // attend la fin d'un rappel en cours avant que le handle du processus soit fermé.
            let _ = unsafe { UnregisterWaitEx(entry.wait, Some(INVALID_HANDLE_VALUE)) };
        }
    }
}

impl<T> Waits<T> {
    /// Attend la fin de `process` (au plus `timeout_ms`, `INFINITE` sinon).
    pub fn register(&mut self, process: Process, timeout_ms: u32, tag: T) -> Result<(), Error> {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let mut wait = HANDLE::default();
        // SAFETY: handle de processus ouvert avec SYNCHRONIZE et gardé jusqu'à `complete` ;
        // le contexte est un simple entier, sans pointeur à faire vivre.
        unsafe {
            RegisterWaitForSingleObject(
                &raw mut wait,
                process.handle(),
                Some(on_signaled),
                Some(id as *const c_void),
                timeout_ms,
                WT_EXECUTEONLYONCE,
            )
        }?;
        self.entries.insert(
            id,
            Entry {
                wait,
                _process: process,
                tag,
            },
        );
        Ok(())
    }

    /// Termine l'attente `id` (après réception de [`MSG_WAIT_DONE`]) et rend son étiquette.
    pub fn complete(&mut self, id: usize) -> Option<T> {
        let entry = self.entries.remove(&id)?;
        // SAFETY: attente enregistrée par `register`, désenregistrée une seule fois. Le rappel a
        // déjà posté son message ; un retour ERROR_IO_PENDING (rappel en fin d'exécution) est sans effet.
        let _ = unsafe { UnregisterWait(entry.wait) };
        Some(entry.tag)
    }

    /// Abandonne les attentes dont l'étiquette passe `pred`.
    pub fn cancel(&mut self, pred: impl Fn(&T) -> bool) {
        let ids: Vec<usize> = self
            .entries
            .iter()
            .filter(|(_, e)| pred(&e.tag))
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            // Un message déjà posté pour cette attente ne trouvera plus rien : sans effet.
            self.complete(id);
        }
    }

    pub fn contains(&self, pred: impl Fn(&T) -> bool) -> bool {
        self.entries.values().any(|e| pred(&e.tag))
    }
}

/// Rappel du pool de threads : uniquement un message vers le thread du résident.
unsafe extern "system" fn on_signaled(context: *mut c_void, timed_out: u8) {
    post_with(
        MSG_WAIT_DONE,
        WPARAM(context as usize),
        LPARAM(isize::from(timed_out)),
    );
}

/// Poste `msg` (sans paramètre) à la fenêtre du résident ; utilisable depuis un autre thread.
pub(super) fn post(msg: u32) {
    post_with(msg, WPARAM(0), LPARAM(0));
}

fn post_with(msg: u32, wparam: WPARAM, lparam: LPARAM) {
    let hwnd = HWND(TARGET.load(Ordering::Acquire) as *mut c_void);
    // SAFETY: message sans pointeur ; si la fenêtre n'existe plus, l'envoi échoue sans effet.
    if let Err(e) = unsafe { PostMessageW(Some(hwnd), msg, wparam, lparam) } {
        // File pleine ou fenêtre détruite (arrêt) : l'événement est perdu, à savoir.
        log::warn!("message {msg:#x} non transmis au résident : {e}");
    }
}
