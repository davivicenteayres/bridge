use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeKept {
    pub is_closed: bool,
    #[serde(default)]
    pub machine: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    pub tells: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeView {
    pub is_closed: bool,
    pub machine: Option<String>,
    pub name: Option<String>,
    pub tells: bool,
}

impl HomeView {
    pub fn of(is_closed: bool, kept: Option<HomeKept>) -> Self {
        let Some(kept) = kept else {
            return Self {
                is_closed,
                ..Self::default()
            };
        };
        Self {
            is_closed,
            machine: kept.machine,
            name: kept.name,
            tells: kept.tells,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForgottenBy {
    Us,
    Them,
}

#[derive(Clone, Debug)]
pub struct HomeRoad(PathBuf);

impl HomeRoad {
    pub fn at(data: &Path) -> Self {
        Self(data.join("KiwiBridge").join("home-road.json"))
    }

    pub fn is_open(&self) -> bool {
        match fs::symlink_metadata(&self.0) {
            Err(why) => why.kind() == io::ErrorKind::NotFound,
            Ok(_) => self.kept().is_some_and(|kept| !kept.is_closed),
        }
    }

    pub fn kept(&self) -> Option<HomeKept> {
        serde_json::from_slice(&fs::read(&self.0).ok()?).ok()
    }

    pub fn ends(
        &self,
        gone: &str,
        home: Option<&str>,
        name: Option<String>,
        by: ForgottenBy,
    ) -> io::Result<bool> {
        let is_kept = self
            .kept()
            .is_some_and(|kept| kept.machine.as_deref() == Some(gone));
        if home != Some(gone) && !is_kept {
            return Ok(false);
        }
        if self.is_open() {
            if is_kept {
                return Ok(false);
            }
            self.keep(&HomeKept {
                is_closed: true,
                machine: Some(gone.to_owned()),
                name,
                tells: by == ForgottenBy::Them,
            })?;
        }
        Ok(true)
    }

    pub fn joined(&self, machine: &str) -> io::Result<()> {
        let is_kept = self
            .kept()
            .is_some_and(|kept| kept.machine.as_deref() == Some(machine));
        if self.is_open() && is_kept {
            fs::remove_file(&self.0)?;
        }
        Ok(())
    }

    pub fn reopen(&self) -> io::Result<()> {
        self.keep(&HomeKept {
            is_closed: false,
            machine: self.kept().and_then(|kept| kept.machine),
            name: None,
            tells: false,
        })
    }

    pub fn stop_telling(&self) -> io::Result<()> {
        match self.kept() {
            Some(kept) if kept.tells => self.keep(&HomeKept {
                tells: false,
                ..kept
            }),
            _ => Ok(()),
        }
    }

    fn keep(&self, kept: &HomeKept) -> io::Result<()> {
        if let Some(folder) = self.0.parent() {
            fs::create_dir_all(folder)?;
        }
        let temporary = self.0.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temporary, serde_json::to_vec(kept)?)?;
        fs::rename(&temporary, &self.0).inspect_err(|_| drop(fs::remove_file(&temporary)))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::{ForgottenBy, HomeRoad};

    const HOME: &str = "07";
    const OTHER: &str = "02";

    struct Place(PathBuf);

    impl Place {
        fn new(name: &str) -> Self {
            let name = format!("bridge-home-road-{}-{name}", std::process::id());
            Self(std::env::temp_dir().join(name))
        }

        fn road(&self) -> HomeRoad {
            HomeRoad::at(&self.0)
        }

        fn written(&self, text: &str) -> HomeRoad {
            fs::create_dir_all(self.0.join("KiwiBridge")).unwrap();
            fs::write(self.0.join("KiwiBridge").join("home-road.json"), text).unwrap();
            self.road()
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            drop(fs::remove_dir_all(&self.0));
        }
    }

    #[test]
    fn only_a_clean_answer_opens_it() {
        let place = Place::new("clean");
        assert!(place.road().is_open());
        for text in ["", "{", "{}", "[]", r#"{"isClosed":true,"tells":false}"#] {
            assert!(!place.written(text).is_open(), "{text}");
        }
        assert!(
            place
                .written(r#"{"isClosed":false,"tells":false}"#)
                .is_open()
        );
    }

    #[test]
    fn only_the_proven_one_closes_it_and_the_next_opening_still_knows() {
        let place = Place::new("proven");
        let road = place.road();
        let us = ForgottenBy::Us;
        assert!(!road.ends(OTHER, Some(HOME), None, us).unwrap());
        assert!(!road.ends(HOME, None, None, us).unwrap());
        assert!(road.is_open());
        assert!(road.ends(HOME, Some(HOME), None, us).unwrap());
        assert!(!place.road().is_open());
        road.joined(HOME).unwrap();
        assert!(!road.is_open());
    }

    #[test]
    fn the_other_side_is_told_until_the_person_closes_it() {
        let place = Place::new("told");
        let road = place.road();
        let name = Some("Mac".to_owned());
        assert!(
            road.ends(HOME, Some(HOME), name, ForgottenBy::Them)
                .unwrap()
        );
        assert!(road.kept().unwrap().tells);
        road.stop_telling().unwrap();
        assert!(!road.kept().unwrap().tells && !road.is_open());
        assert!(road.ends(HOME, None, None, ForgottenBy::Us).unwrap());
    }

    #[test]
    fn using_it_again_holds_until_the_next_join() {
        let place = Place::new("again");
        let road = place.road();
        let us = ForgottenBy::Us;
        road.ends(HOME, Some(HOME), None, us).unwrap();
        road.reopen().unwrap();
        assert!(!road.ends(HOME, Some(HOME), None, us).unwrap() && road.is_open());
        road.joined(HOME).unwrap();
        assert!(road.is_open() && road.kept().is_none());
        assert!(road.ends(HOME, Some(HOME), None, us).unwrap() && !road.is_open());
    }
}
