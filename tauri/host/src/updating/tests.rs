use std::cell::{Cell, RefCell};

use super::*;
use crate::roster::tests::Folder;

const OLD_UNIT: &str = "unit of the old\n";
const NEW_UNIT: &str = "unit of the new\n";
const STEPS: [Step; 8] = [
    Step::Copied,
    Step::Stopped,
    Step::KeptBefore,
    Step::Noted,
    Step::UnitWritten,
    Step::Swapped,
    Step::Started,
    Step::NoteGone,
];

struct Machine {
    places: Places,
    downloads: PathBuf,
    cut: Cell<Option<Step>>,
    runs: RefCell<Option<String>>,
    crossing: Cell<bool>,
    began_since: Cell<bool>,
    writes_and_fails: Cell<bool>,
    _folder: Folder,
}

impl Machine {
    fn empty() -> Self {
        let folder = Folder::new();
        let at = |name: &str| folder.0.join(name);
        let places = Places {
            programs: at("bin"),
            unit: at("units").join("bridge-host.service"),
            ours: at("ours"),
        };
        fs::create_dir_all(places.ours.join(RECORDS)).unwrap();
        fs::write(places.ours.join(RECORDS).join("computers.json"), "list").unwrap();
        let downloads = at("downloads");
        fs::create_dir_all(&downloads).unwrap();
        Self {
            places,
            downloads,
            cut: Cell::new(None),
            runs: RefCell::new(None),
            crossing: Cell::new(false),
            began_since: Cell::new(false),
            writes_and_fails: Cell::new(false),
            _folder: folder,
        }
    }

    fn with_the_old() -> Self {
        let machine = Self::empty();
        assert_eq!(machine.installs("old", OLD_UNIT), Ok(Done::Installed));
        machine
    }

    fn installs(&self, content: &str, unit: &str) -> Result<Done, Refused> {
        let from = self.downloads.join(PROGRAM);
        fs::write(&from, content).unwrap();
        install(self, &self.places, &from, unit)
    }

    fn here(&self) -> String {
        fs::read_to_string(self.places.program()).unwrap_or_default()
    }

    fn list(&self) -> PathBuf {
        self.places.ours.join(RECORDS).join("computers.json")
    }

    fn loses_power(&self) {
        self.runs.replace(None);
        self.cut.set(None);
        if self.places.unit.exists() {
            self.starts();
        }
    }

    fn is_clean(&self) {
        for left in [self.places.before(), self.places.note()] {
            assert!(!left.exists(), "{}", left.display());
        }
    }
}

impl World for Machine {
    fn looks_at(&self, program: &Path) -> Result<(), Refused> {
        match fs::read_to_string(program).unwrap().as_str() {
            "blind" => Err(Refused::DoesNotRead),
            "older" => Err(Refused::Older),
            _ => Ok(()),
        }
    }

    fn closes_the_door(&self) -> Result<(), Refused> {
        if self.crossing.get() {
            return Err(Refused::Crossing);
        }
        Ok(())
    }

    fn stops(&self) -> bool {
        self.runs.replace(None);
        true
    }

    fn is_still_free(&self) -> Result<(), Refused> {
        let is_free = !self.began_since.get();
        is_free.then_some(()).ok_or(Refused::Crossing)
    }

    fn starts(&self) -> bool {
        let program = self.here();
        if program.starts_with("broken") {
            if self.writes_and_fails.get() {
                fs::write(self.list(), "written by the new").unwrap();
            }
            return true;
        }
        let mine = sum_of(&self.places.program()).unwrap();
        if is_halfway(&self.places, &self.places.program()) {
            it_opened(&self.places).unwrap();
        }
        self.runs.replace(Some(mine));
        true
    }

    fn answers(&self, sum: &str) -> bool {
        self.runs.borrow().as_deref() == Some(sum)
    }

    fn runs(&self, sum: &str) -> bool {
        self.answers(sum)
    }

    fn goes_on_after(&self, step: Step) -> bool {
        self.cut.get() != Some(step)
    }
}

#[test]
fn the_first_time_it_stays_in_its_place_even_without_the_download() {
    let machine = Machine::with_the_old();
    fs::remove_dir_all(&machine.downloads).unwrap();
    assert_eq!(machine.here(), "old");
    assert!(machine.runs.borrow().is_some());
    machine.is_clean();
}

#[test]
fn a_first_time_cut_midway_ends_well_the_next_time() {
    for step in [Step::Copied, Step::Swapped, Step::UnitWritten] {
        let machine = Machine::empty();
        machine.cut.set(Some(step));
        assert_eq!(machine.installs("old", OLD_UNIT), Err(Refused::Cut));
        machine.loses_power();
        assert!(machine.installs("old", OLD_UNIT).is_ok(), "{step:?}");
        assert_eq!(machine.here(), "old");
        assert!(machine.runs.borrow().is_some());
    }
}

fn first_times_that_did_not_end() -> Vec<(&'static str, Machine)> {
    let cut = [Step::Swapped, Step::UnitWritten].map(|step| {
        let machine = Machine::empty();
        machine.cut.set(Some(step));
        assert_eq!(machine.installs("old", OLD_UNIT), Err(Refused::Cut));
        machine.loses_power();
        ("cut", machine)
    });
    let machine = Machine::empty();
    assert_eq!(machine.installs("broken", OLD_UNIT), Err(Refused::System));
    let by_hand = Machine::empty();
    fs::create_dir_all(&by_hand.places.programs).unwrap();
    fs::write(by_hand.places.program(), "broken").unwrap();
    assert_eq!(by_hand.installs("broken", OLD_UNIT), Err(Refused::System));
    let mut all = Vec::from(cut);
    all.extend([("did not open", machine), ("by hand", by_hand)]);
    all
}

#[test]
fn a_first_time_that_did_not_end_lets_another_version_in() {
    for (why, machine) in first_times_that_did_not_end() {
        assert_eq!(
            machine.installs("new", NEW_UNIT),
            Ok(Done::Installed),
            "{why}"
        );
        assert_eq!(machine.here(), "new", "{why}");
        let unit = fs::read_to_string(&machine.places.unit).unwrap();
        assert_eq!(unit, NEW_UNIT, "{why}");
        assert!(machine.runs.borrow().is_some(), "{why}");
        machine.is_clean();
    }
}

#[test]
fn a_first_time_that_did_not_end_is_taken_out_whole() {
    for (why, machine) in first_times_that_did_not_end() {
        assert_eq!(remove(&machine.places), Ok(true), "{why}");
        assert_eq!(fs::read_dir(&machine.places.programs).unwrap().count(), 0);
        assert!(!machine.places.ours.join(INSTALLED).exists(), "{why}");
    }
}

#[test]
fn another_version_cut_over_a_first_time_that_did_not_end_is_still_ours() {
    for step in [Step::Copied, Step::Swapped, Step::UnitWritten] {
        for (why, machine) in first_times_that_did_not_end() {
            machine.cut.set(Some(step));
            assert_eq!(machine.installs("new", NEW_UNIT), Err(Refused::Cut));
            machine.loses_power();
            let third = machine.installs("third", NEW_UNIT);
            assert_eq!(third, Ok(Done::Installed), "{why} {step:?}");
            assert_eq!(machine.here(), "third", "{why} {step:?}");
        }
    }
}

#[test]
fn whatever_the_step_a_power_cut_leaves_a_whole_program_open() {
    for step in STEPS {
        let machine = Machine::with_the_old();
        machine.cut.set(Some(step));
        assert_eq!(machine.installs("new", NEW_UNIT), Err(Refused::Cut));
        machine.loses_power();
        let is_in = matches!(step, Step::Swapped | Step::Started | Step::NoteGone);
        assert_eq!(
            machine.here(),
            if is_in { "new" } else { "old" },
            "{step:?}"
        );
        assert!(machine.runs.borrow().is_some(), "{step:?}");
        if is_in {
            let unit = fs::read_to_string(&machine.places.unit).unwrap();
            assert_eq!(unit, NEW_UNIT, "the new never opens with the old unit");
        }
        fs::write(machine.list(), "changed by who opened").unwrap();
        assert!(machine.installs("new", NEW_UNIT).is_ok(), "{step:?}");
        assert_eq!(machine.here(), "new", "{step:?}");
        machine.is_clean();
    }
}

#[test]
fn whatever_the_step_another_version_still_gets_in_afterwards() {
    for step in STEPS {
        let machine = Machine::with_the_old();
        machine.cut.set(Some(step));
        assert_eq!(machine.installs("new", NEW_UNIT), Err(Refused::Cut));
        machine.loses_power();
        let told = machine.installs("newer", NEW_UNIT);
        assert_eq!(told, Ok(Done::Installed), "{step:?}");
        assert_eq!(machine.here(), "newer", "{step:?}");
        machine.is_clean();
    }
}

#[test]
fn a_new_one_that_does_not_open_gives_its_place_back() {
    let machine = Machine::with_the_old();
    assert_eq!(machine.installs("broken", NEW_UNIT), Ok(Done::WentBack));
    assert_eq!(machine.here(), "old");
    let unit = fs::read_to_string(&machine.places.unit).unwrap();
    assert_eq!(unit, OLD_UNIT);
    assert!(machine.runs.borrow().is_some());
    machine.is_clean();
}

#[test]
fn a_new_one_that_wrote_before_failing_stays_and_says_so() {
    let machine = Machine::with_the_old();
    machine.writes_and_fails.set(true);
    let told = machine.installs("broken", NEW_UNIT);
    assert_eq!(told, Err(Refused::NewStaysClosed));
    assert_eq!(machine.here(), "broken");
    assert!(machine.places.before().exists());
}

#[test]
fn a_power_cut_while_going_back_ends_with_the_old() {
    for step in [Step::PutBack, Step::UnitPutBack] {
        let machine = Machine::with_the_old();
        machine.cut.set(Some(step));
        assert_eq!(machine.installs("broken", NEW_UNIT), Err(Refused::Cut));
        machine.loses_power();
        assert_eq!(machine.here(), "old", "{step:?}");
        assert!(machine.runs.borrow().is_some(), "{step:?}");
        assert_eq!(machine.installs("new", NEW_UNIT), Ok(Done::Installed));
        machine.is_clean();
    }
}

#[test]
fn a_third_one_never_takes_the_place_of_the_last_that_opened() {
    let machine = Machine::with_the_old();
    machine.cut.set(Some(Step::Swapped));
    assert_eq!(machine.installs("broken", NEW_UNIT), Err(Refused::Cut));
    machine.loses_power();
    assert_eq!(machine.installs("broken too", NEW_UNIT), Ok(Done::WentBack));
    assert_eq!(machine.here(), "old");
    assert!(machine.runs.borrow().is_some());
}

#[test]
fn a_kept_program_that_is_not_whole_is_never_put_back() {
    let machine = Machine::with_the_old();
    machine.cut.set(Some(Step::Swapped));
    assert_eq!(machine.installs("broken", NEW_UNIT), Err(Refused::Cut));
    machine.loses_power();
    fs::write(machine.places.before(), "torn").unwrap();
    let told = machine.installs("broken", NEW_UNIT);
    assert_eq!(told, Err(Refused::NewStaysClosed));
    assert_eq!(machine.here(), "broken");
}

#[test]
fn what_it_refuses_leaves_the_old_open_and_untouched() {
    let machine = Machine::with_the_old();
    for (content, why) in [("blind", Refused::DoesNotRead), ("older", Refused::Older)] {
        assert_eq!(machine.installs(content, NEW_UNIT), Err(why));
    }
    machine.crossing.set(true);
    assert_eq!(machine.installs("new", NEW_UNIT), Err(Refused::Crossing));
    assert_eq!(machine.here(), "old");
    assert!(machine.runs.borrow().is_some());
}

#[test]
fn one_that_began_before_it_stopped_reopens_the_old() {
    let machine = Machine::with_the_old();
    machine.began_since.set(true);
    for content in ["new", "old"] {
        assert_eq!(
            machine.installs(content, NEW_UNIT),
            Err(Refused::Crossing),
            "{content}"
        );
        assert_eq!(machine.here(), "old");
        assert!(machine.runs.borrow().is_some(), "{content}");
    }
}

#[test]
fn a_disk_that_refuses_after_the_note_still_reopens_the_old() {
    let machine = Machine::with_the_old();
    let units = machine.places.unit.parent().unwrap();
    let may = |mode| fs::set_permissions(units, fs::Permissions::from_mode(mode)).unwrap();
    may(0o500);
    let told = machine.installs("new", NEW_UNIT);
    may(0o700);
    assert_eq!(told, Err(Refused::NotWritten));
    assert_eq!(machine.here(), "old");
    assert!(machine.runs.borrow().is_some());
    assert!(!machine.places.note().exists());
    assert_eq!(machine.installs("new", NEW_UNIT), Ok(Done::Installed));
    machine.is_clean();
}

#[test]
fn the_same_program_with_a_disk_that_refuses_its_service_reopens_too() {
    let machine = Machine::with_the_old();
    let units = machine.places.unit.parent().unwrap();
    let may = |mode| fs::set_permissions(units, fs::Permissions::from_mode(mode)).unwrap();
    may(0o500);
    let told = machine.installs("old", NEW_UNIT);
    may(0o700);
    assert_eq!(told, Err(Refused::NotWritten));
    assert!(machine.runs.borrow().is_some());
}

#[test]
fn with_no_service_yet_what_is_kept_is_still_looked_at() {
    let machine = Machine::empty();
    machine.began_since.set(true);
    assert_eq!(machine.installs("new", NEW_UNIT), Err(Refused::Crossing));
    assert!(!machine.places.unit.exists());
}

#[test]
fn a_program_that_is_not_ours_is_left_alone() {
    let machine = Machine::empty();
    fs::create_dir_all(&machine.places.programs).unwrap();
    fs::write(machine.places.program(), "of someone else").unwrap();
    assert_eq!(machine.installs("new", NEW_UNIT), Err(Refused::NotOurs));
    assert_eq!(remove(&machine.places), Ok(false));
    assert_eq!(machine.here(), "of someone else");
}

#[test]
fn one_copied_there_by_hand_is_taken_as_ours() {
    let machine = Machine::empty();
    fs::create_dir_all(&machine.places.programs).unwrap();
    fs::write(machine.places.program(), "old").unwrap();
    assert_eq!(machine.installs("old", OLD_UNIT), Ok(Done::Installed));
    assert_eq!(machine.installs("new", NEW_UNIT), Ok(Done::Installed));
    assert_eq!(machine.here(), "new");
}

#[test]
fn two_at_the_same_time_do_not_mix() {
    let machine = Machine::with_the_old();
    let first = File::create(machine.places.ours.join(LOCK)).unwrap();
    first.lock().unwrap();
    assert_eq!(machine.installs("new", NEW_UNIT), Err(Refused::Busy));
    assert_eq!(machine.here(), "old");
}

#[test]
fn removing_takes_everything_of_ours_whatever_was_left_midway() {
    for step in STEPS {
        let machine = Machine::with_the_old();
        machine.cut.set(Some(step));
        assert_eq!(machine.installs("new", NEW_UNIT), Err(Refused::Cut));
        assert_eq!(remove(&machine.places), Ok(true), "{step:?}");
        let left = fs::read_dir(&machine.places.programs).unwrap().count();
        assert_eq!(left, 0, "{step:?}");
        assert!(machine.list().exists(), "the bridges stay");
        assert_eq!(remove(&machine.places), Ok(false));
    }
}

#[test]
fn removing_with_no_folder_of_programs_has_nothing_to_take() {
    let machine = Machine::empty();
    assert!(!machine.places.programs.exists());
    assert_eq!(remove(&machine.places), Ok(false));
    fs::remove_dir_all(&machine.places.ours).unwrap();
    assert_eq!(remove(&machine.places), Ok(false));
}
