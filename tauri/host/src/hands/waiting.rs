use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::Why;
use crate::peers::MachineId;

pub const MOST_WAITING: usize = 20;
pub const LONGEST_WAIT: Duration = Duration::from_hours(12);
pub const LOOK_AGAIN: Duration = Duration::from_secs(15);
const MOST_TRIES: u32 = 2;
const MOST_ENDINGS: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Ending {
    Delivered,
    Lost(Why),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastMessage {
    pub agent: String,
    pub ending: Ending,
    pub how_many: usize,
}

struct Text {
    from: MachineId,
    said: String,
    waited: Duration,
    tries: u32,
}

#[derive(Default)]
pub struct Waiting {
    lines: BTreeMap<String, VecDeque<Text>>,
    endings: VecDeque<LastMessage>,
}

impl Waiting {
    pub fn keep(&mut self, from: MachineId, agent: &str, said: String) -> bool {
        let line = self.lines.entry(agent.to_owned()).or_default();
        if line.len() >= MOST_WAITING {
            return false;
        }
        line.push_back(Text {
            from,
            said,
            waited: Duration::ZERO,
            tries: 0,
        });
        true
    }

    pub fn first(&self, agent: &str) -> Option<String> {
        Some(self.lines.get(agent)?.front()?.said.clone())
    }

    pub fn was_stopped_by_us(&self, agent: &str) -> bool {
        self.lines
            .get(agent)
            .and_then(VecDeque::front)
            .is_some_and(|text| text.tries > 0)
    }

    pub fn end_first(&mut self, agent: &str, ending: Ending) {
        let gone = self.lines.get_mut(agent).and_then(VecDeque::pop_front);
        self.tidy();
        if gone.is_some() {
            self.tell(agent, ending, 1);
        }
    }

    pub fn try_again(&mut self, agent: &str, why: Why) {
        let Some(text) = self.lines.get_mut(agent).and_then(VecDeque::front_mut) else {
            return;
        };
        text.tries += 1;
        if text.tries >= MOST_TRIES {
            self.lose_all(agent, why);
        }
    }

    pub fn lose_all(&mut self, agent: &str, why: Why) {
        let gone = self.lines.remove(agent).map_or(0, |line| line.len());
        if gone > 0 {
            self.tell(agent, Ending::Lost(why), gone);
        }
    }

    pub fn forget(&mut self, from: MachineId) {
        self.lose_if(Why::Forgotten, |text| text.from == from);
    }

    pub fn forget_everyone(&mut self) {
        self.lose_if(Why::Forgotten, |_| true);
    }

    pub fn pass(&mut self, time: Duration) {
        for text in self.lines.values_mut().flatten() {
            text.waited += time;
        }
        self.lose_if(Why::WaitedTooLong, |text| text.waited >= LONGEST_WAIT);
    }

    pub fn count(&self, agent: &str) -> usize {
        self.lines.get(agent).map_or(0, VecDeque::len)
    }

    pub fn agents(&self) -> Vec<String> {
        self.lines.keys().cloned().collect()
    }

    pub fn endings(&self) -> Vec<LastMessage> {
        self.endings.iter().cloned().collect()
    }

    fn lose_if(&mut self, why: Why, is_lost: impl Fn(&Text) -> bool) {
        let mut lost = Vec::new();
        for (agent, line) in &mut self.lines {
            let before = line.len();
            line.retain(|text| !is_lost(text));
            if line.len() < before {
                lost.push((agent.clone(), before - line.len()));
            }
        }
        self.tidy();
        for (agent, how_many) in lost {
            self.tell(&agent, Ending::Lost(why), how_many);
        }
    }

    fn tidy(&mut self) {
        self.lines.retain(|_, line| !line.is_empty());
    }

    fn tell(&mut self, agent: &str, ending: Ending, how_many: usize) {
        self.endings.retain(|last| last.agent != agent);
        self.endings.push_back(LastMessage {
            agent: agent.to_owned(),
            ending,
            how_many,
        });
        while self.endings.len() > MOST_ENDINGS {
            self.endings.pop_front();
        }
    }
}
