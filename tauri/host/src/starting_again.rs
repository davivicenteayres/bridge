use std::path::Path;
use std::sync::Arc;
use std::{fs, io};

use crate::crossing::bundle::new_folder;
use crate::crossing::ledger::sync_folder;
use crate::keyring::{IDENTITY, Keyring, delete_orders, read_identity};
use crate::link::Link;
use crate::peers::MachineId;
use crate::roster::{Keys, LIST, Roster, RosterError, lock_of};

const NEXT: &str = "again.next";
const READY: &str = "again";
const OLD: &str = "old-identity";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Again {
    WasForgotten,
    SwitchesAccount,
}

pub fn start_again(
    list: &mut Roster<Keyring>,
    again: Again,
    is_free: &dyn Fn() -> bool,
) -> Result<(), RosterError> {
    list.settle()?;
    list.can_join()?;
    if again == Again::WasForgotten && !list.was_shown_out() {
        return Err(RosterError::NotThere);
    }
    if !is_free() {
        return Err(RosterError::Moving);
    }
    let folder = list.folder().to_owned();
    end_what_was_begun(&folder, list.keys().link())?;
    let (next, ready) = (folder.join(NEXT), folder.join(READY));
    if next.exists() || ready.exists() {
        return Err(RosterError::CouldNotAsk);
    }
    if let Err(why) = prepare(list, &next) {
        let _ = drop_what_was_not_ready(&folder, list.keys().link());
        return Err(why);
    }
    if !is_free() {
        let _ = drop_what_was_not_ready(&folder, list.keys().link());
        return Err(RosterError::Moving);
    }
    fs::rename(&next, &ready)?;
    list.was_replaced();
    drop(sync_folder(&folder));
    Ok(())
}

pub(crate) fn prepare(list: &Roster<Keyring>, next: &Path) -> Result<(), RosterError> {
    new_folder(next)?;
    let keys = list.keys().beside(next)?;
    let had_orders = list.keys().orders();
    if had_orders.map_err(|_| RosterError::CouldNotAsk)?.is_some() {
        keys.make_orders().ok_or(RosterError::CouldNotSign)?;
    }
    fs::copy(list.folder().join(IDENTITY), next.join(OLD))?;
    fs::File::open(next.join(OLD))?.sync_all()?;
    list.carry_to(&mut Roster::open(next, list.role(), keys)?)
}

pub fn is_halfway(folder: &Path) -> bool {
    [NEXT, READY].iter().any(|it| folder.join(it).exists())
}

pub fn finish(folder: &Path, link: Option<&Arc<Link>>) -> Result<(), RosterError> {
    if !is_halfway(folder) {
        return Ok(());
    }
    let _lock = lock_of(folder)?;
    end_what_was_begun(folder, link)
}

fn end_what_was_begun(folder: &Path, link: Option<&Arc<Link>>) -> Result<(), RosterError> {
    drop_what_was_not_ready(folder, link)?;
    let ready = folder.join(READY);
    if !ready.exists() {
        return Ok(());
    }
    for name in [LIST, IDENTITY] {
        unless_missing(fs::rename(ready.join(name), folder.join(name)))?;
    }
    sync_folder(folder)?;
    drop_with_its_key(&ready, OLD, link)?;
    Ok(sync_folder(folder)?)
}

fn drop_what_was_not_ready(folder: &Path, link: Option<&Arc<Link>>) -> Result<(), RosterError> {
    drop_with_its_key(&folder.join(NEXT), IDENTITY, link)
}

fn drop_with_its_key(
    inside: &Path,
    whose: &str,
    link: Option<&Arc<Link>>,
) -> Result<(), RosterError> {
    let is_gone = match fs::File::open(inside.join(whose)) {
        Ok(file) => read_identity(file).is_ok_and(|secret| {
            let of = MachineId::new(*secret.public().as_bytes());
            delete_orders(link, of)
        }),
        Err(why) if why.kind() == io::ErrorKind::NotFound => true,
        Err(_) => false,
    };
    if is_gone {
        unless_missing(fs::remove_dir_all(inside))?;
    }
    Ok(())
}

fn unless_missing(done: io::Result<()>) -> io::Result<()> {
    match done {
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}
