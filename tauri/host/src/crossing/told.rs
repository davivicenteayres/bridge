use std::collections::BTreeMap;

use bridge_core::words::linux::linux_moves;

use super::ledger::{Crossing, Phase};
use crate::called::clean;
use crate::peers::MachineId;

pub fn told(one: &Crossing, names: &BTreeMap<MachineId, String>) -> String {
    let agent = one.name().and_then(clean);
    let agent = agent.map_or(linux_moves::some_agent().to_owned(), |it| {
        linux_moves::agent(&it)
    });
    let there = names
        .get(&one.with)
        .map_or(linux_moves::another(), String::as_str);
    match one.phase {
        Phase::Dead => linux_moves::never_arrived(&agent, there),
        Phase::Arrived => linux_moves::arrived(&agent, there),
        Phase::Back => linux_moves::came_back(&agent, there),
        _ if one.is_leaving() => linux_moves::leaving(&agent, there),
        _ => linux_moves::arriving(&agent, there),
    }
}
