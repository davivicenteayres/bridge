use std::collections::BTreeMap;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::Duration;

use iroh::endpoint::Builder;
use iroh::{Endpoint, EndpointAddr, RelayUrl, TransportAddr};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio::time::{Instant, interval, sleep};

use crate::kept;
use crate::peers::MachineId;
use crate::post::{packed, unpacked};
use crate::roads::{Addresses, Found};

const FILE: &str = "addresses.json";
const LASTS: u64 = 7 * 24 * 60 * 60;
const WRITES_AFTER: u64 = 24 * 60 * 60;
const LOOKS_EVERY: Duration = Duration::from_hours(1);
const WAITS_FOR_THE_PORT: Duration = Duration::from_secs(5);
const TRIES_EVERY: Duration = Duration::from_millis(250);
pub const EVERYWHERE: On = (Ipv4Addr::UNSPECIFIED, Ipv6Addr::UNSPECIFIED);

type On = (Ipv4Addr, Ipv6Addr);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ports {
    v4: Option<u16>,
    v6: Option<u16>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Kept {
    owner: MachineId,
    ports: Ports,
    addresses: BTreeMap<MachineId, Known>,
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Known {
    address: Vec<String>,
    worked: u64,
}

pub struct LastSeenAt {
    folder: PathBuf,
    kept: Kept,
    letters: BTreeMap<MachineId, u64>,
}

impl LastSeenAt {
    pub fn read(folder: &Path, owner: MachineId) -> Self {
        let kept = kept::read::<Kept>(folder, FILE).filter(|it| it.owner == owner);
        Self {
            folder: folder.to_owned(),
            kept: kept.unwrap_or_else(|| Kept {
                owner,
                ports: Ports::default(),
                addresses: BTreeMap::new(),
            }),
            letters: BTreeMap::new(),
        }
    }

    pub const fn ports(&self) -> Ports {
        self.kept.ports
    }

    pub fn tell(&mut self, addresses: &Addresses, relays: &[RelayUrl], now: u64) {
        self.kept.addresses.retain(|_, it| is_recent(it, now));
        for (machine, known) in &self.kept.addresses {
            if let Some(address) = unpacked(*machine, &known.address)
                && let Some(address) = only_by(relays, &address)
            {
                addresses.put_old(*machine, address);
            }
        }
    }

    pub async fn keep(
        mut self,
        addresses: Addresses,
        endpoint: Endpoint,
        mut sightings: watch::Receiver<BTreeMap<MachineId, u64>>,
        now: impl Fn() -> u64,
    ) {
        let mut seen = addresses.seen();
        let mut looks = interval(LOOKS_EVERY);
        self.kept.ports = Ports::of(&endpoint);
        let mut last = None;
        loop {
            let expired = self.gather(
                &seen.borrow_and_update(),
                &sightings.borrow_and_update(),
                now(),
            );
            addresses.drop_expired(&expired);
            if last.as_ref() != Some(&self.kept) {
                last = Some(self.kept.clone());
                self.write().await;
            }
            tokio::select! {
                changed = seen.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
                Ok(()) = sightings.changed() => {}
                _ = looks.tick() => {}
            }
        }
    }

    fn gather(
        &mut self,
        found: &Found,
        sightings: &BTreeMap<MachineId, u64>,
        now: u64,
    ) -> BTreeMap<MachineId, u64> {
        let mut expired = BTreeMap::new();
        let before = std::mem::take(&mut self.kept.addresses);
        for (machine, address) in found.addresses() {
            let (address, old) = (packed(address), before.get(&machine));
            let letters = found.letters(machine);
            let has_written = self.letters.insert(machine, letters).unwrap_or(0) != letters;
            let old = old.filter(|it| it.address == address);
            let worked = old.map_or(now, |it| {
                let seen = sightings.get(&machine).copied().unwrap_or(0);
                let seen = if has_written { now } else { seen };
                if seen >= it.worked.saturating_add(WRITES_AFTER) {
                    seen
                } else {
                    it.worked
                }
            });
            let known = Known { address, worked };
            if is_recent(&known, now) {
                self.kept.addresses.insert(machine, known);
            } else {
                expired.insert(machine, letters);
            }
        }
        expired
    }

    async fn write(&self) {
        let (folder, kept) = (self.folder.clone(), self.kept.clone());
        let written = tokio::task::spawn_blocking(move || {
            let bytes = serde_json::to_vec(&kept)?;
            kept::write(&folder, FILE, &bytes)
        });
        drop(written.await);
    }
}

impl Ports {
    pub fn of(endpoint: &Endpoint) -> Self {
        let sockets = endpoint.bound_sockets();
        let port = |is_v4: bool| {
            let one = sockets.iter().find(|it| it.is_ipv4() == is_v4);
            one.map(SocketAddr::port)
        };
        Self {
            v4: port(true),
            v6: port(false),
        }
    }
}

fn is_recent(known: &Known, now: u64) -> bool {
    let lasts = known.worked.saturating_add(LASTS);
    now < lasts && known.worked <= now.saturating_add(WRITES_AFTER)
}

fn only_by(relays: &[RelayUrl], address: &EndpointAddr) -> Option<EndpointAddr> {
    let is_ours = |it: &TransportAddr| match it {
        TransportAddr::Relay(url) => relays.contains(url),
        _ => true,
    };
    let kept = address.addrs.iter().filter(|it| is_ours(it)).cloned();
    let address = EndpointAddr::from_parts(address.id, kept);
    (!address.is_empty()).then_some(address)
}

pub async fn bind(build: impl Fn() -> Builder, on: On, ports: Ports) -> Option<Endpoint> {
    let until = Instant::now() + WAITS_FOR_THE_PORT;
    while let Some(builder) = with_ports(build(), on, ports) {
        if let Ok(endpoint) = builder.bind().await {
            return Some(endpoint);
        }
        if Instant::now() >= until {
            break;
        }
        sleep(TRIES_EVERY).await;
    }
    build().bind().await.ok()
}

fn with_ports(mut builder: Builder, on: On, ports: Ports) -> Option<Builder> {
    if let Some(port) = ports.v6 {
        builder = builder.bind_addr(SocketAddr::from((on.1, port))).ok()?;
    }
    builder.bind_addr(SocketAddr::from((on.0, ports.v4?))).ok()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn the_addresses_kept_by_every_earlier_bridge_still_read() {
        let machine = |byte: u8| MachineId::new([byte; 32]);
        let known = Known {
            address: vec!["192.0.2.7:4242".to_owned()],
            worked: 1_000_000,
        };
        let now = Kept {
            owner: machine(1),
            ports: Ports {
                v4: Some(4242),
                v6: Some(4243),
            },
            addresses: BTreeMap::from([(machine(2), known)]),
        };
        frozen::still_reads("addresses", &now);
    }
}
