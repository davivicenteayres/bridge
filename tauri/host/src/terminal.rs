use std::future::pending;
use std::io::{BufRead, Write, stdin, stdout};
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Mutex, mpsc};
use tokio::time::{Instant, sleep};

use crate::account::{Done, Why};
use crate::claude_path::Search;
use crate::client::System;
use crate::door::{Knock, NoAnswer, Says, Speaks, Tells};
use crate::login::Provider;
use bridge_core::words::erasing::erase_terminal;
use bridge_core::words::linux::{linux_account, linux_not, linux_start_over, linux_status};

mod leaving;
#[cfg(test)]
pub(crate) mod tests;

use leaving::Leaving;

const TRIES: usize = 20;
const TRIES_EVERY: Duration = Duration::from_millis(100);
const DIGITS: usize = 6;
const ASKS_AGAIN: usize = 5;
const LEAVES_WITHIN: Duration = Duration::from_millis(if cfg!(test) { 300 } else { 5000 });

pub trait Screen {
    fn say(&self, line: &str);
    fn ask(&self, line: &str) -> impl Future<Output = Option<String>>;
    fn leaves(&self) -> impl Future<Output = ()> {
        pending()
    }
}

pub struct Terminal {
    typed: Mutex<mpsc::Receiver<String>>,
    leaving: Arc<Leaving>,
}

impl Terminal {
    pub fn open() -> Self {
        let (says, typed) = mpsc::channel(1);
        std::thread::spawn(move || {
            for line in stdin().lock().lines() {
                let Ok(line) = line else { return };
                if says.blocking_send(line).is_err() {
                    return;
                }
            }
        });
        Self {
            typed: Mutex::new(typed),
            leaving: Leaving::watches(),
        }
    }
}

impl Screen for Terminal {
    fn say(&self, line: &str) {
        drop(writeln!(stdout(), "{line}"));
    }

    async fn ask(&self, line: &str) -> Option<String> {
        drop(write!(stdout(), "{line} ").and_then(|()| stdout().flush()));
        self.typed.lock().await.recv().await
    }

    async fn leaves(&self) {
        self.leaving.asked().await;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Entered,
    Joined,
    StartedOver,
    Not,
}

pub async fn login(
    place: &Path,
    with: Option<Provider>,
    known: impl AsyncFn() -> Vec<Provider>,
    screen: &impl Screen,
) -> Ended {
    let with = match with {
        Some(with) => with,
        None => match provider(&known().await, screen).await {
            Some(with) => with,
            None => return Ended::Not,
        },
    };
    match one(place, Says::Login { with }, screen).await {
        Some(Done::Entered { name }) => {
            screen.say(&match name {
                Some(name) => linux_account::entered_as(&name),
                None => linux_account::entered().to_owned(),
            });
            Ended::Entered
        }
        done => not(done, screen),
    }
}

pub async fn join(
    place: &Path,
    known: impl AsyncFn() -> Vec<Provider>,
    screen: &impl Screen,
) -> Ended {
    let mut has_entered = false;
    loop {
        match one(place, Says::Join, screen).await {
            Some(Done::Joined { .. }) => {
                screen.say(linux_account::joined());
                return Ended::Joined;
            }
            Some(Done::NotDone(Why::NotInAnAccount)) if !has_entered => {
                has_entered = true;
                screen.say(linux_account::enters_first());
                if login(place, None, &known, screen).await != Ended::Entered {
                    return Ended::Not;
                }
            }
            done => return not(done, screen),
        }
    }
}

pub async fn agrees_to_start_over(screen: &impl Screen) -> bool {
    screen.say(linux_start_over::warns());
    let typed = screen.ask(linux_start_over::type_yes()).await;
    let agrees =
        typed.is_some_and(|typed| matches!(typed.trim().to_lowercase().as_str(), "sim" | "yes"));
    if !agrees {
        screen.say(linux_start_over::nothing_changed());
    }
    agrees
}

pub async fn agrees_to_erase(screen: &impl Screen) -> bool {
    screen.say(erase_terminal::goes());
    screen.say(erase_terminal::stays());
    let typed = screen.ask(erase_terminal::type_yes()).await;
    let agrees =
        typed.is_some_and(|typed| matches!(typed.trim().to_lowercase().as_str(), "sim" | "yes"));
    if !agrees {
        screen.say(linux_start_over::nothing_changed());
    }
    agrees
}

async fn asks_to_start_over(
    place: &Path,
    anyway: bool,
    screen: &impl Screen,
) -> Result<bool, Ended> {
    let mut first = Says::StartOver;
    for _ in 0..ASKS_AGAIN {
        let knock = match knock(place).await {
            Ok(knock) => knock,
            Err(why) => {
                screen.say(why_not(why));
                return Err(Ended::Not);
            }
        };
        let (mut hears, mut speaks) = knock.split();
        speaks.say(&first).await;
        let asks = match hears.next().await {
            Some(Tells::StartedOver { has_left }) => return Ok(has_left),
            Some(Tells::Ended(done)) => return Err(not(Some(done), screen)),
            Some(Tells::AsksFirst(asks)) => asks,
            _ => {
                screen.say(linux_start_over::cut_halfway());
                return Err(Ended::Not);
            }
        };
        asks.lines.iter().for_each(|it| screen.say(it));
        if !anyway {
            let says = decides(linux_start_over::anyway(), screen).await;
            if says != Some(true) {
                screen.say(if says.is_none() {
                    linux_start_over::nobody_to_ask()
                } else {
                    linux_start_over::nothing_changed()
                });
                return Err(Ended::Not);
            }
        }
        first = Says::StartOverAnyway { seen: asks.seen };
    }
    screen.say(linux_start_over::keeps_changing());
    Err(Ended::Not)
}

pub async fn start_over(place: &Path, anyway: bool, screen: &impl Screen) -> Ended {
    let has_left = match asks_to_start_over(place, anyway, screen).await {
        Ok(has_left) => has_left,
        Err(ended) => return ended,
    };
    screen.say(linux_start_over::done());
    if !has_left {
        screen.say(linux_start_over::still_in_the_account());
    }
    screen.say(linux_start_over::forget_it());
    screen.say(linux_start_over::join_again());
    Ended::StartedOver
}

pub fn say_search(search: &Search, joins: bool, screen: &impl Screen) {
    match search {
        Search::Found(_) if joins => {}
        Search::Found(place) => {
            screen.say(&linux_status::found_claude(&place.display().to_string()))
        }
        Search::OthersMayChange(place) => screen.say(&linux_status::others_may_change(
            &place.display().to_string(),
        )),
        Search::Nowhere if joins => screen.say(linux_status::nowhere_joining()),
        Search::Nowhere => screen.say(linux_status::nowhere()),
    }
}

async fn provider(known: &[Provider], screen: &impl Screen) -> Option<Provider> {
    if !known.contains(&Provider::Google) {
        screen.say(if known.is_empty() {
            linux_account::untold()
        } else {
            linux_account::only_github()
        });
        return Some(Provider::GitHub);
    }
    loop {
        let typed = screen.ask(linux_account::which()).await?;
        match typed.trim().to_lowercase().as_str() {
            "1" | "github" => return Some(Provider::GitHub),
            "2" | "google" => return Some(Provider::Google),
            _ => screen.say(linux_account::one_or_two()),
        }
    }
}

pub async fn yes(question: &str, screen: &impl Screen) -> bool {
    decides(question, screen).await == Some(true)
}

pub async fn decides(question: &str, screen: &impl Screen) -> Option<bool> {
    loop {
        let typed = screen.ask(&linux_account::yes_or_no(question)).await?;
        match typed.trim().to_lowercase().as_str() {
            "s" | "sim" | "y" | "yes" => return Some(true),
            "n" | "não" | "nao" | "no" => return Some(false),
            _ => {}
        }
    }
}

pub async fn knock(place: &Path) -> Result<Knock, NoAnswer> {
    let mut why = NoAnswer::NobodyThere;
    for _ in 0..TRIES {
        match Knock::at(place).await {
            Ok(knock) => return Ok(knock),
            Err(NoAnswer::Busy) => why = NoAnswer::Busy,
            Err(why) => return Err(why),
        }
        sleep(TRIES_EVERY).await;
    }
    Err(why)
}

pub fn why_not(why: NoAnswer) -> &'static str {
    match why {
        NoAnswer::NobodyThere => linux_not::nobody_there(),
        NoAnswer::NotUs => linux_not::not_us(),
        NoAnswer::Busy => linux_not::door_busy(),
        NoAnswer::OtherVersion => linux_not::other_version(),
    }
}

async fn one(place: &Path, first: Says, screen: &impl Screen) -> Option<Done> {
    let knock = match knock(place).await {
        Ok(knock) => knock,
        Err(why) => {
            screen.say(why_not(why));
            return None;
        }
    };
    screen.say(linux_account::talking());
    let (mut hears, mut speaks) = knock.split();
    let (tells, mut told) = mpsc::unbounded_channel();
    let listens = async move {
        while let Some(what) = hears.next().await {
            drop(tells.send(what));
        }
        drop(tells);
        pending::<()>().await;
    };
    let talks = async {
        speaks.say(&first).await;
        let done = talk(&mut told, &mut speaks, screen).await;
        if done.is_none() {
            screen.say(why_not(NoAnswer::NobodyThere));
        }
        done
    };
    tokio::select! {
        () = listens => None,
        done = talks => done,
    }
}

async fn talk(
    told: &mut mpsc::UnboundedReceiver<Tells>,
    speaks: &mut Speaks,
    screen: &impl Screen,
) -> Option<Done> {
    let mut asks = false;
    let mut is_leaving = false;
    let mut has_accepted = false;
    let mut waited_enough = pin!(sleep(Duration::ZERO));
    let mut leaves = pin!(screen.leaves());
    loop {
        let what = tokio::select! {
            what = told.recv() => what?,
            () = &mut leaves, if !is_leaving => {
                (asks, is_leaving) = (false, true);
                waited_enough.as_mut().reset(Instant::now() + LEAVES_WITHIN);
                screen.say("");
                speaks.say(&Says::GivesUp).await;
                continue;
            }
            () = &mut waited_enough, if is_leaving => {
                return Some(if has_accepted {
                    Done::NotDone(Why::Incomplete)
                } else {
                    Done::GivenUp
                });
            }
            number = number(screen), if asks => {
                asks = false;
                match number {
                    Some(number) => speaks.say(&Says::Number(number)).await,
                    None => speaks.say(&Says::GivesUp).await,
                };
                continue;
            }
        };
        match what {
            Tells::Code(code) => {
                let minutes = code.life / 60;
                screen.say(&linux_account::open_page(&code.page, &code.code));
                screen.say(&linux_account::lasts(
                    usize::try_from(minutes).unwrap_or(usize::MAX),
                ));
            }
            Tells::WaitsForOther => {
                screen.say(linux_account::waits_for_other());
                screen.say(linux_account::on_the_other());
            }
            Tells::Met { number, with, .. } => {
                let system = match with.says_it_is {
                    System::Mac => linux_account::a_mac(),
                    System::Windows => linux_account::a_windows(),
                    System::Linux => linux_account::a_linux(),
                    System::Unknown => linux_account::a_computer(),
                };
                screen.say(&linux_account::met(system));
                screen.say(&linux_account::type_there(&number));
                screen.say(linux_account::type_only_yours());
                asks = !is_leaving;
            }
            Tells::WaitsForTheirYes => {
                has_accepted = true;
                screen.say(linux_account::waits_for_their_yes());
            }
            Tells::WaitsForAVouch => {
                has_accepted = false;
                screen.say(linux_account::waits_for_a_vouch());
            }
            Tells::Ended(done) => return Some(done),
            Tells::Open { .. }
            | Tells::Busy
            | Tells::StartedOver { .. }
            | Tells::AsksFirst(_)
            | Tells::Ready(_)
            | Tells::Closed
            | Tells::Moving => {}
        }
    }
}

async fn number(screen: &impl Screen) -> Option<String> {
    loop {
        let typed = screen.ask(linux_account::their_number()).await?;
        let digits: String = typed.chars().filter(|it| !it.is_whitespace()).collect();
        if digits.len() == DIGITS && digits.bytes().all(|it| it.is_ascii_digit()) {
            return Some(digits);
        }
        screen.say(linux_account::six_digits());
    }
}

fn not(done: Option<Done>, screen: &impl Screen) -> Ended {
    match done {
        Some(Done::NotDone(why)) => screen.say(said(why)),
        Some(Done::GivenUp) => screen.say(linux_account::gave_up()),
        Some(_) => screen.say(linux_account::cut_halfway()),
        None => {}
    }
    Ended::Not
}

fn said(why: Why) -> &'static str {
    match why {
        Why::NoServer => linux_not::no_server(),
        Why::NoAnswer => linux_not::no_answer(),
        Why::ProviderBusy | Why::ProviderNoAnswer => linux_not::provider_no_answer(),
        Why::ProviderClosed => linux_not::provider_closed(),
        Why::Expired => linux_not::expired(),
        Why::SaidNo => linux_not::said_no(),
        Why::Busy => linux_not::busy(),
        Why::InAnotherAccount | Why::AnotherAccount => linux_not::another_account(),
        Why::NotOpenYet => linux_not::not_open_yet(),
        Why::NotInAnAccount => linux_not::not_in_an_account(),
        Why::TwoOthers => linux_not::two_others(),
        Why::OnlyReceives => linux_not::only_receives(),
        Why::WrongNumber => linux_not::wrong_number(),
        Why::WrongNumberThere => linux_not::wrong_number_there(),
        Why::NotVouched => linux_not::not_vouched(),
        Why::OtherStopped => linux_not::other_stopped(),
        Why::NotAccepted => linux_not::not_accepted(),
        Why::Incomplete => linux_not::incomplete(),
        Why::ForgottenHere | Why::Forgotten => linux_not::forgotten(),
        Why::Moving => linux_not::moving(),
        Why::TooManyMachines | Why::TooManyToday | Why::TooManyTries => linux_not::too_many(),
        _ => linux_not::other(),
    }
}
