use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use bridge_core::sessions::Session;
use serde_json::Value;
use tokio::time::Instant;

use super::conducting::{Because, Far, Moved, Until, insist};
use super::moving::{Followed, Following, now, refused, theirs};
use super::{Core, CoreHands, Outcome, Which, Why, held};
use crate::crossing::home::TalkId;
use crate::crossing::ledger::{Crossing, CrossingId, LedgerError, Stands};
use crate::order::Action;
use crate::peers::MachineId;

const MOST_TO_COUNT: u64 = 64 * 1024 * 1024;
const ASKS_AGAIN_AFTER: Duration = Duration::from_secs(60);
const LOOKS: usize = 10;
const LOOK_EVERY: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wanting {
    Asked,
    Agreed,
}

pub struct Claim {
    core: Arc<Core>,
    id: CrossingId,
}

impl Drop for Claim {
    fn drop(&mut self) {
        held(&self.core.wanting).remove(self.id.as_str());
    }
}

impl Claim {
    fn stands(&self) -> bool {
        held(&self.core.wanting).contains_key(self.id.as_str())
    }

    fn is_agreed(&self) -> bool {
        let mut all = held(&self.core.wanting);
        let wanting = all.get_mut(self.id.as_str());
        wanting.is_some_and(|it| {
            *it = Wanting::Agreed;
            true
        })
    }
}

impl CoreHands {
    pub async fn stands_awake_here(&self, id: &CrossingId) -> bool {
        let Some(known) = self.crossing(id) else {
            return false;
        };
        let listed = self.0.listed(&known.agent).await;
        listed.is_ok_and(|one| one.is_some_and(|one| one.is_alive()))
    }

    pub async fn claims(
        &self,
        far: &impl Far,
        id: &CrossingId,
        stays_there: bool,
    ) -> Result<Claim, Because> {
        self.0.tells_of_two(far, id).await?;
        let claim = self.0.wants(id).map_err(Because::Refused)?;
        match self.0.asks_to_choose(far, id, stays_there).await? {
            Followed::Agreed if claim.is_agreed() => Ok(claim),
            Followed::Agreed => Err(Because::Refused(Why::OneAtATime)),
            Followed::GaveWay => Err(Because::Refused(Why::NotRunning)),
            _ => Err(Because::Refused(Why::NotUnderstood)),
        }
    }

    pub async fn stops_here(&self, claim: &Claim) -> Result<(), Why> {
        let known = self.0.the_last_of_two(&claim.id)?;
        let which = Which { agent: known.agent };
        let data = serde_json::to_string(&which).map_err(|_| Why::Failed)?;
        let still = || claim.stands();
        match self.does(known.with, Action::Stop, &data, &still).await {
            Outcome::Stopped(_) | Outcome::NotDone(Why::NotRunning) => Ok(()),
            Outcome::NotDone(Why::Forgotten) => Err(Why::OneAtATime),
            Outcome::NotDone(why) => Err(why),
            _ => Err(Why::Failed),
        }
    }

    pub async fn settle_after_choosing(
        &self,
        far: &impl Far,
        claim: &Claim,
        patience: Duration,
    ) -> Result<Moved, Why> {
        let mut looks = 0;
        loop {
            let ended = self.settle_one(far, &claim.id, patience).await?;
            looks += 1;
            if ended != Moved::Unsettled(Because::TwoAwake) || looks >= LOOKS {
                let _has_told = self.0.tells_of_two(far, &claim.id).await;
                return Ok(ended);
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
    }

    pub async fn takes_back(
        &self,
        far: &impl Far,
        id: &CrossingId,
        patience: Duration,
    ) -> Result<Followed, Because> {
        let core = &self.0;
        {
            let _turn = core.changing.lock().await;
            core.close_what_was_waking()
                .await
                .map_err(Because::Refused)?;
            let known = core.the_last_of_two(id).map_err(Because::Refused)?;
            let asleep = core.nobody_awake(&known.agent).await;
            asleep.map_err(Because::Refused)?;
        }
        let far = &Until::since_the_first_question(far, patience);
        core.tells_of_two(far, id).await?;
        let claim = core.wants(id).map_err(Because::Refused)?;
        match core.asks_to_choose(far, id, false).await? {
            Followed::GaveWay => {}
            Followed::Agreed => return Err(Because::Refused(Why::StillRunning)),
            _ => return Err(Because::Refused(Why::NotUnderstood)),
        }
        let _turn = core.changing.lock().await;
        if !claim.is_agreed() {
            return Err(Because::Refused(Why::OneAtATime));
        }
        let known = core.the_last_of_two(id).map_err(Because::Refused)?;
        let on = core.the_person_turns_on(&known).await;
        on.map_err(Because::Refused)
    }

    pub async fn asks_how_it_stands(&self, far: &impl Far) -> Vec<(CrossingId, Moved)> {
        let mut news = Vec::new();
        for known in self.0.waits_on(far.machine()) {
            let was_silent = held(&self.0.silent).contains(known.id.as_str());
            let asked = self.0.tells_of_two(far, &known.id).await;
            let is_silent = matches!(asked, Err(Because::LineLost));
            if is_silent {
                self.has_no_answer(&known.id);
            } else {
                held(&self.0.silent).remove(known.id.as_str());
            }
            let there = self.crossing(&known.id).and_then(|now| now.two);
            let is_awake = there.map(|it| it.is_awake);
            if is_silent == was_silent && is_awake == known.two.map(|it| it.is_awake) {
                continue;
            }
            let is_twice = is_awake == Some(true) && self.stands_awake_here(&known.id).await;
            news.push((
                known.id,
                if is_twice {
                    Moved::Unsettled(Because::TwoAwake)
                } else {
                    Moved::Stayed(Because::LineLost)
                },
            ));
        }
        news
    }

    pub fn may_ask(&self, there: MachineId) -> bool {
        let mut asked = held(&self.0.asked_at);
        let before = asked.get(&there);
        if before.is_some_and(|at| at.elapsed() < ASKS_AGAIN_AFTER) {
            return false;
        }
        asked.insert(there, Instant::now());
        true
    }

    pub fn is_one_of_two(&self, known: &Crossing) -> bool {
        self.0.waits_for_the_other(known)
    }

    pub fn has_no_answer(&self, id: &CrossingId) {
        held(&self.0.silent).insert(id.as_str().to_owned());
    }

    pub fn waits_on(&self) -> Vec<MachineId> {
        let Ok(mover) = self.0.mover() else {
            return Vec::new();
        };
        let all = mover.arrivals.ledger().all_readable().unwrap_or_default();
        let mut machines: Vec<_> = all
            .iter()
            .filter(|known| self.0.waits_for_the_other(known))
            .map(|known| known.with)
            .collect();
        machines.sort_unstable();
        machines.dedup();
        machines
    }
}

impl Core {
    fn waits_on(&self, there: MachineId) -> Vec<Crossing> {
        let Ok(mover) = self.mover() else {
            return Vec::new();
        };
        let mut all = mover.arrivals.ledger().all_readable().unwrap_or_default();
        all.retain(|known| known.with == there && self.waits_for_the_other(known));
        all
    }

    pub(super) fn waits_for_the_other(&self, known: &Crossing) -> bool {
        let Ok(mover) = self.mover() else {
            return false;
        };
        known.were_two() && mover.arrivals.ledger().is_the_latest(known) == Ok(true)
    }

    fn wants(self: &Arc<Self>, id: &CrossingId) -> Result<Claim, Why> {
        let mut all = held(&self.wanting);
        if all.contains_key(id.as_str()) {
            return Err(Why::OneAtATime);
        }
        all.insert(id.as_str().to_owned(), Wanting::Asked);
        Ok(Claim {
            core: Arc::clone(self),
            id: id.clone(),
        })
    }

    fn concedes(&self, id: &CrossingId, from: MachineId) -> Result<(), Why> {
        let mut all = held(&self.wanting);
        match all.get(id.as_str()) {
            None => Ok(()),
            Some(Wanting::Asked) if self.this_one.get().is_some_and(|it| *it > from) => {
                all.remove(id.as_str());
                Ok(())
            }
            Some(_) => Err(Why::OneAtATime),
        }
    }

    fn the_last_of_two(&self, id: &CrossingId) -> Result<Crossing, Why> {
        let ledger = self.mover()?.arrivals.ledger();
        let known = ledger.get(id).map_err(refused)?;
        let known = known.filter(Crossing::were_two);
        let known = known.ok_or(Why::CrossingClosed)?;
        if ledger.is_the_latest(&known).map_err(refused)? {
            Ok(known)
        } else {
            Err(Why::WentElsewhere)
        }
    }

    async fn asks_to_choose(
        &self,
        far: &impl Far,
        id: &CrossingId,
        stays_there: bool,
    ) -> Result<Followed, Because> {
        let asked = Following::Choose {
            crossing: id.clone(),
            stays_there,
        };
        followed(insist(|| far.follow(&asked)).await?)
    }

    pub(super) async fn tells_of_two(
        &self,
        far: &impl Far,
        id: &CrossingId,
    ) -> Result<(), Because> {
        let ledger = self.mover().map_err(Because::Refused)?.arrivals.ledger();
        let known = ledger
            .get(id)
            .map_err(|why| Because::Refused(refused(why)))?;
        let known = known.ok_or(Because::Refused(Why::CrossingClosed))?;
        let here = self.stands(&known).await.map_err(Because::Refused)?;
        let asked = Following::Two {
            crossing: id.clone(),
            here,
        };
        let there = match followed(insist(|| far.follow(&asked)).await?) {
            Ok(Followed::Stands(there)) => there,
            Ok(_) => return Err(Because::Refused(Why::NotUnderstood)),
            Err(why) => {
                if why == Because::Refused(Why::WentElsewhere) {
                    let _is_noted = ledger.went_elsewhere(id);
                }
                return Err(why);
            }
        };
        let noted = ledger.there_are_two(id, far.machine(), there);
        noted.map_err(|why| Because::Refused(refused(why)))
    }

    pub(super) async fn hears_of_two(
        &self,
        from: MachineId,
        id: &CrossingId,
        there: Stands,
    ) -> Result<Followed, Why> {
        let ledger = self.mover()?.arrivals.ledger();
        let known = theirs(ledger.get(id), from)?;
        if !ledger.is_the_latest(&known).map_err(refused)? {
            return Err(Why::WentElsewhere);
        }
        match ledger.there_are_two(id, from, there) {
            Err(LedgerError::Finished) => return Err(Why::CrossingClosed),
            noted => noted.map_err(refused)?,
        }
        Ok(Followed::Stands(self.stands(&known).await?))
    }

    pub(super) async fn hears_a_choice(
        &self,
        from: MachineId,
        id: &CrossingId,
        stays_here: bool,
    ) -> Result<Followed, Why> {
        let ledger = self.mover()?.arrivals.ledger();
        theirs(ledger.get(id), from)?;
        let known = self.the_last_of_two(id)?;
        let listed = self.listed(&known.agent).await?;
        let is_awake = listed.is_some_and(|one| one.is_alive());
        if !is_awake && stays_here {
            return Err(Why::NotRunning);
        }
        self.concedes(id, from)?;
        if is_awake {
            return Ok(Followed::Agreed);
        }
        ledger.gave_up(id, from, now()).map_err(refused)?;
        self.leaves_the_list(&known).await;
        Ok(Followed::GaveWay)
    }

    pub(super) async fn leaves_the_list(&self, known: &Crossing) -> bool {
        let Ok(listed) = self.listed(&known.agent).await else {
            return false;
        };
        let Some(session) = listed else {
            return true;
        };
        if session.is_alive() || !self.comes_back_whole(known, &session) {
            return false;
        }
        match &session.short_id {
            Some(short) => self.sessions.remove(short).await.is_ok(),
            None => false,
        }
    }

    pub(super) fn comes_back_whole(&self, known: &Crossing, session: &Session) -> bool {
        let options = self
            .sessions
            .kept_options(session, &self.shelf.instructions());
        let (Some(options), Ok(mover)) = (options, self.mover()) else {
            return false;
        };
        let noted = mover.arrivals.ledger();
        known.landing.is_some() || noted.comes_back_with(&known.id, &options).is_ok()
    }

    pub(super) fn one_of_two(&self, agent: &str) -> Option<Crossing> {
        let ledger = self.mover().ok()?.arrivals.ledger();
        let all = ledger.all_readable().ok()?;
        all.into_iter().find(|known| {
            known.agent.eq_ignore_ascii_case(agent) && self.waits_for_the_other(known)
        })
    }

    async fn stands(&self, known: &Crossing) -> Result<Stands, Why> {
        let listed = self.listed(&known.agent).await?;
        let is_awake = listed.is_some_and(|one| one.is_alive());
        Ok(self.stands_with(known, is_awake).await)
    }

    pub(super) async fn stands_with(&self, known: &Crossing, is_awake: bool) -> Stands {
        let talk = TalkId::new(&known.agent).and_then(|id| {
            let found = self.mover().ok()?.arrivals.home().find(&id);
            found.ok().flatten()
        });
        let parted_at = self
            .mover()
            .ok()
            .and_then(|mover| mover.arrivals.ledger().parted(&known.id));
        let read = tokio::task::spawn_blocking(move || {
            let file = talk?.file;
            let changed = std::fs::metadata(&file).ok()?.modified().ok()?;
            let changed = changed.duration_since(UNIX_EPOCH).ok()?.as_secs();
            Some((changed, parted_at.and_then(|at| messages_after(&file, at))))
        });
        let read = read.await.ok().flatten();
        Stands {
            is_awake,
            changed: read.map(|(changed, _)| changed),
            messages: read.and_then(|(_, messages)| messages),
        }
    }
}

fn followed(answer: Outcome) -> Result<Followed, Because> {
    match answer {
        Outcome::Followed(followed) => Ok(followed),
        Outcome::NotDone(Why::NotUnderstood) => Err(Because::Refused(Why::OlderThere)),
        Outcome::NotDone(why) => Err(Because::Refused(why)),
        _ => Err(Because::Refused(Why::NotUnderstood)),
    }
}

fn messages_after(file: &Path, parted_at: u64) -> Option<u64> {
    let mut file = File::open(file).ok()?;
    let long = file.metadata().ok()?.len().checked_sub(parted_at)?;
    if long > MOST_TO_COUNT {
        return None;
    }
    file.seek(SeekFrom::Start(parted_at)).ok()?;
    let mut last_answer = None;
    let mut count = 0;
    for line in BufReader::new(file.take(long)).lines() {
        let Ok(line) = serde_json::from_str::<Value>(&line.ok()?) else {
            continue;
        };
        if !is_said(&line) {
            continue;
        }
        let answer = line["message"]["id"].as_str().map(str::to_owned);
        if answer.is_none() || answer != last_answer {
            count += 1;
        }
        last_answer = answer;
    }
    Some(count)
}

fn is_said(line: &Value) -> bool {
    let is_someone = matches!(line["type"].as_str(), Some("user" | "assistant"));
    if !is_someone || line["isMeta"] == true || line["isSidechain"] == true {
        return false;
    }
    match &line["message"]["content"] {
        Value::String(text) => !text.trim().is_empty(),
        Value::Array(parts) => parts.iter().any(|part| part["type"] == "text"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_said_after_parting_is_counted_once_each() {
        let folder = std::env::temp_dir().join(format!("kb-said-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("a.jsonl");
        let before = "{\"type\":\"user\",\"message\":{\"content\":\"before\"}}\n";
        let after = [
            r#"{"type":"user","message":{"content":"one"}}"#,
            r#"{"type":"assistant","message":{"id":"m","content":[{"type":"text","text":"two"}]}}"#,
            r#"{"type":"assistant","message":{"id":"m","content":[{"type":"text","text":"more"}]}}"#,
            r#"{"type":"assistant","message":{"id":"n","content":[{"type":"tool_use"}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result"}]}}"#,
            r#"{"type":"user","isMeta":true,"message":{"content":"note"}}"#,
            r#"{"type":"summary"}"#,
            "half a li",
        ];
        std::fs::write(&file, format!("{before}{}", after.join("\n"))).unwrap();
        assert_eq!(messages_after(&file, before.len() as u64), Some(2));
        assert_eq!(messages_after(&file, 0), Some(3));
        assert_eq!(messages_after(&file, 1 << 40), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
