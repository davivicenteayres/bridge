use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::task::JoinHandle;

use super::*;
use crate::photo::{BYTES, Kind};

struct Computer {
    about: Arc<AboutYou>,
    clock: Arc<AtomicU64>,
    folder: PathBuf,
    here: MachineId,
}

fn photo(colour: u8) -> Photo {
    Photo::of(vec![colour; BYTES]).unwrap()
}

fn never() -> Fetches {
    Box::new(|_| Box::pin(std::future::pending()))
}

impl Computer {
    fn new(number: u8) -> Self {
        let folder = std::env::temp_dir().join(format!("kb-you-{:032x}", rand()));
        fs::create_dir(&folder).unwrap();
        let new = Self::on(folder, MachineId::new([number; 32]), never());
        new.enters("one", None);
        new
    }

    fn on(folder: PathBuf, here: MachineId, fetches: Fetches) -> Self {
        let clock = Arc::new(AtomicU64::new(1000));
        let read = Arc::clone(&clock);
        let read = Box::new(move || read.load(Ordering::Relaxed));
        let about = AboutYou::at(&folder, here, read, fetches);
        Self {
            about,
            clock,
            folder,
            here,
        }
    }

    fn opens_again(self) -> Self {
        self.opens_with(never())
    }

    fn opens_with(mut self, fetches: Fetches) -> Self {
        Self::on(std::mem::take(&mut self.folder), self.here, fetches)
    }

    fn enters(&self, account: &str, name: Option<&str>) {
        self.enters_with(account, name, None);
    }

    fn enters_with(&self, account: &str, name: Option<&str>, photo: Option<String>) {
        self.about.entered(Entered {
            account: Some(account.to_owned()),
            with: Provider::GitHub,
            name,
            photo,
        });
    }

    fn is_at(&self, now: u64) {
        self.clock.store(now, Ordering::Relaxed);
    }

    fn hears(&self, other: &Self) {
        let (ours, told) = (&self.about, other.about.told());
        let photo = ours.wants(&told).map(|it| Dated {
            stamp: it.stamp,
            what: it.what.then(|| other.about.photo_of(it.stamp).unwrap()),
        });
        ours.take(ours.login(), &told, photo);
    }

    fn name(&self) -> Option<String> {
        self.about.you().name
    }

    fn photo(&self) -> Option<Photo> {
        self.about.you().photo
    }
}

impl Drop for Computer {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.folder));
    }
}

fn rand() -> u128 {
    let mut bytes = [0; 16];
    aws_lc_rs::rand::fill(&mut bytes).unwrap();
    u128::from_ne_bytes(bytes)
}

#[test]
fn the_newest_change_wins_on_both_and_a_removed_photo_does_not_come_back() {
    let (a, b) = (Computer::new(1), Computer::new(2));
    a.about.rename("  Da\nvi ").unwrap();
    a.about.choose_photo(Some(photo(1))).unwrap();
    b.hears(&a);
    assert_eq!(
        (b.name().as_deref(), b.photo()),
        (Some("Da vi"), Some(photo(1)))
    );
    b.is_at(1010);
    b.about.rename("D").unwrap();
    b.about.choose_photo(None).unwrap();
    b.hears(&a);
    a.hears(&b);
    for it in [&a, &b] {
        assert_eq!((it.name().as_deref(), it.photo()), (Some("D"), None));
    }
}

#[test]
fn in_a_tie_both_keep_the_same() {
    let (a, b) = (Computer::new(1), Computer::new(2));
    a.about.rename("A").unwrap();
    b.about.rename("B").unwrap();
    a.hears(&b);
    b.hears(&a);
    assert_eq!((a.name(), b.name()), (Some("B".into()), Some("B".into())));
}

#[test]
fn a_change_from_far_ahead_is_refused_and_a_clock_set_right_lets_the_person_change_again() {
    let (a, b) = (Computer::new(1), Computer::new(2));
    a.is_at(1301);
    a.about.rename("Longe").unwrap();
    a.about.choose_photo(Some(photo(1))).unwrap();
    b.hears(&a);
    assert_eq!((b.name(), b.photo()), (None, None));
    a.is_at(1300);
    a.about.rename("Perto").unwrap();
    a.is_at(1000);
    a.about.rename("Mais perto").unwrap();
    b.hears(&a);
    assert_eq!(b.name().as_deref(), Some("Mais perto"));
    a.is_at(9000);
    a.about.rename("Adiantado").unwrap();
    a.is_at(1000);
    a.about.rename("Certo").unwrap();
    b.is_at(1000);
    b.about.rename("Velho").unwrap();
    b.is_at(1400);
    a.is_at(1401);
    a.about.rename("Certo de vez").unwrap();
    b.hears(&a);
    assert_eq!(b.name().as_deref(), Some("Certo de vez"));
}

struct App {
    shown: Arc<Mutex<Vec<u64>>>,
    opens: watch::Sender<Option<OpenedPhoto>>,
    runs: JoinHandle<()>,
}

impl App {
    fn of(a: &Computer) -> Self {
        let (shown, opens) = (Arc::<Mutex<Vec<u64>>>::default(), watch::Sender::default());
        let told = Arc::clone(&shown);
        let tells = move |what| {
            if let ToBridge::AccountPhoto(ToOpen { number, .. }) = what {
                told.lock().unwrap().push(number);
            }
        };
        let about = Arc::clone(&a.about);
        let runs = tokio::spawn(about.keep_opening(tells, opens.subscribe()));
        Self { shown, opens, runs }
    }

    fn shown(&self) -> Vec<u64> {
        self.shown.lock().unwrap().clone()
    }

    async fn answers(&self, number: u64, pixels: Option<Photo>) {
        self.opens
            .send_replace(Some(OpenedPhoto { number, pixels }));
        sleep(SOON).await;
    }

    async fn closes(self) {
        self.runs.abort();
        drop(self.runs.await);
    }
}

const SOON: Duration = Duration::from_millis(10);

fn unopened() -> Unopened {
    Unopened {
        kind: Kind::Png,
        bytes: vec![1],
    }
}

fn always() -> Fetches {
    Box::new(|place| {
        assert_eq!(place, "there");
        Box::pin(std::future::ready(Some(unopened())))
    })
}

fn with_photos(fetches: Fetches) -> Computer {
    let a = Computer::new(1).opens_with(fetches);
    a.enters_with("one", Some("Conta"), Some("there".into()));
    a
}

#[tokio::test(start_paused = true)]
async fn the_app_opens_the_photo_of_the_account_and_what_the_person_chose_stays() {
    let a = with_photos(always());
    sleep(Duration::from_hours(5)).await;
    let app = App::of(&a);
    sleep(SOON).await;
    let you = a.about.you();
    assert_eq!((you.name.as_deref(), you.photo), (Some("Conta"), None));
    assert_eq!(app.shown(), [1]);
    app.answers(9, Some(photo(9))).await;
    assert_eq!(a.photo(), None);
    app.answers(1, Some(photo(3))).await;
    assert_eq!(a.photo(), Some(photo(3)));
    app.answers(1, Some(photo(9))).await;
    a.about.rename("Meu").unwrap();
    a.about.choose_photo(None).unwrap();
    a.about.use_account_photo().unwrap();
    assert_eq!(a.photo(), Some(photo(3)));
    a.is_at(5000);
    a.enters_with("one", Some("Outra"), Some("there".into()));
    sleep(SOON).await;
    a.about.choose_photo(Some(photo(4))).unwrap();
    app.answers(2, Some(photo(5))).await;
    assert_eq!(a.name().as_deref(), Some("Meu"));
    assert_eq!(a.photo(), Some(photo(4)));
    a.about.use_account_photo().unwrap();
    assert_eq!((a.photo(), app.shown()), (Some(photo(5)), vec![1, 2]));
}

#[tokio::test(start_paused = true)]
async fn an_answer_to_a_login_that_ended_is_of_nobody() {
    for ends in [
        (|it| it.enters("one", None)) as fn(&Computer),
        |it| it.about.leaves(true),
        |it| it.about.account_is_gone(it.about.login()),
        |it| it.about.is_over(),
    ] {
        let a = with_photos(always());
        let app = App::of(&a);
        sleep(SOON).await;
        assert_eq!(app.shown(), [1]);
        ends(&a);
        app.answers(1, Some(photo(1))).await;
        sleep(Duration::from_hours(5)).await;
        assert_eq!((a.photo(), app.shown()), (None, vec![1]));
        assert!(!a.about.you().has_account_photo);
    }
}

#[tokio::test(start_paused = true)]
async fn one_that_does_not_open_is_tried_three_times() {
    let a = with_photos(always());
    let app = App::of(&a);
    sleep(SOON).await;
    app.answers(1, None).await;
    assert_eq!(app.shown(), [1]);
    sleep(Duration::from_mins(1)).await;
    assert_eq!(app.shown(), [1, 2]);
    sleep(OPENS_IN + Duration::from_mins(10)).await;
    assert_eq!(app.shown(), [1, 2, 3]);
    app.answers(3, None).await;
    sleep(Duration::from_hours(5)).await;
    assert_eq!((app.shown().len(), a.photo()), (3, None));
}

#[tokio::test(start_paused = true)]
async fn an_app_that_closes_midway_is_asked_again_when_it_opens_but_not_forever() {
    let mut a = with_photos(always());
    for _ in 0..3 {
        let app = App::of(&a);
        sleep(SOON).await;
        assert_eq!(app.shown(), [1]);
        app.closes().await;
        a = a.opens_with(always());
    }
    let app = App::of(&a);
    sleep(Duration::from_hours(5)).await;
    assert!(app.shown().is_empty());
}

#[test]
fn what_was_on_its_way_before_another_login_a_deletion_or_a_switch_is_dropped() {
    let other = Computer::new(2);
    other.about.rename("Antigo").unwrap();
    let told = other.about.told();
    for ends in [
        (|it| it.enters("one", None)) as fn(&Computer),
        |it| it.about.account_is_gone(it.about.login()),
        |it| it.about.is_over(),
    ] {
        let a = Computer::new(1);
        a.enters("one", Some("Conta"));
        let login = a.about.login();
        ends(&a);
        assert!(a.about.account_photo_came(login, photo(1)).is_err());
        a.about.take(login, &told, None);
        assert_eq!((a.name(), a.photo()), (None, None));
        assert!(!a.about.you().has_account_photo);
    }
}

#[test]
fn what_was_of_one_account_never_shows_in_another() {
    let (a, b) = (Computer::new(1), Computer::new(2));
    a.about.rename("Antigo").unwrap();
    a.about.choose_photo(Some(photo(1))).unwrap();
    b.hears(&a);
    a.about.account_is_gone(a.about.login());
    assert_eq!((a.name(), a.photo()), (None, None));
    assert_eq!(a.about.told(), Told::default());
    a.hears(&b);
    a.enters("two", Some("Nova"));
    let a = a.opens_again();
    a.hears(&b);
    assert_eq!((a.name().as_deref(), a.photo()), (Some("Nova"), None));
    b.enters("two", None);
    assert_eq!((b.name(), b.photo()), (None, None));
    b.about.account_is_gone(b.about.login());
    b.about.rename("Solto").unwrap();
    assert_eq!(b.about.told(), Told::default());
    b.enters("three", Some("Conta"));
    assert_eq!(b.name().as_deref(), Some("Solto"));
}

#[test]
fn leaving_keeps_it_for_the_same_account_and_an_old_answer_ends_nothing() {
    let a = Computer::new(1);
    a.about.rename("Meu").unwrap();
    a.about.leaves(true);
    a.about.account_is_gone(a.about.login());
    assert_eq!(a.name().as_deref(), Some("Meu"));
    let before = a.about.login();
    a.enters("one", Some("Conta"));
    a.about.account_is_gone(before);
    assert_eq!(a.name().as_deref(), Some("Meu"));
    a.about.leaves(true);
    a.about.leaves(false);
    a.about.account_is_gone(a.about.login());
    assert_eq!(a.name(), None);
}

#[tokio::test(start_paused = true)]
async fn a_photo_that_does_not_come_is_asked_for_three_times() {
    let tries = Arc::new(AtomicU64::new(0));
    let counted = Arc::clone(&tries);
    let a = with_photos(Box::new(move |_| {
        counted.fetch_add(1, Ordering::Relaxed);
        Box::pin(std::future::ready(None))
    }));
    let app = App::of(&a);
    sleep(Duration::from_secs(1)).await;
    a.enters_with("one", None, Some("there".into()));
    sleep(Duration::from_hours(5)).await;
    assert_eq!(tries.load(Ordering::Relaxed), 4);
    assert_eq!((app.shown().len(), a.photo()), (0, None));
}

#[test]
fn it_is_kept_for_this_identity_alone_and_nobody_else_can_read_it() {
    let a = Computer::new(1);
    a.about.rename("Meu").unwrap();
    a.about.choose_photo(Some(photo(1))).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let facts = fs::metadata(a.folder.join(FILE)).unwrap();
        assert_eq!(facts.permissions().mode() & 0o777, 0o600);
    }
    let same = AboutYou::at(&a.folder, a.here, Box::new(|| 1000), never());
    assert_eq!(same.you(), a.about.you());
    assert!(is_in_an_account(&a.folder));
    a.about.leaves(true);
    assert!(!is_in_an_account(&a.folder));
    let other = MachineId::new([9; 32]);
    let new = AboutYou::at(&a.folder, other, Box::new(|| 1000), never());
    assert_eq!((new.you().name, new.you().photo), (None, None));
    a.about.is_over();
    assert!(!a.folder.join(FILE).exists());
    assert_eq!(a.about.rename("Tarde"), Err(NotKept::Disk));
    assert!(!a.folder.join(FILE).exists());
}

#[test]
fn a_name_is_cleaned_wherever_it_comes_from() {
    let (a, b) = (Computer::new(1), Computer::new(2));
    assert_eq!(a.about.rename(" \u{202e}\n"), Err(NotKept::NoName));
    let long = "a".repeat(41);
    a.about.rename(&long).unwrap();
    assert_eq!(a.name().unwrap().len(), 40);
    let stamp = stamp(a.here, true, 1000);
    let what = format!("x\u{202e}\n{long}");
    let tells = |stamp, what| Told {
        name: Some(Dated { stamp, what }),
        ..a.about.told()
    };
    b.about.take(b.about.login(), &tells(stamp, what), None);
    assert_eq!(b.name().unwrap(), format!("x {}", "a".repeat(38)));
    let later = Stamp { at: 1001, ..stamp };
    let bad = tells(later, "\u{200b}".into());
    b.about.take(b.about.login(), &bad, None);
    assert!(b.name().unwrap().starts_with('x'));
}

#[test]
fn what_could_not_be_written_is_not_shown() {
    let a = Computer::new(1);
    a.about.rename("Antes").unwrap();
    fs::remove_dir_all(&a.folder).unwrap();
    assert_eq!(a.about.rename("Depois"), Err(NotKept::Disk));
    assert_eq!(a.name().as_deref(), Some("Antes"));
}
