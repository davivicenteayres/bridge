use super::*;

const MAC: Identity = [1; 32];
const WINDOWS: Identity = [2; 32];
const LINUX: Identity = [3; 32];
const THIEF: Identity = [8; 32];
const ACCOMPLICE: Identity = [9; 32];

fn entered(machines: &[Identity], bridges: &[(Identity, Identity)]) -> Account {
    let mut account = Account::default();
    for &machine in machines {
        account.enter(machine);
    }
    for &(one, other) in bridges {
        join(&mut account, one, other);
    }
    account
}

fn join(account: &mut Account, one: Identity, other: Identity) {
    account.say_bridge(one, other).unwrap();
    account.say_bridge(other, one).unwrap();
}

#[test]
fn a_bridge_needs_the_word_of_both() {
    let mut account = entered(&[MAC, THIEF], &[]);
    account.say_bridge(THIEF, MAC).unwrap();
    account.say_bridge(THIEF, MAC).unwrap();
    assert!(!account.has_bridge(MAC, THIEF));
    assert_eq!(account.forget(THIEF, MAC), Err(Refused::NeverHadABridge));
    assert_eq!(account.was_not_me(MAC, THIEF), Ok(()));
}

#[test]
fn two_of_the_thief_with_a_bridge_leave_and_take_out_nobody() {
    let mut account = entered(
        &[MAC, WINDOWS, THIEF, ACCOMPLICE],
        &[(MAC, WINDOWS), (THIEF, ACCOMPLICE)],
    );
    for ours in [MAC, WINDOWS] {
        assert_eq!(account.was_not_me(THIEF, ours), Err(Refused::NotNewer));
    }
    assert_eq!(account.was_not_me(WINDOWS, THIEF), Ok(()));
    assert_eq!(account.was_not_me(WINDOWS, ACCOMPLICE), Ok(()));
    assert!(account.has_bridge(MAC, WINDOWS));
}

#[test]
fn forgetting_the_oldest_does_not_make_the_group_young() {
    let mut account = entered(
        &[MAC, THIEF, WINDOWS, LINUX],
        &[(MAC, WINDOWS), (WINDOWS, LINUX)],
    );
    account.forget(WINDOWS, MAC).unwrap();
    for ours in [WINDOWS, LINUX] {
        assert_eq!(account.was_not_me(THIEF, ours), Err(Refused::NotNewer));
        assert_eq!(account.deletion_by(ours), Ok(Deletion::Now));
    }
    assert_eq!(account.deletion_by(THIEF), Ok(Deletion::AfterAWait));
    assert_eq!(account.was_not_me(LINUX, THIEF), Ok(()));
}

#[test]
fn undoing_a_bridge_does_not_make_either_side_young() {
    let mut account = entered(&[MAC, THIEF, WINDOWS], &[(MAC, WINDOWS)]);
    account.undo_bridge(MAC, WINDOWS);
    assert!(!account.has_bridge(MAC, WINDOWS));
    assert_eq!(account.was_not_me(THIEF, WINDOWS), Err(Refused::NotNewer));
    assert_eq!(account.was_not_me(WINDOWS, THIEF), Ok(()));
}

#[test]
fn a_stolen_oldest_that_was_forgotten_takes_out_and_cancels_nothing() {
    let mut account = entered(&[MAC, WINDOWS, LINUX], &[(MAC, WINDOWS)]);
    account.forget(WINDOWS, MAC).unwrap();
    assert_eq!(account.was_not_me(MAC, WINDOWS), Err(Refused::NoPower));
    assert_eq!(account.was_not_me(MAC, LINUX), Err(Refused::NoPower));
    assert_eq!(account.say_bridge(MAC, LINUX), Err(Refused::Forgotten));
    assert!(!account.may_cancel_a_deletion(MAC));
    assert_eq!(account.deletion_by(MAC), Ok(Deletion::AfterAWait));
    assert!(account.may_cancel_a_deletion(WINDOWS));
}

#[test]
fn a_stolen_oldest_that_forgets_first_cannot_take_them_out_and_is_still_forgotten() {
    let mut account = entered(&[MAC, WINDOWS], &[(MAC, WINDOWS)]);
    account.forget(MAC, WINDOWS).unwrap();
    assert_eq!(account.was_not_me(MAC, WINDOWS), Err(Refused::Forgotten));
    assert_eq!(account.forget(WINDOWS, MAC), Ok(()));
    assert!(account.is_forgotten(MAC));
}

#[test]
fn forgetting_each_other_ends_the_same_in_both_orders() {
    for (first, second) in [(MAC, WINDOWS), (WINDOWS, MAC)] {
        let mut account = entered(&[MAC, WINDOWS], &[(MAC, WINDOWS)]);
        account.forget(first, second).unwrap();
        account.forget(second, first).unwrap();
        for machine in [MAC, WINDOWS] {
            assert_eq!(account.deletion_by(machine), Ok(Deletion::AfterAWait));
            assert!(!account.may_cancel_a_deletion(machine));
        }
        account.enter(LINUX);
        account.enter(THIEF);
        assert!(account.has_no_owner());
        has_no_power(&mut account, LINUX, THIEF);
        has_no_power(&mut account, THIEF, LINUX);
        join(&mut account, LINUX, THIEF);
        assert!(account.has_bridge(LINUX, THIEF));
    }
}

#[test]
fn one_reached_only_through_the_forgotten_is_loose_until_a_new_bridge() {
    let mut account = entered(&[MAC, WINDOWS, LINUX], &[(MAC, WINDOWS), (WINDOWS, LINUX)]);
    account.forget(MAC, WINDOWS).unwrap();
    has_no_power(&mut account, LINUX, MAC);
    join(&mut account, MAC, LINUX);
    assert_eq!(account.deletion_by(LINUX), Ok(Deletion::Now));
    assert_eq!(account.was_not_me(MAC, LINUX), Err(Refused::SameGroup));

    let mut account = entered(&[MAC, WINDOWS, LINUX], &[(MAC, WINDOWS), (WINDOWS, LINUX)]);
    account.forget(MAC, WINDOWS).unwrap();
    assert_eq!(account.was_not_me(MAC, LINUX), Ok(()));
}

fn has_no_power(account: &mut Account, machine: Identity, over: Identity) {
    assert_eq!(account.was_not_me(machine, over), Err(Refused::NoPower));
    assert_eq!(account.deletion_by(machine), Ok(Deletion::AfterAWait));
    assert!(!account.may_cancel_a_deletion(machine));
}

#[test]
fn an_accomplice_cannot_take_out_the_one_a_stolen_computer_forgot() {
    let mut account = entered(&[MAC, WINDOWS, ACCOMPLICE], &[(MAC, WINDOWS)]);
    account.forget(MAC, WINDOWS).unwrap();
    assert_eq!(
        account.was_not_me(ACCOMPLICE, WINDOWS),
        Err(Refused::Forgotten)
    );
    assert_eq!(account.forget(WINDOWS, MAC), Ok(()));
}

#[test]
fn an_accomplice_never_gets_the_age_of_the_person() {
    for undoes_first in [false, true] {
        let bridges = [(MAC, WINDOWS), (WINDOWS, ACCOMPLICE)];
        let mut account = entered(&[MAC, WINDOWS, ACCOMPLICE], &bridges);
        if undoes_first {
            account.undo_bridge(ACCOMPLICE, WINDOWS);
        }
        account.forget(MAC, WINDOWS).unwrap();
        has_no_power(&mut account, ACCOMPLICE, MAC);
        assert_eq!(account.deletion_by(MAC), Ok(Deletion::Now));
        let mut mutual = account.clone();
        assert_eq!(account.was_not_me(MAC, ACCOMPLICE), Ok(()));

        mutual.forget(WINDOWS, MAC).unwrap();
        mutual.enter(LINUX);
        has_no_power(&mut mutual, ACCOMPLICE, LINUX);
        has_no_power(&mut mutual, LINUX, ACCOMPLICE);
    }
}

#[test]
fn a_forgotten_one_that_forgets_back_leaves_no_age_to_anybody() {
    let mut account = entered(&[MAC, WINDOWS, LINUX], &[(MAC, WINDOWS), (MAC, LINUX)]);
    account.forget(MAC, WINDOWS).unwrap();
    account.forget(WINDOWS, MAC).unwrap();
    has_no_power(&mut account, LINUX, MAC);
    assert!(account.may_join(LINUX) && !account.may_join(WINDOWS));
}

#[test]
fn a_forgotten_one_stays_forgotten_when_it_enters_again() {
    let mut account = entered(&[MAC, WINDOWS], &[(MAC, WINDOWS)]);
    account.forget(MAC, WINDOWS).unwrap();
    account.enter(WINDOWS);
    assert!(account.is_forgotten(WINDOWS));
}

#[test]
fn the_part_that_entered_first_keeps_the_power_whoever_forgets() {
    let bridges = [(MAC, WINDOWS), (WINDOWS, ACCOMPLICE)];
    let mut account = entered(&[MAC, WINDOWS, ACCOMPLICE], &bridges);
    account.forget(ACCOMPLICE, WINDOWS).unwrap();
    has_no_power(&mut account, ACCOMPLICE, MAC);
    assert_eq!(account.deletion_by(MAC), Ok(Deletion::Now));
}

#[test]
fn an_accomplice_that_inherits_from_the_stolen_one_loses_it_when_the_person_forgets() {
    let bridges = [(MAC, WINDOWS), (WINDOWS, ACCOMPLICE)];
    let mut account = entered(&[MAC, WINDOWS, ACCOMPLICE], &bridges);
    account.forget(WINDOWS, MAC).unwrap();
    account.forget(ACCOMPLICE, WINDOWS).unwrap();
    account.forget(MAC, WINDOWS).unwrap();
    account.enter(LINUX);
    has_no_power(&mut account, ACCOMPLICE, LINUX);
    assert_eq!(account.deletion_by(LINUX), Ok(Deletion::AfterAWait));
}

#[test]
fn a_forgotten_one_forgets_only_who_forgot_it() {
    let mut account = entered(&[MAC, WINDOWS, LINUX], &[(MAC, WINDOWS), (WINDOWS, LINUX)]);
    account.forget(MAC, WINDOWS).unwrap();
    assert_eq!(account.forget(WINDOWS, LINUX), Err(Refused::Forgotten));
    assert!(!account.has_no_owner() && account.may_join(LINUX));
    assert_eq!(account.forget(WINDOWS, MAC), Ok(()));
    assert!(account.has_no_owner());
}

#[test]
fn two_of_the_thief_that_forget_each_other_do_not_take_the_owner_away() {
    let mut account = entered(&[MAC, THIEF, ACCOMPLICE], &[(THIEF, ACCOMPLICE)]);
    account.forget(THIEF, ACCOMPLICE).unwrap();
    account.forget(ACCOMPLICE, THIEF).unwrap();
    assert!(!account.has_no_owner());
    assert_eq!(account.deletion_by(MAC), Ok(Deletion::Now));
}

#[test]
fn a_loose_one_takes_the_age_of_the_one_that_gives_it_power() {
    let bridges = [(MAC, WINDOWS), (WINDOWS, ACCOMPLICE)];
    let mut account = entered(&[MAC, WINDOWS, ACCOMPLICE], &bridges);
    account.forget(MAC, WINDOWS).unwrap();
    account.enter(LINUX);
    account.enter(THIEF);
    join(&mut account, ACCOMPLICE, THIEF);
    assert_eq!(
        account.was_not_me(ACCOMPLICE, LINUX),
        Err(Refused::NotNewer)
    );
    assert_eq!(account.was_not_me(LINUX, ACCOMPLICE), Ok(()));
}

#[test]
fn an_old_computer_sold_and_forgotten_leaves_the_account_with_its_owner() {
    let mut account = entered(&[MAC, WINDOWS, THIEF], &[(MAC, WINDOWS)]);
    account.forget(WINDOWS, MAC).unwrap();
    assert!(!account.has_no_owner());
    assert_eq!(account.deletion_by(WINDOWS), Ok(Deletion::Now));
    assert!(account.may_cancel_a_deletion(WINDOWS));
    assert_eq!(account.was_not_me(WINDOWS, THIEF), Ok(()));
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 33).unwrap() % sides
    }

    fn one_of(&mut self, all: &[Identity]) -> Identity {
        all[self.roll(all.len())]
    }
}

fn play(rounds: usize) {
    const NEW: Identity = [4; 32];
    let ours = [MAC, LINUX, NEW];
    let forgettable = [MAC, LINUX, NEW, WINDOWS];
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let (mut noticed, mut ownerless) = (0, 0);
    for round in 0..rounds {
        let mut account = entered(&[MAC, WINDOWS], &[(MAC, WINDOWS)]);
        let mut thieves = vec![WINDOWS, THIEF, ACCOMPLICE];
        let mut is_noticed = false;
        for step in 0..40 {
            if dice.roll(3) == 0 {
                let (by, to) = (dice.one_of(&ours), dice.one_of(&forgettable));
                match dice.roll(4) {
                    0 => account.enter(by),
                    1 if !is_noticed || to != WINDOWS => {
                        let _ = account.say_bridge(by, to);
                        let _ = account.say_bridge(to, by);
                    }
                    2 => is_noticed |= account.forget(MAC, WINDOWS).is_ok(),
                    _ => {
                        let _ = account.forget(by, to);
                    }
                }
            } else {
                let everyone = [&ours[..], &thieves].concat();
                let (by, to) = (dice.one_of(&thieves), dice.one_of(&everyone));
                let _ = match dice.roll(6) {
                    0 => {
                        let fresh = [u8::try_from(10 + step).unwrap(); 32];
                        let enters = if dice.roll(2) == 0 { by } else { fresh };
                        if !thieves.contains(&enters) {
                            thieves.push(enters);
                        }
                        account.enter(enters);
                        Ok(())
                    }
                    1 | 2 => account.say_bridge(by, to),
                    3 => {
                        account.undo_bridge(by, to);
                        Ok(())
                    }
                    4 => account.forget(by, to),
                    _ => account.was_not_me(by, to),
                };
            }
            if dice.roll(8) == 0 {
                let written = serde_json::to_vec(&account).unwrap();
                let read: Account = serde_json::from_slice(&written).unwrap();
                assert!(read == account, "{round} {step}");
                account = read;
            }
            assert!(account.has(MAC), "{round} {step}");
            if !is_noticed {
                continue;
            }
            for &thief in &thieves {
                let deletion = account.deletion_by(thief);
                assert_ne!(deletion, Ok(Deletion::Now), "{round} {step} {thief:?}");
                assert!(!account.may_cancel_a_deletion(thief), "{round} {step}");
            }
        }
        noticed += usize::from(is_noticed);
        ownerless += usize::from(account.has_no_owner());
    }
    assert!(noticed > rounds / 10 && ownerless > rounds / 100);
    assert!(ownerless < rounds);
}

#[test]
fn no_sequence_gives_the_thief_the_account_after_the_stolen_one_is_forgotten() {
    play(8_000);
}

#[test]
#[ignore = "a million, by hand, whenever a rule of the groups changes"]
fn a_million_sequences_give_the_thief_nothing() {
    play(1_000_000);
}
