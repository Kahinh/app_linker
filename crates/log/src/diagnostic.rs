//! Diagnostic exportable (#64) : configuration, journaux, rapports de plantage et informations
//! système dans un zip que l'utilisateur joint lui-même à une issue. Rien n'est envoyé.
//!
//! Les chemins personnels peuvent être masqués (`C:\Users\Prénom` → `%USERPROFILE%`), dans
//! toutes leurs écritures : telles quelles, échappées en JSON, avec des `/`.

use std::fs;
use std::io;
use std::path::Path;

use crate::{FILES, crash, file_path, time};

/// Un fichier de l'archive : nom (avec `/`) et contenu.
pub type Entry = (String, Vec<u8>);

/// Ce qui remplace une valeur personnelle, par ordre d'application (la plus longue d'abord).
#[derive(Debug, Default)]
pub struct Masks(Vec<(String, String)>);

impl Masks {
    /// Masques tirés de l'environnement : dossier du profil, puis nom d'utilisateur dans un chemin.
    #[must_use]
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Self {
        let mut masks = Vec::new();
        if let Some(profile) = var("USERPROFILE").filter(|p| p.len() > 3) {
            masks.push((profile, "%USERPROFILE%".to_owned()));
        }
        if let Some(user) = var("USERNAME").filter(|u| !u.is_empty()) {
            masks.push((format!(r"\{user}\"), r"\%USERNAME%\".to_owned()));
        }
        Self(masks)
    }

    /// Remplace chaque valeur personnelle, sans tenir compte de la casse (les chemins Windows
    /// n'en tiennent pas compte non plus).
    #[must_use]
    pub fn apply(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for (secret, label) in &self.0 {
            for (from, to) in spellings(secret, label) {
                text = replace_ignoring_case(&text, &from, &to);
            }
        }
        text
    }
}

/// Une valeur telle qu'écrite dans un journal, dans du JSON (`\\`) ou avec des `/`.
fn spellings(secret: &str, label: &str) -> [(String, String); 3] {
    [
        (secret.replace('\\', r"\\"), label.replace('\\', r"\\")),
        (secret.to_owned(), label.to_owned()),
        (secret.replace('\\', "/"), label.replace('\\', "/")),
    ]
}

fn replace_ignoring_case(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return text.to_owned();
    }
    // Minuscules ASCII seulement : les positions en octets restent valables dans `text`.
    let haystack = text.to_ascii_lowercase();
    let needle = from.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (at, _) in haystack.match_indices(&needle) {
        out.push_str(&text[last..at]);
        out.push_str(to);
        last = at + needle.len();
    }
    out.push_str(&text[last..]);
    out
}

/// Où trouver les fichiers à joindre.
pub struct Sources<'a> {
    /// Dossier de la configuration (`config.json` et ses sauvegardes).
    pub config_dir: Option<&'a Path>,
    /// Dossier des journaux du résident (celui de l'interface est `ui` dedans).
    pub logs_dir: Option<&'a Path>,
    /// Masquage de la configuration (arguments, requêtes d'URI) ; `None` : jointe telle quelle.
    /// Un fichier qu'il ne sait pas lire n'est pas joint.
    pub redact_config: Option<fn(&str) -> Option<String>>,
}

/// Fichiers du diagnostic, chemins personnels masqués si `masks` n'est pas vide.
/// `system` : informations sur le poste, déjà rédigées par l'appelant.
#[must_use]
pub fn collect(sources: &Sources, system: &str, masks: &Masks) -> Vec<Entry> {
    let mut entries = vec![("system.txt".to_owned(), masks.apply(system).into_bytes())];
    if let Some(dir) = sources.config_dir {
        for name in ["config.json", "config.json.bak"] {
            add_config(
                &mut entries,
                &dir.join(name),
                name,
                masks,
                sources.redact_config,
            );
        }
    }
    if let Some(dir) = sources.logs_dir {
        add_logs(&mut entries, dir, "logs", masks);
        add_logs(&mut entries, &dir.join("ui"), "logs/ui", masks);
    }
    entries
}

fn add_logs(entries: &mut Vec<Entry>, dir: &Path, prefix: &str, masks: &Masks) {
    let logs = (0..FILES).map(|index| file_path(dir, index));
    for path in logs.chain(crash::reports(dir)) {
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            add(entries, &path, &format!("{prefix}/{name}"), masks);
        }
    }
}

fn add_config(
    entries: &mut Vec<Entry>,
    path: &Path,
    name: &str,
    masks: &Masks,
    redact: Option<fn(&str) -> Option<String>>,
) {
    let Some(redact) = redact else {
        return add(entries, path, name, masks);
    };
    let Ok(bytes) = fs::read(path) else {
        return add(entries, path, name, masks); // absent ou illisible : signalé comme ailleurs
    };
    let text = String::from_utf8_lossy(&bytes);
    match redact(&text) {
        Some(redacted) => entries.push((name.to_owned(), masks.apply(&redacted).into_bytes())),
        None => entries.push((
            format!("{name}.masqué.txt"),
            "Fichier illisible : non joint, pour ne rien divulguer.".into(),
        )),
    }
}

/// Un fichier absent est simplement omis ; un fichier illisible est signalé dans l'archive.
fn add(entries: &mut Vec<Entry>, path: &Path, name: &str, masks: &Masks) {
    match fs::read(path) {
        Ok(bytes) => {
            let text = masks.apply(&String::from_utf8_lossy(&bytes));
            entries.push((name.to_owned(), text.into_bytes()));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => entries.push((format!("{name}.erreur.txt"), e.to_string().into_bytes())),
    }
}

/// Archive zip sans compression (« stored ») : lisible par l'Explorateur et tous les outils,
/// sans dépendance. Les journaux sont bornés (3 × 1 Mo par programme).
#[must_use]
pub fn zip(entries: &[Entry]) -> Vec<u8> {
    let (date, time) = time::dos_now();
    let mut out = Vec::new();
    let mut directory = Vec::new();
    for (name, data) in entries {
        let offset = u32_of(out.len());
        let crc = crc32(data);
        let size = u32_of(data.len());
        let name = name.as_bytes();
        // En-tête local : signature, version 2.0, drapeau UTF-8, stocké, date, CRC, tailles.
        out.extend(0x0403_4b50_u32.to_le_bytes());
        out.extend(common_header(date, time, crc, size, name));
        out.extend(0_u16.to_le_bytes()); // champ extra
        out.extend(name);
        out.extend(data);
        // Entrée du répertoire central correspondante.
        directory.extend(0x0201_4b50_u32.to_le_bytes());
        directory.extend(20_u16.to_le_bytes()); // créé par : 2.0
        directory.extend(common_header(date, time, crc, size, name));
        directory.extend([0_u8; 12]); // extra, commentaire, disque, attributs internes et externes
        directory.extend(offset.to_le_bytes());
        directory.extend(name);
    }
    let start = u32_of(out.len());
    let count = u16::try_from(entries.len()).unwrap_or(u16::MAX);
    let length = u32_of(directory.len());
    out.extend(directory);
    out.extend(0x0605_4b50_u32.to_le_bytes());
    out.extend([0_u8; 4]); // disques
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(length.to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend(0_u16.to_le_bytes()); // commentaire
    out
}

/// Champs communs à l'en-tête local et au répertoire central, de la version au champ extra exclu.
fn common_header(date: u16, time: u16, crc: u32, size: u32, name: &[u8]) -> Vec<u8> {
    const UTF8: u16 = 1 << 11;
    let mut header = Vec::with_capacity(26);
    header.extend(20_u16.to_le_bytes());
    header.extend(UTF8.to_le_bytes());
    header.extend(0_u16.to_le_bytes()); // stocké
    header.extend(time.to_le_bytes());
    header.extend(date.to_le_bytes());
    header.extend(crc.to_le_bytes());
    header.extend(size.to_le_bytes());
    header.extend(size.to_le_bytes());
    header.extend(u16::try_from(name.len()).unwrap_or(u16::MAX).to_le_bytes());
    header
}

fn u32_of(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// CRC-32 (IEEE, polynôme réfléchi `0xEDB88320`), bit à bit : quelques Mo, une fois par export.
fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[cfg(test)]
#[path = "diagnostic_tests.rs"]
mod tests;
