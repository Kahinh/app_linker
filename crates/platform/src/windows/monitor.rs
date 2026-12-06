//! Surveillance des processus (#15) : démarrages par le shell hook, fins par attente noyau.
//!
//! Au repos, aucun coût : pas de minuteur, pas de polling. Une fenêtre qui apparaît coûte
//! une lecture de PID et, au plus, une lecture de chemin ; seuls les noms d'image retenus sont suivis.

use std::collections::{HashMap, HashSet};

use applinker_core::engine::{ProcessInfo, ProcessKey};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{INFINITE, PROCESS_SYNCHRONIZE};
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

use super::process::{
    CloseRequest, Process, is_asking_user, is_child_process, request_close, snapshot, terminate,
    verify,
};
use super::waits::Waits;
use crate::shell::{CloseOutcome, ShellEvent};

/// Raison d'une attente.
enum Purpose {
    /// Signaler la fin d'un processus surveillé.
    Exit(ProcessKey),
    /// Arrêter de force si la fermeture propre n'a pas abouti dans le délai.
    ForceClose(ProcessInfo),
}

#[derive(Default)]
pub(super) struct Monitor {
    names: HashSet<String>,
    /// PID des processus suivis : tant qu'on garde leur handle, un PID ne peut pas être réutilisé.
    watched: HashMap<u32, ProcessKey>,
    waits: Waits<Purpose>,
}

impl Monitor {
    pub fn set_names(&mut self, names: HashSet<String>) {
        self.names = names;
    }

    /// Une fenêtre de premier niveau vient d'être créée.
    pub fn on_window_created(&mut self, hwnd: HWND) -> Option<ProcessInfo> {
        // Rien de surveillé (aucun dossier actif) : aucune fenêtre ne coûte un appel système.
        if self.names.is_empty() {
            return None;
        }
        let mut pid = 0u32;
        // SAFETY: fenêtre transmise par le shell ; `pid` est un tampon valide.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
        if pid == 0 || self.watched.contains_key(&pid) {
            return None;
        }
        let process = Process::open(pid, PROCESS_SYNCHRONIZE).ok()?;
        // Nom d'abord : la date de création n'est lue que pour un processus surveillé.
        let image = process.image().ok()?;
        if !self.is_watched_name(&image) {
            return None;
        }
        let info = process.info_with(pid, image).ok()?;
        // Fenêtre d'un processus enfant (Electron, Chromium…) : l'app est sa racine, déjà vue ou
        // à venir ; sinon il déclencherait un dossier puis disparaîtrait à la réconciliation (#139).
        if is_child_process(pid, file_name(&info.image)) {
            return None;
        }
        self.watch(process, &info).then_some(info)
    }

    /// Abandonne les arrêts forcés programmés (suspension) : une fermeture propre déjà demandée
    /// suit son cours, mais rien n'est plus tué (#139).
    pub fn cancel_forced_closes(&mut self) {
        self.waits.cancel(|p| matches!(p, Purpose::ForceClose(_)));
    }

    /// Suit un processus connu (lancé par App Linker) ; `false` s'il n'est pas retenu ou déjà suivi.
    pub fn track(&mut self, info: &ProcessInfo) -> bool {
        if !self.is_watched_name(&info.image) || self.watched.contains_key(&info.key.pid) {
            return false;
        }
        match verify(info, PROCESS_SYNCHRONIZE) {
            Ok(Some(process)) => self.watch(process, info),
            _ => false,
        }
    }

    /// Processus retenus en cours, désormais suivis (déjà suivis compris).
    pub fn snapshot(&mut self) -> Vec<ProcessInfo> {
        let names = &self.names;
        let found = snapshot(|name| names.contains(&name.to_lowercase())).unwrap_or_else(|e| {
            log::error!("instantané des processus : {e}");
            Vec::new()
        });
        for info in &found {
            if !self.watched.contains_key(&info.key.pid) {
                self.track(info);
            }
        }
        found
    }

    /// Fermeture propre, puis arrêt forcé après `force_after_ms` si fourni.
    pub fn close(&mut self, process: &ProcessInfo, force_after_ms: Option<u32>) -> CloseOutcome {
        match (request_close(process), force_after_ms) {
            (Ok(CloseRequest::Sent(_)), ms) => {
                if let Some(ms) = ms {
                    self.force_later(process, ms);
                }
                CloseOutcome::Requested
            }
            (Ok(CloseRequest::NoWindow), Some(_)) => force_now(process),
            (Ok(CloseRequest::NoWindow), None) => CloseOutcome::NoWindow,
            (Ok(CloseRequest::Gone), _) => CloseOutcome::Gone,
            (Err(e), _) => {
                log::warn!("fermeture de {} : {e}", process.image);
                CloseOutcome::Failed
            }
        }
    }

    /// Une attente s'est terminée ; renvoie l'événement à transmettre au résident.
    pub fn on_wait_done(&mut self, id: usize, timed_out: bool) -> Option<ShellEvent> {
        match self.waits.complete(id)? {
            Purpose::Exit(key) => {
                self.watched.remove(&key.pid);
                Some(ShellEvent::ProcessExited(key))
            }
            Purpose::ForceClose(process) => {
                if timed_out {
                    if is_asking_user(process.key.pid) {
                        log::info!(
                            "{} attend une réponse de l'utilisateur : pas d'arrêt forcé",
                            process.image
                        );
                    } else {
                        force_now(&process);
                    }
                }
                None
            }
        }
    }

    fn watch(&mut self, process: Process, info: &ProcessInfo) -> bool {
        match self
            .waits
            .register(process, INFINITE, Purpose::Exit(info.key))
        {
            Ok(()) => {
                self.watched.insert(info.key.pid, info.key);
                true
            }
            Err(e) => {
                log::warn!("suivi de {} impossible : {e}", info.image);
                false
            }
        }
    }

    fn force_later(&mut self, process: &ProcessInfo, ms: u32) {
        let pending = |p: &Purpose| matches!(p, Purpose::ForceClose(q) if q.key == process.key);
        if self.waits.contains(pending) {
            return;
        }
        let Ok(Some(handle)) = verify(process, PROCESS_SYNCHRONIZE) else {
            return; // déjà terminé
        };
        let purpose = Purpose::ForceClose(process.clone());
        if let Err(e) = self.waits.register(handle, ms, purpose) {
            log::warn!("délai d'arrêt forcé non armé : {e}");
        }
    }

    fn is_watched_name(&self, image: &str) -> bool {
        self.names.contains(&file_name(image).to_lowercase())
    }
}

fn file_name(image: &str) -> &str {
    image.rsplit(['\\', '/']).next().unwrap_or(image)
}

/// R-P2 : appelé seulement quand le moteur a autorisé l'arrêt forcé.
fn force_now(process: &ProcessInfo) -> CloseOutcome {
    match terminate(process) {
        Ok(true) => {
            log::info!("{} arrêté de force", process.image);
            CloseOutcome::Forced
        }
        Ok(false) => CloseOutcome::Gone,
        Err(e) => {
            log::warn!("arrêt forcé de {} : {e}", process.image);
            CloseOutcome::Failed
        }
    }
}
