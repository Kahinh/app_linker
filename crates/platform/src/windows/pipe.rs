//! Pipe nommé du résident, pour l'interface : `\\.\pipe\AppLinker-<SID>`, réservé à l'utilisateur.
//!
//! Aucun thread : chaque opération est asynchrone (`OVERLAPPED`) et sa fin réveille la boucle de
//! messages par [`MSG_PIPE`], comme les attentes de processus. Une seule connexion à la fois ; une
//! demande, une réponse, puis lecture de la suivante jusqu'à ce que l'interface ferme le pipe.
//! Le contenu des trames est l'affaire du résident (crate `ipc`).

use std::fs::File;
use std::os::windows::io::AsRawHandle;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
};
use windows::Win32::System::IO::{
    CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId,
    PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE, PIPE_WAIT,
};
use windows::Win32::System::Threading::{
    CreateEventW, INFINITE, RegisterWaitForSingleObject, ResetEvent, SetEvent, UnregisterWaitEx,
    WT_EXECUTEONLYONCE,
};
use windows::core::HSTRING;

use super::Error;
use super::user::User;
use super::waits;

/// Message posté quand l'opération en cours sur le pipe se termine.
pub(super) const MSG_PIPE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 4;

/// Taille d'une trame au plus (voir `applinker_ipc::MAX_FRAME`), et des tampons du pipe.
const FRAME: u32 = 64 * 1024;
/// Une réponse qui ne peut pas être écrite dans ce délai (client qui ne lit pas) est abandonnée.
const WRITE_TIMEOUT_MS: u32 = 1_000;
/// L'interface envoie sa demande dès la connexion : un client resté muet au-delà libère
/// l'unique connexion pour les suivants (#141). Attente ponctuelle, seulement client connecté.
const READ_IDLE_MS: u32 = 5_000;

/// Nom du pipe de l'utilisateur courant.
///
/// # Errors
/// Identité de l'utilisateur illisible.
pub fn pipe_name() -> Result<String, Error> {
    Ok(format!(
        r"\\.\pipe\AppLinker-{}",
        User::current()?.sid_string()?
    ))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Connecting,
    Reading,
    /// Plus d'opération en cours (échec journalisé) : l'IPC est indisponible.
    Stopped,
}

pub(super) struct PipeServer {
    pipe: HANDLE,
    event: HANDLE,
    /// Adresses stables tant qu'une opération est en cours : en boîte, jamais déplacées.
    overlapped: Box<OVERLAPPED>,
    /// Alloué à la connexion d'un client, rendu à sa déconnexion : l'interface est presque
    /// toujours fermée (#143). Jamais redimensionné pendant une lecture.
    buffer: Vec<u8>,
    stage: Stage,
    wait: Option<HANDLE>,
}

impl PipeServer {
    /// Crée le pipe et attend la première connexion.
    pub fn start() -> Result<Self, Error> {
        let name = HSTRING::from(pipe_name()?);
        let sid = User::current()?.sid_string()?;
        let pipe = create_pipe(&name, &sid)?;
        // SAFETY: événement anonyme à réinitialisation manuelle, fermé par `Drop`.
        let event = match unsafe { CreateEventW(None, true, false, None) } {
            Ok(event) => event,
            Err(e) => {
                // SAFETY: pipe créé ci-dessus, fermé une seule fois.
                let _ = unsafe { CloseHandle(pipe) };
                return Err(e);
            }
        };
        let mut server = Self {
            pipe,
            event,
            overlapped: Box::default(),
            buffer: Vec::new(),
            stage: Stage::Stopped,
            wait: None,
        };
        server.listen()?;
        Ok(server)
    }

    /// Plus aucune opération en cours : l'IPC est à recréer.
    pub fn is_stopped(&self) -> bool {
        self.stage == Stage::Stopped
    }

    /// L'opération en cours est terminée ; renvoie une demande complète à traiter, s'il y en a une.
    /// La réponse est ensuite donnée à [`Self::reply`].
    pub fn on_signaled(&mut self) -> Option<Vec<u8>> {
        self.unregister();
        let mut transferred = 0u32;
        // SAFETY: opération lancée sur ce pipe avec `self.overlapped`, terminée (événement signalé).
        let done = unsafe {
            GetOverlappedResult(
                self.pipe,
                &raw const *self.overlapped,
                &raw mut transferred,
                false,
            )
        };
        match (self.stage, done) {
            (Stage::Connecting, Ok(())) => {
                self.read();
                None
            }
            (Stage::Reading, Ok(())) => {
                let len = usize::try_from(transferred)
                    .unwrap_or(0)
                    .min(self.buffer.len());
                Some(self.buffer[..len].to_vec())
            }
            // Client parti (pipe brisé), message trop long, échec : on attend le suivant.
            (Stage::Connecting | Stage::Reading, Err(_)) => {
                self.restart();
                None
            }
            (Stage::Stopped, _) => None,
        }
    }

    /// Écrit la réponse à la dernière demande, puis attend la suivante.
    pub fn reply(&mut self, response: &[u8]) {
        if let Err(e) = self.write(response) {
            log::warn!("réponse à l'interface non envoyée : {e}");
            self.restart();
            return;
        }
        self.read();
    }

    fn write(&mut self, response: &[u8]) -> Result<(), Error> {
        self.reset_overlapped()?;
        // SAFETY: tampon emprunté jusqu'à la fin de l'écriture, attendue ci-dessous (ou annulée).
        let started = unsafe {
            WriteFile(
                self.pipe,
                Some(response),
                None,
                Some(&raw mut *self.overlapped),
            )
        };
        pending_ok(started)?;
        let mut written = 0u32;
        // SAFETY: écriture lancée ci-dessus avec `self.overlapped`.
        let done = unsafe {
            GetOverlappedResultEx(
                self.pipe,
                &raw const *self.overlapped,
                &raw mut written,
                WRITE_TIMEOUT_MS,
                false,
            )
        };
        if done.is_err() {
            self.cancel();
        }
        done
    }

    fn listen(&mut self) -> Result<(), Error> {
        self.stage = Stage::Connecting;
        self.reset_overlapped()?;
        // SAFETY: `self.overlapped` reste à la même adresse jusqu'à la fin de l'opération.
        match unsafe { ConnectNamedPipe(self.pipe, Some(&raw mut *self.overlapped)) } {
            Ok(()) => {}
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {}
            // Client connecté entre la création et l'appel : l'événement n'est pas signalé.
            Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => {
                // SAFETY: événement possédé par ce serveur.
                unsafe { SetEvent(self.event) }?;
            }
            Err(e) => {
                self.stage = Stage::Stopped;
                return Err(e);
            }
        }
        self.arm(INFINITE)
    }

    fn read(&mut self) {
        self.stage = Stage::Reading;
        if self.buffer.is_empty() {
            self.buffer = vec![0; FRAME as usize];
        }
        let started = self.reset_overlapped().and_then(|()| {
            // SAFETY: tampon (sur le tas) et `OVERLAPPED` en boîte, à adresse stable, possédés par ce serveur
            // et gardés jusqu'à la fin de la lecture (annulée et attendue dans `Drop`).
            pending_ok(unsafe {
                ReadFile(
                    self.pipe,
                    Some(&mut self.buffer),
                    None,
                    Some(&raw mut *self.overlapped),
                )
            })
        });
        // Délai écoulé : `on_signaled` trouve la lecture inachevée et libère la connexion.
        if started.and_then(|()| self.arm(READ_IDLE_MS)).is_err() {
            self.restart();
        }
    }

    /// Déconnecte le client courant et attend le suivant.
    fn restart(&mut self) {
        self.cancel();
        // SAFETY: pipe possédé ; sans client, l'appel échoue sans effet.
        let _ = unsafe { DisconnectNamedPipe(self.pipe) };
        // Plus aucune opération ne le touche (annulée et attendue ci-dessus).
        self.buffer = Vec::new();
        if let Err(e) = self.listen() {
            // Recréé à la prochaine sortie de veille ou au déverrouillage.
            self.stage = Stage::Stopped;
            log::error!("IPC indisponible : {e}");
        }
    }

    fn reset_overlapped(&mut self) -> Result<(), Error> {
        *self.overlapped = OVERLAPPED {
            hEvent: self.event,
            ..OVERLAPPED::default()
        };
        // SAFETY: événement possédé par ce serveur.
        unsafe { ResetEvent(self.event) }
    }

    fn arm(&mut self, timeout_ms: u32) -> Result<(), Error> {
        let mut wait = HANDLE::default();
        // SAFETY: événement possédé, gardé jusqu'au désenregistrement ; aucun contexte.
        unsafe {
            RegisterWaitForSingleObject(
                &raw mut wait,
                self.event,
                Some(on_signaled),
                None,
                timeout_ms,
                WT_EXECUTEONLYONCE,
            )
        }?;
        self.wait = Some(wait);
        Ok(())
    }

    fn unregister(&mut self) {
        if let Some(wait) = self.wait.take() {
            // SAFETY: attente enregistrée par `arm`, désenregistrée une fois ; INVALID_HANDLE_VALUE
            // attend la fin d'un rappel en cours, qui ne fait que poster un message.
            let _ = unsafe {
                UnregisterWaitEx(wait, Some(windows::Win32::Foundation::INVALID_HANDLE_VALUE))
            };
        }
    }

    /// Annule l'opération en cours et attend qu'elle ne touche plus aux tampons.
    fn cancel(&mut self) {
        self.unregister();
        let mut ignored = 0u32;
        // SAFETY: opérations de ce pipe ; l'attente garantit que le système n'écrit plus dans
        // `self.buffer` ni `self.overlapped` (aucune opération : retour immédiat en erreur).
        unsafe {
            if CancelIoEx(self.pipe, Some(&raw const *self.overlapped)).is_ok() {
                let _ = GetOverlappedResult(
                    self.pipe,
                    &raw const *self.overlapped,
                    &raw mut ignored,
                    true,
                );
            }
        }
    }
}

impl Drop for PipeServer {
    fn drop(&mut self) {
        self.cancel();
        // SAFETY: handles possédés, fermés une seule fois, plus aucune opération en cours.
        unsafe {
            let _ = CloseHandle(self.pipe);
            let _ = CloseHandle(self.event);
        }
    }
}

/// Démarrage d'une opération asynchrone : « en cours » n'est pas une erreur.
fn pending_ok(started: Result<(), Error>) -> Result<(), Error> {
    match started {
        Err(e) if e.code() != ERROR_IO_PENDING.to_hresult() => Err(e),
        _ => Ok(()),
    }
}

/// Pipe accessible au seul utilisateur courant, instance unique (pas d'usurpation du nom),
/// clients distants refusés.
fn create_pipe(name: &HSTRING, sid: &str) -> Result<HANDLE, Error> {
    let sddl = HSTRING::from(format!("D:P(A;;GA;;;{sid})"));
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: chaîne SDDL valide ; le descripteur alloué est libéré ci-dessous.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &sddl,
            SDDL_REVISION_1,
            &raw mut descriptor,
            None,
        )
    }?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or_default(),
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: false.into(),
    };
    // SAFETY: nom et attributs valides pendant l'appel.
    let pipe = unsafe {
        CreateNamedPipeW(
            name,
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            FRAME,
            FRAME,
            0,
            Some(&raw const attributes),
        )
    };
    // SAFETY: descripteur alloué par le système, libéré une fois, plus utilisé ensuite.
    unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
    if pipe.is_invalid() {
        return Err(Error::from_thread());
    }
    Ok(pipe)
}

/// Rappel du pool de threads : uniquement un message vers le thread du résident.
unsafe extern "system" fn on_signaled(_: *mut std::ffi::c_void, _: u8) {
    waits::post(MSG_PIPE);
}

/// Côté interface : connexion au résident de l'utilisateur, en vérifiant que le serveur
/// appartient bien à cet utilisateur (un autre compte ne peut pas se faire passer pour lui).
///
/// # Errors
/// Résident absent, occupé au-delà des tentatives, ou serveur d'un autre utilisateur.
pub fn connect_resident() -> std::io::Result<File> {
    const PIPE_BUSY: i32 = 231;
    let name = pipe_name().map_err(std::io::Error::other)?;
    let mut attempts = 0;
    let file = loop {
        match File::options().read(true).write(true).open(&name) {
            Err(e) if e.raw_os_error() == Some(PIPE_BUSY) && attempts < 20 => {
                attempts += 1;
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            other => break other?,
        }
    };
    let mut server = 0u32;
    let handle = HANDLE(file.as_raw_handle());
    // SAFETY: handle de pipe ouvert ci-dessus et gardé par `file`.
    unsafe { GetNamedPipeServerProcessId(handle, &raw mut server) }
        .map_err(std::io::Error::other)?;
    let owner = User::of_pid(server).map_err(std::io::Error::other)?;
    if !owner.same_as(&User::current().map_err(std::io::Error::other)?) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "le pipe d'App Linker appartient à un autre utilisateur",
        ));
    }
    Ok(file)
}
