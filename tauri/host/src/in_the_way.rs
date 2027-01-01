use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::called::clean;
use crate::crossing::home::TalkId;
use crate::crossing::ledger::{Crossing, Phase};
use crate::hands::InTheWay;
use crate::installing::told;
use crate::peers::MachineId;

#[cfg(test)]
mod tests;

const MOST_TOLD: usize = 12;
const LONGEST_FOLDER: usize = 300;
const NOT_SURE: &str = "Não consegui confirmar que não há um agente mudando de computador. Se houver, ele pode \
                        ficar parado neste computador.";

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
        1 => lines.push("E mais um agente, na mesma situação.".to_owned()),
        more => lines.push(format!("E mais {more} agentes, na mesma situação.")),
    }
    lines.extend(way.is_one_unread.then(|| NOT_SURE.to_owned()));
    Some(Asks {
        lines,
        seen: way.seen(),
    })
}

fn what_happens(one: &Crossing) -> String {
    if one.phase == Phase::Paused {
        return "Ele ainda não saiu: se recomeçar agora, volta a abrir aqui.".to_owned();
    }
    let stays = "Se recomeçar agora, ele fica parado neste computador.";
    if TalkId::new(&one.agent).is_none() {
        return stays.to_owned();
    }
    let folder = one.stood.as_ref().map(|it| it.folder.as_str());
    let folder = folder.filter(|it| clean(it).is_some() && !it.chars().any(char::is_control));
    let folder = folder.filter(|it| it.chars().count() <= LONGEST_FOLDER);
    let place = folder.map_or("na pasta do projeto".to_owned(), |it| {
        format!("na pasta {it}")
    });
    format!(
        "{stays} Se não estiver aberto no outro, abra-o aqui, {place}: claude --resume {}",
        one.agent
    )
}
