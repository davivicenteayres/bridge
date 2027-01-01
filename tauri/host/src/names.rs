use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::{fs, io};

use tokio::sync::watch;

use crate::called::clean;
use crate::kept::{self, Look};
use crate::peers::MachineId;

const FILE: &str = "names.json";

type Given = BTreeMap<MachineId, String>;

pub struct Names {
    folder: PathBuf,
    given: Mutex<Given>,
    may_write: bool,
    changed: watch::Sender<()>,
}

impl Names {
    pub fn at(folder: &Path) -> Arc<Self> {
        let (mut given, mut may_write) = match kept::look::<Given>(folder, FILE) {
            Look::Read(given) => (given, true),
            Look::Missing => (Given::new(), true),
            Look::Unknown => (Given::new(), kept::set_aside(folder, FILE).is_ok()),
            Look::Disk => (Given::new(), false),
        };
        if may_write {
            may_write = brings_back(folder, &mut given).is_ok();
        }
        let clean = |(machine, name): (MachineId, String)| Some((machine, clean(&name)?));
        Arc::new(Self {
            folder: folder.to_owned(),
            given: Mutex::new(given.into_iter().filter_map(clean).collect()),
            may_write,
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
            if !self.may_write {
                return Err(io::ErrorKind::InvalidData.into());
            }
            kept::write(&self.folder, FILE, &serde_json::to_vec(&next)?)?;
            *given = next;
            self.changed.send_replace(());
        }
        Ok(())
    }
}

fn brings_back(folder: &Path, given: &mut Given) -> io::Result<()> {
    let aside = kept::from_aside::<Given>(folder, FILE);
    if aside.is_empty() {
        return Ok(());
    }
    let mut files = Vec::new();
    for (file, older) in aside {
        for (machine, name) in older {
            given.entry(machine).or_insert(name);
        }
        files.push(file);
    }
    kept::write(folder, FILE, &serde_json::to_vec(given)?)?;
    files.into_iter().try_for_each(fs::remove_file)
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
    fn names_an_older_bridge_cannot_read_wait_aside_and_come_back() {
        let folder = Folder::new();
        fs::create_dir(&folder.0).unwrap();
        let file = folder.0.join(FILE);
        let aside = |number: usize| folder.0.join(format!("{FILE}.unread-{number}"));
        let newer = br#"{"format":9}"#;
        for number in [1, 2] {
            fs::write(&file, newer).unwrap();
            let names = Names::at(&folder.0);
            names.give(ONE, "Sala").unwrap();
            assert_eq!(fs::read(aside(number)).unwrap(), newer);
        }
        let kept = serde_json::to_vec(&Given::from([
            (ONE, "Antigo".to_owned()),
            (TWO, "Servidor".to_owned()),
        ]));
        fs::write(aside(1), kept.unwrap()).unwrap();
        let back = Names::at(&folder.0);
        assert_eq!(back.of(ONE).as_deref(), Some("Sala"));
        assert_eq!(back.of(TWO).as_deref(), Some("Servidor"));
        assert!(!aside(1).exists() && aside(2).exists());
        assert_eq!(Names::at(&folder.0).of(TWO).as_deref(), Some("Servidor"));
    }

    #[test]
    fn a_disk_that_fails_is_never_written_over() {
        let folder = Folder::new();
        fs::create_dir_all(folder.0.join(FILE)).unwrap();
        let names = Names::at(&folder.0);
        assert!(names.give(ONE, "Sala").is_err());
        assert!(folder.0.join(FILE).is_dir());
    }

    #[test]
    fn a_name_that_was_not_written_is_not_shown() {
        let folder = Folder::new();
        let names = Names::at(&folder.0);
        assert!(names.give(ONE, "Sala").is_err());
        assert_eq!(names.of(ONE), None);
    }
}

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn the_names_kept_by_every_earlier_bridge_still_read() {
        let now = Given::from([(MachineId::new([1; 32]), "Sala".to_owned())]);
        frozen::still_reads("names", &now);
    }
}
