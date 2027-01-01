use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::{fs, io};

use crate::crossing::bundle::new_folder;
use crate::crossing::ledger::{CrossingId, sync_folder};
use crate::keyring::{IDENTITY, Keyring, delete_orders, read_identity};
use crate::link::Link;
use crate::peers::MachineId;
use crate::roster::{Keys, LIST, Roster, RosterError, lock_of, replace};

pub(crate) const NEXT: &str = "again.next";
pub(crate) const READY: &str = "again";
pub(crate) const OLD: &str = "old-identity";
const LET_GO: &str = "let-go";

pub type MayGo<'a> = &'a dyn Fn(&BTreeSet<MachineId>) -> Option<Vec<CrossingId>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Again {
    WasForgotten,
    SwitchesAccount,
}

pub fn start_again(
    list: &mut Roster<Keyring>,
    again: Again,
    may_go: MayGo<'_>,
) -> Result<(), RosterError> {
    list.settle()?;
    list.can_join()?;
    if again == Again::WasForgotten && !list.was_shown_out() {
        return Err(RosterError::NotThere);
    }
    let lets_go = may_go(&list.machines()).ok_or(RosterError::Moving)?;
    let folder = list.folder().to_owned();
    end_what_was_begun(&folder, list.keys().link())?;
    let (next, ready) = (folder.join(NEXT), folder.join(READY));
    if next.exists() || ready.exists() {
        return Err(RosterError::CouldNotAsk);
    }
    let ready_to_go = prepare(list, &next).and_then(|()| {
        if lets_go.is_empty() {
            return Ok(());
        }
        replace(&next, LET_GO, &lets_go)
    });
    if let Err(why) = ready_to_go {
        let _ = drop_what_was_not_ready(&folder, list.keys().link());
        return Err(why);
    }
    if may_go(&list.machines()).as_ref() != Some(&lets_go) {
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
    if let Some(now) = ids_in(&ready)? {
        let mut all = ids_in(folder)?.unwrap_or_default();
        for id in now {
            if !all.contains(&id) {
                all.push(id);
            }
        }
        replace(folder, LET_GO, &all)?;
    }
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

fn ids_in(folder: &Path) -> Result<Option<Vec<CrossingId>>, RosterError> {
    match fs::read(folder.join(LET_GO)) {
        Ok(text) => Ok(serde_json::from_slice(&text).ok()),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why.into()),
    }
}

pub fn let_go(folder: &Path) -> Option<Vec<CrossingId>> {
    ids_in(folder).ok()?
}

pub fn drop_let_go(folder: &Path) -> bool {
    unless_missing(fs::remove_file(folder.join(LET_GO))).is_ok()
}

fn unless_missing(done: io::Result<()>) -> io::Result<()> {
    match done {
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn who_was_to_be_let_go_by_every_earlier_bridge_still_reads() {
        let now = ["a", "b"].map(|it| CrossingId::new(&it.repeat(32)).unwrap());
        frozen::still_reads("let-go", &now.to_vec());
    }
}
