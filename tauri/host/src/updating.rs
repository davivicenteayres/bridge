use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use aws_lc_rs::digest::{SHA256, digest};
use serde::{Deserialize, Serialize};

use crate::disk::lock_soon;
use crate::service::NAME as UNIT;

const PROGRAM: &str = "bridge-host";
const NEW: &str = ".bridge-host.novo";
const BEFORE: &str = "bridge-host.antes";
const NOTE: &str = "updating.json";
const INSTALLED: &str = "installed";
const LOCK: &str = "installing.lock";
const RECORDS: &str = "computers";
const ALWAYS_CHANGING: [&str; 2] = ["addresses.json", "logins.json"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Copied,
    Stopped,
    KeptBefore,
    Noted,
    UnitWritten,
    Swapped,
    Started,
    NoteGone,
    PutBack,
    UnitPutBack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    Installed,
    AlreadyThere,
    WentBack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Busy,
    DoesNotRead,
    JournalTorn,
    Older,
    Crossing,
    NotOurs,
    Unknown,
    NotWritten,
    System,
    NewStaysClosed,
    Cut,
}

pub struct Places {
    pub programs: PathBuf,
    pub unit: PathBuf,
    pub ours: PathBuf,
}

pub trait World {
    fn looks_at(&self, program: &Path) -> Result<(), Refused>;
    fn closes_the_door(&self) -> Result<(), Refused>;
    fn stops(&self) -> bool;
    fn is_still_free(&self) -> Result<(), Refused>;
    fn starts(&self) -> bool;
    fn answers(&self, sum: &str) -> bool;
    fn runs(&self, sum: &str) -> bool;
    fn goes_on_after(&self, _step: Step) -> bool {
        true
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Note {
    before: String,
    new: String,
    unit_before: String,
    records: BTreeMap<String, String>,
}

impl Places {
    pub fn of(home: &Path, units: &Path, ours: &Path) -> Self {
        Self {
            programs: home.join(".local").join("bin"),
            unit: units.join(UNIT),
            ours: ours.to_owned(),
        }
    }

    pub fn program(&self) -> PathBuf {
        self.programs.join(PROGRAM)
    }

    fn new_one(&self) -> PathBuf {
        self.programs.join(NEW)
    }

    fn before(&self) -> PathBuf {
        self.programs.join(BEFORE)
    }

    fn note(&self) -> PathBuf {
        self.ours.join(NOTE)
    }

    fn read_note(&self) -> Result<Option<Note>, Refused> {
        match fs::read(self.note()) {
            Ok(text) => serde_json::from_slice(&text)
                .map(Some)
                .map_err(|_| Refused::Unknown),
            Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(Refused::Unknown),
        }
    }
}

pub fn sum_of(path: &Path) -> io::Result<String> {
    let sum = digest(&SHA256, &fs::read(path)?);
    Ok(sum.as_ref().iter().map(|it| format!("{it:02x}")).collect())
}

fn sum_if_there(path: &Path) -> Result<Option<String>, Refused> {
    match sum_of(path) {
        Ok(sum) => Ok(Some(sum)),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(Refused::Unknown),
    }
}

fn sync_folder_of(path: &Path) -> io::Result<()> {
    path.parent()
        .map_or(Ok(()), |it| File::open(it)?.sync_all())
}

fn write(place: &Path, content: &[u8], mode: u32) -> io::Result<()> {
    let name = place.file_name().unwrap_or_default().to_string_lossy();
    let aside = place.with_file_name(format!(".{}.tmp", name.trim_start_matches('.')));
    let mut file = File::create(&aside)?;
    file.write_all(content)?;
    file.set_permissions(fs::Permissions::from_mode(mode))?;
    file.sync_all()?;
    fs::rename(&aside, place)?;
    sync_folder_of(place)
}

fn delete(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why),
        Err(_) if path.parent().is_some_and(|it| !it.exists()) => Ok(()),
        _ => sync_folder_of(path),
    }
}

fn records(folder: &Path) -> io::Result<BTreeMap<String, String>> {
    let mut sums = BTreeMap::new();
    let mut left = vec![folder.to_owned()];
    while let Some(at) = left.pop() {
        let inside = match fs::read_dir(&at) {
            Ok(inside) => inside,
            Err(why) if why.kind() == io::ErrorKind::NotFound => continue,
            Err(why) => return Err(why),
        };
        for one in inside {
            let one = one?;
            let (path, kind) = (one.path(), one.file_type()?);
            let name = one.file_name().to_string_lossy().into_owned();
            if kind.is_dir() {
                left.push(path);
            } else if kind.is_file() && !ALWAYS_CHANGING.contains(&name.as_str()) {
                let inside = path.strip_prefix(folder).unwrap_or(&path);
                sums.insert(inside.to_string_lossy().into_owned(), sum_of(&path)?);
            }
        }
    }
    Ok(sums)
}

fn after(world: &impl World, step: Step) -> Result<(), Refused> {
    world.goes_on_after(step).then_some(()).ok_or(Refused::Cut)
}

fn opens(world: &impl World, sum: &str) -> bool {
    world.starts() && world.answers(sum)
}

pub fn alone(places: &Places) -> Result<File, Refused> {
    let lock = File::create(places.ours.join(LOCK)).map_err(|_| Refused::NotWritten)?;
    lock_soon(&lock).map_err(|_| Refused::Busy)?;
    Ok(lock)
}

fn clears(world: &impl World) -> Result<(), Refused> {
    world.closes_the_door()?;
    let cleared = if world.stops() {
        world.is_still_free()
    } else {
        Err(Refused::System)
    };
    if cleared.is_err() {
        let _ = world.starts();
    }
    cleared
}

pub fn install(
    world: &impl World,
    places: &Places,
    from: &Path,
    unit: &str,
) -> Result<Done, Refused> {
    for folder in [&places.programs, &places.ours] {
        fs::create_dir_all(folder).map_err(|_| Refused::NotWritten)?;
    }
    if let Some(folder) = places.unit.parent() {
        fs::create_dir_all(folder).map_err(|_| Refused::NotWritten)?;
    }
    let _alone = alone(places)?;
    let new = sum_of(from).map_err(|_| Refused::Unknown)?;
    let went_back = finish_the_last(world, places)?;
    let here = sum_if_there(&places.program())?;
    if went_back && places.read_note()?.is_none() && here.as_ref() != Some(&new) {
        return replace(world, places, from, unit, here, &new);
    }
    if went_back {
        return Ok(Done::WentBack);
    }
    if here.as_ref() == Some(&new) {
        return adopt(world, places, unit, &new);
    }
    replace(world, places, from, unit, here, &new)
}

fn finish_the_last(world: &impl World, places: &Places) -> Result<bool, Refused> {
    let Some(note) = places.read_note()? else {
        return Ok(false);
    };
    let here = sum_if_there(&places.program())?;
    if here.as_ref() == Some(&note.before) {
        delete(&places.note()).map_err(|_| Refused::NotWritten)?;
        return Ok(false);
    }
    if here.as_ref() != Some(&note.new) {
        return Err(Refused::Unknown);
    }
    if opens(world, &note.new) {
        settle(places, &note.new)?;
        return Ok(false);
    }
    go_back(world, places, &note)?;
    Ok(true)
}

fn settle(places: &Places, sum: &str) -> Result<(), Refused> {
    let kept = write(&places.ours.join(INSTALLED), sum.as_bytes(), 0o600)
        .and_then(|()| delete(&places.note()))
        .and_then(|()| delete(&places.before()));
    kept.map_err(|_| Refused::NotWritten)
}

fn is_ours_from_now(places: &Places, sum: &str) -> Result<(), Refused> {
    let file = places.ours.join(INSTALLED);
    let mut sums = match fs::read_to_string(&file) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => String::new(),
        sums => sums.map_err(|_| Refused::NotWritten)?,
    };
    if sums.lines().any(|it| it == sum) {
        return Ok(());
    }
    if !sums.is_empty() && !sums.ends_with('\n') {
        sums.push('\n');
    }
    sums.push_str(sum);
    sums.push('\n');
    write(&file, sums.as_bytes(), 0o600).map_err(|_| Refused::NotWritten)
}

fn adopt(world: &impl World, places: &Places, unit: &str, sum: &str) -> Result<Done, Refused> {
    is_ours_from_now(places, sum)?;
    let is_same = fs::read_to_string(&places.unit).is_ok_and(|it| it == unit);
    if is_same && world.runs(sum) {
        settle(places, sum)?;
        return Ok(Done::AlreadyThere);
    }
    let had_service = places.unit.exists();
    if had_service {
        clears(world)?;
    } else {
        world.closes_the_door()?;
        world.is_still_free()?;
    }
    if !is_same {
        if write(&places.unit, unit.as_bytes(), 0o644).is_err() {
            if had_service {
                let _ = world.starts();
            }
            return Err(Refused::NotWritten);
        }
        after(world, Step::UnitWritten)?;
    }
    if !opens(world, sum) {
        return Err(Refused::System);
    }
    settle(places, sum)?;
    Ok(if is_same {
        Done::AlreadyThere
    } else {
        Done::Installed
    })
}

fn is_ours(places: &Places, here: &str) -> bool {
    fs::read_to_string(places.ours.join(INSTALLED))
        .is_ok_and(|it| it.lines().any(|one| one == here))
}

fn replace(
    world: &impl World,
    places: &Places,
    from: &Path,
    unit: &str,
    here: Option<String>,
    new: &str,
) -> Result<Done, Refused> {
    if here.as_ref().is_some_and(|it| !is_ours(places, it)) {
        return Err(Refused::NotOurs);
    }
    world.looks_at(from)?;
    let program = fs::read(from).map_err(|_| Refused::Unknown)?;
    write(&places.new_one(), &program, 0o755).map_err(|_| Refused::NotWritten)?;
    if sum_of(&places.new_one()).ok().as_deref() != Some(new) {
        return Err(Refused::NotWritten);
    }
    after(world, Step::Copied)?;
    let Some(before) = here.filter(|_| places.unit.exists()) else {
        is_ours_from_now(places, new)?;
        fs::rename(places.new_one(), places.program())
            .and_then(|()| sync_folder_of(&places.program()))
            .map_err(|_| Refused::NotWritten)?;
        after(world, Step::Swapped)?;
        return adopt(world, places, unit, new);
    };
    clears(world)?;
    after(world, Step::Stopped)?;
    if let Err(why) = swap(world, places, unit, before.clone(), new) {
        if why != Refused::Cut && sum_of(&places.program()).is_ok_and(|it| it == before) {
            let _ = delete(&places.note());
            let _ = world.starts();
        }
        return Err(why);
    }
    if opens(world, new) {
        after(world, Step::Started)?;
        settle(places, new)?;
        after(world, Step::NoteGone)?;
        return Ok(Done::Installed);
    }
    let note = places.read_note()?.ok_or(Refused::NewStaysClosed)?;
    go_back(world, places, &note)?;
    Ok(Done::WentBack)
}

fn swap(
    world: &impl World,
    places: &Places,
    unit: &str,
    before: String,
    new: &str,
) -> Result<(), Refused> {
    let failed = |_: io::Error| Refused::NotWritten;
    let old = fs::read(places.program()).map_err(failed)?;
    write(&places.before(), &old, 0o755).map_err(failed)?;
    after(world, Step::KeptBefore)?;
    let both = format!("{before}\n{new}\n");
    write(&places.ours.join(INSTALLED), both.as_bytes(), 0o600).map_err(failed)?;
    let note = Note {
        before,
        new: new.to_owned(),
        unit_before: fs::read_to_string(&places.unit).map_err(failed)?,
        records: records(&places.ours.join(RECORDS)).map_err(failed)?,
    };
    let text = serde_json::to_vec(&note).map_err(|_| Refused::NotWritten)?;
    write(&places.note(), &text, 0o600).map_err(failed)?;
    after(world, Step::Noted)?;
    write(&places.unit, unit.as_bytes(), 0o644).map_err(failed)?;
    after(world, Step::UnitWritten)?;
    fs::rename(places.new_one(), places.program())
        .and_then(|()| sync_folder_of(&places.program()))
        .map_err(failed)?;
    after(world, Step::Swapped)
}

fn go_back(world: &impl World, places: &Places, note: &Note) -> Result<(), Refused> {
    let failed = |_: io::Error| Refused::NotWritten;
    if !world.stops() {
        return Err(Refused::System);
    }
    let is_untouched = records(&places.ours.join(RECORDS)).is_ok_and(|it| it == note.records);
    let is_whole = sum_of(&places.before()).is_ok_and(|it| it == note.before);
    if !is_untouched || !is_whole || places.read_note()?.is_none() {
        return Err(Refused::NewStaysClosed);
    }
    let old = fs::read(places.before()).map_err(failed)?;
    write(&places.program(), &old, 0o755).map_err(failed)?;
    after(world, Step::PutBack)?;
    write(&places.unit, note.unit_before.as_bytes(), 0o644).map_err(failed)?;
    after(world, Step::UnitPutBack)?;
    delete(&places.note()).map_err(failed)?;
    if !opens(world, &note.before) {
        return Err(Refused::System);
    }
    delete(&places.before()).map_err(failed)
}

pub fn is_halfway(places: &Places, mine: &Path) -> bool {
    match places.read_note() {
        Ok(Some(note)) => sum_of(mine).map_or(true, |mine| note.new == mine),
        Ok(None) => false,
        Err(_) => true,
    }
}

pub fn is_noted(places: &Places) -> bool {
    places.note().exists()
}

pub fn it_opened(places: &Places) -> io::Result<()> {
    delete(&places.note())
}

pub fn remove(places: &Places) -> Result<bool, Refused> {
    let here = sum_if_there(&places.program())?;
    let goes = here.is_some_and(|it| {
        is_ours(places, &it)
            || places
                .read_note()
                .is_ok_and(|note| note.is_some_and(|note| note.before == it || note.new == it))
    });
    if goes {
        delete(&places.program()).map_err(|_| Refused::NotWritten)?;
    }
    let left = [
        places.before(),
        places.new_one(),
        places.note(),
        places.ours.join(INSTALLED),
    ];
    let had_more = left.iter().any(|it| it.exists());
    for one in left {
        delete(&one).map_err(|_| Refused::NotWritten)?;
    }
    Ok(goes || had_more)
}

#[cfg(test)]
mod tests;
