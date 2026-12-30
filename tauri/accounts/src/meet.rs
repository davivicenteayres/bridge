use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use data_encoding::HEXLOWER;
use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::book::{AccountId, Book, Role};
use crate::request::Identity;

#[cfg(test)]
mod tests;

pub const LONGEST_MESSAGE: usize = 4096;
pub const MESSAGES: usize = 3;
const LAST_WORDS: usize = 2;
pub const LASTS: Duration = Duration::from_mins(5);
pub const QUIET: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    MayNot,
    OnlyReceives,
    TwoOthersAreJoining([Identity; 2]),
    NoRandom,
    NotOpen,
    OutOfTurn,
    NotWhatWasSaid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    A,
    B,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    Waiting,
    Met {
        session: [u8; 32],
        side: Side,
        with: Identity,
        message: Option<Vec<u8>>,
    },
}

struct Waiting {
    machine: Identity,
    role: Role,
    since: Instant,
    asked: Instant,
}

struct Place {
    machine: Identity,
    role: Role,
    messages: Vec<Vec<u8>>,
    has_said_all: bool,
    has_left: bool,
}

struct Meeting {
    session: [u8; 32],
    since: Instant,
    places: [Place; 2],
}

#[derive(Default)]
struct Room {
    waiting: Option<Waiting>,
    meetings: Vec<Meeting>,
}

#[derive(Default)]
pub struct Meetings {
    rooms: BTreeMap<AccountId, Room>,
    swept: Option<Instant>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Message {
    Commitment(IgnoredAny),
    Opening(Opening),
    Accepted(IgnoredAny),
    Waits(IgnoredAny),
    Enters(IgnoredAny),
    NotVouched(IgnoredAny),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Opening {
    identity: String,
    role: Role,
    #[serde(rename = "orders")]
    _orders: IgnoredAny,
    #[serde(rename = "confirms")]
    _confirms: IgnoredAny,
    #[serde(rename = "salt")]
    _salt: IgnoredAny,
}

impl Meetings {
    pub fn open(
        &mut self,
        book: &Book,
        from: Identity,
        role: Role,
        now: Instant,
    ) -> Result<(), Refused> {
        let home = may(book, from, role)?;
        self.sweep(book, now);
        let room = self.rooms.entry(home).or_default();
        room.sweep(home, book, now);
        room.leave(from);
        if let Some(meeting) = room.meetings.iter().find(|it| !it.is_complete()) {
            let [a, b] = &meeting.places;
            return Err(Refused::TwoOthersAreJoining([a.machine, b.machine]));
        }
        let Some(first) = room.waiting.take() else {
            room.waiting = Some(Waiting {
                machine: from,
                role,
                since: now,
                asked: now,
            });
            return Ok(());
        };
        let mut session = [0; 32];
        if aws_lc_rs::rand::fill(&mut session).is_err() {
            room.waiting = Some(first);
            return Err(Refused::NoRandom);
        }
        room.meetings.push(Meeting {
            session,
            since: now,
            places: [Place::of(first.machine, first.role), Place::of(from, role)],
        });
        Ok(())
    }

    pub fn next(
        &mut self,
        book: &Book,
        from: Identity,
        seen: usize,
        now: Instant,
    ) -> Result<Next, Refused> {
        let room = self.room_of(book, from, now)?;
        if let Some(waiting) = room.waiting.as_mut().filter(|it| it.machine == from) {
            waiting.asked = now;
            return Ok(Next::Waiting);
        }
        let (meeting, side) = room.meeting_of(from)?;
        let other = &meeting.places[1 - side];
        Ok(Next::Met {
            session: meeting.session,
            side: if side == 0 { Side::A } else { Side::B },
            with: other.machine,
            message: other.messages.get(seen).cloned(),
        })
    }

    pub fn send(
        &mut self,
        book: &Book,
        from: Identity,
        turn: usize,
        message: Vec<u8>,
        now: Instant,
    ) -> Result<(), Refused> {
        let room = self.room_of(book, from, now)?;
        let (meeting, side) = room.meeting_of(from)?;
        let heard = meeting.places[1 - side].messages.len();
        let place = &mut meeting.places[side];
        if let Some(before) = place.messages.get(turn) {
            return (*before == message).then_some(()).ok_or(Refused::OutOfTurn);
        }
        if turn != place.messages.len() || place.has_said_all || heard < turn.min(MESSAGES) {
            return Err(Refused::OutOfTurn);
        }
        let Some(is_the_last) = is_what_was_said(&message, turn, from, place.role) else {
            room.meetings.retain(|it| it.is_settled() || !it.has(from));
            return Err(Refused::NotWhatWasSaid);
        };
        place.messages.push(message);
        place.has_said_all = is_the_last;
        Ok(())
    }

    pub fn leave(&mut self, book: &Book, from: Identity) {
        let home = book.home_of(from);
        if let Some(room) = home.and_then(|home| self.rooms.get_mut(&home)) {
            room.leave(from);
        }
    }

    fn room_of(&mut self, book: &Book, from: Identity, now: Instant) -> Result<&mut Room, Refused> {
        let home = book.home_of(from).ok_or(Refused::NotOpen)?;
        let room = self.rooms.get_mut(&home).ok_or(Refused::NotOpen)?;
        room.sweep(home, book, now);
        Ok(room)
    }

    fn sweep(&mut self, book: &Book, now: Instant) {
        let swept = *self.swept.get_or_insert(now);
        if now.saturating_duration_since(swept) < QUIET {
            return;
        }
        self.swept = Some(now);
        self.rooms.retain(|home, room| {
            room.sweep(*home, book, now);
            room.waiting.is_some() || !room.meetings.is_empty()
        });
    }
}

impl Room {
    fn sweep(&mut self, home: AccountId, book: &Book, now: Instant) {
        let age = |since| now.saturating_duration_since(since);
        let may = |machine, role| may(book, machine, role) == Ok(home);
        self.waiting.take_if(|it| {
            age(it.since) >= LASTS || age(it.asked) >= QUIET || !may(it.machine, it.role)
        });
        self.meetings.retain(|it| {
            age(it.since) < LASTS && it.places.iter().all(|it| may(it.machine, it.role))
        });
    }

    fn leave(&mut self, machine: Identity) {
        self.waiting.take_if(|it| it.machine == machine);
        self.meetings
            .retain(|it| it.is_settled() || !it.has(machine));
        for meeting in &mut self.meetings {
            for place in &mut meeting.places {
                place.has_left |= place.machine == machine;
            }
        }
        self.meetings
            .retain(|it| !it.places.iter().all(|it| it.has_left));
    }

    fn meeting_of(&mut self, machine: Identity) -> Result<(&mut Meeting, usize), Refused> {
        self.meetings
            .iter_mut()
            .find_map(|meeting| {
                let mut places = meeting.places.iter();
                let side = places.position(|it| it.machine == machine && !it.has_left)?;
                Some((meeting, side))
            })
            .ok_or(Refused::NotOpen)
    }
}

impl Meeting {
    fn has(&self, machine: Identity) -> bool {
        self.places.iter().any(|it| it.machine == machine)
    }

    fn is_complete(&self) -> bool {
        self.places.iter().all(|it| it.messages.len() >= MESSAGES)
    }

    fn is_settled(&self) -> bool {
        self.places.iter().all(|it| it.has_said_all)
    }
}

impl Place {
    const fn of(machine: Identity, role: Role) -> Self {
        Self {
            machine,
            role,
            messages: Vec::new(),
            has_said_all: false,
            has_left: false,
        }
    }
}

fn may(book: &Book, machine: Identity, role: Role) -> Result<AccountId, Refused> {
    book.may_join_as(machine, role).map_err(|why| match why {
        crate::book::Refused::OnlyReceives => Refused::OnlyReceives,
        _ => Refused::MayNot,
    })?;
    book.home_of(machine).ok_or(Refused::MayNot)
}

fn is_what_was_said(message: &[u8], turn: usize, from: Identity, role: Role) -> Option<bool> {
    if message.len() > LONGEST_MESSAGE {
        return None;
    }
    let message = serde_json::from_slice(message).ok()?;
    match (turn, message, role) {
        (0, Message::Commitment(_), _) => Some(false),
        (1, Message::Opening(opening), _) => {
            let is_theirs = opening.role == role && opening.identity == HEXLOWER.encode(&from);
            is_theirs.then_some(false)
        }
        (2, Message::Accepted(_), _) => Some(role == Role::Controls),
        (MESSAGES, Message::Waits(_), Role::Receives) => Some(false),
        (_, Message::Enters(_) | Message::NotVouched(_), Role::Receives) => (MESSAGES
            ..MESSAGES + LAST_WORDS)
            .contains(&turn)
            .then_some(true),
        _ => None,
    }
}
