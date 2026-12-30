use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

pub const MOST_WAITING: usize = 20;
pub const LONGEST_WAIT: Duration = Duration::from_hours(12);
pub const LOOK_AGAIN: Duration = Duration::from_secs(15);

struct Text {
    said: String,
    waited: Duration,
}

#[derive(Default)]
pub struct Waiting(BTreeMap<String, VecDeque<Text>>);

impl Waiting {
    pub fn keep(&mut self, agent: &str, said: String) -> bool {
        let line = self.0.entry(agent.to_owned()).or_default();
        if line.len() >= MOST_WAITING {
            return false;
        }
        line.push_back(Text {
            said,
            waited: Duration::ZERO,
        });
        true
    }

    pub fn first(&self, agent: &str) -> Option<&str> {
        self.0.get(agent)?.front().map(|text| text.said.as_str())
    }

    pub fn drop_first(&mut self, agent: &str) {
        if let Some(line) = self.0.get_mut(agent) {
            line.pop_front();
        }
        self.0.retain(|_, line| !line.is_empty());
    }

    pub fn drop_all(&mut self, agent: &str) {
        self.0.remove(agent);
    }

    pub fn count(&self, agent: &str) -> usize {
        self.0.get(agent).map_or(0, VecDeque::len)
    }

    pub fn agents(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }

    pub fn pass(&mut self, time: Duration) {
        for line in self.0.values_mut() {
            for text in line.iter_mut() {
                text.waited += time;
            }
            line.retain(|text| text.waited < LONGEST_WAIT);
        }
        self.0.retain(|_, line| !line.is_empty());
    }
}
