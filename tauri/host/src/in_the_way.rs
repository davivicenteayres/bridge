use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::called::clean;
use crate::crossing::home::TalkId;
use crate::crossing::ledger::{Crossing, Phase};
use crate::crossing::told::told;
use crate::hands::InTheWay;
use crate::peers::MachineId;
use bridge_core::words::linux::linux_moves;

#[cfg(test)]
mod tests;

const MOST_TOLD: usize = 12;
const LONGEST_FOLDER: usize = 300;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asks {
    pub lines: Vec<String>,
    pub seen: String,
}

pub fn asks(way: &InTheWay, names: &BTreeMap<MachineId, String>) -> Option<Asks> {
    if way.is_one_going || (way.left.is_empty() && !way.is_one_unread) {
        return None;
    }
    let mut lines: Vec<_> = way
        .left
        .iter()
        .take(MOST_TOLD)
        .flat_map(|it| [told(it, names), what_happens(it)])
        .collect();
    match way.left.len().saturating_sub(MOST_TOLD) {
        0 => {}
        more => lines.push(linux_moves::more(more)),
    }
    lines.extend(
        way.is_one_unread
            .then(|| linux_moves::not_sure().to_owned()),
    );
    Some(Asks {
        lines,
        seen: way.seen(),
    })
}

fn what_happens(one: &Crossing) -> String {
    let (says, unless) = match one.phase {
        Phase::Paused => (linux_moves::not_left(), linux_moves::unless_joins()),
        Phase::Sent => (linux_moves::stays(), linux_moves::unless_open()),
        Phase::Arrived | Phase::Back => {
            return format!("{} {}", linux_moves::in_both(), linux_moves::tells_it());
        }
        _ => {
            return format!(
                "{} {}",
                linux_moves::stopped_there(),
                linux_moves::tells_it()
            );
        }
    };
    if TalkId::new(&one.agent).is_none() {
        return says.to_owned();
    }
    let folder = one.stood.as_ref().map(|it| it.folder.as_str());
    let folder = folder.filter(|it| clean(it).is_some() && !it.chars().any(char::is_control));
    let folder = folder.filter(|it| it.chars().count() <= LONGEST_FOLDER);
    let place = folder.map_or(linux_moves::in_the_project().to_owned(), |it| {
        linux_moves::in_folder(it)
    });
    linux_moves::resume_here(says, unless, &place, &one.agent)
}
