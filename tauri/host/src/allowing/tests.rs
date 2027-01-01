use std::fs;
use std::path::PathBuf;

use super::*;
use crate::roster::tests::Folder;
use crate::terminal::tests::Paper;

fn ours() -> (Folder, PresetStore) {
    let folder = Folder::new();
    fs::create_dir_all(&folder.0).unwrap();
    let presets = PresetStore::new(folder.0.join("presets.json"));
    (folder, presets)
}

fn with_one_that_asks() -> (Folder, PresetStore) {
    let (folder, presets) = ours();
    presets.create("Docs").unwrap();
    (folder, presets)
}

fn open(presets: &PresetStore) -> Vec<String> {
    let all = presets.load().unwrap().into_iter();
    all.filter(|preset| preset.open_from_others)
        .map(|preset| preset.name)
        .collect()
}

#[tokio::test]
async fn the_first_yes_never_turns_on_one_that_acts_without_asking() {
    let (folder, presets) = with_one_that_asks();
    let paper = Paper::that_types(&["", "talvez", "s", "", "n"]);
    assert!(allow(&folder.0, &paper).await);
    assert_eq!(open(&presets), ["Docs"]);
    let said = paper.said.borrow();
    let asked = |what: &str| said.iter().filter(|line| line.contains(what)).count();
    assert_eq!(
        (
            asked(linux_allow::may_they()),
            asked(linux_allow::these_too())
        ),
        (3, 2)
    );
    let named = said.iter().find(|line| line.starts_with("Agem sem pedir"));
    assert!(named.unwrap().contains("Lead") && !named.unwrap().contains("Docs"));
}

#[tokio::test]
async fn a_second_yes_turns_them_on_and_a_later_no_turns_all_off() {
    let (folder, presets) = with_one_that_asks();
    assert!(allow(&folder.0, &Paper::that_types(&["s", "s"])).await);
    assert_eq!(open(&presets).len(), presets.load().unwrap().len());
    assert!(allow(&folder.0, &Paper::that_types(&["s", "n"])).await);
    assert_eq!(open(&presets), ["Docs"]);
    assert!(allow(&folder.0, &Paper::that_types(&["n"])).await);
    assert!(open(&presets).is_empty());
    assert!(allow(&folder.0, &Paper::that_types(&["s", "s"])).await);
    assert!(allow_none(&folder.0, &Paper::that_types(&[])));
    assert!(open(&presets).is_empty());
}

#[tokio::test]
async fn when_all_act_without_asking_there_is_one_question_that_says_so() {
    let (folder, presets) = ours();
    let paper = Paper::that_types(&["", "n"]);
    assert!(allow(&folder.0, &paper).await);
    assert!(open(&presets).is_empty());
    assert_eq!(paper.said.borrow().last().unwrap(), linux_allow::later());
    let paper = Paper::that_types(&["s"]);
    assert!(allow(&folder.0, &paper).await);
    assert_eq!(open(&presets).len(), Preset::built_ins().len());
    let said = paper.said.borrow();
    let named = "Eles agem sem pedir confirmação: Lead, Builder";
    assert!(said[0].starts_with(linux_allow::may_they()) && said[0].contains(named));
}

#[cfg(unix)]
#[tokio::test]
async fn a_choice_it_could_not_keep_says_to_repeat_the_same_command() {
    use std::os::unix::fs::PermissionsExt;
    let (folder, _) = ours();
    let all = Paper::that_types(&["s"]);
    assert!(allow(&folder.0, &all).await);
    let may_write = |mode| fs::set_permissions(&folder.0, fs::Permissions::from_mode(mode));
    may_write(0o500).unwrap();
    let (off, no) = (Paper::that_types(&[]), Paper::that_types(&["n"]));
    let kept = (allow_none(&folder.0, &off), allow(&folder.0, &no).await);
    may_write(0o700).unwrap();
    assert_eq!(kept, (false, false));
    for (paper, command) in [(off, "bridge-host allow --off"), (no, "bridge-host allow")] {
        let said = paper.said.borrow();
        let last = said.last().unwrap();
        assert!(
            last.starts_with(UNWRITTEN) && last.ends_with(command),
            "{last}"
        );
    }
}

#[tokio::test]
async fn a_terminal_that_closes_in_the_middle_changes_nothing() {
    for types in [&[][..], &["s"]] {
        let (folder, presets) = with_one_that_asks();
        assert!(allow(&folder.0, &Paper::that_types(&["s", "n"])).await);
        assert!(!allow(&folder.0, &Paper::that_types(types)).await);
        assert_eq!(open(&presets), ["Docs"], "{types:?}");
    }
}

#[tokio::test]
async fn presets_it_cannot_read_stay_as_they_are() {
    let (folder, _) = ours();
    let file = folder.0.join("presets.json");
    fs::write(&file, "{").unwrap();
    assert!(!allow(&folder.0, &Paper::that_types(&["s", "s"])).await);
    assert!(!allow_none(&folder.0, &Paper::that_types(&[])));
    assert_eq!(fs::read_to_string(&file).unwrap(), "{");
}

fn answers(folder: &Folder) -> Option<bool> {
    let settings = SettingsStore::new(folder.0.join("settings.json"));
    settings.load().unwrap().accepts_warnings
}

#[tokio::test]
async fn it_answers_claude_only_after_a_yes_and_no_gives_the_exact_command() {
    let (folder, _) = ours();
    let paper = Paper::that_types(&["s", "n"]);
    assert!(allow(&folder.0, &paper).await);
    assert_eq!(answers(&folder), Some(false));
    let last = paper.said.borrow().last().unwrap().clone();
    assert!(last.ends_with(": claude --dangerously-skip-permissions"));
    let paper = Paper::that_types(&["s", "s"]);
    assert!(allow(&folder.0, &paper).await);
    assert_eq!(answers(&folder), Some(true));
    for line in explains() {
        assert!(paper.said.borrow().iter().any(|said| said == line));
    }
    let paper = Paper::that_types(&["s"]);
    assert!(allow(&folder.0, &paper).await);
    assert!(!paper.said.borrow().iter().any(|said| said == explains()[0]));
}

#[tokio::test]
async fn with_only_presets_that_ask_the_command_does_not_skip_permissions() {
    let (folder, _) = with_one_that_asks();
    let paper = Paper::that_types(&["s", "n", "n"]);
    assert!(allow(&folder.0, &paper).await);
    assert!(paper.said.borrow().last().unwrap().ends_with(": claude"));
}

#[tokio::test]
async fn off_closes_the_presets_and_takes_back_the_answers_even_if_one_fails() {
    let (folder, presets) = ours();
    let all = Paper::that_types(&["s", "s"]);
    assert!(allow(&folder.0, &all).await);
    let paper = Paper::that_types(&[]);
    assert!(allow_none(&folder.0, &paper));
    assert!(open(&presets).is_empty() && answers(&folder) == Some(false));
    assert_eq!(paper.said.borrow().last().unwrap(), linux_allow::no_more());
    let again = Paper::that_types(&["s", "s"]);
    assert!(allow(&folder.0, &again).await);
    fs::write(folder.0.join("presets.json"), "{").unwrap();
    let paper = Paper::that_types(&[]);
    assert!(!allow_none(&folder.0, &paper));
    assert_eq!(answers(&folder), Some(false));
    assert_eq!(
        *paper.said.borrow(),
        [linux_allow::unread(), linux_allow::no_more()]
    );
}

#[test]
fn it_promises_the_same_as_the_settings_of_the_other_apps() {
    let settings = include_str!("../../../src/settings/settings.ts");
    for line in [explains()[0], explains()[1], accepts_alone::question()] {
        assert!(settings.contains(line), "{line}");
    }
}

fn asked(place: &Folder, wish: Folders<'_>) -> (bool, String) {
    let paper = Paper::that_types(&[]);
    let home = place.0.join("home").to_string_lossy().into_owned();
    let is_done = folders(wish, &place.0, Some(home), &paper);
    let said = paper.said.borrow().join("\n");
    (is_done, said)
}

fn made(place: &Folder, name: &str) -> String {
    let folder: PathBuf = place.0.join("home").join(name);
    fs::create_dir_all(&folder).unwrap();
    let folder = folder.canonicalize().unwrap();
    folder.to_string_lossy().into_owned()
}

#[test]
fn the_terminal_keeps_lists_and_forgets_the_folders_of_the_projects() {
    let (place, _) = ours();
    let (docs, other) = (made(&place, "code/docs"), made(&place, "old/docs"));
    let add = |folder, name| Folders::Add { folder, name };
    assert!(asked(&place, add(&docs, None)).0);
    let (is_done, said) = asked(&place, add(&other, None));
    assert!(!is_done && said.contains(bridge_core::NAME_TAKEN), "{said}");
    assert!(asked(&place, add(&other, Some("docs-antigo"))).0);
    let (_, said) = asked(&place, Folders::List);
    for line in [format!("docs: {docs}"), format!("docs-antigo: {other}")] {
        assert!(said.contains(&line), "{said}");
    }
    assert!(!asked(&place, Folders::Forget("nada")).0);
    assert!(asked(&place, Folders::Forget("docs")).0);
    let kept = ProjectFolders::at(place.0.join("project-folders.json"));
    assert!(kept.load().unwrap().into_keys().eq(["docs-antigo"]));
    assert!(Path::new(&docs).is_dir());
}

#[test]
fn the_terminal_refuses_the_whole_home_and_what_is_not_there() {
    let (place, _) = ours();
    made(&place, "code");
    let home = place.0.join("home").to_string_lossy().into_owned();
    let missing = format!("{home}/nada");
    for folder in [home.as_str(), "/", missing.as_str()] {
        assert!(
            !asked(
                &place,
                Folders::Add {
                    folder,
                    name: Some("a")
                }
            )
            .0
        );
        assert!(!asked(&place, Folders::Default(folder)).0);
    }
    let (_, said) = asked(&place, Folders::List);
    assert!(said.contains("home/Bridge") && said.contains("Nenhum projeto"));
}
