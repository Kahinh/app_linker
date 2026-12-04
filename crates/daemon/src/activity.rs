//! Journal d'activité (#61) : les dernières actions du résident, bornées en mémoire, pour expliquer
//! à l'interface ce qu'App Linker a fait et pourquoi. Alimenté par les événements déjà traités :
//! rien de périodique.

use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

use applinker_ipc::{Activity, ActivityKind};

/// Nombre d'actions gardées (environ 5 Ko).
pub const CAPACITY: usize = 50;

#[derive(Debug, Default)]
pub struct Journal {
    entries: VecDeque<Activity>,
}

impl Journal {
    pub fn record(
        &mut self,
        what: ActivityKind,
        name: &str,
        app: Option<&str>,
        reason: Option<&str>,
    ) {
        if self.entries.len() == CAPACITY {
            self.entries.pop_front();
        }
        self.entries.push_back(Activity {
            at: unix_ms(),
            what,
            name: name.to_owned(),
            app: app.map(str::to_owned),
            reason: reason.map(str::to_owned),
        });
    }

    /// De la plus ancienne à la plus récente.
    pub fn entries(&self) -> Vec<Activity> {
        self.entries.iter().cloned().collect()
    }
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oldest_entries_are_dropped_beyond_capacity() {
        let mut journal = Journal::default();
        for i in 0..=CAPACITY {
            journal.record(ActivityKind::Launched, &i.to_string(), None, None);
        }
        let entries = journal.entries();
        assert_eq!(entries.len(), CAPACITY);
        assert_eq!(entries.first().map(|e| e.name.as_str()), Some("1"));
        assert_eq!(entries.last().map(|e| e.name.as_str()), Some("50"));
    }
}
