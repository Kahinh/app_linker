//! Identité de l'utilisateur courant (SID), pour nommer et protéger le pipe de l'IPC.

use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{EqualSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::core::PWSTR;

use super::Error;

/// Utilisateur propriétaire d'un jeton (`TOKEN_USER` et le SID qu'il référence, dans un tampon aligné).
pub(super) struct User(Vec<u64>);

impl User {
    /// Utilisateur du processus courant.
    pub fn current() -> Result<Self, Error> {
        // SAFETY: pseudo-handle du processus courant, valide sans fermeture.
        Self::of_process(unsafe { GetCurrentProcess() })
    }

    /// Utilisateur du processus `pid`.
    pub fn of_pid(pid: u32) -> Result<Self, Error> {
        // SAFETY: droit minimal ; handle fermé ci-dessous.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }?;
        let user = Self::of_process(process);
        // SAFETY: handle ouvert ci-dessus, fermé une seule fois.
        let _ = unsafe { CloseHandle(process) };
        user
    }

    fn of_process(process: HANDLE) -> Result<Self, Error> {
        let mut token = HANDLE::default();
        // SAFETY: handle de processus valide ; jeton fermé ci-dessous.
        unsafe { OpenProcessToken(process, TOKEN_QUERY, &raw mut token) }?;
        let user = read_token_user(token);
        // SAFETY: jeton ouvert ci-dessus, fermé une seule fois.
        let _ = unsafe { CloseHandle(token) };
        user
    }

    fn token_user(&self) -> &TOKEN_USER {
        // SAFETY: tampon rempli par GetTokenInformation(TokenUser), aligné sur 8 octets et
        // assez grand (taille demandée par le système) ; il vit aussi longtemps que `self`.
        unsafe { &*self.0.as_ptr().cast::<TOKEN_USER>() }
    }

    /// SID sous forme texte (`S-1-5-21-…`).
    pub fn sid_string(&self) -> Result<String, Error> {
        let mut text = PWSTR::null();
        // SAFETY: SID valide (voir `token_user`) ; la chaîne allouée est libérée ci-dessous.
        unsafe { ConvertSidToStringSidW(self.token_user().User.Sid, &raw mut text) }?;
        // SAFETY: chaîne terminée par NUL renvoyée par le système.
        let sid = unsafe { text.to_string() };
        // SAFETY: allocation LocalAlloc rendue par ConvertSidToStringSidW, libérée une fois.
        unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
        sid.map_err(|_| Error::from_hresult(windows::core::HRESULT(-1)))
    }

    pub fn same_as(&self, other: &Self) -> bool {
        // SAFETY: deux SID valides (voir `token_user`).
        unsafe { EqualSid(self.token_user().User.Sid, other.token_user().User.Sid) }.is_ok()
    }
}

fn read_token_user(token: HANDLE) -> Result<User, Error> {
    let mut needed = 0u32;
    // SAFETY: première demande sans tampon pour obtenir la taille ; l'échec attendu est ignoré.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &raw mut needed) };
    let words = usize::try_from(needed).unwrap_or(0).div_ceil(8);
    let mut buffer = vec![0u64; words.max(1)];
    let size = u32::try_from(buffer.len() * 8).unwrap_or(u32::MAX);
    // SAFETY: tampon aligné de `size` octets, écrit par le système.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            size,
            &raw mut needed,
        )
    }?;
    Ok(User(buffer))
}
