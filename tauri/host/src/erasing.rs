use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use iroh::SecretKey;
use serde_json::Value;

use crate::about_you::{can_be_read, is_in_an_account};
use crate::called::clean;
use crate::crossing::bundle::{new_file, new_folder};
use crate::crossing::ledger::{Ledger, sync_folder};
use crate::crossing::told::told;
use crate::disk::lock_soon;
use crate::keyring::{IDENTITY, read_identity};
use crate::peers::MachineId;
use crate::roster::{LIST, NAMES, is_key_name};
use crate::starting_again::{NEXT, OLD, READY};

pub mod here;
#[cfg(test)]
mod tests;

const OURS: &str = "KiwiBridge";
const BEING_CHECKED: &str = "KiwiBridge.a-conferir";
const BEING_ERASED: &str = "KiwiBridge.apagando-";
const PUT_ASIDE: &str = "KiwiBridge.de-lado-";
const LISTS: &str = "computers";
const MOVES: &str = "crossings";
const PROGRAM: &str = "installed";
const UPDATING: &str = "updating.json";
const SHARED_KEY_IS_GONE: &str = "shared-key-is-gone";
const GOES_TOO: &str = "goes-too";
const WORK: [&str; 3] = ["conversas-guardadas", "sobras", "resultados"];
const PARKED: &str = "game-mode";

pub struct Ground {
    data: PathBuf,
    log: Option<PathBuf>,
    patience: Duration,
}

impl Ground {
    pub const fn new(data: PathBuf, log: Option<PathBuf>, patience: Duration) -> Self {
        Self {
            data,
            log,
            patience,
        }
    }

    pub fn ours(&self) -> PathBuf {
        self.data.join(OURS)
    }

    fn is_safe(&self) -> bool {
        !cfg!(test) || self.data.starts_with(std::env::temp_dir())
    }

    fn named(&self, start: &str) -> io::Result<Vec<PathBuf>> {
        let inside = match fs::read_dir(&self.data) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            inside => inside?,
        };
        let mut found = Vec::new();
        for one in inside {
            let one = one?;
            let name = one.file_name();
            let is_one = name.to_str().is_some_and(|it| it.starts_with(start));
            if is_one && one.file_type()?.is_dir() {
                found.push(one.path());
            }
        }
        Ok(found)
    }

    fn next(&self, start: &str) -> PathBuf {
        let named = |number: u32| self.data.join(format!("{start}{number}"));
        let free = (1..).map(named).find(|it| !is_there(it));
        free.unwrap_or_else(|| named(0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Checking,
    Moved,
    LeftTheAccount,
    SharedKeyGone,
    KeysGone,
    RestGone,
}

pub trait Outside {
    fn leaves(&self, who: &SecretKey) -> impl Future<Output = bool>;
    fn deletes_the_shared_key(&self) -> bool;
    fn deletes_orders(&self, of: MachineId) -> bool;
    fn deletes_confirm(&self, name: &str) -> bool;
    fn goes_on_after(&self, _step: Step) -> bool {
        true
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Stays {
    Link(PathBuf),
    Open,
    Updating,
    Held(Held),
    Disk,
    Halfway,
    Cut,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub moves: Vec<String>,
    pub is_one_unread: bool,
    pub from_windows: Option<PathBuf>,
    pub parked: Option<PathBuf>,
    pub work: Vec<PathBuf>,
}

impl Held {
    fn is_nothing(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Erased {
    pub had_any: bool,
    pub had_others: bool,
    pub is_still_in_the_account: bool,
    pub is_a_key_left: bool,
    pub is_the_log_left: bool,
}

impl Erased {
    const fn and(self, other: Self) -> Self {
        Self {
            had_any: self.had_any || other.had_any,
            had_others: self.had_others || other.had_others,
            is_still_in_the_account: self.is_still_in_the_account || other.is_still_in_the_account,
            is_a_key_left: self.is_a_key_left || other.is_a_key_left,
            is_the_log_left: self.is_the_log_left || other.is_the_log_left,
        }
    }

    pub const fn is_clean(self) -> bool {
        !self.is_still_in_the_account && !self.is_a_key_left && !self.is_the_log_left
    }
}

impl From<io::Error> for Stays {
    fn from(_: io::Error) -> Self {
        Self::Disk
    }
}

pub fn has_a_rest(ground: &Ground) -> bool {
    is_there(&ground.data.join(BEING_CHECKED))
        || ground.named(BEING_ERASED).is_ok_and(|it| !it.is_empty())
}

pub async fn erase(ground: &Ground, outside: &impl Outside, now: u64) -> Result<Erased, Stays> {
    let before = finish(ground, outside).await?;
    let ours = ground.ours();
    if let Ok(facts) = fs::symlink_metadata(&ours)
        && facts.file_type().is_symlink()
    {
        return Err(Stays::Link(fs::read_link(&ours)?));
    }
    let asides = ground.named(PUT_ASIDE)?;
    let has_ours = has_something(&ours)?;
    for one in asides.iter().chain(has_ours.then_some(&ours)) {
        may_go(one, ground.patience, now)?;
    }
    let (first, others) = match (has_ours, asides.split_first()) {
        (true, _) => (ground.data.join(BEING_CHECKED), &asides[..]),
        (false, Some((first, others))) => (first.clone(), others),
        (false, None) => return Ok(before.and(drops_the_log(ground))),
    };
    if has_ours {
        fs::rename(&ours, &first).map_err(|why| match why.kind() {
            io::ErrorKind::PermissionDenied | io::ErrorKind::ResourceBusy => Stays::Open,
            _ => Stays::Disk,
        })?;
        sync_folder(&ground.data)?;
        after(outside, Step::Checking)?;
        if let Err(why) = may_go(&first, ground.patience, now) {
            gives_back(ground)?;
            return Err(why);
        }
    }
    let gone = ground.next(BEING_ERASED);
    if let Err(why) = says_who_goes_too(&first, others).and_then(|()| fs::rename(&first, &gone)) {
        gives_back(ground)?;
        return Err(why.into());
    }
    sync_folder(&ground.data)?;
    after(outside, Step::Moved)?;
    let erased = ends(ground, outside, true).await?;
    Ok(before.and(erased).and(drops_the_log(ground)))
}

pub async fn finish(ground: &Ground, outside: &impl Outside) -> Result<Erased, Stays> {
    if !ground.is_safe() {
        return Err(Stays::Disk);
    }
    gives_back(ground)?;
    ends(ground, outside, !is_there(&ground.ours())).await
}

async fn ends(
    ground: &Ground,
    outside: &impl Outside,
    takes_the_shared_key: bool,
) -> Result<Erased, Stays> {
    takes_who_goes_too(ground).map_err(|_| Stays::Halfway)?;
    let mut all = Erased::default();
    for rest in ground.named(BEING_ERASED)? {
        let emptied = empties(ground, &rest, outside, takes_the_shared_key).await;
        all = all.and(emptied.map_err(halfway)?);
    }
    Ok(all)
}

fn says_who_goes_too(first: &Path, others: &[PathBuf]) -> io::Result<()> {
    let names = others.iter().filter_map(|it| it.file_name()?.to_str());
    let names: Vec<_> = names.collect();
    let list = first.join(GOES_TOO);
    unless_missing(fs::remove_file(&list))?;
    if names.is_empty() {
        return Ok(());
    }
    let mut file = new_file(&list)?;
    file.write_all(names.join("\n").as_bytes())?;
    file.sync_all()
}

fn takes_who_goes_too(ground: &Ground) -> io::Result<()> {
    for rest in ground.named(BEING_ERASED)? {
        let list = rest.join(GOES_TOO);
        let names = match fs::read_to_string(&list) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => continue,
            names => names?,
        };
        for one in ground.named(PUT_ASIDE)? {
            let name = one.file_name().and_then(|it| it.to_str());
            if name.is_some_and(|name| names.lines().any(|it| it == name)) {
                fs::rename(&one, ground.next(BEING_ERASED))?;
            }
        }
        sync_folder(&ground.data)?;
        unless_missing(fs::remove_file(list))?;
    }
    Ok(())
}

fn halfway(why: Stays) -> Stays {
    match why {
        Stays::Disk => Stays::Halfway,
        why => why,
    }
}

fn gives_back(ground: &Ground) -> io::Result<()> {
    let checked = ground.data.join(BEING_CHECKED);
    if !is_there(&checked) {
        return Ok(());
    }
    let ours = ground.ours();
    if is_there(&ours) {
        fs::rename(&ours, ground.next(PUT_ASIDE))?;
    }
    fs::rename(&checked, &ours)?;
    sync_folder(&ground.data)
}

fn after(outside: &impl Outside, step: Step) -> Result<(), Stays> {
    outside.goes_on_after(step).then_some(()).ok_or(Stays::Cut)
}

async fn empties(
    ground: &Ground,
    gone: &Path,
    outside: &impl Outside,
    takes_the_shared_key: bool,
) -> Result<Erased, Stays> {
    let lists = gone.join(LISTS);
    let had_others = !computers_in(&lists).is_empty();
    let mut is_still_in_the_account = false;
    if is_in_an_account(&lists) || !can_be_read(&lists) {
        let who = File::open(lists.join(IDENTITY)).and_then(read_identity);
        is_still_in_the_account = match who {
            Ok(who) => !outside.leaves(&who).await,
            Err(_) => true,
        };
    }
    after(outside, Step::LeftTheAccount)?;
    let mark = gone.join(SHARED_KEY_IS_GONE);
    let mut are_keys_gone = true;
    if takes_the_shared_key && !is_there(&mark) {
        are_keys_gone = outside.deletes_the_shared_key();
        if are_keys_gone {
            new_file(&mark)?.sync_all()?;
        }
    }
    after(outside, Step::SharedKeyGone)?;
    for folder in [lists.clone(), lists.join(NEXT), lists.join(READY)] {
        for name in [IDENTITY, OLD] {
            are_keys_gone &= drops_orders(&folder.join(name), outside)?;
        }
        for name in names_in(&folder)? {
            are_keys_gone &= outside.deletes_confirm(&name);
        }
    }
    after(outside, Step::KeysGone)?;
    keeps_what_is_of_the_program(ground, gone)?;
    for one in fs::read_dir(gone)? {
        let one = one?;
        let name = one.file_name();
        if name == SHARED_KEY_IS_GONE || name == LISTS {
            continue;
        }
        if one.file_type()?.is_dir() {
            unless_missing(fs::remove_dir_all(one.path()))?;
        } else {
            unless_missing(fs::remove_file(one.path()))?;
        }
    }
    after(outside, Step::RestGone)?;
    if are_keys_gone {
        unless_missing(fs::remove_dir_all(&lists))?;
        unless_missing(fs::remove_dir_all(gone))?;
        sync_folder(&ground.data)?;
    }
    Ok(Erased {
        had_any: true,
        had_others,
        is_still_in_the_account,
        is_a_key_left: !are_keys_gone,
        is_the_log_left: false,
    })
}

fn drops_orders(identity: &Path, outside: &impl Outside) -> io::Result<bool> {
    match File::open(identity) {
        Ok(file) => Ok(read_identity(file).map_or(true, |secret| {
            outside.deletes_orders(MachineId::new(*secret.public().as_bytes()))
        })),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(why) => Err(why),
    }
}

fn names_in(folder: &Path) -> io::Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for file in [NAMES, "key-names.json.unreadable", LIST] {
        let text = match fs::read(folder.join(file)) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => continue,
            text => text?,
        };
        let words = String::from_utf8_lossy(&text);
        let words = words.split(|it: char| !it.is_ascii_hexdigit());
        names.extend(words.filter(|it| is_key_name(it)).map(str::to_owned));
    }
    Ok(names)
}

fn keeps_what_is_of_the_program(ground: &Ground, gone: &Path) -> io::Result<()> {
    let (from, ours) = (gone.join(PROGRAM), ground.ours());
    if !is_there(&from) || is_there(&ours.join(PROGRAM)) {
        return Ok(());
    }
    if !ours.is_dir() {
        new_folder(&ours)?;
    }
    fs::rename(from, ours.join(PROGRAM))?;
    sync_folder(&ours)
}

fn drops_the_log(ground: &Ground) -> Erased {
    let log = ground.log.as_deref();
    let is_left = log.is_some_and(|it| unless_missing(fs::remove_dir_all(it)).is_err());
    Erased {
        is_the_log_left: is_left,
        ..Erased::default()
    }
}

fn has_something(ours: &Path) -> io::Result<bool> {
    match fs::read_dir(ours) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(false),
        inside => Ok(inside?.any(|one| one.map_or(true, |it| it.file_name() != PROGRAM))),
    }
}

fn may_go(ours: &Path, patience: Duration, now: u64) -> Result<(), Stays> {
    let _lists = held(&ours.join(LISTS), patience)?;
    let _moves = held(&ours.join(MOVES), patience)?;
    if is_there(&ours.join(UPDATING)) {
        return Err(Stays::Updating);
    }
    let held = what_holds(ours, now);
    held.is_nothing().then_some(()).ok_or(Stays::Held(held))
}

fn held(folder: &Path, patience: Duration) -> Result<Option<File>, Stays> {
    let file = match OpenOptions::new()
        .read(true)
        .write(true)
        .open(folder.join("lock"))
    {
        Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(None),
        file => file?,
    };
    let since = Instant::now();
    loop {
        match lock_soon(&file) {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::WouldBlock) if since.elapsed() < patience => {}
            Err(TryLockError::WouldBlock) => return Err(Stays::Open),
            Err(TryLockError::Error(why)) => return Err(why.into()),
        }
    }
}

fn what_holds(ours: &Path, now: u64) -> Held {
    let moves = ours.join(MOVES);
    let listed = computers_in(&ours.join(LISTS));
    let machines = listed.keys().copied().collect();
    let held = Ledger::in_the_way_at(&moves, &machines, now);
    let names = listed
        .into_iter()
        .filter_map(|(it, name)| Some((it, name?)));
    let names = names.collect();
    Held {
        is_one_unread: held.is_none(),
        moves: held.iter().flatten().map(|it| told(it, &names)).collect(),
        from_windows: has_any(&moves, |it| it.ends_with(".json")).then_some(moves),
        parked: Some(ours.join(PARKED)).filter(|it| has_any(it, |name| name.contains("parked"))),
        work: WORK
            .map(|it| ours.join(it))
            .into_iter()
            .filter(|it| has_any(it, |_| true))
            .collect(),
    }
}

fn has_any(folder: &Path, is_one: impl Fn(&str) -> bool) -> bool {
    match fs::read_dir(folder) {
        Err(why) => why.kind() != io::ErrorKind::NotFound,
        Ok(mut inside) => inside.any(|one| {
            one.map_or(true, |it| {
                it.file_name().to_str().is_none_or(&is_one) && !is_empty_folder(&it.path())
            })
        }),
    }
}

fn is_empty_folder(path: &Path) -> bool {
    path.is_dir() && !has_any(path, |_| true)
}

fn computers_in(lists: &Path) -> BTreeMap<MachineId, Option<String>> {
    let text = fs::read(lists.join(LIST)).unwrap_or_default();
    let sealed: Value = serde_json::from_slice(&text).unwrap_or_default();
    let body = sealed["body"].as_str().unwrap_or_default();
    let list: Value = serde_json::from_str(body).unwrap_or_default();
    let bridges = list["bridges"].as_array().into_iter().flatten();
    bridges
        .filter_map(|it| {
            let machine = serde_json::from_value(it["theirs"]["identity"].clone()).ok()?;
            Some((machine, it["called"]["name"].as_str().and_then(clean)))
        })
        .collect()
}

fn is_there(path: &Path) -> bool {
    !matches!(fs::symlink_metadata(path), Err(why) if why.kind() == io::ErrorKind::NotFound)
}

fn unless_missing(done: io::Result<()>) -> io::Result<()> {
    match done {
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}
