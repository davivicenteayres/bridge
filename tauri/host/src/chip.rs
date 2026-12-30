use aws_lc_rs::digest::{SHA256, digest};
use bridge_win_sys::{BridgeName, ChipError, ChipKey, HelloError, ORDER_KEYS, confirm};

use crate::order::{is_list_text, is_order_text};
use crate::peers::{MachineId, OrderKey};
use crate::signing::{NoYes, OrderSigner, Unsigned};

pub struct ChipSigner(ChipKey);

impl ChipSigner {
    pub fn create(of: MachineId) -> Result<Self, ChipError> {
        ChipKey::create(&format!("{ORDER_KEYS}{of}")).map(Self)
    }

    pub fn open(of: MachineId) -> Result<Self, ChipError> {
        ChipKey::open(&format!("{ORDER_KEYS}{of}")).map(Self)
    }

    pub fn delete(of: MachineId) -> bool {
        match Self::open(of) {
            Ok(Self(key)) => key.delete().is_ok(),
            Err(why) => why == ChipError::NoKey,
        }
    }

    pub fn public(&self) -> Option<OrderKey> {
        OrderKey::new(self.0.public_point().ok()?)
    }

    pub fn sign_list(&self, text: &str) -> Option<[u8; 64]> {
        let is_ours = is_list_text(text);
        is_ours.then(|| self.sign_text(text)).flatten()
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

pub(crate) async fn yes_here(bridge: BridgeName, text: String) -> Result<Vec<u8>, NoYes> {
    let signed = tokio::task::spawn_blocking(move || confirm(&bridge, &text));
    match signed.await {
        Ok(Ok(signature)) => Ok(signature),
        Ok(Err(HelloError::Canceled)) => Err(NoYes::SaidNo),
        Ok(Err(why)) => {
            eprintln!("bridge-host: o Windows Hello falhou: {why}");
            Err(NoYes::Failed)
        }
        Err(_) => Err(NoYes::Failed),
    }
}
