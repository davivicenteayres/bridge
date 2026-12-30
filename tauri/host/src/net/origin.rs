use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use iroh::endpoint::IncomingAddr;

use super::held;
use crate::peers::MachineId;

pub(super) const PER_ORIGIN: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Origin {
    House([u8; 4]),
    WideHouse([u8; 8]),
    Relayed(MachineId),
    Other,
}

impl Origin {
    pub(super) fn of(address: &IncomingAddr) -> Self {
        match address {
            IncomingAddr::Ip(address) => Self::of_ip(address.ip()),
            IncomingAddr::Relay { endpoint_id, .. } => {
                Self::Relayed(MachineId::new(*endpoint_id.as_bytes()))
            }
            _ => Self::Other,
        }
    }

    pub(super) fn of_ip(ip: IpAddr) -> Self {
        match ip.to_canonical() {
            IpAddr::V4(ip) => Self::House(ip.octets()),
            IpAddr::V6(ip) => {
                let [a, b, c, d, e, f, g, h, ..] = ip.octets();
                Self::WideHouse([a, b, c, d, e, f, g, h])
            }
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Crowd(Arc<Mutex<BTreeMap<Origin, usize>>>);

pub(super) struct Place {
    crowd: Crowd,
    origin: Origin,
}

impl Crowd {
    pub(super) fn enter(&self, origin: Origin) -> Option<Place> {
        let mut inside = held(&self.0);
        let count = inside.entry(origin).or_default();
        if *count >= PER_ORIGIN {
            return None;
        }
        *count += 1;
        Some(Place {
            crowd: self.clone(),
            origin,
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut inside = held(&self.crowd.0);
        if let Some(count) = inside.get_mut(&self.origin) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                inside.remove(&self.origin);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origin(ip: &str) -> Origin {
        Origin::of_ip(ip.parse().unwrap())
    }

    #[test]
    fn a_house_is_one_origin_however_its_address_is_written() {
        assert_eq!(origin("192.0.2.7"), origin("::ffff:192.0.2.7"));
        assert_ne!(origin("192.0.2.7"), origin("192.0.2.8"));
        assert_eq!(origin("2001:db8:1:2::1"), origin("2001:db8:1:2:9:9:9:9"));
        assert_ne!(origin("2001:db8:1:2::1"), origin("2001:db8:1:3::1"));
    }

    #[test]
    fn an_origin_fills_only_its_own_places_and_gives_them_back() {
        let (crowd, one, other) = (Crowd::default(), origin("192.0.2.7"), origin("192.0.2.8"));
        let mut places: Vec<_> = (0..PER_ORIGIN).map(|_| crowd.enter(one).unwrap()).collect();
        assert!(crowd.enter(one).is_none());
        assert!(crowd.enter(other).is_some());
        places.pop();
        assert!(crowd.enter(one).is_some());
        places.clear();
        assert!(held(&crowd.0).is_empty());
    }
}
