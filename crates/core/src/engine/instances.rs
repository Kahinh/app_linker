//! Processus suivis : uniquement ceux qui correspondent à une app de la configuration.

use std::collections::HashMap;

use super::{Origin, ProcessKey};
use crate::model::{AppId, Config};

#[derive(Debug, Clone)]
pub(super) struct Instance {
    pub image: String,
    pub apps: Vec<AppId>,
    pub origin: Origin,
}

#[derive(Debug, Default)]
pub(super) struct Instances(HashMap<ProcessKey, Instance>);

impl Instances {
    pub fn insert(&mut self, key: ProcessKey, instance: Instance) {
        self.0.insert(key, instance);
    }

    pub fn remove(&mut self, key: ProcessKey) -> Option<Instance> {
        self.0.remove(&key)
    }

    pub fn get(&self, key: ProcessKey) -> Option<&Instance> {
        self.0.get(&key)
    }

    pub fn is_running(&self, app: &AppId) -> bool {
        self.of(app).next().is_some()
    }

    /// Instances d'une app (un même processus peut correspondre à plusieurs apps).
    pub fn of<'a>(
        &'a self,
        app: &'a AppId,
    ) -> impl Iterator<Item = (ProcessKey, &'a Instance)> + 'a {
        self.0
            .iter()
            .filter(move |(_, i)| i.apps.contains(app))
            .map(|(k, i)| (*k, i))
    }

    /// Recalcule les apps de chaque processus après un changement de configuration ;
    /// oublie ceux qui ne correspondent plus à rien.
    pub fn rematch(&mut self, config: &Config) {
        self.0.retain(|_, instance| {
            instance.apps = apps_matching(config, &instance.image);
            !instance.apps.is_empty()
        });
    }

    /// L'utilisateur demande explicitement `app` : ce qu'App Linker en avait lancé vaut
    /// désormais son choix (déclenche, et se ferme toujours comme ce qu'App Linker a ouvert).
    pub fn mark_requested(&mut self, app: &AppId) {
        for instance in self.0.values_mut().filter(|i| i.apps.contains(app)) {
            if instance.origin == Origin::AppLinker {
                instance.origin = Origin::Requested;
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (ProcessKey, &Instance)> + '_ {
        self.0.iter().map(|(k, i)| (*k, i))
    }

    pub fn keys(&self) -> impl Iterator<Item = ProcessKey> + '_ {
        self.0.keys().copied()
    }
}

/// Apps dont la signature de détection correspond à `image`.
pub(super) fn apps_matching(config: &Config, image: &str) -> Vec<AppId> {
    config
        .apps
        .iter()
        .filter(|app| super::signature::matches(app, image))
        .map(|app| app.id.clone())
        .collect()
}
