use std::sync::atomic::{AtomicU64, Ordering};

use super::*;
use crate::order::Base64Bytes;

const MAC: MachineId = MachineId::new([1; 32]);
const OTHER: MachineId = MachineId::new([2; 32]);
const AGENT: &str = "4c86d518-b982-4015-a022-6f47f914e501";
const TOTAL: Total = Total {
    bytes: 10,
    sha256: Base64Bytes([7; 32]),
};

struct Place(PathBuf);

impl Place {
    fn new() -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("bridge-host-ledger-{}-{number}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }

    fn open(&self) -> Ledger {
        Ledger::at(&self.0).unwrap()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn id(digit: char) -> CrossingId {
    CrossingId::new(&digit.to_string().repeat(32)).unwrap()
}

fn begin(ledger: &Ledger, id: &CrossingId) -> Result<Incoming, LedgerError> {
    ledger.receive(id, MAC, AGENT, TOTAL, 100)
}

#[test]
fn never_arrives_is_final_even_after_a_restart_and_for_what_never_began() {
    let place = Place::new();
    let (known, unknown) = (id('a'), id('b'));
    begin(&place.open(), &known)
        .unwrap()
        .add(0, b"01234")
        .unwrap();
    let parts = place.open().folder_of(&known).join(PARTS);
    assert!(parts.exists());
    for id in [&known, &unknown] {
        let fate = place.open().fate(id, MAC, AGENT, 101);
        assert_eq!(fate, Ok(Fate::NeverArrives));
        assert_eq!(begin(&place.open(), id).err(), Some(LedgerError::Dead));
        let waking = place.open().waking(id, MAC, 102);
        assert_eq!(waking, Err(LedgerError::Dead));
    }
    assert!(!parts.exists());
}

#[test]
fn once_it_may_have_woken_it_counts_as_arrived() {
    let place = Place::new();
    let id = id('a');
    begin(&place.open(), &id).unwrap();
    place.open().waking(&id, MAC, 101).unwrap();
    let fate = place.open().fate(&id, MAC, AGENT, 102);
    assert_eq!(fate, Ok(Fate::Arrived));
    place.open().arrived(&id, MAC, 103).unwrap();
    place.open().sweep(103 + PARTS_LIFE_SECONDS * 30).unwrap();
    let fate = place.open().fate(&id, MAC, AGENT, 104);
    assert_eq!(fate, Ok(Fate::Arrived));
    assert_eq!(begin(&place.open(), &id).err(), Some(LedgerError::Finished));
}

#[test]
fn a_crossing_goes_on_only_with_the_same_computer_agent_and_total() {
    let place = Place::new();
    let ledger = place.open();
    let id = id('a');
    begin(&ledger, &id).unwrap().add(0, b"01234").unwrap();
    assert_eq!(begin(&place.open(), &id).unwrap().have(), Ok(5));
    let other_total = Total { bytes: 11, ..TOTAL };
    for (with, agent, total) in [
        (OTHER, AGENT, TOTAL),
        (MAC, "4c86d518-b982-4015-a022-6f47f914e502", TOTAL),
        (MAC, AGENT, other_total),
    ] {
        let told = ledger.receive(&id, with, agent, total, 100).err();
        assert_eq!(told, Some(LedgerError::NotTheSame));
    }
    assert_eq!(
        ledger.fate(&id, OTHER, AGENT, 100),
        Err(LedgerError::NotTheSame)
    );
    assert_eq!(begin(&ledger, &id).unwrap().have(), Ok(5));
}

#[test]
fn only_one_crossing_comes_in_at_a_time() {
    let place = Place::new();
    let ledger = place.open();
    begin(&ledger, &id('a')).unwrap();
    assert_eq!(
        begin(&ledger, &id('b')).err(),
        Some(LedgerError::OneAtATime)
    );
    ledger.fate(&id('a'), MAC, AGENT, 101).unwrap();
    assert!(begin(&ledger, &id('b')).is_ok());
}

#[test]
fn an_agent_paused_here_is_released_or_comes_back_and_never_both() {
    let place = Place::new();
    let ledger = place.open();
    let (first, second) = (id('a'), id('b'));
    ledger.paused(&first, MAC, AGENT, 100).unwrap();
    assert_eq!(
        ledger.paused(&second, MAC, AGENT, 100),
        Err(LedgerError::OneAtATime)
    );
    assert_eq!(
        ledger.release(&first, MAC, TOTAL, 101),
        Err(LedgerError::NotTheSame)
    );
    ledger.weighed(&first, MAC, TOTAL).unwrap();
    let place_again = place.open();
    place_again.release(&first, MAC, TOTAL, 102).unwrap();
    place_again.release(&first, MAC, TOTAL, 103).unwrap();
    assert_eq!(ledger.back(&first, MAC, 104), Err(LedgerError::Finished));
    ledger.paused(&second, MAC, AGENT, 105).unwrap();
    ledger.weighed(&second, MAC, TOTAL).unwrap();
    ledger.back(&second, MAC, 106).unwrap();
    assert_eq!(
        ledger.release(&second, MAC, TOTAL, 107),
        Err(LedgerError::Finished)
    );
}

#[test]
fn what_stopped_halfway_goes_after_a_day_or_with_its_computer() {
    let place = Place::new();
    let ledger = place.open();
    begin(&ledger, &id('a')).unwrap();
    ledger.sweep(100 + PARTS_LIFE_SECONDS - 1).unwrap();
    assert!(begin(&ledger, &id('a')).is_ok());
    ledger.sweep(100 + PARTS_LIFE_SECONDS).unwrap();
    assert_eq!(begin(&ledger, &id('a')).err(), Some(LedgerError::Dead));
    begin(&ledger, &id('b')).unwrap();
    ledger.forget(OTHER, 101).unwrap();
    assert!(begin(&ledger, &id('b')).is_ok());
    ledger.forget(MAC, 102).unwrap();
    assert_eq!(begin(&ledger, &id('b')).err(), Some(LedgerError::Dead));
    ledger.paused(&id('c'), MAC, AGENT, 103).unwrap();
    ledger.sweep(103 + PARTS_LIFE_SECONDS * 2).unwrap();
    ledger.forget(MAC, 104).unwrap();
    let kept = ledger.get(&id('c')).unwrap().unwrap();
    assert_eq!(kept.phase, Phase::Paused);
}

#[test]
fn a_state_that_cannot_be_read_closes_everything() {
    let place = Place::new();
    let ledger = place.open();
    begin(&ledger, &id('a')).unwrap();
    fs::write(ledger.folder_of(&id('a')).join(STATE), "{").unwrap();
    assert_eq!(begin(&ledger, &id('a')).err(), Some(LedgerError::Disk));
    assert_eq!(begin(&ledger, &id('b')).err(), Some(LedgerError::Disk));
    let fate = ledger.fate(&id('a'), MAC, AGENT, 101);
    assert_eq!(fate, Err(LedgerError::Disk));
    for text in ["", "../a", &"A".repeat(32), &"a".repeat(33)] {
        assert_eq!(CrossingId::new(text), None);
    }
}
