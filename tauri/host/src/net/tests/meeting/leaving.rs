use std::rc::Rc;
use std::task::{Context, Waker};

use bridge_accounts::book::{AccountKey, Book as Accounts, System, Way};
use tokio::time::timeout;

use super::touching::{touch, until};
use super::visiting::visits;
use super::*;
use crate::account::{Done, Signs};
use crate::client::Server;
use crate::inside::{Inside, Standing, Word};
use crate::joining::tests::server::{NAME, accounts_in, accounts_with, line_to};
use crate::joins::{Asked, Joins};
use crate::visits::How;

const SOON: Duration = Duration::from_secs(20);
const DAY: u64 = 24 * 60 * 60;
const ONE: &str = "one";

fn inside_with(side: &Side, clock: &Arc<AtomicU64>) -> Arc<Inside> {
    let seconds = Arc::clone(clock);
    Inside::at(
        &side.folder.0,
        side.keys.identity(),
        Box::new(move || seconds.load(Ordering::Relaxed)),
        Arc::clone(&side.host),
        side.bridges.clone(),
    )
}

async fn enters(inside: &Inside, account: &str) {
    inside.entered(Some(account.to_owned())).await;
}

async fn met() -> ([Side; 2], [Arc<Inside>; 2], Arc<AtomicU64>) {
    let Pair { sides, clock } = pair(true).await;
    sides[0].goes_to_meet(&sides[1]).await.unwrap();
    let insides = [0, 1].map(|at: usize| inside_with(&sides[at], &clock));
    for inside in &insides {
        enters(inside, ONE).await;
    }
    (sides, insides, clock)
}

async fn is_apart([a, b]: &[Side; 2]) {
    for (here, there) in [(a, b), (b, a)] {
        let said = here.sees(there).await;
        assert!(said.is_err() && said != Err(CallError::Forgotten));
    }
}

async fn is_together([a, b]: &[Side; 2]) {
    for (here, there) in [(a, b), (b, a)] {
        assert!(matches!(here.sees(there).await, Ok(Answer::Seen(_))));
    }
}

fn unix_now() -> u64 {
    UNIX_EPOCH.elapsed().unwrap().as_secs()
}

pub(super) fn ends_the_account_of(folder: &Folder, ids: [MachineId; 2]) {
    let mut accounts = Accounts::open(&folder.0, AccountKey::new(&[42; 32])).unwrap();
    for id in ids {
        let entered = accounts.enter([1; 32], *id.bytes(), Way::Browser, System::Linux, 0);
        entered.unwrap();
    }
    accounts.delete([1; 32], unix_now()).unwrap();
}

async fn both_ask([a, b]: &[Side; 2], insides: &[Arc<Inside>; 2], place: &str) {
    let (mut of_a, mut of_b) = (touch(a, place, None), touch(b, place, None));
    of_a.inside = Some(Arc::clone(&insides[0]));
    of_b.inside = Some(Arc::clone(&insides[1]));
    let told = timeout(SOON, async {
        tokio::select! {
            () = of_a.keep(|_| ()) => {}
            () = of_b.keep(|_| ()) => {}
            () = until(|| insides.iter().all(|it| it.standing() != Standing::Fine)) => {}
        }
    });
    assert!(told.await.is_ok());
}

#[tokio::test]
async fn a_deleted_account_cuts_both_sides_even_the_open_lines_and_the_same_one_brings_them_back() {
    let (sides, insides, clock) = met().await;
    let ids = [0, 1].map(|at: usize| sides[at].keys.identity());
    let said = sides[0].host.transcript_for_tests(ids[1]);
    let to_b = Caller::meet(&sides[0].endpoint, sides[1].address.clone(), &[], said).await;
    let to_a = Caller::meet(&sides[1].endpoint, sides[0].address.clone(), &[], said).await;
    let (to_b, to_a) = (to_b.unwrap(), to_a.unwrap());
    assert!(to_b.see(&sides[0].keys).await.is_ok() && to_a.see(&sides[1].keys).await.is_ok());
    let folder = Folder::new();
    ends_the_account_of(&folder, ids);
    let others = [[8; 32], [9; 32]].map(MachineId::new);
    let (place, _serving) = accounts_in(&folder, 0, 2, others).await;
    both_ask(&sides, &insides, &place).await;
    assert_eq!(
        [0, 1].map(|at: usize| insides[at].standing()),
        [Standing::Cut; 2]
    );
    assert!(to_b.see(&sides[0].keys).await.is_err() && to_a.see(&sides[1].keys).await.is_err());
    is_apart(&sides).await;
    for side in &sides {
        side.host.closes(false);
        side.bridges.close(false);
    }
    let opened_again = [0, 1].map(|at: usize| inside_with(&sides[at], &clock));
    let still = opened_again.iter().all(|it| it.standing() == Standing::Cut);
    assert!(still, "written on the disk, with no server at all");
    is_apart(&sides).await;
    for inside in &opened_again {
        enters(inside, ONE).await;
    }
    is_together(&sides).await;
}

#[tokio::test]
async fn one_that_leaves_neither_calls_nor_answers_and_the_other_stays() {
    let (sides, insides, _) = met().await;
    let seen = visits(&sides[0]);
    let there = sides[1].keys.identity();
    assert!(seen.addresses.put(there, sides[1].address.clone()));
    seen.until(&[How::Direct]).await;
    insides[0].left();
    seen.until(&[How::Direct, How::None]).await;
    is_apart(&sides).await;
    assert_eq!(insides[0].standing(), Standing::Cut);
    assert_eq!(insides[1].standing(), Standing::Fine);
    assert!(sides[1].has(&sides[0]) && !sides[0].has(&sides[1]));
    assert!(sides[1].bridges.of(sides[0].keys.identity()).is_some());
    enters(&insides[0], ONE).await;
    is_together(&sides).await;
}

#[tokio::test]
async fn a_server_that_knows_nobody_cuts_nobody() {
    let (sides, insides, _) = met().await;
    let others = [[8; 32], [9; 32]].map(MachineId::new);
    let (place, _folder) = accounts_with(others).await;
    both_ask(&sides, &insides, &place).await;
    for inside in &insides {
        assert_eq!(inside.standing(), Standing::LoosensAt(NOW + 7 * DAY));
    }
    is_together(&sides).await;
}

#[tokio::test]
async fn seven_days_of_not_knowing_cut_and_only_being_known_forgives_them() {
    let (sides, [inside, _], clock) = met().await;
    let hears = async |inside: &Inside, day: u64, word| {
        clock.store(NOW + day * DAY, Ordering::Relaxed);
        inside.heard(inside.login(), word, None).await;
        inside.standing()
    };
    hears(&inside, 0, Word::Unknown).await;
    let loosens = Standing::LoosensAt(NOW + 7 * DAY);
    assert_eq!(hears(&inside, 6, Word::Unknown).await, loosens);
    assert_eq!(hears(&inside, 6, Word::Known).await, Standing::Fine);
    let loosens = Standing::LoosensAt(NOW + 13 * DAY);
    assert_eq!(hears(&inside, 6, Word::Unknown).await, loosens);
    let inside = inside_with(&sides[0], &clock);
    assert_eq!(inside.standing(), loosens, "opening again forgives nothing");
    clock.store(NOW + 30 * DAY, Ordering::Relaxed);
    assert_eq!(inside.standing(), loosens, "nobody said it again");
    is_together(&sides).await;
    assert_eq!(hears(&inside, 30, Word::Unknown).await, Standing::Cut);
    is_apart(&sides).await;
    assert!(inside.asks_the_server());
    assert_eq!(hears(&inside, 31, Word::Known).await, Standing::Fine);
    is_together(&sides).await;
}

#[tokio::test]
async fn a_clock_that_goes_back_does_not_make_it_longer() {
    let (_sides, [inside, _], clock) = met().await;
    let hears = async |day: u64| {
        clock.store(NOW + day * DAY, Ordering::Relaxed);
        inside.heard(inside.login(), Word::Unknown, None).await;
        inside.standing()
    };
    hears(100).await;
    hears(104).await;
    assert_eq!(hears(1).await, Standing::LoosensAt(NOW + 4 * DAY));
    assert_eq!(hears(4).await, Standing::Cut);
}

#[tokio::test]
async fn hours_that_add_up_little_by_little_are_counted() {
    let (_sides, [inside, _], clock) = met().await;
    for minutes in (0..7 * 24 * 60).step_by(5) {
        clock.store(NOW + minutes * 60, Ordering::Relaxed);
        inside.heard(inside.login(), Word::Unknown, None).await;
        assert_ne!(inside.standing(), Standing::Cut, "{minutes}");
    }
    clock.store(NOW + 7 * DAY, Ordering::Relaxed);
    inside.heard(inside.login(), Word::Unknown, None).await;
    assert_eq!(inside.standing(), Standing::Cut);
}

#[tokio::test]
async fn another_account_does_not_wake_the_bridges_of_the_one_before() {
    let (sides, [inside, _], clock) = met().await;
    inside.ended();
    enters(&inside, "two").await;
    assert_eq!(inside.standing(), Standing::AnotherAccount);
    assert!(inside.is_of_another_account() && !inside.asks_the_server());
    inside.heard(inside.login(), Word::Known, None).await;
    is_apart(&sides).await;
    let inside = inside_with(&sides[0], &clock);
    assert_eq!(inside.standing(), Standing::AnotherAccount);
    inside.left();
    enters(&inside, ONE).await;
    is_together(&sides).await;
    enters(&inside, "two").await;
    is_apart(&sides).await;
    inside.left();
    sides[0]
        .host
        .leave(sides[1].keys.identity(), Leaving::TakenOut)
        .await;
    enters(&inside, "two").await;
    assert_eq!(
        inside.standing(),
        Standing::Fine,
        "no bridge of the other one is left"
    );
}

#[tokio::test]
async fn an_answer_from_before_the_login_cuts_nothing() {
    let (sides, [inside, _], _) = met().await;
    let before = inside.login();
    inside.ended();
    enters(&inside, ONE).await;
    inside.heard(before, Word::Ended, None).await;
    assert_eq!(inside.standing(), Standing::Fine);
    is_together(&sides).await;
    inside.left();
    inside.heard(inside.login(), Word::Known, None).await;
    assert_eq!(
        inside.standing(),
        Standing::Cut,
        "only the person enters again"
    );
}

#[tokio::test]
async fn what_the_disk_did_not_keep_cuts_anyway_and_is_written_later() {
    let (sides, [inside, _], clock) = met().await;
    let blocks = sides[0].folder.0.join("account.json.next");
    std::fs::create_dir(&blocks).unwrap();
    inside.ended();
    is_apart(&sides).await;
    let opened_again = inside_with(&sides[0], &clock).standing();
    assert_eq!(opened_again, Standing::Fine, "it could not be written");
    std::fs::remove_dir(&blocks).unwrap();
    inside.keeps().await;
    let opened_again = inside_with(&sides[0], &clock).standing();
    assert_eq!(opened_again, Standing::Cut);
}

struct NeverAnswers(Arc<Notify>);

impl Confirmer for NeverAnswers {
    async fn confirm(&self, _what: &ToConfirm) -> Result<Vec<u8>, NoYes> {
        self.0.notify_one();
        std::future::pending().await
    }
}

#[tokio::test]
async fn an_order_begun_when_it_leaves_is_not_sent_and_the_bridge_is_not_said_to_be_forgotten() {
    let (sides, [inside, _], _) = met().await;
    let [a, b] = &sides;
    let there = b.keys.identity();
    let bridged = a.bridges.of(there).unwrap();
    let is_asked = Arc::new(Notify::new());
    let road = Road::new(
        a.endpoint.clone(),
        b.address.clone(),
        Vec::new(),
        bridged.there,
        a.keys.clone(),
        NeverAnswers(Arc::clone(&is_asked)),
    );
    let road = road.of_bridge(a.bridges.clone(), bridged.exchange);
    let leaves = async {
        is_asked.notified().await;
        inside.left();
    };
    let ordered = async { tokio::join!(road.order(Action::Stop, "", &|| false), leaves).0 };
    let ordered = timeout(SOON, ordered).await.unwrap();
    assert_eq!(ordered, Err(Lost::NeverSent));
    let following = crate::hands::Following::Have {
        crossing: CrossingId::new(&"a".repeat(32)).unwrap(),
    };
    let followed = crate::hands::Far::follow(&road, &following).await;
    assert_eq!(
        followed,
        Err(Lost::Line),
        "a crossing waits, and is not given up"
    );
    assert!(!a.bridges.has_shut_us_out(there));
}

#[tokio::test]
async fn nobody_joins_while_the_bridges_are_of_another_account() {
    let (sides, [inside, _], _) = met().await;
    let secret = sides[0].endpoint.secret_key().clone();
    let signs: Signs = Box::new(move |text| secret.sign(text.as_bytes()).to_bytes().to_vec());
    let line = line_to("http://127.0.0.1:9", None);
    let heard = Rc::clone(&line.heard);
    let joins = Joins {
        server: Server::new(line, NAME.to_owned(), sides[0].keys.identity(), signs),
        list: Arc::clone(&sides[0].list),
        expects: Box::new(|_| ()),
        inside: Some(Arc::clone(&inside)),
        is_moving: Box::new(|_| false),
        now: || NOW,
        one: tokio::sync::Mutex::new(()),
        bell: Default::default(),
    };
    let join = async || {
        let asked = Asked {
            errand: 1,
            news: |_| (),
            typed: None,
        };
        timeout(SOON, joins.join(asked, || false)).await
    };
    enters(&inside, "two").await;
    let refused = join().await.unwrap();
    assert_eq!(refused, Done::NotDone(crate::account::Why::AnotherAccount));
    assert!(heard.borrow().is_empty());
    let there = sides[1].keys.identity();
    assert!(sides[0].host.leave(there, Leaving::Forgotten).await);
    drop(join().await);
    assert!(
        !heard.borrow().is_empty(),
        "no computer of the other is left"
    );
}

#[tokio::test]
async fn once_the_last_computer_of_the_other_account_is_forgotten_this_one_is_free() {
    let (sides, [inside, _], clock) = met().await;
    enters(&inside, "two").await;
    inside.keeps().await;
    assert_eq!(inside.standing(), Standing::AnotherAccount);
    let there = sides[1].keys.identity();
    assert!(sides[0].host.leave(there, Leaving::Forgotten).await);
    inside.keeps().await;
    assert_eq!(inside.standing(), Standing::Fine);
    let kept = std::fs::read_to_string(sides[0].folder.0.join("account.json")).unwrap();
    assert!(kept.contains(r#""account":"two""#) && !kept.contains(ONE));
    let inside = inside_with(&sides[0], &clock);
    assert_eq!(inside.standing(), Standing::Fine);
}

#[tokio::test]
async fn a_file_nobody_can_read_closes_until_the_server_knows_it_again() {
    let (sides, [inside, _], clock) = met().await;
    inside.left();
    std::fs::write(sides[0].folder.0.join("account.json"), b"{").unwrap();
    sides[0].host.closes(false);
    let inside = inside_with(&sides[0], &clock);
    assert_eq!(inside.standing(), Standing::Cut);
    is_apart(&sides).await;
    inside.heard(inside.login(), Word::Unknown, None).await;
    assert_eq!(inside.standing(), Standing::Cut, "not seven days more");
    let account = Some(ONE.to_owned());
    inside.heard(inside.login(), Word::Known, account).await;
    is_together(&sides).await;
    inside.left();
    enters(&inside, ONE).await;
    assert_eq!(
        inside.standing(),
        Standing::Fine,
        "the server said whose it is"
    );
}

#[tokio::test]
async fn a_server_that_says_another_account_does_not_open_the_bridges_of_this_one() {
    let (sides, [inside, _], _) = met().await;
    let account = Some("two".to_owned());
    inside.heard(inside.login(), Word::Known, account).await;
    assert_eq!(inside.standing(), Standing::AnotherAccount);
    is_apart(&sides).await;
}

#[tokio::test]
async fn an_answer_still_being_weighed_does_not_undo_what_the_person_did_meanwhile() {
    let (sides, [inside, _], _) = met().await;
    for comes_back in [false, true] {
        enters(&inside, ONE).await;
        let account = Some("two".to_owned());
        let mut heard = Box::pin(inside.heard(inside.login(), Word::Known, account));
        {
            let _busy = sides[0].list.lock().unwrap();
            let mut waker = Context::from_waker(Waker::noop());
            assert!(heard.as_mut().poll(&mut waker).is_pending());
        }
        inside.left();
        if comes_back {
            enters(&inside, ONE).await;
        }
        heard.await;
        let stays = [Standing::Cut, Standing::Fine][usize::from(comes_back)];
        assert_eq!(inside.standing(), stays);
    }
}

#[test]
fn closed_nobody_knocks_nor_is_called_not_even_one_that_is_awaited() {
    let guests = Guests::new([MachineId::new([1; 32])]);
    let [bridged, awaited, called, out] = [1, 2, 3, 4].map(|it| MachineId::new([it; 32]));
    guests.expect(awaited);
    guests.only_these_are_called([called]);
    guests.only_these_are_out([out]);
    for is_closed in [false, true, false] {
        guests.close(is_closed);
        let all = [bridged, awaited, called, out];
        assert_eq!(all.map(|it| guests.may_be_called(it)), [!is_closed; 4]);
        let knocks = [bridged, awaited, out];
        assert_eq!(knocks.map(|it| guests.may_knock(it)), [!is_closed; 3]);
    }
}
