use super::*;
use crate::book::tests::Folder;
use crate::book::{AccountId, System, Way};

const ACCOUNT: AccountId = [100; 32];
const MAC: Identity = [1; 32];
const WINDOWS: Identity = [2; 32];
const LINUX: Identity = [3; 32];

fn joined(folder: &Folder) -> Book {
    let mut book = folder.book();
    for machine in [MAC, WINDOWS, LINUX] {
        let entered = book.enter(ACCOUNT, machine, Way::Browser, System::Mac, 0);
        entered.unwrap();
    }
    for (by, with) in [(MAC, WINDOWS), (WINDOWS, MAC), (LINUX, MAC)] {
        let said = book.change(by, 0, |account| account.say_bridge(by, with));
        said.unwrap().unwrap();
    }
    book
}

fn letter_to(letters: &mut Letters, book: &Book, to: Identity, now: Instant) -> Option<Vec<u8>> {
    letters.with(book, to, now).unwrap().pop()?.letter
}

#[test]
fn a_letter_goes_only_where_both_said_there_is_a_bridge() {
    let (folder, now) = (Folder::new(), Instant::now());
    let (book, mut letters) = (joined(&folder), Letters::default());
    letters.put(&book, MAC, WINDOWS, vec![1], now).unwrap();
    letters.put(&book, MAC, WINDOWS, vec![2], now).unwrap();
    assert_eq!(letter_to(&mut letters, &book, WINDOWS, now), Some(vec![2]));
    for (from, to) in [(LINUX, MAC), (MAC, LINUX), (WINDOWS, LINUX), (MAC, [9; 32])] {
        let refused = letters.put(&book, from, to, vec![3], now);
        assert_eq!(refused, Err(Refused::NoBridge));
    }
    assert!(letters.with(&book, LINUX, now).unwrap().is_empty());
    let long = vec![0; LONGEST_LETTER + 1];
    assert_eq!(
        letters.put(&book, MAC, WINDOWS, long, now),
        Err(Refused::TooLong)
    );
}

#[test]
fn forgetting_or_leaving_deletes_what_was_kept() {
    let (folder, now) = (Folder::new(), Instant::now());
    let (mut book, mut letters) = (joined(&folder), Letters::default());
    letters.keep_key(&book, WINDOWS, vec![7], now).unwrap();
    letters.put(&book, MAC, WINDOWS, vec![1], now).unwrap();
    let forgets = book.change(MAC, 0, |account| account.forget(MAC, WINDOWS));
    forgets.unwrap().unwrap();
    assert!(letters.with(&book, MAC, now).unwrap().is_empty());
    assert!(letters.with(&book, WINDOWS, now).unwrap().is_empty());
    let put = letters.put(&book, WINDOWS, MAC, vec![1], now);
    assert_eq!(put, Err(Refused::NoBridge));
    letters.forget_the_cut(&book);
    assert!(letters.keys.is_empty() && letters.letters.is_empty());
}

#[test]
fn a_letter_lasts_a_day() {
    let (folder, now) = (Folder::new(), Instant::now());
    let (book, mut letters) = (joined(&folder), Letters::default());
    letters.keep_key(&book, MAC, vec![7], now).unwrap();
    letters.put(&book, MAC, WINDOWS, vec![1], now).unwrap();
    let late = now + LETTER_LIFE;
    assert_eq!(letter_to(&mut letters, &book, WINDOWS, late), None);
    assert!(letters.keys.is_empty() && letters.letters.is_empty());
}
