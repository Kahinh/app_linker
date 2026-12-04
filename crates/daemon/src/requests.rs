//! Demandes de l'interface (protocole `ipc`) : état, rechargement, actions sur les dossiers.

use applinker_core::FolderId;
use applinker_core::engine::{Event, FolderPhase};
use applinker_ipc::{FolderState, Phase, Request, Response, State};
use applinker_platform::shell::{Flow, System};

use super::{Host, Resident};

impl<H: Host> Resident<H> {
    pub(super) fn answer(&mut self, frame: &[u8], system: &mut dyn System) -> (Response, Flow) {
        match applinker_ipc::decode::<Request>(frame) {
            Ok(request) => {
                let flow = if request == Request::Quit {
                    Flow::Exit
                } else {
                    Flow::Continue
                };
                (self.handle_request(request, system), flow)
            }
            Err(e) => {
                log::warn!("demande de l'interface rejetée : {e}");
                (
                    Response::Error {
                        message: e.to_string(),
                    },
                    Flow::Continue,
                )
            }
        }
    }

    fn handle_request(&mut self, request: Request, system: &mut dyn System) -> Response {
        match request {
            Request::State => Response::State(self.ipc_state()),
            Request::Reload => match self.host.reload() {
                Ok(config) => {
                    self.config_unreadable = false;
                    self.apply_config(config, system);
                    Response::Done
                }
                Err(message) => Response::Error { message },
            },
            Request::OpenFolder { folder } => self.folder_event(folder, Event::OpenFolder, system),
            Request::CloseFolder { folder } => {
                self.folder_event(folder, Event::CloseFolder, system)
            }
            Request::Activity => Response::Activity {
                entries: self.journal.entries(),
            },
            // Réponse envoyée, puis arrêt ; comme depuis le menu, les apps gérées restent ouvertes.
            Request::Quit => Response::Done,
            Request::Pause | Request::Resume => {
                let pause = request == Request::Pause;
                if pause != self.engine.is_paused() {
                    self.run(if pause { Event::Pause } else { Event::Resume }, system);
                }
                Response::Done
            }
        }
    }

    fn folder_event(
        &mut self,
        folder: String,
        event: fn(FolderId) -> Event,
        system: &mut dyn System,
    ) -> Response {
        let id = FolderId(folder);
        if self.engine.config().folder(&id).is_none() {
            return Response::Error {
                message: format!("dossier « {} » inconnu", id.0),
            };
        }
        if self.engine.is_paused() {
            return Response::Error {
                message: "App Linker est suspendu".into(),
            };
        }
        self.run(event(id), system);
        Response::Done
    }

    fn ipc_state(&self) -> State {
        let config = self.engine.config();
        State {
            paused: self.engine.is_paused(),
            config_error: self.config_unreadable,
            folders: config
                .folders
                .iter()
                .map(|f| FolderState {
                    id: f.id.0.clone(),
                    phase: phase(self.engine.phase(&f.id)),
                    running: f
                        .items
                        .iter()
                        .filter(|app| self.engine.is_running(app))
                        .map(|app| app.0.clone())
                        .collect(),
                })
                .collect(),
        }
    }
}

fn phase(phase: FolderPhase) -> Phase {
    match phase {
        FolderPhase::Idle => Phase::Idle,
        FolderPhase::Active => Phase::Active,
        FolderPhase::PendingClose => Phase::PendingClose,
        FolderPhase::Closing => Phase::Closing,
    }
}

/// Trame de réponse ; une réponse trop longue devient une erreur, qui tient toujours.
pub(super) fn encode(response: &Response) -> Vec<u8> {
    applinker_ipc::encode(response)
        .or_else(|e| {
            applinker_ipc::encode(&Response::Error {
                message: e.to_string(),
            })
        })
        .unwrap_or_default()
}
