use super::*;
use crate::groups::Refused as NotDone;

const ACCOUNT: AccountId = [100; 32];
const OTHER: AccountId = [101; 32];
const MAC: Identity = [1; 32];
const WINDOWS: Identity = [2; 32];
const DAY: u64 = 24 * 60 * 60;

fn joined() -> Book {
    let mut book = Book::default();
    book.enter(ACCOUNT, MAC, 0).unwrap();
    book.enter(ACCOUNT, WINDOWS, 0).unwrap();
    for (by, with) in [(MAC, WINDOWS), (WINDOWS, MAC)] {
        let said = book.change(by, |account| account.say_bridge(by, with));
        assert_eq!(said, Some(Ok(())));
    }
    book
}

#[test]
fn leaving_and_coming_back_cleans_nothing() {
    let mut book = joined();
    let forgets = book.change(MAC, |account| account.forget(MAC, WINDOWS));
    assert_eq!(forgets, Some(Ok(())));
    book.leave(WINDOWS);
    assert!(!book.is_in(WINDOWS));
    assert_eq!(book.change(WINDOWS, |_| ()), None);
    book.enter(ACCOUNT, WINDOWS, DAY).unwrap();
    assert!(book.is_in(WINDOWS));
    assert!(book.account_of(WINDOWS).unwrap().is_forgotten(WINDOWS));
}

#[test]
fn an_identity_is_of_one_account_even_after_leaving_it() {
    let mut book = joined();
    book.leave(WINDOWS);
    let elsewhere = book.enter(OTHER, WINDOWS, DAY);
    assert_eq!(elsewhere, Err(Refused::InAnotherAccount));
    book.delete(ACCOUNT);
    assert_eq!(book.enter(OTHER, WINDOWS, DAY), Ok(()));
}

#[test]
fn one_taken_out_is_in_no_account() {
    let mut book = Book::default();
    book.enter(ACCOUNT, MAC, 0).unwrap();
    book.enter(ACCOUNT, WINDOWS, 0).unwrap();
    let refused = book.change(WINDOWS, |account| account.was_not_me(WINDOWS, MAC));
    assert_eq!(refused, Some(Err(NotDone::NotNewer)));
    let taken = book.change(MAC, |account| account.was_not_me(MAC, WINDOWS));
    assert_eq!(taken, Some(Ok(())));
    assert!(!book.is_in(WINDOWS) && book.is_in(MAC));
}

#[test]
fn an_account_has_a_ceiling_by_day_and_in_all() {
    let mut book = Book::default();
    let mut entered = 0u8;
    for day in 0..5 {
        for _ in 0..ENTRIES_A_DAY {
            entered += 1;
            assert_eq!(book.enter(ACCOUNT, [entered; 32], day * DAY), Ok(()));
        }
        let one_more = book.enter(ACCOUNT, [250; 32], day * DAY);
        assert!(one_more.is_err());
    }
    let full = book.enter(ACCOUNT, [250; 32], 9 * DAY);
    assert_eq!(full, Err(Refused::TooManyMachines));
    assert_eq!(book.enter(ACCOUNT, [1; 32], 9 * DAY), Ok(()), "already in");
    assert_eq!(book.enter(OTHER, [250; 32], 9 * DAY), Ok(()));
}
