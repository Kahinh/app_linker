//! Arbre des processus : ne retenir que l'instance racine des apps multi-processus.

/// Un processus vu dans un instantané.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
}

/// Garde les racines : un processus dont le parent porte le même nom d'image fait partie
/// de la même app (Electron, Chromium…) et n'est ni compté ni fermé à part.
#[must_use]
pub fn roots(entries: Vec<Entry>) -> Vec<Entry> {
    let keep: Vec<bool> = entries.iter().map(|e| !is_child(e, &entries)).collect();
    entries
        .into_iter()
        .zip(keep)
        .filter_map(|(e, k)| k.then_some(e))
        .collect()
}

/// `e` a pour parent, parmi `entries`, un processus de même nom d'image.
#[must_use]
pub fn is_child(e: &Entry, entries: &[Entry]) -> bool {
    e.parent != e.pid
        && entries
            .iter()
            .any(|p| p.pid == e.parent && p.name.eq_ignore_ascii_case(&e.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(pid: u32, parent: u32, name: &str) -> Entry {
        Entry {
            pid,
            parent,
            name: name.into(),
        }
    }

    #[test]
    fn helpers_of_the_same_image_are_hidden() {
        let found = roots(vec![
            e(10, 4, "Discord.exe"),
            e(11, 10, "discord.exe"),
            e(12, 11, "Discord.exe"),
            e(20, 10, "Helper.exe"),
        ]);
        let pids: Vec<u32> = found.iter().map(|x| x.pid).collect();
        assert_eq!(pids, [10, 20], "la racine et les processus d'un autre nom");
    }

    #[test]
    fn independent_instances_are_all_kept() {
        let found = roots(vec![e(10, 4, "Dofus.exe"), e(14, 4, "Dofus.exe")]);
        assert_eq!(found.len(), 2, "multi-compte : deux racines");
    }
}
