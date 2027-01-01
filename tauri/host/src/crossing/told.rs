use std::collections::BTreeMap;

use super::ledger::{Crossing, Phase};
use crate::called::clean;
use crate::peers::MachineId;

pub fn told(one: &Crossing, names: &BTreeMap<MachineId, String>) -> String {
    let agent = one.name().and_then(clean);
    let agent = agent.map_or("Um agente".to_owned(), |it| format!("O agente {it}"));
    let there = names
        .get(&one.with)
        .map_or("outro computador", String::as_str);
    match one.phase {
        Phase::Dead => format!("{agent} não chegou a este computador. Falta avisar: {there}."),
        Phase::Arrived => format!("{agent} chegou a este computador. Falta avisar: {there}."),
        Phase::Back => format!("{agent} voltou para este computador. Falta avisar: {there}."),
        _ if one.is_leaving() => format!("{agent} está mudando para: {there}."),
        _ => format!("{agent} está chegando de: {there}."),
    }
}
