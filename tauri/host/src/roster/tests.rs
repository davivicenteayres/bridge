use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::EcdsaKeyPair;
use serde_json::{Value, json};

use super::*;
use crate::client::System;
use crate::frozen;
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
        whole.replace("\\\"forgotten\\\":{}", "\\\"forgotten\\\":{ }"),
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
fn a_list_of_a_newer_version_says_so_and_stays_as_it_was() {
    for role in [Role::Controls, Role::Receives] {
        let (here, there) = (computer(role), Computer::new(Role::Controls));
        let (folder, chip, _) = with_a_bridge(&here, &there);
        resealed(&folder, &chip, |body| {
            body["format"] = json!(FORMAT + 1);
            body["bridges"][0]["fromTheFuture"] = json!(true);
        });
        let path = folder.0.join(LIST);
        let newer = fs::read(&path).unwrap();
        assert_eq!(why(&folder, &chip), Some(RosterError::Newer));
        assert_eq!(why(&folder, &chip), Some(RosterError::Newer));
        assert_eq!(fs::read(&path).unwrap(), newer);
        let stranger = Chip::of(&computer(role));
        assert_eq!(why(&folder, &stranger), Some(RosterError::Tampered));
        assert_eq!(fs::read(&path).unwrap(), newer);
    }
}

#[test]
fn a_list_with_something_unknown_in_this_same_version_is_tampered() {
    let (here, there) = (computer(Role::Receives), Computer::new(Role::Controls));
    let (folder, chip, _) = with_a_bridge(&here, &there);
    resealed(&folder, &chip, |body| {
        body["bridges"][0]["fromTheFuture"] = json!(true);
    });
    assert_eq!(why(&folder, &chip), Some(RosterError::Tampered));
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
            let known = known.as_str().unwrap();
            body["forgotten"][known] = serde_json::json!({
                "signed": encoded::text(&[0; 64]), "told": {}, "card": null, "takenBy": []
            });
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

struct Elsewhere {
    disk: Chip,
    chip: Option<Chip>,
}

impl Keys for Elsewhere {
    fn asks(&self) -> Asks {
        self.disk.asks()
    }

    fn identity(&self) -> MachineId {
        self.disk.identity()
    }

    fn orders(&self) -> Result<Option<OrderKey>, CouldNotAsk> {
        self.chip.as_ref().map_or(Ok(None), Keys::orders)
    }

    fn confirms(&self, bridge: &str) -> Result<Option<ConfirmKey>, CouldNotAsk> {
        let chip = self.chip.as_ref();
        chip.map_or(Ok(None), |chip| chip.confirms(bridge))
    }

    fn sign_list(&self, text: &str) -> Option<Vec<u8>> {
        match &self.chip {
            Some(chip) => chip.sign_list(text),
            None => {
                let signed = self.disk.computer.identity.sign(text.as_bytes());
                Some(signed.as_ref().to_vec())
            }
        }
    }
}

fn sealed_again_by(folder: &Folder, keys: &Elsewhere) {
    let path = folder.0.join(LIST);
    let mut sealed: Sealed = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let list = encoded::text(digest(&SHA256, sealed.body.as_bytes()).as_ref());
    let (of, counter) = (keys.identity(), sealed.counter);
    let text = format!("{LIST_HEADER}\nof:{of}\ncounter:{counter}\nlist:{list}\n");
    sealed.signature = Key(keys.sign_list(&text).unwrap());
    fs::write(&path, serde_json::to_vec(&sealed).unwrap()).unwrap();
}

#[test]
fn the_disk_of_one_with_a_chip_opens_no_bridge_in_another_machine() {
    let (here, there) = (computer(Role::Controls), Computer::new(Role::Controls));
    for other in [None, Some(Chip::of(&computer(Role::Controls)))] {
        let (folder, disk, _) = with_a_bridge(&here, &there);
        assert_eq!(why(&folder, &disk), None, "in its own machine");
        for seals_it_again in [false, true] {
            let keys = || Elsewhere {
                disk: disk.clone(),
                chip: other.clone(),
            };
            if seals_it_again {
                sealed_again_by(&folder, &keys());
            }
            let opened = Roster::open(&folder.0, Role::Controls, keys());
            assert_eq!(opened.err(), Some(RosterError::Tampered));
        }
    }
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

pub(crate) fn vouch(by: &Computer, proof: &Proof) -> Vouch {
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
    assert!(again.has_forgotten(proof.machine()));
    assert!(
        !again.has_forgotten(second.machine()),
        "it may be a good one"
    );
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

fn forgets(by: &Chip, gone: MachineId) -> Notice {
    let signature = by.sign_list(&notice_text(by.identity(), gone)).unwrap();
    Notice {
        gone,
        signature: Base64Bytes(signature.try_into().unwrap()),
    }
}

#[test]
fn one_told_forgets_too_and_answers_with_its_own_word() {
    let (here, there) = (computer(Role::Controls), computer(Role::Controls));
    let (folder, chip, proof) = with_a_bridge(&here, &there);
    let mut roster = open(&folder, &chip).unwrap();
    let tower = Computer::new(Role::Controls);
    let (of_tower, _) = joined(&here, &tower);
    roster.add("two", &of_tower, None, NOW).unwrap();
    let (from, gone) = (proof.machine(), of_tower.machine());
    let told = forgets(&Chip::of(&there), gone);
    let (ours, left) = roster.hear(from, &told).unwrap();
    assert_eq!(left, ["two"]);
    assert!(ours.gone == gone && ours.is_by(&here.card()));
    assert!(roster.has_forgotten(gone) && roster.to_tell(from).is_empty());
    assert_eq!(
        roster.hear(from, &told),
        Ok((ours, Vec::new())),
        "said twice"
    );
    let never_seen = Computer::new(Role::Controls);
    let stranger = never_seen.card().identity;
    roster
        .hear(from, &forgets(&Chip::of(&there), stranger))
        .unwrap();
    drop(roster);
    let mut again = open(&folder, &chip).unwrap();
    for (computer, name) in [(&tower, "three"), (&never_seen, "four")] {
        let back = again.add(name, &joined(&here, computer).0, None, NOW);
        assert_eq!(back, Err(RosterError::Forgotten));
    }
}

#[test]
fn a_notice_only_counts_from_a_controller_we_know_and_signed_by_it() {
    let here = computer(Role::Controls);
    let (windows, linux) = (computer(Role::Controls), computer(Role::Receives));
    let (folder, chip, proof) = with_a_bridge(&here, &windows);
    let mut roster = open(&folder, &chip).unwrap();
    let (of_linux, _) = joined(&here, &linux);
    roster.add("two", &of_linux, None, NOW).unwrap();
    let (from, receives) = (proof.machine(), of_linux.machine());
    let by_windows = Chip::of(&windows);
    let mut of_another = forgets(&by_windows, receives);
    of_another.gone = MachineId::new([9; 32]);
    let cases = [
        (from, forgets(&Chip::of(&linux), receives)),
        (from, of_another),
        (from, forgets(&by_windows, from)),
        (from, forgets(&by_windows, chip.identity())),
        (receives, forgets(&Chip::of(&linux), from)),
    ];
    let before = fs::read(folder.0.join(LIST)).unwrap();
    for (from, notice) in cases {
        assert_eq!(roster.hear(from, &notice), Err(RosterError::Tampered));
    }
    let nobody = MachineId::new([8; 32]);
    let refused = roster.hear(nobody, &forgets(&by_windows, receives));
    assert_eq!(refused, Err(RosterError::NotThere));
    assert_eq!(fs::read(folder.0.join(LIST)).unwrap(), before);
}

#[test]
fn it_is_known_who_was_not_told_until_each_one_signs() {
    let here = computer(Role::Controls);
    let (windows, linux) = (computer(Role::Controls), computer(Role::Receives));
    let (folder, chip, proof) = with_a_bridge(&here, &windows);
    let mut roster = open(&folder, &chip).unwrap();
    let (of_linux, _) = joined(&here, &linux);
    roster.add("two", &of_linux, None, NOW).unwrap();
    let (from, receives) = (proof.machine(), of_linux.machine());
    let said = of_linux.transcript().unwrap();
    roster.met(receives, &said, NOW).unwrap();
    let (tower, _) = joined(&here, &Computer::new(Role::Controls));
    roster.add("three", &tower, None, NOW).unwrap();
    let gone = tower.machine();
    roster.forget(gone).unwrap();
    assert_eq!(roster.gone(), BTreeMap::from([(gone, true)]));
    let missing = |roster: &Roster<Chip>| roster.not_told().remove(&gone).unwrap_or_default();
    assert_eq!(missing(&roster), BTreeSet::from([from, receives]));
    assert!(roster.to_tell(from)[0].is_by(&here.card()));
    let false_word = forgets(&Chip::of(&linux), gone);
    let refused = roster.heard(from, &[false_word]);
    assert_eq!(refused, Err(RosterError::Tampered));
    roster
        .heard(from, &[forgets(&Chip::of(&windows), gone)])
        .unwrap();
    drop(roster);
    let mut again = open(&folder, &chip).unwrap();
    assert_eq!(missing(&again), BTreeSet::from([receives]));
    again
        .heard(receives, &[forgets(&Chip::of(&linux), gone)])
        .unwrap();
    assert!(again.not_told().is_empty());
    assert_eq!(again.gone(), BTreeMap::from([(gone, true)]));
}

#[test]
fn strangers_have_a_ceiling_for_each_one_that_tells_and_those_we_know_have_none() {
    let here = computer(Role::Controls);
    let (windows, mac) = (computer(Role::Controls), computer(Role::Controls));
    let (folder, chip, proof) = with_a_bridge(&here, &windows);
    let mut roster = open(&folder, &chip).unwrap();
    let tower = Computer::new(Role::Controls);
    let (of_mac, _) = joined(&here, &mac);
    let (of_tower, _) = joined(&here, &tower);
    roster.add("two", &of_mac, None, NOW).unwrap();
    roster.add("three", &of_tower, None, NOW).unwrap();
    let from = proof.machine();
    let mut next = roster.body.clone();
    for number in 0..MOST_STRANGERS {
        let mut bytes = [7; 32];
        bytes[..8].copy_from_slice(&number.to_be_bytes());
        let gone = Gone {
            signed: Base64Bytes([0; 64]),
            told: BTreeMap::new(),
            card: None,
            taken_by: BTreeSet::from([from]),
            by_a_person: false,
        };
        next.forgotten.insert(MachineId::new(bytes), gone);
    }
    roster.write(next).unwrap();
    let (by, stranger) = (Chip::of(&windows), MachineId::new([9; 32]));
    let one_more = roster.hear(from, &forgets(&by, stranger));
    assert_eq!(one_more, Err(RosterError::TooMany));
    let known = roster.hear(from, &forgets(&by, of_tower.machine()));
    assert_eq!(known.unwrap().1, ["three"]);
    let by_mac = forgets(&Chip::of(&mac), stranger);
    assert!(roster.hear(of_mac.machine(), &by_mac).is_ok());
}

#[test]
fn two_that_forget_each_other_both_leave_whichever_is_heard_first() {
    for tower_is_first in [true, false] {
        let here = computer(Role::Controls);
        let (mac, tower) = (computer(Role::Controls), computer(Role::Controls));
        let (folder, chip, of_mac) = with_a_bridge(&here, &mac);
        let mut roster = open(&folder, &chip).unwrap();
        let (of_tower, _) = joined(&here, &tower);
        roster.add("two", &of_tower, None, NOW).unwrap();
        let ids = (of_mac.machine(), of_tower.machine());
        let mut both = [
            (ids.1, forgets(&Chip::of(&tower), ids.0)),
            (ids.0, forgets(&Chip::of(&mac), ids.1)),
        ];
        if !tower_is_first {
            both.reverse();
        }
        for (from, notice) in &both {
            let (ours, _) = roster.hear(*from, notice).unwrap();
            assert!(ours.is_by(&here.card()));
        }
        drop(roster);
        let again = open(&folder, &chip).unwrap();
        assert!(again.has_forgotten(ids.0) && again.has_forgotten(ids.1));
        assert_eq!(again.bridge_names().count(), 0);
    }
}

#[test]
fn one_shown_out_takes_nobody_but_who_showed_it_out() {
    let here = computer(Role::Controls);
    let (mac, tower) = (computer(Role::Controls), computer(Role::Controls));
    let (folder, chip, of_mac) = with_a_bridge(&here, &mac);
    let mut roster = open(&folder, &chip).unwrap();
    let (of_tower, _) = joined(&here, &tower);
    let (of_linux, _) = joined(&here, &Computer::new(Role::Receives));
    roster.add("two", &of_tower, None, NOW).unwrap();
    roster.add("three", &of_linux, None, NOW).unwrap();
    let stolen = of_tower.machine();
    let by_mac = forgets(&Chip::of(&mac), stolen);
    roster.hear(of_mac.machine(), &by_mac).unwrap();
    for other in [of_linux.machine(), MachineId::new([9; 32])] {
        let refused = roster.hear(stolen, &forgets(&Chip::of(&tower), other));
        assert_eq!(refused, Err(RosterError::Forgotten));
    }
    assert_eq!(roster.bridge_names().count(), 2);

    let (folder, chip, of_tower) = with_a_bridge(&here, &tower);
    let mut roster = open(&folder, &chip).unwrap();
    roster.add("two", &of_mac, None, NOW).unwrap();
    roster.forget(of_tower.machine()).unwrap();
    let by_tower = forgets(&Chip::of(&tower), of_mac.machine());
    let refused = roster.hear(of_tower.machine(), &by_tower);
    assert_eq!(refused, Err(RosterError::Forgotten), "a person did it here");
}

#[test]
fn being_forgotten_takes_that_bridge_only_and_is_never_our_word() {
    let here = computer(Role::Controls);
    let (mac, windows) = (computer(Role::Controls), computer(Role::Controls));
    let (folder, chip, of_mac) = with_a_bridge(&here, &mac);
    let mut roster = open(&folder, &chip).unwrap();
    let (of_windows, _) = joined(&here, &windows);
    roster.add("two", &of_windows, None, NOW).unwrap();
    let by = of_mac.machine();
    let false_word = forgets(&Chip::of(&windows), chip.identity()).signature;
    let refused = roster.was_forgotten_by(by, false_word, None);
    assert_eq!(refused, Err(RosterError::Tampered));
    let word = forgets(&Chip::of(&mac), chip.identity()).signature;
    assert_eq!(
        roster.was_forgotten_by(by, word, None),
        Ok(vec!["one".to_owned()])
    );
    drop(roster);
    let mut again = open(&folder, &chip).unwrap();
    assert_eq!(again.bridge_names().collect::<Vec<_>>(), ["two"]);
    assert_eq!(again.forgotten_by().collect::<Vec<_>>(), [by]);
    assert!(!again.has_forgotten(by) && again.to_tell(of_windows.machine()).is_empty());
    assert_eq!(again.forget(by), Ok(Vec::new()), "it was not me");
    assert_eq!(again.forgotten_by().count(), 0);
    assert_eq!(again.to_tell(of_windows.machine()).len(), 1);
}

#[test]
fn one_that_only_receives_never_shows_this_one_out() {
    const WHO: MachineId = MachineId::new([77; 32]);
    for role in [Role::Receives, Role::Controls] {
        let (here, there) = (computer(Role::Controls), computer(role));
        let (folder, chip, of_it) = with_a_bridge(&here, &there);
        let mut roster = open(&folder, &chip).unwrap();
        assert!(!roster.was_shown_out());
        let word = forgets(&Chip::of(&there), chip.identity()).signature;
        roster
            .was_forgotten_by(of_it.machine(), word, Some(WHO))
            .unwrap();
        let controls = role == Role::Controls;
        let machine = of_it.machine();
        let who: Vec<_> = roster.who_forgot_us().collect();
        assert_eq!(
            who,
            [ForgotYou {
                machine,
                controls,
                by: (!controls).then_some(WHO)
            }]
        );
        assert_eq!(roster.was_shown_out(), controls);
    }
}

#[test]
fn one_a_person_forgot_takes_nobody_whoever_says_it_too() {
    for person_is_first in [true, false] {
        let here = computer(Role::Controls);
        let (mac, tower) = (computer(Role::Controls), computer(Role::Controls));
        let (folder, chip, of_mac) = with_a_bridge(&here, &mac);
        let mut roster = open(&folder, &chip).unwrap();
        let (of_tower, _) = joined(&here, &tower);
        roster.add("two", &of_tower, None, NOW).unwrap();
        let stolen = of_tower.machine();
        let by_mac = forgets(&Chip::of(&mac), stolen);
        if person_is_first {
            roster.forget(stolen).unwrap();
        }
        roster.hear(of_mac.machine(), &by_mac).unwrap();
        if !person_is_first {
            assert_eq!(roster.forget(stolen), Ok(Vec::new()));
        }
        drop(roster);
        let mut again = open(&folder, &chip).unwrap();
        let by_tower = forgets(&Chip::of(&tower), of_mac.machine());
        let refused = again.hear(stolen, &by_tower);
        assert_eq!(refused, Err(RosterError::Forgotten));
    }
}

#[test]
fn one_that_only_receives_has_nobody_to_tell() {
    let (here, mac) = (computer(Role::Receives), computer(Role::Controls));
    let (folder, chip, of_mac) = with_a_bridge(&here, &mac);
    let mut roster = open(&folder, &chip).unwrap();
    let from = of_mac.machine();
    let said = of_mac.transcript().unwrap();
    roster.met(from, &said, NOW).unwrap();
    let gone = MachineId::new([9; 32]);
    let (ours, _) = roster.hear(from, &forgets(&Chip::of(&mac), gone)).unwrap();
    assert!(ours.is_by(&here.card()), "it still answers");
    roster.body.forgotten.get_mut(&gone).unwrap().told.clear();
    assert!(roster.to_tell(from).is_empty() && roster.not_told().is_empty());
}

#[test]
fn the_mail_answers_first_about_those_it_knew() {
    let here = computer(Role::Controls);
    let (mac, tower) = (computer(Role::Controls), computer(Role::Controls));
    let (folder, chip, of_mac) = with_a_bridge(&here, &mac);
    let mut roster = open(&folder, &chip).unwrap();
    let (of_tower, _) = joined(&here, &tower);
    roster.add("two", &of_tower, None, NOW).unwrap();
    let (from, by) = (of_mac.machine(), Chip::of(&mac));
    for number in 0..20 {
        let stranger = MachineId::new([number; 32]);
        roster.hear(from, &forgets(&by, stranger)).unwrap();
    }
    let gone = of_tower.machine();
    roster.hear(from, &forgets(&by, gone)).unwrap();
    roster.forget(from).unwrap();
    let mail = roster.mail().remove(&from).unwrap().notices;
    assert_eq!([mail[0].gone, mail[1].gone], [from, gone]);
}

#[test]
fn a_computer_of_a_kind_we_did_not_know_gets_its_kind_later_and_keeps_its_name() {
    let (here, there) = (computer(Role::Controls), computer(Role::Controls));
    let (folder, chip, proof) = with_a_bridge(&here, &there);
    let machine = proof.machine();
    let called = |name: Option<&str>, system| Called {
        name: name.map(str::to_owned),
        system,
    };
    let mut list = open(&folder, &chip).unwrap();
    let unknown = called(Some("Torre"), System::Unknown);
    let format = || {
        let sealed = fs::read(folder.0.join(LIST)).unwrap();
        let sealed: Sealed = serde_json::from_slice(&sealed).unwrap();
        let body: Value = serde_json::from_str(&sealed.body).unwrap();
        let asks_for_an_update = is_newer_than(FIRST_FORMAT, &sealed.body);
        assert_eq!(asks_for_an_update, body.get("format").is_some());
        body.get("format").cloned()
    };
    assert_eq!(format(), None);
    assert_eq!(list.is_called(machine, unknown.clone()), Ok(true));
    assert_eq!(format(), Some(json!(FORMAT)));
    drop(list);
    let mut list = open(&folder, &chip).unwrap();
    assert_eq!(list.is_called(machine, unknown), Ok(false));
    let known = called(Some("Mac"), System::Linux);
    assert_eq!(list.is_called(machine, known), Ok(true));
    assert_eq!(format(), None);
    let other = called(Some("Mac"), System::Windows);
    assert_eq!(list.is_called(machine, other), Ok(false));
    drop(list);
    let list = open(&folder, &chip).unwrap();
    let listed = list.listed(NOW).next().unwrap();
    assert_eq!(listed.name.as_deref(), Some("Torre"));
    assert_eq!(listed.system, Some(System::Linux));
}

#[test]
fn the_first_name_a_computer_gives_stays_also_on_the_disk() {
    let (here, there) = (computer(Role::Controls), computer(Role::Controls));
    let (folder, chip, proof) = with_a_bridge(&here, &there);
    let machine = proof.machine();
    let called = |name: Option<&str>| Called {
        name: name.map(str::to_owned),
        system: System::Linux,
    };
    let mut list = open(&folder, &chip).unwrap();
    assert_eq!(list.is_called(machine, called(None)), Ok(true));
    assert_eq!(list.is_called(machine, called(None)), Ok(false));
    assert_eq!(list.is_called(machine, called(Some("Torre"))), Ok(true));
    assert_eq!(list.is_called(machine, called(Some("Mac"))), Ok(false));
    let stranger = MachineId::new([9; 32]);
    assert!(list.is_called(stranger, called(Some("Mac"))).is_err());
    drop(list);
    let mut list = open(&folder, &chip).unwrap();
    let listed = list.listed(NOW).next().unwrap();
    assert_eq!(listed.name.as_deref(), Some("Torre"));
    assert_eq!(listed.system, Some(System::Linux));
    let (again, _) = joined(&here, &there);
    list.add("another", &again, None, NOW).unwrap();
    let listed = list.listed(NOW).next().unwrap();
    assert_eq!(listed.name.as_deref(), Some("Torre"));
}

fn a_body_with_everything() -> Body {
    let key = |byte: u8| Key(vec![byte; 32]);
    let machine = |byte: u8| MachineId::new([byte; 32]);
    let card = |byte: u8, confirms: Option<KeptConfirm>| KeptCard {
        identity: machine(byte),
        orders: confirms.is_some().then(|| key(byte + 1)),
        confirms,
        role: KeptRole::Controls,
        salt: key(byte + 2),
    };
    let signed = crate::order::Base64Bytes([9; 64]);
    Body {
        format: Some(FORMAT),
        role: KeptRole::Receives,
        bridges: vec![Bridge {
            name: "a1".repeat(16),
            session: key(7),
            is_side_a: true,
            ours: card(10, Some(KeptConfirm::Enclave(key(11)))),
            theirs: card(20, Some(KeptConfirm::Hello(key(21)))),
            signed_here: key(30),
            signed_there: key(31),
            vouched: Some(KeptVouch {
                by: machine(40),
                signature: key(41),
            }),
            stands: Some(KeptStand {
                gone: machine(50),
                signature: Confirmation(vec![42; 70]),
            }),
            waiting_since: Some(NOW),
            called: Some(Called {
                name: Some("Servidor".to_owned()),
                system: System::Unknown,
            }),
        }],
        forgotten: BTreeMap::from([(
            machine(50),
            Gone {
                signed,
                told: BTreeMap::from([(machine(51), signed)]),
                card: Some(card(52, None)),
                taken_by: BTreeSet::from([machine(53)]),
                by_a_person: true,
            },
        )]),
        forgotten_by: BTreeMap::from([(machine(60), card(61, None))]),
        to_deliver: vec![ToDeliver {
            at: machine(70),
            stand: Stand {
                by: machine(71),
                gone: machine(50),
                signature: Confirmation(vec![43; 70]),
            },
        }],
        ordered_out_by: BTreeMap::from([(machine(60), machine(62))]),
    }
}

#[test]
fn the_list_of_every_earlier_bridge_still_reads_and_a_change_raises_the_number() {
    let number = frozen::still_reads("computers", &a_body_with_everything());
    assert_eq!(number, FORMAT, "an older Bridge would call it tampered");
    let words = [
        ("role", frozen::words::<KeptRole>()),
        ("confirm", frozen::words::<KeptConfirm>()),
        ("system", frozen::words::<System>()),
    ];
    assert_eq!(frozen::still_says("computers-words", &words), FORMAT);
}

#[derive(Serialize, Deserialize)]
struct OnDisk {
    role: KeptRole,
    identity: MachineId,
    orders: Option<Key>,
    confirms: Option<Key>,
    sealed: Sealed,
}

struct OnlyPublic(OnDisk);

impl Keys for OnlyPublic {
    fn asks(&self) -> Asks {
        Asks::TheTerminal
    }

    fn identity(&self) -> MachineId {
        self.0.identity
    }

    fn orders(&self) -> Result<Option<OrderKey>, CouldNotAsk> {
        Ok(self.0.orders.as_ref().and_then(read_point))
    }

    fn confirms(&self, _bridge: &str) -> Result<Option<ConfirmKey>, CouldNotAsk> {
        let key = self.0.confirms.as_ref().and_then(read_point);
        Ok(key.map(ConfirmKey::Enclave))
    }

    fn sign_list(&self, _text: &str) -> Option<Vec<u8>> {
        None
    }
}

fn read_point(key: &Key) -> Option<OrderKey> {
    OrderKey::new(key.0.as_slice().try_into().ok()?)
}

fn sealed_today(role: Role) -> Value {
    let (here, there) = (computer(role), Computer::new(Role::Controls));
    let (folder, _, _) = with_a_bridge(&here, &there);
    let (card, controls) = (here.card(), role == Role::Controls);
    let public = |key: &EcdsaKeyPair| controls.then(|| Key(point(key).bytes().to_vec()));
    let on_disk = OnDisk {
        role: role.into(),
        identity: card.identity,
        orders: public(&here.orders),
        confirms: public(&here.confirms),
        sealed: serde_json::from_slice(&fs::read(folder.0.join(LIST)).unwrap()).unwrap(),
    };
    serde_json::to_value(on_disk).unwrap()
}

#[test]
fn a_bridge_sealed_by_every_earlier_version_opens_and_keeps_its_computer() {
    for role in [Role::Controls, Role::Receives] {
        let name = match role {
            Role::Controls => "sealed-controls",
            Role::Receives => "sealed-receives",
        };
        if !frozen::kept(name).contains_key(&FORMAT) {
            frozen::freeze(name, FORMAT, &sealed_today(role));
        }
        for (number, old) in frozen::kept(name) {
            let old: OnDisk = serde_json::from_value(old).unwrap();
            let folder = Folder::new();
            fs::create_dir(&folder.0).unwrap();
            let bytes = serde_json::to_vec(&old.sealed).unwrap();
            fs::write(folder.0.join(LIST), bytes).unwrap();
            let roster = Roster::open(&folder.0, role, OnlyPublic(old));
            let roster = roster.unwrap_or_else(|why| panic!("{name} {number}: {why:?}"));
            assert_eq!(roster.peers().machines().count(), 1, "{name} {number}");
        }
    }
}

fn orders(at: &Computer, by: &Computer, bridge: &Proof, gone: MachineId) -> Stand {
    let standing = Standing {
        at: at.card().identity,
        by: by.card().identity,
        gone,
        bridge: bridge.transcript().unwrap(),
    };
    Stand {
        by: standing.by,
        gone,
        signature: Confirmation(by.sign(&standing.text())),
    }
}

fn lets_in(
    roster: &mut Roster<Chip>,
    name: &str,
    here: &Computer,
    by: &Computer,
) -> (Rc<Computer>, Proof) {
    let new = computer(Role::Controls);
    let (proof, _) = joined(here, &new);
    let vouch = vouch(by, &proof);
    roster.add(name, &proof, Some(vouch), NOW).unwrap();
    roster
        .met(proof.machine(), &proof.transcript().unwrap(), NOW)
        .unwrap();
    (new, proof)
}

#[test]
fn whoever_orders_a_forgetting_stays_with_those_it_let_in_and_the_others_leave() {
    let (server, mac) = (computer(Role::Receives), computer(Role::Controls));
    let (folder, chip, of_mac) = with_a_bridge(&server, &mac);
    let mut roster = open(&folder, &chip).unwrap();
    let (windows, of_windows) = lets_in(&mut roster, "windows", &server, &mac);
    let (_, of_tower) = lets_in(&mut roster, "tower", &server, &mac);
    let (_, of_laptop) = lets_in(&mut roster, "laptop", &server, &windows);
    let order = orders(&server, &windows, &of_windows, of_mac.machine());
    assert_eq!(roster.obey(&order).unwrap(), ["one", "tower"]);
    let counter = roster.counter();
    assert_eq!(roster.obey(&order), Ok(Vec::new()), "said twice");
    assert_eq!(roster.counter(), counter);
    drop(roster);
    let mut again = open(&folder, &chip).unwrap();
    let stay = BTreeSet::from([of_windows.machine(), of_laptop.machine()]);
    assert_eq!(again.controllers(), stay);
    assert!(
        !again.has_forgotten(of_tower.machine()),
        "it may be a good one"
    );
    let by_mac = forgets(&Chip::of(&mac), of_windows.machine());
    let refused = again.hear(of_mac.machine(), &by_mac);
    assert_eq!(refused, Err(RosterError::Forgotten));
    let by_windows = forgets(&Chip::of(&windows), of_mac.machine());
    let heard = again.hear(of_windows.machine(), &by_windows).unwrap();
    assert!(heard.1.is_empty());
    lets_in(&mut again, "new", &server, &windows);
    drop(again);
    assert_eq!(open(&folder, &chip).unwrap().machines().len(), 3);
}

#[test]
fn an_order_about_who_let_in_the_one_that_let_us_in_takes_both() {
    let (server, first) = (computer(Role::Receives), computer(Role::Controls));
    let (folder, chip, of_first) = with_a_bridge(&server, &first);
    let mut roster = open(&folder, &chip).unwrap();
    let (mac, of_mac) = lets_in(&mut roster, "mac", &server, &first);
    let (windows, of_windows) = lets_in(&mut roster, "windows", &server, &mac);
    let order = orders(&server, &windows, &of_windows, of_first.machine());
    assert_eq!(roster.obey(&order).unwrap(), ["one", "mac"]);
    assert!(!roster.has_forgotten(of_mac.machine()));
    drop(roster);
    let again = open(&folder, &chip).unwrap();
    assert_eq!(again.machines(), BTreeSet::from([of_windows.machine()]));
}

#[test]
fn an_order_for_elsewhere_or_another_bridge_or_by_another_key_changes_nothing() {
    let (server, mac) = (computer(Role::Receives), computer(Role::Controls));
    let (folder, chip, of_mac) = with_a_bridge(&server, &mac);
    let mut roster = open(&folder, &chip).unwrap();
    let (windows, of_windows) = lets_in(&mut roster, "windows", &server, &mac);
    let gone = of_mac.machine();
    let good = orders(&server, &windows, &of_windows, gone);
    let text = Standing {
        at: server.card().identity,
        by: good.by,
        gone,
        bridge: of_windows.transcript().unwrap(),
    }
    .text();
    let signed = |signature: Vec<u8>| Stand {
        signature: Confirmation(signature),
        ..good.clone()
    };
    let by_orders = windows.orders.sign(&SystemRandom::new(), text.as_bytes());
    let (elsewhere, _) = joined(&server, &windows);
    let other = computer(Role::Receives);
    let before = fs::read(folder.0.join(LIST)).unwrap();
    for bad in [
        orders(&other, &windows, &of_windows, gone),
        orders(&server, &windows, &elsewhere, gone),
        orders(&server, &windows, &of_windows, good.by),
        orders(&server, &windows, &of_windows, server.card().identity),
        signed(by_orders.unwrap().as_ref().to_vec()),
        signed(windows.identity.sign(text.as_bytes()).as_ref().to_vec()),
        signed(mac.sign(&text)),
        Stand {
            gone: other.card().identity,
            ..good.clone()
        },
    ] {
        assert_eq!(roster.obey(&bad), Err(RosterError::Tampered));
    }
    let stranger = computer(Role::Controls);
    let unknown = orders(&server, &stranger, &of_windows, gone);
    assert_eq!(roster.obey(&unknown), Err(RosterError::NotThere));
    assert_eq!(fs::read(folder.0.join(LIST)).unwrap(), before);
}

#[test]
fn a_notice_that_comes_first_takes_both_and_the_order_brings_nobody_back() {
    let (server, mac) = (computer(Role::Receives), computer(Role::Controls));
    let (folder, chip, of_mac) = with_a_bridge(&server, &mac);
    let mut roster = open(&folder, &chip).unwrap();
    let (windows, of_windows) = lets_in(&mut roster, "windows", &server, &mac);
    let (_, of_tower) = lets_in(&mut roster, "tower", &server, &windows);
    let order = orders(&server, &windows, &of_windows, of_mac.machine());
    let notice = forgets(&Chip::of(&windows), of_mac.machine());
    roster.hear(of_windows.machine(), &notice).unwrap();
    assert!(roster.machines().is_empty());
    assert_eq!(roster.obey(&order), Err(RosterError::NotThere));
    assert!(!roster.has_forgotten(of_tower.machine()));
}

#[test]
fn an_order_that_was_not_needed_only_forgets_and_writes_the_list_as_before() {
    let (server, windows) = (computer(Role::Receives), computer(Role::Controls));
    let (folder, chip, of_windows) = with_a_bridge(&server, &windows);
    let mut roster = open(&folder, &chip).unwrap();
    let (_, of_mac) = lets_in(&mut roster, "mac", &server, &windows);
    let order = orders(&server, &windows, &of_windows, of_mac.machine());
    assert_eq!(roster.obey(&order).unwrap(), ["mac"]);
    let list = fs::read_to_string(folder.0.join(LIST)).unwrap();
    assert!(
        !list.contains("stands") && !list.contains("format"),
        "{list}"
    );
}

#[test]
fn an_order_kept_in_the_list_is_checked_on_every_opening_even_on_the_first() {
    let (server, mac) = (computer(Role::Receives), computer(Role::Controls));
    let (folder, chip, of_mac) = with_a_bridge(&server, &mac);
    let mut roster = open(&folder, &chip).unwrap();
    let (windows, of_windows) = lets_in(&mut roster, "windows", &server, &mac);
    let order = orders(&server, &windows, &of_windows, of_mac.machine());
    roster.obey(&order).unwrap();
    drop(roster);
    let path = folder.0.join(LIST);
    let whole = fs::read(&path).unwrap();
    let mut spoiled = order.signature.0.clone();
    spoiled[9] ^= 1;
    let spoiled = json!(Confirmation(spoiled));
    let changes: [&dyn Fn(&mut Value); 5] = [
        &|body| body["bridges"][0]["stands"]["signature"] = spoiled.clone(),
        &|body| body["forgotten"] = json!({}),
        &|body| {
            let vouch = json!({"by": of_mac.machine(), "signature": order.signature});
            body["bridges"][0]["vouched"] = vouch;
        },
        &|body| {
            body.as_object_mut().unwrap().remove("format");
        },
        &|body| {
            body["bridges"][0].as_object_mut().unwrap().remove("stands");
        },
    ];
    for change in changes {
        resealed(&folder, &chip, change);
        assert_eq!(why(&folder, &chip), Some(RosterError::Tampered));
        fs::write(&path, &whole).unwrap();
    }
    let mut again = open(&folder, &chip).unwrap();
    again.forget(of_windows.machine()).unwrap();
    let list = fs::read_to_string(&path).unwrap();
    assert!(
        !list.contains("stands") && !list.contains("format"),
        "{list}"
    );
}

#[test]
fn those_let_in_by_the_one_that_goes_leave_too_when_the_one_that_orders_let_it_in() {
    let (server, windows) = (computer(Role::Receives), computer(Role::Controls));
    let (folder, chip, of_windows) = with_a_bridge(&server, &windows);
    let mut roster = open(&folder, &chip).unwrap();
    let (mac, of_mac) = lets_in(&mut roster, "mac", &server, &windows);
    lets_in(&mut roster, "tower", &server, &mac);
    let order = orders(&server, &windows, &of_windows, of_mac.machine());
    assert_eq!(roster.obey(&order).unwrap(), ["mac", "tower"]);
    drop(roster);
    let again = open(&folder, &chip).unwrap();
    assert_eq!(again.machines(), BTreeSet::from([of_windows.machine()]));
}

#[test]
fn only_the_branch_of_the_one_that_goes_leaves() {
    let (server, mac) = (computer(Role::Receives), computer(Role::Controls));
    let (folder, chip, of_mac) = with_a_bridge(&server, &mac);
    let mut roster = open(&folder, &chip).unwrap();
    let (windows, of_windows) = lets_in(&mut roster, "windows", &server, &mac);
    lets_in(&mut roster, "tower", &server, &mac);
    let (laptop, of_laptop) = lets_in(&mut roster, "laptop", &server, &windows);
    let (_, of_other) = lets_in(&mut roster, "other", &server, &laptop);
    let order = orders(&server, &windows, &of_windows, of_mac.machine());
    assert_eq!(roster.obey(&order).unwrap(), ["one", "tower"]);
    drop(roster);
    let stay = [&of_windows, &of_laptop, &of_other].map(Proof::machine);
    let again = open(&folder, &chip).unwrap();
    assert_eq!(again.controllers(), BTreeSet::from(stay));
}
