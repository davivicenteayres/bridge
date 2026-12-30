use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use aws_lc_rs::rand::SystemRandom;
use serde_json::Value;

use super::*;
use crate::join::tests::{Computer, NOW, joined, point, with_another};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "kb-roster-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        Self(std::env::temp_dir().join(name))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

#[derive(Clone)]
struct Chip {
    computer: Rc<Computer>,
    confirm: Option<ConfirmKey>,
    answers: Rc<Cell<bool>>,
}

impl Chip {
    fn of(computer: &Rc<Computer>) -> Self {
        Self {
            computer: Rc::clone(computer),
            confirm: computer.card().confirms,
            answers: Rc::new(Cell::new(true)),
        }
    }
}

impl Keys for Chip {
    fn identity(&self) -> MachineId {
        self.computer.card().identity
    }

    fn orders(&self) -> Result<Option<OrderKey>, CouldNotAsk> {
        Ok(self.computer.card().orders)
    }

    fn confirms(&self, _bridge: &str) -> Result<Option<ConfirmKey>, CouldNotAsk> {
        self.answers
            .get()
            .then(|| self.confirm.clone())
            .ok_or(CouldNotAsk)
    }

    fn sign_list(&self, text: &str) -> Option<Vec<u8>> {
        let text = text.as_bytes();
        Some(match self.computer.role {
            Role::Controls => {
                let signed = self.computer.orders.sign(&SystemRandom::new(), text);
                signed.ok()?.as_ref().to_vec()
            }
            Role::Receives => self.computer.identity.sign(text).as_ref().to_vec(),
        })
    }
}

fn computer(role: Role) -> Rc<Computer> {
    Rc::new(Computer::new(role))
}

fn open(folder: &Folder, chip: &Chip) -> Result<Roster<Chip>, RosterError> {
    Roster::open(&folder.0, chip.computer.role, chip.clone())
}

fn why(folder: &Folder, chip: &Chip) -> Option<RosterError> {
    open(folder, chip).err()
}

fn with_a_bridge(here: &Rc<Computer>, there: &Computer) -> (Folder, Chip, Proof) {
    let (folder, chip) = (Folder::new(), Chip::of(here));
    let (proof, _) = joined(here, there);
    let mut roster = open(&folder, &chip).unwrap();
    roster.add("one", &proof, NOW).unwrap();
    roster.met(proof.machine(), NOW).unwrap();
    (folder, chip, proof)
}

fn resealed(folder: &Folder, chip: &Chip, change: impl FnOnce(&mut Value)) {
    let path = folder.0.join(LIST);
    let mut sealed: Sealed = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let mut body: Value = serde_json::from_str(&sealed.body).unwrap();
    change(&mut body);
    sealed.body = body.to_string();
    let list = encoded::text(digest(&SHA256, sealed.body.as_bytes()).as_ref());
    let (of, counter) = (chip.identity(), sealed.counter);
    let text = format!("{LIST_HEADER}\nof:{of}\ncounter:{counter}\nlist:{list}\n");
    sealed.signature = Key(chip.sign_list(&text).unwrap());
    fs::write(&path, serde_json::to_vec(&sealed).unwrap()).unwrap();
}

#[test]
fn a_bridge_only_counts_after_the_two_meet_and_survives_a_new_opening() {
    for role in [Role::Controls, Role::Receives] {
        let (here, there) = (computer(role), Computer::new(Role::Controls));
        let (folder, chip) = (Folder::new(), Chip::of(&here));
        let (proof, _) = joined(&here, &there);
        let mut roster = open(&folder, &chip).unwrap();
        roster.add("one", &proof, NOW).unwrap();
        assert_eq!(roster.peers().machines().count(), 0);
        assert_eq!(roster.waiting(NOW).collect::<Vec<_>>(), [proof.machine()]);
        roster.met(proof.machine(), NOW).unwrap();
        let again = open(&folder, &chip).unwrap();
        assert_eq!(again.peers().get(proof.machine()), Some(&proof.peer()));
        assert_eq!((again.counter(), again.role()), (2, role));
    }
}

#[test]
fn one_that_never_met_leaves_after_five_minutes() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    for late in [NOW + LASTS_SECONDS, NOW - 1] {
        let (folder, chip) = (Folder::new(), Chip::of(&here));
        let (proof, _) = joined(&here, &there);
        let mut roster = open(&folder, &chip).unwrap();
        roster.add("one", &proof, NOW).unwrap();
        assert_eq!(
            roster.met(proof.machine(), late),
            Err(RosterError::NotThere)
        );
        assert_eq!(roster.waiting(late).count(), 0);
        assert_eq!(roster.drop_the_late(NOW + 1), Ok(Vec::new()));
        assert_eq!(roster.drop_the_late(late), Ok(vec!["one".to_owned()]));
        assert_eq!(open(&folder, &chip).unwrap().bridge_names().count(), 0);
    }
}

#[test]
fn a_list_changed_without_the_key_closes_everything() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    let (folder, chip, _) = with_a_bridge(&here, &there);
    let path = folder.0.join(LIST);
    let whole = fs::read_to_string(&path).unwrap();
    for changed in [
        whole.replace("\"counter\":2", "\"counter\":3"),
        whole.replace("\\\"forgotten\\\":[]", "\\\"forgotten\\\":[ ]"),
        whole[..whole.len() / 2].to_owned(),
        String::new(),
    ] {
        assert_ne!(changed, whole);
        fs::write(&path, changed).unwrap();
        assert_eq!(why(&folder, &chip), Some(RosterError::Tampered));
    }
    fs::write(&path, &whole).unwrap();
    assert_eq!(why(&folder, &chip), None);
    let stranger = Chip::of(&computer(Role::Controls));
    assert_eq!(why(&folder, &stranger), Some(RosterError::Tampered));
}

#[test]
fn a_program_that_gets_the_list_signed_still_cannot_invent_a_bridge() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    let thief = Computer::new(Role::Controls);
    let (folder, chip, real) = with_a_bridge(&here, &there);

    let mut fake_here = Computer::new(Role::Controls);
    fake_here.confirms = Computer::new(Role::Controls).confirms;
    let (forged, _) = joined(&fake_here, &thief);
    let swapped = with_another(&real, &thief);
    for proof in [forged, swapped] {
        let bridge = Bridge::keep("one", &proof, NOW);
        resealed(&folder, &chip, |body| {
            body["bridges"][0] = serde_json::to_value(&bridge).unwrap();
            body["bridges"][0]["waitingSince"] = Value::Null;
        });
        assert_eq!(why(&folder, &chip), Some(RosterError::Tampered));
    }
}

#[test]
fn a_signed_list_with_another_role_or_a_bridge_twice_or_forgotten_is_refused() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    let changes: [fn(&mut Value); 4] = [
        |body| body["role"] = "receives".into(),
        |body| {
            let twice = body["bridges"][0].clone();
            body["bridges"].as_array_mut().unwrap().push(twice);
        },
        |body| {
            let known = body["bridges"][0]["theirs"]["identity"].clone();
            body["forgotten"].as_array_mut().unwrap().push(known);
        },
        |body| body["extra"] = 1.into(),
    ];
    for change in changes {
        let (folder, chip, _) = with_a_bridge(&here, &there);
        resealed(&folder, &chip, |_| {});
        assert_eq!(why(&folder, &chip), None);
        resealed(&folder, &chip, change);
        assert_eq!(why(&folder, &chip), Some(RosterError::Tampered));
    }
}

#[test]
fn a_confirm_key_that_changed_or_is_gone_is_not_the_same_as_one_nobody_could_ask() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    let (folder, chip, _) = with_a_bridge(&here, &there);
    let other = ConfirmKey::Enclave(point(&Computer::new(Role::Controls).confirms));
    for confirm in [None, Some(other)] {
        let changed = Chip {
            confirm,
            ..chip.clone()
        };
        assert_eq!(why(&folder, &changed), Some(RosterError::Tampered));
    }
    let before = fs::read(folder.0.join(LIST)).unwrap();
    chip.answers.set(false);
    assert_eq!(why(&folder, &chip), Some(RosterError::CouldNotAsk));
    assert_eq!(fs::read(folder.0.join(LIST)).unwrap(), before);
    chip.answers.set(true);
    assert_eq!(why(&folder, &chip), None);
}

#[test]
fn forgetting_gives_back_the_name_of_the_key_and_the_computer_never_returns() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    let (folder, chip, proof) = with_a_bridge(&here, &there);
    let mut roster = open(&folder, &chip).unwrap();
    let (second, _) = joined(&here, &Computer::new(Role::Receives));
    roster.add("two", &second, NOW).unwrap();
    assert_eq!(roster.forget(proof.machine()), Ok(vec!["one".to_owned()]));
    assert_eq!(roster.forget(proof.machine()), Err(RosterError::NotThere));
    let mut again = open(&folder, &chip).unwrap();
    assert_eq!(again.bridge_names().collect::<Vec<_>>(), ["two"]);
    let (back, _) = joined(&here, &there);
    assert_eq!(again.add("three", &back, NOW), Err(RosterError::Forgotten));
}

#[test]
fn one_that_only_receives_forgets_every_bridge_and_wants_a_vouch_for_a_second() {
    let (here, first) = (computer(Role::Receives), Computer::new(Role::Controls));
    let (folder, chip, proof) = with_a_bridge(&here, &first);
    let mut roster = open(&folder, &chip).unwrap();
    let (second, _) = joined(&here, &Computer::new(Role::Controls));
    assert_eq!(
        roster.add("two", &second, NOW),
        Err(RosterError::NeedsAVouch)
    );
    assert_eq!(roster.forget(proof.machine()), Ok(vec!["one".to_owned()]));
    assert_eq!(open(&folder, &chip).unwrap().bridge_names().count(), 0);
}

#[test]
fn a_computer_or_a_key_name_is_never_there_twice() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    let (folder, chip, _) = with_a_bridge(&here, &there);
    let mut roster = open(&folder, &chip).unwrap();
    let (same, _) = joined(&here, &there);
    let (other, _) = joined(&here, &Computer::new(Role::Controls));
    assert_eq!(
        roster.add("two", &same, NOW),
        Err(RosterError::AlreadyThere)
    );
    assert_eq!(
        roster.add("one", &other, NOW),
        Err(RosterError::AlreadyThere)
    );
}

#[test]
fn ten_tries_a_day_in_all_and_a_clock_that_goes_back_gives_none_away() {
    let folder = Folder::new();
    new_folder(&folder.0).unwrap();
    for at in 0..10 {
        assert_eq!(count_a_try(&folder.0, NOW + at), Ok(()));
    }
    for now in [NOW + 10, NOW - 1, NOW + DAY_SECONDS - 1] {
        assert_eq!(count_a_try(&folder.0, now), Err(RosterError::TooManyTries));
    }
    assert_eq!(count_a_try(&folder.0, NOW + DAY_SECONDS), Ok(()));
    fs::write(folder.0.join(TRIES), "[1,").unwrap();
    assert_eq!(count_a_try(&folder.0, NOW), Err(RosterError::Tampered));
}
