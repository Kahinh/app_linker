//! Banc de simulation commun aux scénarios du moteur : horloge et processus simulés.
#![allow(dead_code)] // chaque fichier de scénarios n'utilise qu'une partie du banc

use applinker_core::engine::{
    Command, Engine, Event, FolderPhase, Millis, ProcessInfo, ProcessKey,
};
use applinker_core::{App, AppId, Config, Folder, FolderId, Mode};

pub fn app(id: &str, exe: &str) -> App {
    App::exe(id, exe)
}

pub fn main_folder(id: &str, main: &str, items: &[&str]) -> Folder {
    Folder {
        id: FolderId(id.into()),
        name: id.into(),
        mode: Mode::Main,
        main_app: Some(AppId(main.into())),
        items: items.iter().map(|i| AppId((*i).into())).collect(),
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
    }
}

pub fn id(s: &str) -> AppId {
    AppId(s.into())
}

pub fn launch(s: &str) -> Command {
    Command::Launch(id(s))
}

/// Simulateur : horloge, PID et exécution « parfaite » optionnelle des lancements.
pub struct Sim {
    pub engine: Engine,
    pub now: Millis,
    pub next_pid: u32,
}

impl Sim {
    pub fn new(config: Config) -> Self {
        Self {
            engine: Engine::new(config),
            now: 0,
            next_pid: 100,
        }
    }

    pub fn send(&mut self, event: Event) -> Vec<Command> {
        self.engine.handle(event, self.now)
    }

    pub fn start(&mut self, image: &str) -> (ProcessKey, Vec<Command>) {
        self.next_pid += 4;
        let key = ProcessKey {
            pid: self.next_pid,
            created: self.now,
        };
        let out = self.send(Event::Started(ProcessInfo {
            key,
            image: image.into(),
        }));
        (key, out)
    }

    pub fn exit(&mut self, key: ProcessKey) -> Vec<Command> {
        self.send(Event::Exited(key))
    }

    /// Avance l'horloge en livrant les Tick aux échéances demandées.
    pub fn advance(&mut self, ms: Millis) -> Vec<Command> {
        let end = self.now + ms;
        let mut out = Vec::new();
        while let Some(at) = self.engine.next_deadline().filter(|&at| at <= end) {
            self.now = self.now.max(at);
            out.extend(self.send(Event::Tick));
        }
        self.now = end;
        out
    }

    /// Le contrôleur lance l'app et son processus apparaît.
    pub fn complete_launch(&mut self, app: &str, image: &str) -> ProcessKey {
        assert!(self.send(Event::Launched(id(app))).is_empty());
        let (key, out) = self.start(image);
        assert!(
            out.is_empty(),
            "un processus lancé par App Linker ne déclenche rien : {out:?}"
        );
        key
    }

    pub fn phase(&self, folder: &str) -> FolderPhase {
        self.engine.phase(&FolderId(folder.into()))
    }
}

pub fn closed_keys(out: &[Command]) -> Vec<ProcessKey> {
    out.iter()
        .filter_map(|c| match c {
            Command::Close { process, .. } => Some(process.key),
            _ => None,
        })
        .collect()
}

pub fn group_folder(id: &str, items: &[&str]) -> Folder {
    Folder {
        mode: Mode::Group,
        main_app: None,
        ..main_folder(id, items[0], items)
    }
}
