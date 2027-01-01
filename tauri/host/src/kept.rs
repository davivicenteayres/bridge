use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::{fs, io::ErrorKind};

use serde::de::DeserializeOwned;

use crate::crossing::bundle::new_file;
use crate::crossing::ledger::sync_folder;

const LONGEST: u64 = 256 * 1024;
const MOST_ASIDE: usize = 20;

pub fn read<T: DeserializeOwned>(folder: &Path, name: &str) -> Option<T> {
    let file = fs::File::open(folder.join(name)).ok()?;
    let mut bytes = Vec::new();
    file.take(LONGEST).read_to_end(&mut bytes).ok()?;
    serde_json::from_slice(&bytes).ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look<T> {
    Missing,
    Read(T),
    Unknown,
    Disk,
}

pub fn look<T: DeserializeOwned>(folder: &Path, name: &str) -> Look<T> {
    let file = match fs::File::open(folder.join(name)) {
        Ok(file) => file,
        Err(why) if why.kind() == ErrorKind::NotFound => return Look::Missing,
        Err(_) => return Look::Disk,
    };
    let mut bytes = Vec::new();
    if file.take(LONGEST).read_to_end(&mut bytes).is_err() {
        return Look::Disk;
    }
    serde_json::from_slice(&bytes).map_or(Look::Unknown, Look::Read)
}

fn aside(folder: &Path, name: &str, number: usize) -> PathBuf {
    folder.join(format!("{name}.unread-{number}"))
}

pub fn set_aside(folder: &Path, name: &str) -> io::Result<()> {
    for number in 1..=MOST_ASIDE {
        let to = aside(folder, name, number);
        match new_file(&to) {
            Err(why) if why.kind() == ErrorKind::AlreadyExists => continue,
            made => drop(made?),
        }
        if let Err(why) = fs::rename(folder.join(name), &to) {
            let _ = fs::remove_file(&to);
            return Err(why);
        }
        return sync_folder(folder);
    }
    Err(ErrorKind::AlreadyExists.into())
}

pub fn from_aside<T: DeserializeOwned>(folder: &Path, name: &str) -> Vec<(PathBuf, T)> {
    let all = (1..=MOST_ASIDE)
        .rev()
        .map(|number| aside(folder, name, number));
    let read = |path: PathBuf| {
        let Look::Read(it) = look(folder, path.file_name()?.to_str()?) else {
            return None;
        };
        Some((path, it))
    };
    all.filter_map(read).collect()
}

pub fn write(folder: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let next = folder.join(format!("{name}.next"));
    match fs::remove_file(&next) {
        Err(why) if why.kind() != ErrorKind::NotFound => return Err(why),
        _ => {}
    }
    let mut file = new_file(&next)?;
    #[cfg(windows)]
    bridge_win_sys::restrict_file_to_owner(&next)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&next, folder.join(name))?;
    sync_folder(folder)
}
