use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use super::Why;
use crate::peers::MachineId;

pub const MOST_WAITING: usize = 20;
pub const LONGEST_WAIT: Duration = Duration::from_hours(12);
pub const LOOK_AGAIN: Duration = Duration::from_secs(15);
const MOST_TRIES: u32 = 2;
const MOST_ENDINGS: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "ToldEnding")]
pub enum Ending {
    Delivered,
    Lost(Why),
    Unknown,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ToldEnding {
    Known(KnownEnding),
    Newer(IgnoredAny),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum KnownEnding {
    Delivered,
    Lost(Why),
}

impl From<ToldEnding> for Ending {
    fn from(told: ToldEnding) -> Self {
        match told {
            ToldEnding::Known(KnownEnding::Delivered) => Self::Delivered,
            ToldEnding::Known(KnownEnding::Lost(why)) => Self::Lost(why),
            ToldEnding::Newer(IgnoredAny) => Self::Unknown,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastMessage {
    pub agent: String,
    pub ending: Ending,
    pub how_many: usize,
}

struct Text {
    number: u64,
    from: MachineId,
    said: String,
    waited: Duration,
    tries: u32,
    stopped_by_us: bool,
    is_leaving: bool,
}

#[derive(Default)]
pub struct Waiting {
    lines: BTreeMap<String, VecDeque<Text>>,
    endings: VecDeque<LastMessage>,
    kept: u64,
}

impl Waiting {
    pub fn keep(&mut self, from: MachineId, agent: &str, said: String) -> bool {
        let line = self.lines.entry(agent.to_owned()).or_default();
        if line.len() >= MOST_WAITING {
            return false;
        }
        self.kept += 1;
        line.push_back(Text {
            number: self.kept,
            from,
            said,
            waited: Duration::ZERO,
            tries: 0,
            stopped_by_us: false,
            is_leaving: false,
        });
        true
    }

    pub fn send_first(&mut self, agent: &str) -> Option<(u64, String)> {
        let text = self.lines.get_mut(agent)?.front_mut()?;
        text.is_leaving = true;
        Some((text.number, text.said.clone()))
    }

    pub fn seen_alive(&mut self, agent: &str) {
        for text in self.lines.get_mut(agent).into_iter().flatten() {
            text.stopped_by_us = false;
        }
    }

    pub fn was_stopped_by_us(&self, agent: &str) -> bool {
        self.lines
            .get(agent)
            .and_then(VecDeque::front)
            .is_some_and(|text| text.stopped_by_us)
    }

    pub fn end(&mut self, agent: &str, number: u64, ending: Ending) {
        let line = self.lines.get_mut(agent);
        let gone = line.and_then(|line| line.pop_front_if(|text| text.number == number));
        self.tidy();
        if gone.is_some() {
            self.tell(agent, ending, 1);
        }
    }

    pub fn try_again(&mut self, agent: &str, number: u64, why: Why) {
        let Some(text) = self
            .lines
            .get_mut(agent)
            .and_then(VecDeque::front_mut)
            .filter(|text| text.number == number)
        else {
            return;
        };
        text.tries += 1;
        text.is_leaving = false;
        text.stopped_by_us = why == Why::StoppedNotBack;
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
            let may_have_left = line.iter().any(|text| text.is_leaving && is_lost(text));
            line.retain(|text| !is_lost(text));
            if line.len() < before {
                let why = if may_have_left { Why::Unsure } else { why };
                lost.push((agent.clone(), before - line.len(), why));
            }
        }
        self.tidy();
        for (agent, how_many, why) in lost {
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
