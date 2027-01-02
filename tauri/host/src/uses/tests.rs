use std::sync::atomic::{AtomicU64, Ordering};

use super::*;
use crate::crossing::bundle::Total;
use crate::crossing::ledger::{CrossingId, Landing};
use crate::frozen;
use crate::hands::{AgentKind, Taking, Why};
use crate::order::Base64Bytes;
use crate::roster::tests::Folder;

const ONE: MachineId = MachineId::new([1; 32]);
const TWO: MachineId = MachineId::new([2; 32]);
const NOW: u64 = 1_798_000_000 / DAY * DAY;

fn at(folder: &Folder, clock: &Arc<AtomicU64>) -> Arc<Uses> {
    let clock = Arc::clone(clock);
    Uses::at(&folder.0, Box::new(move || clock.load(Ordering::Relaxed)))
}

fn place() -> (Folder, Arc<AtomicU64>) {
    let folder = Folder::new();
    fs::create_dir(&folder.0).unwrap();
    (folder, Arc::new(AtomicU64::new(NOW)))
}

fn uses(one: &Uses, what: What, went: Went) {
    let begun = one.begins(ONE, Some("Sala".to_owned()), what, Road::Direct);
    one.ends(begun, went);
}

fn of(all: &[Used], machine: MachineId) -> Used {
    let found = all.iter().find(|it| it.machine == machine);
    found.unwrap().clone()
}

#[test]
fn what_is_asked_again_in_a_day_is_one_line_with_the_first_and_the_last() {
    let (folder, clock) = place();
    let kept = at(&folder, &clock);
    for second in 0..50 {
        clock.store(NOW + second, Ordering::Relaxed);
        uses(&kept, What::Wrote, Went::Done);
    }
    clock.store(NOW + DAY, Ordering::Relaxed);
    uses(&kept, What::Wrote, Went::Done);
    uses(&kept, What::Stopped, Went::NotDone);
    let again = of(&at(&folder, &clock).all(), ONE);
    assert_eq!(again, of(&kept.all(), ONE));
    let times: Vec<_> = again
        .times
        .iter()
        .map(|it| (it.what, it.went, it.first, it.last, it.count))
        .collect();
    let next = NOW + DAY;
    assert!(times.contains(&(What::Wrote, Went::Done, next, next, 1)));
    assert!(times.contains(&(What::Stopped, Went::NotDone, next, next, 1)));
    assert_eq!(
        times.last(),
        Some(&(What::Wrote, Went::Done, NOW, NOW + 49, 50))
    );
    assert_eq!((times.len(), again.cut, again.lost), (3, None, None));
}

#[test]
fn what_was_going_on_when_the_bridge_fell_stays_written() {
    let (folder, clock) = place();
    let kept = at(&folder, &clock);
    let _never_ends = kept.begins(ONE, None, What::Opened, Road::Internet);
    let again = of(&at(&folder, &clock).all(), ONE);
    assert_eq!((again.times[0].went, again.times.len()), (Went::Unknown, 1));
    assert_eq!(again.times[0].road, Road::Internet);
    assert!(!again.owes_notice);
}

#[test]
fn a_busy_computer_never_pushes_out_what_another_did_and_says_it_was_cut() {
    let (folder, clock) = place();
    let kept = at(&folder, &clock);
    kept.refused(TWO, None, What::Took, Road::Internet);
    let whats = [
        What::Opened,
        What::Stopped,
        What::Wrote,
        What::Took,
        What::Brought,
        What::SawCode,
    ];
    for day in 0..85 {
        clock.store(NOW + day * DAY, Ordering::Relaxed);
        for what in whats {
            kept.refused(ONE, None, what, Road::Direct);
        }
    }
    let all = kept.all();
    assert_eq!(of(&all, ONE).times.len(), MOST_LINES);
    assert_eq!(of(&all, ONE).cut, Some(NOW + 18 * DAY));
    assert_eq!((of(&all, TWO).times.len(), of(&all, TWO).cut), (1, None));
    clock.store(NOW + 91 * DAY, Ordering::Relaxed);
    let later = at(&folder, &clock).all();
    assert!(later.iter().all(|it| it.machine != TWO));
    assert!(!folder.0.join(FOLDER).join(file_of(TWO)).exists());
}

#[test]
fn a_list_with_holes_says_so() {
    let (folder, clock) = place();
    fs::create_dir(folder.0.join(FOLDER)).unwrap();
    let file = |machine| folder.0.join(FOLDER).join(file_of(machine));
    fs::write(file(ONE), br#"{"format":9}"#).unwrap();
    fs::create_dir(file(TWO)).unwrap();
    let kept = at(&folder, &clock);
    let all = kept.all();
    assert_eq!(of(&all, ONE).unread, Some(NOW));
    assert_eq!(of(&all, TWO).lost, Some(NOW));
    kept.refused(TWO, None, What::Wrote, Road::Direct);
    assert_eq!(of(&kept.all(), TWO).times.len(), 1);
    clock.store(NOW + 5, Ordering::Relaxed);
    assert_eq!(of(&at(&folder, &clock).all(), ONE).unread, Some(NOW));
}

#[test]
fn a_use_that_did_not_reach_the_disk_is_told_when_the_disk_is_back() {
    let (folder, clock) = place();
    let inside = folder.0.join(FOLDER);
    fs::write(&inside, b"in the way").unwrap();
    let kept = at(&folder, &clock);
    uses(&kept, What::Wrote, Went::Done);
    assert_eq!(of(&kept.all(), ONE).lost, Some(NOW));
    fs::remove_file(&inside).unwrap();
    uses(&kept, What::Stopped, Went::Done);
    let again = of(&at(&folder, &clock).all(), ONE);
    assert_eq!((again.times.len(), again.lost), (2, Some(NOW)));
}

#[test]
fn a_notice_is_owed_the_first_time_and_then_once_a_day() {
    let (folder, clock) = place();
    let kept = at(&folder, &clock);
    let owes = |kept: &Uses| of(&kept.all(), ONE).owes_notice;
    kept.told(ONE);
    assert!(kept.all().is_empty());
    uses(&kept, What::SawCode, Went::Done);
    uses(&kept, What::Wrote, Went::NotDone);
    kept.refused(ONE, None, What::Wrote, Road::Direct);
    assert!(!owes(&kept));
    uses(&kept, What::Wrote, Went::Done);
    assert!(owes(&kept) && owes(&at(&folder, &clock)));
    kept.told(ONE);
    clock.store(NOW + 60, Ordering::Relaxed);
    uses(&kept, What::Wrote, Went::Done);
    assert!(!owes(&kept) && !owes(&at(&folder, &clock)));
    clock.store(NOW + DAY, Ordering::Relaxed);
    assert!(owes(&kept));
    kept.told(ONE);
    clock.store(NOW + 3 * DAY, Ordering::Relaxed);
    assert!(!owes(&kept));
}

#[test]
fn a_use_has_no_words_of_the_person() {
    let (folder, clock) = place();
    let kept = at(&folder, &clock);
    uses(&kept, What::Wrote, Went::Done);
    let written = fs::read_to_string(folder.0.join(FOLDER).join(file_of(ONE))).unwrap();
    let expected = r#"{"name":"Sala","times":[{"what":"wrote","road":"direct","went":"done","first":1797984000,"last":1797984000,"count":1}],"cut":null,"lost":null,"unread":null,"told":null}"#;
    assert_eq!(written, expected);
}

#[test]
fn a_move_says_which_way_and_looking_at_the_list_is_no_use() {
    let taking = Moving::Take(Taking {
        crossing: CrossingId::new(&"a".repeat(32)).unwrap(),
        agent: "one".to_owned(),
        total: Total {
            bytes: 1,
            sha256: Base64Bytes([3; 32]),
        },
        landing: Landing {
            kind: AgentKind::Claude,
            name: "docs-1".to_owned(),
            preset: "docs".to_owned(),
            project: None,
            creates: false,
            through: None,
        },
    });
    let taking = serde_json::to_string(&taking).unwrap();
    assert_eq!(What::of(Action::Move, &taking), Some(What::Brought));
    assert_eq!(What::of(Action::Move, "?"), Some(What::Took));
    for action in [Action::See, Action::Agents, Action::Follow] {
        assert_eq!(What::of(action, ""), None);
    }
    assert_eq!(Went::of(&Outcome::NotDone(Why::Failed)), Went::NotDone);
}

#[test]
fn the_uses_kept_by_every_earlier_bridge_still_read() {
    let now = Kept {
        name: Some("Sala".to_owned()),
        times: vec![Times {
            what: What::Wrote,
            road: Road::Direct,
            went: Went::Done,
            first: 1_798_000_000,
            last: 1_798_000_060,
            count: 2,
        }],
        cut: Some(1_797_000_000),
        lost: Some(1_797_000_001),
        unread: Some(1_797_000_002),
        told: Some(1_798_000_000),
    };
    frozen::still_reads("uses", &now);
    let (whats, roads) = (frozen::words::<What>(), frozen::words::<Road>());
    let words = [
        ("what", whats),
        ("road", roads),
        ("went", frozen::words::<Went>()),
    ];
    frozen::still_says("uses-words", &words);
}

#[test]
fn a_terminal_tells_who_did_what_and_what_is_missing() {
    let (folder, clock) = place();
    assert_eq!(
        lines(&read(&folder.0, NOW), NOW),
        ["Nenhum outro computador usou este nos últimos 90 dias."]
    );
    let kept = at(&folder, &clock);
    uses(&kept, What::Wrote, Went::Done);
    uses(&kept, What::Wrote, Went::Done);
    clock.store(NOW + 3600, Ordering::Relaxed);
    kept.refused(ONE, None, What::Opened, Road::Internet);
    fs::write(folder.0.join(FOLDER).join(file_of(TWO)), b"{").unwrap();
    let told = lines(&read(&folder.0, NOW + 7200), NOW + 7200);
    let expected = [
        "O que Sala fez neste computador",
        "  há 1 h · Abriu um agente · pela internet · recusado",
        "  há 2 h · Enviou uma mensagem · direto · feito · 2 vezes",
        "O que um computador (0202020202) fez neste computador",
        "  Falta o que havia antes: a Bridge não conseguiu ler a lista agora, e começou outra.",
        "Esta lista fica só neste computador, por 90 dias.",
    ];
    assert_eq!(told, expected);
    assert_eq!(
        fs::read(folder.0.join(FOLDER).join(file_of(TWO))).unwrap(),
        b"{"
    );
}
