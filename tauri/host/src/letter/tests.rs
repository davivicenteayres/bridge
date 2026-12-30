use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};

use super::*;

const NOW: u64 = 1_000 * LIFE_MILLIS;
const ADDRESS: &[u8] = b"192.0.2.1:5000";

struct Computer {
    key: Ed25519KeyPair,
    letters: LetterBox,
}

impl Computer {
    fn new(seed: u8) -> Self {
        let key = Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap();
        let id = key.public_key().as_ref().try_into().unwrap();
        let letters = LetterBox::new(MachineId::new(id)).unwrap();
        Self { key, letters }
    }

    fn id(&self) -> MachineId {
        self.letters.ours
    }

    fn note(&self, now: u64) -> Vec<u8> {
        self.letters.key(now, |text| self.sign(text)).unwrap()
    }

    fn sign(&self, text: &str) -> Vec<u8> {
        self.key.sign(text.as_bytes()).as_ref().to_vec()
    }

    fn write(&mut self, address: &[u8], to: &TheirKey, now: u64) -> Result<Vec<u8>, LetterError> {
        let key = &self.key;
        let sign = |text: &str| key.sign(text.as_bytes()).as_ref().to_vec();
        self.letters.seal(address, to, now, sign)
    }

    fn known(&self) -> TheirKey {
        TheirKey::read(&self.note(NOW), self.id(), NOW).unwrap()
    }
}

#[test]
fn only_the_one_it_is_for_reads_the_address() {
    let (mut mac, mut windows, mut other) = (Computer::new(1), Computer::new(2), Computer::new(3));
    let letter = mac.write(ADDRESS, &windows.known(), NOW).unwrap();
    let read = |bytes: &[u8]| bytes.windows(9).any(|it| it == b"192.0.2.1");
    assert!(!read(&letter));
    let stolen = other.letters.open(&letter, mac.id(), NOW);
    assert_eq!(stolen, Err(LetterError::ForAnotherKey));
    let opened = windows.letters.open(&letter, mac.id(), NOW);
    assert_eq!(opened.as_deref(), Ok(ADDRESS));
}

#[test]
fn a_letter_seen_before_or_older_is_refused() {
    let (mut mac, mut windows) = (Computer::new(1), Computer::new(2));
    let their = windows.known();
    let first = mac.write(ADDRESS, &their, NOW).unwrap();
    let second = mac.write(b"new", &their, NOW).unwrap();
    let opened = windows.letters.open(&second, mac.id(), NOW);
    assert_eq!(opened.as_deref(), Ok(b"new".as_slice()));
    for old in [first, second] {
        let refused = windows.letters.open(&old, mac.id(), NOW);
        assert_eq!(refused, Err(LetterError::Older));
    }
}

#[test]
fn a_letter_changed_or_said_to_be_of_another_is_refused() {
    let (mut mac, mut windows, thief) = (Computer::new(1), Computer::new(2), Computer::new(3));
    let bytes = mac.write(ADDRESS, &windows.known(), NOW).unwrap();
    let refused = windows.letters.open(&bytes, thief.id(), NOW);
    assert_eq!(refused, Err(LetterError::NotSigned));
    for change in [
        |letter: &mut Letter| letter.sent += 1,
        |letter: &mut Letter| letter.opens[0] ^= 1,
        |letter: &mut Letter| letter.sealed[0] ^= 1,
    ] {
        let mut letter: Letter = read(&bytes).unwrap();
        change(&mut letter);
        let changed = written(&letter).unwrap();
        let refused = windows.letters.open(&changed, mac.id(), NOW);
        assert_eq!(refused, Err(LetterError::NotSigned));
    }
    assert!(windows.letters.open(&bytes, mac.id(), NOW).is_ok());
}

#[test]
fn a_letter_for_one_cannot_be_passed_on_to_another() {
    let (mut mac, mut windows, thief) = (Computer::new(1), Computer::new(2), Computer::new(3));
    let bytes = mac.write(ADDRESS, &windows.known(), NOW).unwrap();
    let mut letter: Letter = read(&bytes).unwrap();
    let info = info(thief.id(), windows.id(), &letter.key, letter.sent);
    letter.signature = thief.sign(&letter_text(&info, &letter.opens, &letter.sealed));
    let passed = written(&letter).unwrap();
    let refused = windows.letters.open(&passed, thief.id(), NOW);
    assert_eq!(refused, Err(LetterError::NotForUs), "it says who sealed it");
}

#[test]
fn a_key_the_server_swapped_is_refused() {
    let (windows, thief) = (Computer::new(2), Computer::new(3));
    let swapped = TheirKey::read(&thief.note(NOW), windows.id(), NOW);
    assert_eq!(swapped, Err(LetterError::NotSigned));
}

#[test]
fn keys_and_letters_last_a_day_and_never_come_from_the_future() {
    let (mut mac, mut windows) = (Computer::new(1), Computer::new(2));
    let their = windows.known();
    let last = NOW + LIFE_MILLIS;
    for (made, now, is_good) in [
        (NOW, last - 1, true),
        (NOW, last, false),
        (NOW + SKEW_MILLIS, NOW, true),
        (NOW + SKEW_MILLIS + 1, NOW, false),
    ] {
        let key = TheirKey::read(&windows.note(made), windows.id(), now);
        assert_eq!(key.is_ok(), is_good);
        let letter = mac.write(ADDRESS, &their, made).unwrap();
        windows.letters.last_opened.clear();
        mac.letters.last_sent.clear();
        let opened = windows.letters.open(&letter, mac.id(), now);
        assert_eq!(opened.is_ok(), is_good);
    }
}

#[test]
fn the_longest_fits_in_what_the_server_keeps() {
    let (mut mac, windows) = (Computer::new(1), Computer::new(2));
    let long = vec![0; LONGEST_ADDRESS];
    let letter = mac.write(&long, &windows.known(), NOW).unwrap();
    assert!(letter.len() <= 2048 && windows.note(NOW).len() <= 512);
    let longer = vec![0; LONGEST_ADDRESS + 1];
    let refused = mac.write(&longer, &windows.known(), NOW);
    assert_eq!(refused, Err(LetterError::TooLong));
}

#[test]
fn a_clock_that_was_ahead_and_was_set_right_works_at_once() {
    let (mut mac, mut windows) = (Computer::new(1), Computer::new(2));
    let (their, ahead) = (windows.known(), NOW + 3 * 60 * 60 * 1000);
    let early = mac.write(ADDRESS, &their, ahead).unwrap();
    let refused = windows.letters.open(&early, mac.id(), NOW);
    assert_eq!(refused, Err(LetterError::OutOfTime));
    for _ in 0..2 {
        let letter = mac.write(ADDRESS, &their, NOW).unwrap();
        assert!(windows.letters.open(&letter, mac.id(), NOW).is_ok());
    }
}

#[test]
fn every_letter_is_the_same_size() {
    let (mut mac, mut windows) = (Computer::new(1), Computer::new(2));
    let their = windows.known();
    let mut sizes = Vec::new();
    for address in [vec![], ADDRESS.to_vec(), vec![7; LONGEST_ADDRESS]] {
        let letter = mac.write(&address, &their, NOW).unwrap();
        sizes.push(letter.len());
        assert_eq!(windows.letters.open(&letter, mac.id(), NOW), Ok(address));
    }
    assert!(sizes.iter().all(|size| *size == sizes[0]));
}
