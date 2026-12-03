//! État du résident vu depuis la zone de notification.

use applinker_platform::shell::{Flow, ShellEvent, ShellHandler, TrayState, TrayView};

use crate::strings::Strings;

/// Ouvre l'interface (ou ce qui en tient lieu).
pub trait Opener {
    fn open(&mut self);
}

pub struct Resident<O> {
    strings: &'static Strings,
    paused: bool,
    config_unreadable: bool,
    opener: O,
}

impl<O: Opener> Resident<O> {
    pub fn new(strings: &'static Strings, config_unreadable: bool, opener: O) -> Self {
        Self {
            strings,
            paused: false,
            config_unreadable,
            opener,
        }
    }

    fn state(&self) -> TrayState {
        if self.config_unreadable {
            TrayState::Error
        } else if self.paused {
            TrayState::Paused
        } else {
            TrayState::Active
        }
    }
}

impl<O: Opener> ShellHandler for Resident<O> {
    fn view(&self) -> TrayView {
        let s = self.strings;
        let state = self.state();
        let tooltip = match state {
            TrayState::Active => s.tooltip_active,
            TrayState::Paused => s.tooltip_paused,
            TrayState::Error => s.tooltip_error,
        };
        TrayView {
            state,
            tooltip: tooltip.to_owned(),
            open_label: s.open.to_owned(),
            toggle_label: if self.paused { s.resume } else { s.pause }.to_owned(),
            quit_label: s.quit.to_owned(),
        }
    }

    fn on_event(&mut self, event: ShellEvent) -> Flow {
        match event {
            ShellEvent::Open => self.opener.open(),
            ShellEvent::TogglePause => self.paused = !self.paused,
            // Quitter n'arrête pas les apps gérées : on se contente de sortir.
            ShellEvent::Quit => return Flow::Exit,
        }
        Flow::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strings::FR;

    #[derive(Default)]
    struct Count(u32);
    impl Opener for Count {
        fn open(&mut self) {
            self.0 += 1;
        }
    }

    #[test]
    fn pause_toggles_icon_and_label() {
        let mut r = Resident::new(&FR, false, Count::default());
        assert_eq!(r.view().state, TrayState::Active);
        assert_eq!(r.view().toggle_label, "Suspendre");
        assert_eq!(r.on_event(ShellEvent::TogglePause), Flow::Continue);
        assert_eq!(r.view().state, TrayState::Paused);
        assert_eq!(r.view().toggle_label, "Reprendre");
        r.on_event(ShellEvent::TogglePause);
        assert_eq!(r.view().state, TrayState::Active);
    }

    #[test]
    fn unreadable_config_shows_error_even_when_paused() {
        let mut r = Resident::new(&FR, true, Count::default());
        r.on_event(ShellEvent::TogglePause);
        assert_eq!(r.view().state, TrayState::Error);
    }

    #[test]
    fn open_and_quit() {
        let mut r = Resident::new(&FR, false, Count::default());
        r.on_event(ShellEvent::Open);
        assert_eq!(r.opener.0, 1);
        assert_eq!(r.on_event(ShellEvent::Quit), Flow::Exit);
    }
}
