use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::groups::Refused as NotDone;
use crate::login::Profile;
use crate::shelf::Word as _;

const ACCOUNT: AccountId = [100; 32];
const OTHER: AccountId = [101; 32];
const MAC: Identity = [1; 32];
const WINDOWS: Identity = [2; 32];
const DAY: u64 = 24 * 60 * 60;

fn key() -> AccountKey {
    AccountKey::new(&[42; 32])
}

pub struct Folder(PathBuf);

impl Folder {
    pub(crate) fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("kb-accounts-{}-{number}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }

    pub fn book(&self) -> Book {
        Book::open(&self.0, key()).unwrap()
    }

    fn file(&self) -> PathBuf {
        self.0.join(format!("{}.json", "64".repeat(32)))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn joined(folder: &Folder) -> Book {
    let mut book = folder.book();
    book.enter(ACCOUNT, MAC, Way::Browser, System::Mac, 0)
        .unwrap();
    book.enter(ACCOUNT, WINDOWS, Way::Browser, System::Mac, 0)
        .unwrap();
    for (by, with) in [(MAC, WINDOWS), (WINDOWS, MAC)] {
        let said = book.change(by, 0, |account| account.say_bridge(by, with));
        assert_eq!(said, Ok(Ok(())));
    }
    book
}

fn until(book: &mut Book, now: u64) -> Result<usize, Refused> {
    for hour in (0..now / 3600).rev() {
        book.delete_the_due(now - hour * 3600 - 1).unwrap_or(0);
    }
    book.delete_the_due(now)
}

#[test]
fn everything_is_the_same_after_it_opens_again() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    for (by, gone) in [(MAC, WINDOWS), (WINDOWS, MAC)] {
        let forgets = book.change(by, 0, |account| account.forget(by, gone));
        assert_eq!(forgets, Ok(Ok(())));
    }
    book.leave(WINDOWS, 0).unwrap();
    let before = book.account_of(MAC).unwrap().clone();
    drop(book);
    let book = folder.book();
    assert!(*book.account_of(MAC).unwrap() == before);
    assert!(before.has_no_owner() && before.is_forgotten(WINDOWS));
    assert!(book.is_in(MAC) && !book.is_in(WINDOWS));
}

#[test]
fn what_was_not_written_did_not_happen() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    fs::create_dir(folder.0.join("next")).unwrap();
    let forgets = book.change(MAC, 0, |account| account.forget(MAC, WINDOWS));
    assert_eq!(forgets, Err(Refused::Disk));
    assert!(!book.account_of(MAC).unwrap().is_forgotten(WINDOWS));
    assert_eq!(
        book.enter(OTHER, [3; 32], Way::Browser, System::Mac, 0),
        Err(Refused::Disk)
    );
    assert!(!book.is_in([3; 32]));
}

#[test]
fn an_unreadable_account_stays_shut_and_the_others_open() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    book.enter(OTHER, [3; 32], Way::Browser, System::Mac, 0)
        .unwrap();
    drop(book);
    fs::write(folder.file(), "{").unwrap();
    let mut book = folder.book();
    assert_eq!(book.unreadable(), 1);
    assert_eq!(
        book.enter(ACCOUNT, MAC, Way::Browser, System::Mac, 0),
        Err(Refused::Unreadable)
    );
    assert!(book.is_in([3; 32]));
    assert_eq!(fs::read_to_string(folder.file()).unwrap(), "{");
}

#[test]
fn two_servers_never_write_in_the_same_folder() {
    let folder = Folder::new();
    let book = folder.book();
    assert!(Book::open(&folder.0, key()).is_err());
    drop(book);
    assert!(Book::open(&folder.0, key()).is_ok());
}

#[cfg(unix)]
#[test]
fn nobody_else_reads_the_accounts() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new();
    let _book = joined(&folder);
    let mode = |path: PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        (mode(folder.0.clone()), mode(folder.file())),
        (0o700, 0o600)
    );
}

#[test]
fn leaving_and_coming_back_cleans_nothing() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    let forgets = book.change(MAC, 0, |account| account.forget(MAC, WINDOWS));
    assert_eq!(forgets, Ok(Ok(())));
    book.leave(WINDOWS, 0).unwrap();
    let acts = book.change(WINDOWS, 0, |account| account.forget(WINDOWS, MAC));
    assert_eq!(acts, Err(Refused::NotThere));
    book.enter(ACCOUNT, WINDOWS, Way::Browser, System::Mac, DAY)
        .unwrap();
    assert!(book.is_in(WINDOWS));
    assert!(book.account_of(WINDOWS).unwrap().is_forgotten(WINDOWS));
}

#[test]
fn an_identity_is_of_one_account_even_after_leaving_it() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    book.leave(WINDOWS, 0).unwrap();
    let elsewhere = book.enter(OTHER, WINDOWS, Way::Browser, System::Mac, DAY);
    assert_eq!(elsewhere, Err(Refused::InAnotherAccount));
    book.delete(ACCOUNT, 0).unwrap();
    assert!(!folder.file().exists());
    assert_eq!(
        book.enter(OTHER, WINDOWS, Way::Browser, System::Mac, DAY),
        Ok(())
    );
}

#[test]
fn one_taken_out_is_in_no_account() {
    let folder = Folder::new();
    let mut book = folder.book();
    book.enter(ACCOUNT, MAC, Way::Browser, System::Mac, 0)
        .unwrap();
    book.enter(ACCOUNT, WINDOWS, Way::Browser, System::Mac, 0)
        .unwrap();
    let refused = book.change(WINDOWS, 0, |account| account.was_not_me(WINDOWS, MAC));
    assert_eq!(refused, Ok(Err(NotDone::NotNewer)));
    let taken = book.change(MAC, 0, |account| account.was_not_me(MAC, WINDOWS));
    assert_eq!(taken, Ok(Ok(())));
    assert!(!book.is_in(WINDOWS) && book.is_in(MAC));
}

#[test]
fn an_account_has_a_ceiling_by_day_and_in_all() {
    let folder = Folder::new();
    let mut book = folder.book();
    let mut entered = 0u8;
    for day in 0..5 {
        for _ in 0..ENTRIES_A_DAY {
            entered += 1;
            assert_eq!(
                book.enter(ACCOUNT, [entered; 32], Way::Browser, System::Mac, day * DAY),
                Ok(())
            );
        }
        assert!(
            book.enter(ACCOUNT, [250; 32], Way::Browser, System::Mac, day * DAY)
                .is_err()
        );
    }
    let full = book.enter(ACCOUNT, [250; 32], Way::Browser, System::Mac, 9 * DAY);
    assert_eq!(full, Err(Refused::TooManyMachines));
    assert_eq!(
        book.enter(ACCOUNT, [1; 32], Way::Browser, System::Mac, 9 * DAY),
        Ok(()),
        "already in"
    );
    assert_eq!(
        book.enter(OTHER, [250; 32], Way::Browser, System::Mac, 9 * DAY),
        Ok(())
    );
}

#[test]
fn after_a_failure_the_disk_says_what_happened() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    book.shelf.cannot_sync.set(true);
    let forgets = book.change(MAC, 0, |account| account.forget(MAC, WINDOWS));
    assert_eq!(forgets, Err(Refused::Disk));
    assert!(
        !book.is_in(MAC),
        "nobody acts on an account nobody is sure of"
    );
    let again = book.change(MAC, 0, |account| account.say_bridge(MAC, WINDOWS));
    assert_eq!(again, Err(Refused::Disk));
    book.shelf.cannot_sync.set(false);
    let refused = book.change(MAC, 0, |account| account.say_bridge(MAC, WINDOWS));
    assert_eq!(refused, Ok(Err(NotDone::Forgotten)), "it had been written");
}

#[test]
fn a_deleted_account_is_not_born_again_after_a_failure() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    book.shelf.cannot_sync.set(true);
    assert_eq!(book.delete(ACCOUNT, 0), Err(Refused::Disk));
    assert!(book.is_in(MAC), "what cannot be told is not deleted");
    book.shelf.cannot_sync.set(false);
    book.end([MAC, WINDOWS], 0).unwrap();
    book.shelf.cannot_sync.set(true);
    assert_eq!(book.delete(ACCOUNT, 0), Err(Refused::Disk));
    book.shelf.cannot_sync.set(false);
    let acts = book.change(MAC, 0, |account| account.say_bridge(MAC, WINDOWS));
    assert_eq!(acts, Err(Refused::NotThere));
    assert!(!folder.file().exists());
}

#[test]
fn with_another_key_it_does_not_open() {
    let folder = Folder::new();
    drop(joined(&folder));
    let other = || AccountKey::new(&[43; 32]);
    assert!(Book::open(&folder.0, other()).is_err());
    fs::remove_file(folder.0.join("key-mark")).unwrap();
    assert!(Book::open(&folder.0, other()).is_err());
    assert!(
        Book::open(&folder.0, key()).is_err(),
        "nor without the mark"
    );
}

#[test]
fn an_identity_in_two_accounts_shuts_both() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    book.enter(OTHER, [3; 32], Way::Browser, System::Mac, 0)
        .unwrap();
    book.enter([102; 32], [4; 32], Way::Browser, System::Mac, 0)
        .unwrap();
    drop(book);
    let other = folder.0.join(format!("{}.json", "65".repeat(32)));
    fs::copy(folder.file(), other).unwrap();
    let mut book = folder.book();
    assert_eq!(book.unreadable(), 2);
    for account in [ACCOUNT, OTHER] {
        assert_eq!(
            book.enter(account, MAC, Way::Browser, System::Mac, 0),
            Err(Refused::Unreadable)
        );
    }
    assert!(book.is_in([4; 32]) && !book.is_in(MAC));
}

#[test]
fn the_same_number_in_two_places_is_two_accounts() {
    let login = |provider, number: &str| Login {
        provider,
        number: number.to_owned(),
        profile: Profile::default(),
    };
    let ids = [
        login(Provider::GitHub, "123"),
        login(Provider::Google, "123"),
        login(Provider::GitHub, "124"),
    ]
    .map(|login| key().id_of(&login));
    assert_eq!(BTreeSet::from(ids).len(), 3);
    assert_eq!(ids[0], key().id_of(&login(Provider::GitHub, "123")));
}

#[test]
fn an_account_the_disk_did_not_delete_is_not_said_to_be_gone() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    fs::remove_file(folder.file()).unwrap();
    fs::create_dir(folder.file()).unwrap();
    assert_eq!(book.delete(ACCOUNT, 0), Err(Refused::Disk));
    assert_eq!(
        book.enter(ACCOUNT, MAC, Way::Browser, System::Mac, 0),
        Err(Refused::Unreadable)
    );
}

#[test]
fn one_that_entered_by_code_only_receives_until_it_enters_by_the_browser() {
    let folder = Folder::new();
    let mut book = folder.book();
    book.enter(ACCOUNT, MAC, Way::Browser, System::Mac, 0)
        .unwrap();
    book.enter(ACCOUNT, WINDOWS, Way::Code, System::Mac, 0)
        .unwrap();
    assert_eq!(book.may_join_as(MAC, Role::Controls), Ok(()));
    book.leave(WINDOWS, 0).unwrap();
    assert_eq!(
        book.may_join_as(WINDOWS, Role::Receives),
        Err(Refused::NotThere)
    );
    book.enter(ACCOUNT, WINDOWS, Way::Code, System::Mac, 1)
        .unwrap();
    drop(book);
    let mut book = folder.book();
    assert_eq!(book.may_join_as(WINDOWS, Role::Receives), Ok(()));
    let controls = book.may_join_as(WINDOWS, Role::Controls);
    assert_eq!(controls, Err(Refused::OnlyReceives));
    book.enter(ACCOUNT, WINDOWS, Way::Browser, System::Mac, 2)
        .unwrap();
    assert_eq!(book.may_join_as(WINDOWS, Role::Controls), Ok(()));
    book.enter(ACCOUNT, WINDOWS, Way::Code, System::Mac, 3)
        .unwrap();
    assert_eq!(book.may_join_as(WINDOWS, Role::Controls), Ok(()));
}

#[test]
fn a_forgotten_one_joins_nobody() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    let forgets = book.change(MAC, 0, |account| account.forget(MAC, WINDOWS));
    assert_eq!(forgets, Ok(Ok(())));
    assert_eq!(
        book.may_join_as(WINDOWS, Role::Receives),
        Err(Refused::NotThere)
    );
}

#[test]
fn one_left_unsure_in_an_account_does_not_enter_another() {
    let folder = Folder::new();
    let mut book = folder.book();
    book.shelf.cannot_sync.set(true);
    let failed = book.enter(ACCOUNT, MAC, Way::Browser, System::Mac, 0);
    assert_eq!(failed, Err(Refused::Disk));
    let elsewhere = book.enter(OTHER, WINDOWS, Way::Browser, System::Mac, 0);
    assert_eq!(
        elsewhere,
        Err(Refused::Disk),
        "nothing changes until it is sure"
    );
    book.shelf.cannot_sync.set(false);
    let elsewhere = book.enter(OTHER, MAC, Way::Browser, System::Mac, 0);
    assert_eq!(elsewhere, Err(Refused::InAnotherAccount));
    assert_eq!(
        book.enter(ACCOUNT, WINDOWS, Way::Browser, System::Mac, 0),
        Ok(())
    );
    drop(book);
    assert_eq!(folder.book().unreadable(), 0);
}

#[test]
fn accounts_written_by_the_first_version_still_open() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    book.enter(ACCOUNT, [3; 32], Way::Code, System::Mac, 0)
        .unwrap();
    let forgets = book.change(MAC, 0, |account| account.forget(MAC, WINDOWS));
    assert_eq!(forgets, Ok(Ok(())));
    book.leave([3; 32], 0).unwrap();
    book.leave_a_notice(MAC, WINDOWS, vec![1, 2], 0).unwrap();
    book.ask_to_delete(MAC, ACCOUNT, Way::Code, 0).unwrap();
    let today = fs::read_to_string(folder.file()).unwrap();
    let first = include_str!("first-version.json").trim_end();
    assert_eq!(today, first, "a new shape needs a new version");
    let before = book.account_of(MAC).unwrap().clone();
    drop(book);
    fs::write(folder.file(), first).unwrap();
    let book = folder.book();
    assert_eq!(book.unreadable(), 0);
    assert!(*book.account_of(MAC).unwrap() == before);
    assert_eq!(book.notices_for(WINDOWS), [(MAC, vec![1, 2])]);
    assert_eq!(book.deletion(MAC).unwrap().asked_by, 1);
    assert!(book.entered_by_code([3; 32]) && !book.is_in([3; 32]));
}

#[test]
fn an_account_of_a_newer_version_stays_shut_and_untouched() {
    let folder = Folder::new();
    drop(joined(&folder));
    let written = fs::read_to_string(folder.file()).unwrap();
    let newer = written.replace("\"version\":1", "\"version\":2");
    assert_ne!(newer, written);
    fs::write(folder.file(), &newer).unwrap();
    let mut book = folder.book();
    let enters = book.enter(ACCOUNT, MAC, Way::Browser, System::Mac, 0);
    assert_eq!(enters, Err(Refused::Unreadable));
    assert_eq!(fs::read_to_string(folder.file()).unwrap(), newer);
}

#[test]
fn what_changes_nothing_writes_nothing() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    let undo = |account: &mut Account| {
        account.undo_bridge(MAC, WINDOWS);
        Ok::<(), NotDone>(())
    };
    book.change(MAC, 0, undo).unwrap().unwrap();
    book.leave(WINDOWS, 0).unwrap();
    let before = book.shelf.writes.get();
    for _ in 0..100 {
        book.change(MAC, 0, undo).unwrap().unwrap();
        book.leave(WINDOWS, 0).unwrap();
    }
    assert_eq!(book.shelf.writes.get(), before);
}

#[test]
fn one_that_changes_too_much_waits_and_stops_nobody_else() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    let turn = |book: &mut Book, now| {
        book.change(WINDOWS, now, |account| {
            if account.has_bridge(MAC, WINDOWS) {
                account.undo_bridge(WINDOWS, MAC);
            } else {
                account.say_bridge(WINDOWS, MAC)?;
                account.say_bridge(MAC, WINDOWS)?;
            }
            Ok::<(), NotDone>(())
        })
    };
    for _ in 0..CHANGES_A_MINUTE {
        assert_eq!(turn(&mut book, 60), Ok(Ok(())));
    }
    assert_eq!(turn(&mut book, 60), Err(Refused::TooManyNow));
    let forgets = book.change(MAC, 60, |account| account.forget(MAC, WINDOWS));
    assert_eq!(forgets, Ok(Ok(())), "the owner can still forget it");
    assert_eq!(turn(&mut book, 120), Ok(Err(NotDone::Forgotten)));
}

#[test]
fn an_account_with_a_hidden_machine_does_not_open() {
    let folder = Folder::new();
    drop(joined(&folder));
    let written = fs::read(folder.file()).unwrap();
    let mut file: serde_json::Value = serde_json::from_slice(&written).unwrap();
    let about = file["account"]["about"].as_array_mut().unwrap();
    about.pop().unwrap();
    fs::write(folder.file(), file.to_string()).unwrap();
    assert_eq!(folder.book().unreadable(), 1);
}

#[test]
fn a_deletion_that_waits_happens_in_seven_days_even_after_opening_again() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    let thief = [3; 32];
    book.enter(ACCOUNT, thief, Way::Browser, System::Mac, 0)
        .unwrap();
    let other = book.ask_to_delete(thief, OTHER, Way::Browser, DAY);
    assert_eq!(other, Err(Refused::AnotherAccount));
    let at = book.ask_to_delete(thief, ACCOUNT, Way::Browser, DAY);
    assert_eq!(at, Ok(Some(8 * DAY)));
    let again = book.ask_to_delete(thief, ACCOUNT, Way::Browser, 2 * DAY);
    assert_eq!(again, Ok(Some(8 * DAY)), "asking again changes nothing");
    let mut book = {
        drop(book);
        folder.book()
    };
    assert_eq!(until(&mut book, 8 * DAY - 1), Ok(0));
    assert_eq!(book.deletion(MAC).map(|it| it.at), Some(8 * DAY));
    assert_eq!(until(&mut book, 8 * DAY), Ok(1));
    assert!(!book.is_in(MAC) && !folder.file().exists());
    assert_eq!(until(&mut book, 9 * DAY), Ok(0));
}

#[test]
fn the_owner_stops_a_deletion_and_the_thief_does_not() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    let thief = [3; 32];
    book.enter(ACCOUNT, thief, Way::Browser, System::Mac, 0)
        .unwrap();
    book.ask_to_delete(thief, ACCOUNT, Way::Browser, 0).unwrap();
    assert_eq!(book.cancel_the_deletion(MAC, 0), Ok(()));
    assert_eq!(book.deletion(MAC), None);
    let by_code = book.ask_to_delete(MAC, ACCOUNT, Way::Code, 0);
    assert_eq!(by_code, Ok(Some(DELETED_AFTER)), "a code always waits");
    assert_eq!(
        book.cancel_the_deletion(thief, 0),
        Err(Refused::MayNotCancel)
    );
    assert_eq!(book.ask_to_delete(MAC, ACCOUNT, Way::Browser, 0), Ok(None));
    assert!(!folder.file().exists());
}

#[test]
fn the_only_computer_deletes_at_once_even_by_code() {
    let folder = Folder::new();
    let mut book = folder.book();
    book.enter(ACCOUNT, MAC, Way::Code, System::Linux, 0)
        .unwrap();
    assert_eq!(book.ask_to_delete(MAC, ACCOUNT, Way::Code, 0), Ok(None));
    assert!(!book.is_in(MAC));
}

#[test]
fn a_blocked_account_is_cleaned_in_seven_days_and_its_notices_wait_until_then() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    for (by, gone) in [(MAC, WINDOWS), (WINDOWS, MAC)] {
        let forgets = book.change(by, 0, |account| account.forget(by, gone));
        assert_eq!(forgets, Ok(Ok(())));
        assert_eq!(book.leave_a_notice(by, gone, vec![1], 0), Ok(()));
    }
    let long = vec![0; LONGEST_NOTICE + 1];
    assert_eq!(
        book.leave_a_notice(MAC, WINDOWS, long, 0),
        Err(Refused::TooLong)
    );
    let at = book.ask_to_delete(WINDOWS, ACCOUNT, Way::Browser, 0);
    assert_eq!(at, Ok(Some(DELETED_AFTER)), "nobody is the owner");
    drop(book);
    let mut book = folder.book();
    assert_eq!(book.notices_for(WINDOWS), [(MAC, vec![1])]);
    assert_eq!(book.not_delivered(MAC), [MAC, WINDOWS]);
    assert_eq!(until(&mut book, DELETED_AFTER), Ok(1));
    let entered = book.enter(ACCOUNT, MAC, Way::Browser, System::Mac, DELETED_AFTER);
    assert_eq!(entered, Ok(()));
    assert!(!book.account_of(MAC).unwrap().has_no_owner());
}

#[test]
fn an_account_the_disk_does_not_delete_holds_back_no_other() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    let thief = [3; 32];
    book.enter(ACCOUNT, thief, Way::Browser, System::Mac, 0)
        .unwrap();
    for (account, first, second) in [(OTHER, [5; 32], [6; 32]), ([102; 32], [7; 32], [8; 32])] {
        for machine in [first, second] {
            book.enter(account, machine, Way::Browser, System::Mac, 0)
                .unwrap();
        }
        book.ask_to_delete(second, account, Way::Browser, 0)
            .unwrap();
    }
    book.ask_to_delete(thief, ACCOUNT, Way::Browser, 0).unwrap();
    fs::remove_file(folder.file()).unwrap();
    fs::create_dir(folder.file()).unwrap();
    assert_eq!(until(&mut book, DELETED_AFTER), Err(Refused::Disk));
    assert!(!book.is_in([5; 32]) && !book.is_in([7; 32]));
}

#[test]
fn a_thief_thrown_out_by_the_owner_takes_the_deletion_along() {
    let thief = [3; 32];
    for is_forgotten in [false, true] {
        let folder = Folder::new();
        let mut book = joined(&folder);
        book.enter(ACCOUNT, thief, Way::Browser, System::Mac, 0)
            .unwrap();
        book.ask_to_delete(thief, ACCOUNT, Way::Browser, 0).unwrap();
        assert_eq!(book.deletion(MAC).unwrap().asked_by, 3);
        if is_forgotten {
            for (by, with) in [(MAC, thief), (thief, MAC)] {
                let says = book.change(by, 0, |account| account.say_bridge(by, with));
                assert_eq!(says, Ok(Ok(())));
            }
        }
        let gone = book.change(MAC, 0, |account| {
            if is_forgotten {
                account.forget(MAC, thief)
            } else {
                account.was_not_me(MAC, thief)
            }
        });
        assert_eq!(gone, Ok(Ok(())));
        assert_eq!(book.deletion(MAC), None);
        assert_eq!(until(&mut book, DELETED_AFTER), Ok(0));
        assert!(book.is_in(MAC));
    }
}

#[test]
fn a_change_that_throws_nobody_out_keeps_the_deletion() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    let (thief, other) = ([3; 32], [4; 32]);
    for machine in [thief, other] {
        book.enter(ACCOUNT, machine, Way::Browser, System::Mac, 0)
            .unwrap();
    }
    book.ask_to_delete(thief, ACCOUNT, Way::Browser, 0).unwrap();
    let gone = book.change(MAC, 0, |account| account.was_not_me(MAC, other));
    assert_eq!(gone, Ok(Ok(())));
    assert!(book.deletion(MAC).is_some());
}

#[test]
fn the_fullest_account_stays_small() {
    let folder = Folder::new();
    let mut book = folder.book();
    let ids: Vec<Identity> = (0..50).map(|it| [it + 200; 32]).collect();
    for (day, id) in ids.iter().enumerate() {
        let now = u64::try_from(day).unwrap() * DAY;
        book.enter(ACCOUNT, *id, Way::Browser, System::Windows, now)
            .unwrap();
    }
    let mut kept = book.accounts.get(&ACCOUNT).unwrap().clone();
    let pairs = || ids.iter().flat_map(|a| ids.iter().map(move |b| (*a, *b)));
    let pairs = || pairs().filter(|(a, b)| a != b);
    for (a, b) in pairs() {
        kept.account.say_bridge(a, b).unwrap();
    }
    book.write(ACCOUNT, kept.clone()).unwrap();
    let bridged = fs::metadata(folder.file()).unwrap().len();
    let forgotten = pairs().filter(|(a, b)| kept.account.forget(*a, *b).is_ok());
    let forgotten: Vec<_> = forgotten.collect();
    book.write(ACCOUNT, kept).unwrap();
    let mut left = 0;
    for (at, (by, gone)) in forgotten.iter().enumerate() {
        let now = u64::try_from(at).unwrap() * 60;
        let text = vec![255; LONGEST_NOTICE];
        match book.leave_a_notice(*by, *gone, text, now) {
            Ok(()) => left += 1,
            Err(why) => assert_eq!(why, Refused::TooManyNotices),
        }
    }
    let full = fs::metadata(folder.file()).unwrap().len();
    assert!(left <= 50 * MOST_NOTICES && left > 0);
    assert!(bridged < 350_000 && full < 500_000, "{bridged} {full}");
}

#[test]
fn a_clock_that_jumps_deletes_nothing_even_after_opening_again() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    let thief = [3; 32];
    book.enter(ACCOUNT, thief, Way::Browser, System::Mac, 0)
        .unwrap();
    assert_eq!(book.delete_the_due(0), Ok(0));
    book.ask_to_delete(thief, ACCOUNT, Way::Browser, 0).unwrap();
    assert_eq!(book.delete_the_due(400 * DAY), Ok(0));
    drop(book);
    let mut book = folder.book();
    assert_eq!(book.delete_the_due(400 * DAY + 60), Ok(0));
    assert_eq!(book.delete_the_due(DAY), Ok(0), "the clock is right again");
    assert!(book.is_in(MAC));
    drop(book);
    fs::remove_file(folder.0.join("clock")).unwrap();
    let mut book = folder.book();
    assert_eq!(book.delete_the_due(400 * DAY), Ok(0), "nothing to compare");
    for day in 401..407 {
        assert_eq!(book.delete_the_due(day * DAY), Ok(0), "{day}");
    }
    assert_eq!(book.delete_the_due(407 * DAY), Ok(1), "seven steady days");
}

#[test]
fn a_deletion_asked_with_the_clock_behind_still_leaves_seven_days_to_stop_it() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    let thief = [3; 32];
    book.enter(ACCOUNT, thief, Way::Browser, System::Mac, 0)
        .unwrap();
    assert_eq!(book.delete_the_due(0), Ok(0));
    book.ask_to_delete(thief, ACCOUNT, Way::Browser, 0).unwrap();
    for hour in 0..7 * 24 {
        let now = 400 * DAY + hour * 3600;
        assert_eq!(book.delete_the_due(now), Ok(0), "{hour}");
    }
    assert_eq!(book.cancel_the_deletion(MAC, 407 * DAY - 1), Ok(()));
    assert_eq!(book.delete_the_due(407 * DAY), Ok(0));
    assert!(book.is_in(MAC));
}

#[test]
fn a_new_notice_takes_the_place_of_one_already_read() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    let mut others = Vec::new();
    for number in 10..=u8::try_from(10 + MOST_NOTICES).unwrap() {
        let one = [number; 32];
        book.enter(ACCOUNT, one, Way::Browser, System::Mac, 0)
            .unwrap();
        for (by, with) in [(one, WINDOWS), (WINDOWS, one)] {
            let says = book.change(by, 0, |account| account.say_bridge(by, with));
            assert_eq!(says, Ok(Ok(())));
        }
        let forgets = book.change(WINDOWS, 0, |account| account.forget(WINDOWS, one));
        assert_eq!(forgets, Ok(Ok(())));
        others.push(one);
    }
    let last = others.pop().unwrap();
    for one in &others {
        book.leave_a_notice(*one, WINDOWS, vec![1], 0).unwrap();
    }
    let full = book.leave_a_notice(last, WINDOWS, vec![1], 0);
    assert_eq!(full, Err(Refused::TooManyNotices));
    book.a_notice_was_read(WINDOWS, others[2], &[1], 0).unwrap();
    assert_eq!(book.leave_a_notice(last, WINDOWS, vec![1], 0), Ok(()));
    let left: Vec<_> = book
        .notices_for(WINDOWS)
        .into_iter()
        .map(|it| it.0)
        .collect();
    assert!(left.len() == MOST_NOTICES && !left.contains(&others[2]));
}

fn lets_in(
    book: &mut Book,
    into: AccountId,
    machine: Identity,
    at: Instant,
) -> Result<(), Refused> {
    book.enter_if_allowed(into, machine, Way::Browser, System::Mac, (0, at))
}

#[test]
fn the_list_stays_after_a_restart_and_the_open_minutes_do_not() {
    let (folder, at) = (Folder::new(), Instant::now());
    let mut book = folder.book();
    assert_eq!(
        lets_in(&mut book, ACCOUNT, MAC, at),
        Err(Refused::NotOpenYet)
    );
    book.allow_next(at).unwrap();
    assert_eq!(lets_in(&mut book, ACCOUNT, MAC, at), Ok(()));
    book.allow_next(at).unwrap();
    drop(book);
    let mut book = folder.book();
    assert_eq!(
        lets_in(&mut book, OTHER, WINDOWS, at),
        Err(Refused::NotOpenYet)
    );
    assert_eq!(lets_in(&mut book, ACCOUNT, WINDOWS, at), Ok(()));
    let kept = fs::read_to_string(folder.0.join("guests")).unwrap();
    assert!(kept.contains(&crate::shelf::Word::word(&ACCOUNT)));
    assert_eq!(book.accounts(), 1);
}

#[test]
fn a_spoiled_list_lets_nobody_in_and_is_never_replaced() {
    let (folder, at) = (Folder::new(), Instant::now());
    let mut book = folder.book();
    book.allow_next(at).unwrap();
    lets_in(&mut book, ACCOUNT, MAC, at).unwrap();
    drop(book);
    let place = folder.0.join("guests");
    fs::write(&place, "{").unwrap();
    let mut book = folder.book();
    assert_eq!(book.allow_next(at), Err(Refused::Unreadable));
    assert_eq!(book.undo_the_last(None, (0, at)), Err(Refused::Unreadable));
    assert_eq!(
        lets_in(&mut book, ACCOUNT, WINDOWS, at),
        Err(Refused::NotOpenYet)
    );
    assert_eq!(fs::read_to_string(&place).unwrap(), "{");
    assert!(book.is_in(MAC));
}

#[test]
fn one_off_the_list_does_not_enter_again_but_deletes_its_account() {
    let (folder, at) = (Folder::new(), Instant::now());
    let mut book = joined(&folder);
    assert_eq!(
        lets_in(&mut book, ACCOUNT, MAC, at),
        Err(Refused::NotOpenYet)
    );
    assert!(book.is_in(MAC));
    let asked = book.ask_to_delete(MAC, ACCOUNT, Way::Browser, 0);
    assert_eq!(asked, Ok(None));
    assert_eq!(book.accounts(), 0);
}

#[test]
fn an_entrance_that_fails_keeps_the_place_for_the_next() {
    let (folder, at) = (Folder::new(), Instant::now());
    let mut book = joined(&folder);
    book.allow_next(at).unwrap();
    assert_eq!(
        lets_in(&mut book, OTHER, MAC, at),
        Err(Refused::InAnotherAccount)
    );
    assert_eq!(lets_in(&mut book, OTHER, [3; 32], at), Ok(()));
    assert_eq!(
        lets_in(&mut book, [102; 32], [4; 32], at),
        Err(Refused::NotOpenYet)
    );
}

#[test]
fn undoing_with_nobody_in_only_closes_the_door() {
    let (folder, at) = (Folder::new(), Instant::now());
    let mut book = folder.book();
    book.allow_next(at).unwrap();
    lets_in(&mut book, ACCOUNT, MAC, at).unwrap();
    book.allow_next(at).unwrap();
    for undone in [Undo::Closed, Undo::Nobody] {
        assert_eq!(book.undo_the_last(Some(0), (1, at)), Ok(undone));
        assert!(book.is_in(MAC));
    }
    let refused = lets_in(&mut book, OTHER, WINDOWS, at);
    assert_eq!(refused, Err(Refused::NotOpenYet));
    assert_eq!(lets_in(&mut book, ACCOUNT, WINDOWS, at), Ok(()));
}

#[test]
fn an_opening_nobody_used_leaves_the_one_before_out_of_reach() {
    let (folder, at) = (Folder::new(), Instant::now());
    let mut book = folder.book();
    book.allow_next(at).unwrap();
    lets_in(&mut book, ACCOUNT, MAC, at).unwrap();
    book.allow_next(at).unwrap();
    let later = at + crate::guests::OPEN_FOR;
    assert_eq!(book.undo_the_last(Some(0), (700, later)), Ok(Undo::Nobody));
    drop(book);
    let mut book = folder.book();
    assert_eq!(book.undo_the_last(Some(0), (700, later)), Ok(Undo::Nobody));
    assert!(book.is_in(MAC));
}

#[test]
fn an_account_is_undone_only_within_the_hour() {
    let (folder, at) = (Folder::new(), Instant::now());
    let mut book = folder.book();
    book.allow_next(at).unwrap();
    lets_in(&mut book, ACCOUNT, MAC, at).unwrap();
    drop(book);
    let mut book = folder.book();
    let entered = Undo::Entered { at: 0, seconds: 9 };
    for not_this_one in [None, Some(1)] {
        assert_eq!(book.undo_the_last(not_this_one, (9, at)), Ok(entered));
    }
    let hour = crate::guests::UNDONE_WITHIN;
    assert_eq!(book.undo_the_last(Some(0), (hour, at)), Ok(Undo::Nobody));
    assert!(book.is_in(MAC));
    let undone = book.undo_the_last(Some(0), (hour - 1, at));
    assert_eq!(undone, Ok(Undo::Undone));
    assert!(!book.is_in(MAC));
}

#[test]
fn one_whose_account_ended_is_told_for_thirty_days_and_then_nobody_remembers() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    assert_eq!(book.why_not_in(MAC), None);
    assert_eq!(book.why_not_in([9; 32]), Some(Refused::NotThere));
    book.leave(MAC, 0).unwrap();
    assert_eq!(book.why_not_in(MAC), Some(Refused::Left));
    let deleted = 100 * DAY;
    book.delete(ACCOUNT, deleted).unwrap();
    drop(book);
    let mut book = folder.book();
    for (day, why) in [(29, Refused::Ended), (30, Refused::NotThere)] {
        until(&mut book, deleted + day * DAY + 1).unwrap();
        assert_eq!(book.why_not_in(MAC), Some(why), "{day}");
        assert_eq!(book.why_not_in(WINDOWS), Some(why), "{day}");
    }
    let kept = fs::read_to_string(folder.0.join("ended")).unwrap();
    assert_eq!(kept, "[]");
}

#[test]
fn what_is_kept_of_an_ended_account_is_a_number_and_a_date() {
    let folder = Folder::new();
    joined(&folder).delete(ACCOUNT, 77).unwrap();
    let kept = fs::read_to_string(folder.0.join("ended")).unwrap();
    let rows = [MAC, WINDOWS].map(|it| format!(r#"["{}",77]"#, it.word()));
    assert_eq!(kept, format!("[{}]", rows.join(",")));
}

#[test]
fn one_taken_out_is_told_and_entering_again_clears_it() {
    let folder = Folder::new();
    let mut book = folder.book();
    for machine in [MAC, WINDOWS] {
        book.enter(ACCOUNT, machine, Way::Browser, System::Mac, 0)
            .unwrap();
    }
    let taken = book.change(MAC, 0, |account| account.was_not_me(MAC, WINDOWS));
    assert_eq!(taken, Ok(Ok(())));
    assert_eq!(book.why_not_in(WINDOWS), Some(Refused::Ended));
    assert_eq!(book.why_not_in(MAC), None);
    book.enter(OTHER, WINDOWS, Way::Browser, System::Mac, 0)
        .unwrap();
    assert_eq!(book.why_not_in(WINDOWS), None);
    let kept = fs::read_to_string(folder.0.join("ended")).unwrap();
    assert_eq!(kept, "[]");
}

#[test]
fn a_disk_in_doubt_says_so_and_not_that_nobody_is_there() {
    let folder = Folder::new();
    let mut book = joined(&folder);
    book.shelf.cannot_sync.set(true);
    let failed = book.leave(MAC, 0);
    assert_eq!(failed, Err(Refused::Disk));
    assert_eq!(book.why_not_in(WINDOWS), Some(Refused::Disk));
}
