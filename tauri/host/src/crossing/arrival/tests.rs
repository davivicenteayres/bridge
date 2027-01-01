use std::sync::atomic::{AtomicU64, Ordering};

use super::*;
use crate::crossing::bundle::{Total, pack, total_of, weigh};
use crate::crossing::home::folder_name;
use crate::crossing::ledger::Fate;

const MAC: MachineId = MachineId::new([1; 32]);
const AGENT: &str = "4c86d518-b982-4015-a022-6f47f914e501";

struct Place(PathBuf);

impl Place {
    fn new() -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("bridge-host-arrival-{}-{number}", std::process::id());
        let place = Self(std::env::temp_dir().join(name));
        for folder in ["docs", "there/beside"] {
            fs::create_dir_all(place.at(folder)).unwrap();
        }
        place
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.join(path)
    }

    fn open(&self) -> Arrivals {
        let home = Home::at(self.at("projects"));
        Arrivals::open(&self.at("crossings"), home, 200).unwrap()
    }

    fn talk(&self) -> PathBuf {
        let name = folder_name(&self.at("docs")).unwrap();
        let folder = self.at("projects").join(name);
        fs::create_dir_all(&folder).unwrap();
        folder.join(format!("{AGENT}.jsonl"))
    }

    fn says(&self) -> Option<String> {
        fs::read_to_string(self.talk()).ok()
    }

    fn receives(&self, arrivals: &Arrivals, id: &CrossingId, text: &str) {
        let bundle = self.at("bundle");
        drop(fs::remove_file(&bundle));
        fs::write(self.at("there/talk"), text).unwrap();
        let total = pack(
            &self.at("there/talk"),
            &self.at("there/beside"),
            None,
            &bundle,
        )
        .unwrap();
        let ledger = arrivals.ledger();
        let parts = ledger.receive(id, MAC, AGENT, total, None, 100).unwrap();
        parts.add(0, &fs::read(&bundle).unwrap()).unwrap();
        arrivals.prepare(id, MAC).unwrap();
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn id(digit: char) -> CrossingId {
    CrossingId::new(&digit.to_string().repeat(32)).unwrap()
}

#[test]
fn what_an_agent_wrote_after_waking_is_never_taken_back() {
    let place = Place::new();
    fs::write(place.talk(), "a\n").unwrap();
    let arrivals = place.open();
    place.receives(&arrivals, &id('a'), "a\nb\n");
    arrivals
        .land(&id('a'), MAC, &place.at("docs"), 101)
        .unwrap();
    fs::write(place.talk(), "a\nb\nc\n").unwrap();
    drop(arrivals);
    let arrivals = place.open();
    assert_eq!(place.says().unwrap(), "a\nb\nc\n");
    let again = arrivals.land(&id('a'), MAC, &place.at("docs"), 201);
    assert!(matches!(again, Err(ArrivalError::NotReady)));
    let fate = arrivals.fate(&id('a'), MAC, AGENT, 202).unwrap();
    assert_eq!(fate, Fate::Arrived);
    drop(arrivals);
    place.open();
    assert_eq!(place.says().unwrap(), "a\nb\nc\n");
}

#[test]
fn one_that_did_not_wake_keeps_the_talk_it_brought() {
    let place = Place::new();
    let arrivals = place.open();
    place.receives(&arrivals, &id('a'), "a\nb\n");
    arrivals
        .land(&id('a'), MAC, &place.at("docs"), 101)
        .unwrap();
    arrivals.landed(&id('a'), MAC, true, 102).unwrap();
    drop(arrivals);
    let arrivals = place.open();
    assert_eq!(place.says().unwrap(), "a\nb\n");
    let folder = arrivals.ledger().folder_of(&id('a'));
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
}

#[test]
fn closing_between_placing_and_waking_puts_the_old_talk_back() {
    let place = Place::new();
    fs::write(place.talk(), "a\n").unwrap();
    for is_dead in [false, true] {
        let arrivals = place.open();
        let id = id(if is_dead { 'b' } else { 'a' });
        place.receives(&arrivals, &id, "a\nb\n");
        let folder = arrivals.ledger().folder_of(&id);
        let talk = TalkId::new(AGENT).unwrap();
        let unpacked = folder.join(UNPACKED);
        let docs = place.at("docs");
        arrivals
            .home()
            .place(&talk, &docs, &unpacked, &folder, None)
            .unwrap();
        assert_eq!(place.says().unwrap(), "a\nb\n");
        if is_dead {
            arrivals.fate(&id, MAC, AGENT, 101).unwrap();
        }
        drop(arrivals);
        let arrivals = place.open();
        assert_eq!(place.says().unwrap(), "a\n");
        arrivals.fate(&id, MAC, AGENT, 201).unwrap();
        let late = arrivals.land(&id, MAC, &docs, 202);
        assert!(matches!(late, Err(ArrivalError::NotReady)));
        assert_eq!(place.says().unwrap(), "a\n");
    }
}

#[test]
fn landing_and_never_arrives_agree_on_which_talk_stays() {
    let place = Place::new();
    for number in 0..40_u32 {
        fs::write(place.talk(), "a\n").unwrap();
        let arrivals = place.open();
        let id = CrossingId::new(&format!("{number:032x}")).unwrap();
        place.receives(&arrivals, &id, "a\nb\n");
        let docs = place.at("docs");
        let gate = std::sync::Barrier::new(2);
        let (landed, fate) = std::thread::scope(|scope| {
            let landing = scope.spawn(|| {
                gate.wait();
                arrivals.land(&id, MAC, &docs, 101).is_ok()
            });
            let fate = scope.spawn(|| {
                gate.wait();
                std::thread::sleep(std::time::Duration::from_micros(u64::from(number) * 50));
                arrivals.fate(&id, MAC, AGENT, 101).unwrap()
            });
            (landing.join().unwrap(), fate.join().unwrap())
        });
        assert_eq!(landed, fate == Fate::Arrived);
        let stays = if landed { "a\nb\n" } else { "a\n" };
        assert_eq!(place.says().unwrap(), stays);
        if landed {
            arrivals.landed(&id, MAC, false, 102).unwrap();
        }
    }
}

#[test]
fn a_talk_is_weighed_the_same_with_and_without_a_file() {
    let place = Place::new();
    let (talk, beside) = (place.at("there/talk"), place.at("there/beside"));
    fs::write(&talk, "a\n").unwrap();
    fs::write(beside.join("a.txt"), "x").unwrap();
    let packed = pack(&talk, &beside, None, &place.at("bundle")).unwrap();
    assert_eq!(weigh(&talk, &beside, None).unwrap(), packed);
    assert_eq!(total_of(&place.at("bundle")).unwrap(), packed);
    fs::write(&talk, "a\nb\n").unwrap();
    let later: Total = weigh(&talk, &beside, None).unwrap();
    assert_ne!(later, packed);
}

#[test]
fn a_computer_that_cannot_take_the_talk_says_it_before_anything_moves() {
    let place = Place::new();
    let arrivals = place.open();
    let crossings = place.at("crossings");
    arrivals
        .home()
        .can_take(&place.at("docs"), &crossings)
        .unwrap();
    assert_eq!(fs::read_dir(place.at("projects")).unwrap().count(), 0);
    let long = place.at(&"a".repeat(201));
    fs::create_dir_all(&long).unwrap();
    let told = arrivals.home().can_take(&long, &crossings);
    assert!(matches!(told, Err(HomeError::FolderName)));
}

#[test]
fn landing_twice_at_once_wakes_one_and_keeps_its_talk() {
    let place = Place::new();
    for number in 0..40_u32 {
        fs::write(place.talk(), "a\n").unwrap();
        let arrivals = place.open();
        let id = CrossingId::new(&format!("{number:032x}")).unwrap();
        place.receives(&arrivals, &id, "a\nb\n");
        let docs = place.at("docs");
        let gate = std::sync::Barrier::new(2);
        let land = &|late: u32| {
            gate.wait();
            std::thread::sleep(std::time::Duration::from_micros(500) * late);
            matches!(arrivals.land(&id, MAC, &docs, 101), Ok(Landed::Wake(..)))
        };
        let woke = std::thread::scope(|scope| {
            let both = [0, number].map(|late| scope.spawn(move || land(late)));
            both.map(|one| usize::from(one.join().unwrap()))
        });
        assert_eq!(woke.iter().sum::<usize>(), 1);
        assert_eq!(place.says().unwrap(), "a\nb\n");
        arrivals.landed(&id, MAC, false, 102).unwrap();
    }
}

#[test]
fn a_crossing_that_ends_leaves_no_open_talk_on_the_disk() {
    let place = Place::new();
    let arrivals = place.open();
    let old = 100 + crate::crossing::ledger::PARTS_LIFE_SECONDS;
    let ends: [&dyn Fn(&CrossingId); 4] = [
        &|id| {
            let fate = arrivals.fate(id, MAC, AGENT, 101).unwrap();
            assert_eq!(fate, Fate::NeverArrives);
        },
        &|_| arrivals.sweep(old).unwrap(),
        &|_| arrivals.stop_receiving(MAC, 101).unwrap(),
        &|_| arrivals.forget(MAC, 101).unwrap(),
    ];
    for (end, digit) in ends.iter().zip(['a', 'b', 'c', 'd']) {
        place.receives(&arrivals, &id(digit), "a\n");
        let folder = arrivals.ledger().folder_of(&id(digit));
        arrivals.sweep(101).unwrap();
        assert!(folder.join(UNPACKED).is_dir());
        end(&id(digit));
        assert_eq!(fs::read_dir(folder).unwrap().count(), 1, "{digit}");
        assert!(arrivals.prepare(&id(digit), MAC).is_err());
    }
}

#[test]
fn waking_written_with_an_error_ends_asleep_and_frees_the_way() {
    let place = Place::new();
    let arrivals = place.open();
    place.receives(&arrivals, &id('a'), "a\n");
    arrivals
        .land(&id('a'), MAC, &place.at("docs"), 101)
        .unwrap();
    let told = arrivals.not_woken(&id('a'), MAC, LedgerError::Disk, 102);
    assert_eq!(told.unwrap(), Landed::StaysAsleep);
    let known = arrivals.ledger().get(&id('a')).unwrap().unwrap();
    assert!(known.phase == Phase::Arrived && known.is_asleep);
    assert_eq!(place.says().unwrap(), "a\n");
    place.receives(&arrivals, &id('b'), "a\nb\n");
}

#[test]
fn a_placement_nobody_can_read_holds_only_itself_until_the_person_sets_it_aside() {
    let place = Place::new();
    let (broken, whole) = (id('a'), id('b'));
    let arrivals = place.open();
    arrivals.fate(&whole, MAC, AGENT, 100).unwrap();
    place.receives(&arrivals, &broken, "a\n");
    let folder = arrivals.ledger().folder_of(&broken);
    drop(arrivals);
    let record = folder.join("placing.json");
    fs::write(&record, "{").unwrap();
    fs::write(folder.join("before.jsonl"), "a\n").unwrap();
    for _ in 0..2 {
        let ledger = place.open();
        let ledger = ledger.ledger();
        assert_eq!(ledger.unreadable(), Ok(1));
        assert!(ledger.all().is_err() && ledger.get(&broken).is_err());
        assert!(ledger.get(&whole).unwrap().is_some());
    }
    let good = fs::read(&record).unwrap();
    fs::remove_file(&record).unwrap();
    assert_eq!(place.open().ledger().unreadable(), Ok(0));
    fs::write(&record, good).unwrap();
    let arrivals = place.open();
    assert_eq!(arrivals.ledger().set_unreadable_aside(), Ok(1));
    assert_eq!(arrivals.ledger().all().unwrap().len(), 1);
    let aside = folder.with_file_name(format!(
        "unreadable-{}",
        folder.file_name().unwrap().to_str().unwrap()
    ));
    assert_eq!(
        fs::read_to_string(aside.join("before.jsonl")).unwrap(),
        "a\n"
    );
}
