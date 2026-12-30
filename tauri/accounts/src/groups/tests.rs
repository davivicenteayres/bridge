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
        &[(MAC, WINDOWS), (MAC, LINUX)],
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
    assert_eq!(account.was_not_me(MAC, WINDOWS), Err(Refused::Forgotten));
    assert_eq!(account.was_not_me(MAC, LINUX), Err(Refused::Forgotten));
    assert_eq!(account.say_bridge(MAC, LINUX), Err(Refused::Forgotten));
    assert!(!account.may_cancel_a_deletion(MAC));
    assert_eq!(account.deletion_by(MAC), Ok(Deletion::AfterAWait));
    assert!(account.may_cancel_a_deletion(WINDOWS));
}

#[test]
fn a_stolen_oldest_that_forgets_first_cannot_take_them_out_and_is_still_forgotten() {
    let mut account = entered(&[MAC, WINDOWS], &[(MAC, WINDOWS)]);
    account.forget(MAC, WINDOWS).unwrap();
    assert_eq!(account.was_not_me(MAC, WINDOWS), Err(Refused::HadABridge));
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
        assert_eq!(account.deletion_by(LINUX), Ok(Deletion::Now));
        assert_eq!(account.deletion_by(THIEF), Ok(Deletion::AfterAWait));
    }
}

#[test]
fn a_stolen_oldest_cannot_take_out_one_it_only_reached_through_another() {
    let mut account = entered(&[MAC, WINDOWS, LINUX], &[(MAC, WINDOWS), (WINDOWS, LINUX)]);
    account.forget(MAC, WINDOWS).unwrap();
    assert_eq!(account.was_not_me(MAC, LINUX), Err(Refused::NotNewer));
}

#[test]
fn a_forgotten_one_stays_forgotten_when_it_enters_again() {
    let mut account = entered(&[MAC, WINDOWS], &[(MAC, WINDOWS)]);
    account.forget(MAC, WINDOWS).unwrap();
    account.enter(WINDOWS);
    assert!(account.is_forgotten(WINDOWS));
}
