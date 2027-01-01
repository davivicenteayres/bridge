use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ForgottenBy {
    Us,
    Them,
    Elsewhere,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeKept {
    pub is_closed: bool,
    pub machine: Option<String>,
    pub name: Option<String>,
    pub by: ForgottenBy,
    pub tells: bool,
    pub is_back: bool,
    pub is_waiting: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeView {
    pub is_closed: bool,
    pub is_waiting: bool,
    pub machine: Option<String>,
    pub name: Option<String>,
    pub by: Option<ForgottenBy>,
    pub tells: bool,
}

impl HomeView {
    pub fn of(is_closed: bool, kept: Option<HomeKept>) -> Self {
        Self {
            is_closed,
            is_waiting: kept.as_ref().is_some_and(|kept| kept.is_waiting),
            by: kept.as_ref().map(|kept| kept.by),
            tells: kept.as_ref().is_some_and(|kept| kept.tells),
            machine: kept.as_ref().and_then(|kept| kept.machine.clone()),
            name: kept.and_then(|kept| kept.name),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Leaving {
    pub gone: String,
    pub home: Option<String>,
    pub name: Option<String>,
    pub by: ForgottenBy,
    pub waits: bool,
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

    pub fn drops_the_key(&self) -> bool {
        let kept = self.kept();
        kept.is_some_and(|kept| kept.is_closed && kept.by == ForgottenBy::Us)
    }

    pub fn ends(&self, leaving: Leaving) -> io::Result<()> {
        let Leaving {
            gone,
            home,
            name,
            by,
            waits,
        } = leaving;
        let kept = self.kept();
        let same = kept.filter(|kept| kept.machine.as_ref() == Some(&gone));
        if same.is_none() && home.as_ref() != Some(&gone) {
            return Ok(());
        }
        let is_new = by == ForgottenBy::Us && same.as_ref().is_some_and(|kept| kept.by != by);
        let mut next = match same {
            Some(kept) if !kept.is_back && !is_new => {
                if !kept.is_closed && !kept.is_waiting {
                    return Ok(());
                }
                kept
            }
            before => HomeKept {
                is_closed: false,
                machine: Some(gone),
                name: name.or_else(|| before.and_then(|kept| kept.name)),
                by,
                tells: by != ForgottenBy::Us,
                is_back: false,
                is_waiting: true,
            },
        };
        next.is_closed = !waits || !self.is_open();
        next.is_waiting = !next.is_closed;
        self.keep(&next)
    }

    pub fn finish(&self) -> io::Result<()> {
        match self.kept() {
            Some(kept) if kept.is_waiting => self.keep(&HomeKept {
                is_closed: true,
                is_waiting: false,
                ..kept
            }),
            _ => Ok(()),
        }
    }

    pub fn joined(&self, machines: &[String]) -> io::Result<()> {
        let kept = self.kept().filter(|kept| {
            let machine = kept.machine.as_ref();
            !kept.is_back && machine.is_some_and(|machine| machines.contains(machine))
        });
        kept.map_or(Ok(()), |kept| {
            self.keep(&HomeKept {
                is_back: true,
                tells: false,
                ..kept
            })
        })
    }

    pub fn reopen(&self) -> io::Result<()> {
        let kept = self.kept();
        self.keep(&HomeKept {
            is_closed: false,
            by: kept.as_ref().map_or(ForgottenBy::Them, |kept| kept.by),
            is_back: kept.as_ref().is_some_and(|kept| kept.is_back),
            name: kept.as_ref().and_then(|kept| kept.name.clone()),
            machine: kept.and_then(|kept| kept.machine),
            tells: false,
            is_waiting: false,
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

    use super::ForgottenBy::{Elsewhere, Them, Us};
    use super::{ForgottenBy, HomeRoad, Leaving};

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

    fn leaving(gone: &str, home: Option<&str>, by: ForgottenBy) -> Leaving {
        Leaving {
            gone: gone.to_owned(),
            home: home.map(str::to_owned),
            name: Some("Mac".to_owned()),
            by,
            waits: false,
        }
    }

    #[test]
    fn only_a_clean_answer_opens_it() {
        let place = Place::new("clean");
        assert!(place.road().is_open());
        for text in ["", "{", "{}", "[]", r#"{"isClosed":false}"#] {
            assert!(!place.written(text).is_open(), "{text}");
        }
        let road = place.road();
        road.reopen().unwrap();
        assert!(road.is_open());
    }

    #[test]
    fn only_the_proven_one_closes_it_and_the_next_opening_still_knows() {
        let place = Place::new("proven");
        let road = place.road();
        road.ends(leaving(OTHER, Some(HOME), Us)).unwrap();
        road.ends(leaving(HOME, None, Us)).unwrap();
        assert!(road.is_open() && !road.drops_the_key());
        road.ends(leaving(HOME, Some(HOME), Us)).unwrap();
        assert!(!place.road().is_open() && place.road().drops_the_key());
        road.joined(&[HOME.to_owned()]).unwrap();
        assert!(!road.is_open());
    }

    #[test]
    fn only_a_yes_from_here_drops_the_key() {
        let place = Place::new("told");
        let road = place.road();
        for by in [Them, Elsewhere] {
            road.ends(leaving(HOME, Some(HOME), by)).unwrap();
            let kept = road.kept().unwrap();
            assert!(kept.tells && kept.by == by && !road.is_open() && !road.drops_the_key());
            road.stop_telling().unwrap();
            assert!(!road.kept().unwrap().tells && !road.is_open());
            road.ends(leaving(HOME, None, by)).unwrap();
            assert!(!road.kept().unwrap().tells, "told once");
            road.ends(leaving(HOME, None, Us)).unwrap();
            assert!(road.drops_the_key() && !road.kept().unwrap().tells);
            fs::remove_dir_all(&place.0).unwrap();
        }
    }

    #[test]
    fn using_it_again_holds_until_the_next_join_in_any_order() {
        let place = Place::new("again");
        let road = place.road();
        let back = [OTHER.to_owned(), HOME.to_owned()];
        road.ends(leaving(HOME, Some(HOME), Us)).unwrap();
        road.reopen().unwrap();
        road.ends(leaving(HOME, Some(HOME), Us)).unwrap();
        assert!(road.is_open());
        road.joined(&back).unwrap();
        road.ends(leaving(HOME, None, Us)).unwrap();
        assert!(!road.is_open(), "joined after using it again");
        road.joined(&back).unwrap();
        assert!(!road.is_open());
        road.reopen().unwrap();
        assert!(road.is_open());
        road.ends(leaving(HOME, None, Us)).unwrap();
        assert!(!road.is_open(), "joined before using it again");
        road.reopen().unwrap();
        road.ends(leaving(HOME, None, Us)).unwrap();
        assert!(road.is_open());
    }

    #[test]
    fn a_yes_from_here_counts_after_the_other_side_was_let_back() {
        let place = Place::new("later");
        let road = place.road();
        road.ends(leaving(HOME, Some(HOME), Them)).unwrap();
        road.reopen().unwrap();
        road.ends(leaving(HOME, None, Them)).unwrap();
        assert!(road.is_open());
        road.ends(leaving(HOME, None, Us)).unwrap();
        assert!(road.drops_the_key());
    }

    #[test]
    fn it_waits_for_what_is_going_and_never_opens_what_was_closed() {
        let place = Place::new("waits");
        let road = place.road();
        let busy = |by| Leaving {
            waits: true,
            ..leaving(HOME, Some(HOME), by)
        };
        road.ends(busy(Them)).unwrap();
        assert!(road.is_open() && place.road().kept().unwrap().is_waiting);
        road.finish().unwrap();
        assert!(!road.is_open() && !road.kept().unwrap().is_waiting);
        road.ends(busy(Us)).unwrap();
        assert!(!road.is_open() && road.drops_the_key());
        place.written("{");
        road.ends(busy(Them)).unwrap();
        assert!(!road.is_open());
    }
}

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn the_way_home_kept_by_every_earlier_bridge_still_reads() {
        let now = HomeKept {
            is_closed: true,
            machine: Some("02".repeat(32)),
            name: Some("Mac".to_owned()),
            by: ForgottenBy::Them,
            tells: true,
            is_back: true,
            is_waiting: true,
        };
        frozen::still_reads("home-road", &now);
        frozen::still_says("home-road-words", &[("by", frozen::words::<ForgottenBy>())]);
    }
}
