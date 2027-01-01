use std::collections::BTreeMap;
use std::fs;
use std::os::unix::net::UnixListener;
use std::path::PathBuf;

use super::*;
use crate::keyring::list_or_new;
use crate::roster::tests::Folder;

const NOW: u64 = 1_800_000_000;

struct Kept {
    folder: PathBuf,
    crossings: PathBuf,
    _all: Folder,
}

fn kept() -> Kept {
    let all = Folder::new();
    let folder = all.0.join("computers");
    drop(list_or_new(&folder, None, NOW).unwrap());
    let crossings = all.0.join("crossings");
    drop(Ledger::at(&crossings, NOW).unwrap());
    Kept {
        folder,
        crossings,
        _all: all,
    }
}

fn everything(at: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut found = BTreeMap::new();
    let mut left = vec![at.to_owned()];
    while let Some(folder) = left.pop() {
        for one in fs::read_dir(folder).unwrap() {
            let path = one.unwrap().path();
            let is_folder = path.is_dir();
            found.insert(path.clone(), (!is_folder).then(|| fs::read(&path).unwrap()));
            if is_folder {
                left.push(path);
            }
        }
    }
    found
}

#[test]
fn what_is_whole_is_read_and_nothing_is_written() {
    let kept = kept();
    let before = everything(&kept._all.0);
    drop(reads_all(&kept.folder, &kept.crossings).unwrap());
    assert_eq!(everything(&kept._all.0), before);
}

#[test]
fn while_the_old_works_a_copy_is_read_and_nothing_of_it_stays() {
    let kept = kept();
    let aside = kept._all.0.join("aside");
    let list = list_or_new(&kept.folder, None, NOW).unwrap();
    let ledger = Ledger::at(&kept.crossings, NOW).unwrap();
    let before = everything(&kept._all.0);
    assert_eq!(reads_a_copy(&kept.folder, &kept.crossings, &aside), Ok(()));
    assert_eq!(everything(&kept._all.0), before);
    fs::write(kept.folder.join("you.json"), "torn").unwrap();
    let told = reads_a_copy(&kept.folder, &kept.crossings, &aside);
    assert!(matches!(told, Err(NotYet::DoesNotRead(_))), "{told:?}");
    assert!(!aside.exists(), "no copy of the identity stays");
    drop((list, ledger));
}

#[test]
fn nothing_is_made_where_there_is_nothing() {
    let all = Folder::new();
    let folder = all.0.join("computers");
    let told = reads_all(&folder, &all.0.join("crossings"));
    assert!(matches!(told, Err(NotYet::DoesNotRead(_))));
    assert!(!folder.exists());
}

#[test]
fn whatever_torn_file_stops_the_opening_stops_the_check() {
    let names = everything(&kept().folder);
    let count = names.iter().filter(|(_, inside)| inside.is_some()).count();
    assert!(count >= 2, "{names:?}");
    for at in 0..count {
        let kept = kept();
        let files = everything(&kept.folder);
        let (path, _) = files
            .iter()
            .filter(|(_, inside)| inside.is_some())
            .nth(at)
            .unwrap();
        fs::write(path, "torn").unwrap();
        let checked = reads_all(&kept.folder, &kept.crossings).map(drop);
        let opened = list_or_new(&kept.folder, None, NOW).map(drop);
        if opened.is_err() {
            let is_no = matches!(checked, Err(NotYet::DoesNotRead(_)));
            assert!(is_no, "{}", path.display());
        }
    }
}

#[test]
fn a_torn_account_or_journal_stops_the_check() {
    let torn = kept();
    fs::write(torn.folder.join("you.json"), "torn").unwrap();
    let told = reads_all(&torn.folder, &torn.crossings).map(drop);
    assert!(matches!(told, Err(NotYet::DoesNotRead(_))), "{told:?}");
    let torn = kept();
    let one = torn.crossings.join("0123456789abcdef0123456789abcdef");
    fs::create_dir(&one).unwrap();
    fs::write(one.join("state.json"), "torn").unwrap();
    let told = reads_all(&torn.folder, &torn.crossings).map(drop);
    assert_eq!(told, Err(NotYet::JournalTorn));
}

#[test]
fn a_mark_of_a_stuck_disk_is_not_a_torn_record() {
    let kept = kept();
    let one = kept.crossings.join("0123456789abcdef0123456789abcdef");
    fs::create_dir(&one).unwrap();
    fs::write(one.join("stuck"), "").unwrap();
    assert!(reads_all(&kept.folder, &kept.crossings).is_ok());
    assert!(one.join("stuck").exists());
}

#[test]
fn one_starting_over_is_finished_by_the_old_first() {
    let kept = kept();
    fs::create_dir(kept.folder.join("again")).unwrap();
    let told = reads_all(&kept.folder, &kept.crossings).map(drop);
    assert!(matches!(told, Err(NotYet::DoesNotRead(_))));
    assert!(kept.folder.join("again").exists());
}

#[test]
fn another_with_it_open_is_only_for_now() {
    let kept = kept();
    let list = list_or_new(&kept.folder, None, NOW).unwrap();
    let told = reads_all(&kept.folder, &kept.crossings).map(drop);
    assert!(matches!(told, Err(NotYet::NotNow(_))), "{told:?}");
    drop(list);
    let ledger = Ledger::at(&kept.crossings, NOW).unwrap();
    let told = reads_all(&kept.folder, &kept.crossings).map(drop);
    assert!(matches!(told, Err(NotYet::NotNow(_))), "{told:?}");
    drop(ledger);
    assert!(reads_all(&kept.folder, &kept.crossings).is_ok());
}

#[test]
fn a_door_left_by_a_power_cut_is_nobody_and_stays() {
    let folder = Folder::new();
    fs::create_dir_all(&folder.0).unwrap();
    let door = folder.0.join("door.sock");
    assert!(!has_someone_at(&door));
    let listener = UnixListener::bind(&door).unwrap();
    assert!(has_someone_at(&door));
    drop(listener);
    assert!(!has_someone_at(&door));
    assert!(door.exists());
}
