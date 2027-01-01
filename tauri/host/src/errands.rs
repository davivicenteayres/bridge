use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::about_you::{AboutYou, NotKept};
use crate::account::{self, Here};
use crate::client::Short;
use crate::code::guarded::{Change, Guarded};
use crate::code::repo::Sha;
use crate::crossing::bundle::Total;
use crate::crossing::ledger::{Crossing, CrossingId, Landing, LeftOut, Phase};
use crate::hands::{
    Answers, Arrival, Because, Cancelled, CodeThere, CoreHands, Errand, Far, Followed, KeptHere,
    Looking, Lost, May, Moved, Opening, Orders, Outcome, Saying, Stuck, Which, Why, WithCode,
};
use crate::joins::{Asked, of_list};
use crate::link::{Link, TO_READ_IT_ALL, ToBridge, Wish};
use crate::login::Provider;
use crate::order::Action;
use crate::peers::MachineId;
use crate::photo::Photo;
use crate::roster::RosterError;
use crate::signing::NoYes;

const MOST_TO_SHOW: usize = 200 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Wanted {
    SendAway {
        to: MachineId,
        agent: String,
        landing: Landing,
        #[serde(default)]
        code: Option<Sha>,
    },
    BringHere {
        from: MachineId,
        agent: String,
        landing: Landing,
        #[serde(default)]
        code: Option<Sha>,
    },
    Code {
        on: Option<MachineId>,
        agent: String,
    },
    TurnOnHere {
        crossing: CrossingId,
        may: May,
    },
    Choose {
        crossing: CrossingId,
        stays: Stays,
    },
    CancelComing {
        crossing: CrossingId,
    },
    Crossings,
    SawKeptAside {
        crossing: CrossingId,
        #[serde(default)]
        is_talk: bool,
    },
    SetUnreadableAside,
    Agents {
        on: MachineId,
    },
    Stop {
        on: MachineId,
        agent: Which,
    },
    Open {
        on: MachineId,
        opening: Opening,
    },
    Say {
        on: MachineId,
        saying: Saying,
    },
    Login {
        with: Provider,
    },
    Logout,
    Account,
    WasNotMe {
        number: u64,
    },
    DeleteAccount {
        with: Provider,
    },
    CancelDeletion,
    Join,
    Forget {
        machine: MachineId,
    },
    StartAgain,
    SwitchAccount,
    RenameMe {
        name: String,
    },
    ChoosePhoto {
        pixels: Photo,
    },
    UseAccountPhoto,
    RemovePhoto,
    NameComputer {
        machine: MachineId,
        name: String,
    },
    Vouch {
        request: u64,
        typed: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stays {
    Here,
    There,
}

impl Wanted {
    pub const fn goes_far(&self) -> bool {
        matches!(
            self,
            Self::SendAway { .. }
                | Self::BringHere { .. }
                | Self::Agents { .. }
                | Self::Stop { .. }
                | Self::Open { .. }
                | Self::Say { .. }
                | Self::Code { on: Some(_), .. }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum News {
    Goes {
        at: u64,
        total: Total,
    },
    OpensWithout(LeftOut),
    IsBig {
        bytes: u64,
        #[serde(rename = "slowUntil")]
        slow_until: Option<u64>,
    },
    OrdersClaude {
        changes: Vec<Change>,
        seconds_left: u64,
    },
    OpenPage {
        url: String,
    },
    WaitsForOther,
    Met {
        number: String,
        seconds_left: u64,
        with: Short,
    },
    WaitsForTheirYes,
    WaitsForAVouch {
        seconds_left: u64,
        by: Vec<MachineId>,
    },
    Ended(Ended),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Ended {
    Moved(Moved),
    Here(Followed),
    Crossings {
        known: Vec<Crossing>,
        unreadable: usize,
        stuck: Vec<Stuck>,
        kept: Vec<KeptHere>,
    },
    SetAside(usize),
    NoRoad,
    Refused(Why),
    Done(Outcome),
    Code(CodeThere),
    NotSent,
    NotConfirmed,
    BoxFailed,
    Cancelled,
    Unsure,
    Forgotten,
    JoinAgain,
    Forgot,
    NotForgot,
    StartAgain,
    SwitchedAccount {
        has_left: bool,
    },
    #[serde(untagged)]
    OfAccount(account::Done),
}

pub type IsFree = Box<dyn Fn(&BTreeSet<MachineId>) -> Option<Vec<CrossingId>> + Send>;

pub trait Roads: Send + Sync + 'static {
    type Road: Far + Orders + Send;
    fn to(&self, machine: MachineId, errand: Option<u64>) -> Option<Self::Road>;
    fn forget(
        &self,
        machine: MachineId,
        errand: u64,
        is_cancelled: Cancelled<'_>,
    ) -> impl Future<Output = Result<bool, NoYes>> + Send;
    fn name(
        &self,
        machine: MachineId,
        name: String,
    ) -> impl Future<Output = Result<(), account::Why>> + Send;
    fn start_again(&self, is_free: IsFree) -> impl Future<Output = Result<(), RosterError>> + Send;
}

pub async fn serve(
    link: Arc<Link>,
    hands: CoreHands,
    roads: Arc<impl Roads>,
    people: Option<Arc<Here>>,
    mut wishes: mpsc::Receiver<Wish>,
) {
    while let Some(wish) = wishes.recv().await {
        let (link, hands, roads) = (Arc::clone(&link), hands.clone(), Arc::clone(&roads));
        let people = people.clone();
        tokio::spawn(async move {
            let ended = done(&link, &hands, &*roads, people.as_deref(), &wish).await;
            let is_over = matches!(ended, Ended::StartAgain | Ended::SwitchedAccount { .. });
            link.ended(wish.errand, ended);
            if matches!(wish.what, Wanted::Crossings) {
                asks_the_others(&link, &hands, &*roads).await;
            }
            if is_over {
                link.closes();
            }
        });
    }
}

async fn asks_the_others(link: &Link, hands: &CoreHands, roads: &impl Roads) {
    for there in hands.waits_on() {
        let road = roads.to(there, None).filter(|_| hands.may_ask(there));
        let Some(road) = road else { continue };
        let asked = tokio::time::timeout(ASKS_FOR, hands.asks_how_it_stands(&road));
        for (crossing, how) in asked.await.unwrap_or_default() {
            link.settled(crossing, how);
        }
    }
}

pub async fn settle(link: &Link, hands: &CoreHands, road: &impl Far) {
    for (crossing, how) in hands.settle(road).await {
        link.settled(crossing, how);
    }
}

async fn done(
    link: &Link,
    hands: &CoreHands,
    roads: &impl Roads,
    people: Option<&Here>,
    wish: &Wish,
) -> Ended {
    let news = |what| {
        link.say(&ToBridge::News {
            errand: wish.errand,
            what,
        });
    };
    let accepts = |shown: Guarded| -> Answers<'_> {
        let Some(changes) = in_a_line(shown.changes) else {
            return Box::pin(std::future::ready(false));
        };
        news(News::OrdersClaude {
            changes,
            seconds_left: TO_READ_IT_ALL.as_secs(),
        });
        Box::pin(wish.is_accepted())
    };
    let errand = Errand {
        told: &|at, total| news(News::Goes { at, total }),
        is_cancelled: &|| wish.is_given_up(),
        opens_without: &|left_out| news(News::OpensWithout(left_out)),
        big: crate::hands::BIG,
        goes_big: &|bytes| {
            Box::pin(async move {
                let slow_until = match people {
                    Some(people) => people.account.slow_until().await,
                    None => None,
                };
                news(News::IsBig { bytes, slow_until });
                wish.is_told_to_go_on().await
            })
        },
        code: match &wish.what {
            Wanted::SendAway { code, .. } | Wanted::BringHere { code, .. } => {
                code.as_ref().map(|seen| WithCode {
                    seen,
                    accepts: &accepts,
                })
            }
            _ => None,
        },
    };
    match wish.what.clone() {
        Wanted::SendAway {
            to, agent, landing, ..
        } => match roads.to(to, Some(wish.errand)) {
            Some(road) => Ended::Moved(hands.send_away(&road, &agent, landing, errand).await),
            None => Ended::NoRoad,
        },
        Wanted::BringHere {
            from,
            agent,
            landing,
            ..
        } => match roads.to(from, Some(wish.errand)) {
            Some(road) => Ended::Moved(hands.bring_here(&road, &agent, landing, errand).await),
            None => Ended::NoRoad,
        },
        Wanted::Code { on: None, agent } => match hands.code_there(&agent).await {
            Ok(there) => Ended::Code(there),
            Err(why) => Ended::Refused(why),
        },
        Wanted::Code {
            on: Some(on),
            agent,
        } => match told(roads, wish, on, Action::Code, &Looking::There { agent }).await {
            Ended::Done(Outcome::Code(there)) => Ended::Code(*there),
            Ended::Done(Outcome::NotDone(why)) => Ended::Refused(why),
            ended => ended,
        },
        Wanted::TurnOnHere { crossing, may } => {
            turns_on(hands, roads, wish.errand, &crossing, may).await
        }
        Wanted::CancelComing { crossing } => here(hands.cancel_coming(&crossing).await),
        Wanted::Choose { crossing, stays } => chooses(hands, roads, wish, &crossing, stays).await,
        Wanted::Crossings => crossings(hands).await,
        Wanted::SawKeptAside { crossing, is_talk } => {
            match hands.saw_kept_aside(&crossing, is_talk).await {
                Ok(()) => crossings(hands).await,
                Err(why) => Ended::Refused(why),
            }
        }
        Wanted::Agents { on } => order(roads, wish, on, Action::Agents, "").await,
        Wanted::Stop { on, agent } => told(roads, wish, on, Action::Stop, &agent).await,
        Wanted::Open { on, opening } => told(roads, wish, on, Action::Open, &opening).await,
        Wanted::Say { on, saying } => told(roads, wish, on, Action::Message, &saying).await,
        Wanted::SetUnreadableAside => match hands.set_unreadable_aside().await {
            Ok(aside) => Ended::SetAside(aside),
            Err(why) => Ended::Refused(why),
        },
        Wanted::Forget { machine } => {
            let is_cancelled = || wish.is_given_up();
            match roads.forget(machine, wish.errand, &is_cancelled).await {
                Ok(true) => Ended::Forgot,
                Ok(false) => Ended::NotForgot,
                Err(_) if wish.is_given_up() => Ended::Cancelled,
                Err(NoYes::SaidNo) => Ended::NotConfirmed,
                Err(NoYes::Failed) => Ended::BoxFailed,
            }
        }
        Wanted::NameComputer { machine, name } => {
            let named = roads.name(machine, name).await;
            let done = |()| account::Done::ComputerNamed;
            Ended::OfAccount(named.map_or_else(account::Done::NotDone, done))
        }
        Wanted::StartAgain => {
            let hands = hands.clone();
            let is_free = Box::new(move |listed: &_| hands.may_start_over(None, listed));
            match roads.start_again(is_free).await {
                Ok(()) => {
                    if let Some(about) = people.and_then(|it| it.about.as_ref()) {
                        about.is_over();
                    }
                    Ended::StartAgain
                }
                Err(why) => Ended::OfAccount(account::Done::NotDone(of_list(why))),
            }
        }
        Wanted::SwitchAccount => {
            let switched = match people {
                Some(people) => people.switch_account(None).await,
                None => Err(account::Why::NoServer),
            };
            match switched {
                Ok(has_left) => Ended::SwitchedAccount { has_left },
                Err(why) => Ended::OfAccount(account::Done::NotDone(why)),
            }
        }
        what @ (Wanted::Login { .. }
        | Wanted::Logout
        | Wanted::Account
        | Wanted::WasNotMe { .. }
        | Wanted::DeleteAccount { .. }
        | Wanted::CancelDeletion
        | Wanted::Join
        | Wanted::Vouch { .. }
        | Wanted::RenameMe { .. }
        | Wanted::ChoosePhoto { .. }
        | Wanted::UseAccountPhoto
        | Wanted::RemovePhoto) => Ended::OfAccount(of_account(people, what, wish, news).await),
    }
}

async fn crossings(hands: &CoreHands) -> Ended {
    match hands.crossings() {
        Ok((known, unreadable)) => Ended::Crossings {
            known,
            unreadable,
            stuck: hands.stuck().await.unwrap_or_default(),
            kept: hands.kept_aside().unwrap_or_default(),
        },
        Err(why) => Ended::Refused(why),
    }
}

fn in_a_line(mut changes: Vec<Change>) -> Option<Vec<Change>> {
    for most in [usize::MAX, 16 * 1024, 4 * 1024, 1024, 256, 0] {
        for change in &mut changes {
            change.cut(most);
        }
        if serde_json::to_string(&changes).ok()?.len() <= MOST_TO_SHOW {
            return Some(changes);
        }
    }
    None
}

async fn of_account(
    people: Option<&Here>,
    what: Wanted,
    wish: &Wish,
    news: impl Fn(News),
) -> account::Done {
    let Some(people) = people else {
        return account::Done::NotDone(account::Why::NoServer);
    };
    let Here {
        account: people,
        joins,
        entered,
        about,
        vouches,
        ..
    } = people;
    let is_given_up = || wish.is_given_up();
    let opens = |url| news(News::OpenPage { url });
    match what {
        Wanted::Join => {
            let asked = Asked {
                errand: wish.errand,
                typed: wish.typed(),
                news,
            };
            joins.join(asked, is_given_up).await
        }
        Wanted::Vouch { request, typed } => match vouches {
            Some(vouches) => vouches.give(request, typed.as_deref(), wish.errand).await,
            None => account::Done::NotDone(account::Why::NotThere),
        },
        Wanted::Login { with } => {
            let done = people.enter(with, opens, is_given_up).await;
            if matches!(done, account::Done::Entered { .. }) {
                entered.notify_one();
            }
            done
        }
        Wanted::DeleteAccount { with } => people.delete(with, opens, is_given_up).await,
        Wanted::RenameMe { name } => you(about.as_deref(), |it| it.rename(&name)),
        Wanted::ChoosePhoto { pixels } => you(about.as_deref(), |it| it.choose_photo(Some(pixels))),
        Wanted::UseAccountPhoto => you(about.as_deref(), AboutYou::use_account_photo),
        Wanted::RemovePhoto => you(about.as_deref(), |it| it.choose_photo(None)),
        Wanted::Logout => people.leave().await,
        Wanted::WasNotMe { number } => people.was_not_me(number).await,
        Wanted::CancelDeletion => people.cancel_the_deletion().await,
        _ => people.see().await,
    }
}

fn you(
    about: Option<&AboutYou>,
    changes: impl FnOnce(&AboutYou) -> Result<(), NotKept>,
) -> account::Done {
    use account::{Done, Why};
    let Some(about) = about else {
        return Done::NotDone(Why::OnlyReceives);
    };
    match changes(about) {
        Ok(()) => Done::YouChanged,
        Err(NotKept::NoAccountPhoto) => Done::NotDone(Why::NotThere),
        Err(NotKept::NoName | NotKept::Disk) => Done::NotDone(Why::Failed),
    }
}

async fn told(
    roads: &impl Roads,
    wish: &Wish,
    on: MachineId,
    action: Action,
    data: &(impl Serialize + Sync),
) -> Ended {
    match serde_json::to_string(data) {
        Ok(data) => order(roads, wish, on, action, &data).await,
        Err(_) => Ended::NotSent,
    }
}

async fn order(
    roads: &impl Roads,
    wish: &Wish,
    on: MachineId,
    action: Action,
    data: &str,
) -> Ended {
    let Some(road) = roads.to(on, Some(wish.errand)) else {
        return Ended::NoRoad;
    };
    if wish.is_given_up() {
        return Ended::Cancelled;
    }
    let answer = road.order(action, data, &|| wish.is_given_up()).await;
    ordered(wish, answer)
}

fn ordered(wish: &Wish, answer: Result<Outcome, Lost>) -> Ended {
    match answer {
        Ok(outcome) => Ended::Done(outcome),
        Err(Lost::Line) => Ended::Unsure,
        Err(Lost::Forgotten) => Ended::Forgotten,
        Err(Lost::JoinAgain) => Ended::JoinAgain,
        Err(_) if wish.is_given_up() => Ended::Cancelled,
        Err(Lost::NeverSent) => Ended::NotSent,
        Err(Lost::NotConfirmed) => Ended::NotConfirmed,
        Err(Lost::BoxFailed) => Ended::BoxFailed,
    }
}

async fn chooses(
    hands: &CoreHands,
    roads: &impl Roads,
    wish: &Wish,
    crossing: &CrossingId,
    stays: Stays,
) -> Ended {
    let Some(known) = hands.crossing(crossing) else {
        return Ended::Refused(Why::CrossingClosed);
    };
    let Some(road) = roads.to(known.with, Some(wish.errand)) else {
        return Ended::NoRoad;
    };
    match hands.settle_one(&road, crossing, ASKS_FOR).await {
        Ok(Moved::Unsettled(Because::TwoAwake)) => {}
        Ok(said) => return closed_as(said).unwrap_or(Ended::Moved(said)),
        Err(why) => return Ended::Refused(why),
    }
    let claim = match hands.claims(&road, crossing, stays == Stays::There).await {
        Ok(claim) => claim,
        Err(why) => return Ended::Moved(Moved::Unsettled(why)),
    };
    let stopped = match stays {
        Stays::There => hands
            .stops_here(&claim)
            .await
            .map_err(|why| Box::new(Ended::Refused(why))),
        Stays::Here => stops_there(hands, &road, wish, crossing, known.agent).await,
    };
    if let Err(ended) = stopped {
        return *ended;
    }
    match hands.settle_after_choosing(&road, &claim, ASKS_FOR).await {
        Ok(said) => closed_as(said).unwrap_or(Ended::Moved(said)),
        Err(why) => Ended::Refused(why),
    }
}

async fn stops_there(
    hands: &CoreHands,
    road: &impl Orders,
    wish: &Wish,
    crossing: &CrossingId,
    agent: String,
) -> Result<(), Box<Ended>> {
    let data = serde_json::to_string(&Which { agent }).map_err(|_| Box::new(Ended::NotSent))?;
    let has_stopped_here = AtomicBool::new(false);
    let is_cancelled = || wish.is_given_up() || has_stopped_here.load(Ordering::Acquire);
    let watches = async {
        while hands.stands_awake_here(crossing).await {
            tokio::time::sleep(LOOKS_HERE_EVERY).await;
        }
        has_stopped_here.store(true, Ordering::Release);
        std::future::pending::<()>().await;
    };
    let answer = tokio::select! {
        answer = road.order(Action::Stop, &data, &is_cancelled) => answer,
        () = watches => Err(Lost::NeverSent),
    };
    match ordered(wish, answer) {
        Ended::Done(Outcome::Stopped(_) | Outcome::NotDone(Why::NotRunning)) => Ok(()),
        ended => Err(Box::new(ended)),
    }
}

async fn takes_back(
    hands: &CoreHands,
    roads: &impl Roads,
    errand: u64,
    known: &Crossing,
    may: May,
) -> Ended {
    let said = match roads.to(known.with, Some(errand)) {
        Some(road) => hands.takes_back(&road, &known.id, ASKS_FOR).await,
        None => Err(Because::LineLost),
    };
    match said {
        Ok(followed) => Ended::Here(followed),
        Err(Because::LineLost) if may == May::TurnOnAnyway => {
            here(hands.turn_on_here(&known.id, may).await)
        }
        Err(Because::LineLost) => {
            hands.has_no_answer(&known.id);
            Ended::Moved(Moved::Unsettled(Because::LineLost))
        }
        Err(Because::Refused(why)) => Ended::Refused(why),
        Err(why) => Ended::Moved(Moved::Unsettled(why)),
    }
}

async fn turns_on(
    hands: &CoreHands,
    roads: &impl Roads,
    errand: u64,
    crossing: &CrossingId,
    may: May,
) -> Ended {
    if let Some(known) = hands.crossing(crossing)
        && hands.is_one_of_two(&known)
        && known.phase != Phase::Sent
    {
        return takes_back(hands, roads, errand, &known, may).await;
    }
    let said = if may == May::TurnOnAnyway {
        match told_first(hands, roads, errand, crossing).await {
            Some(Err(why)) => return Ended::Refused(why),
            Some(Ok(said)) => Some(said),
            None => None,
        }
    } else {
        None
    };
    if let Some(Moved::Unsettled(because)) = said
        && matches!(because, Because::Refused(why) if why != Why::Forgotten)
            | matches!(because, Because::TwoAwake)
    {
        return Ended::Moved(Moved::Unsettled(because));
    }
    match hands.turn_on_here(crossing, may).await {
        Err(Why::CrossingClosed) => said
            .and_then(closed_as)
            .or_else(|| closed(&hands.crossing(crossing)?))
            .unwrap_or(Ended::Refused(Why::CrossingClosed)),
        done => here(done),
    }
}

const LOOKS_HERE_EVERY: Duration = Duration::from_secs(2);
const ASKS_FOR: Duration = Duration::from_secs(15);

async fn told_first(
    hands: &CoreHands,
    roads: &impl Roads,
    errand: u64,
    crossing: &CrossingId,
) -> Option<Result<Moved, Why>> {
    let known = hands.crossing(crossing)?;
    if known.phase != Phase::Sent {
        return None;
    }
    let road = roads.to(known.with, Some(errand))?;
    Some(hands.settle_one(&road, crossing, ASKS_FOR).await)
}

const fn closed_as(said: Moved) -> Option<Ended> {
    match said {
        Moved::Arrived(_)
        | Moved::ArrivedStillListed(_)
        | Moved::Stayed(Because::Refused(Why::StoppedNotBack) | Because::TwoAwake) => {
            Some(Ended::Moved(said))
        }
        Moved::Stayed(_) => Some(Ended::Here(Followed::Back)),
        Moved::Unsettled(_) => None,
    }
}

fn closed(known: &Crossing) -> Option<Ended> {
    match known.phase {
        Phase::Released => Some(Ended::Moved(Moved::Arrived(Arrival::Awake))),
        Phase::Back if known.has_woken => Some(Ended::Here(Followed::Back)),
        _ => None,
    }
}

fn here(done: Result<Followed, Why>) -> Ended {
    done.map_or_else(Ended::Refused, Ended::Here)
}

#[cfg(test)]
mod tests;
