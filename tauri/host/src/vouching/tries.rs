use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::kept::{self, Look};
use crate::peers::MachineId;
use crate::roster::TRIES_A_DAY;

const FILE: &str = "vouch-tries.json";
const SPENT: &str = "vouch-tries-spent.json";
const DAY_SECONDS: u64 = 24 * 60 * 60;

type Known = BTreeMap<MachineId, Vec<u64>>;

pub struct Tries {
    folder: PathBuf,
    known: Known,
    spent_at: Option<u64>,
}

impl Tries {
    pub fn at(folder: &Path, now: u64) -> Self {
        let mut spent_at = match kept::look::<u64>(folder, SPENT) {
            Look::Missing => None,
            Look::Read(at) => Some(at.min(now)),
            Look::Unknown => {
                write(folder, SPENT, &now);
                Some(now)
            }
            Look::Disk => Some(now),
        };
        let known = match kept::look::<Known>(folder, FILE) {
            Look::Read(known) => known,
            Look::Missing => Known::new(),
            Look::Disk => {
                spent_at = Some(now);
                Known::new()
            }
            Look::Unknown => {
                let since = spent_at.filter(|at| is_of_the_day(*at, now));
                let since = since.unwrap_or(now);
                spent_at = Some(since);
                if write(folder, SPENT, &since) {
                    let _ = kept::set_aside(folder, FILE);
                }
                Known::new()
            }
        };
        Self {
            folder: folder.to_owned(),
            known,
            spent_at,
        }
    }

    pub fn are_left(&self, on: MachineId, now: u64) -> bool {
        let is_spent = self.spent_at.is_some_and(|at| is_of_the_day(at, now));
        let tries = self.known.get(&on).into_iter().flatten();
        !is_spent && tries.filter(|at| is_of_the_day(**at, now)).count() < TRIES_A_DAY
    }

    pub fn count_one(&mut self, on: MachineId, now: u64) -> bool {
        if !self.are_left(on, now) {
            return false;
        }
        for all in self.known.values_mut() {
            all.retain(|at| is_of_the_day(*at, now));
        }
        self.known
            .retain(|machine, all| *machine == on || !all.is_empty());
        self.known.entry(on).or_default().push(now);
        write(&self.folder, FILE, &self.known);
        true
    }
}

fn write(folder: &Path, name: &str, what: &impl serde::Serialize) -> bool {
    serde_json::to_vec(what).is_ok_and(|bytes| kept::write(folder, name, &bytes).is_ok())
}

const fn is_of_the_day(at: u64, now: u64) -> bool {
    now.saturating_sub(at) < DAY_SECONDS
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::frozen;
    use crate::roster::tests::Folder;

    const ONE: MachineId = MachineId::new([1; 32]);
    const NOW: u64 = 1_000_000;

    fn folder() -> Folder {
        let folder = Folder::new();
        fs::create_dir(&folder.0).unwrap();
        folder
    }

    #[test]
    fn the_tries_kept_by_every_earlier_bridge_still_read() {
        let now = Known::from([(ONE, vec![1_000_000, 1_000_060])]);
        frozen::still_reads("vouch-tries", &now);
    }

    #[test]
    fn without_a_file_all_the_tries_are_there_and_they_last_past_a_restart() {
        let folder = folder();
        for _ in 0..TRIES_A_DAY {
            assert!(Tries::at(&folder.0, NOW).count_one(ONE, NOW));
        }
        assert!(!Tries::at(&folder.0, NOW).count_one(ONE, NOW));
        assert!(Tries::at(&folder.0, NOW + DAY_SECONDS).are_left(ONE, NOW + DAY_SECONDS));
    }

    #[test]
    fn a_file_that_does_not_read_spends_the_day_even_after_restarts() {
        let folder = folder();
        fs::write(folder.0.join(FILE), "{").unwrap();
        for later in [0, 60, DAY_SECONDS - 1] {
            let mut tries = Tries::at(&folder.0, NOW + later);
            assert!(!tries.count_one(ONE, NOW + later), "{later}");
        }
        assert_eq!(
            fs::read(folder.0.join(format!("{FILE}.unread-1"))).unwrap(),
            b"{"
        );
        let after = NOW + DAY_SECONDS;
        assert!(Tries::at(&folder.0, after).count_one(ONE, after));
        assert!(Tries::at(&folder.0, after).are_left(ONE, after));
    }

    #[test]
    fn a_broken_note_of_the_spent_day_ends_even_if_the_computer_restarts_every_night() {
        let folder = folder();
        fs::write(folder.0.join(SPENT), "{").unwrap();
        for later in [0, 60, DAY_SECONDS - 1] {
            assert!(!Tries::at(&folder.0, NOW + later).are_left(ONE, NOW + later));
        }
        let after = NOW + DAY_SECONDS;
        assert!(Tries::at(&folder.0, after).count_one(ONE, after));
    }

    #[test]
    fn a_disk_that_fails_spends_the_tries_and_moves_nothing() {
        let folder = folder();
        fs::create_dir(folder.0.join(FILE)).unwrap();
        assert!(!Tries::at(&folder.0, NOW).are_left(ONE, NOW));
        assert!(folder.0.join(FILE).is_dir());
        assert!(!folder.0.join(SPENT).exists());
    }
}
