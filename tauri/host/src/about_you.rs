use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use std::{fmt, fs};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio::time::sleep;

use crate::called::clean;
use crate::kept;
use crate::link::ToBridge;
use crate::login::Provider;
use crate::peers::MachineId;
use crate::photo::Photo;

const FILE: &str = "you.json";
const LONGEST_NAME: usize = 40;
const TRIES_AFTER: [Duration; 3] = [
    Duration::ZERO,
    Duration::from_mins(1),
    Duration::from_mins(10),
];
const CLOCKS_DIFFER_BY: u64 = 5 * 60;

pub type Fetches =
    Box<dyn Fn(String) -> Pin<Box<dyn Future<Output = Option<Photo>> + Send>> + Send + Sync>;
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
        }
    }

    fn is_of(&self, told: &Told) -> bool {
        self.account.is_some() && self.account == told.account
    }
}

impl AboutYou {
    pub fn at(folder: &Path, here: MachineId, clock: Clock, fetches: Fetches) -> Arc<Self> {
        let kept = kept::read::<Kept>(folder, FILE).filter(|it| it.owner == here);
        Arc::new(Self {
            folder: folder.to_owned(),
            state: Mutex::new(State {
                kept: kept.unwrap_or_else(|| Kept::nothing(here)),
                login: 0,
                is_over: false,
            }),
            clock,
            fetches,
            changed: watch::Sender::default(),
        })
    }

    pub fn you(&self) -> You {
        let kept = &self.held().kept;
        You {
            machine: kept.owner,
            name: kept.name.as_ref().map(|it| it.what.clone()),
            provider: kept.provider,
            photo: kept.photo.as_ref().and_then(|it| it.what.clone()),
            has_account_photo: kept.account_photo.is_some(),
        }
    }

    pub async fn keep_telling(self: Arc<Self>, tells: impl Fn(ToBridge)) {
        let mut changed = self.changed.subscribe();
        loop {
            changed.mark_unchanged();
            tells(ToBridge::You(self.you()));
            if changed.changed().await.is_err() {
                return;
            }
        }
    }

    pub fn entered(self: &Arc<Self>, who: Entered<'_>) {
        let Entered {
            account,
            with,
            name,
            photo,
        } = who;
        let name = name.and_then(short);
        let mut login = 0;
        let kept = self.change(|state, now| {
            state.login += 1;
            login = state.login;
            let kept = &mut state.kept;
            let stamp = stamp(kept.owner, false, now);
            if kept.account.is_some() && kept.account != account {
                *kept = Kept::nothing(kept.owner);
            }
            (kept.account, kept.is_in) = (account, true);
            (kept.provider, kept.account_photo) = (Some(with), None);
            if !is_chosen(kept.name.as_ref()) {
                kept.name = name.map(|what| Dated { stamp, what });
            }
            if !is_chosen(kept.photo.as_ref()) {
                kept.photo = None;
            }
            Ok(())
        });
        if let (Ok(()), Some(place)) = (kept, photo) {
            let about = Arc::clone(self);
            tokio::spawn(async move {
                for wait in TRIES_AFTER {
                    sleep(wait).await;
                    if about.login() != login {
                        return;
                    }
                    if let Some(photo) = (about.fetches)(place.clone()).await {
                        return about.account_photo_came(login, photo);
                    }
                }
            });
        }
    }

    fn account_photo_came(&self, login: u64, photo: Photo) {
        let _ = self.change(|state, now| {
            if state.login != login {
                return Err(NotKept::NoAccountPhoto);
            }
            let kept = &mut state.kept;
            if !is_chosen(kept.photo.as_ref()) {
                kept.photo = Some(Dated {
                    stamp: stamp(kept.owner, false, now),
                    what: Some(photo.clone()),
                });
            }
            kept.account_photo = Some(photo);
            Ok(())
        });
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
        state.login = next.login;
        let bytes = serde_json::to_vec(&next.kept).map_err(|_| NotKept::Disk)?;
        if serde_json::to_vec(&state.kept).is_ok_and(|old| old == bytes) {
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

fn short(name: &str) -> Option<String> {
    let name: String = clean(name)?.chars().take(LONGEST_NAME).collect();
    Some(name.trim_end().to_owned())
}

#[cfg(test)]
mod tests;
