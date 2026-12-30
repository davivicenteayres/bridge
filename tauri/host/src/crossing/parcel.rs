use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use super::bundle::{BundleError, MAX_TOTAL, Total, new_file, total_of};

pub const PIECE: usize = 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum PieceError {
    WrongPlace(u64),
    TooMuch,
    NotTheSame,
    Disk,
}

impl From<std::io::Error> for PieceError {
    fn from(_: std::io::Error) -> Self {
        Self::Disk
    }
}

pub struct Incoming {
    file: PathBuf,
    total: Total,
}

impl Incoming {
    pub fn at(file: &Path, total: Total) -> Result<Self, PieceError> {
        if total.bytes > MAX_TOTAL {
            return Err(PieceError::TooMuch);
        }
        if !file.exists() {
            new_file(file)?;
        }
        let incoming = Self {
            file: file.to_owned(),
            total,
        };
        if incoming.have()? > total.bytes {
            return Err(PieceError::TooMuch);
        }
        Ok(incoming)
    }

    pub fn have(&self) -> Result<u64, PieceError> {
        Ok(fs::metadata(&self.file)?.len())
    }

    pub fn add(&self, from: u64, piece: &[u8]) -> Result<u64, PieceError> {
        let have = self.have()?;
        if from != have {
            return Err(PieceError::WrongPlace(have));
        }
        let now = have + piece.len() as u64;
        if piece.is_empty() || piece.len() > PIECE || now > self.total.bytes {
            return Err(PieceError::TooMuch);
        }
        let mut file = OpenOptions::new().write(true).open(&self.file)?;
        file.seek(SeekFrom::Start(have))?;
        if let Err(why) = file.write_all(piece) {
            file.set_len(have)?;
            return Err(why.into());
        }
        Ok(now)
    }

    pub fn check(&self) -> Result<(), PieceError> {
        OpenOptions::new()
            .write(true)
            .open(&self.file)?
            .sync_all()?;
        match total_of(&self.file) {
            Ok(total) if total == self.total => Ok(()),
            Ok(_) => {
                fs::remove_file(&self.file)?;
                Err(PieceError::NotTheSame)
            }
            Err(BundleError::TooBig) => Err(PieceError::TooMuch),
            Err(_) => Err(PieceError::Disk),
        }
    }
}

pub fn piece_at(file: &Path, from: u64) -> Result<Vec<u8>, PieceError> {
    let mut file = File::open(file)?;
    file.seek(SeekFrom::Start(from))?;
    let mut piece = Vec::new();
    file.take(PIECE as u64).read_to_end(&mut piece)?;
    Ok(piece)
}
