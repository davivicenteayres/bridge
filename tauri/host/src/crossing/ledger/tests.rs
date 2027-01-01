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
        Ledger::at(&self.0, 200).unwrap()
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
    ledger.receive(id, MAC, AGENT, TOTAL, None, 100)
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
fn once_it_may_have_woken_it_counts_as_arrived_and_leaves_the_way_free() {
    let place = Place::new();
    let id_a = id('a');
    begin(&place.open(), &id_a).unwrap();
    place.open().waking(&id_a, MAC, 101).unwrap();
    let ledger = place.open();
    let known = ledger.get(&id_a).unwrap().unwrap();
    assert_eq!(known.phase, Phase::Arrived);
    let year = 200 + PARTS_LIFE_SECONDS * 365;
    ledger.sweep(year).unwrap();
    let fate = ledger.fate(&id_a, MAC, AGENT, year);
    assert_eq!(fate, Ok(Fate::Arrived));
    assert!(!ledger.folder_of(&id_a).join(PARTS).exists());
    assert_eq!(begin(&ledger, &id_a).err(), Some(LedgerError::Finished));
    let id_b = id('b');
    begin(&ledger, &id_b).unwrap();
    ledger.waking(&id_b, MAC, 301).unwrap();
    ledger.arrived(&id_b, MAC, true, 302).unwrap();
    assert!(ledger.get(&id_b).unwrap().unwrap().is_asleep);
    assert_eq!(ledger.fate(&id_b, MAC, AGENT, 303), Ok(Fate::Arrived));
}

#[test]
fn waking_and_never_arrives_are_never_both_said() {
    let place = Place::new();
    let ledger = place.open();
    for number in 0..150_u32 {
        let id = CrossingId::new(&format!("{number:032x}")).unwrap();
        begin(&ledger, &id).unwrap();
        let gate = std::sync::Barrier::new(2);
        let (woke, fate) = std::thread::scope(|scope| {
            let waking = scope.spawn(|| {
                gate.wait();
                ledger.waking(&id, MAC, 101).is_ok()
            });
            let fate = scope.spawn(|| {
                gate.wait();
                ledger.fate(&id, MAC, AGENT, 101).unwrap()
            });
            (waking.join().unwrap(), fate.join().unwrap())
        });
        assert_eq!(woke, fate == Fate::Arrived);
        if woke {
            ledger.arrived(&id, MAC, false, 102).unwrap();
        }
    }
}

#[test]
fn two_hosts_never_share_a_ledger() {
    let place = Place::new();
    let first = place.open();
    assert_eq!(
        Ledger::at(&place.0, 200).err(),
        Some(LedgerError::AlreadyOpen)
    );
    drop(first);
    assert!(Ledger::at(&place.0, 200).is_ok());
}

#[test]
fn questions_about_unknown_crossings_have_a_limit_and_then_no_answer() {
    let place = Place::new();
    let ledger = place.open();
    for number in 0..MOST_UNKNOWN {
        let id = CrossingId::new(&format!("{number:032x}")).unwrap();
        ledger.fate(&id, MAC, AGENT, 100).unwrap();
    }
    let fate = ledger.fate(&id('f'), MAC, AGENT, 100);
    assert_eq!(fate, Err(LedgerError::Full));
    let of_another = ledger.fate(&id('e'), OTHER, AGENT, 100);
    assert_eq!(of_another, Ok(Fate::NeverArrives));
    ledger.forget(MAC, 101).unwrap();
    assert_eq!(ledger.all().unwrap().len(), 1);
    assert!(begin(&ledger, &id('f')).is_ok());
}

#[test]
fn a_crossing_goes_on_only_with_the_same_computer_agent_and_total() {
    let place = Place::new();
    let ledger = place.open();
    let id = id('a');
    begin(&ledger, &id).unwrap().add(0, b"01234").unwrap();
    drop(ledger);
    let ledger = place.open();
    assert_eq!(begin(&ledger, &id).unwrap().have(), Ok(5));
    let other_total = Total { bytes: 11, ..TOTAL };
    for (with, agent, total) in [
        (OTHER, AGENT, TOTAL),
        (MAC, "4c86d518-b982-4015-a022-6f47f914e502", TOTAL),
        (MAC, AGENT, other_total),
    ] {
        let told = ledger.receive(&id, with, agent, total, None, 100).err();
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
fn closed_to_update_nothing_new_begins_and_with_one_open_it_does_not_close() {
    let place = Place::new();
    let ledger = place.open();
    let long = std::time::Duration::from_secs(60);
    begin(&ledger, &id('a')).unwrap();
    assert!(!Ledger::has_none_open_at(ledger.folder(), 104));
    assert_eq!(
        ledger.closes_for(long, 104, |it| it.since),
        Err(LedgerError::OneAtATime)
    );
    assert!(begin(&ledger, &id('a')).is_ok(), "the open one goes on");
    ledger.fate(&id('a'), MAC, AGENT, 101).unwrap();
    assert!(Ledger::has_none_open_at(ledger.folder(), 104));
    assert_eq!(ledger.closes_for(long, 104, |it| it.since), Ok(()));
    let comes = begin(&ledger, &id('b')).err();
    assert_eq!(comes, Some(LedgerError::OneAtATime));
    let leaves = ledger.paused(&id('c'), MAC, AGENT, stopped(Code::NotChecked), 102);
    assert_eq!(leaves, Err(LedgerError::OneAtATime));
    assert_eq!(
        ledger.closes_for(std::time::Duration::ZERO, 104, |it| it.since),
        Ok(())
    );
    let leaves = ledger.paused(&id('c'), MAC, AGENT, stopped(Code::NotChecked), 103);
    assert_eq!(leaves, Ok(()), "it opens again by itself");
    assert_eq!(
        ledger.closes_for(long, 104, |it| it.since),
        Err(LedgerError::OneAtATime)
    );
    assert!(!Ledger::has_none_open_at(ledger.folder(), 104));
}

#[test]
fn one_sent_that_nobody_confirms_stops_holding_an_update_but_a_paused_never_does() {
    let place = Place::new();
    let ledger = place.open();
    let pauses = |id: &CrossingId| ledger.paused(id, MAC, AGENT, stopped(Code::NotChecked), 100);
    pauses(&id('a')).unwrap();
    let later = 100 + 30 * 24 * 60 * 60;
    assert!(!Ledger::has_none_open_at(ledger.folder(), later));
    let known = ledger.get(&id('a')).unwrap().unwrap();
    for (phase, by) in [(Phase::Sent, None), (Phase::Back, Some(Proof::ThePerson))] {
        let known = Crossing {
            phase,
            back_by: by,
            ..known.clone()
        };
        ledger.write(&known).unwrap();
        let at = |now| Ledger::has_none_open_at(ledger.folder(), now);
        assert!(!at(100 + MAY_STILL_GO - 1), "{phase:?}");
        assert!(at(100 + MAY_STILL_GO), "{phase:?}");
        let unfinished = Ledger::unfinished_at(ledger.folder()).unwrap();
        assert_eq!(unfinished.len(), 1, "leaving for good still tells of it");
    }
}

#[test]
fn an_arrival_left_behind_does_not_hold_an_update_and_goes_on_after_it() {
    let place = Place::new();
    let ledger = place.open();
    let comes = begin(&ledger, &id('a')).unwrap();
    comes.add(0, b"01234").unwrap();
    let parts = ledger.folder_of(&id('a')).join(PARTS);
    let written = fs::metadata(&parts).unwrap().modified().unwrap();
    let written = written.duration_since(UNIX_EPOCH).unwrap().as_secs();
    let (moving, left) = (written + MAY_STILL_GO - 1, written + MAY_STILL_GO);
    let long = Duration::from_secs(60);
    assert!(!Ledger::has_none_open_at(ledger.folder(), moving));
    assert_eq!(
        ledger.closes_for(long, moving, |it| it.since),
        Err(LedgerError::OneAtATime)
    );
    assert!(Ledger::has_none_open_at(ledger.folder(), left));
    assert_eq!(ledger.closes_for(long, left, |it| it.since), Ok(()));
    drop(ledger);
    assert_eq!(begin(&place.open(), &id('a')).unwrap().have(), Ok(5));
}

#[test]
fn an_agent_paused_here_is_released_or_comes_back_and_never_both() {
    let place = Place::new();
    let ledger = place.open();
    let (first, second, third) = (id('a'), id('b'), id('c'));
    ledger
        .paused(&first, MAC, AGENT, stopped(Code::NotChecked), 100)
        .unwrap();
    let twice = ledger.paused(&second, MAC, AGENT, stopped(Code::NotChecked), 100);
    assert_eq!(twice, Err(LedgerError::OneAtATime));
    let too_soon = ledger.sent(&first, MAC, 101);
    assert_eq!(too_soon, Err(LedgerError::NotTheSame));
    ledger.weighed(&first, MAC, TOTAL).unwrap();
    let not_sent = ledger.release(&first, MAC, TOTAL, 101);
    assert_eq!(not_sent, Err(LedgerError::Finished));
    ledger.sent(&first, MAC, 101).unwrap();
    drop(ledger);
    let ledger = place.open();
    let unproven = ledger.back(&first, MAC, None, 102);
    assert_eq!(unproven, Err(LedgerError::NotProven));
    ledger.release(&first, MAC, TOTAL, 102).unwrap();
    ledger.release(&first, MAC, TOTAL, 103).unwrap();
    let late = ledger.back(&first, MAC, Some(Proof::ThePerson), 104);
    assert_eq!(late, Err(LedgerError::Finished));
    ledger
        .paused(&second, MAC, AGENT, stopped(Code::NotChecked), 105)
        .unwrap();
    ledger.weighed(&second, MAC, TOTAL).unwrap();
    ledger.sent(&second, MAC, 105).unwrap();
    let proof = Some(Proof::ThePerson);
    ledger.back(&second, MAC, proof, 106).unwrap();
    assert_eq!(ledger.get(&second).unwrap().unwrap().back_by, proof);
    let late = ledger.release(&second, MAC, TOTAL, 107);
    assert_eq!(late, Err(LedgerError::Finished));
    ledger
        .paused(&third, MAC, AGENT, stopped(Code::NotChecked), 108)
        .unwrap();
    ledger.back(&third, MAC, None, 109).unwrap();
    assert_eq!(ledger.sent(&third, MAC, 110), Err(LedgerError::NotTheSame));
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
    ledger
        .paused(&id('c'), MAC, AGENT, stopped(Code::NotChecked), 103)
        .unwrap();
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
    assert_eq!(ledger.set_unreadable_aside(), Ok(1));
    assert!(begin(&ledger, &id('b')).is_ok());
    assert_eq!(begin(&ledger, &id('a')).err(), Some(LedgerError::Disk));
    let fate = ledger.fate(&id('a'), MAC, AGENT, 101);
    assert_eq!(fate, Err(LedgerError::Disk));
    for text in ["", "../a", &"A".repeat(32), &"a".repeat(33)] {
        assert_eq!(CrossingId::new(text), None);
    }
}

#[test]
fn forgetting_goes_on_past_a_state_that_cannot_be_read() {
    let place = Place::new();
    let ledger = place.open();
    begin(&ledger, &id('b')).unwrap().add(0, b"01234").unwrap();
    for broken in ['a', 'c'] {
        fs::create_dir(ledger.folder_of(&id(broken))).unwrap();
        fs::write(ledger.folder_of(&id(broken)).join(STATE), "{").unwrap();
    }
    assert_eq!(ledger.forget(MAC, 101), Err(LedgerError::Disk));
    let known = ledger.get(&id('b')).unwrap().unwrap();
    assert_eq!(known.phase, Phase::Dead);
    assert!(!ledger.folder_of(&id('b')).join(PARTS).exists());
}

#[test]
fn a_new_key_stops_what_was_coming_and_keeps_what_never_arrives() {
    let place = Place::new();
    let ledger = place.open();
    ledger.fate(&id('a'), MAC, AGENT, 100).unwrap();
    begin(&ledger, &id('b')).unwrap();
    ledger.stop_receiving(MAC, 101).unwrap();
    for dead in ['a', 'b'] {
        assert_eq!(begin(&ledger, &id(dead)).err(), Some(LedgerError::Dead));
    }
}

const fn stopped(code: Code) -> Stopped {
    Stopped {
        process: None,
        code,
        stood: None,
    }
}

#[test]
fn what_waits_for_the_person_is_shown_first_however_old_it_is() {
    let place = Place::new();
    let ledger = place.open();
    let left = id('a');
    let stopped = stopped(Code::AllSent);
    ledger.paused(&left, MAC, "left", stopped, 1).unwrap();
    ledger.weighed(&left, MAC, TOTAL).unwrap();
    ledger.sent(&left, MAC, 2).unwrap();
    ledger.release(&left, MAC, TOTAL, 3).unwrap();
    let arrives = |id: &CrossingId, agent: &str, is_asleep, now| {
        drop(ledger.receive(id, MAC, agent, TOTAL, None, now).unwrap());
        ledger.waking(id, MAC, now).unwrap();
        ledger.arrived(id, MAC, is_asleep, now).unwrap();
    };
    arrives(&id('b'), "asleep", true, 4);
    for (digit, now) in ['c', 'd', 'e', 'f'].into_iter().zip(5..) {
        arrives(&id(digit), "awake", false, now);
    }
    let shown = ledger.shown(3).unwrap();
    let ids: Vec<_> = shown.into_iter().map(|known| known.id).collect();
    assert_eq!(ids, [id('b'), left, id('f')]);
}
