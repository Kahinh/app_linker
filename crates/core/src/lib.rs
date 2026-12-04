//! Cœur métier d'App Linker : modèle (apps, dossiers, modes) et moteur de règles.
//!
//! Ce crate est **pur** : aucune entrée/sortie, aucun appel système, horloge injectée.
//! Voir `docs/spec.md` et le skill `domain-model`.

pub mod engine;
pub mod expand;
pub mod model;
pub mod placement;
pub mod profile;
pub mod trigger;
pub mod validate;

pub use model::{
    App, AppId, ClosePolicy, CloseScope, Config, Folder, FolderId, LaunchTarget, Link, LinkId,
    LinksWindow, Mode, SCHEMA_VERSION, Settings,
};
pub use profile::{Profile, ProfileId};
pub use validate::ValidationError;
