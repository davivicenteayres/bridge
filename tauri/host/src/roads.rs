use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use iroh::{Endpoint, EndpointAddr, RelayUrl};

use crate::confirm::Role;
use crate::errands::Roads;
use crate::link::Link;
use crate::members::Transcript;
use crate::net::Road;
use crate::peers::MachineId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bridged {
    pub there: Role,
    pub exchange: Transcript,
    pub name: String,
}

pub type FindBridge = Box<dyn Fn(MachineId) -> Option<Bridged> + Send + Sync>;

#[derive(Clone, Default)]
pub struct Addresses(Arc<Mutex<BTreeMap<MachineId, EndpointAddr>>>);

impl Addresses {
    pub fn put(&self, machine: MachineId, address: EndpointAddr) -> bool {
        if machine != MachineId::new(*address.id.as_bytes()) {
            return false;
        }
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.insert(machine, address);
        true
    }

    fn of(&self, machine: MachineId) -> Option<EndpointAddr> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.get(&machine).cloned()
    }
}

pub struct Ways {
    pub endpoint: Endpoint,
    pub relays: Vec<RelayUrl>,
    pub link: Arc<Link>,
    pub addresses: Addresses,
    pub find: FindBridge,
}

impl Roads for Ways {
    type Road = Road<here::Signer, here::Signer>;

    fn to(&self, machine: MachineId, errand: Option<u64>) -> Option<Self::Road> {
        let bridged = (self.find)(machine)?;
        let address = self.addresses.of(machine)?;
        let signer = here::signer(&self.link, errand, &bridged.name);
        let confirmer = signer.clone();
        let (endpoint, relays) = (self.endpoint.clone(), self.relays.clone());
        let road = Road::new(endpoint, address, relays, bridged.there, signer, confirmer);
        Some(road.of_exchange(bridged.exchange))
    }
}

#[cfg(unix)]
mod here {
    use std::sync::Arc;

    use crate::link::{Link, LinkSigner};

    pub type Signer = LinkSigner;

    pub fn signer(link: &Arc<Link>, errand: Option<u64>, bridge: &str) -> Signer {
        link.signer(errand, bridge)
    }
}

#[cfg(windows)]
mod here {
    use std::sync::Arc;

    use bridge_win_sys::{BridgeName, confirm};

    use crate::chip::ChipSigner;
    use crate::link::Link;
    use crate::signing::{Confirmer, OrderSigner, ToConfirm, Unsigned};

    #[derive(Clone)]
    pub struct Signer {
        bridge: String,
    }

    pub fn signer(_link: &Arc<Link>, _errand: Option<u64>, bridge: &str) -> Signer {
        Signer {
            bridge: bridge.to_owned(),
        }
    }

    impl OrderSigner for Signer {
        async fn sign(&self, order: &Unsigned) -> Option<[u8; 64]> {
            let order = order.clone();
            let signed =
                tokio::task::spawn_blocking(move || ChipSigner::open().ok()?.sign_order(&order));
            signed.await.ok()?
        }
    }

    impl Confirmer for Signer {
        async fn confirm(&self, what: &ToConfirm) -> Option<Vec<u8>> {
            let bridge = BridgeName::new(&self.bridge)?;
            let text = what.text();
            let signed = tokio::task::spawn_blocking(move || confirm(&bridge, &text));
            signed.await.ok()?.ok()
        }
    }
}
