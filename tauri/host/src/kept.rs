use std::io::{self, Read, Write};
use std::path::Path;
use std::{fs, io::ErrorKind};

use serde::de::DeserializeOwned;

use crate::crossing::bundle::new_file;
use crate::crossing::ledger::sync_folder;

const LONGEST: u64 = 256 * 1024;

pub fn read<T: DeserializeOwned>(folder: &Path, name: &str) -> Option<T> {
    let file = fs::File::open(folder.join(name)).ok()?;
    let mut bytes = Vec::new();
    file.take(LONGEST).read_to_end(&mut bytes).ok()?;
    serde_json::from_slice(&bytes).ok()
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
