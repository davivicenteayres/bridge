use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use aws_lc_rs::rand::SystemRandom;
use serde_json::Value;

use super::*;
use crate::join::tests::{Computer, NOW, joined, point, with_another};
use crate::order::is_order_text;

pub(crate) struct Folder(pub(crate) PathBuf);

impl Folder {
    pub(crate) fn new() -> Self {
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
    asks: Asks,
}

impl Chip {
    fn of(computer: &Rc<Computer>) -> Self {
        Self {
            computer: Rc::clone(computer),
            confirm: computer.card().confirms,
            answers: Rc::new(Cell::new(true)),
            asks: match computer.role {
                Role::Controls => Asks::APerson,
                Role::Receives => Asks::TheTerminal,
            },
        }
    }
}

impl Keys for Chip {
    fn asks(&self) -> Asks {
        self.asks
    }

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
        assert!(is_order_text(text));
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
    roster.add("one", &proof, None, NOW).unwrap();
    roster
        .met(proof.machine(), &proof.transcript().unwrap(), NOW)
        .unwrap();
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
        roster.add("one", &proof, None, NOW).unwrap();
        assert_eq!(roster.peers().machines().count(), 0);
        assert_eq!(roster.waiting(NOW).collect::<Vec<_>>(), [proof.machine()]);
        roster
            .met(proof.machine(), &proof.transcript().unwrap(), NOW)
            .unwrap();
        drop(roster);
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
        roster.add("one", &proof, None, NOW).unwrap();
        assert_eq!(
            roster.met(proof.machine(), &proof.transcript().unwrap(), late),
            Err(RosterError::NotThere)
        );
        assert_eq!(roster.waiting(late).count(), 0);
        assert_eq!(roster.drop_the_late(NOW + 1), Ok(Vec::new()));
        assert_eq!(roster.drop_the_late(late), Ok(vec!["one".to_owned()]));
        drop(roster);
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
        let bridge = Bridge::keep("one", &proof, None, NOW);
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
    roster.add("two", &second, None, NOW).unwrap();
    assert_eq!(roster.forget(proof.machine()), Ok(vec!["one".to_owned()]));
    assert_eq!(
        roster.forget(proof.machine()),
        Ok(Vec::new()),
        "already done"
    );
    drop(roster);
    let mut again = open(&folder, &chip).unwrap();
    assert_eq!(again.bridge_names().collect::<Vec<_>>(), ["two"]);
    let (back, _) = joined(&here, &there);
    assert_eq!(
        again.add("three", &back, None, NOW),
        Err(RosterError::Forgotten)
    );
}

fn vouch(by: &Computer, proof: &Proof) -> Vouch {
    let by_id = by.card().identity;
    let shown = proof.shown_there();
    let text = proof.vouch_text(by_id, &proof.ours.card, &shown).unwrap();
    let signature = by.sign(&text);
    Vouch {
        by: by_id,
        signature,
    }
}

#[test]
fn a_second_controller_of_one_that_only_receives_needs_one_already_trusted() {
    let (here, first) = (computer(Role::Receives), Computer::new(Role::Controls));
    let (folder, chip, proof) = with_a_bridge(&here, &first);
    let mut roster = open(&folder, &chip).unwrap();
    let new = Computer::new(Role::Controls);
    let (second, _) = joined(&here, &new);
    let (elsewhere, _) = joined(&here, &new);
    let accepted = Vouch {
        by: proof.machine(),
        signature: proof.signed_there.clone(),
    };
    let by_a_stranger = vouch(&Computer::new(Role::Controls), &second);
    for bad in [
        None,
        Some(vouch(&new, &second)),
        Some(Vouch {
            by: proof.machine(),
            ..by_a_stranger.clone()
        }),
        Some(by_a_stranger),
        Some(vouch(&first, &elsewhere)),
        Some(accepted),
    ] {
        let refused = roster.add("two", &second, bad, NOW);
        assert_eq!(refused, Err(RosterError::NeedsAVouch));
    }
    let good = vouch(&first, &second);
    roster.add("two", &second, Some(good), NOW).unwrap();
    let (third, _) = joined(&here, &Computer::new(Role::Controls));
    let too_early = roster.add("three", &third, Some(vouch(&new, &third)), NOW);
    assert_eq!(too_early, Err(RosterError::NeedsAVouch));
    roster
        .met(second.machine(), &second.transcript().unwrap(), NOW)
        .unwrap();
    drop(roster);
    let again = open(&folder, &chip).unwrap();
    assert_eq!(again.peers().machines().count(), 2);
    let vouched: Vec<_> = again.vouched_by(proof.machine()).collect();
    assert_eq!(vouched, [second.machine()]);

    drop(again);
    let whole = fs::read(folder.0.join(LIST)).unwrap();
    resealed(&folder, &chip, |body| {
        body["bridges"][1]["vouched"] = Value::Null
    });
    assert_eq!(why(&folder, &chip), Some(RosterError::Tampered));
    fs::write(folder.0.join(LIST), whole).unwrap();
    let mut again = open(&folder, &chip).unwrap();
    let gone = again.forget(proof.machine()).unwrap();
    assert_eq!(gone, ["one", "two"]);
    drop(again);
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
        roster.add("one", &other, None, NOW),
        Err(RosterError::AlreadyThere)
    );
    let gone = roster.add("two", &same, None, NOW);
    assert_eq!(gone, Ok(vec!["one".to_owned()]));
    assert_eq!(roster.machines().len(), 1);
}

#[test]
fn ten_tries_a_day_in_all_and_a_clock_that_goes_back_gives_none_away() {
    let folder = Folder::new();
    let roster = open(&folder, &Chip::of(&computer(Role::Controls))).unwrap();
    for at in 0..10 {
        assert_eq!(roster.count_a_try(NOW + at), Ok(()));
    }
    for now in [NOW + 10, NOW - 1, NOW + DAY_SECONDS - 2] {
        assert_eq!(roster.count_a_try(now), Err(RosterError::TooManyTries));
    }
    assert_eq!(roster.count_a_try(NOW - 1 + DAY_SECONDS), Ok(()));
}

#[test]
fn a_windows_dressed_as_one_that_only_receives_without_hello_is_refused() {
    let (here, thief) = (computer(Role::Receives), Computer::new(Role::Controls));
    let (folder, linux, proof) = with_a_bridge(&here, &thief);
    let windows = Chip {
        asks: Asks::APerson,
        ..linux.clone()
    };
    assert_eq!(why(&folder, &linux), None);
    assert_eq!(why(&folder, &windows), Some(RosterError::Tampered));
    let empty = Folder::new();
    let mut roster = open(&empty, &windows).unwrap();
    let refused = roster.add("one", &proof, None, NOW);
    assert_eq!(refused, Err(RosterError::NeedsAPerson));
}

#[test]
fn only_one_program_has_the_list_open() {
    let (folder, chip) = (Folder::new(), Chip::of(&computer(Role::Controls)));
    let first = open(&folder, &chip).unwrap();
    assert_eq!(why(&folder, &chip), Some(RosterError::AlreadyOpen));
    drop(first);
    assert_eq!(why(&folder, &chip), None);
}

#[test]
fn a_late_one_does_not_hold_the_place_of_the_next_try() {
    let (here, there) = (computer(Role::Receives), Computer::new(Role::Controls));
    let (folder, chip) = (Folder::new(), Chip::of(&here));
    let mut roster = open(&folder, &chip).unwrap();
    let (proof, _) = joined(&here, &there);
    roster.add("one", &proof, None, NOW).unwrap();
    let (other, _) = joined(&here, &Computer::new(Role::Controls));
    let soon = roster.add("two", &other, None, NOW + 1);
    assert_eq!(soon, Err(RosterError::NeedsAVouch));
    let later = roster.add("two", &other, None, NOW + LASTS_SECONDS);
    assert_eq!(later, Ok(vec!["one".to_owned()]));
}

#[test]
fn joining_the_same_one_again_takes_the_place_of_the_old_bridge() {
    for role in [Role::Controls, Role::Receives] {
        let (here, there) = (computer(role), Computer::new(Role::Controls));
        let (folder, chip) = (Folder::new(), Chip::of(&here));
        let mut roster = open(&folder, &chip).unwrap();
        let (half, _) = joined(&here, &there);
        roster.add("one", &half, None, NOW).unwrap();
        let (whole, _) = joined(&here, &there);
        let gone = roster.add("two", &whole, None, NOW + 1);
        assert_eq!(gone, Ok(vec!["one".to_owned()]));
        let old = half.transcript().unwrap();
        let refused = roster.met(there.card().identity, &old, NOW + 1);
        assert_eq!(refused, Err(RosterError::NotTheSame));
        let said = whole.transcript().unwrap();
        roster.met(there.card().identity, &said, NOW + 1).unwrap();
        let (again, _) = joined(&here, &there);
        let gone = roster.add("three", &again, None, NOW + 1);
        assert_eq!(gone, Ok(vec!["two".to_owned()]));
        assert_eq!(roster.peers().machines().count(), 0, "until they meet");
        drop(roster);
        assert_eq!(why(&folder, &chip), None);
    }
}

#[test]
fn one_that_only_received_does_not_come_back_controlling() {
    let here = computer(Role::Controls);
    let secret = [7; 32];
    let receives = Computer::of(Role::Receives, &secret);
    let controls = Computer::of(Role::Controls, &secret);
    let (folder, chip) = (Folder::new(), Chip::of(&here));
    let mut roster = open(&folder, &chip).unwrap();
    let (old, _) = joined(&here, &receives);
    roster.add("one", &old, None, NOW).unwrap();
    let (more, _) = joined(&here, &controls);
    let refused = roster.add("two", &more, None, NOW);
    assert_eq!(refused, Err(RosterError::NotTheSame));
    let (same, _) = joined(&here, &receives);
    assert!(roster.add("two", &same, None, NOW).is_ok());
}

#[test]
fn a_key_left_without_a_bridge_is_found_when_opening_again() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    let (folder, chip) = (Folder::new(), Chip::of(&here));
    let mut roster = open(&folder, &chip).unwrap();
    let (kept, left) = (roster.draw_a_name().unwrap(), roster.draw_a_name().unwrap());
    assert!(kept != left && kept.len() == 32);
    let (proof, _) = joined(&here, &there);
    roster.add(&kept, &proof, None, NOW).unwrap();
    assert_eq!(roster.keys_to_delete(), Ok(Vec::new()), "still joining");
    drop(roster);
    let mut roster = open(&folder, &chip).unwrap();
    assert_eq!(roster.keys_to_delete(), Ok(vec![left.clone()]));
    roster.key_is_gone(&left).unwrap();
    assert_eq!(roster.keys_to_delete(), Ok(Vec::new()));
    roster.forget(proof.machine()).unwrap();
    drop(roster);
    let roster = open(&folder, &chip).unwrap();
    assert_eq!(roster.keys_to_delete(), Ok(vec![kept]));
}

#[test]
fn a_join_given_up_leaves_its_key_to_delete() {
    let (folder, chip) = (Folder::new(), Chip::of(&computer(Role::Controls)));
    let mut roster = open(&folder, &chip).unwrap();
    let name = roster.draw_a_name().unwrap();
    assert_eq!(roster.keys_to_delete(), Ok(Vec::new()));
    roster.gave_up(&name);
    assert_eq!(roster.keys_to_delete(), Ok(vec![name]));
}

#[test]
fn tries_marked_in_the_future_close_the_joining_for_a_day_at_most() {
    let (folder, chip) = (Folder::new(), Chip::of(&computer(Role::Controls)));
    let roster = open(&folder, &chip).unwrap();
    let years = NOW + 900 * DAY_SECONDS;
    for _ in 0..TRIES_A_DAY {
        roster.count_a_try(years).unwrap();
    }
    assert_eq!(roster.count_a_try(NOW), Err(RosterError::TooManyTries));
    let almost = roster.count_a_try(NOW + DAY_SECONDS - 1);
    assert_eq!(almost, Err(RosterError::TooManyTries));
    assert_eq!(roster.count_a_try(NOW + DAY_SECONDS), Ok(()));
}

#[test]
fn a_spoiled_file_beside_the_list_closes_the_joining_until_a_person_sets_it_aside() {
    let (folder, chip) = (Folder::new(), Chip::of(&computer(Role::Controls)));
    let mut roster = open(&folder, &chip).unwrap();
    roster.count_a_try(NOW).unwrap();
    assert_eq!(roster.set_unreadable_aside(), Ok(Vec::new()));
    fs::write(folder.0.join(TRIES), "[1,").unwrap();
    fs::write(folder.0.join(NAMES), "[\"kiwibridge\"]").unwrap();
    assert_eq!(roster.count_a_try(NOW), Err(RosterError::Tampered));
    assert_eq!(roster.keys_to_delete(), Err(RosterError::Tampered));
    assert_eq!(roster.draw_a_name(), Err(RosterError::Tampered));
    assert_eq!(roster.set_unreadable_aside(), Ok(vec![TRIES, NAMES]));
    assert_eq!(roster.count_a_try(NOW), Ok(()));
    assert!(roster.draw_a_name().is_ok());
    assert!(folder.0.join("key-names.json.unreadable").exists());
}

#[test]
fn the_two_only_meet_over_the_same_exchange() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    let (folder, chip) = (Folder::new(), Chip::of(&here));
    let mut roster = open(&folder, &chip).unwrap();
    let ((proof, _), (another, _)) = (joined(&here, &there), joined(&here, &there));
    roster.add("one", &proof, None, NOW).unwrap();
    let said = another.transcript().unwrap();
    let refused = roster.met(proof.machine(), &said, NOW);
    assert_eq!(refused, Err(RosterError::NotTheSame));
    assert_eq!(roster.peers().machines().count(), 0);
}

#[test]
fn whoever_vouches_types_the_number_of_the_new_one_for_a_computer_it_has_met() {
    let (here, new) = (Computer::new(Role::Receives), Computer::new(Role::Controls));
    let by = computer(Role::Controls);
    let (folder, chip, met) = with_a_bridge(&by, &here);
    let roster = open(&folder, &chip).unwrap();
    let (proof, seen_by_new) = joined(&here, &new);
    let shown = proof.shown_there();
    let asks = |proof: &Proof, from, typed: &str| roster.vouch_text(proof, from, typed).err();
    assert_eq!(asks(&proof, met.machine(), &shown), None);
    for wrong in ["", "1234567", &seen_by_new.shown_there()] {
        assert_eq!(
            asks(&proof, met.machine(), wrong),
            Some(Failure::WrongNumber)
        );
    }
    let stranger = Computer::new(Role::Receives);
    let (theirs, _) = joined(&stranger, &new);
    let shown_there = theirs.shown_there();
    for from in [met.machine(), stranger.card().identity] {
        assert_eq!(asks(&theirs, from, &shown_there), Some(Failure::BadCard));
    }
    let mut unsigned = proof.clone();
    unsigned.signed_there.clear();
    let refused = asks(&unsigned, met.machine(), &shown);
    assert_eq!(refused, Some(Failure::BadSignature));
}

#[test]
fn a_bridge_the_other_no_longer_has_is_taken_out_and_can_come_back() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    let (folder, chip, proof) = with_a_bridge(&here, &there);
    let mut roster = open(&folder, &chip).unwrap();
    assert_eq!(roster.take_out(proof.machine()), Ok(vec!["one".to_owned()]));
    assert!(!roster.has_forgotten(proof.machine()));
    let (again, _) = joined(&here, &there);
    assert_eq!(roster.add("two", &again, None, NOW), Ok(Vec::new()));
}

#[test]
fn taking_out_one_that_vouched_takes_those_it_let_in() {
    let (here, first) = (computer(Role::Receives), Computer::new(Role::Controls));
    let (folder, chip, proof) = with_a_bridge(&here, &first);
    let mut roster = open(&folder, &chip).unwrap();
    let (second, _) = joined(&here, &Computer::new(Role::Controls));
    let vouched = Some(vouch(&first, &second));
    roster.add("two", &second, vouched.clone(), NOW).unwrap();
    assert_eq!(
        roster.take_out(second.machine()),
        Ok(vec!["two".to_owned()])
    );
    roster.add("two", &second, vouched, NOW).unwrap();
    let gone = roster.take_out(proof.machine()).unwrap();
    assert_eq!(gone, ["one", "two"]);
    drop(roster);
    assert_eq!(why(&folder, &chip), None);
}

#[test]
fn only_those_that_met_and_control_by_their_card_count_as_controllers() {
    let here = computer(Role::Controls);
    let (folder, chip, controls) = with_a_bridge(&here, &Computer::new(Role::Controls));
    let mut roster = open(&folder, &chip).unwrap();
    let (receives, _) = joined(&here, &Computer::new(Role::Receives));
    let (waits, _) = joined(&here, &Computer::new(Role::Controls));
    roster.add("two", &receives, None, NOW).unwrap();
    let said = receives.transcript().unwrap();
    roster.met(receives.machine(), &said, NOW).unwrap();
    roster.add("three", &waits, None, NOW).unwrap();
    assert_eq!(roster.controllers(), BTreeSet::from([controls.machine()]));
}

#[test]
fn after_a_write_that_failed_no_key_leaves_until_the_list_is_read_again() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    let (folder, chip) = (Folder::new(), Chip::of(&here));
    let mut roster = open(&folder, &chip).unwrap();
    let name = roster.draw_a_name().unwrap();
    let before = roster.body.clone();
    let (proof, _) = joined(&here, &there);
    roster.add(&name, &proof, None, NOW).unwrap();
    roster.body = before;
    roster.counter = 0;
    roster.is_unsure = true;
    roster.gave_up(&name);
    assert_eq!(roster.keys_to_delete(), Err(RosterError::Disk));
    let (other, _) = joined(&here, &Computer::new(Role::Controls));
    let refused = roster.add(&name, &other, None, NOW);
    assert_eq!(
        refused,
        Err(RosterError::AlreadyThere),
        "it read the disk first"
    );
    assert_eq!(roster.keys_to_delete(), Ok(Vec::new()));
    assert_eq!(roster.bridge_names().collect::<Vec<_>>(), [name]);
}

#[test]
fn a_disk_that_refuses_the_list_leaves_it_unsure() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    let (folder, chip) = (Folder::new(), Chip::of(&here));
    let mut roster = open(&folder, &chip).unwrap();
    let name = roster.draw_a_name().unwrap();
    let blocked = folder.0.join(format!("{LIST}.next"));
    fs::create_dir(&blocked).unwrap();
    let (proof, _) = joined(&here, &there);
    assert_eq!(roster.add(&name, &proof, None, NOW), Err(RosterError::Disk));
    roster.gave_up(&name);
    assert_eq!(roster.keys_to_delete(), Err(RosterError::Disk));
    fs::remove_dir(&blocked).unwrap();
    roster.settle().unwrap();
    assert_eq!(roster.keys_to_delete(), Ok(vec![name]));
}

#[test]
fn with_a_first_bridge_still_waiting_another_computer_does_not_enter() {
    let (here, first) = (computer(Role::Receives), Computer::new(Role::Controls));
    let (folder, chip) = (Folder::new(), Chip::of(&here));
    let mut roster = open(&folder, &chip).unwrap();
    assert_eq!(roster.can_join(), Ok(()));
    let (proof, _) = joined(&here, &first);
    roster.add("one", &proof, None, NOW).unwrap();
    let other = MachineId::new([9; 32]);
    assert_eq!(
        roster.may_add(other, Role::Controls, NOW),
        Err(RosterError::NeedsAVouch)
    );
    assert_eq!(roster.may_add(proof.machine(), Role::Controls, NOW), Ok(()));
    assert_eq!(
        roster.may_add(other, Role::Controls, NOW + LASTS_SECONDS),
        Ok(())
    );
    let said = proof.transcript().unwrap();
    roster.met(proof.machine(), &said, NOW).unwrap();
    assert_eq!(
        roster.may_add(other, Role::Controls, NOW),
        Ok(()),
        "the first can say yes"
    );
    assert_eq!(roster.can_join(), Ok(()));
    roster.draw_a_name().unwrap();
    assert_eq!(roster.can_join(), Err(RosterError::AlreadyJoining));
}

#[test]
fn forgetting_answers_for_what_is_on_the_disk() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    let (folder, chip, proof) = with_a_bridge(&here, &there);
    let mut roster = open(&folder, &chip).unwrap();
    let blocked = folder.0.join(format!("{LIST}.next"));
    fs::create_dir(&blocked).unwrap();
    assert_eq!(roster.forget(proof.machine()), Err(RosterError::Disk));
    fs::remove_dir(&blocked).unwrap();
    assert_eq!(roster.forget(proof.machine()), Ok(vec!["one".to_owned()]));
    let stranger = Computer::new(Role::Controls).card().identity;
    assert_eq!(roster.forget(stranger), Err(RosterError::NotThere));
}
