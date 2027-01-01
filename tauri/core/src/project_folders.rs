use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;

use crate::default_folder::{DefaultFolder, write_json};
use crate::words::settings::{settings_folder_not, settings_folders};

pub const NAME_MAX: usize = 120;

pub struct ProjectFolders {
    path: PathBuf,
    changing: Mutex<()>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectKept {
    pub project: String,
    pub folder: String,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectFoldersView {
    pub kept: Vec<ProjectKept>,
    pub problem: Option<String>,
}

impl ProjectFolders {
    pub const fn at(path: PathBuf) -> Self {
        Self {
            path,
            changing: Mutex::new(()),
        }
    }

    fn turn(&self) -> MutexGuard<'_, ()> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn load(&self) -> Result<BTreeMap<String, String>, String> {
        let text = match std::fs::read(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(BTreeMap::new());
            }
            Err(_) => return Err(settings_folder_not::projects_unread().to_owned()),
        };
        serde_json::from_slice(&text).map_err(|_| settings_folder_not::projects_unread().to_owned())
    }

    pub fn view(&self, standard: &DefaultFolder) -> ProjectFoldersView {
        match self.load() {
            Ok(all) => ProjectFoldersView {
                kept: all
                    .into_iter()
                    .map(|(project, folder)| ProjectKept {
                        problem: standard.refusal(&folder),
                        project,
                        folder,
                    })
                    .collect(),
                problem: None,
            },
            Err(problem) => ProjectFoldersView {
                kept: Vec::new(),
                problem: Some(problem),
            },
        }
    }

    pub fn keep(
        &self,
        before: Option<&str>,
        project: &str,
        folder: &str,
        standard: &DefaultFolder,
    ) -> Result<(), String> {
        let project = project.trim();
        let folder = folder.trim_matches([' ', '\t']);
        let is_long = project.chars().count() > NAME_MAX;
        if project.is_empty() || is_long || project.chars().any(char::is_control) {
            return Err(settings_folder_not::name_bad().to_owned());
        }
        if let Some(problem) = standard.refusal(folder) {
            return Err(problem);
        }
        let _turn = self.turn();
        let mut all = self.load()?;
        if let Some(before) = before
            && all.remove(before).is_none()
        {
            return Err(settings_folder_not::project_gone().to_owned());
        }
        let same = project.to_lowercase();
        if all.keys().any(|kept| kept.to_lowercase() == same) {
            return Err(settings_folder_not::name_taken().to_owned());
        }
        all.insert(project.to_owned(), folder.to_owned());
        self.write(&all)
    }

    pub fn forget(&self, project: &str) -> Result<(), String> {
        let _turn = self.turn();
        let mut all = self.load()?;
        if all.remove(project).is_none() {
            return Ok(());
        }
        self.write(&all)
    }

    fn write(&self, all: &BTreeMap<String, String>) -> Result<(), String> {
        write_json(&self.path, all).map_err(|error| settings_folders::not_saved(&error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::computer::Computer;

    struct Place {
        root: PathBuf,
        list: ProjectFolders,
        standard: DefaultFolder,
    }

    impl Place {
        fn new(name: &str) -> Self {
            let id = std::process::id();
            let root = std::env::temp_dir().join(format!("kb-projects-{name}-{id}"));
            drop(fs::remove_dir_all(&root));
            for folder in ["home/code/docs", "home/code/site", "data"] {
                fs::create_dir_all(root.join(folder)).unwrap();
            }
            let home = root.join("home").to_string_lossy().into_owned();
            let file = root.join("data/default-folder.json");
            Self {
                list: ProjectFolders::at(root.join("data/project-folders.json")),
                standard: DefaultFolder::at(file, Computer::current(), Some(home)),
                root,
            }
        }

        fn folder(&self, name: &str) -> String {
            let folder = self.root.join("home").join("code").join(name);
            folder.to_string_lossy().into_owned()
        }

        fn keep(&self, before: Option<&str>, project: &str, folder: &str) -> Result<(), String> {
            self.list.keep(before, project, folder, &self.standard)
        }

        fn names(&self) -> Vec<String> {
            self.list.load().unwrap().into_keys().collect()
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            drop(fs::remove_dir_all(&self.root));
        }
    }

    #[test]
    fn a_folder_is_kept_changed_renamed_and_forgotten_and_stays_on_the_disk() {
        let place = Place::new("life");
        let (docs, site) = (place.folder("docs"), place.folder("site"));
        assert!(place.list.view(&place.standard).kept.is_empty());
        place.keep(None, " docs ", &docs).unwrap();
        place.keep(Some("docs"), "docs", &site).unwrap();
        assert_eq!(place.list.load().unwrap()["docs"], site);
        place.keep(Some("docs"), "manual", &docs).unwrap();
        assert_eq!(place.names(), ["manual"]);
        place.list.forget("manual").unwrap();
        place.list.forget("manual").unwrap();
        assert!(place.names().is_empty() && Path::new(&docs).is_dir());
    }

    #[test]
    fn a_second_project_never_takes_the_place_of_the_first() {
        let place = Place::new("twice");
        let (docs, site) = (place.folder("docs"), place.folder("site"));
        place.keep(None, "docs", &docs).unwrap();
        place.keep(None, "site", &site).unwrap();
        for (before, name) in [(None, "docs"), (None, "Docs"), (Some("site"), "docs")] {
            assert_eq!(
                place.keep(before, name, &site),
                Err(settings_folder_not::name_taken().to_owned())
            );
        }
        assert_eq!(place.list.load().unwrap()["docs"], docs);
        assert_eq!(place.names(), ["docs", "site"]);
        let gone = place.keep(Some("nada"), "novo", &site);
        assert_eq!(gone, Err(settings_folder_not::project_gone().to_owned()));
    }

    #[test]
    fn it_refuses_what_the_default_folder_refuses_and_names_that_say_nothing() {
        let place = Place::new("refuses");
        let home = place.root.join("home").to_string_lossy().into_owned();
        let missing = place.folder("nada");
        assert_eq!(
            place.keep(None, "a", &home),
            Err(settings_folder_not::whole_home().to_owned())
        );
        assert_eq!(
            place.keep(None, "a", &missing),
            Err(settings_folder_not::not_there().to_owned())
        );
        assert!(place.keep(None, "a", "docs").is_err());
        let long = "a".repeat(NAME_MAX + 1);
        for name in ["", "  ", "a\nb", long.as_str()] {
            let kept = place.keep(None, name, &place.folder("docs"));
            assert_eq!(
                kept,
                Err(settings_folder_not::name_bad().to_owned()),
                "{name}"
            );
        }
        assert!(place.names().is_empty());
    }

    #[test]
    fn a_list_it_cannot_read_is_never_written_over() {
        let place = Place::new("unread");
        fs::write(&place.list.path, "{").unwrap();
        let docs = place.folder("docs");
        assert_eq!(
            place.keep(None, "docs", &docs),
            Err(settings_folder_not::projects_unread().to_owned())
        );
        assert_eq!(
            place.list.forget("docs"),
            Err(settings_folder_not::projects_unread().to_owned())
        );
        assert_eq!(fs::read_to_string(&place.list.path).unwrap(), "{");
        let view = place.list.view(&place.standard);
        assert_eq!(
            view.problem.as_deref(),
            Some(settings_folder_not::projects_unread())
        );
    }

    #[test]
    fn a_folder_that_is_gone_stays_in_the_list_and_says_so() {
        let place = Place::new("gone");
        let docs = place.folder("docs");
        place.keep(None, "docs", &docs).unwrap();
        fs::remove_dir(&docs).unwrap();
        let view = place.list.view(&place.standard);
        assert_eq!(
            view.kept[0].problem.as_deref(),
            Some(settings_folder_not::not_there())
        );
    }
}

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn the_projects_kept_by_every_earlier_bridge_still_read() {
        let folder = "C:\\Users\\dev\\code\\side-project".to_owned();
        let now = BTreeMap::from([("side-project".to_owned(), folder)]);
        frozen::still_reads("project-folders", &now);
    }
}
