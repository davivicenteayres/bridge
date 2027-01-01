use std::collections::BTreeMap;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::{fs, io};

use iroh::SecretKey;

use crate::about_you;
use crate::crossing::bundle::new_folder;
use crate::crossing::ledger::{Ledger, LedgerError};
use crate::keyring::{Keyring, ListError, list_as_it_is};
use crate::last_seen_at::{EVERYWHERE, Ports, bind};
use crate::net::{Guests, secured};
use crate::peers::MachineId;
use crate::roster::{Roster, RosterError};
use crate::starting_again;

#[cfg(test)]
mod tests;

#[derive(Debug, PartialEq, Eq)]
pub enum NotYet {
    DoesNotRead(String),
    JournalTorn,
    NotNow(&'static str),
}

pub fn reads_all(folder: &Path, crossings: &Path) -> Result<Roster<Keyring>, NotYet> {
    if starting_again::is_halfway(folder) {
        let why = "este computador ainda está a recomeçar do zero";
        return Err(NotYet::DoesNotRead(why.to_owned()));
    }
    let list = list_as_it_is(folder).map_err(|why| match why {
        ListError::List(RosterError::AlreadyOpen) => {
            NotYet::NotNow("outro bridge-host já tem a lista aberta")
        }
        why => NotYet::DoesNotRead(why.to_string()),
    })?;
    if !about_you::can_be_read(folder) {
        let why = "não li em que conta este computador está";
        return Err(NotYet::DoesNotRead(why.to_owned()));
    }
    match Ledger::is_all_read_at(crossings) {
        Ok(true) => Ok(list),
        Err(LedgerError::AlreadyOpen) => Err(NotYet::NotNow(
            "outro bridge-host tem abertas as mudanças de agentes",
        )),
        _ => Err(NotYet::JournalTorn),
    }
}

pub fn reads_a_copy(folder: &Path, crossings: &Path, aside: &Path) -> Result<(), NotYet> {
    copies_and_reads(folder, crossings, aside)
        .or_else(|_| copies_and_reads(folder, crossings, aside))
}

fn copies_and_reads(folder: &Path, crossings: &Path, aside: &Path) -> Result<(), NotYet> {
    let failed = |_| NotYet::NotNow("não consegui copiar os dados para os conferir");
    drop_the_copy(aside).map_err(failed)?;
    let (list, moves) = (aside.join("computers"), aside.join("crossings"));
    let copied = new_folder(aside)
        .and_then(|()| copy(folder, &list))
        .and_then(|()| copy(crossings, &moves));
    let read = copied
        .map_err(failed)
        .and_then(|()| reads_all(&list, &moves).map(drop));
    drop_the_copy(aside).map_err(failed)?;
    read
}

pub fn names_in(folder: &Path, aside: &Path, now: u64) -> BTreeMap<MachineId, String> {
    let list = aside.join("computers");
    let copied = drop_the_copy(aside)
        .and_then(|()| new_folder(aside))
        .and_then(|()| copy(folder, &list));
    let read = copied.ok().and_then(|()| list_as_it_is(&list).ok());
    let named = read.iter().flat_map(|it| it.listed(now));
    let names = named
        .filter_map(|it| Some((it.machine, it.name?)))
        .collect();
    drop(read);
    let _ = drop_the_copy(aside);
    names
}

pub fn drop_the_copy(aside: &Path) -> io::Result<()> {
    match fs::remove_dir_all(aside) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if !from.exists() {
        return Ok(());
    }
    new_folder(to)?;
    for one in fs::read_dir(from)? {
        let one = one?;
        let (kind, name) = (one.file_type()?, one.file_name());
        if kind.is_dir() && name != "parts" {
            copy(&one.path(), &to.join(name))?;
        } else if kind.is_file() {
            fs::copy(one.path(), to.join(name))?;
        }
    }
    Ok(())
}

pub fn has_someone_at(door: &Path) -> bool {
    UnixStream::connect(door).is_ok()
}

pub async fn opens_the_network() -> bool {
    let build = || secured(SecretKey::generate(), &[], Guests::default());
    match bind(build, EVERYWHERE, Ports::default()).await {
        Some(endpoint) => {
            endpoint.close().await;
            true
        }
        None => false,
    }
}
