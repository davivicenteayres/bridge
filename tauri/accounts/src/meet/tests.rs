use super::*;
use crate::book::tests::Folder;
use crate::book::{System, Way};

const ACCOUNT: AccountId = [100; 32];
const MAC: Identity = [1; 32];
const WINDOWS: Identity = [2; 32];
const LINUX: Identity = [3; 32];
const THIEF: Identity = [4; 32];
const CONTROLS: Role = Role::Controls;
const RECEIVES: Role = Role::Receives;

struct Scene {
    book: Book,
    meetings: Meetings,
    now: Instant,
    _folder: Folder,
}

fn scene() -> Scene {
    let folder = Folder::new();
    let mut book = folder.book();
    for (machine, way) in [
        (MAC, Way::Browser),
        (WINDOWS, Way::Browser),
        (LINUX, Way::Code),
        (THIEF, Way::Browser),
    ] {
        book.enter(ACCOUNT, machine, way, System::Mac, 0).unwrap();
    }
    Scene {
        book,
        meetings: Meetings::default(),
        now: Instant::now(),
        _folder: folder,
    }
}

fn opening(identity: Identity, role: &str) -> Vec<u8> {
    let identity = HEXLOWER.encode(&identity);
    let text = format!(
        r#"{{"opening":{{"identity":"{identity}","orders":"AAAA","confirms":{{"enclave":"AAAA"}},"role":"{role}","salt":"AAAA"}}}}"#
    );
    text.into_bytes()
}

impl Scene {
    fn open(&mut self, from: Identity, role: Role) -> Result<(), Refused> {
        self.meetings.open(&self.book, from, role, self.now)
    }

    fn next(&mut self, from: Identity, seen: usize) -> Result<Next, Refused> {
        self.meetings.next(&self.book, from, seen, self.now)
    }

    fn send(&mut self, from: Identity, turn: usize, message: &[u8]) -> Result<(), Refused> {
        let message = message.to_vec();
        self.meetings
            .send(&self.book, from, turn, message, self.now)
    }

    fn heard(&mut self, from: Identity, seen: usize) -> Option<Vec<u8>> {
        match self.next(from, seen).unwrap() {
            Next::Met { message, .. } => message,
            Next::Waiting => None,
        }
    }

    fn met(&mut self) {
        assert_eq!(self.open(MAC, CONTROLS), Ok(()));
        assert_eq!(self.open(LINUX, RECEIVES), Ok(()));
    }

    fn accepted(&mut self) {
        self.committed();
        for (from, role) in [(MAC, "controls"), (LINUX, "receives")] {
            self.send(from, 1, &opening(from, role)).unwrap();
        }
        for from in [MAC, LINUX] {
            self.send(from, 2, br#"{"accepted":"AAAA"}"#).unwrap();
        }
    }

    fn committed(&mut self) {
        self.met();
        for from in [MAC, LINUX] {
            self.send(from, 0, br#"{"commitment":"AAAA"}"#).unwrap();
        }
    }
}

const WAITS: &[u8] = br#"{"waits":{"by":[]}}"#;
const ENTERS: &[u8] = br#"{"enters":{}}"#;
const NOT_VOUCHED: &[u8] = br#"{"notVouched":"saidNo"}"#;

#[test]
fn only_the_one_that_receives_says_that_it_waits_and_then_how_it_ended() {
    for last in [ENTERS, NOT_VOUCHED] {
        let mut scene = scene();
        scene.accepted();
        assert_eq!(scene.send(MAC, 3, ENTERS), Err(Refused::OutOfTurn));
        scene.send(LINUX, 3, WAITS).unwrap();
        assert_eq!(scene.heard(MAC, 3), Some(WAITS.to_vec()));
        scene.open(WINDOWS, CONTROLS).unwrap();
        scene.open(THIEF, CONTROLS).unwrap();
        scene.send(LINUX, 4, last).unwrap();
        assert_eq!(scene.heard(MAC, 4), Some(last.to_vec()));
        assert_eq!(scene.send(LINUX, 5, last), Err(Refused::OutOfTurn));
        scene.meetings.leave(&scene.book, LINUX);
        assert_eq!(scene.heard(MAC, 4), Some(last.to_vec()), "it still arrives");
    }
    let mut scene = scene();
    scene.accepted();
    scene.send(LINUX, 3, ENTERS).unwrap();
    assert_eq!(scene.send(LINUX, 4, WAITS), Err(Refused::OutOfTurn));
}

#[test]
fn whoever_leaves_while_the_other_waits_for_a_vouch_is_missed() {
    for (leaves, stays) in [(MAC, LINUX), (LINUX, MAC)] {
        let mut scene = scene();
        scene.accepted();
        scene.send(LINUX, 3, WAITS).unwrap();
        scene.meetings.leave(&scene.book, leaves);
        assert_eq!(scene.next(stays, 3), Err(Refused::NotOpen));
    }
    let mut scene = scene();
    scene.accepted();
    scene.send(LINUX, 3, WAITS).unwrap();
    assert_eq!(scene.send(LINUX, 4, WAITS), Err(Refused::NotWhatWasSaid));
    assert_eq!(scene.next(MAC, 3), Err(Refused::NotOpen));
}

#[test]
fn two_open_and_everything_passes_between_them() {
    let mut scene = scene();
    assert_eq!(scene.open(MAC, CONTROLS), Ok(()));
    assert_eq!(scene.next(MAC, 0), Ok(Next::Waiting));
    assert_eq!(scene.open(LINUX, RECEIVES), Ok(()));
    let (ours, theirs) = (scene.next(MAC, 0).unwrap(), scene.next(LINUX, 0).unwrap());
    let Next::Met {
        session,
        side: Side::A,
        with: LINUX,
        ..
    } = ours
    else {
        unreachable!("{ours:?}");
    };
    let wanted = Next::Met {
        session,
        side: Side::B,
        with: MAC,
        message: None,
    };
    assert_eq!(theirs, wanted);
    for (turn, mac, linux) in [
        (
            0,
            br#"{"commitment":"AAAA"}"#.to_vec(),
            br#"{"commitment":"BBBB"}"#.to_vec(),
        ),
        (1, opening(MAC, "controls"), opening(LINUX, "receives")),
        (
            2,
            br#"{"accepted":"AAAA"}"#.to_vec(),
            br#"{"accepted":"BBBB"}"#.to_vec(),
        ),
    ] {
        assert_eq!(scene.heard(LINUX, turn), None);
        scene.send(MAC, turn, &mac).unwrap();
        assert_eq!(scene.send(MAC, turn, &mac), Ok(()), "said again");
        scene.send(LINUX, turn, &linux).unwrap();
        assert_eq!(scene.heard(LINUX, turn), Some(mac));
        assert_eq!(scene.heard(MAC, turn), Some(linux));
    }
    scene.send(LINUX, 3, ENTERS).unwrap();
    assert_eq!(scene.open(MAC, CONTROLS), Ok(()), "the next one can start");
    assert!(
        scene.heard(LINUX, 2).is_some(),
        "and the last word still arrives"
    );
}

#[test]
fn whoever_says_one_thing_here_and_another_there_passes_nothing() {
    let wrong = [
        opening(LINUX, "controls"),
        opening(MAC, "receives"),
        [opening(LINUX, "receives"), b"{}".to_vec()].concat(),
        String::from_utf8(opening(LINUX, "receives"))
            .unwrap()
            .replace("\"salt\"", "\"role\":\"controls\",\"salt\"")
            .into_bytes(),
        String::from_utf8(opening(LINUX, "receives"))
            .unwrap()
            .replace("\"salt\"", "\"other\":1,\"salt\"")
            .into_bytes(),
        br#"{"commitment":"AAAA"}"#.to_vec(),
        br#"{"accepted":"AAAA"}"#.to_vec(),
    ];
    for message in wrong {
        let mut scene = scene();
        scene.committed();
        let refused = scene.send(LINUX, 1, &message);
        assert_eq!(refused, Err(Refused::NotWhatWasSaid));
        assert_eq!(scene.next(MAC, 1), Err(Refused::NotOpen), "cut for both");
    }
}

#[test]
fn one_that_entered_by_code_cannot_even_open_as_the_one_that_controls() {
    let mut scene = scene();
    assert_eq!(scene.open(LINUX, CONTROLS), Err(Refused::OnlyReceives));
    assert_eq!(scene.open([9; 32], RECEIVES), Err(Refused::MayNot));
}

#[test]
fn a_third_is_told_who_the_two_are_and_breaks_nothing() {
    let mut scene = scene();
    scene.met();
    let third = scene.open(WINDOWS, CONTROLS);
    assert_eq!(third, Err(Refused::TwoOthersAreJoining([MAC, LINUX])));
    assert_eq!(scene.next(WINDOWS, 0), Err(Refused::NotOpen));
    assert_eq!(scene.send(WINDOWS, 0, b"{}"), Err(Refused::NotOpen));
    assert_eq!(scene.heard(MAC, 0), None);
}

#[test]
fn nobody_speaks_out_of_turn() {
    let mut scene = scene();
    scene.met();
    let commitment = br#"{"commitment":"AAAA"}"#;
    assert_eq!(
        scene.send(MAC, 1, &opening(MAC, "controls")),
        Err(Refused::OutOfTurn)
    );
    scene.send(MAC, 0, commitment).unwrap();
    let early = scene.send(MAC, 1, &opening(MAC, "controls"));
    assert_eq!(
        early,
        Err(Refused::OutOfTurn),
        "the other has not committed"
    );
    let changed = scene.send(MAC, 0, br#"{"commitment":"BBBB"}"#);
    assert_eq!(changed, Err(Refused::OutOfTurn));
    assert_eq!(scene.heard(LINUX, 0), Some(commitment.to_vec()));
    let long = format!(r#"{{"commitment":"{}"}}"#, "A".repeat(LONGEST_MESSAGE));
    let refused = scene.send(LINUX, 0, long.as_bytes());
    assert_eq!(refused, Err(Refused::NotWhatWasSaid));
}

#[test]
fn forgetting_or_leaving_midway_cuts_it() {
    let mut scene = scene();
    for (by, with) in [(MAC, WINDOWS), (WINDOWS, MAC)] {
        let said = scene
            .book
            .change(by, 0, |account| account.say_bridge(by, with));
        said.unwrap().unwrap();
    }
    scene.open(WINDOWS, CONTROLS).unwrap();
    scene.open(LINUX, RECEIVES).unwrap();
    let forgets = scene
        .book
        .change(MAC, 0, |account| account.forget(MAC, WINDOWS));
    forgets.unwrap().unwrap();
    assert_eq!(scene.next(LINUX, 0), Err(Refused::NotOpen));
    assert_eq!(scene.open(WINDOWS, CONTROLS), Err(Refused::MayNot));
    scene.met();
    scene.book.leave(LINUX, 0).unwrap();
    assert_eq!(scene.next(MAC, 0), Err(Refused::NotOpen));
}

#[test]
fn it_ends_when_someone_gives_up_goes_quiet_or_takes_too_long() {
    let mut scene = scene();
    scene.met();
    scene.meetings.leave(&scene.book, LINUX);
    assert_eq!(scene.next(MAC, 0), Err(Refused::NotOpen));
    scene.open(THIEF, CONTROLS).unwrap();
    scene.now += QUIET;
    scene.open(MAC, CONTROLS).unwrap();
    assert_eq!(
        scene.next(MAC, 0),
        Ok(Next::Waiting),
        "the quiet one is gone"
    );
    scene.open(LINUX, RECEIVES).unwrap();
    scene.now += LASTS;
    assert_eq!(scene.next(MAC, 0), Err(Refused::NotOpen));
    assert_eq!(scene.open(WINDOWS, CONTROLS), Ok(()));
}

#[test]
fn two_that_join_again_and_again_never_shut_the_others_out() {
    let mut scene = scene();
    for _ in 0..50 {
        scene.open(THIEF, RECEIVES).unwrap();
        scene.open(LINUX, RECEIVES).unwrap();
        for (turn, thief, linux) in [
            (
                0,
                br#"{"commitment":"AAAA"}"#.to_vec(),
                br#"{"commitment":"AAAA"}"#.to_vec(),
            ),
            (1, opening(THIEF, "receives"), opening(LINUX, "receives")),
            (
                2,
                br#"{"accepted":"AAAA"}"#.to_vec(),
                br#"{"accepted":"AAAA"}"#.to_vec(),
            ),
        ] {
            scene.send(THIEF, turn, &thief).unwrap();
            scene.send(LINUX, turn, &linux).unwrap();
        }
    }
    assert_eq!(scene.meetings.rooms[&ACCOUNT].meetings.len(), 1);
    assert_eq!(scene.open(MAC, CONTROLS), Ok(()));
    assert_eq!(scene.open(WINDOWS, CONTROLS), Ok(()));
    assert!(matches!(
        scene.next(MAC, 0),
        Ok(Next::Met { with: WINDOWS, .. })
    ));
}
