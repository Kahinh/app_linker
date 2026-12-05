//! Actions manuelles sur un dossier (#58) : « Ouvrir le dossier », « Fermer le dossier ».

use super::folders::{Phase, handled};
use super::{Command, Engine, Millis};
use crate::model::{AppId, FolderId, Mode};

impl Engine {
    /// Équivaut à ce que l'utilisateur ouvre le déclencheur : la principale (ou le premier
    /// élément d'un groupe) est lancée avec l'origine `Requested` ; son apparition active le
    /// dossier, qui lance le reste. Un dossier déjà ouvert relance seulement ce qui manque.
    pub(super) fn open_folder(&mut self, id: &FolderId, now: Millis, out: &mut Vec<Command>) {
        match self.phases.get(id) {
            // Rouvert pendant la fermeture : réactivé à la fin de celle-ci, déclencheur relancé
            // s'il a déjà été fermé.
            Some(Phase::Closing { .. }) => {
                self.mark_reopened(id);
                if let Some(Some(trigger)) = self.trigger_to_launch(id) {
                    self.request_trigger(id, trigger, now, out);
                }
            }
            Some(Phase::Active | Phase::PendingClose { .. }) => self.activate(id, true, now, out),
            None => match self.trigger_to_launch(id) {
                Some(Some(trigger)) => self.request_trigger(id, trigger, now, out),
                // Déclencheur déjà ouvert (par App Linker, pour un autre dossier) : il devient le
                // choix de l'utilisateur, sinon la prochaine réconciliation, ne lui trouvant aucun
                // déclencheur, rendrait le dossier inactif et ses apps ne se fermeraient plus (#139).
                Some(None) => {
                    if let Some(trigger) = self.running_trigger(id) {
                        self.instances.mark_requested(&trigger);
                    }
                    self.activate_for_user(id, now, out);
                }
                None => {}
            },
        }
    }

    /// Lance le déclencheur comme si l'utilisateur l'ouvrait ; son apparition activera ce dossier.
    fn request_trigger(
        &mut self,
        id: &FolderId,
        trigger: AppId,
        now: Millis,
        out: &mut Vec<Command>,
    ) {
        self.launches.request(&trigger, now, now, out);
        self.launches.mark_requested(&trigger);
        self.requested.insert(id.clone(), trigger);
    }

    /// Ferme ce qu'App Linker a ouvert dans ce dossier, principale comprise, sans toucher
    /// aux apps requises par un autre dossier actif.
    pub(super) fn close_folder(&mut self, id: &FolderId, now: Millis, out: &mut Vec<Command>) {
        let manageable = self.folder(id).is_some_and(handled);
        if manageable && !matches!(self.phases.get(id), Some(Phase::Closing { .. })) {
            self.begin_close(id, true, now, out);
        }
    }

    /// Déclencheur en cours : la principale, ou le premier élément d'un groupe.
    fn running_trigger(&self, id: &FolderId) -> Option<AppId> {
        let folder = self.folder(id)?;
        match folder.mode {
            Mode::Main => folder.main_app.clone(),
            Mode::Group => folder.items.first().cloned(),
        }
    }

    /// `None` : dossier inconnu ou non pris en charge ; `Some(None)` : déclencheur déjà ouvert.
    fn trigger_to_launch(&self, id: &FolderId) -> Option<Option<AppId>> {
        let folder = self.folder(id).filter(|f| handled(f))?;
        let not_running = |app: &&AppId| !self.instances.is_running(app);
        Some(match folder.mode {
            Mode::Main => folder.main_app.as_ref().filter(not_running).cloned(),
            Mode::Group => folder.items.iter().find(not_running).cloned(),
        })
    }
}
