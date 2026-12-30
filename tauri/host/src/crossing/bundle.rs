use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

use aws_lc_rs::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};

use crate::order::Base64Bytes;

pub const MAX_TOTAL: u64 = 512 * 1024 * 1024;
const HEADER: &[u8] = b"kiwibridge-crossing-v1\n";
pub const PHOTO: &str = "photo.json";
pub const WORK: &str = "work.bundle";
const CODE: [(&str, &str); 2] = [(":photo", PHOTO), (":work", WORK)];
const MAX_FILES: usize = 20_000;
const MAX_DEPTH: usize = 6;
const LONGEST_PATH: usize = 400;
pub const LEFT_BY_THE_FINDER: &str = ".DS_Store";
const BLOCK: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Total {
    pub bytes: u64,
    pub sha256: Base64Bytes<32>,
}

#[derive(Debug)]
pub enum BundleError {
    TooBig,
    NotOurs,
    Disk(io::Error),
}

impl From<io::Error> for BundleError {
    fn from(why: io::Error) -> Self {
        Self::Disk(why)
    }
}

pub fn pack(
    talk: &Path,
    beside: &Path,
    code: Option<&Path>,
    out: &Path,
) -> Result<Total, BundleError> {
    let (total, out) = put_all(talk, beside, code, BufWriter::new(new_file(out)?))?;
    out.into_inner()
        .map_err(|why| why.into_error())?
        .sync_all()?;
    Ok(total)
}

pub fn weigh(talk: &Path, beside: &Path, code: Option<&Path>) -> Result<Total, BundleError> {
    put_all(talk, beside, code, io::sink()).map(|(total, _)| total)
}

fn put_all<W: Write>(
    talk: &Path,
    beside: &Path,
    code: Option<&Path>,
    out: W,
) -> Result<(Total, W), BundleError> {
    let mut files = Vec::new();
    if fs::symlink_metadata(beside).is_ok_and(|meta| meta.is_dir()) {
        gather(beside, &mut Vec::new(), &mut files)?;
    }
    files.sort();
    let mut writer = Counted::new(out);
    writer.put(HEADER)?;
    put_file(&mut writer, "", talk)?;
    if let Some(code) = code {
        put_file(&mut writer, ":photo", &code.join(PHOTO))?;
        if code.join(WORK).exists() {
            put_file(&mut writer, ":work", &code.join(WORK))?;
        }
    }
    for name in files {
        let path = name
            .split('/')
            .fold(beside.to_owned(), |path, part| path.join(part));
        put_file(&mut writer, &name, &path)?;
    }
    writer.finish()
}

pub fn total_of(file: &Path) -> Result<Total, BundleError> {
    let mut reader = File::open(file)?;
    let mut context = Context::new(&SHA256);
    let mut bytes = 0;
    let mut block = vec![0; BLOCK];
    loop {
        let read = reader.read(&mut block)?;
        if read == 0 {
            break;
        }
        context.update(&block[..read]);
        bytes += read as u64;
    }
    Ok(Total {
        bytes,
        sha256: sum(context)?,
    })
}

pub fn unpack(bundle: &Path, folder: &Path) -> Result<(), BundleError> {
    new_folder(folder)?;
    let opened = open_into(bundle, folder);
    if opened.is_err() {
        fs::remove_dir_all(folder)?;
    }
    opened
}

fn open_into(bundle: &Path, folder: &Path) -> Result<(), BundleError> {
    let size = fs::metadata(bundle)?.len();
    let mut reader = BufReader::new(File::open(bundle)?);
    let mut header = [0; HEADER.len()];
    fill(&mut reader, &mut header)?;
    if header != HEADER {
        return Err(BundleError::NotOurs);
    }
    let mut left = size - HEADER.len() as u64;
    let mut seen = BTreeSet::new();
    while left > 0 {
        let is_talk = seen.is_empty();
        let mut lengths = [0; 12];
        fill(&mut reader, &mut lengths)?;
        let (name_length, length) = split(lengths);
        left = left.checked_sub(12).ok_or(BundleError::NotOurs)?;
        if name_length > LONGEST_PATH || seen.len() > MAX_FILES {
            return Err(BundleError::NotOurs);
        }
        let mut name = vec![0; name_length];
        fill(&mut reader, &mut name)?;
        let name = String::from_utf8(name).map_err(|_| BundleError::NotOurs)?;
        left = left
            .checked_sub(name_length as u64)
            .and_then(|left| left.checked_sub(length))
            .ok_or(BundleError::NotOurs)?;
        let of_code = CODE.iter().find(|(known, _)| *known == name);
        if is_talk != name.is_empty() || !(is_talk || of_code.is_some() || is_plain(&name)) {
            return Err(BundleError::NotOurs);
        }
        if !seen.insert(name.to_lowercase()) {
            return Err(BundleError::NotOurs);
        }
        let path = if is_talk {
            folder.join("talk.jsonl")
        } else if let Some((_, file)) = of_code {
            folder.join("code").join(file)
        } else {
            name.split('/')
                .fold(folder.join("beside"), |path, part| path.join(part))
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = BufWriter::new(new_file(&path)?);
        if io::copy(&mut reader.by_ref().take(length), &mut out)? != length {
            return Err(BundleError::NotOurs);
        }
        out.into_inner()
            .map_err(|why| why.into_error())?
            .sync_all()?;
    }
    if seen.is_empty() || (seen.contains(":work") && !seen.contains(":photo")) {
        return Err(BundleError::NotOurs);
    }
    Ok(())
}

#[cfg(unix)]
pub fn new_folder(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(path)
}

#[cfg(not(unix))]
pub fn new_folder(path: &Path) -> io::Result<()> {
    fs::create_dir(path)
}

pub fn new_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn is_plain(name: &str) -> bool {
    let parts: Vec<&str> = name.split('/').collect();
    name.len() <= LONGEST_PATH && parts.len() <= MAX_DEPTH && parts.iter().all(|part| is_part(part))
}

fn is_part(part: &str) -> bool {
    let is_reserved = part.split('.').next().is_some_and(|stem| {
        let stem = stem.trim_end().to_ascii_uppercase();
        matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) || (stem.chars().count() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")))
    });
    !part.is_empty()
        && !part.starts_with('.')
        && !part.ends_with(['.', ' '])
        && !is_reserved
        && part
            .chars()
            .all(|letter| !letter.is_control() && !r#"\/:*?"<>|"#.contains(letter))
}

fn gather(
    folder: &Path,
    above: &mut Vec<String>,
    files: &mut Vec<String>,
) -> Result<(), BundleError> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_file() && entry.file_name() == LEFT_BY_THE_FINDER {
            continue;
        }
        let name = entry.file_name().into_string();
        above.push(name.map_err(|_| BundleError::NotOurs)?);
        if kind.is_dir() && above.len() < MAX_DEPTH {
            gather(&entry.path(), above, files)?;
        } else {
            let name = above.join("/");
            if !kind.is_file() || !is_plain(&name) || files.len() >= MAX_FILES {
                return Err(BundleError::NotOurs);
            }
            files.push(name);
        }
        above.pop();
    }
    Ok(())
}

fn put_file<W: Write>(writer: &mut Counted<W>, name: &str, path: &Path) -> Result<(), BundleError> {
    let file = File::open(path)?;
    let length = file.metadata()?.len();
    let name_length = u32::try_from(name.len()).map_err(|_| BundleError::NotOurs)?;
    writer.put(&name_length.to_be_bytes())?;
    writer.put(&length.to_be_bytes())?;
    writer.put(name.as_bytes())?;
    let mut file = file.take(length);
    let mut block = vec![0; BLOCK];
    let mut copied = 0;
    loop {
        let read = file.read(&mut block)?;
        if read == 0 {
            break;
        }
        writer.put(&block[..read])?;
        copied += read as u64;
    }
    if copied == length {
        Ok(())
    } else {
        Err(BundleError::Disk(io::ErrorKind::UnexpectedEof.into()))
    }
}

fn split(lengths: [u8; 12]) -> (usize, u64) {
    let [a, b, c, d, rest @ ..] = lengths;
    (
        u32::from_be_bytes([a, b, c, d]) as usize,
        u64::from_be_bytes(rest),
    )
}

fn fill(reader: &mut impl Read, buffer: &mut [u8]) -> Result<(), BundleError> {
    reader.read_exact(buffer).map_err(|why| match why.kind() {
        io::ErrorKind::UnexpectedEof => BundleError::NotOurs,
        _ => BundleError::Disk(why),
    })
}

fn sum(context: Context) -> Result<Base64Bytes<32>, BundleError> {
    let digest = context.finish();
    let bytes = digest.as_ref().try_into();
    bytes.map(Base64Bytes).map_err(|_| BundleError::NotOurs)
}

struct Counted<W> {
    out: W,
    context: Context,
    bytes: u64,
}

impl<W: Write> Counted<W> {
    fn new(out: W) -> Self {
        Self {
            out,
            context: Context::new(&SHA256),
            bytes: 0,
        }
    }

    fn put(&mut self, block: &[u8]) -> Result<(), BundleError> {
        self.bytes += block.len() as u64;
        if self.bytes > MAX_TOTAL {
            return Err(BundleError::TooBig);
        }
        self.context.update(block);
        Ok(self.out.write_all(block)?)
    }

    fn finish(self) -> Result<(Total, W), BundleError> {
        let total = Total {
            bytes: self.bytes,
            sha256: sum(self.context)?,
        };
        Ok((total, self.out))
    }
}

#[cfg(test)]
mod tests;
