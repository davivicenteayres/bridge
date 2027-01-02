use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use tokio::time::timeout;

use super::*;
use crate::client::Short;
use crate::door::Held;
use crate::door::tests::READY;
use crate::door::{Door, People};
use crate::errands::News;
use crate::in_the_way::Asks;
use crate::joins::Asked;
use crate::login::Code;
use crate::peers::MachineId;
use crate::readiness::Ready;
use crate::roster::tests::Folder;

pub(crate) struct Paper {
    types: RefCell<VecDeque<&'static str>>,
    leaves: bool,
    pub(crate) said: RefCell<Vec<String>>,
}

impl Paper {
    pub(crate) fn that_types(types: &[&'static str]) -> Self {
        Self {
            types: RefCell::new(types.iter().copied().collect()),
            leaves: types.contains(&"leaves"),
            said: RefCell::default(),
        }
    }
}

impl Screen for Paper {
    fn say(&self, line: &str) {
        self.said.borrow_mut().push(line.to_owned());
    }

    async fn ask(&self, line: &str) -> Option<String> {
        self.say(line);
        let typed = self.types.borrow_mut().pop_front();
        match typed {
            Some("never" | "leaves") => pending().await,
            typed => typed.map(str::to_owned),
        }
    }

    async fn leaves(&self) {
        if !self.leaves {
            pending::<()>().await;
        }
        sleep(Duration::from_millis(50)).await;
    }
}

const BOTH: [Provider; 2] = [Provider::GitHub, Provider::Google];

#[derive(Clone, Copy, PartialEq, Eq)]
enum After {
    Meeting,
    Typed,
    LeavingAnyway,
    Nothing,
}

struct Fake {
    joins: RefCell<VecDeque<Done>>,
    logins: RefCell<Vec<Provider>>,
    typed: RefCell<Vec<String>>,
    ends: After,
    over: Result<bool, Why>,
    asks: Vec<Asks>,
}

impl People for Fake {
    async fn login(&self, with: Provider, shows: impl Fn(Code), _: impl Fn() -> bool) -> Done {
        self.logins.borrow_mut().push(with);
        shows(Code {
            code: "AB-CD".to_owned(),
            page: "https://github.com/login/device".to_owned(),
            life: 900,
            wait: 5,
        });
        let name = Some("Some One".to_owned());
        Done::Entered { name }
    }

    async fn join(&self, mut asked: Asked<impl Fn(News)>, is_given_up: impl Fn() -> bool) -> Done {
        let done = self.joins.borrow_mut().pop_front().unwrap();
        if done == Done::NotDone(Why::NotInAnAccount) {
            return done;
        }
        (asked.news)(News::Met {
            number: "042917".to_owned(),
            seconds_left: 300,
            with: Short {
                number: 2,
                since: 5,
                says_it_is: System::Mac,
                entered_by_code: false,
            },
        });
        if self.ends == After::Meeting {
            return done;
        }
        if self.ends != After::Typed {
            (asked.news)(News::WaitsForTheirYes);
        }
        let gone = async {
            while !is_given_up() {
                sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::select! {
            Ok(number) = asked.typed.take().unwrap() => {
                self.typed.borrow_mut().push(number);
                done
            }
            () = gone => match self.ends {
                After::Nothing => pending().await,
                After::LeavingAnyway => done,
                _ => Done::GivenUp,
            },
        }
    }

    async fn start_over(&self, seen: Option<String>) -> Result<bool, Held> {
        let was = self
            .asks
            .iter()
            .position(|it| Some(&it.seen) == seen.as_ref());
        match self.asks.get(was.map_or(0, |at| at + 1)) {
            Some(asks) => Err(Held::UntilAsked(asks.clone())),
            None => self.over.map_err(Held::Because),
        }
    }

    async fn ready(&self) -> Ready {
        READY
    }

    fn closes_to_moves(&self) -> bool {
        self.over.is_ok()
    }
}

async fn joining(joins: &[Done], types: &[&'static str], ends: After) -> (Ended, Paper, Fake) {
    let folder = Folder::new();
    fs::create_dir(&folder.0).unwrap();
    fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o700)).unwrap();
    let place: PathBuf = folder.0.join("door");
    let door = Door::open(&place).unwrap();
    let people = Fake {
        joins: RefCell::new(joins.iter().cloned().collect()),
        logins: RefCell::default(),
        typed: RefCell::default(),
        ends,
        over: Err(Why::Failed),
        asks: Vec::new(),
    };
    let paper = Paper::that_types(types);
    let both = async {
        tokio::select! {
            () = door.keep(&people) => unreachable!(),
            ended = join(&place, async || BOTH.to_vec(), &paper) => ended,
        }
    };
    let ended = timeout(Duration::from_secs(5), both).await.unwrap();
    (ended, paper, people)
}

fn joined() -> Done {
    let machine = MachineId::new([1; 32]);
    Done::Joined { machine }
}

#[tokio::test]
async fn one_command_enters_the_account_and_joins() {
    let joins = [Done::NotDone(Why::NotInAnAccount), joined()];
    let types = ["3", "github", "04291", "11 22 33"];
    let (ended, paper, people) = joining(&joins, &types, After::Typed).await;
    assert_eq!(ended, Ended::Joined);
    assert_eq!(*people.logins.borrow(), [Provider::GitHub]);
    assert_eq!(*people.typed.borrow(), ["112233"]);
    let said = paper.said.borrow().join("\n");
    let order = [
        "Falando com o servidor…",
        "AB-CD",
        "conta de Some One",
        "042917",
        "estão juntos",
    ];
    let places: Vec<usize> = order.iter().map(|it| said.find(it).unwrap()).collect();
    assert!(places.is_sorted(), "{said}");
}

#[tokio::test]
async fn it_asks_for_the_account_once_and_then_says_why_not() {
    let out = Done::NotDone(Why::NotInAnAccount);
    let (ended, _, people) = joining(&[out.clone(), out], &["1"], After::Typed).await;
    assert_eq!(ended, Ended::Not);
    assert_eq!(people.logins.borrow().len(), 1);
}

#[tokio::test]
async fn it_only_asks_which_login_when_the_server_has_both() {
    let asks = "Entrar com: 1 GitHub, 2 Google.";
    for (known, types, with, says) in [
        (&BOTH[..], &["2"][..], Some(Provider::Google), asks),
        (&BOTH[..], &[], None, asks),
        (
            &BOTH[..1],
            &[],
            Some(Provider::GitHub),
            linux_account::only_github(),
        ),
        (&[], &[], Some(Provider::GitHub), linux_account::untold()),
    ] {
        let paper = Paper::that_types(types);
        assert_eq!(provider(known, &paper).await, with);
        assert_eq!(*paper.said.borrow(), [says]);
    }
}

#[tokio::test]
async fn a_closed_input_gives_up_and_joins_nothing() {
    let (ended, paper, people) = joining(&[joined()], &[], After::Typed).await;
    assert_eq!(ended, Ended::Not);
    assert!(people.typed.borrow().is_empty());
    assert_eq!(paper.said.borrow().last().unwrap(), "Desistiu. Nada mudou.");
}

#[tokio::test]
async fn whoever_leaves_halfway_gives_up_and_the_other_is_told() {
    let (ended, paper, people) = joining(&[joined()], &["leaves"], After::Typed).await;
    assert_eq!(ended, Ended::Not);
    assert!(people.typed.borrow().is_empty());
    assert_eq!(paper.said.borrow().last().unwrap(), "Desistiu. Nada mudou.");
}

#[tokio::test]
async fn whoever_leaves_with_no_answer_is_not_held_and_hears_it_may_be_halfway() {
    let (ended, paper, _) = joining(&[joined()], &["leaves"], After::Nothing).await;
    assert_eq!(ended, Ended::Not);
    assert_eq!(*paper.said.borrow().last().unwrap(), said(Why::Incomplete));
}

#[tokio::test]
async fn whoever_leaves_when_it_was_already_done_hears_that_they_are_joined() {
    let (ended, paper, _) = joining(&[joined()], &["leaves"], After::LeavingAnyway).await;
    assert_eq!(ended, Ended::Joined);
    assert_eq!(
        *paper.said.borrow().last().unwrap(),
        linux_account::joined()
    );
}

#[tokio::test]
async fn the_end_is_said_even_with_the_person_still_to_type() {
    let wrong = Done::NotDone(Why::OtherStopped);
    let (ended, paper, _) = joining(&[wrong], &["never"], After::Meeting).await;
    assert_eq!(ended, Ended::Not);
    let last = paper.said.borrow().last().unwrap().clone();
    assert_eq!(last, said(Why::OtherStopped));
}

#[tokio::test]
async fn with_nobody_at_the_door_it_says_so() {
    let paper = Paper {
        types: RefCell::default(),
        leaves: false,
        said: RefCell::default(),
    };
    let ended = join(Path::new("/nowhere/door"), async || BOTH.to_vec(), &paper).await;
    assert_eq!(ended, Ended::Not);
    assert_eq!(paper.said.borrow().len(), 1);
}

#[tokio::test]
async fn only_a_whole_yes_starts_over() {
    for (typed, agrees) in [
        (vec!["sim"], true),
        (vec![" Sim "], true),
        (vec!["s"], false),
        (vec![""], false),
        (vec![], false),
    ] {
        let paper = Paper {
            types: RefCell::new(typed.into()),
            leaves: false,
            said: RefCell::default(),
        };
        assert_eq!(agrees_to_start_over(&paper).await, agrees);
        let said = paper.said.borrow();
        assert!(said[0].contains("As pontes deste computador caem"));
        assert_eq!(said.last().unwrap() == "Nada mudou.", !agrees);
    }
}

#[tokio::test]
async fn starting_over_says_what_is_left_to_do() {
    for over in [Ok(true), Ok(false), Err(Why::Moving)] {
        let folder = Folder::new();
        fs::create_dir(&folder.0).unwrap();
        let place = folder.0.join("door");
        let door = Door::open(&place).unwrap();
        let people = Fake {
            joins: RefCell::default(),
            logins: RefCell::default(),
            typed: RefCell::default(),
            ends: After::Meeting,
            over,
            asks: Vec::new(),
        };
        let paper = Paper {
            types: RefCell::default(),
            leaves: false,
            said: RefCell::default(),
        };
        let both = async {
            tokio::select! {
                biased;
                ended = start_over(&place, false, &paper) => ended,
                () = async { door.keep(&people).await; pending().await } => unreachable!(),
            }
        };
        let ended = timeout(Duration::from_secs(5), both).await.unwrap();
        let text = paper.said.borrow().join("\n");
        assert_eq!(ended == Ended::StartedOver, over.is_ok());
        assert_eq!(text.contains("Escolha Esquecer nele"), over.is_ok());
        assert_eq!(text.contains("ainda aparece na conta"), over == Ok(false));
        assert_eq!(text.contains("mudando de computador"), over.is_err());
    }
}

fn asks(seen: &str) -> Asks {
    Asks {
        lines: vec![format!("O agente {seen} está mudando para: Mac.")],
        seen: seen.to_owned(),
    }
}

#[tokio::test]
async fn whoever_is_halfway_is_named_and_only_a_yes_to_everyone_shown_starts_over() {
    let nobody = "--anyway";
    for (types, anyway, goes, asked, last) in [
        (vec!["s", "s"], false, true, 2, "bridge-host join"),
        (vec!["s", "n"], false, false, 2, "Nada mudou."),
        (vec!["n"], false, false, 1, "Nada mudou."),
        (vec![], false, false, 1, nobody),
        (vec![], true, true, 0, "bridge-host join"),
    ] {
        let folder = Folder::new();
        fs::create_dir(&folder.0).unwrap();
        let place = folder.0.join("door");
        let door = Door::open(&place).unwrap();
        let people = Fake {
            joins: RefCell::default(),
            logins: RefCell::default(),
            typed: RefCell::default(),
            ends: After::Meeting,
            over: Ok(true),
            asks: vec![asks("docs"), asks("loja")],
        };
        let paper = Paper::that_types(&types);
        let both = async {
            tokio::select! {
                biased;
                ended = start_over(&place, anyway, &paper) => ended,
                () = async { door.keep(&people).await; pending().await } => unreachable!(),
            }
        };
        let ended = timeout(Duration::from_secs(5), both).await.unwrap();
        let said = paper.said.borrow();
        assert_eq!(ended == Ended::StartedOver, goes, "{types:?}");
        let times = said
            .iter()
            .filter(|it| it.contains("Recomeçar mesmo assim?"));
        assert_eq!(times.count(), asked, "{types:?}");
        assert!(
            said[0].contains("docs") && said.last().unwrap().contains(last),
            "{said:?}"
        );
        assert_eq!(
            said.iter().any(|it| it.contains("loja")),
            goes || types.len() > 1
        );
    }
}
