use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::watch;

use crate::called::clean;
use crate::kept;
use crate::peers::MachineId;

const FILE: &str = "names.json";

type Given = BTreeMap<MachineId, String>;

pub struct Names {
    folder: PathBuf,
    given: Mutex<Given>,
    changed: watch::Sender<()>,
}

impl Names {
    pub fn at(folder: &Path) -> Arc<Self> {
        let given = kept::read::<Given>(folder, FILE).unwrap_or_default();
        let clean = |(machine, name): (MachineId, String)| Some((machine, clean(&name)?));
        Arc::new(Self {
            folder: folder.to_owned(),
            given: Mutex::new(given.into_iter().filter_map(clean).collect()),
            changed: watch::Sender::default(),
        })
    }

    pub fn of(&self, machine: MachineId) -> Option<String> {
        let given = self.given.lock().unwrap_or_else(PoisonError::into_inner);
        given.get(&machine).cloned()
    }

    pub fn give(&self, machine: MachineId, name: &str) -> io::Result<()> {
        self.change(|given| {
            match clean(name) {
                Some(name) => given.insert(machine, name),
                None => given.remove(&machine),
            };
        })
    }

    pub fn keep_only(&self, machines: &BTreeSet<MachineId>) -> io::Result<()> {
        self.change(|given| given.retain(|machine, _| machines.contains(machine)))
    }

    pub fn seen(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    fn change(&self, changes: impl FnOnce(&mut Given)) -> io::Result<()> {
        let mut given = self.given.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = given.clone();
        changes(&mut next);
        if next != *given {
            kept::write(&self.folder, FILE, &serde_json::to_vec(&next)?)?;
            *given = next;
            self.changed.send_replace(());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::roster::tests::Folder;

    const ONE: MachineId = MachineId::new([1; 32]);
    const TWO: MachineId = MachineId::new([2; 32]);

    #[test]
    fn a_name_is_cleaned_lasts_and_leaves_with_its_computer() {
        let folder = Folder::new();
        fs::create_dir(&folder.0).unwrap();
        let names = Names::at(&folder.0);
        names.give(ONE, " Sala\u{202e}  de cima\n").unwrap();
        names.give(TWO, "Servidor").unwrap();
        let again = Names::at(&folder.0);
        assert_eq!(again.of(ONE).as_deref(), Some("Sala de cima"));
        again.give(ONE, "\u{200b} ").unwrap();
        assert_eq!(again.of(ONE), None);
        again.keep_only(&[ONE].into()).unwrap();
        assert_eq!(Names::at(&folder.0).of(TWO), None);
    }

    #[test]
    fn a_name_that_was_not_written_is_not_shown() {
        let folder = Folder::new();
        let names = Names::at(&folder.0);
        assert!(names.give(ONE, "Sala").is_err());
        assert_eq!(names.of(ONE), None);
    }
}
