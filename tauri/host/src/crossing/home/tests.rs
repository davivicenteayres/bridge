use std::sync::atomic::{AtomicU64, Ordering};

use super::*;

const ID: &str = "4c86d518-b982-4015-a022-6f47f914e501";

struct Place(PathBuf);

impl Place {
    fn new() -> Self {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("bridge-host-home-{}-{number}", std::process::id());
        let place = Self(std::env::temp_dir().join(name));
        for folder in ["code/docs", "code/outro", "crossing"] {
            fs::create_dir_all(place.at(folder)).unwrap();
        }
        place
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.join(path)
    }

    fn home(&self) -> Home {
        Home::at(self.at("projects"))
    }

    fn talk_in(&self, folder: &str) -> Talk {
        let name = folder_name(&self.at(folder)).unwrap();
        Talk::within(&self.at("projects").join(name), &id())
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn comes(&self, talk: &str, beside: &str) {
        drop(fs::remove_dir_all(self.at("new")));
        Self::write(&self.at("new/talk.jsonl"), talk);
        Self::write(&self.at("new/beside/sub/a.txt"), beside);
    }

    fn lives(&self, folder: &str, talk: &str, beside: &str) {
        let home = self.talk_in(folder);
        Self::write(&home.file, talk);
        Self::write(&home.beside.join("sub/a.txt"), beside);
    }

    fn place(&self, folder: &str) -> Result<Talk, HomeError> {
        self.place_keeping(folder, None).map(|placing| placing.new)
    }

    fn place_keeping(&self, folder: &str, aside: Option<&Path>) -> Result<Placing, HomeError> {
        let (new, crossing) = (self.at("new"), self.at("crossing"));
        self.home()
            .place(&id(), &self.at(folder), &new, &crossing, aside)
    }

    fn says(&self, folder: &str) -> Option<(String, String)> {
        let talk = self.talk_in(folder);
        let words = fs::read_to_string(&talk.file).ok()?;
        let beside = fs::read_to_string(talk.beside.join("sub/a.txt")).ok()?;
        Some((words, beside))
    }

    fn is_clean(&self) -> bool {
        fs::read_dir(self.at("crossing")).unwrap().next().is_none()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn id() -> TalkId {
    TalkId::new(ID).unwrap()
}

fn said(talk: &str, beside: &str) -> Option<(String, String)> {
    Some((talk.to_owned(), beside.to_owned()))
}

#[test]
fn a_new_talk_is_placed_and_can_be_taken_away_whole() {
    let place = Place::new();
    place.comes("a\nb\n", "x");
    let talk = place.place("code/docs").unwrap();
    assert_eq!(talk, place.talk_in("code/docs"));
    assert_eq!(place.says("code/docs"), said("a\nb\n", "x"));
    assert_eq!(place.home().find(&id()).unwrap(), Some(talk.clone()));
    place.home().put_back(&place.at("crossing")).unwrap();
    assert_eq!(place.home().find(&id()).unwrap(), None);
    assert!(!talk.beside.exists());
    assert!(place.is_clean());
}

#[test]
fn a_talk_that_comes_back_replaces_only_what_it_goes_on_from() {
    let place = Place::new();
    place.lives("code/docs", "a\n", "x");
    place.comes("a\nb\n", "xy");
    place.place("code/outro").unwrap();
    assert_eq!(place.says("code/outro"), said("a\nb\n", "xy"));
    assert_eq!(place.says("code/docs"), None);
    place.home().put_back(&place.at("crossing")).unwrap();
    assert_eq!(place.says("code/docs"), said("a\n", "x"));
    assert_eq!(place.says("code/outro"), None);
    place.comes("a\nb\n", "xy");
    place.place("code/docs").unwrap();
    place.home().settle(&place.at("crossing")).unwrap();
    place.home().put_back(&place.at("crossing")).unwrap();
    assert_eq!(place.says("code/docs"), said("a\nb\n", "xy"));
    assert!(place.is_clean());
}

#[test]
fn a_talk_that_is_not_the_same_changes_nothing() {
    let place = Place::new();
    place.lives("code/docs", "a\nb\n", "xy");
    for (talk, beside) in [("a\n", "xy"), ("a\nc\nd\n", "xy"), ("a\nb\nc\n", "x")] {
        place.comes(talk, beside);
        let told = place.place("code/docs");
        assert!(matches!(told, Err(HomeError::NotTheSameTalk)), "{talk:?}");
    }
    place.comes("a\nb\nc\n", "xy");
    fs::remove_dir_all(place.at("new/beside")).unwrap();
    let told = place.place("code/docs");
    assert!(matches!(told, Err(HomeError::NotTheSameTalk)));
    assert_eq!(place.says("code/docs"), said("a\nb\n", "xy"));
    assert!(place.is_clean());
}

#[test]
fn one_that_went_another_way_is_kept_whole_or_put_back() {
    for settles in [false, true] {
        let place = Place::new();
        place.lives("code/docs", "a\nb\n", "xy");
        place.comes("a\nc\n", "xz");
        let kept = place.at("kept");
        let placed = place.place_keeping("code/docs", Some(&kept)).unwrap();
        let aside = placed.aside.unwrap();
        assert_eq!(place.says("code/docs"), said("a\nc\n", "xz"));
        if !settles {
            place.home().put_back(&place.at("crossing")).unwrap();
            assert_eq!(place.says("code/docs"), said("a\nb\n", "xy"));
            assert!(!kept.exists());
            continue;
        }
        for _ in 0..2 {
            place.home().settle(&place.at("crossing")).unwrap();
        }
        let talk = Talk::unpacked(&aside);
        assert_eq!(fs::read_to_string(talk.file).unwrap(), "a\nb\n");
        let beside = fs::read_to_string(talk.beside.join("sub/a.txt"));
        assert_eq!(beside.unwrap(), "xy");
        assert_eq!(place.says("code/docs"), said("a\nc\n", "xz"));
        assert!(place.is_clean());
        place.comes("a\nc\nd\n", "xz");
        let again = place.place_keeping("code/docs", Some(&kept)).unwrap();
        assert!(again.aside.is_none());
    }
}

#[test]
fn a_talk_kept_twice_or_in_the_way_is_refused() {
    let place = Place::new();
    place.lives("code/docs", "a\n", "x");
    place.lives("code/outro", "a\n", "x");
    place.comes("a\nb\n", "x");
    assert!(matches!(place.place("code/docs"), Err(HomeError::Twice)));
    fs::remove_file(place.talk_in("code/outro").file).unwrap();
    let told = place.place("code/outro");
    assert!(matches!(told, Err(HomeError::Changed)));
    assert_eq!(place.says("code/docs"), said("a\n", "x"));
}

#[test]
fn closing_at_any_step_never_loses_what_was_there() {
    for same in [true, false] {
        let to = if same { "code/docs" } else { "code/outro" };
        for steps in 0..=4 {
            for steps_back in 0..=3 {
                let place = Place::new();
                place.lives("code/docs", "a\n", "x");
                place.comes("a\nb\n", "xy");
                let crossing = place.at("crossing");
                let (before, new) = (place.talk_in("code/docs"), place.talk_in(to));
                fs::create_dir_all(new.file.parent().unwrap()).unwrap();
                let mut record = Record {
                    stage: Stage::Placing,
                    new: new.clone(),
                    before: Some(before.clone()),
                    aside: None,
                };
                write_record(&crossing, &record).unwrap();
                let moves = [
                    (before.beside.clone(), crossing.join(BEFORE_BESIDE)),
                    (before.file.clone(), crossing.join(BEFORE_TALK)),
                    (place.at("new/beside"), new.beside.clone()),
                    (place.at("new/talk.jsonl"), new.file.clone()),
                ];
                for (from, to) in moves.iter().take(steps) {
                    fs::rename(from, to).unwrap();
                }
                if steps == 4 {
                    if steps_back > 0 {
                        fs::remove_file(&new.file).unwrap();
                    }
                    if steps_back > 1 {
                        fs::remove_dir_all(&new.beside).unwrap();
                        record.stage = Stage::PuttingBack;
                        write_record(&crossing, &record).unwrap();
                    }
                    if steps_back > 2 {
                        fs::rename(crossing.join(BEFORE_BESIDE), &before.beside).unwrap();
                    }
                }
                place.home().put_back(&crossing).unwrap();
                let case = format!("{same} {steps} {steps_back}");
                assert_eq!(place.says("code/docs"), said("a\n", "x"), "{case}");
                assert!(same || place.says("code/outro").is_none(), "{case}");
                assert!(place.is_clean(), "{case}");
            }
        }
    }
}

#[test]
fn the_folder_is_named_as_claude_names_it_or_not_at_all() {
    let place = Place::new();
    let folder = place.at("code/a.b_c é");
    fs::create_dir_all(&folder).unwrap();
    let name = folder_name(&folder).unwrap();
    assert!(name.ends_with("-code-a-b-c--") || name.ends_with("-code-a-b-c-e-"));
    let long = place.at(&"a".repeat(201));
    fs::create_dir_all(&long).unwrap();
    assert!(matches!(folder_name(&long), Err(HomeError::FolderName)));
    for text in ["", "--all", "../x", &ID.to_uppercase(), &format!("{ID}/")] {
        assert_eq!(TalkId::new(text), None, "{text}");
    }
}

#[cfg(unix)]
#[test]
fn a_shortcut_is_followed_to_the_real_folder() {
    let place = Place::new();
    std::os::unix::fs::symlink(place.at("code/docs"), place.at("atalho")).unwrap();
    assert_eq!(
        folder_name(&place.at("atalho")).unwrap(),
        folder_name(&place.at("code/docs")).unwrap()
    );
}
