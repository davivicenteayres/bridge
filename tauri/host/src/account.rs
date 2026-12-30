use std::future::Future;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::time::sleep;

use crate::client::{Line, Nothing, Server, ServerError, System, Web};
use crate::login::{LoginError, Proof, Provider, through_the_browser};
use crate::peers::MachineId;

#[cfg(test)]
mod tests;

const LOOKS_EVERY: Duration = Duration::from_millis(100);
const LONGEST_NAME: usize = 100;

pub type Signs = Box<dyn Fn(&str) -> Vec<u8> + Send + Sync>;
pub type Here = Desk<Web>;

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
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    pub has_no_owner: bool,
    pub deletion: Option<Waiting>,
    pub not_delivered: Vec<u64>,
    pub machines: Vec<Computer>,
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
    pub is_loose: bool,
    pub is_forgotten: bool,
    pub entered_by_code: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Done {
    Entered { name: Option<String> },
    LeftAccount,
    Account(Seen),
    AccountChanged,
    AccountDeleted,
    AccountDeletedLater { at: u64 },
    GivenUp,
    Unknown,
    NotDone(Why),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "state")]
enum Ended {
    Entered { profile: Profile },
    Deleted,
    DeletedLater { at: u64 },
}

#[derive(Deserialize)]
struct Profile {
    name: Option<String>,
}

#[derive(Serialize)]
struct Finish {
    #[serde(flatten)]
    proof: Proof,
    system: System,
}

#[derive(Serialize)]
struct Numbered {
    number: u64,
}

pub struct Desk<L> {
    server: Server<L, Signs>,
}

impl<L: Line> Desk<L> {
    pub const fn new(server: Server<L, Signs>) -> Self {
        Self { server }
    }

    pub async fn enter(
        &self,
        with: Provider,
        opens: impl Fn(String),
        is_given_up: impl Fn() -> bool,
    ) -> Done {
        let ends = |proof| async move {
            let system = System::here();
            let finish = Finish { proof, system };
            self.server.ask("login-finish", &finish).await
        };
        let login = through_the_browser(&self.server, with, opens, ends);
        let ended = match self.unless(is_given_up, login).await {
            Ok(ended) => ended,
            Err(done) => return done,
        };
        match ended {
            Ok(Ended::Entered { profile }) => Done::Entered {
                name: profile.name.as_deref().and_then(clean_name),
            },
            Ok(_) => Done::NotDone(Why::Failed),
            Err(LoginError::Server(ServerError::NoAnswer)) => match self.look().await {
                Ok(_) => Done::Entered { name: None },
                Err(ServerError::Refused(_)) => Done::NotDone(Why::NoAnswer),
                Err(_) => Done::Unknown,
            },
            Err(why) => self.given_back(why).await,
        }
    }

    pub async fn delete(
        &self,
        with: Provider,
        opens: impl Fn(String),
        is_given_up: impl Fn() -> bool,
    ) -> Done {
        let ends = |proof: Proof| async move { self.server.ask("delete", &proof).await };
        let login = through_the_browser(&self.server, with, opens, ends);
        let ended = match self.unless(is_given_up, login).await {
            Ok(ended) => ended,
            Err(done) => return done,
        };
        match ended {
            Ok(Ended::Deleted) => Done::AccountDeleted,
            Ok(Ended::DeletedLater { at }) => Done::AccountDeletedLater { at },
            Ok(Ended::Entered { .. }) => Done::NotDone(Why::Failed),
            Err(LoginError::Server(ServerError::NoAnswer)) => match self.look().await {
                Ok(Seen {
                    deletion: Some(Waiting { at, .. }),
                    ..
                }) => Done::AccountDeletedLater { at },
                Ok(_) => Done::NotDone(Why::NoAnswer),
                Err(ServerError::Refused(why)) if why == "notInAnAccount" => Done::AccountDeleted,
                Err(_) => Done::Unknown,
            },
            Err(why) => self.given_back(why).await,
        }
    }

    pub async fn leave(&self) -> Done {
        self.simply("leave", &Nothing {}, Done::LeftAccount).await
    }

    pub async fn cancel_the_deletion(&self) -> Done {
        let changed = Done::AccountChanged;
        self.simply("delete-cancel", &Nothing {}, changed).await
    }

    pub async fn was_not_me(&self, number: u64) -> Done {
        let changed = Done::AccountChanged;
        self.simply("was-not-me", &Numbered { number }, changed)
            .await
    }

    pub async fn see(&self) -> Done {
        self.look().await.map_or_else(not_done, Done::Account)
    }

    async fn look(&self) -> Result<Seen, ServerError> {
        self.server.ask("account", &Nothing {}).await
    }

    async fn simply(&self, action: &str, what: &(impl Serialize + Sync), done: Done) -> Done {
        match self.server.ask(action, what).await {
            Ok(Nothing {}) => done,
            Err(why) => not_done(why),
        }
    }

    async fn unless<T>(
        &self,
        is_given_up: impl Fn() -> bool,
        work: impl Future<Output = T>,
    ) -> Result<T, Done> {
        let given_up = async {
            while !is_given_up() {
                sleep(LOOKS_EVERY).await;
            }
        };
        tokio::select! {
            biased;
            () = given_up => {}
            done = work => return Ok(done),
        }
        self.give_up().await;
        Err(Done::GivenUp)
    }

    async fn given_back(&self, why: LoginError) -> Done {
        self.give_up().await;
        Done::NotDone(match why {
            LoginError::NoPort => Why::NoPort,
            LoginError::StrangePage => Why::Failed,
            LoginError::Expired => Why::Expired,
            LoginError::Failed(word) => why_of(word),
            LoginError::Server(why) => return not_done(why),
        })
    }

    async fn give_up(&self) {
        let _: Result<Nothing, ServerError> = self.server.ask("login-give-up", &Nothing {}).await;
    }
}

fn not_done(why: ServerError) -> Done {
    Done::NotDone(match why {
        ServerError::NoAnswer => Why::NoAnswer,
        ServerError::Strange => Why::Failed,
        ServerError::Refused(word) => why_of(word),
    })
}

fn why_of(word: String) -> Why {
    serde_json::from_value(Value::String(word)).unwrap_or(Why::Failed)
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
