use std::path::PathBuf;

use super::*;

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("kb-default-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&root));
        std::fs::create_dir_all(root.join("home")).unwrap();
        Self(root.canonicalize().unwrap())
    }

    fn text(&self, name: &str) -> String {
        let shown = self.0.join(name).to_string_lossy().into_owned();
        shown.trim_start_matches(r"\\?\").to_owned()
    }

    fn folder(&self) -> DefaultFolder {
        DefaultFolder::at(
            self.0.join("data").join("default-folder.json"),
            Computer::current(),
            Some(self.text("home")),
        )
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

#[test]
fn the_factory_folder_is_made_the_first_time_and_only_there() {
    let place = Place::new("factory");
    let folder = place.folder();
    let factory = folder.factory().unwrap();
    assert!(factory.ends_with(FACTORY_NAME));
    assert_eq!(folder.folder().unwrap(), factory);
    assert!(!Path::new(&factory).exists());
    assert_eq!(folder.ready().unwrap(), factory);
    assert!(Path::new(&factory).is_dir());
    assert_eq!(folder.ready().unwrap(), factory);
    assert!(!folder.view().chosen);
}

#[test]
fn a_chosen_folder_that_is_gone_is_not_made_again() {
    let place = Place::new("gone");
    let folder = place.folder();
    let chosen = place.text("agentes");
    assert_eq!(
        folder.choose(Some(&chosen)).unwrap_err(),
        settings_folder_not::not_there()
    );
    std::fs::create_dir(&chosen).unwrap();
    folder.choose(Some(&format!(" {chosen} "))).unwrap();
    assert_eq!(folder.ready().unwrap(), chosen);
    assert!(folder.view().chosen);
    std::fs::remove_dir(&chosen).unwrap();
    assert!(folder.ready().unwrap_err().contains("não existe mais"));
    assert!(!Path::new(&chosen).exists());
    folder.choose(None).unwrap();
    assert_eq!(folder.folder(), folder.factory());
}

#[test]
fn the_whole_home_and_the_whole_disk_are_refused() {
    let place = Place::new("whole");
    let folder = place.folder();
    let disk = if cfg!(windows) { "C:\\" } else { "/" };
    assert_eq!(
        folder.refusal(&place.text("home")).as_deref(),
        Some(settings_folder_not::whole_home())
    );
    assert_eq!(
        folder.refusal(&place.text("")).as_deref(),
        Some(settings_folder_not::whole_home())
    );
    assert_eq!(
        folder.refusal(disk).as_deref(),
        Some(settings_folder_not::whole_disk())
    );
    assert!(folder.refusal("Bridge").is_some());
}

#[test]
fn an_empty_object_means_the_factory_folder_with_or_without_the_mark_of_the_encoding() {
    let place = Place::new("empty-object");
    let folder = place.folder();
    std::fs::create_dir_all(place.0.join("data")).unwrap();
    for text in ["{}", r#"{"folder":null}"#, "\u{FEFF}{}"] {
        std::fs::write(&folder.path, text).unwrap();
        assert_eq!(folder.folder(), folder.factory());
    }
}

#[test]
fn a_file_nobody_can_read_is_not_taken_for_the_factory_folder() {
    let place = Place::new("unread");
    let folder = place.folder();
    std::fs::create_dir_all(place.0.join("data")).unwrap();
    for text in [
        "",
        " ",
        "{",
        "[]",
        "null",
        "5",
        r#"["C:\\x"]"#,
        r#"{"folder":"Bridge"}"#,
        r#"{"folder":7}"#,
    ] {
        std::fs::write(&folder.path, text).unwrap();
        assert_eq!(folder.ready().unwrap_err(), settings_folder_not::unread());
        assert_eq!(
            folder.view().problem.as_deref(),
            Some(settings_folder_not::unread())
        );
    }
    std::fs::write(&folder.path, "{}").unwrap();
    assert_eq!(folder.folder(), folder.factory());
}

#[test]
fn the_used_folders_keep_the_newest_and_drop_the_repeated_and_the_strange() {
    let place = Place::new("used");
    let used = OpenedFolders::at(place.0.join("opened-folders.json"), Computer::Windows);
    assert!(used.load().is_empty());
    for number in 1..=25 {
        assert!(used.remember(&format!("C:\\p\\{number}")));
    }
    used.remember("c:/P/24/");
    let kept = used.load();
    assert_eq!(&kept[..3], ["c:/P/24/", "C:\\p\\25", "C:\\p\\23"]);
    assert_eq!(kept.len(), KEPT);
    std::fs::write(
        &used.path,
        r#"{"windows":["..\\x","C:\\a\\..\\b","C:\\x\u202ey","C:\\ok"],"mac":["/Users/dev"]}"#,
    )
    .unwrap();
    let standard = DefaultFolder::for_demo(
        place.0.join("none.json"),
        Computer::Windows,
        "C:\\Users\\dev".to_owned(),
    );
    let choices = folder_choices(&standard, &used, &[]);
    assert_eq!(choices.standard.as_deref(), Some("C:\\Users\\dev\\Bridge"));
    assert_eq!(choices.used, ["C:\\ok"]);
    used.remember("C:\\novo");
    assert_eq!(used.all().get("mac"), Some(&vec!["/Users/dev".to_owned()]));
}

#[test]
fn the_list_mixes_the_remembered_and_the_agents_without_the_standard_one() {
    let place = Place::new("mix");
    let used = OpenedFolders::at(place.0.join("opened-folders.json"), Computer::Windows);
    used.remember("C:\\code\\a");
    let agent = |cwd: &str, at: f64, kind: Kind| Session {
        short_id: None,
        session_id: None,
        name: None,
        cwd: cwd.to_owned(),
        kind,
        state: None,
        pid: None,
        status: None,
        waiting_for: None,
        started_at_ms: Some(at),
    };
    let sessions = [
        agent("C:\\code\\b", 1.0, Kind::Background),
        agent("C:\\code\\c", 2.0, Kind::Background),
        agent("C:\\Code\\A", 3.0, Kind::Background),
        agent("C:\\Users\\dev\\Bridge", 4.0, Kind::Background),
        agent("C:\\Users\\dev", 5.0, Kind::Background),
        agent("C:\\code\\d", 6.0, Kind::Interactive),
    ];
    let standard = DefaultFolder::for_demo(
        place.0.join("none.json"),
        Computer::Windows,
        "C:\\Users\\dev".to_owned(),
    );
    assert_eq!(
        folder_choices(&standard, &used, &sessions).used,
        ["C:\\code\\a", "C:\\code\\c", "C:\\code\\b"]
    );
}
