use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use std::{fmt, fs};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio::time::{sleep, timeout};

use crate::called::clean;
use crate::kept::{self, Known};
use crate::link::ToBridge;
use crate::login::Provider;
use crate::peers::MachineId;
use crate::photo::{Photo, Unopened};

const FILE: &str = "you.json";
const LONGEST_NAME: usize = 40;
const TRIES_AFTER: [Duration; 3] = [
    Duration::ZERO,
    Duration::from_mins(1),
    Duration::from_mins(10),
];
const OPENS_IN: Duration = Duration::from_mins(1);
const CLOCKS_DIFFER_BY: u64 = 5 * 60;

pub type Fetches =
    Box<dyn Fn(String) -> Pin<Box<dyn Future<Output = Option<Unopened>> + Send>> + Send + Sync>;
pub type Clock = Box<dyn Fn() -> u64 + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stamp {
    is_chosen: bool,
    at: u64,
    by: MachineId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Dated<T> {
    pub stamp: Stamp,
    pub what: T,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Told {
    pub account: Option<String>,
    pub name: Option<Dated<String>>,
    pub has_photo: Option<Dated<bool>>,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct You {
    pub machine: MachineId,
    pub name: Option<String>,
    pub provider: Option<Provider>,
    pub photo: Option<Photo>,
    pub has_account_photo: bool,
    pub uses_account_photo: bool,
}

impl fmt::Debug for Told {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Told")
    }
}

impl fmt::Debug for You {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("You")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ToOpen {
    pub number: u64,
    #[serde(flatten)]
    pub photo: Unopened,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenedPhoto {
    pub number: u64,
    pub pixels: Option<Photo>,
}

pub struct Entered<'a> {
    pub account: Option<String>,
    pub with: Provider,
    pub name: Option<&'a str>,
    pub photo: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotKept {
    NoName,
    NoAccountPhoto,
    Disk,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Kept {
    owner: MachineId,
    account: Option<String>,
    is_in: bool,
    provider: Option<Provider>,
    name: Option<Dated<String>>,
    photo: Option<Dated<Option<Photo>>>,
    account_photo: Option<Photo>,
    coming: Option<Coming>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Coming {
    place: String,
    failed: usize,
    shown: usize,
}

struct State {
    kept: Kept,
    login: u64,
    is_over: bool,
}

pub struct AboutYou {
    folder: PathBuf,
    state: Mutex<State>,
    clock: Clock,
    fetches: Fetches,
    changed: watch::Sender<()>,
}

impl Kept {
    const fn nothing(owner: MachineId) -> Self {
        Self {
            owner,
            account: None,
            is_in: false,
            provider: None,
            name: None,
            photo: None,
            account_photo: None,
            coming: None,
        }
    }

    fn gives_up_on_the_photo(&mut self) {
        let most = TRIES_AFTER.len();
        let still = |it: &Coming| it.failed < most && it.shown < most;
        self.coming = self.coming.take().filter(still);
    }

    fn with(mut self, older: Self) -> Self {
        if older.owner != self.owner || older.account != self.account {
            return self;
        }
        if later(older.name.as_ref(), self.name.as_ref()) {
            self.name = older.name;
        }
        if later(older.photo.as_ref(), self.photo.as_ref()) {
            self.photo = older.photo;
        }
        self.account_photo = self.account_photo.or(older.account_photo);
        self
    }

    fn is_of(&self, told: &Told) -> bool {
        self.account.is_some() && self.account == told.account
    }
}

pub fn can_be_read(folder: &Path) -> bool {
    !folder.join(FILE).exists() || kept::read::<Kept>(folder, FILE).is_some()
}

pub fn is_in_an_account(folder: &Path) -> bool {
    kept::read::<Kept>(folder, FILE).is_some_and(|it| it.is_in)
}

impl AboutYou {
    pub fn at(folder: &Path, here: MachineId, clock: Clock, fetches: Fetches) -> Arc<Self> {
        let Known { what, may_write } =
            kept::with_what_waited(folder, FILE, |kept: Option<Kept>, older| match kept {
                None => Some(older),
                Some(kept) => Some(kept.with(older)),
            });
        let kept = what.filter(|it| it.owner == here);
        let mut kept = kept.unwrap_or_else(|| Kept::nothing(here));
        kept.gives_up_on_the_photo();
        Arc::new(Self {
            folder: folder.to_owned(),
            state: Mutex::new(State {
                kept,
                login: 0,
                is_over: !may_write,
            }),
            clock,
            fetches,
            changed: watch::Sender::default(),
        })
    }

    pub fn you(&self) -> You {
        let kept = &self.held().kept;
        let photo = kept.photo.as_ref().and_then(|it| it.what.clone());
        You {
            machine: kept.owner,
            uses_account_photo: photo.is_some() && photo == kept.account_photo,
            name: kept.name.as_ref().map(|it| it.what.clone()),
            provider: kept.provider,
            photo,
            has_account_photo: kept.account_photo.is_some(),
        }
    }

    pub async fn keep_telling(self: Arc<Self>, tells: impl Fn(ToBridge)) {
        let (mut changed, mut last) = (self.changed.subscribe(), None);
        loop {
            changed.mark_unchanged();
            let you = self.you();
            if last.as_ref() != Some(&you) {
                tells(ToBridge::You(you.clone()));
                last = Some(you);
            }
            if changed.changed().await.is_err() {
                return;
            }
        }
    }

    pub async fn keep_opening(
        self: Arc<Self>,
        tells: impl Fn(ToBridge),
        mut opened: watch::Receiver<Option<OpenedPhoto>>,
    ) {
        let (mut changed, mut number) = (self.changed.subscribe(), 0);
        loop {
            changed.mark_unchanged();
            let (login, coming) = {
                let state = self.held();
                (state.login, state.kept.coming.clone())
            };
            let Some(Coming { place, failed, .. }) = coming else {
                if changed.changed().await.is_err() {
                    return;
                }
                continue;
            };
            number += 1;
            let opens = async {
                sleep(TRIES_AFTER.get(failed).copied().unwrap_or_default()).await;
                let photo = (self.fetches)(place).await?;
                self.is_shown(login).ok()?;
                opened.mark_unchanged();
                tells(ToBridge::AccountPhoto(ToOpen { number, photo }));
                let is_it =
                    |it: &Option<OpenedPhoto>| it.as_ref().is_some_and(|it| it.number == number);
                let answer = timeout(OPENS_IN, opened.wait_for(is_it)).await.ok()?;
                answer.ok()?.clone()?.pixels
            };
            let photo = tokio::select! {
                photo = opens => photo,
                () = self.is_another_login(login) => continue,
            };
            let kept = match photo {
                Some(photo) => self.account_photo_came(login, photo),
                None => self.did_not_come(login),
            };
            if kept == Err(NotKept::Disk) {
                return;
            }
        }
    }

    async fn is_another_login(&self, login: u64) {
        let mut changed = self.changed.subscribe();
        while self.login() == login {
            if changed.changed().await.is_err() {
                return;
            }
        }
    }

    fn is_shown(&self, login: u64) -> Result<(), NotKept> {
        self.change(|state, _| {
            let coming = state.kept.coming.as_mut().filter(|_| state.login == login);
            coming.ok_or(NotKept::NoAccountPhoto)?.shown += 1;
            Ok(())
        })
    }

    fn did_not_come(&self, login: u64) -> Result<(), NotKept> {
        self.change(|state, _| {
            let coming = state.kept.coming.as_mut().filter(|_| state.login == login);
            coming.ok_or(NotKept::NoAccountPhoto)?.failed += 1;
            state.kept.gives_up_on_the_photo();
            Ok(())
        })
    }

    pub fn entered(&self, who: Entered<'_>) {
        let Entered {
            account,
            with,
            name,
            photo,
        } = who;
        let name = name.and_then(short);
        let _ = self.change(|state, now| {
            state.login += 1;
            let kept = &mut state.kept;
            let stamp = stamp(kept.owner, false, now);
            if kept.account.is_some() && kept.account != account {
                *kept = Kept::nothing(kept.owner);
            }
            (kept.account, kept.is_in) = (account, true);
            (kept.provider, kept.account_photo) = (Some(with), None);
            kept.coming = photo.map(|place| Coming {
                place,
                failed: 0,
                shown: 0,
            });
            if !is_chosen(kept.name.as_ref()) {
                kept.name = name.map(|what| Dated { stamp, what });
            }
            if !is_chosen(kept.photo.as_ref()) {
                kept.photo = None;
            }
            Ok(())
        });
    }

    fn account_photo_came(&self, login: u64, photo: Photo) -> Result<(), NotKept> {
        self.change(|state, now| {
            if state.login != login || state.kept.coming.is_none() {
                return Err(NotKept::NoAccountPhoto);
            }
            let kept = &mut state.kept;
            if !is_chosen(kept.photo.as_ref()) {
                kept.photo = Some(Dated {
                    stamp: stamp(kept.owner, false, now),
                    what: Some(photo.clone()),
                });
            }
            (kept.account_photo, kept.coming) = (Some(photo), None);
            Ok(())
        })
    }

    pub fn rename(&self, name: &str) -> Result<(), NotKept> {
        let what = short(name).ok_or(NotKept::NoName)?;
        self.change(|State { kept, .. }, now| {
            let stamp = chosen(kept.owner, kept.name.as_ref(), now);
            kept.name = Some(Dated { stamp, what });
            Ok(())
        })
    }

    pub fn choose_photo(&self, photo: Option<Photo>) -> Result<(), NotKept> {
        self.change(|State { kept, .. }, now| {
            let stamp = chosen(kept.owner, kept.photo.as_ref(), now);
            kept.photo = Some(Dated { stamp, what: photo });
            Ok(())
        })
    }

    pub fn use_account_photo(&self) -> Result<(), NotKept> {
        self.change(|State { kept, .. }, now| {
            let what = kept.account_photo.clone();
            let what = Some(what.ok_or(NotKept::NoAccountPhoto)?);
            let stamp = chosen(kept.owner, kept.photo.as_ref(), now);
            kept.photo = Some(Dated { stamp, what });
            Ok(())
        })
    }

    pub fn leaves(&self, is_leaving: bool) {
        let _ = self.change(|State { kept, .. }, _| {
            kept.is_in = !is_leaving && kept.account.is_some();
            if is_leaving {
                kept.coming = None;
            }
            Ok(())
        });
    }

    pub fn account_is_gone(&self, login: u64) {
        let _ = self.change(|state, _| {
            if state.login == login && state.kept.is_in {
                state.login += 1;
                state.kept = Kept::nothing(state.kept.owner);
            }
            Ok(())
        });
    }

    pub fn is_over(&self) {
        let mut state = self.held();
        state.is_over = true;
        state.kept = Kept::nothing(state.kept.owner);
        let _ = fs::remove_file(self.folder.join(FILE));
    }

    pub fn login(&self) -> u64 {
        self.held().login
    }

    pub fn told(&self) -> Told {
        let kept = &self.held().kept;
        if kept.account.is_none() {
            return Told::default();
        }
        Told {
            account: kept.account.clone(),
            name: kept.name.clone(),
            has_photo: kept.photo.as_ref().map(|it| Dated {
                stamp: it.stamp,
                what: it.what.is_some(),
            }),
        }
    }

    pub fn photo_of(&self, stamp: Stamp) -> Option<Photo> {
        let kept = &self.held().kept;
        let photo = kept.photo.as_ref().filter(|it| it.stamp == stamp)?;
        photo.what.clone()
    }

    pub fn wants(&self, told: &Told) -> Option<Dated<bool>> {
        let now = (self.clock)();
        let State { kept, .. } = &*self.held();
        let photo = told.has_photo.clone().filter(|_| kept.is_of(told));
        photo.filter(|it| is_newer(it.stamp, kept.photo.as_ref(), now))
    }

    pub fn take(&self, login: u64, told: &Told, photo: Option<Dated<Option<Photo>>>) {
        let _ = self.change(|state, now| {
            let State {
                kept, login: ours, ..
            } = state;
            if *ours != login || !kept.is_of(told) {
                return Ok(());
            }
            if let Some(Dated { stamp, what }) = told.name.as_ref()
                && let Some(what) = short(what)
                && is_newer(*stamp, kept.name.as_ref(), now)
            {
                let stamp = *stamp;
                kept.name = Some(Dated { stamp, what });
            }
            if let Some(photo) = photo
                && is_newer(photo.stamp, kept.photo.as_ref(), now)
            {
                kept.photo = Some(photo);
            }
            Ok(())
        });
    }

    fn change(
        &self,
        how: impl FnOnce(&mut State, u64) -> Result<(), NotKept>,
    ) -> Result<(), NotKept> {
        let now = (self.clock)();
        let mut state = self.held();
        if state.is_over {
            return Err(NotKept::Disk);
        }
        let mut next = State {
            kept: state.kept.clone(),
            ..*state
        };
        how(&mut next, now)?;
        let is_another = state.login != next.login;
        state.login = next.login;
        let bytes = serde_json::to_vec(&next.kept).map_err(|_| NotKept::Disk)?;
        if serde_json::to_vec(&state.kept).is_ok_and(|old| old == bytes) {
            drop(state);
            if is_another {
                self.changed.send_replace(());
            }
            return Ok(());
        }
        kept::write(&self.folder, FILE, &bytes).map_err(|_| NotKept::Disk)?;
        *state = next;
        drop(state);
        self.changed.send_replace(());
        Ok(())
    }

    fn held(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

const fn stamp(by: MachineId, is_chosen: bool, at: u64) -> Stamp {
    Stamp { is_chosen, at, by }
}

fn is_chosen<T>(kept: Option<&Dated<T>>) -> bool {
    kept.is_some_and(|it| it.stamp.is_chosen)
}

fn chosen<T>(by: MachineId, last: Option<&Dated<T>>, now: u64) -> Stamp {
    let last = last.filter(|it| is_of_now(it.stamp, now));
    let after = last.map_or(0, |it| it.stamp.at + 1);
    stamp(by, true, now.max(after))
}

const fn is_of_now(stamp: Stamp, now: u64) -> bool {
    stamp.at <= now.saturating_add(CLOCKS_DIFFER_BY)
}

fn is_newer<T>(stamp: Stamp, ours: Option<&Dated<T>>, now: u64) -> bool {
    is_of_now(stamp, now) && ours.is_none_or(|ours| stamp > ours.stamp)
}

fn later<T>(one: Option<&Dated<T>>, other: Option<&Dated<T>>) -> bool {
    one.map(|it| it.stamp) > other.map(|it| it.stamp)
}

fn short(name: &str) -> Option<String> {
    let name: String = clean(name)?.chars().take(LONGEST_NAME).collect();
    Some(name.trim_end().to_owned())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    fn named(name: &str, at: u64, account: &str) -> Kept {
        let machine = MachineId::new([1; 32]);
        Kept {
            account: Some(account.to_owned()),
            name: Some(Dated {
                stamp: stamp(machine, true, at),
                what: name.to_owned(),
            }),
            ..Kept::nothing(machine)
        }
    }

    #[test]
    fn a_profile_that_waited_gives_back_only_what_is_later_and_of_the_same_account() {
        let now = || named("Agora", 20, "a");
        let name = |kept: Kept| kept.name.unwrap().what;
        assert_eq!(name(now().with(named("Depois", 30, "a"))), "Depois");
        assert_eq!(name(now().with(named("Antes", 10, "a"))), "Agora");
        assert_eq!(name(now().with(named("Outra", 30, "b"))), "Agora");
    }

    #[test]
    fn a_profile_an_older_bridge_cannot_read_waits_aside() {
        let folder = crate::roster::tests::Folder::new();
        fs::create_dir(&folder.0).unwrap();
        fs::write(folder.0.join(FILE), "{}").unwrap();
        let machine = MachineId::new([1; 32]);
        let open = || {
            let fetches: Fetches = Box::new(|_| Box::pin(std::future::ready(None)));
            AboutYou::at(&folder.0, machine, Box::new(|| 20), fetches)
        };
        open();
        let aside = folder.0.join(format!("{FILE}.unread-1"));
        assert_eq!(fs::read(&aside).unwrap(), b"{}");
        let newer = serde_json::to_vec(&named("Pessoa", 10, "a")).unwrap();
        fs::write(&aside, newer).unwrap();
        assert_eq!(open().you().name.as_deref(), Some("Pessoa"));
        assert!(!aside.exists());
    }

    #[test]
    fn the_profile_kept_by_every_earlier_bridge_still_reads() {
        let machine = MachineId::new([1; 32]);
        let stamp = Stamp {
            is_chosen: true,
            at: 1_000_000,
            by: machine,
        };
        let photo = Photo::of(vec![7; 128 * 128 * 3]).unwrap();
        let now = Kept {
            owner: machine,
            account: Some("a1".repeat(16)),
            is_in: true,
            provider: Some(Provider::GitHub),
            name: Some(Dated {
                stamp,
                what: "Pessoa".to_owned(),
            }),
            photo: Some(Dated { stamp, what: None }),
            account_photo: Some(photo),
            coming: Some(Coming {
                place: "https://avatars.githubusercontent.com/u/1".to_owned(),
                failed: 1,
                shown: 2,
            }),
        };
        frozen::still_reads("you", &now);
        frozen::still_says("you-words", &[("provider", frozen::words::<Provider>())]);
    }
}
