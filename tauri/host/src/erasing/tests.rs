use std::cell::{Cell, RefCell};

use serde_json::json;

use super::*;
use crate::frozen;
use crate::hands::stuck::MAY_STILL_GO;
use crate::keyring::Keyring;
use crate::roster::Keys;
use crate::roster::tests::Folder;

const NOW: u64 = 1_800_000_000;
const AGENT: &str = "4c86d518-b982-4015-a022-6f47f914e501";
const KEY: &str = "0123456789abcdef0123456789abcdef";
const STEPS: [Step; 6] = [
    Step::Checking,
    Step::Moved,
    Step::LeftTheAccount,
    Step::SharedKeyGone,
    Step::KeysGone,
    Step::RestGone,
];

type Meanwhile<'a> = Box<dyn Fn(Step) + 'a>;

struct World<'a> {
    asked: RefCell<Vec<String>>,
    answers: Cell<bool>,
    keys_go: Cell<bool>,
    cut: Cell<Option<Step>>,
    meanwhile: Meanwhile<'a>,
}

impl Default for World<'_> {
    fn default() -> Self {
        Self {
            asked: RefCell::default(),
            answers: Cell::new(true),
            keys_go: Cell::new(true),
            cut: Cell::new(None),
            meanwhile: Box::new(|_| {}),
        }
    }
}

impl World<'_> {
    fn hears(&self, what: String) -> bool {
        self.asked.borrow_mut().push(what);
        self.keys_go.get()
    }

    fn was_asked(&self, what: &str) -> bool {
        self.asked.borrow().iter().any(|it| it == what)
    }
}

impl Outside for World<'_> {
    async fn leaves(&self, who: &SecretKey) -> bool {
        let who = MachineId::new(*who.public().as_bytes());
        self.asked.borrow_mut().push(format!("leave {who}"));
        self.answers.get()
    }

    fn deletes_the_shared_key(&self) -> bool {
        self.hears("shared".to_owned())
    }

    fn deletes_orders(&self, of: MachineId) -> bool {
        self.hears(format!("orders {of}"))
    }

    fn deletes_confirm(&self, name: &str) -> bool {
        self.hears(format!("confirm {name}"))
    }

    fn goes_on_after(&self, step: Step) -> bool {
        (self.meanwhile)(step);
        self.cut.get() != Some(step)
    }
}

fn ground(folder: &Folder) -> Ground {
    Ground::new(folder.0.clone(), None, Duration::ZERO)
}

fn write(place: &Path, text: &str) {
    fs::create_dir_all(place.parent().unwrap()).unwrap();
    fs::write(place, text).unwrap();
}

fn last(name: &str) -> Value {
    frozen::kept(name).into_values().next_back().unwrap()
}

fn lived_in(folder: &Folder) -> MachineId {
    let ours = ground(folder).ours();
    let lists = ours.join(LISTS);
    let here = Keyring::at(&lists).unwrap().identity();
    let sealed = json!({
        "counter": 1,
        "body": last("computers").to_string(),
        "signature": "",
    });
    write(&lists.join(LIST), &sealed.to_string());
    let you = json!({ "owner": here, "isIn": true });
    write(&lists.join("you.json"), &you.to_string());
    write(&lists.join(NAMES), &json!([KEY]).to_string());
    write(&ours.join("presets.json"), "[]");
    write(&ours.join("order-keys/one"), "key");
    here
}

fn a_move(folder: &Folder, phase: &str, with: MachineId, since: u64, more: &Value) {
    let id = "a".repeat(32);
    let mut state = json!({
        "id": id, "with": with, "agent": AGENT, "total": null, "phase": phase, "since": since,
    });
    for (name, what) in more.as_object().into_iter().flatten() {
        state[name] = what.clone();
    }
    let place = ground(folder).ours().join(MOVES).join(&id);
    write(&place.join("state.json"), &state.to_string());
}

fn listed(folder: &Folder) -> MachineId {
    let all = computers_in(&ground(folder).ours().join(LISTS));
    *all.keys().next().unwrap()
}

fn left_in(folder: &Folder) -> Vec<String> {
    let inside = fs::read_dir(&folder.0).into_iter().flatten();
    let names = inside.map(|it| it.unwrap().file_name().into_string().unwrap());
    names.collect()
}

#[tokio::test]
async fn the_computer_leaves_the_account_and_nothing_stays() {
    let folder = Folder::new();
    let here = lived_in(&folder);
    write(&ground(&folder).ours().join("requests.json.unread-1"), "{");
    write(&ground(&folder).ours().join("sobras/.keep/x"), "");
    fs::remove_file(ground(&folder).ours().join("sobras/.keep/x")).unwrap();
    let world = World::default();
    let done = erase(&ground(&folder), &world, NOW).await.unwrap();
    assert!(done.had_any && done.is_clean());
    assert_eq!(left_in(&folder), Vec::<String>::new());
    for asked in [
        format!("leave {here}"),
        "shared".to_owned(),
        format!("orders {here}"),
        format!("confirm {KEY}"),
    ] {
        assert!(world.was_asked(&asked), "{asked}");
    }
    let again = erase(&ground(&folder), &World::default(), NOW).await;
    assert_eq!(again, Ok(Erased::default()));
}

#[tokio::test]
async fn cut_after_any_step_and_asked_again_it_always_ends_clean() {
    for step in STEPS {
        let folder = Folder::new();
        let here = lived_in(&folder);
        let world = World::default();
        world.cut.set(Some(step));
        let cut = erase(&ground(&folder), &world, NOW).await;
        assert_eq!(cut, Err(Stays::Cut), "{step:?}");
        assert!(has_a_rest(&ground(&folder)), "{step:?}");
        world.cut.set(None);
        let done = erase(&ground(&folder), &world, NOW).await.unwrap();
        assert!(done.had_any && done.is_clean(), "{step:?}");
        assert_eq!(left_in(&folder), Vec::<String>::new(), "{step:?}");
        assert!(world.was_asked(&format!("leave {here}")), "{step:?}");
        assert!(world.was_asked(&format!("orders {here}")), "{step:?}");
        assert!(world.was_asked(&format!("confirm {KEY}")), "{step:?}");
        assert!(world.was_asked("shared"), "{step:?}");
    }
}

#[tokio::test]
async fn cut_before_it_was_sure_the_next_opening_gives_everything_back() {
    let folder = Folder::new();
    lived_in(&folder);
    let world = World::default();
    world.cut.set(Some(Step::Checking));
    erase(&ground(&folder), &world, NOW).await.unwrap_err();
    assert_eq!(left_in(&folder), [BEING_CHECKED]);
    write(&ground(&folder).ours().join("models.json"), "born late");
    let done = finish(&ground(&folder), &world).await;
    assert_eq!(done, Ok(Erased::default()));
    assert!(ground(&folder).ours().join("presets.json").exists());
    let aside = folder.0.join(format!("{PUT_ASIDE}1/models.json"));
    assert_eq!(fs::read_to_string(aside).unwrap(), "born late");
    assert!(world.asked.borrow().is_empty());
}

fn put_aside(folder: &Folder, number: u32, file: &str) -> PathBuf {
    let aside = folder.0.join(format!("{PUT_ASIDE}{number}"));
    write(&aside.join(file), "born late");
    aside
}

#[tokio::test]
async fn what_was_put_aside_goes_too_and_nothing_is_left() {
    let folder = Folder::new();
    lived_in(&folder);
    let world = World::default();
    world.cut.set(Some(Step::Checking));
    erase(&ground(&folder), &world, NOW).await.unwrap_err();
    write(&ground(&folder).ours().join("models.json"), "born late");
    finish(&ground(&folder), &world).await.unwrap();
    assert_eq!(left_in(&folder).len(), 2);
    world.cut.set(None);
    let done = erase(&ground(&folder), &world, NOW).await.unwrap();
    assert!(done.had_any && done.is_clean());
    assert_eq!(left_in(&folder), Vec::<String>::new());
}

#[tokio::test]
async fn with_only_folders_put_aside_they_still_go() {
    let folder = Folder::new();
    put_aside(&folder, 1, "models.json");
    put_aside(&folder, 2, "presets.json");
    let done = erase(&ground(&folder), &World::default(), NOW).await;
    assert!(done.unwrap().had_any);
    assert_eq!(left_in(&folder), Vec::<String>::new());
}

#[tokio::test]
async fn the_persons_work_put_aside_keeps_everything_and_is_named() {
    let folder = Folder::new();
    lived_in(&folder);
    let aside = put_aside(&folder, 1, "sobras/late.jsonl");
    let world = World::default();
    let told = erase(&ground(&folder), &world, NOW).await;
    assert!(matches!(told, Err(Stays::Held(held)) if held.work == [aside.join("sobras")]));
    assert_eq!(left_in(&folder).len(), 2);
    assert!(ground(&folder).ours().join("presets.json").exists());
    assert!(world.asked.borrow().is_empty());
}

#[tokio::test]
async fn cut_after_any_step_what_was_put_aside_before_goes_and_what_came_later_stays() {
    for step in &STEPS[1..] {
        let folder = Folder::new();
        lived_in(&folder);
        put_aside(&folder, 1, "models.json");
        let world = World::default();
        world.cut.set(Some(*step));
        erase(&ground(&folder), &world, NOW).await.unwrap_err();
        let later = put_aside(&folder, 7, "models.json");
        world.cut.set(None);
        finish(&ground(&folder), &world).await.unwrap();
        let name = later.file_name().unwrap().to_str().unwrap();
        assert_eq!(left_in(&folder), [name], "{step:?}");
    }
}

#[tokio::test]
async fn what_is_finished_late_never_takes_what_is_new() {
    for step in &STEPS[1..] {
        let folder = Folder::new();
        let old = lived_in(&folder);
        let world = World::default();
        world.cut.set(Some(*step));
        erase(&ground(&folder), &world, NOW).await.unwrap_err();
        let new = lived_in(&folder);
        let before = fs::read(ground(&folder).ours().join(LISTS).join(LIST)).unwrap();
        let world = World::default();
        finish(&ground(&folder), &world).await.unwrap();
        assert_eq!(left_in(&folder), [OURS], "{step:?}");
        assert!(!world.was_asked("shared"), "{step:?}");
        assert!(!world.was_asked(&format!("orders {new}")), "{step:?}");
        assert!(!world.was_asked(&format!("leave {new}")), "{step:?}");
        assert!(world.was_asked(&format!("orders {old}")) || *step == Step::RestGone);
        let after = fs::read(ground(&folder).ours().join(LISTS).join(LIST)).unwrap();
        assert_eq!(before, after);
    }
}

#[tokio::test]
async fn work_that_appears_while_it_closes_brings_the_folder_back() {
    let folder = Folder::new();
    lived_in(&folder);
    let late = folder.0.join(BEING_CHECKED).join("sobras/late.jsonl");
    let world = World {
        meanwhile: Box::new(|step| {
            if step == Step::Checking {
                write(&late, "{}");
            }
        }),
        ..World::default()
    };
    let told = erase(&ground(&folder), &world, NOW).await;
    assert!(matches!(told, Err(Stays::Held(held)) if held.work.len() == 1));
    assert_eq!(left_in(&folder), [OURS]);
    assert!(ground(&folder).ours().join("sobras/late.jsonl").exists());
    assert!(world.asked.borrow().is_empty());
}

#[tokio::test]
async fn an_open_bridge_keeps_everything_where_it_is() {
    for which in [LISTS, MOVES] {
        let folder = Folder::new();
        lived_in(&folder);
        let place = ground(&folder).ours().join(which).join("lock");
        write(&place, "");
        let open = File::open(&place).unwrap();
        open.lock().unwrap();
        let world = World::default();
        let told = erase(&ground(&folder), &world, NOW).await;
        assert_eq!(told, Err(Stays::Open));
        assert_eq!(left_in(&folder), [OURS]);
        assert!(world.asked.borrow().is_empty());
        drop(open);
        assert!(erase(&ground(&folder), &world, NOW).await.is_ok());
    }
}

#[tokio::test]
async fn an_agent_held_by_a_move_stays_and_what_nobody_waits_for_does_not() {
    let old = NOW - 2 * MAY_STILL_GO;
    let brought = json!({ "isBrought": true });
    let told = json!({ "isBrought": true, "isTold": true });
    let back = json!({ "backBy": "thePerson" });
    let none = json!({});
    for (phase, is_listed, since, more, holds) in [
        ("paused", true, old, &none, true),
        ("paused", false, old, &none, true),
        ("sent", true, old, &none, true),
        ("sent", false, old, &none, true),
        ("asked", false, NOW, &none, true),
        ("receiving", false, NOW, &none, true),
        ("waking", false, NOW, &none, true),
        ("receiving", false, old, &none, false),
        ("receiving", true, old, &brought, true),
        ("arrived", true, old, &brought, true),
        ("arrived", false, NOW, &brought, false),
        ("arrived", true, NOW, &told, false),
        ("dead", true, old, &brought, true),
        ("dead", false, old, &brought, false),
        ("back", true, old, &back, true),
        ("back", false, old, &back, false),
        ("released", true, NOW, &none, false),
        ("gaveWay", true, NOW, &none, false),
    ] {
        let folder = Folder::new();
        lived_in(&folder);
        let stranger = MachineId::new([9; 32]);
        let with = if is_listed { listed(&folder) } else { stranger };
        a_move(&folder, phase, with, since, more);
        let done = erase(&ground(&folder), &World::default(), NOW).await;
        let case = format!("{phase} {is_listed} {more}");
        if holds {
            let Err(Stays::Held(held)) = done else {
                panic!("{case}");
            };
            assert_eq!(held.moves.len(), 1, "{case}");
            assert_eq!(left_in(&folder), [OURS], "{case}");
        } else {
            assert!(done.is_ok(), "{case}");
        }
    }
}

#[tokio::test]
async fn what_is_the_persons_stays_with_its_folder_named() {
    let ours = PathBuf::from(OURS);
    let work = |it: &str| Held {
        work: vec![ours.join(it)],
        ..Held::default()
    };
    let parked = Held {
        parked: Some(ours.join(PARKED)),
        ..Held::default()
    };
    for (file, held) in [
        ("conversas-guardadas/a/talk.jsonl", work(WORK[0])),
        ("sobras/one.jsonl", work(WORK[1])),
        ("resultados/one-pro-mac.json", work(WORK[2])),
        ("game-mode/mac-parked.json", parked),
        (
            "crossings/4c86d518.json",
            Held {
                from_windows: Some(ours.join(MOVES)),
                ..Held::default()
            },
        ),
        (
            "crossings/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/state.json",
            Held {
                is_one_unread: true,
                ..Held::default()
            },
        ),
    ] {
        let folder = Folder::new();
        lived_in(&folder);
        write(&ground(&folder).ours().join(file), "{");
        let Err(Stays::Held(mut told)) = erase(&ground(&folder), &World::default(), NOW).await
        else {
            panic!("{file}");
        };
        let short = |it: &PathBuf| it.strip_prefix(&folder.0).unwrap().to_owned();
        told.work = told.work.iter().map(short).collect();
        told.parked = told.parked.as_ref().map(short);
        told.from_windows = told.from_windows.as_ref().map(short);
        assert_eq!(told, held, "{file}");
        assert!(ground(&folder).ours().join(file).exists());
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_folder_that_leads_elsewhere_is_told_and_not_followed() {
    let (folder, there) = (Folder::new(), Folder::new());
    write(&there.0.join("presets.json"), "[]");
    fs::create_dir_all(&folder.0).unwrap();
    std::os::unix::fs::symlink(&there.0, ground(&folder).ours()).unwrap();
    let told = erase(&ground(&folder), &World::default(), NOW).await;
    assert_eq!(told, Err(Stays::Link(there.0.clone())));
    assert!(there.0.join("presets.json").exists());
}

#[tokio::test]
async fn without_an_answer_it_erases_and_says_so() {
    let folder = Folder::new();
    lived_in(&folder);
    let world = World::default();
    world.answers.set(false);
    let done = erase(&ground(&folder), &world, NOW).await.unwrap();
    assert!(done.is_still_in_the_account && !done.is_clean());
    assert_eq!(left_in(&folder), Vec::<String>::new());
}

#[tokio::test]
async fn a_key_that_does_not_go_is_told_and_tried_again_with_the_rest_gone() {
    let folder = Folder::new();
    let here = lived_in(&folder);
    let world = World::default();
    world.keys_go.set(false);
    let done = erase(&ground(&folder), &world, NOW).await.unwrap();
    assert!(done.is_a_key_left);
    let gone = folder.0.join(format!("{BEING_ERASED}1"));
    let inside = fs::read_dir(&gone).unwrap();
    let inside: Vec<_> = inside.map(|it| it.unwrap().file_name()).collect();
    assert_eq!(inside, [LISTS]);
    let world = World::default();
    let done = finish(&ground(&folder), &world).await.unwrap();
    assert!(done.is_clean() && world.was_asked(&format!("orders {here}")));
    assert_eq!(left_in(&folder), Vec::<String>::new());
}

#[tokio::test]
async fn what_says_which_program_is_installed_is_not_the_persons_and_stays() {
    for cut in [None, Some(Step::Moved), Some(Step::RestGone)] {
        let folder = Folder::new();
        lived_in(&folder);
        write(&ground(&folder).ours().join(PROGRAM), "sum");
        let world = World::default();
        world.cut.set(cut);
        drop(erase(&ground(&folder), &world, NOW).await);
        world.cut.set(None);
        erase(&ground(&folder), &world, NOW).await.unwrap();
        assert_eq!(left_in(&folder), [OURS]);
        let inside = fs::read_dir(ground(&folder).ours()).unwrap();
        let inside: Vec<_> = inside.map(|it| it.unwrap().file_name()).collect();
        assert_eq!(inside, [PROGRAM]);
    }
}

#[tokio::test]
async fn a_test_never_reaches_outside_its_own_folder() {
    let home = PathBuf::from("/nowhere/of/a/person");
    let real = Ground::new(home, None, Duration::ZERO);
    let world = World::default();
    assert_eq!(erase(&real, &world, NOW).await, Err(Stays::Disk));
    assert_eq!(finish(&real, &world).await, Err(Stays::Disk));
}
