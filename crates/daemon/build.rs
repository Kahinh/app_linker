//! Intègre l'icône de l'app à `applinker.exe` (raccourci du menu Démarrer, Gestionnaire des
//! tâches, applications au démarrage). Le fichier `.res` est écrit ici, sans `rc.exe` ni
//! dépendance de build : `link.exe` l'accepte tel quel.

use std::{env, fs, path::PathBuf};

const ICON: &str = "assets/applinker.ico";
/// Premier groupe d'icônes de l'exe : celui que l'Explorateur et les raccourcis affichent.
const GROUP_ID: u16 = 1;
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const LANG_NEUTRAL: u16 = 0;

fn main() -> Result<(), String> {
    println!("cargo:rerun-if-changed={ICON}");
    let windows = env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let msvc = env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc");
    if !(windows && msvc) {
        return Ok(());
    }
    let ico = fs::read(ICON).map_err(|e| format!("{ICON} illisible : {e}"))?;
    let res = resource_file(&ico).map_err(|e| format!("{ICON} invalide : {e}"))?;
    let out = PathBuf::from(env::var("OUT_DIR").map_err(|e| e.to_string())?).join("applinker.res");
    fs::write(&out, res).map_err(|e| format!("écriture de {} : {e}", out.display()))?;
    println!("cargo:rustc-link-arg-bins={}", out.display());
    Ok(())
}

/// Fichier `.res` : une entrée vide, une ressource `RT_ICON` par image, puis le groupe qui
/// les référence (`GRPICONDIR`, entrées de 14 octets terminées par l'identifiant).
fn resource_file(ico: &[u8]) -> Result<Vec<u8>, String> {
    let count = usize::from(u16_at(ico, 4)?);
    let mut res = Vec::new();
    push_resource(&mut res, 0, 0, &[])?;
    let mut group = Vec::with_capacity(6 + 14 * count);
    group.extend_from_slice(&ico[..6]);
    for i in 0..count {
        let entry = ico
            .get(6 + 16 * i..6 + 16 * (i + 1))
            .ok_or("entrée tronquée")?;
        let size = u32_at(entry, 8)? as usize;
        let offset = u32_at(entry, 12)? as usize;
        let image = ico.get(offset..offset + size).ok_or("image tronquée")?;
        let id = u16::try_from(i + 1).map_err(|_| "trop d'images")?;
        push_resource(&mut res, RT_ICON, id, image)?;
        group.extend_from_slice(&entry[..12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    push_resource(&mut res, RT_GROUP_ICON, GROUP_ID, &group)?;
    Ok(res)
}

/// En-tête `RESOURCEHEADER` avec type et nom numériques (0xFFFF + ordinal), données alignées
/// sur 4 octets.
fn push_resource(res: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) -> Result<(), String> {
    const HEADER_SIZE: u32 = 32;
    let size = u32::try_from(data.len()).map_err(|_| "ressource trop grande")?;
    res.extend_from_slice(&size.to_le_bytes());
    res.extend_from_slice(&HEADER_SIZE.to_le_bytes());
    for ordinal in [kind, id] {
        res.extend_from_slice(&0xFFFFu16.to_le_bytes());
        res.extend_from_slice(&ordinal.to_le_bytes());
    }
    res.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    let flags: u16 = if kind == 0 { 0 } else { 0x1010 }; // MOVEABLE | DISCARDABLE
    res.extend_from_slice(&flags.to_le_bytes());
    res.extend_from_slice(&LANG_NEUTRAL.to_le_bytes());
    res.extend_from_slice(&0u32.to_le_bytes()); // Version
    res.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    res.extend_from_slice(data);
    res.resize(res.len().next_multiple_of(4), 0);
    Ok(())
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16, String> {
    let b = bytes.get(at..at + 2).ok_or("fichier tronqué")?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, String> {
    let b = bytes.get(at..at + 4).ok_or("fichier tronqué")?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
