use std::cell::Cell;
use std::os::unix::fs::symlink;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use tokio::time::{Instant, sleep};

use super::*;
use crate::account::{Desk, Signs};
use crate::client::{Server, System, Web};
use crate::confirm::Role;
use crate::join::tests::NOW;
use crate::joining::tests::server::{NAME as SERVER, accounts_with};
use crate::joining::tests::{Safe, list_of};
use crate::joins::Joins;
use crate::keyring::list_or_new;
use crate::peers::MachineId;
use crate::roster::tests::Folder;

const SOON: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Fake {
    ended: RefCell<Vec<String>>,
    going: Cell<usize>,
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
        let second = Knock::at(&room.place).await;
        assert_eq!(second.err(), Some(NoAnswer::Busy));
        assert_eq!(room.people.going.get(), 1);
    })
    .await;
}

#[tokio::test]
async fn only_what_a_person_does_at_the_terminal_passes() {
    let long = format!(r#"{{"number":"{}"}}"#, "1".repeat(20_000));
    for line in [
        r#""startAgain""#,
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
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "only a Linux joins with its own keys"
)]
async fn a_linux_joins_a_controller_through_the_door_and_the_real_server() {
    let room = room();
    let (here, there) = (Folder::new(), Folder::new());
    let list = list_or_new(&here.0, None, NOW).unwrap();
    let safe = Safe::new(Role::Controls);
    let secrets = [list.keys().secret().clone(), safe.secret_for_tests()];
    let ids = secrets.each_ref().map(|it| *it.public().as_bytes());
    let ids = ids.map(MachineId::new);
    let (place, _accounts) = accounts_with(ids).await;
    let server = |at: usize| {
        let secret = secrets[at].clone();
        let signs: Signs = Box::new(move |text| secret.sign(text.as_bytes()).to_bytes().to_vec());
        Server::new(Web::plain(&place), SERVER.to_owned(), ids[at], signs)
    };
    let expected = Arc::new(Mutex::new(Vec::new()));
    let expects = Arc::clone(&expected);
    let linux = Here {
        account: Desk::new(server(0)),
        joins: Joins {
            server: server(0),
            list: Arc::new(Mutex::new(list)),
            expects: Box::new(move |machine| expects.lock().unwrap().push(machine)),
            is_moving: Box::new(|_| false),
            now: || NOW,
            one: tokio::sync::Mutex::new(()),
        },
        entered: Arc::default(),
    };
    let mac = Joins {
        server: server(1),
        list: Rc::new(list_of(&there, &safe)),
        expects: Box::new(|_| ()),
        is_moving: Box::new(|_| false),
        now: || NOW,
        one: tokio::sync::Mutex::new(()),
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
            () = room.door.keep(&linux) => unreachable!(),
            ends = async { tokio::join!(person, mac.join(asked, || false)) } => ends,
        }
    };
    let ends = timeout(Duration::from_secs(20), both).await.unwrap();
    let [linux, mac] = ids;
    assert_eq!(
        ends,
        (
            Done::Joined { machine: mac },
            Done::Joined { machine: linux }
        )
    );
    assert_eq!(*expected.lock().unwrap(), [mac]);
}
