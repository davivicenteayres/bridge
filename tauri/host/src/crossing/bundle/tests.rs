use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use super::*;
use crate::crossing::parcel::{Incoming, PIECE, PieceError, piece_at};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("bridge-host-bundle-{}-{number}", std::process::id());
        let folder = Self(std::env::temp_dir().join(name));
        fs::create_dir_all(folder.at("from/beside/subagents")).unwrap();
        folder
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.join(path)
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        fs::write(self.at(path), bytes).unwrap();
    }

    fn pack(&self) -> Result<Total, BundleError> {
        pack(
            &self.at("from/talk.jsonl"),
            &self.at("from/beside"),
            None,
            &self.at("bundle"),
        )
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn entry(name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut entry = u32::try_from(name.len()).unwrap().to_be_bytes().to_vec();
    entry.extend((bytes.len() as u64).to_be_bytes());
    entry.extend(name.as_bytes());
    entry.extend(bytes);
    entry
}

#[test]
fn the_talk_and_what_is_beside_it_arrive_the_same() {
    let folder = Folder::new();
    let talk = vec![b'a'; PIECE * 2 + 7];
    folder.write("from/talk.jsonl", &talk);
    folder.write("from/beside/subagents/um dois.jsonl", b"sub");
    folder.write("from/beside/vazio.txt", b"");
    folder.write("from/beside/.DS_Store", b"finder");
    let total = folder.pack().unwrap();
    assert_eq!(total_of(&folder.at("bundle")).unwrap(), total);
    let incoming = Incoming::at(&folder.at("incoming"), total).unwrap();
    let mut have = 0;
    while have < total.bytes {
        let again = Incoming::at(&folder.at("incoming"), total).unwrap();
        assert_eq!(again.have(), Ok(have));
        let piece = piece_at(&folder.at("bundle"), have).unwrap();
        have = again.add(have, &piece).unwrap();
    }
    assert_eq!(incoming.check(), Ok(()));
    unpack(&folder.at("incoming"), &folder.at("to")).unwrap();
    assert_eq!(fs::read(folder.at("to/talk.jsonl")).unwrap(), talk);
    let sub = fs::read(folder.at("to/beside/subagents/um dois.jsonl"));
    assert_eq!(sub.unwrap(), b"sub");
    assert_eq!(fs::read(folder.at("to/beside/vazio.txt")).unwrap(), b"");
    assert!(!folder.at("to/beside/.DS_Store").exists());
}

#[test]
fn a_piece_out_of_place_or_too_much_changes_nothing() {
    let folder = Folder::new();
    folder.write("from/talk.jsonl", b"0123456789");
    let total = folder.pack().unwrap();
    let incoming = Incoming::at(&folder.at("incoming"), total).unwrap();
    let whole = piece_at(&folder.at("bundle"), 0).unwrap();
    assert_eq!(incoming.add(0, &whole[..5]), Ok(5));
    assert_eq!(incoming.add(0, &whole[..5]), Err(PieceError::WrongPlace(5)));
    assert_eq!(incoming.add(9, b"x"), Err(PieceError::WrongPlace(5)));
    assert_eq!(incoming.add(5, &whole), Err(PieceError::TooMuch));
    assert_eq!(incoming.add(5, b""), Err(PieceError::TooMuch));
    assert_eq!(incoming.have(), Ok(5));
}

#[test]
fn a_total_that_is_not_the_signed_one_is_thrown_away() {
    let folder = Folder::new();
    folder.write("from/talk.jsonl", b"0123456789");
    let total = folder.pack().unwrap();
    let incoming = Incoming::at(&folder.at("incoming"), total).unwrap();
    let mut whole = piece_at(&folder.at("bundle"), 0).unwrap();
    *whole.last_mut().unwrap() ^= 1;
    incoming.add(0, &whole).unwrap();
    assert_eq!(incoming.check(), Err(PieceError::NotTheSame));
    assert!(!folder.at("incoming").exists());
    let huge = Total {
        bytes: MAX_TOTAL + 1,
        ..total
    };
    assert_eq!(
        Incoming::at(&folder.at("huge"), huge).err(),
        Some(PieceError::TooMuch)
    );
    assert!(!folder.at("huge").exists());
}

#[test]
fn no_name_in_a_bundle_leaves_its_folder() {
    let good = [HEADER, &entry("", b"talk"), &entry("a/b.txt", b"x")].concat();
    let folder = Folder::new();
    folder.write("bundle", &good);
    unpack(&folder.at("bundle"), &folder.at("to")).unwrap();
    for name in [
        "../x",
        "/x",
        "a/../x",
        "a//x",
        ".",
        ".x",
        "a\\x",
        "C:x",
        "a:b",
        "nul",
        "COM1.txt",
        "x.",
        "x ",
        "a/b/c/d/e/f/g",
        "a\nb",
    ] {
        let folder = Folder::new();
        folder.write(
            "bundle",
            &[HEADER, &entry("", b"talk"), &entry(name, b"x")].concat(),
        );
        let told = unpack(&folder.at("bundle"), &folder.at("to"));
        assert!(matches!(told, Err(BundleError::NotOurs)), "{name:?}");
        assert!(!folder.at("to").exists());
    }
}

#[test]
fn a_bundle_cut_short_repeated_or_of_something_else_is_refused() {
    let good = [HEADER, &entry("", b"talk"), &entry("a", b"xyz")].concat();
    let cut = good[..good.len() - 1].to_vec();
    let twice = [
        HEADER,
        &entry("", b"t"),
        &entry("a", b"x"),
        &entry("A", b"y"),
    ]
    .concat();
    let two_talks = [HEADER, &entry("", b"t"), &entry("", b"t")].concat();
    let no_talk = [HEADER, &entry("a", b"x")].concat();
    let other = b"kiwibridge-crossing-v2\n".to_vec();
    for bytes in [
        cut,
        twice,
        two_talks,
        no_talk,
        other,
        HEADER.to_vec(),
        Vec::new(),
    ] {
        let folder = Folder::new();
        folder.write("bundle", &bytes);
        let told = unpack(&folder.at("bundle"), &folder.at("to"));
        assert!(matches!(told, Err(BundleError::NotOurs)), "{bytes:?}");
        assert!(!folder.at("to").exists());
    }
}

#[cfg(unix)]
#[test]
fn a_link_beside_the_talk_is_never_followed_and_the_files_are_only_of_the_person() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let folder = Folder::new();
    folder.write("from/talk.jsonl", b"talk");
    folder.pack().unwrap();
    let mode = fs::metadata(folder.at("bundle"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    unpack(&folder.at("bundle"), &folder.at("to")).unwrap();
    let mode = fs::metadata(folder.at("to")).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    fs::remove_file(folder.at("bundle")).unwrap();
    symlink("/etc/hosts", folder.at("from/beside/atalho")).unwrap();
    assert!(matches!(folder.pack(), Err(BundleError::NotOurs)));
}

#[test]
fn the_code_goes_under_the_same_total_and_lands_beside_the_talk() {
    let folder = Folder::new();
    folder.write("from/talk.jsonl", b"talk");
    let alone = folder.pack().unwrap();
    let code = folder.at("code");
    fs::create_dir(&code).unwrap();
    let (talk, beside) = (folder.at("from/talk.jsonl"), folder.at("from/beside"));
    let without_a_photo = weigh(&talk, &beside, Some(&code));
    assert!(matches!(without_a_photo, Err(BundleError::Disk(_))));
    folder.write("code/photo.json", b"{}");
    let photo = weigh(&talk, &beside, Some(&code)).unwrap();
    folder.write("code/work.bundle", b"work");
    let out = folder.at("whole");
    let whole = pack(&talk, &beside, Some(&code), &out).unwrap();
    assert!(alone != photo && photo != whole);
    assert_eq!(weigh(&talk, &beside, Some(&code)).unwrap(), whole);
    unpack(&out, &folder.at("to")).unwrap();
    assert_eq!(fs::read(folder.at("to/code/photo.json")).unwrap(), b"{}");
    assert_eq!(fs::read(folder.at("to/code/work.bundle")).unwrap(), b"work");
    assert!(!folder.at("to/beside").exists());
}

#[test]
fn work_without_its_photo_or_an_unknown_mark_is_refused() {
    for name in [":work", ":other", ":photo/x"] {
        let folder = Folder::new();
        let bytes = [HEADER, &entry("", b"talk"), &entry(name, b"x")].concat();
        folder.write("bundle", &bytes);
        let told = unpack(&folder.at("bundle"), &folder.at("to"));
        assert!(matches!(told, Err(BundleError::NotOurs)), "{name}");
        assert!(!folder.at("to").exists());
    }
}
