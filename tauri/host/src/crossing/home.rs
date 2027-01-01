use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::bundle::{new_file, new_folder};
use super::ledger::sync_folder;

const LONGEST_FOLDER_NAME: usize = 200;
const BLOCK: usize = 64 * 1024;
const RECORD: &str = "placing.json";
const BEFORE_TALK: &str = "before.jsonl";
const BEFORE_BESIDE: &str = "before";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TalkId(String);

impl TalkId {
    pub fn new(text: &str) -> Option<Self> {
        let is_one = text.len() == 36
            && text.bytes().enumerate().all(|(place, letter)| match place {
                8 | 13 | 18 | 23 => letter == b'-',
                _ => matches!(letter, b'0'..=b'9' | b'a'..=b'f'),
            });
        is_one.then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug)]
pub enum HomeError {
    Twice,
    NotTheSameTalk,
    FolderName,
    Changed,
    Disk(io::Error),
}

impl From<io::Error> for HomeError {
    fn from(why: io::Error) -> Self {
        Self::Disk(why)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Talk {
    pub file: PathBuf,
    pub beside: PathBuf,
}

impl Talk {
    fn within(folder: &Path, id: &TalkId) -> Self {
        Self {
            file: folder.join(format!("{}.jsonl", id.0)),
            beside: folder.join(&id.0),
        }
    }

    fn unpacked(folder: &Path) -> Self {
        Self {
            file: folder.join("talk.jsonl"),
            beside: folder.join("beside"),
        }
    }

    fn is_free(&self) -> io::Result<bool> {
        Ok(!is_there(&self.file)? && !is_there(&self.beside)?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Stage {
    Placing,
    PuttingBack,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    stage: Stage,
    new: Talk,
    before: Option<Talk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    aside: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct Placing {
    pub new: Talk,
    before: Option<Talk>,
    pub aside: Option<PathBuf>,
}

pub struct Home {
    projects: PathBuf,
}

impl Home {
    pub const fn at(projects: PathBuf) -> Self {
        Self { projects }
    }

    pub fn find(&self, id: &TalkId) -> Result<Option<Talk>, HomeError> {
        let folders = match fs::read_dir(&self.projects) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(None),
            folders => folders?,
        };
        let mut found = None;
        for folder in folders {
            let talk = Talk::within(&folder?.path(), id);
            if is_there(&talk.file)? && found.replace(talk).is_some() {
                return Err(HomeError::Twice);
            }
        }
        Ok(found)
    }

    pub fn can_take(&self, folder: &Path, crossings: &Path) -> Result<(), HomeError> {
        folder_name(folder)?;
        fs::create_dir_all(&self.projects)?;
        let probe = crossings.join("probe");
        gone(fs::remove_file(&probe))?;
        drop(new_file(&probe)?);
        let there = self.projects.join(".kiwibridge-probe");
        let moved = fs::rename(&probe, &there);
        gone(fs::remove_file(&probe))?;
        gone(fs::remove_file(&there))?;
        Ok(moved?)
    }

    pub fn fits(
        &self,
        id: &TalkId,
        folder: &Path,
        unpacked: &Path,
        aside: Option<&Path>,
    ) -> Result<Placing, HomeError> {
        let new = Talk::within(&self.projects.join(folder_name(folder)?), id);
        let before = self.find(id)?;
        let mut goes_aside = None;
        match &before {
            Some(before) => {
                match (goes_on(before, &Talk::unpacked(unpacked)), aside) {
                    (Err(HomeError::NotTheSameTalk), Some(aside)) => {
                        goes_aside = Some(aside.join(&id.0));
                    }
                    (told, _) => told?,
                }
                if *before != new && !new.is_free()? {
                    return Err(HomeError::Changed);
                }
            }
            None if !new.is_free()? => return Err(HomeError::Changed),
            None => {}
        }
        Ok(Placing {
            new,
            before,
            aside: goes_aside,
        })
    }

    pub fn place(
        &self,
        id: &TalkId,
        folder: &Path,
        unpacked: &Path,
        crossing: &Path,
        aside: Option<&Path>,
    ) -> Result<Placing, HomeError> {
        self.put_back(crossing)?;
        let coming = Talk::unpacked(unpacked);
        let placing = self.fits(id, folder, unpacked, aside)?;
        let Placing { new, before, aside } = placing.clone();
        let within = new.file.parent().ok_or(HomeError::FolderName)?.to_owned();
        fs::create_dir_all(&self.projects)?;
        if !is_there(&within)? {
            new_folder(&within)?;
            sync_folder(&self.projects)?;
        }
        let record = Record {
            stage: Stage::Placing,
            new,
            before,
            aside,
        };
        write_record(crossing, &record)?;
        let moved = move_in(&record, &coming, crossing);
        if let Err(why) = moved {
            self.put_back(crossing)?;
            return Err(why.into());
        }
        Ok(placing)
    }

    pub fn put_back(&self, crossing: &Path) -> Result<(), HomeError> {
        let Some(mut record) = read_record(crossing)? else {
            return Ok(());
        };
        let has_new = record.before.is_none() || is_there(&crossing.join(BEFORE_TALK))?;
        if record.stage == Stage::Placing {
            if has_new {
                gone(fs::remove_file(&record.new.file))?;
                gone(fs::remove_dir_all(&record.new.beside))?;
            }
            record.stage = Stage::PuttingBack;
            write_record(crossing, &record)?;
        }
        if let Some(before) = &record.before {
            back(&crossing.join(BEFORE_BESIDE), &before.beside)?;
            back(&crossing.join(BEFORE_TALK), &before.file)?;
        }
        Ok(gone(fs::remove_file(crossing.join(RECORD)))?)
    }

    pub fn settle(&self, crossing: &Path) -> Result<(), HomeError> {
        if let Some(Record {
            before: Some(_),
            aside: Some(aside),
            ..
        }) = read_record(crossing)?
        {
            fs::create_dir_all(&aside)?;
            back(&crossing.join(BEFORE_BESIDE), &aside.join("beside"))?;
            back(&crossing.join(BEFORE_TALK), &aside.join("talk.jsonl"))?;
        }
        gone(fs::remove_file(crossing.join(RECORD)))?;
        sync_folder(crossing)?;
        gone(fs::remove_file(crossing.join(BEFORE_TALK)))?;
        Ok(gone(fs::remove_dir_all(crossing.join(BEFORE_BESIDE)))?)
    }
}

pub fn folder_name(folder: &Path) -> Result<String, HomeError> {
    #[cfg(unix)]
    let folder = fs::canonicalize(folder)?;
    let text = folder.to_str().ok_or(HomeError::FolderName)?;
    let name: String = text
        .encode_utf16()
        .map(|unit| {
            u8::try_from(unit)
                .ok()
                .filter(u8::is_ascii_alphanumeric)
                .map_or('-', char::from)
        })
        .collect();
    if name.is_empty() || name.len() > LONGEST_FOLDER_NAME {
        return Err(HomeError::FolderName);
    }
    Ok(name)
}

fn move_in(record: &Record, coming: &Talk, crossing: &Path) -> io::Result<()> {
    if let Some(before) = &record.before {
        if is_there(&before.beside)? {
            fs::rename(&before.beside, crossing.join(BEFORE_BESIDE))?;
        }
        fs::rename(&before.file, crossing.join(BEFORE_TALK))?;
        sync_folder(crossing)?;
    }
    if is_there(&coming.beside)? {
        fs::rename(&coming.beside, &record.new.beside)?;
    }
    fs::rename(&coming.file, &record.new.file)?;
    record.new.file.parent().map_or(Ok(()), sync_folder)
}

fn goes_on(before: &Talk, coming: &Talk) -> Result<(), HomeError> {
    begins_with(&coming.file, &before.file)?;
    if is_there(&before.beside)? {
        all_go_on(&before.beside, &coming.beside)?;
    }
    Ok(())
}

fn all_go_on(before: &Path, coming: &Path) -> Result<(), HomeError> {
    for entry in fs::read_dir(before)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let there = coming.join(entry.file_name());
        if kind.is_dir() {
            all_go_on(&entry.path(), &there)?;
        } else if !kind.is_file() {
            return Err(HomeError::NotTheSameTalk);
        } else if entry.file_name() != super::bundle::LEFT_BY_THE_FINDER {
            begins_with(&there, &entry.path())?;
        }
    }
    Ok(())
}

fn begins_with(longer: &Path, start: &Path) -> Result<(), HomeError> {
    if !fs::symlink_metadata(start)?.is_file() || !is_there(longer)? {
        return Err(HomeError::NotTheSameTalk);
    }
    let mut start = File::open(start)?;
    let mut longer = BufReader::new(File::open(longer)?);
    let mut block = vec![0; BLOCK];
    let mut other = vec![0; BLOCK];
    loop {
        let read = start.read(&mut block)?;
        if read == 0 {
            return Ok(());
        }
        match longer.read_exact(&mut other[..read]) {
            Ok(()) if other[..read] == block[..read] => {}
            Err(why) if why.kind() != io::ErrorKind::UnexpectedEof => return Err(why.into()),
            _ => return Err(HomeError::NotTheSameTalk),
        }
    }
}

fn is_there(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(why) if is_missing(&why) => Ok(false),
        Err(why) => Err(why),
    }
}

fn is_missing(why: &io::Error) -> bool {
    matches!(
        why.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

fn gone(removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(why) if !is_missing(&why) => Err(why),
        _ => Ok(()),
    }
}

fn back(aside: &Path, place: &Path) -> io::Result<()> {
    if !is_there(aside)? {
        return Ok(());
    }
    if is_there(place)? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(aside, place)?;
    place.parent().map_or(Ok(()), sync_folder)
}

fn read_record(crossing: &Path) -> Result<Option<Record>, HomeError> {
    match fs::read(crossing.join(RECORD)) {
        Err(why) if is_missing(&why) => Ok(None),
        Err(why) => Err(why.into()),
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| HomeError::Changed),
    }
}

fn write_record(crossing: &Path, record: &Record) -> Result<(), HomeError> {
    let next = crossing.join("placing.next");
    gone(fs::remove_file(&next))?;
    let bytes = serde_json::to_vec(record).map_err(io::Error::from)?;
    let mut file = new_file(&next)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&next, crossing.join(RECORD))?;
    Ok(sync_folder(crossing)?)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn a_talk_half_placed_by_every_earlier_bridge_still_reads() {
        let talk = |name: &str| Talk {
            file: PathBuf::from(format!("/Users/dev/.claude/projects/{name}.jsonl")),
            beside: PathBuf::from(format!("/Users/dev/.claude/projects/{name}")),
        };
        let now = Record {
            stage: Stage::PuttingBack,
            new: talk("new"),
            before: Some(talk("before")),
            aside: Some("/Users/dev/conversas-guardadas/docs-1".into()),
        };
        frozen::still_reads("placing", &now);
        frozen::still_says("placing-words", &[("stage", frozen::words::<Stage>())]);
    }
}
