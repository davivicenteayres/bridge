use aws_lc_rs::digest::{SHA256, digest};
use bridge_win_sys::{ChipError, ChipKey, ORDER_KEY};

use crate::order::{LIST_HEADER, is_order_text};
use crate::peers::OrderKey;
use crate::signing::{OrderSigner, Unsigned};

pub struct ChipSigner(ChipKey);

impl ChipSigner {
    pub fn create() -> Result<Self, ChipError> {
        ChipKey::create(ORDER_KEY).map(Self)
    }

    pub fn open() -> Result<Self, ChipError> {
        ChipKey::open(ORDER_KEY).map(Self)
    }

    pub fn public(&self) -> Option<OrderKey> {
        OrderKey::new(self.0.public_point().ok()?)
    }

    pub fn sign_list(&self, text: &str) -> Option<[u8; 64]> {
        let is_a_list = text
            .strip_prefix(LIST_HEADER)
            .is_some_and(|rest| rest.starts_with('\n'));
        is_a_list.then(|| self.sign_text(text)).flatten()
    }

    pub fn sign_order(&self, order: &Unsigned) -> Option<[u8; 64]> {
        self.sign_text(&order.text())
    }

    fn sign_text(&self, text: &str) -> Option<[u8; 64]> {
        if !is_order_text(text) {
            return None;
        }
        let hash = digest(&SHA256, text.as_bytes()).as_ref().try_into().ok()?;
        self.0.sign_hash(&hash).ok()
    }
}

impl OrderSigner for ChipSigner {
    async fn sign(&self, order: &Unsigned) -> Option<[u8; 64]> {
        self.sign_order(order)
    }
}
