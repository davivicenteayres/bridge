use std::time::Duration;

use crate::desk::Refusal;

pub const TELL_EVERY: Duration = Duration::from_mins(10);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub unproven: u32,
    pub strangers: u32,
    pub weak: u32,
    pub late: u32,
    pub full: u32,
    pub orders: Refused,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Refused {
    pub forged: u32,
    pub expired: u32,
    pub reused: u32,
    pub misaddressed: u32,
    pub unconfirmed: u32,
    pub false_confirmation: u32,
    pub garbled: u32,
    pub other: u32,
}

impl Refused {
    pub(super) const fn count_of(&mut self, why: Refusal) -> &mut u32 {
        match why {
            Refusal::BadSignature => &mut self.forged,
            Refusal::Expired => &mut self.expired,
            Refusal::NonceNotOurs => &mut self.reused,
            Refusal::OtherComputer => &mut self.misaddressed,
            Refusal::NeedsPass | Refusal::NeedsConfirmation => &mut self.unconfirmed,
            Refusal::BadConfirmation | Refusal::WrongPass => &mut self.false_confirmation,
            Refusal::NotAPeer | Refusal::NeverOrders | Refusal::NoRandom => &mut self.other,
        }
    }
}

impl Tally {
    pub fn line(&self) -> Option<String> {
        let orders = &self.orders;
        (*self != Self::default()).then(|| {
            format!(
                "Ligações que não se fizeram: {} sem autenticar, {} de computador fora da lista, {} com cifra fraca, {} por demora, {} por lotação. Ordens recusadas: {} com assinatura errada, {} vencidas, {} com número repetido ou de outra ligação, {} para outro computador, {} sem a confirmação que a ação pede, {} com confirmação falsa, {} ilegíveis, {} por outro motivo.",
                self.unproven, self.strangers, self.weak, self.late, self.full,
                orders.forged, orders.expired, orders.reused, orders.misaddressed, orders.unconfirmed, orders.false_confirmation, orders.garbled, orders.other
            )
        })
    }
}
