use std::time::{Duration, Instant};

use bridge_accounts::book::{AccountKey, Book, System, Way};
use bridge_accounts::providers::{App, Providers};
use bridge_accounts::web::Server as Accounts;

use tokio::task::JoinHandle;

use super::*;
use crate::client::{Call, Line, Meet, Said, Server, ServerError, Web};

pub(crate) const NAME: &str = "https://ours.example";

pub(crate) struct Loses {
    web: Web,
    lost: Cell<Option<&'static str>>,
    pub(crate) is_down: Cell<bool>,
    pub(crate) heard: Rc<RefCell<Vec<String>>>,
}

impl Line for Loses {
    async fn call(&self, call: Call) -> Option<Said> {
        let path = call.path.clone();
        if self.is_down.get() {
            self.heard.borrow_mut().push(path);
            return None;
        }
        let said = self.web.call(call).await;
        self.heard.borrow_mut().push(path.clone());
        if self.lost.get().is_some_and(|lost| path == lost) {
            self.lost.set(None);
            return None;
        }
        said
    }
}

pub(crate) struct Scene {
    folders: [Folder; 2],
    pub(crate) safes: [Rc<Safe>; 2],
    shows: Rc<RefCell<[Option<String>; 2]>>,
    place: String,
    _accounts: Folder,
}

pub(crate) const RELAY_KEY: [u8; 32] = [43; 32];

pub(crate) async fn accounts_with(ids: [MachineId; 2]) -> (String, Folder) {
    accounts_at(0, ids).await
}

pub(crate) async fn accounts_at(port: u16, ids: [MachineId; 2]) -> (String, Folder) {
    let folder = Folder::new();
    let (place, _) = accounts_in(&folder, port, 1, ids).await;
    (place, folder)
}

pub(crate) async fn accounts_in(
    folder: &Folder,
    port: u16,
    account: u8,
    ids: [MachineId; 2],
) -> (String, JoinHandle<()>) {
    let mut tries = 0;
    let mut book = loop {
        match Book::open(&folder.0, AccountKey::new(&[42; 32])) {
            Ok(book) => break book,
            Err(why) => assert!(tries < 100, "the server before still has it: {why}"),
        }
        tries += 1;
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    for id in ids {
        let entered = book.enter([account; 32], *id.bytes(), Way::Browser, System::Linux, 0);
        entered.unwrap();
    }
    let app = || App {
        id: "none".to_owned(),
        secret: "none".to_owned(),
    };
    let providers = Providers::new(NAME, app(), app(), app()).unwrap();
    let accounts = Accounts::new(NAME, RELAY_KEY, providers, book, Box::new(Instant::now)).unwrap();
    let door = Accounts::door(port).await.unwrap();
    let place = format!("http://{}", door.local_addr().unwrap());
    let serving = tokio::spawn(async move { drop(accounts.serve(door).await) });
    (place, serving)
}

pub(crate) fn line_to(place: &str, lost: Option<&'static str>) -> Loses {
    Loses {
        web: Web::plain(place),
        lost: Cell::new(lost),
        is_down: Cell::default(),
        heard: Rc::default(),
    }
}

pub(crate) async fn scene(roles: [Role; 2]) -> Scene {
    let safes = roles.map(Safe::new);
    let ids = [0, 1].map(|at: usize| safes[at].identity());
    let (place, folder) = accounts_with(ids).await;
    Scene {
        folders: [Folder::new(), Folder::new()],
        safes,
        shows: Rc::default(),
        place,
        _accounts: folder,
    }
}

impl Scene {
    pub(crate) fn line(&self, lost: Option<&'static str>) -> Loses {
        line_to(&self.place, lost)
    }

    pub(crate) fn server(
        &self,
        at: usize,
        lost: Option<&'static str>,
    ) -> Server<Loses, impl Fn(&str) -> Vec<u8>> {
        let line = self.line(lost);
        let safe = Rc::clone(&self.safes[at]);
        let sign = move |text: &str| safe.sign_as_identity(text);
        Server::new(line, NAME.to_owned(), self.safes[at].identity(), sign).hurried()
    }

    async fn join(
        &self,
        at: usize,
        says: Role,
        server: &Server<Loses, impl Fn(&str) -> Vec<u8>>,
    ) -> Result<MachineId, JoinError> {
        let met = server.meet(says, || ()).await.unwrap();
        let Meet::Met { session, side, .. } = met else {
            unreachable!("{met:?}");
        };
        let person = Reader {
            shows: Rc::clone(&self.shows),
            side: at,
            refuses: false,
        };
        let now = || NOW;
        let meeting = Meeting {
            session,
            side,
            person: &person,
            now: &now,
        };
        let roster = list_of(&self.folders[at], &self.safes[at]);
        join(&roster, &mut server.wire(), &meeting).await
    }
}

#[tokio::test]
async fn two_computers_join_through_the_real_server_whatever_answer_is_lost() {
    for lost in [
        None,
        Some("/v1/join"),
        Some("/v1/join-next"),
        Some("/v1/join-send"),
        Some("/v1/nonce"),
    ] {
        let scene = scene([Role::Controls, Role::Receives]).await;
        let servers = [scene.server(0, lost), scene.server(1, lost)];
        let (a, b) = tokio::join!(
            scene.join(0, Role::Controls, &servers[0]),
            scene.join(1, Role::Receives, &servers[1]),
        );
        assert_eq!(a, Ok(scene.safes[1].identity()), "{lost:?}");
        assert_eq!(b, Ok(scene.safes[0].identity()), "{lost:?}");
        for server in &servers {
            let heard = server.line().heard.borrow();
            let joins = heard.iter().filter(|path| *path == "/v1/join").count();
            assert_eq!(joins, 1, "{lost:?}: joining again cuts what began");
        }
    }
}

#[tokio::test]
async fn one_that_says_it_only_receives_and_controls_in_its_card_shows_no_number() {
    let scene = scene([Role::Controls, Role::Controls]).await;
    let servers = [scene.server(0, None), scene.server(1, None)];
    let (a, b) = tokio::join!(
        scene.join(0, Role::Controls, &servers[0]),
        scene.join(1, Role::Receives, &servers[1]),
    );
    assert_eq!((a, b), (Err(JoinError::Cut), Err(JoinError::Cut)));
    assert_eq!(*scene.shows.borrow(), [None, None]);
}

#[tokio::test]
async fn one_outside_the_account_meets_nobody() {
    let scene = scene([Role::Controls, Role::Receives]).await;
    let outsider = Computer::new(Role::Controls);
    let (id, key) = (outsider.card().identity, &outsider.identity);
    let sign = |text: &str| key.sign(text.as_bytes()).as_ref().to_vec();
    let line = Web::plain(&scene.place);
    let server = Server::new(line, NAME.to_owned(), id, sign).hurried();
    let refused = server.meet(Role::Controls, || ()).await;
    assert_eq!(
        refused,
        Err(ServerError::Refused("notInAnAccount".to_owned()))
    );
}
