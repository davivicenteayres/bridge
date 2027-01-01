use std::os::unix::net::UnixStream;
use std::path::Path;

use iroh::SecretKey;

use crate::about_you;
use crate::crossing::ledger::{Ledger, LedgerError};
use crate::keyring::{Keyring, ListError, list_as_it_is};
use crate::last_seen_at::{EVERYWHERE, Ports, bind};
use crate::net::{Guests, secured};
use crate::roster::{Roster, RosterError};
use crate::starting_again;

#[cfg(test)]
mod tests;

#[derive(Debug, PartialEq, Eq)]
pub enum NotYet {
    DoesNotRead(String),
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
        _ => Err(NotYet::DoesNotRead(
            "não li as mudanças de agentes guardadas".to_owned(),
        )),
    }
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
