use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::Mutex as Turn;
use tokio::sync::Notify;
use tokio::time::{Instant, sleep};

use crate::about_you::{AboutYou, Entered};
use crate::client::{Line, Nothing, Server, ServerError, System, Unanswered, Web};
#[cfg(unix)]
use crate::in_the_way::Asks;
use crate::inside::{Inside, Word};
use crate::joins::{Joins, of_list};
use crate::keyring::Keyring;
use crate::login::page::{Words, after_deleting, after_login};
use crate::login::{Code, LoginError, Proof, Provider, through_the_browser};
use crate::peers::MachineId;
use crate::roster::{Roster, RosterError};
use crate::vouching::giving::Vouches;

#[cfg(test)]
mod tests;

const QUICKLY: Duration = Duration::from_secs(3);
const LOOKS_EVERY: Duration = Duration::from_millis(100);
const SLOWER_BY: Duration = Duration::from_secs(5);
const LONGEST_NAME: usize = 100;

pub type Signs = Box<dyn Fn(&str) -> Vec<u8> + Send + Sync>;

pub type StartsOver = Box<dyn Fn(Option<String>) -> Started + Send + Sync>;

type Started = Pin<Box<dyn Future<Output = Result<(), RosterError>> + Send>>;

#[cfg(unix)]
pub type Looks =
    Box<dyn Fn() -> Pin<Box<dyn Future<Output = crate::readiness::Ready> + Send>> + Send + Sync>;

pub struct Here {
    pub account: Desk<Web>,
    pub joins: Joins<Web, Arc<Mutex<Roster<Keyring>>>>,
    pub entered: Arc<Notify>,
    pub starts_over: StartsOver,
    #[cfg(unix)]
    pub asks_first: Box<dyn Fn() -> Option<Asks> + Send + Sync>,
    pub about: Option<Arc<AboutYou>>,
    pub inside: Option<Arc<Inside>>,
    #[cfg(unix)]
    pub looks: Looks,
    #[cfg(unix)]
    pub closes: Box<dyn Fn() -> bool + Send + Sync>,
    pub vouches: Option<Arc<Vouches<Keyring>>>,
}

impl Here {
    pub async fn switch_account(&self, seen: Option<String>) -> Result<bool, Why> {
        (self.starts_over)(seen).await.map_err(of_list)?;
        if let Some(about) = &self.about {
            about.is_over();
        }
        let left = self.account.leave().await;
        if let Some(inside) = &self.inside {
            inside.is_over();
        }
        Ok(matches!(
            left,
            Done::LeftAccount | Done::NotDone(Why::NotInAnAccount)
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Why {
    NoServer,
    NoAnswer,
    NoPort,
    Expired,
    SaidNo,
    NotAllowed,
    Busy,
    ProviderBusy,
    ProviderNoAnswer,
    ProviderClosed,
    NotInAnAccount,
    InAnotherAccount,
    AnotherAccount,
    TooManyMachines,
    TooManyToday,
    MayNotCancel,
    NotThere,
    Forgotten,
    NoPower,
    SameGroup,
    NotNewer,
    TwoOthers,
    OnlyReceives,
    WrongNumber,
    WrongNumberThere,
    OtherStopped,
    Incomplete,
    NotAccepted,
    Moving,
    ForgottenHere,
    NeedsAVouch,
    NotVouched,
    AnsweredElsewhere,
    TooManyTries,
    NoKey,
    NotOpenYet,
    NeedsUpdate,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    #[serde(default, skip_serializing)]
    pub account: Option<Box<str>>,
    pub has_no_owner: bool,
    pub deletes_now: bool,
    pub may_cancel: bool,
    #[serde(default, skip_serializing)]
    pub slow_until: Option<u64>,
    pub deletion: Option<Waiting>,
    pub not_delivered: Vec<u64>,
    pub links: Option<Box<BTreeSet<[u64; 2]>>>,
    pub machines: Vec<Computer>,
}

impl Seen {
    fn with_the_links_of_others(mut self) -> Self {
        let others = self.machines.iter();
        let others = others.filter(|it| !it.is_you && !it.is_forgotten);
        let others: BTreeSet<u64> = others.map(|it| it.number).collect();
        self.links = self.links.map(|links| {
            let links = links.into_iter().map(|[a, b]| [a.min(b), a.max(b)]);
            let links = links.filter(|[a, b]| a != b && others.contains(a) && others.contains(b));
            Box::new(links.collect())
        });
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    pub at: u64,
    pub asked_by: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Computer {
    pub number: u64,
    pub since: u64,
    pub says_it_is: System,
    pub machine: Option<MachineId>,
    pub is_you: bool,
    pub is_linked_to_you: bool,
    pub is_loose: bool,
    pub is_forgotten: bool,
    pub entered_by_code: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Done {
    Entered { name: Option<String> },
    LeftAccount,
    Account(Seen),
    AccountChanged,
    AccountDeleted,
    AccountDeletedLater { at: u64 },
    YouChanged,
    ComputerNamed,
    Vouched,
    Joined { machine: MachineId },
    GivenUp,
    Unknown,
    NotDone(Why),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "state")]
enum Ended {
    NotYet,
    Entered {
        profile: Profile,
        #[serde(default)]
        account: Option<String>,
    },
    Deleted,
    DeletedLater {
        at: u64,
    },
}

#[derive(Default, Deserialize)]
struct Profile {
    name: Option<String>,
    photo: Option<String>,
}

#[derive(Serialize)]
struct Finish {
    #[serde(flatten)]
    proof: Proof,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<System>,
}

#[derive(Serialize)]
struct Asking {
    provider: Provider,
}

#[derive(Serialize)]
struct Entering {
    system: System,
}

#[derive(Serialize)]
struct Numbered {
    number: u64,
}

enum Fell {
    Lost,
    Ended(Done),
}

pub struct Desk<L> {
    server: Server<L, Signs>,
    one: Turn<()>,
    about: Option<Arc<AboutYou>>,
    inside: Option<Arc<Inside>>,
}

impl<L: Line> Desk<L> {
    pub const fn new(
        server: Server<L, Signs>,
        about: Option<Arc<AboutYou>>,
        inside: Option<Arc<Inside>>,
    ) -> Self {
        Self {
            inside,
            server,
            one: Turn::const_new(()),
            about,
        }
    }

    pub async fn enter(
        &self,
        with: Provider,
        opens: impl Fn(String),
        is_given_up: impl Fn() -> bool,
    ) -> Done {
        let system = Some(System::here());
        let ended = self.browser(
            "login-finish",
            after_login(),
            with,
            system,
            opens,
            is_given_up,
        );
        self.entered(ended.await, with).await
    }

    pub async fn enter_by_code(
        &self,
        with: Provider,
        shows: impl Fn(Code),
        is_given_up: impl Fn() -> bool,
    ) -> Done {
        let Some(_one) = unless(&is_given_up, self.one.lock()).await else {
            return Done::GivenUp;
        };
        let ended = self.by_code(with, shows, is_given_up).await;
        if !matches!(ended, Ok(_) | Err(Fell::Lost)) {
            self.give_up().await;
        }
        let ended = ended.map(|it| match it {
            Ended::Entered { account, .. } => Ended::Entered {
                account,
                profile: Profile::default(),
            },
            other => other,
        });
        self.entered(ended, with).await
    }

    async fn by_code(
        &self,
        with: Provider,
        shows: impl Fn(Code),
        is_given_up: impl Fn() -> bool,
    ) -> Result<Ended, Fell> {
        let code: Result<Code, _> = self.server.ask("code", &Asking { provider: with }).await;
        let code = code.map_err(|why| Fell::Ended(not_done(why)))?;
        if !code.is_of(with) {
            return Err(Fell::Ended(Done::NotDone(Why::Failed)));
        }
        let until = Instant::now() + Duration::from_secs(code.life);
        let mut wait = Duration::from_secs(code.wait);
        let entering = Entering {
            system: System::here(),
        };
        shows(code);
        let mut is_lost = false;
        while Instant::now() < until {
            if unless(&is_given_up, sleep(wait)).await.is_none() {
                return Err(Fell::Ended(Done::GivenUp));
            }
            let why = match self.server.ask_once("code-ask", &entering).await {
                Ok(Ended::NotYet) | Err(Unanswered::NeverSent(_)) => continue,
                Ok(ended) => return Ok(ended),
                Err(Unanswered::Sent(ServerError::Refused(why))) => why,
                Err(Unanswered::Sent(_)) => {
                    is_lost = true;
                    continue;
                }
            };
            match why.as_str() {
                "tooSoon" => wait += SLOWER_BY,
                "busy" | "providerBusy" | "providerNoAnswer" | "providerStrange" => {}
                "unknownLogin" if is_lost => return Err(Fell::Lost),
                _ => return Err(Fell::Ended(Done::NotDone(why_of(&why)))),
            }
        }
        Err(Fell::Ended(Done::NotDone(Why::Expired)))
    }

    async fn entered(&self, ended: Result<Ended, Fell>, with: Provider) -> Done {
        match ended {
            Ok(Ended::Entered { profile, account }) => {
                let name = profile.name.as_deref().and_then(clean_name);
                if let Some(inside) = &self.inside {
                    inside.entered(account.clone()).await;
                }
                if let Some(about) = &self.about {
                    about.entered(Entered {
                        account,
                        with,
                        name: name.as_deref(),
                        photo: profile.photo,
                    });
                }
                Done::Entered { name }
            }
            Ok(_) => Done::Unknown,
            Err(Fell::Ended(done)) => done,
            Err(Fell::Lost) => match self.look().await {
                Err(why) if Word::is_out(&why) => Done::NotDone(Why::NoAnswer),
                Ok(Seen {
                    account: Some(account),
                    ..
                }) => {
                    if let Some(inside) = &self.inside {
                        inside.entered(Some(account.into())).await;
                    }
                    Done::Unknown
                }
                _ => Done::Unknown,
            },
        }
    }

    pub async fn delete(
        &self,
        with: Provider,
        opens: impl Fn(String),
        is_given_up: impl Fn() -> bool,
    ) -> Done {
        let ended = self.browser("delete", after_deleting(), with, None, opens, is_given_up);
        let done = self.deleted(ended.await).await;
        if done == Done::AccountDeleted {
            if let Some(about) = &self.about {
                about.account_is_gone(about.login());
            }
            if let Some(inside) = &self.inside {
                inside.ended();
            }
        }
        done
    }

    async fn deleted(&self, ended: Result<Ended, Fell>) -> Done {
        match ended {
            Ok(Ended::Deleted) => Done::AccountDeleted,
            Ok(Ended::DeletedLater { at }) => Done::AccountDeletedLater { at },
            Ok(Ended::Entered { .. } | Ended::NotYet) => Done::Unknown,
            Err(Fell::Ended(done)) => done,
            Err(Fell::Lost) => match self.look().await {
                Ok(Seen {
                    deletion: Some(Waiting { at, .. }),
                    ..
                }) => Done::AccountDeletedLater { at },
                Ok(_) => Done::NotDone(Why::NoAnswer),
                Err(why) if Word::is_out(&why) => Done::AccountDeleted,
                Err(_) => Done::Unknown,
            },
        }
    }

    pub async fn leave(&self) -> Done {
        let says = |is_leaving| {
            if let Some(about) = &self.about {
                about.leaves(is_leaving);
            }
        };
        says(true);
        let done = self.left().await;
        if matches!(done, Done::NotDone(why) if why != Why::NotInAnAccount) {
            says(false);
        }
        if let (Done::LeftAccount | Done::NotDone(Why::NotInAnAccount), Some(inside)) =
            (&done, &self.inside)
        {
            inside.left();
        }
        done
    }

    async fn left(&self) -> Done {
        match self.server.ask_once("leave", &Nothing {}).await {
            Ok(Nothing {}) => Done::LeftAccount,
            Err(Unanswered::Sent(ServerError::NoAnswer | ServerError::Strange)) => {
                match self.look().await {
                    Ok(_) => Done::NotDone(Why::NoAnswer),
                    Err(why) if Word::is_out(&why) => Done::LeftAccount,
                    Err(_) => Done::Unknown,
                }
            }
            Err(Unanswered::NeverSent(why) | Unanswered::Sent(why)) => not_done(why),
        }
    }

    pub async fn cancel_the_deletion(&self) -> Done {
        let is_done = |seen: &Seen| seen.deletion.is_none();
        self.changes("delete-cancel", &Nothing {}, is_done).await
    }

    pub async fn was_not_me(&self, number: u64) -> Done {
        let is_done = |seen: &Seen| {
            let sees_all = seen.machines.iter().any(|it| it.is_you && !it.is_forgotten);
            sees_all && seen.machines.iter().all(|it| it.number != number)
        };
        self.changes("was-not-me", &Numbered { number }, is_done)
            .await
    }

    pub async fn slow_until(&self) -> Option<u64> {
        let asked = self.server.ask::<Seen>("account", &Nothing {});
        tokio::time::timeout(QUICKLY, asked)
            .await
            .ok()?
            .ok()?
            .slow_until
    }

    pub async fn see(&self) -> Done {
        self.look().await.map_or_else(not_done, Done::Account)
    }

    async fn look(&self) -> Result<Seen, ServerError> {
        let login = self.about.as_ref().map(|it| it.login());
        let turn = self.inside.as_ref().map(|it| it.login());
        let seen: Result<Seen, _> = self.server.ask("account", &Nothing {}).await;
        let word = Word::of(&seen);
        if let (Some(Word::Ended), Some(about), Some(login)) = (word, &self.about, login) {
            about.account_is_gone(login);
        }
        if let (Some(word), Some(inside), Some(turn)) = (word, &self.inside, turn) {
            let account = seen.as_ref().ok().and_then(|it| it.account.as_deref());
            let account = account.map(str::to_owned);
            inside.heard(turn, word, account).await;
            inside.names_go_by(seen.as_ref().ok());
        }
        seen.map(Seen::with_the_links_of_others)
    }

    async fn changes(
        &self,
        action: &str,
        what: &(impl Serialize + Sync),
        is_done: impl Fn(&Seen) -> bool,
    ) -> Done {
        match self.server.ask_once(action, what).await {
            Ok(Nothing {}) => Done::AccountChanged,
            Err(Unanswered::Sent(ServerError::NoAnswer | ServerError::Strange)) => {
                match self.look().await {
                    Ok(seen) if is_done(&seen) => Done::AccountChanged,
                    Ok(_) => Done::NotDone(Why::NoAnswer),
                    Err(why @ ServerError::Refused(_)) => not_done(why),
                    Err(_) => Done::Unknown,
                }
            }
            Err(Unanswered::NeverSent(why) | Unanswered::Sent(why)) => not_done(why),
        }
    }

    async fn browser(
        &self,
        action: &str,
        words: Words,
        with: Provider,
        system: Option<System>,
        opens: impl Fn(String),
        is_given_up: impl Fn() -> bool,
    ) -> Result<Ended, Fell> {
        let Some(_one) = unless(&is_given_up, self.one.lock()).await else {
            return Err(Fell::Ended(Done::GivenUp));
        };
        let is_out = AtomicBool::new(false);
        let ends = |proof| {
            is_out.store(true, Ordering::Relaxed);
            let is_out = &is_out;
            async move {
                let finish = Finish { proof, system };
                let ended = self.server.ask_once(action, &finish).await;
                ended.map_err(|it| match it {
                    Unanswered::Sent(why @ (ServerError::NoAnswer | ServerError::Strange)) => why,
                    Unanswered::Sent(why) | Unanswered::NeverSent(why) => {
                        is_out.store(false, Ordering::Relaxed);
                        why
                    }
                })
            }
        };
        let closes = || !is_out.load(Ordering::Relaxed) && is_given_up();
        let login = through_the_browser(&self.server, with, words, opens, ends);
        match unless(closes, login).await {
            None => {
                self.give_up().await;
                Err(Fell::Ended(Done::GivenUp))
            }
            Some(Ok(ended)) => Ok(ended),
            Some(Err(_)) if is_out.load(Ordering::Relaxed) => Err(Fell::Lost),
            Some(Err(why)) => Err(Fell::Ended(self.given_back(why).await)),
        }
    }

    async fn given_back(&self, why: LoginError) -> Done {
        self.give_up().await;
        Done::NotDone(match why {
            LoginError::NoPort => Why::NoPort,
            LoginError::StrangePage => Why::Failed,
            LoginError::Expired => Why::Expired,
            LoginError::Failed(word) => why_of(&word),
            LoginError::Server(why) => return not_done(why),
        })
    }

    async fn give_up(&self) {
        let _: Result<Nothing, ServerError> = self.server.ask("login-give-up", &Nothing {}).await;
    }
}

pub(crate) async fn unless<T>(
    is_given_up: impl Fn() -> bool,
    work: impl Future<Output = T>,
) -> Option<T> {
    let given_up = async {
        while !is_given_up() {
            sleep(LOOKS_EVERY).await;
        }
    };
    tokio::select! {
        biased;
        () = given_up => None,
        done = work => Some(done),
    }
}

pub(crate) fn not_done(why: ServerError) -> Done {
    Done::NotDone(match why {
        ServerError::NoAnswer => Why::NoAnswer,
        ServerError::Strange => Why::Failed,
        ServerError::Refused(word) => why_of(&word),
    })
}

fn why_of(word: &str) -> Why {
    match word {
        "notInAnAccount" | "accountEnded" | "leftTheAccount" => Why::NotInAnAccount,
        "providerNoAnswer" | "providerStrange" => Why::ProviderNoAnswer,
        "providerBusy" => Why::ProviderBusy,
        "providerClosed" => Why::ProviderClosed,
        "expired" => Why::Expired,
        "saidNo" => Why::SaidNo,
        "notAllowed" => Why::NotAllowed,
        "busy" => Why::Busy,
        "inAnotherAccount" => Why::InAnotherAccount,
        "anotherAccount" => Why::AnotherAccount,
        "tooManyMachines" => Why::TooManyMachines,
        "tooManyToday" => Why::TooManyToday,
        "mayNotCancel" => Why::MayNotCancel,
        "notThere" => Why::NotThere,
        "forgotten" => Why::Forgotten,
        "noPower" => Why::NoPower,
        "sameGroup" => Why::SameGroup,
        "notNewer" => Why::NotNewer,
        "twoOthers" => Why::TwoOthers,
        "onlyReceives" => Why::OnlyReceives,
        "notOpenYet" => Why::NotOpenYet,
        "badBody" | "badPort" | "badNonce" | "badSignature" | "broken" | "disk" | "joinNotOpen"
        | "neverHadABridge" | "noAddress" | "noBridge" | "noRandom" | "notSigned"
        | "notWhatWasSaid" | "oldNonce" | "outOfTurn" | "tooManyNotices" | "tooSoon"
        | "unknownAction" | "unknownLogin" | "unreadable" | "usedNonce" => Why::Failed,
        _ => Why::NeedsUpdate,
    }
}

fn clean_name(name: &str) -> Option<String> {
    let is_odd = |it: char| {
        it.is_control()
            || matches!(it, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let clean: String = name.chars().filter(|it| !is_odd(*it)).collect();
    let clean: String = clean.trim().chars().take(LONGEST_NAME).collect();
    (!clean.is_empty()).then_some(clean)
}
