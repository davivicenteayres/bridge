use std::fmt;

use serde::{Deserialize, Serialize};

use crate::confirm::{Allows, confirm_text, pass_text};
use crate::crossing::ledger::CrossingId;
use crate::forgetting::Standing;
use crate::join::{Accepting, Proof, Side};
use crate::order::{Action, Nonce, encoded, signed_text};
use crate::peers::MachineId;
use crate::roster::KeptCard;

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Unsigned {
    pub from: MachineId,
    pub to: MachineId,
    pub action: Action,
    pub data: String,
    pub nonce: Nonce,
}

impl fmt::Debug for Unsigned {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unsigned")
            .field("from", &self.from)
            .field("to", &self.to)
            .field("action", &self.action)
            .field("bytes", &self.data.len())
            .finish_non_exhaustive()
    }
}

impl Unsigned {
    pub fn text(&self) -> String {
        signed_text(self.from, self.to, self.action, &self.data, &self.nonce)
    }

    pub fn crossing(&self) -> Option<CrossingId> {
        #[derive(Deserialize)]
        struct Named {
            crossing: CrossingId,
        }
        #[derive(Deserialize)]
        struct Asked {
            give: Option<Named>,
            take: Option<Named>,
        }
        if self.action != Action::Move {
            return None;
        }
        let asked: Asked = serde_json::from_str(&self.data).ok()?;
        asked.give.or(asked.take).map(|named| named.crossing)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnsignedPass {
    pub from: MachineId,
    pub to: MachineId,
    pub allows: Allows,
    pub nonce: Nonce,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ToConfirm {
    Order(Unsigned),
    Pass(UnsignedPass),
    Forget(Standing),
}

impl ToConfirm {
    pub fn text(&self) -> String {
        match self {
            Self::Order(order) => confirm_text(
                order.from,
                order.to,
                order.action,
                &order.data,
                &order.nonce,
            ),
            Self::Pass(pass) => pass_text(pass.from, pass.to, pass.allows, &pass.nonce),
            Self::Forget(standing) => standing.text(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Joining {
    #[serde(with = "encoded")]
    session: Vec<u8>,
    is_side_a: bool,
    ours: KeptCard,
    theirs: KeptCard,
}

impl Joining {
    pub fn of_proof(proof: &Proof) -> Self {
        Self {
            session: proof.session.0.to_vec(),
            is_side_a: proof.side == Side::A,
            ours: KeptCard::keep(&proof.ours),
            theirs: KeptCard::keep(&proof.theirs),
        }
    }

    pub fn of(accepting: &Accepting) -> Self {
        let (session, side, ours, theirs) = accepting.parts();
        Self {
            session: session.0.to_vec(),
            is_side_a: side == Side::A,
            ours: KeptCard::keep(ours),
            theirs: KeptCard::keep(theirs),
        }
    }
}

pub trait OrderSigner {
    fn sign(&self, order: &Unsigned) -> impl Future<Output = Option<[u8; 64]>> + Send;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoYes {
    SaidNo,
    Failed,
}

pub trait Confirmer {
    fn confirm(&self, what: &ToConfirm) -> impl Future<Output = Result<Vec<u8>, NoYes>> + Send;
}
