use std::collections::{BTreeMap, BTreeSet};
use std::time::UNIX_EPOCH;

use aws_lc_rs::digest::{SHA256, digest};
use data_encoding::{BASE64, HEXLOWER};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::meet::{Room, Short};
use crate::{Id, Said, drawn};

const PERSON: u8 = 100;
const NAME: &str = "Ana Exemplo";
const PHOTO: &str = "https://avatars.githubusercontent.com/u/1";
const WEEK: u64 = 7 * 24 * 60 * 60;
pub const LONGEST_NOTICE: usize = 1024;
const LONGEST_LETTER: usize = 2048;
const LONGEST_KEY: usize = 512;

struct Person {
    name: String,
    photo: Option<String>,
}

impl Default for Person {
    fn default() -> Self {
        Self {
            name: NAME.to_owned(),
            photo: Some(PHOTO.to_owned()),
        }
    }
}

#[derive(Default)]
pub struct House {
    person: Person,
    accounts: BTreeMap<u8, Account>,
    home: BTreeMap<Id, u8>,
    ended: BTreeSet<Id>,
    tickets: BTreeMap<String, Login>,
    passes: BTreeMap<String, Login>,
    codes: BTreeSet<Id>,
}

#[derive(Clone)]
struct Login {
    from: Id,
    secret_hash: String,
    port: u16,
}

#[derive(Default)]
struct Account {
    drawn: u64,
    machines: BTreeMap<Id, Machine>,
    said: BTreeSet<(Id, Id)>,
    met: BTreeSet<(Id, Id)>,
    only_receives: BTreeSet<(Id, Id)>,
    by_code: BTreeSet<(Id, Id)>,
    forgot: BTreeSet<(Id, Id)>,
    keys: BTreeMap<Id, String>,
    letters: BTreeMap<(Id, Id), String>,
    notices: BTreeMap<(Id, Id), (String, bool)>,
    deletion: Option<(u64, u64)>,
    room: Room,
}

struct Machine {
    number: u64,
    since: u64,
    system: &'static str,
    by_code: bool,
    is_out: bool,
    is_forgotten: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Provider {
    GitHub,
    Google,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum System {
    Mac,
    Windows,
    Linux,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Controls,
    Receives,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AskLogin {
    #[serde(rename = "provider")]
    _provider: Provider,
    secret_hash: String,
    port: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskCode {
    provider: Provider,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Finish {
    pass: String,
    secret: String,
    system: System,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    pass: String,
    secret: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Me {
    system: System,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Other {
    machine: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Bridged {
    machine: String,
    #[serde(default)]
    other_controls: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Numbered {
    number: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Notice {
    machine: String,
    notice: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Key {
    key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Letter {
    machine: String,
    letter: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Join {
    role: Role,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Next {
    seen: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Send {
    turn: usize,
    message: String,
}

fn read<T: DeserializeOwned>(body: &[u8]) -> Result<T, &'static str> {
    serde_json::from_slice(body).map_err(|_| "badBody")
}

fn id(text: &str) -> Result<Id, &'static str> {
    let bytes = HEXLOWER.decode(text.as_bytes()).ok();
    bytes.and_then(|it| it.try_into().ok()).ok_or("badBody")
}

fn fits(text: &str, most: usize) -> Result<Vec<u8>, &'static str> {
    let bytes = BASE64.decode(text.as_bytes()).ok();
    bytes.filter(|it| it.len() <= most).ok_or("badBody")
}

fn pair(one: Id, other: Id) -> (Id, Id) {
    (one.min(other), one.max(other))
}

fn hash(bytes: &[u8]) -> String {
    HEXLOWER.encode(digest(&SHA256, bytes).as_ref())
}

fn unix_now() -> u64 {
    UNIX_EPOCH.elapsed().map_or(0, |it| it.as_secs())
}

const fn system_word(system: System) -> &'static str {
    match system {
        System::Mac => "mac",
        System::Windows => "windows",
        System::Linux => "linux",
    }
}

impl House {
    pub fn the_person_is(&mut self, name: &str, photo: Option<&str>) {
        self.person = Person {
            name: name.to_owned(),
            photo: photo.map(str::to_owned),
        };
    }

    pub fn enter(&mut self, account: u8, machine: Id, system: &'static str, by_code: bool) {
        self.ended.remove(&machine);
        self.home.insert(machine, account);
        let account = self.accounts.entry(account).or_default();
        if let Some(there) = account.machines.get_mut(&machine) {
            there.is_out = false;
            return;
        }
        account.drawn += 1;
        let new = Machine {
            number: account.drawn,
            since: unix_now(),
            system,
            by_code,
            is_out: false,
            is_forgotten: false,
        };
        account.machines.insert(machine, new);
    }

    pub fn end(&mut self, machine: Id) {
        let gone = self.home.get(&machine).copied();
        if let Some(account) = gone.and_then(|it| self.accounts.remove(&it)) {
            for machine in account.machines.into_keys() {
                self.home.remove(&machine);
                self.ended.insert(machine);
            }
        }
    }

    pub fn has_any_bridge(&self, machine: Id) -> bool {
        let account = self.home.get(&machine).and_then(|it| self.accounts.get(it));
        account.is_some_and(|it| it.others(machine).next().is_some())
    }

    pub fn go(&mut self, ticket: &str, fails: Option<&str>) -> Option<String> {
        let login = self.tickets.remove(ticket)?;
        let port = login.port;
        let query = if let Some(why) = fails {
            format!("failed={why}")
        } else {
            let pass = drawn()?;
            self.passes.insert(pass.clone(), login);
            format!("pass={pass}")
        };
        Some(format!("http://127.0.0.1:{port}/entered?{query}"))
    }

    pub fn answer(&mut self, name: &str, from: Id, action: &str, body: &[u8]) -> Said {
        match action {
            "login" => self.login(name, from, read(body)?),
            "login-finish" => {
                let Finish {
                    pass,
                    secret,
                    system,
                } = read(body)?;
                self.proved(from, &pass, &secret)?;
                self.entered(from, system_word(system), false)
            }
            "login-give-up" => {
                let Nothing {} = read(body)?;
                self.tickets.retain(|_, it| it.from != from);
                self.passes.retain(|_, it| it.from != from);
                self.codes.remove(&from);
                Ok(json!({}))
            }
            "code" => {
                let AskCode { provider } = read(body)?;
                self.codes.insert(from);
                let page = match provider {
                    Provider::GitHub => "https://github.com/login/device",
                    Provider::Google => "https://www.google.com/device",
                };
                Ok(json!({"code": "AB-CD", "page": page, "life": 900, "wait": 5}))
            }
            "code-ask" => {
                let Me { system } = read(body)?;
                self.code_of(from)?;
                self.entered(from, system_word(system), true)
            }
            "code-delete" => {
                let Nothing {} = read(body)?;
                self.code_of(from)?;
                self.delete(from)
            }
            "delete" => {
                let Proof { pass, secret } = read(body)?;
                self.proved(from, &pass, &secret)?;
                self.delete(from)
            }
            _ => self.account_of(from)?.answer(from, action, body),
        }
    }

    fn login(&mut self, name: &str, from: Id, asked: AskLogin) -> Said {
        id(&asked.secret_hash)?;
        if asked.port < 1024 {
            return Err("badPort");
        }
        let ticket = drawn().ok_or("noRandom")?;
        let page = format!("{name}/go/{ticket}");
        let login = Login {
            from,
            secret_hash: asked.secret_hash,
            port: asked.port,
        };
        self.tickets.insert(ticket, login);
        Ok(json!({ "page": page }))
    }

    fn proved(&mut self, from: Id, pass: &str, secret: &str) -> Result<(), &'static str> {
        let (_, secret) = (id(pass)?, id(secret)?);
        let is_theirs = |it: &Login| it.from == from && it.secret_hash == hash(&secret);
        if !self.passes.get(pass).is_some_and(is_theirs) {
            return Err("unknownLogin");
        }
        self.passes.remove(pass);
        Ok(())
    }

    fn code_of(&mut self, from: Id) -> Result<(), &'static str> {
        self.codes.remove(&from).then_some(()).ok_or("unknownLogin")
    }

    fn entered(&mut self, from: Id, system: &'static str, by_code: bool) -> Said {
        let home = self.home.get(&from);
        if home.is_some_and(|it| *it != PERSON) && self.account_of(from).is_ok() {
            return Err("inAnotherAccount");
        }
        self.enter(PERSON, from, system, by_code);
        let profile = json!({"name": self.person.name, "photo": self.person.photo});
        Ok(json!({"state": "entered", "profile": profile, "account": hash(&[PERSON])}))
    }

    fn delete(&mut self, from: Id) -> Said {
        let account = self.account_of(from)?;
        if account.home != PERSON {
            return Err("anotherAccount");
        }
        let account = account.account;
        if account.was_always_alone() {
            self.end(from);
            return Ok(json!({"state": "deleted"}));
        }
        let number = account.machines.get(&from).map_or(0, |it| it.number);
        let deletion = account.deletion.get_or_insert((unix_now() + WEEK, number));
        Ok(json!({"state": "deletedLater", "at": deletion.0}))
    }

    fn account_of(&mut self, from: Id) -> Result<Inside<'_>, &'static str> {
        let no = if self.ended.contains(&from) {
            "accountEnded"
        } else {
            "notInAnAccount"
        };
        let home = *self.home.get(&from).ok_or(no)?;
        let account = self.accounts.get_mut(&home).ok_or(no)?;
        if account.machines.get(&from).ok_or(no)?.is_out {
            return Err("leftTheAccount");
        }
        Ok(Inside {
            home,
            account,
            ended: &mut self.ended,
            homes: &mut self.home,
        })
    }
}

struct Inside<'a> {
    home: u8,
    account: &'a mut Account,
    ended: &'a mut BTreeSet<Id>,
    homes: &'a mut BTreeMap<Id, u8>,
}

impl Inside<'_> {
    fn answer(self, from: Id, action: &str, body: &[u8]) -> Said {
        let account = self.account;
        match action {
            "account" => {
                let Nothing {} = read(body)?;
                return Ok(account.seen_by(from, self.home));
            }
            "leave" => {
                let Nothing {} = read(body)?;
                if let Some(it) = account.machines.get_mut(&from) {
                    it.is_out = true;
                }
                account.room.leave(from);
            }
            "delete-cancel" => {
                let Nothing {} = read(body)?;
                if !account.is_first(from) {
                    return Err("mayNotCancel");
                }
                account.deletion = None;
            }
            "say-bridge" => {
                let bridged: Bridged = read(body)?;
                account.say(from, id(&bridged.machine)?, bridged.other_controls)?;
            }
            "undo-bridge" => account.undo(from, other(body)?),
            "forget" => account.forget(from, other(body)?)?,
            "was-not-me" => {
                let Numbered { number } = read(body)?;
                let gone = account.was_not_me(from, number)?;
                self.homes.remove(&gone);
                self.ended.insert(gone);
            }
            "notice" => {
                let Notice { machine, notice } = read(body)?;
                let gone = id(&machine)?;
                fits(&notice, LONGEST_NOTICE)?;
                if !account.has_forgotten(from, gone) {
                    return Err("notInAnAccount");
                }
                let before = account.notices.get(&(from, gone));
                if before.is_none_or(|it| it.0 != notice) {
                    account.notices.insert((from, gone), (notice, false));
                }
            }
            "notices" => {
                let Nothing {} = read(body)?;
                let ours = account.notices.iter().filter(|((_, to), _)| *to == from);
                let ours = ours.map(|((by, _), (notice, _))| {
                    json!({"machine": HEXLOWER.encode(by), "notice": notice})
                });
                return Ok(json!({ "notices": ours.collect::<Vec<_>>() }));
            }
            "notices-read" => {
                let Notice { machine, notice } = read(body)?;
                if let Some(it) = account.notices.get_mut(&(id(&machine)?, from)) {
                    it.1 |= it.0 == notice;
                }
            }
            "address-key" => {
                let Key { key } = read(body)?;
                fits(&key, LONGEST_KEY)?;
                if account.is_forgotten(from) {
                    return Err("notInAnAccount");
                }
                account.keys.insert(from, key);
            }
            "address-put" => {
                let Letter { machine, letter } = read(body)?;
                let to = id(&machine)?;
                fits(&letter, LONGEST_LETTER)?;
                if !account.has_bridge(from, to) {
                    return Err("noBridge");
                }
                account.letters.insert((from, to), letter);
            }
            "addresses" => {
                let Nothing {} = read(body)?;
                return Ok(account.addresses(from, self.home));
            }
            "join" => {
                let Join { role } = read(body)?;
                let machine = account.machines.get(&from);
                let machine = machine.filter(|it| !it.is_forgotten);
                let machine = machine.ok_or("notInAnAccount")?;
                if role == Role::Controls && machine.by_code {
                    return Err("onlyReceives");
                }
                let short = |it: Id| account.machines.get(&it).map(Machine::short);
                return account.room.open(from, role, short);
            }
            "join-next" => {
                let Next { seen } = read(body)?;
                let short = |it: Id| account.machines.get(&it).map(Machine::short);
                return account.room.next(from, seen, short);
            }
            "join-send" => {
                let Send { turn, message } = read(body)?;
                account.room.send(from, turn, fits(&message, 4096)?)?;
            }
            "join-give-up" => {
                let Nothing {} = read(body)?;
                account.room.leave(from);
            }
            _ => return Err("unknownAction"),
        }
        Ok(json!({}))
    }
}

fn other(body: &[u8]) -> Result<Id, &'static str> {
    let Other { machine } = read(body)?;
    id(&machine)
}

impl Machine {
    const fn short(&self) -> Short {
        Short {
            number: self.number,
            since: self.since,
            system: self.system,
            by_code: self.by_code,
        }
    }
}

impl Account {
    fn is_forgotten(&self, machine: Id) -> bool {
        self.machines
            .get(&machine)
            .is_some_and(|it| it.is_forgotten)
    }

    fn has_forgotten(&self, one: Id, other: Id) -> bool {
        self.forgot.contains(&(one, other)) || self.forgot.contains(&(other, one))
    }

    fn has_bridge(&self, one: Id, other: Id) -> bool {
        let is_in = |it| {
            let machine = self.machines.get(&it);
            machine.is_some_and(|it| !it.is_out && !it.is_forgotten)
        };
        let has_said = self.said.contains(&(one, other)) && self.said.contains(&(other, one));
        has_said && is_in(one) && is_in(other)
    }

    fn others(&self, machine: Id) -> impl Iterator<Item = Id> {
        let others = self.machines.keys().copied();
        others.filter(move |it| self.has_bridge(machine, *it))
    }

    fn was_always_alone(&self) -> bool {
        self.drawn == 1 && self.machines.len() == 1
    }

    fn number(&self, machine: Id) -> Option<u64> {
        self.machines.get(&machine).map(|it| it.number)
    }

    fn without_power(&self) -> BTreeSet<Id> {
        let mut without = BTreeSet::new();
        let mut oldest_first: Vec<_> = self.machines.iter().collect();
        oldest_first.sort_by_key(|(_, it)| it.number);
        for (&machine, about) in oldest_first {
            let is_told = self.met.iter().any(|&(one, other)| {
                let is_ours = one == machine || other == machine;
                let other = if one == machine { other } else { one };
                let only_receives = self.only_receives.contains(&(machine, other))
                    && self.number(other) < Some(about.number)
                    && !without.contains(&other);
                is_ours && (self.by_code.contains(&(machine, other)) || only_receives)
            });
            if is_told {
                without.insert(machine);
            }
        }
        without
    }

    fn carries(&self, one: Id, other: Id) -> bool {
        let is_marked = |it| self.only_receives.contains(it) || self.by_code.contains(it);
        self.met.contains(&pair(one, other)) && ![(one, other), (other, one)].iter().any(is_marked)
    }

    fn group(&self, machine: Id) -> BTreeSet<Id> {
        let mut group = BTreeSet::from([machine]);
        let without = self.without_power();
        let stands = |it: Id| !self.is_forgotten(it) && !without.contains(&it);
        if !stands(machine) {
            return group;
        }
        let mut to_see = vec![machine];
        while let Some(one) = to_see.pop() {
            for &other in self.machines.keys() {
                if self.carries(one, other) && stands(other) && group.insert(other) {
                    to_see.push(other);
                }
            }
        }
        group
    }

    fn linked_to(&self, machine: Id) -> BTreeSet<Id> {
        let group = self.group(machine);
        let others = self.machines.keys().filter(|it| !self.is_forgotten(**it));
        let near = others.filter(|it| group.iter().any(|one| self.met.contains(&pair(*one, **it))));
        group.iter().chain(near).copied().collect()
    }

    fn age(&self, group: &BTreeSet<Id>) -> Option<u64> {
        let machines = group.iter().filter_map(|it| self.machines.get(it));
        machines.map(|it| it.number).min()
    }

    fn is_first(&self, machine: Id) -> bool {
        let without = self.without_power();
        let has_power = |it: Id| !self.is_forgotten(it) && !without.contains(&it);
        let all: BTreeSet<Id> = self
            .machines
            .keys()
            .copied()
            .filter(|it| has_power(*it))
            .collect();
        has_power(machine) && self.age(&self.group(machine)) == self.age(&all)
    }

    fn say(&mut self, by: Id, with: Id, other_controls: bool) -> Result<(), &'static str> {
        if by == with {
            return Err("sameGroup");
        }
        if !self.machines.contains_key(&with) {
            return Err("notThere");
        }
        let is_cut = self.has_forgotten(by, with);
        if self.is_forgotten(by) || self.is_forgotten(with) || is_cut {
            return Err("forgotten");
        }
        if !self.met.contains(&pair(by, with)) {
            for (one, other) in [(by, with), (with, by)] {
                if self.machines.get(&one).is_some_and(|it| it.by_code) {
                    self.by_code.insert((one, other));
                }
            }
            if other_controls {
                self.only_receives.remove(&(with, by));
            } else {
                self.only_receives.insert((with, by));
            }
        }
        self.said.insert((by, with));
        if self.said.contains(&(with, by)) {
            self.met.insert(pair(by, with));
        }
        Ok(())
    }

    fn undo(&mut self, by: Id, with: Id) {
        self.said.remove(&(by, with));
        self.said.remove(&(with, by));
        self.drop_the_cut();
    }

    fn forget(&mut self, by: Id, gone: Id) -> Result<(), &'static str> {
        if !self.machines.contains_key(&gone) {
            return Err("notThere");
        }
        if !self.met.contains(&pair(by, gone)) {
            return Err("neverHadABridge");
        }
        if self.is_forgotten(by) && !self.forgot.contains(&(gone, by)) {
            return Err("forgotten");
        }
        let has_power = !self.without_power().contains(&by);
        self.forgot.insert((by, gone));
        if let Some(it) = self.machines.get_mut(&gone).filter(|_| has_power) {
            it.is_forgotten = true;
        }
        self.undo(by, gone);
        self.room.leave(gone);
        Ok(())
    }

    fn drop_the_cut(&mut self) {
        let mut letters = std::mem::take(&mut self.letters);
        letters.retain(|(from, to), _| self.has_bridge(*from, *to));
        self.letters = letters;
    }

    fn was_not_me(&mut self, by: Id, number: u64) -> Result<Id, &'static str> {
        let mut machines = self.machines.iter();
        let gone = machines.find(|(_, it)| it.number == number);
        let gone = *gone.ok_or("notThere")?.0;
        if self.is_forgotten(by) || self.without_power().contains(&by) {
            return Err("noPower");
        }
        if self.is_forgotten(gone) {
            return Err("forgotten");
        }
        let ours = self.group(by);
        if self.linked_to(by).contains(&gone) {
            return Err("sameGroup");
        }
        if self.age(&self.group(gone)) <= self.age(&ours) {
            return Err("notNewer");
        }
        self.machines.remove(&gone);
        let stays = |(a, b): &(Id, Id)| *a != gone && *b != gone;
        self.said.retain(stays);
        self.met.retain(stays);
        self.only_receives.retain(stays);
        self.by_code.retain(stays);
        self.forgot.retain(stays);
        self.letters.retain(|it, _| stays(it));
        self.notices.retain(|it, _| stays(it));
        self.keys.remove(&gone);
        self.room.leave(gone);
        Ok(gone)
    }

    fn is_linked(&self, one: Id, other: Id) -> bool {
        let has_said = self.said.contains(&(one, other)) && self.said.contains(&(other, one));
        has_said && !self.is_forgotten(one) && !self.is_forgotten(other)
    }

    fn only_receives_from_one(&self, machine: Id) -> bool {
        let mut says = self.only_receives.iter();
        says.any(|&(it, by)| it == machine && self.is_linked(it, by))
    }

    fn links_seen_by(&self, from: Id) -> BTreeSet<[u64; 2]> {
        let number = |it: Id| self.machines.get(&it).map_or(0, |it| it.number);
        let without = self.without_power();
        let is_by_code = self.machines.get(&from).is_none_or(|it| it.by_code);
        let hides = |it: Id| without.contains(&it) || self.only_receives_from_one(it);
        let shows_others = !is_by_code && !hides(from);
        let (mut group, mut to_see) = (BTreeSet::from([from]), vec![from]);
        let mut links = BTreeSet::new();
        while let Some(one) = to_see.pop() {
            let others = self.machines.keys().copied();
            for other in others.filter(|it| self.is_linked(one, *it)) {
                let (one, two) = (number(one), number(other));
                links.insert([one.min(two), one.max(two)]);
                if shows_others && !hides(other) && group.insert(other) {
                    to_see.push(other);
                }
            }
        }
        links
    }

    fn seen_by(&self, from: Id, home: u8) -> Value {
        let is_seen =
            |it: Id| it == from || !self.is_forgotten(from) || self.forgot.contains(&(it, from));
        let linked = self.linked_to(from);
        let mut machines: Vec<_> = self.machines.iter().filter(|it| is_seen(*it.0)).collect();
        machines.sort_by_key(|(_, it)| it.number);
        let shown = machines.iter().map(|(id, it)| {
            let (id, is_you) = (**id, **id == from);
            let has_met = is_you || self.met.contains(&pair(from, id));
            json!({
                "number": it.number,
                "since": it.since,
                "saysItIs": it.system,
                "machine": has_met.then(|| HEXLOWER.encode(&id)),
                "isYou": is_you,
                "isLinkedToYou": linked.contains(&id),
                "isLoose": false,
                "isForgotten": it.is_forgotten,
                "enteredByCode": it.by_code,
            })
        });
        let waiting = self.notices.iter().filter(|(_, it)| !it.1);
        let waiting: BTreeSet<Id> = waiting.map(|((_, to), _)| *to).collect();
        let waiting = waiting.into_iter().filter(|it| is_seen(*it));
        let waiting = waiting.filter_map(|it| self.machines.get(&it));
        let deletion = self.deletion;
        json!({
            "account": hash(&[home]),
            "hasNoOwner": false,
            "deletesNow": self.was_always_alone(),
            "mayCancel": self.is_first(from),
            "deletion": deletion.map(|(at, by)| json!({"at": at, "askedBy": by})),
            "notDelivered": waiting.map(|it| it.number).collect::<Vec<_>>(),
            "links": self.links_seen_by(from),
            "machines": shown.collect::<Vec<_>>(),
        })
    }

    fn addresses(&self, from: Id, home: u8) -> Value {
        let with = self.others(from).map(|it| {
            json!({
                "machine": HEXLOWER.encode(&it),
                "key": self.keys.get(&it),
                "letter": self.letters.get(&(it, from)),
                "hasYours": self.letters.contains_key(&(from, it)),
            })
        });
        let mut notices = self.notices.iter();
        json!({
            "account": hash(&[home]),
            "hasYourKey": self.keys.contains_key(&from),
            "hasNotices": notices.any(|((_, to), it)| *to == from && !it.1),
            "with": with.collect::<Vec<_>>(),
        })
    }
}
