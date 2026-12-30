use std::time::{Duration, Instant};

use data_encoding::{BASE64, HEXLOWER};
use serde_json::{Value, json};

use crate::house::Role;
use crate::{Id, Said, drawn};

const QUIET: Duration = Duration::from_secs(15);
const LASTS: Duration = Duration::from_mins(5);
const EACH_SAYS: usize = 3;

#[derive(Default)]
pub struct Room {
    waiting: Option<(Id, Role, Instant)>,
    talks: Vec<Talk>,
}

struct Talk {
    session: String,
    since: Instant,
    sides: [Side; 2],
}

struct Side {
    machine: Id,
    role: Role,
    said: Vec<Vec<u8>>,
    is_done: bool,
    has_left: bool,
}

pub struct Short {
    pub number: u64,
    pub since: u64,
    pub system: &'static str,
    pub by_code: bool,
}

impl Short {
    fn told(&self) -> Value {
        json!({
            "number": self.number,
            "since": self.since,
            "saysItIs": self.system,
            "enteredByCode": self.by_code,
        })
    }
}

impl Side {
    const fn new(machine: Id, role: Role) -> Self {
        Self {
            machine,
            role,
            said: Vec::new(),
            is_done: false,
            has_left: false,
        }
    }
}

impl Talk {
    fn is_over(&self) -> bool {
        self.sides.iter().all(|it| it.is_done)
    }

    fn has(&self, machine: Id) -> bool {
        self.sides.iter().any(|it| it.machine == machine)
    }
}

impl Room {
    pub fn open(&mut self, from: Id, role: Role, short: impl Fn(Id) -> Option<Short>) -> Said {
        self.sweep();
        self.leave(from);
        let is_begun = |it: &&Talk| it.sides.iter().any(|it| it.said.len() < EACH_SAYS);
        if let Some(talk) = self.talks.iter().find(is_begun) {
            let others = talk.sides.iter().filter_map(|it| short(it.machine));
            let others: Vec<_> = others.map(|it| it.told()).collect();
            return Ok(json!({"state": "twoOthers", "others": others}));
        }
        let Some((first, its_role, _)) = self.waiting.take() else {
            self.waiting = Some((from, role, Instant::now()));
            return Ok(json!({"state": "waiting"}));
        };
        self.talks.push(Talk {
            session: drawn().ok_or("noRandom")?,
            since: Instant::now(),
            sides: [Side::new(first, its_role), Side::new(from, role)],
        });
        self.next(from, 0, short)
    }

    pub fn next(&mut self, from: Id, seen: usize, short: impl Fn(Id) -> Option<Short>) -> Said {
        self.sweep();
        if let Some(waiting) = self.waiting.as_mut().filter(|it| it.0 == from) {
            waiting.2 = Instant::now();
            return Ok(json!({"state": "waiting"}));
        }
        let (talk, at) = self.talk_of(from)?;
        let other = &talk.sides[1 - at];
        let with = short(other.machine).ok_or("joinNotOpen")?;
        Ok(json!({
            "state": "met",
            "session": talk.session,
            "side": if at == 0 { "a" } else { "b" },
            "with": with.told(),
            "message": other.said.get(seen).map(|it| BASE64.encode(it)),
        }))
    }

    pub fn send(&mut self, from: Id, turn: usize, message: Vec<u8>) -> Result<(), &'static str> {
        self.sweep();
        let (talk, at) = self.talk_of(from)?;
        let heard = talk.sides[1 - at].said.len();
        let side = &mut talk.sides[at];
        if let Some(before) = side.said.get(turn) {
            return (*before == message).then_some(()).ok_or("outOfTurn");
        }
        if turn != side.said.len() || side.is_done || heard < turn.min(EACH_SAYS) {
            return Err("outOfTurn");
        }
        let Some(is_the_last) = ends_with(&message, turn, side) else {
            self.talks.retain(|it| it.is_over() || !it.has(from));
            return Err("notWhatWasSaid");
        };
        side.said.push(message);
        side.is_done = is_the_last;
        Ok(())
    }

    pub fn leave(&mut self, machine: Id) {
        self.waiting.take_if(|it| it.0 == machine);
        self.talks.retain(|it| it.is_over() || !it.has(machine));
        let sides = self.talks.iter_mut().flat_map(|it| &mut it.sides);
        for side in sides.filter(|it| it.machine == machine) {
            side.has_left = true;
        }
        self.talks
            .retain(|it| it.sides.iter().any(|it| !it.has_left));
    }

    fn sweep(&mut self) {
        self.waiting.take_if(|it| it.2.elapsed() >= QUIET);
        self.talks.retain(|it| it.since.elapsed() < LASTS);
    }

    fn talk_of(&mut self, machine: Id) -> Result<(&mut Talk, usize), &'static str> {
        let mut talks = self.talks.iter_mut();
        let found = talks.find_map(|talk| {
            let mut sides = talk.sides.iter();
            let at = sides.position(|it| it.machine == machine && !it.has_left)?;
            Some((talk, at))
        });
        found.ok_or("joinNotOpen")
    }
}

fn ends_with(message: &[u8], turn: usize, side: &Side) -> Option<bool> {
    let message: Value = serde_json::from_slice(message).ok()?;
    let (kind, card) = message.as_object()?.iter().next()?;
    let receives = side.role == Role::Receives;
    match (turn, kind.as_str()) {
        (0, "commitment") => Some(false),
        (1, "opening") => {
            let role = serde_json::to_value(side.role).ok()?;
            let is_theirs = card["identity"] == HEXLOWER.encode(&side.machine);
            (is_theirs && card["role"] == role).then_some(false)
        }
        (2, "accepted") => Some(!receives),
        (3, "waits") if receives => Some(false),
        (3 | 4, "enters" | "notVouched") if receives => Some(true),
        _ => None,
    }
}
