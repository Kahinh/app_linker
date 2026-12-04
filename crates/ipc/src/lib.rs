//! Protocole entre le résident `applinker.exe` et l'interface `applinker-ui.exe`.
//!
//! Une trame = longueur (u32 petit-boutiste) + JSON `{ "protocol": n, ... }`. L'interface envoie une
//! [`Request`], le résident répond par une [`Response`] sur la même connexion. Le transport (pipe
//! nommé réservé à l'utilisateur) est l'affaire de `platform` ; ce crate reste pur et testable.
//!
//! Règles : R-I1, un champ ajouté est optionnel (`#[serde(default)]`) et ne change pas la version ;
//! R-I2, tout autre changement incrémente [`PROTOCOL`] et le résident répond [`Response::Error`]
//! à une version qu'il ne connaît pas.

use std::io::{Read, Write};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Version du protocole.
pub const PROTOCOL: u32 = 1;

/// Taille maximale d'une trame, préfixe compris : tient dans le tampon du pipe.
pub const MAX_FRAME: usize = 64 * 1024;

const PREFIX: usize = 4;

/// Demande de l'interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Request {
    /// État courant : suspension, phase et apps en cours de chaque dossier.
    State,
    /// La configuration a été enregistrée : la relire et l'appliquer (sans rien lancer).
    Reload,
    OpenFolder {
        folder: String,
    },
    CloseFolder {
        folder: String,
    },
    Pause,
    Resume,
    /// Dernières actions du résident (R-I1 : demande ajoutée ; un résident plus ancien répond
    /// par une erreur, que l'interface traite comme « aucune activité »).
    Activity,
    /// Arrêt du résident (désinstallation, mise à jour) ; les apps gérées restent ouvertes.
    /// R-I1 : demande ajoutée ; un résident plus ancien répond par une erreur.
    Quit,
}

/// Réponse du résident.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Response {
    State(State),
    Done,
    Error {
        message: String,
    },
    /// De la plus ancienne à la plus récente.
    Activity {
        entries: Vec<Activity>,
    },
}

/// Une action du résident, pour le journal d'activité de l'interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activity {
    /// Heure de l'action, en millisecondes depuis l'époque Unix.
    pub at: u64,
    pub what: ActivityKind,
    /// Nom du dossier ou de l'app concernée, tel qu'il était au moment de l'action.
    pub name: String,
    /// Identifiant de l'app concernée (absent pour un dossier).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    /// Raison d'un échec, telle que Windows l'a donnée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Nature d'une action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    FolderOpened,
    FolderClosed,
    Launched,
    LaunchFailed,
    NotDetected,
    Closed,
}

/// État du résident vu par l'interface.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub paused: bool,
    /// Configuration illisible au démarrage : le résident tourne à vide.
    #[serde(default)]
    pub config_error: bool,
    pub folders: Vec<FolderState>,
}

/// Un dossier, dans l'ordre de la configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderState {
    pub id: String,
    pub phase: Phase,
    /// Identifiants des apps du dossier en cours d'exécution.
    pub running: Vec<String>,
}

/// Phase d'un dossier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Idle,
    Active,
    PendingClose,
    Closing,
}

/// Erreur de protocole ou de transport.
#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// Trame tronquée, trop longue, ou JSON invalide.
    Malformed(String),
    /// Version de protocole inconnue de ce côté.
    Version(u32),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "communication avec App Linker : {e}"),
            Self::Malformed(e) => write!(f, "message invalide : {e}"),
            Self::Version(v) => write!(
                f,
                "version de protocole {v} inconnue (attendue : {PROTOCOL})"
            ),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

#[derive(Serialize)]
struct Outgoing<'a, T> {
    protocol: u32,
    #[serde(flatten)]
    body: &'a T,
}

#[derive(Deserialize)]
struct VersionOnly {
    protocol: u32,
}

/// Trame complète (préfixe + JSON) pour `message`.
///
/// # Errors
/// Message trop long pour une trame.
pub fn encode<T: Serialize>(message: &T) -> Result<Vec<u8>, Error> {
    let json = serde_json::to_vec(&Outgoing {
        protocol: PROTOCOL,
        body: message,
    })
    .map_err(|e| Error::Malformed(e.to_string()))?;
    let len = u32::try_from(json.len())
        .ok()
        .filter(|_| json.len() + PREFIX <= MAX_FRAME)
        .ok_or_else(|| Error::Malformed(format!("{} octets, au-delà de la limite", json.len())))?;
    let mut frame = Vec::with_capacity(PREFIX + json.len());
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(&json);
    Ok(frame)
}

/// Message contenu dans une trame complète.
///
/// # Errors
/// Trame incohérente, version inconnue ou contenu invalide.
pub fn decode<T: DeserializeOwned>(frame: &[u8]) -> Result<T, Error> {
    let (prefix, json) = frame
        .split_first_chunk::<PREFIX>()
        .ok_or_else(|| Error::Malformed("trame tronquée".into()))?;
    if usize::try_from(u32::from_le_bytes(*prefix)).ok() != Some(json.len()) {
        return Err(Error::Malformed("longueur annoncée incohérente".into()));
    }
    // La version d'abord : une demande d'une autre version peut avoir une autre forme.
    let version: VersionOnly =
        serde_json::from_slice(json).map_err(|e| Error::Malformed(e.to_string()))?;
    if version.protocol != PROTOCOL {
        return Err(Error::Version(version.protocol));
    }
    // Le champ `protocol` est ignoré par le message lui-même.
    serde_json::from_slice(json).map_err(|e| Error::Malformed(e.to_string()))
}

/// Lit une trame complète sur un flux.
///
/// # Errors
/// Flux interrompu ou trame trop longue.
pub fn read_frame(stream: &mut impl Read) -> Result<Vec<u8>, Error> {
    let mut prefix = [0; PREFIX];
    stream.read_exact(&mut prefix)?;
    let len = usize::try_from(u32::from_le_bytes(prefix)).unwrap_or(usize::MAX);
    if len > MAX_FRAME - PREFIX {
        return Err(Error::Malformed(format!("trame de {len} octets annoncée")));
    }
    let mut frame = vec![0; PREFIX + len];
    frame[..PREFIX].copy_from_slice(&prefix);
    stream.read_exact(&mut frame[PREFIX..])?;
    Ok(frame)
}

/// Côté interface : envoie `request` et attend la réponse.
///
/// # Errors
/// Transport ou protocole ; une [`Response::Error`] est une réponse valide, pas une erreur ici.
pub fn exchange(stream: &mut (impl Read + Write), request: &Request) -> Result<Response, Error> {
    stream.write_all(&encode(request)?)?;
    stream.flush()?;
    decode(&read_frame(stream)?)
}

#[cfg(test)]
mod tests;
