use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::watch;

use crate::kept;
use crate::peers::MachineId;

const FILE: &str = "vouched.json";
const MOST: usize = 100;

type Going = BTreeMap<MachineId, BTreeSet<MachineId>>;

pub struct GoesWith {
    folder: PathBuf,
    going: Mutex<Going>,
    changed: watch::Sender<()>,
}

impl GoesWith {
    pub fn at(folder: &Path) -> Arc<Self> {
        Arc::new(Self {
            folder: folder.to_owned(),
            going: Mutex::new(kept::read(folder, FILE).unwrap_or_default()),
            changed: watch::Sender::default(),
        })
    }

    pub fn of(&self, machine: MachineId) -> BTreeSet<MachineId> {
        let going = self.going.lock().unwrap_or_else(PoisonError::into_inner);
        going.get(&machine).cloned().unwrap_or_default()
    }

    pub fn seen(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    pub fn keep_only(&self, machines: &BTreeSet<MachineId>) {
        self.change(|going| going.retain(|machine, _| machines.contains(machine)));
    }

    pub fn heard(&self, on: MachineId, with: &BTreeSet<MachineId>) {
        self.change(|going| {
            if with.is_empty() {
                going.remove(&on);
            } else {
                going.insert(on, with.iter().copied().take(MOST).collect());
            }
        });
    }

    fn change(&self, changes: impl FnOnce(&mut Going)) {
        let mut going = self.going.lock().unwrap_or_else(PoisonError::into_inner);
        let before = going.clone();
        changes(&mut going);
        if *going == before {
            return;
        }
        if let Ok(bytes) = serde_json::to_vec(&*going) {
            let _ = kept::write(&self.folder, FILE, &bytes);
        }
        drop(going);
        self.changed.send_replace(());
    }
}

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn who_goes_with_whom_kept_by_every_earlier_bridge_still_reads() {
        let machine = |byte: u8| MachineId::new([byte; 32]);
        let now = Going::from([(machine(1), BTreeSet::from([machine(2), machine(3)]))]);
        frozen::still_reads("vouched", &now);
    }
}
