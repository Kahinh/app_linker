//! File de lancement : délais, attente de détection (fenêtre de grâce), tentatives plafonnées.

use std::collections::HashMap;

use super::{Command, Millis, Notice, Origin};
use crate::model::AppId;

/// Nombre maximal de tentatives pour un lancement en échec.
pub const MAX_ATTEMPTS: u8 = 3;
/// Attente avant une nouvelle tentative, multipliée par le rang de la tentative.
pub const RETRY_STEP_MS: Millis = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Lancement programmé (délai de l'élément ou nouvelle tentative).
    Due(Millis),
    /// Commande envoyée, en attente du résultat.
    Issued,
    /// Lancement réussi, en attente de la signature de détection.
    Grace(Millis),
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    stage: Stage,
    attempts: u8,
    /// Ordre de demande : les éléments dus au même instant partent dans l'ordre du dossier.
    seq: u64,
    /// Origine donnée au processus qui apparaîtra.
    origin: Origin,
    /// Plus voulu (dossier fermé ou suspendu) alors que la cible est déjà lancée : le processus
    /// qui apparaîtra est à refermer aussitôt (#139).
    unwanted: bool,
}

#[derive(Debug, Default)]
pub(super) struct Launches {
    entries: HashMap<AppId, Entry>,
    next_seq: u64,
}

impl Launches {
    /// Demande un lancement à `at` ; sans effet si l'app est déjà en cours de lancement.
    pub fn request(&mut self, app: &AppId, at: Millis, now: Millis, out: &mut Vec<Command>) {
        if let Some(entry) = self.entries.get_mut(app) {
            entry.unwanted = false;
            return;
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.entries.insert(
            app.clone(),
            Entry {
                stage: Stage::Due(at),
                attempts: 0,
                seq,
                origin: Origin::AppLinker,
                unwanted: false,
            },
        );
        if at <= now {
            self.issue(app, out);
        }
    }

    /// Le lancement de `app` vient d'une demande explicite de l'utilisateur.
    pub fn mark_requested(&mut self, app: &AppId) {
        if let Some(entry) = self.entries.get_mut(app) {
            entry.origin = Origin::Requested;
        }
    }

    /// Un lancement est en cours pour cette app : origine à donner à ses nouveaux processus.
    pub fn pending_origin(&self, app: &AppId) -> Option<Origin> {
        self.entries
            .get(app)
            .filter(|e| matches!(e.stage, Stage::Issued | Stage::Grace(_)))
            .map(|e| e.origin)
    }

    /// Un lancement est programmé, envoyé ou en attente de détection.
    pub fn is_pending(&self, app: &AppId) -> bool {
        self.entries.contains_key(app)
    }

    /// L'app tourne (lancée par nous ou par l'utilisateur) : plus rien à lancer. `true` si ce
    /// lancement n'était plus voulu.
    pub fn detected(&mut self, app: &AppId) -> bool {
        self.entries.remove(app).is_some_and(|e| e.unwanted)
    }

    pub fn launched(&mut self, app: &AppId, grace_ms: Millis, now: Millis) {
        if let Some(entry) = self.entries.get_mut(app) {
            entry.stage = Stage::Grace(now + grace_ms);
        }
    }

    pub fn failed(&mut self, app: &AppId, reason: String, now: Millis, out: &mut Vec<Command>) {
        let Some(entry) = self.entries.get_mut(app) else {
            return;
        };
        if entry.attempts >= MAX_ATTEMPTS {
            self.entries.remove(app);
            out.push(Command::Notify(Notice::LaunchFailed {
                app: app.clone(),
                reason,
            }));
        } else {
            entry.stage = Stage::Due(now + RETRY_STEP_MS * Millis::from(entry.attempts));
        }
    }

    /// Lance ce qui est dû et abandonne les attentes de détection expirées.
    pub fn tick(&mut self, now: Millis, out: &mut Vec<Command>) {
        let mut due: Vec<(Millis, u64, AppId)> = self
            .entries
            .iter()
            .filter_map(|(app, e)| match e.stage {
                Stage::Due(at) if at <= now => Some((at, e.seq, app.clone())),
                _ => None,
            })
            .collect();
        due.sort();
        for (_, _, app) in due {
            self.issue(&app, out);
        }
        let expired: Vec<AppId> = self
            .entries
            .iter()
            .filter(|(_, e)| matches!(e.stage, Stage::Grace(until) if until <= now))
            .map(|(app, _)| app.clone())
            .collect();
        for app in expired {
            self.entries.remove(&app);
            out.push(Command::Notify(Notice::NotDetected { app }));
        }
    }

    /// Abandonne les lancements programmés qui ne sont plus voulus (dossier fermé, suspension) ;
    /// ceux déjà partis sont marqués, pour refermer ce qu'ils feront apparaître.
    pub fn cancel_unless(&mut self, wanted: impl Fn(&AppId) -> bool) {
        self.entries.retain(|app, e| {
            e.unwanted = !wanted(app);
            !e.unwanted || !matches!(e.stage, Stage::Due(_))
        });
    }

    pub fn next_deadline(&self) -> Option<Millis> {
        self.entries
            .values()
            .filter_map(|e| match e.stage {
                Stage::Due(at) | Stage::Grace(at) => Some(at),
                Stage::Issued => None,
            })
            .min()
    }

    fn issue(&mut self, app: &AppId, out: &mut Vec<Command>) {
        if let Some(entry) = self.entries.get_mut(app) {
            entry.stage = Stage::Issued;
            entry.attempts += 1;
            out.push(Command::Launch(app.clone()));
        }
    }
}
