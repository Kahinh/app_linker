#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use applinker_config::{ConfigError, ConfigStore, Origin};
use applinker_core::{App, AppId, Config, Folder, FolderId, LaunchTarget, Mode, SCHEMA_VERSION};

/// Dossier temporaire unique, supprimé à la fin du test.
struct TempDir(PathBuf);
impl TempDir {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "applinker-config-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        Self(dir)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn app(id: &str) -> App {
    serde_json::from_value(serde_json::json!({
        "id": id, "name": id, "launch": { "exe": format!("C:\\Apps\\{id}.exe") }
    }))
    .unwrap()
}

fn sample() -> Config {
    Config {
        apps: vec![app("a"), app("b")],
        folders: vec![Folder {
            id: FolderId("f".into()),
            name: "F".into(),
            mode: Mode::Main,
            main_app: Some(AppId("a".into())),
            items: vec![AppId("a".into()), AppId("b".into())],
            enabled: true,
            auto_launch: true,
            close_policy: None,
            close_scope: None,
            close_delay_ms: None,
            links: Vec::new(),
            links_window: applinker_core::model::LinksWindow::Dedicated,
            cascade: false,
            conditions: None,
            hotkey: None,
            placements: Vec::new(),
            foreground: None,
        }],
        ..Config::default()
    }
}

#[test]
fn missing_file_gives_default() {
    let t = TempDir::new();
    let loaded = ConfigStore::new(&t.0).load().unwrap();
    assert_eq!(loaded.origin, Origin::Default);
    assert_eq!(loaded.config, Config::default());
    assert!(!t.0.exists(), "charger ne crée rien sur le disque");
}

#[test]
fn save_then_load_round_trips() {
    let t = TempDir::new();
    let mut store = ConfigStore::new(&t.0);
    store.save(&sample()).unwrap();
    let loaded = ConfigStore::new(&t.0).load().unwrap();
    assert_eq!(loaded.origin, Origin::Primary);
    assert_eq!(loaded.config, sample());
    assert!(
        !t.0.join("config.json.tmp").exists(),
        "pas de fichier temporaire résiduel"
    );
}

#[test]
fn corrupted_primary_falls_back_to_backup() {
    let t = TempDir::new();
    let mut store = ConfigStore::new(&t.0);
    store.save(&sample()).unwrap();
    store.save(&sample()).unwrap(); // crée la sauvegarde
    fs::write(t.0.join("config.json"), "{ cassé").unwrap();

    let loaded = ConfigStore::new(&t.0).load().unwrap();
    assert_eq!(loaded.origin, Origin::Backup);
    assert_eq!(loaded.config, sample());
    assert!(matches!(loaded.primary_error, Some(ConfigError::Parse(_))));
}

#[test]
fn saving_over_a_corrupted_primary_keeps_the_good_backup() {
    let t = TempDir::new();
    let mut store = ConfigStore::new(&t.0);
    store.save(&sample()).unwrap();
    store.save(&sample()).unwrap();
    fs::write(t.0.join("config.json"), "{ cassé").unwrap();
    let mut changed = sample();
    changed.folders[0].name = "Renommé".into();
    let mut store = ConfigStore::new(&t.0);
    store.load().unwrap();
    store.save(&changed).unwrap();

    fs::write(t.0.join("config.json"), "{ cassé").unwrap();
    let loaded = ConfigStore::new(&t.0).load().unwrap();
    assert_eq!(loaded.origin, Origin::Backup);
    assert_eq!(
        loaded.config,
        sample(),
        "la bonne sauvegarde n'a pas été écrasée"
    );
}

#[test]
fn oversized_file_is_refused_without_being_read() {
    let t = TempDir::new();
    fs::create_dir_all(&t.0).unwrap();
    let huge = usize::try_from(applinker_config::MAX_CONFIG_BYTES).unwrap() + 1;
    fs::write(t.0.join("config.json"), vec![b' '; huge]).unwrap();
    assert!(matches!(
        ConfigStore::new(&t.0).load(),
        Err(ConfigError::TooLarge)
    ));
}

#[test]
fn corrupted_without_backup_is_an_error() {
    let t = TempDir::new();
    fs::create_dir_all(&t.0).unwrap();
    fs::write(t.0.join("config.json"), "[]").unwrap();
    assert!(ConfigStore::new(&t.0).load().is_err());
}

#[test]
fn invalid_config_is_not_written() {
    let t = TempDir::new();
    let mut bad = sample();
    bad.folders[0].items.pop();
    assert!(matches!(
        ConfigStore::new(&t.0).save(&bad),
        Err(ConfigError::Invalid(_))
    ));
    assert!(!t.0.join("config.json").exists());
}

#[test]
fn newer_schema_is_never_overwritten_by_backup() {
    let t = TempDir::new();
    let mut store = ConfigStore::new(&t.0);
    store.save(&sample()).unwrap();
    store.save(&sample()).unwrap();
    fs::write(t.0.join("config.json"), r#"{ "schemaVersion": 7 }"#).unwrap();
    assert!(matches!(
        ConfigStore::new(&t.0).load(),
        Err(ConfigError::TooNew { found: 7 })
    ));
}

#[test]
fn unknown_fields_are_preserved_on_save() {
    let t = TempDir::new();
    fs::create_dir_all(&t.0).unwrap();
    let mut doc = serde_json::to_value(sample()).unwrap();
    doc["futureFeature"] = serde_json::json!({ "on": true });
    doc["apps"][0]["futurePlacement"] = serde_json::json!("left");
    fs::write(t.0.join("config.json"), serde_json::to_vec(&doc).unwrap()).unwrap();

    let mut store = ConfigStore::new(&t.0);
    let mut config = store.load().unwrap().config;
    config.apps[0].name = "Renommée".into();
    store.save(&config).unwrap();

    let written: serde_json::Value =
        serde_json::from_slice(&fs::read(t.0.join("config.json")).unwrap()).unwrap();
    assert_eq!(written["futureFeature"]["on"], true);
    assert_eq!(written["apps"][0]["futurePlacement"], "left");
    assert_eq!(written["apps"][0]["name"], "Renommée");
}

#[test]
fn utf8_bom_is_accepted() {
    let t = TempDir::new();
    fs::create_dir_all(&t.0).unwrap();
    let mut bytes = "\u{feff}".as_bytes().to_vec();
    bytes.extend(serde_json::to_vec(&sample()).unwrap());
    fs::write(t.0.join("config.json"), bytes).unwrap();
    assert_eq!(ConfigStore::new(&t.0).load().unwrap().config, sample());
}

#[test]
fn launch_target_variants_survive_disk() {
    let t = TempDir::new();
    let mut c = sample();
    c.apps[1].launch = LaunchTarget::Uri {
        uri: "steam://rungameid/1".into(),
    };
    c.apps[1].detect = vec!["game.exe".into()];
    let mut store = ConfigStore::new(&t.0);
    store.save(&c).unwrap();
    assert_eq!(ConfigStore::new(&t.0).load().unwrap().config, c);
}

/// Mise à jour N-1 → N : le fichier d'origine est conservé avant d'être réécrit au nouveau schéma.
#[test]
fn previous_schema_is_kept_before_its_first_rewrite() {
    let t = TempDir::new();
    fs::create_dir_all(&t.0).unwrap();
    let mut v0 = serde_json::to_value(sample()).unwrap();
    v0.as_object_mut().unwrap().remove("schemaVersion");
    let original = serde_json::to_vec(&v0).unwrap();
    fs::write(t.0.join("config.json"), &original).unwrap();

    let mut store = ConfigStore::new(&t.0);
    let loaded = store.load().unwrap();
    assert_eq!(loaded.origin, Origin::Primary);
    assert_eq!(loaded.config.folders, sample().folders);
    assert!(
        !t.0.join("config.json.v0.bak").exists(),
        "le chargement n'écrit rien"
    );

    store.save(&loaded.config).unwrap();
    assert_eq!(fs::read(t.0.join("config.json.v0.bak")).unwrap(), original);
    fs::remove_file(t.0.join("config.json.v0.bak")).unwrap();
    store.save(&loaded.config).unwrap();
    assert!(
        !t.0.join("config.json.v0.bak").exists(),
        "une seule fois, au changement de schéma"
    );
}

/// Retour à la version précédente après une mise à jour qui a changé le schéma : la configuration
/// laissée par cette version est reprise, celle de la version récente est conservée à part.
#[test]
fn rolling_back_uses_the_snapshot_of_this_schema() {
    let t = TempDir::new();
    let mut store = ConfigStore::new(&t.0);
    store.save(&sample()).unwrap();
    let this = SCHEMA_VERSION;
    let next = u64::from(this) + 1;
    fs::copy(
        t.0.join("config.json"),
        t.0.join(format!("config.json.v{this}.bak")),
    )
    .unwrap();
    let newer = format!(r#"{{ "schemaVersion": {next}, "apps": [], "folders": [] }}"#);
    fs::write(t.0.join("config.json"), &newer).unwrap();

    let mut store = ConfigStore::new(&t.0);
    let loaded = store.load().unwrap();
    assert_eq!(loaded.origin, Origin::Snapshot);
    assert!(matches!(
        loaded.primary_error,
        Some(ConfigError::TooNew { found }) if found == next
    ));
    assert_eq!(loaded.config.folders, sample().folders);
    assert_eq!(
        fs::read_to_string(t.0.join("config.json")).unwrap(),
        newer,
        "rien n'est écrit au chargement"
    );

    store.save(&loaded.config).unwrap();
    assert_eq!(
        fs::read_to_string(t.0.join(format!("config.json.v{next}.bak"))).unwrap(),
        newer
    );
    assert_eq!(
        ConfigStore::new(&t.0).load().unwrap().origin,
        Origin::Primary
    );
}

/// Configuration réelle de la version publiée précédente (exemple de `docs/spec.md`) : elle doit
/// toujours se charger telle quelle.
#[test]
fn published_example_still_loads() {
    let spec = include_str!("../../../docs/spec.md");
    let start = spec
        .find("```json")
        .expect("exemple JSON dans docs/spec.md")
        + "```json".len();
    let end = start + spec[start..].find("```").unwrap();
    let t = TempDir::new();
    fs::create_dir_all(&t.0).unwrap();
    fs::write(t.0.join("config.json"), &spec[start..end]).unwrap();
    let loaded = ConfigStore::new(&t.0).load().unwrap();
    assert_eq!(loaded.origin, Origin::Primary);
    assert!(!loaded.config.folders.is_empty());
}

#[test]
fn failed_write_keeps_the_saved_config() {
    // Disque plein ou dossier en lecture seule : l'écriture du fichier temporaire échoue,
    // ici parce qu'un dossier occupe sa place.
    let t = TempDir::new();
    let mut store = ConfigStore::new(&t.0);
    store.save(&sample()).unwrap();
    fs::create_dir(t.0.join("config.json.tmp")).unwrap();

    let mut changed = sample();
    changed.folders[0].name = "Renommé".into();
    assert!(matches!(store.save(&changed), Err(ConfigError::Io(_))));
    let loaded = ConfigStore::new(&t.0).load().unwrap();
    assert_eq!(loaded.origin, Origin::Primary);
    assert_eq!(
        loaded.config,
        sample(),
        "la configuration enregistrée est intacte"
    );

    fs::remove_dir(t.0.join("config.json.tmp")).unwrap();
    store.save(&changed).unwrap();
    assert_eq!(
        ConfigStore::new(&t.0).load().unwrap().config,
        changed,
        "l'écriture reprend"
    );
}

#[test]
fn leftover_temp_file_is_ignored_then_replaced() {
    // Coupure pendant l'écriture : un fichier temporaire tronqué reste sur le disque.
    let t = TempDir::new();
    let mut store = ConfigStore::new(&t.0);
    store.save(&sample()).unwrap();
    fs::write(t.0.join("config.json.tmp"), "{ \"schema\": 1, \"ap").unwrap();

    let mut store = ConfigStore::new(&t.0);
    let loaded = store.load().unwrap();
    assert_eq!(loaded.origin, Origin::Primary);
    assert_eq!(loaded.config, sample());
    store.save(&sample()).unwrap();
    assert!(!t.0.join("config.json.tmp").exists());
}

#[test]
fn a_change_made_elsewhere_is_not_overwritten() {
    let t = TempDir::new();
    ConfigStore::new(&t.0).save(&sample()).unwrap();
    let mut ui = ConfigStore::new(&t.0);
    let mut seen = ui.load().unwrap().config;

    // Le menu de l'icône désactive le dossier pendant que l'interface est ouverte.
    let mut tray = ConfigStore::new(&t.0);
    let mut toggled = tray.load().unwrap().config;
    toggled.folders[0].enabled = false;
    tray.save(&toggled).unwrap();

    assert!(ui.changed_elsewhere());
    seen.apps[1].name = "B renommée".into();
    assert!(matches!(ui.save(&seen), Err(ConfigError::Changed)));
    let mut fresh = ui.load().unwrap().config;
    assert!(
        !fresh.folders[0].enabled,
        "le changement du menu est conservé"
    );
    assert!(!ui.changed_elsewhere());
    fresh.apps[1].name = "B renommée".into();
    ui.save(&fresh).unwrap();
    // Ses propres enregistrements successifs ne sont pas pris pour un changement extérieur.
    fresh.apps[0].name = "A renommée".into();
    ui.save(&fresh).unwrap();
}
