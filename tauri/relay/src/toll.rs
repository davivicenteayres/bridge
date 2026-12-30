use std::collections::{BTreeMap, BTreeSet};

use data_encoding::HEXLOWER;
use iroh_base::EndpointId;

pub const AT_ONCE: usize = 50;

type Sums = BTreeMap<EndpointId, u64>;

#[derive(Default)]
pub struct Toll {
    waiting: Sums,
    said: Option<(String, Sums)>,
}

impl Toll {
    pub fn add(&mut self, passed: Sums, slow: BTreeSet<EndpointId>) {
        let slow = slow.into_iter().map(|it| (it, 0));
        for (machine, bytes) in passed.into_iter().chain(slow) {
            let sum = self.waiting.entry(machine).or_default();
            *sum = sum.saturating_add(bytes);
        }
    }

    pub fn next(&mut self) -> Option<(&str, &Sums)> {
        if self.said.is_none() && !self.waiting.is_empty() {
            let mut batch = [0; 16];
            aws_lc_rs::rand::fill(&mut batch).ok()?;
            let next = self.waiting.keys().nth(AT_ONCE).copied();
            let rest = next.map(|it| self.waiting.split_off(&it));
            let now = std::mem::replace(&mut self.waiting, rest.unwrap_or_default());
            self.said = Some((HEXLOWER.encode(&batch), now));
        }
        self.said
            .as_ref()
            .map(|(batch, passed)| (batch.as_str(), passed))
    }

    pub fn was_heard(&mut self) {
        self.said = None;
    }
}

#[cfg(test)]
mod tests {
    use iroh_base::SecretKey;

    use super::*;

    #[test]
    fn what_was_not_heard_is_said_again_the_same_and_the_rest_waits() {
        let machine = |seed: u8| SecretKey::from_bytes(&[seed; 32]).public();
        let mut toll = Toll::default();
        assert!(toll.next().is_none());
        toll.add(BTreeMap::from([(machine(1), 5)]), BTreeSet::new());
        let first = toll
            .next()
            .map(|(batch, sums)| (batch.to_owned(), sums.clone()));
        toll.add(BTreeMap::from([(machine(1), 7)]), [machine(2)].into());
        let again = toll
            .next()
            .map(|(batch, sums)| (batch.to_owned(), sums.clone()));
        assert_eq!(first, again);
        toll.was_heard();
        let (batch, sums) = toll.next().unwrap();
        assert_ne!(batch, first.unwrap().0);
        assert_eq!(*sums, BTreeMap::from([(machine(1), 7), (machine(2), 0)]));
        toll.was_heard();
        assert!(toll.next().is_none());
        toll.add(
            (0..120).map(|it| (machine(it), 1)).collect(),
            BTreeSet::new(),
        );
        let mut sizes = Vec::new();
        while let Some((_, sums)) = toll.next() {
            sizes.push(sums.len());
            toll.was_heard();
        }
        assert_eq!(sizes, [AT_ONCE, AT_ONCE, 20]);
    }
}
