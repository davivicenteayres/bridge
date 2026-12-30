use std::fmt::Write as _;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::{fs, str};

use data_encoding::BASE64URL_NOPAD;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::clock::Clock;
use crate::request::Identity;

type Id = [u8; 32];

const MARK: &str = "key-mark";
const CLOCK: &str = "clock";
const GUESTS: &str = "guests";
const ENDED: &str = "ended";
const USAGE: &str = "usage";
const VERSION: u32 = 1;

#[derive(Serialize)]
struct Written<'a, T> {
    version: u32,
    account: &'a T,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Read<T> {
    version: u32,
    account: T,
}

pub struct Shelf {
    folder: PathBuf,
    _lock: fs::File,
    #[cfg(test)]
    pub cannot_sync: std::cell::Cell<bool>,
    #[cfg(test)]
    pub writes: std::cell::Cell<u32>,
}

pub enum Found<T> {
    Nothing,
    Unreadable,
    This(T),
}

impl Shelf {
    pub fn open(folder: &Path) -> io::Result<Self> {
        private_folder(folder)?;
        let lock = private_file(&folder.join("lock"), false)?;
        lock.try_lock().map_err(io::Error::other)?;
        Ok(Self {
            folder: folder.to_owned(),
            _lock: lock,
            #[cfg(test)]
            cannot_sync: std::cell::Cell::default(),
            #[cfg(test)]
            writes: std::cell::Cell::default(),
        })
    }

    pub fn all(&self) -> io::Result<Vec<Id>> {
        let mut all = Vec::new();
        for entry in fs::read_dir(&self.folder)? {
            let name = entry?.file_name();
            if let Some(id) = name.to_str().and_then(id_of) {
                all.push(id);
            }
        }
        Ok(all)
    }

    pub fn read<T: DeserializeOwned>(&self, id: Id) -> Found<T> {
        match fs::read(self.path(id)) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => Found::Nothing,
            Err(_) => Found::Unreadable,
            Ok(bytes) => match serde_json::from_slice::<Read<T>>(&bytes) {
                Ok(read) if read.version == VERSION => Found::This(read.account),
                _ => Found::Unreadable,
            },
        }
    }

    pub fn mark(&self) -> io::Result<Option<Vec<u8>>> {
        match fs::read(self.folder.join(MARK)) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
            read => read.map(Some),
        }
    }

    pub fn leave_mark(&self, mark: &[u8]) -> io::Result<()> {
        self.replace(&self.folder.join(MARK), mark)
    }

    pub fn clock(&self) -> Option<Clock> {
        let bytes = fs::read(self.folder.join(CLOCK)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub fn keep_clock(&self, clock: &Clock) -> io::Result<()> {
        self.replace(&self.folder.join(CLOCK), &serde_json::to_vec(clock)?)
    }

    pub fn guests<T: DeserializeOwned>(&self) -> Found<T> {
        self.found(GUESTS)
    }

    pub fn ended<T: DeserializeOwned>(&self) -> Found<T> {
        self.found(ENDED)
    }

    pub fn keep_ended(&self, ended: &impl Serialize) -> io::Result<()> {
        self.replace(&self.folder.join(ENDED), &serde_json::to_vec(ended)?)
    }

    pub fn usage<T: DeserializeOwned>(&self) -> Found<T> {
        self.found(USAGE)
    }

    pub fn keep_usage(&self, usage: &impl Serialize) -> io::Result<()> {
        self.replace(&self.folder.join(USAGE), &serde_json::to_vec(usage)?)
    }

    fn found<T: DeserializeOwned>(&self, name: &str) -> Found<T> {
        match fs::read(self.folder.join(name)) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => Found::Nothing,
            Err(_) => Found::Unreadable,
            Ok(bytes) => serde_json::from_slice(&bytes).map_or(Found::Unreadable, Found::This),
        }
    }

    pub fn keep_guests(&self, guests: &impl Serialize) -> io::Result<()> {
        self.replace(&self.folder.join(GUESTS), &serde_json::to_vec(guests)?)
    }

    pub fn write(&self, id: Id, what: &impl Serialize) -> io::Result<()> {
        self.replace(
            &self.path(id),
            &serde_json::to_vec(&Written {
                version: VERSION,
                account: what,
            })?,
        )
    }

    fn replace(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        #[cfg(test)]
        self.writes.set(self.writes.get() + 1);
        let next = self.folder.join("next");
        let mut file = private_file(&next, true)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&next, path)?;
        self.sync()
    }

    pub fn remove(&self, id: Id) -> io::Result<()> {
        match fs::remove_file(self.path(id)) {
            Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why),
            _ => self.sync(),
        }
    }

    fn path(&self, id: Id) -> PathBuf {
        let mut name = String::new();
        for byte in id {
            let _ = write!(name, "{byte:02x}");
        }
        self.folder.join(name + ".json")
    }

    pub fn sync(&self) -> io::Result<()> {
        #[cfg(test)]
        if self.cannot_sync.get() {
            return Err(io::Error::other("a disk that fails"));
        }
        if cfg!(unix) {
            fs::File::open(&self.folder)?.sync_all()?;
        }
        Ok(())
    }
}

fn id_of(name: &str) -> Option<Id> {
    let digits = name.strip_suffix(".json")?.as_bytes();
    let is_ours = |byte: &u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    if digits.len() != 64 || !digits.iter().all(is_ours) {
        return None;
    }
    let mut id = [0; 32];
    for (byte, pair) in id.iter_mut().zip(digits.chunks(2)) {
        *byte = u8::from_str_radix(str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(id)
}

fn private_folder(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(folder)
}

fn private_file(path: &Path, empties: bool) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(empties);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

pub trait Word: Ord + Sized {
    fn word(&self) -> String;
    fn read(word: &str) -> Option<Self>;
}

impl Word for Identity {
    fn word(&self) -> String {
        BASE64URL_NOPAD.encode(self)
    }

    fn read(word: &str) -> Option<Self> {
        let bytes = BASE64URL_NOPAD.decode(word.as_bytes()).ok()?;
        bytes.try_into().ok()
    }
}

impl Word for (Identity, Identity) {
    fn word(&self) -> String {
        format!("{}.{}", self.0.word(), self.1.word())
    }

    fn read(word: &str) -> Option<Self> {
        let (one, other) = word.split_once('.')?;
        Some((Identity::read(one)?, Identity::read(other)?))
    }
}

pub mod words {
    use std::collections::BTreeSet;

    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    use super::Word;

    pub fn serialize<K: Word, S: Serializer>(
        all: &BTreeSet<K>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(all.iter().map(Word::word))
    }

    pub fn deserialize<'de, K: Word, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeSet<K>, D::Error> {
        let words = Vec::<String>::deserialize(deserializer)?;
        let all: Option<BTreeSet<K>> = words.iter().map(|word| K::read(word)).collect();
        all.filter(|all| all.len() == words.len())
            .ok_or_else(|| D::Error::custom("not a set of names"))
    }
}

pub mod table {
    use std::collections::BTreeMap;

    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::Word;

    pub fn serialize<K: Word, V: Serialize, S: Serializer>(
        map: &BTreeMap<K, V>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(map.iter().map(|(key, value)| (key.word(), value)))
    }

    pub fn deserialize<'de, K, V, D>(deserializer: D) -> Result<BTreeMap<K, V>, D::Error>
    where
        K: Word,
        V: Deserialize<'de>,
        D: Deserializer<'de>,
    {
        let rows = Vec::<(String, V)>::deserialize(deserializer)?;
        let count = rows.len();
        let rows = rows.into_iter();
        let all: Option<BTreeMap<K, V>> = rows
            .map(|(word, value)| Some((K::read(&word)?, value)))
            .collect();
        all.filter(|all| all.len() == count)
            .ok_or_else(|| D::Error::custom("not a table of names"))
    }
}

pub mod encoded {
    use data_encoding::BASE64;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&BASE64.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        BASE64.decode(text.as_bytes()).map_err(D::Error::custom)
    }
}
