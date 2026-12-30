use serde::Serialize;

use crate::peers::MachineId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VouchAsked {
    pub request: u64,
    pub on: MachineId,
    pub seconds_left: u64,
    pub joins: Option<MachineId>,
    pub answered: bool,
}
