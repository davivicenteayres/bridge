use std::cell::Cell;
use std::os::unix::fs::symlink;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use tokio::time::{Instant, sleep};

use super::*;
use crate::account::{Desk, Signs};
use crate::client::{Server, System, Web};
use crate::confirm::Role;
use crate::forgetting::notice_text;
use crate::join::tests::NOW;
use crate::joining::tests::server::{NAME as SERVER, accounts_in};
use crate::joining::tests::{Safe, list_of};
use crate::joins::Joins;
use crate::keyring::{Keyring, list_or_new};
use crate::order::Base64Bytes;
use crate::peers::MachineId;
use crate::readiness::Known;
use crate::roster::tests::Folder;
use crate::roster::{Keys, Roster};
use crate::starting_again::{Again, start_again};

pub(crate) const READY: Ready = Ready {
    claude: Known::Yes,
    account: Known::No,
    presets: Known::Yes,
    answers: Known::NotSeen,
};
const SOON: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(crate) struct Fake {
    ended: RefCell<Vec<String>>,
    going: Cell<usize>,
    is_moving: Cell<bool>,
    is_asking: Cell<bool>,
}

impl Fake {
    async fn until(
        &self,
        is_given_up: impl Fn() -> bool,
        more: impl Future<Output = Done>,
    ) -> Done {
        self.going.set(self.going.get() + 1);
        let gone = async {
            while !is_given_up() {
                sleep(Duration::from_millis(5)).await;
            }
            Done::GivenUp
        };
        let done = tokio::select! {
            done = gone => done,
            done = more => done,
        };
        self.going.set(self.going.get() - 1);
        self.ended.borrow_mut().push(format!("{done:?}"));
        done
    }
}

fn code() -> Code {
    Code {
        code: "AB-CD".to_owned(),
        page: "https://github.com/login/device".to_owned(),
        life: 900,
        wait: 5,
    }
}

fn with() -> Short {
    Short {
        number: 2,
        since: 5,
        says_it_is: System::Mac,
        entered_by_code: false,
    }
}

impl People for Fake {
    async fn login(
        &self,
        _: Provider,
        shows: impl Fn(Code),
        is_given_up: impl Fn() -> bool,
    ) -> Done {
        shows(code());
        self.until(is_given_up, std::future::pending()).await
    }

    async fn join(&self, mut asked: Asked<impl Fn(News)>, is_given_up: impl Fn() -> bool) -> Done {
        (asked.news)(News::OpenPage { url: String::new() });
        (asked.news)(News::WaitsForOther);
        (asked.news)(News::Met {
            number: "042917".to_owned(),
            seconds_left: 300,
            with: with(),
        });
        let typed = asked.typed.take().unwrap();
        let types = async {
            let Ok(number) = typed.await else {
                return std::future::pending().await;
            };
            Done::Entered { name: Some(number) }
        };
        self.until(is_given_up, types).await
    }

    async fn start_over(&self, seen: Option<String>) -> Result<bool, Held> {
        let may_go = !self.is_moving.get() || seen.is_some_and(|it| it == asks().seen);
        may_go.then_some(true).ok_or_else(|| {
            if self.is_asking.get() {
                Held::UntilAsked(asks())
            } else {
                Held::Because(Why::Moving)
            }
        })
    }

    async fn ready(&self) -> Ready {
        READY
    }

    fn closes_to_moves(&self) -> bool {
        !self.is_moving.get()
    }
}

struct Room {
    folder: Folder,
    place: PathBuf,
    door: Door,
    people: Fake,
}

fn room() -> Room {
    let folder = Folder::new();
    fs::create_dir(&folder.0).unwrap();
    fs::set_permissions(&folder.0, fs::Permissions::from_mode(0o700)).unwrap();
    let place = place_in(&folder.0).unwrap();
    let door = Door::open(&place).unwrap();
    Room {
        folder,
        place,
        door,
        people: Fake::default(),
    }
}

impl Room {
    async fn during(&self, person: impl Future<Output = ()>) {
        self.during_for(us(), person).await;
    }

    async fn during_for(&self, whom: u32, person: impl Future<Output = ()>) {
        let both = async {
            tokio::select! {
                () = self.door.keep_for(whom, &self.people) => unreachable!(),
                () = person => {}
            }
        };
        timeout(SOON, both).await.unwrap();
    }

    async fn ends(&self, how: &str) {
        while self.people.going.get() > 0 || self.people.ended.borrow().is_empty() {
            sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(*self.people.ended.borrow(), [how]);
    }
}

#[tokio::test]
async fn a_join_by_the_door_shows_the_number_and_carries_the_typed_one() {
    let room = room();
    room.during(async {
        let mut knock = Knock::at(&room.place).await.unwrap();
        assert!(knock.say(&Says::Join).await);
        assert_eq!(knock.hear().await, Some(Tells::WaitsForOther));
        let met = Tells::Met {
            number: "042917".to_owned(),
            seconds_left: 300,
            with: with(),
        };
        assert_eq!(knock.hear().await, Some(met));
        assert!(knock.say(&Says::Number("111111".to_owned())).await);
        let name = Some("111111".to_owned());
        let ended = Tells::Ended(Done::Entered { name });
        assert_eq!(knock.hear().await, Some(ended));
        assert_eq!(knock.hear().await, None);
    })
    .await;
}

#[tokio::test]
async fn who_leaves_or_gives_up_ends_only_what_it_asked() {
    for leaves in [true, false] {
        let room = room();
        room.during(async {
            let mut knock = Knock::at(&room.place).await.unwrap();
            let with = Provider::GitHub;
            assert!(knock.say(&Says::Login { with }).await);
            assert_eq!(knock.hear().await, Some(Tells::Code(code())));
            if leaves {
                drop(knock);
            } else {
                assert!(knock.say(&Says::GivesUp).await);
                let ended = Some(Tells::Ended(Done::GivenUp));
                assert_eq!(knock.hear().await, ended);
            }
            room.ends("GivenUp").await;
            let mut next = loop {
                if let Ok(next) = Knock::at(&room.place).await {
                    break next;
                }
            };
            assert!(next.say(&Says::Join).await);
            assert_eq!(next.hear().await, Some(Tells::WaitsForOther));
        })
        .await;
    }
}

#[tokio::test]
async fn one_at_a_time_and_the_second_is_told() {
    let room = room();
    room.during(async {
        let mut first = Knock::at(&room.place).await.unwrap();
        assert!(first.say(&Says::Join).await);
        assert_eq!(first.hear().await, Some(Tells::WaitsForOther));
        let why = loop {
            match Knock::at(&room.place).await.err() {
                Some(NoAnswer::NobodyThere) if cfg!(target_os = "macos") => {}
                why => break why,
            }
        };
        assert_eq!(why, Some(NoAnswer::Busy));
        assert_eq!(room.people.going.get(), 1);
    })
    .await;
}

#[tokio::test]
async fn only_what_a_person_does_at_the_terminal_passes() {
    let long = format!(r#"{{"number":"{}"}}"#, "1".repeat(20_000));
    for line in [
        r#""startAgain""#,
        r#""switchAccount""#,
        r#""account""#,
        r#""logout""#,
        r#"{"forget":{"machine":"01"}}"#,
        r#"{"wants":{"errand":1,"what":"startAgain"}}"#,
        r#"{"deleteAccount":{"with":"github"}}"#,
        r#"{"login":{"with":"github","more":1}}"#,
        r#"{"number":"111111"}"#,
        r#""givesUp""#,
        "",
        long.as_str(),
    ] {
        let room = room();
        room.during(async {
            let mut knock = Knock::at(&room.place).await.unwrap();
            drop(knock.to.write_all(format!("{line}\n").as_bytes()).await);
            assert_eq!(knock.hear().await, None);
        })
        .await;
        assert!(room.people.ended.borrow().is_empty());
        assert_eq!(room.people.going.get(), 0);
    }
}

#[tokio::test]
async fn each_side_checks_with_the_system_who_the_other_is() {
    let another = us() + 1;
    let first = room();
    first
        .during_for(another, async {
            let refused = Knock::at(&first.place).await;
            assert_eq!(refused.err(), Some(NoAnswer::NobodyThere));
        })
        .await;
    let second = room();
    second
        .during(async {
            let refused = Knock::by(&second.place, another).await;
            assert_eq!(refused.err(), Some(NoAnswer::NotUs));
        })
        .await;
}

#[tokio::test(start_paused = true)]
async fn one_that_says_nothing_does_not_keep_the_door() {
    let room = room();
    let person = async {
        let _silent = UnixStream::connect(&room.place).await.unwrap();
        let start = Instant::now();
        loop {
            if let Ok(mut knock) = Knock::at(&room.place).await {
                assert!(knock.say(&Says::Join).await);
                assert_eq!(knock.hear().await, Some(Tells::WaitsForOther));
                break;
            }
            sleep(Duration::from_millis(100)).await;
        }
        assert!(start.elapsed() < FIRST_WORD * 2);
    };
    tokio::select! {
        () = room.door.keep(&room.people) => unreachable!(),
        () = person => {}
    }
}

#[test]
fn only_a_folder_of_ours_that_nobody_else_enters_will_do() {
    let folder = Folder::new();
    assert_eq!(place_in(&folder.0), Err(NoPlace::NotSet));
    assert_eq!(place_in(Path::new("run/user")), Err(NoPlace::NotSet));
    fs::create_dir(&folder.0).unwrap();
    for (mode, wanted) in [
        (0o755, Err(NoPlace::NotOnlyOurs)),
        (0o710, Err(NoPlace::NotOnlyOurs)),
        (0o777, Err(NoPlace::NotOnlyOurs)),
        (0o700, Ok(folder.0.join(NAME))),
    ] {
        fs::set_permissions(&folder.0, fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(place_in(&folder.0), wanted);
    }
    let link = folder.0.join("link");
    symlink(&folder.0, &link).unwrap();
    assert_eq!(place_in(&link), Err(NoPlace::NotOnlyOurs));
}

#[tokio::test]
async fn the_door_is_only_ours_and_goes_when_it_closes() {
    let room = room();
    let facts = fs::metadata(&room.place).unwrap();
    assert_eq!(facts.mode() & 0o777, 0o600);
    let Room {
        folder,
        place,
        door,
        ..
    } = room;
    drop(door);
    assert!(!place.exists());
    fs::write(&place, "left by one that was killed").unwrap();
    let again = Door::open(&place).unwrap();
    assert!(Knock::at(&place).await.is_err());
    drop(again);
    drop(folder);
}

#[tokio::test]
async fn starting_over_closes_the_door_only_when_it_is_done() {
    let room = room();
    room.people.is_moving.set(true);
    let person = async {
        let mut knock = Knock::at(&room.place).await.unwrap();
        assert!(knock.say(&Says::StartOver).await);
        let refused = Tells::Ended(Done::NotDone(Why::Moving));
        assert_eq!(knock.hear().await, Some(refused));
        room.people.is_asking.set(true);
        let mut asked = loop {
            if let Ok(asked) = Knock::at(&room.place).await {
                break asked;
            }
        };
        let another = "another".to_owned();
        assert!(asked.say(&Says::StartOverAnyway { seen: another }).await);
        assert_eq!(asked.hear().await, Some(Tells::AsksFirst(asks())));
        let mut next = loop {
            if let Ok(next) = Knock::at(&room.place).await {
                break next;
            }
        };
        let seen = asks().seen;
        assert!(next.say(&Says::StartOverAnyway { seen }).await);
        next.hear().await
    };
    let both = async { tokio::join!(room.door.keep(&room.people), person).1 };
    let ended = timeout(SOON, both).await.unwrap();
    assert_eq!(ended, Some(Tells::StartedOver { has_left: true }));
}

type Kept = Arc<Mutex<Roster<Keyring>>>;

fn linux_at(place: &str, folder: &Folder) -> (Here, Kept, MachineId) {
    let list = list_or_new(&folder.0, None, NOW).unwrap();
    let secret = list.keys().secret().clone();
    let id = list.keys().identity();
    let list = Arc::new(Mutex::new(list));
    let server = || {
        let secret = secret.clone();
        let signs: Signs = Box::new(move |text| secret.sign(text.as_bytes()).to_bytes().to_vec());
        Server::new(Web::plain(place), SERVER.to_owned(), id, signs)
    };
    let starting = Arc::clone(&list);
    let here = Here {
        account: Desk::new(server(), None, None),
        joins: Joins {
            server: server(),
            list: Arc::clone(&list),
            expects: Box::new(|_| ()),
            inside: None,
            is_moving: Box::new(|_| false),
            now: || NOW,
            one: tokio::sync::Mutex::new(()),
            bell: Default::default(),
        },
        entered: Arc::default(),
        about: None,
        inside: None,
        closes: Box::new(|| true),
        looks: Box::new(|| Box::pin(async { READY })),
        vouches: None,
        asks_first: Box::new(|| None),
        starts_over: Box::new(move |_| {
            let list = Arc::clone(&starting);
            Box::pin(async move {
                start_again(
                    &mut list.lock().unwrap(),
                    Again::SwitchesAccount,
                    &|_: &_| Some(Vec::new()),
                )
            })
        }),
    };
    (here, list, id)
}

async fn joins_through_the_door(linux: &Here, place: &str, safe: &Rc<Safe>) -> [Done; 2] {
    let (room, there) = (room(), Folder::new());
    let secret = safe.secret_for_tests();
    let signs: Signs = Box::new(move |text| secret.sign(text.as_bytes()).to_bytes().to_vec());
    let mac = Joins {
        server: Server::new(Web::plain(place), SERVER.to_owned(), safe.identity(), signs),
        list: Rc::new(list_of(&there, safe)),
        expects: Box::new(|_| ()),
        inside: None,
        is_moving: Box::new(|_| false),
        now: || NOW,
        one: tokio::sync::Mutex::new(()),
        bell: Default::default(),
    };
    let (shows, mut shown) = mpsc::unbounded_channel();
    let (types, typed) = oneshot::channel();
    let asked = Asked {
        errand: 1,
        news: move |what| {
            if let News::Met { number, .. } = what {
                shows.send(number).unwrap();
            }
        },
        typed: Some(typed),
    };
    let person = async {
        let mut knock = Knock::at(&room.place).await.unwrap();
        assert!(knock.say(&Says::Join).await);
        let here = loop {
            if let Tells::Met { number, .. } = knock.hear().await.unwrap() {
                break number;
            }
        };
        types.send(here).unwrap();
        let number = shown.recv().await.unwrap();
        assert!(knock.say(&Says::Number(number)).await);
        loop {
            if let Tells::Ended(done) = knock.hear().await.unwrap() {
                break done;
            }
        }
    };
    let both = async {
        tokio::select! {
            () = room.door.keep(linux) => unreachable!(),
            (here, there) = async { tokio::join!(person, mac.join(asked, || false)) } => [here, there],
        }
    };
    timeout(Duration::from_secs(20), both).await.unwrap()
}

#[tokio::test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "only a Linux joins with its own keys"
)]
async fn a_linux_joins_starts_over_and_joins_again_forgotten_or_in_another_account() {
    for was_forgotten in [true, false] {
        let (folder, accounts) = (Folder::new(), fake_accounts::Fake::new(SERVER).unwrap());
        let safes = [Safe::new(Role::Controls), Safe::new(Role::Controls)];
        let first = list_or_new(&folder.0, None, NOW).unwrap().keys().identity();
        let mac = safes[0].identity();
        let (place, serving) = accounts_in(&accounts, 0, 1, [first, mac]).await;
        let (linux, list, old) = linux_at(&place, &folder);
        assert_eq!(first, old);
        let joined = joins_through_the_door(&linux, &place, &safes[0]).await;
        let both = [mac, old].map(|machine| Done::Joined { machine });
        assert_eq!(joined, both);
        if was_forgotten {
            let mut list = list.lock().unwrap();
            let said = list.transcript_of(mac).unwrap();
            list.met(mac, &said, NOW).unwrap();
            let signed = safes[0].sign_list(&notice_text(mac, old)).unwrap();
            let signature = Base64Bytes(signed.try_into().unwrap());
            list.was_forgotten_by(mac, signature, None).unwrap();
        }
        let room = room();
        let person = async {
            let mut knock = Knock::at(&room.place).await.unwrap();
            assert!(knock.say(&Says::StartOver).await);
            knock.hear().await
        };
        let ((), ended) = tokio::join!(room.door.keep(&linux), person);
        assert_eq!(ended, Some(Tells::StartedOver { has_left: true }));
        drop((linux, list));
        let new = list_or_new(&folder.0, None, NOW).unwrap();
        assert!(!new.has_bridges() && new.forgotten_by().next().is_none());
        let id = new.keys().identity();
        assert_ne!(id, old);
        drop(new);
        let (account, safe) = if was_forgotten {
            (1, &safes[0])
        } else {
            (2, &safes[1])
        };
        let machine = safe.identity();
        serving.abort();
        let (place, _) = accounts_in(&accounts, 0, account, [id, machine]).await;
        let (linux, _list, _) = linux_at(&place, &folder);
        let joined = joins_through_the_door(&linux, &place, safe).await;
        assert_eq!(
            joined,
            [machine, id].map(|machine| Done::Joined { machine })
        );
    }
}

#[tokio::test]
async fn whoever_updates_is_told_if_it_closed_or_one_is_moving() {
    for is_moving in [false, true] {
        let room = room();
        room.people.is_moving.set(is_moving);
        let asks = async {
            let mut knock = Knock::at(&room.place).await.unwrap();
            assert!(knock.say(&Says::Updates).await);
            knock.hear().await
        };
        let told = tokio::select! {
            told = asks => told,
            () = room.door.keep(&room.people) => None,
        };
        let expected = if is_moving {
            Tells::Moving
        } else {
            Tells::Closed
        };
        assert_eq!(told, Some(expected));
    }
}

fn asks() -> Asks {
    Asks {
        lines: vec!["O agente docs está mudando para: Mac.".to_owned()],
        seen: "docs".to_owned(),
    }
}
