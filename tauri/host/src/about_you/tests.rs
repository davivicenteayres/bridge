use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tokio::sync::oneshot;
use tokio::time::timeout;

use super::*;
use crate::photo::BYTES;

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
        Self::on(folder, MachineId::new([number; 32]), never())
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

    fn opens_again(&self, here: MachineId) -> Self {
        Self::on(self.folder.clone(), here, never())
    }

    fn is_at(&self, now: u64) {
        self.clock.store(now, Ordering::Relaxed);
    }

    fn hears(&self, other: &Self) {
        let (ours, told) = (&self.about, other.about.told());
        let photo = ours.wants(told.has_photo).map(|it| Dated {
            stamp: it.stamp,
            what: it.what.then(|| other.about.photo_of(it.stamp).unwrap()),
        });
        ours.take(ours.login(), told.name, photo);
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

#[tokio::test]
async fn a_login_does_not_wait_for_the_photo_nor_undo_what_the_person_chose() {
    let (sends, comes) = oneshot::channel();
    let comes = Mutex::new(Some(comes));
    let fetches: Fetches = Box::new(move |place| {
        assert_eq!(place, "there");
        let comes = comes.lock().unwrap().take().unwrap();
        Box::pin(async move { comes.await.ok() })
    });
    let new = Computer::new(1);
    let a = Computer::on(new.folder.clone(), new.here, fetches);
    let mut changed = a.about.changed.subscribe();
    a.about
        .entered(Provider::GitHub, Some("Conta"), Some("there".into()));
    let you = a.about.you();
    assert_eq!((you.name.as_deref(), you.photo), (Some("Conta"), None));
    assert_eq!(you.provider, Some(Provider::GitHub));
    changed.mark_unchanged();
    sends.send(photo(3)).unwrap();
    timeout(Duration::from_secs(5), changed.changed())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(a.photo(), Some(photo(3)));
    a.about.rename("Meu").unwrap();
    a.about.choose_photo(None).unwrap();
    a.about.use_account_photo().unwrap();
    assert_eq!(a.photo(), Some(photo(3)));
    a.about.choose_photo(Some(photo(4))).unwrap();
    a.is_at(5000);
    a.about.entered(Provider::Google, Some("Outra"), None);
    assert_eq!(
        (a.name().as_deref(), a.photo()),
        (Some("Meu"), Some(photo(4)))
    );
    assert_eq!(a.about.use_account_photo(), Err(NotKept::NoAccountPhoto));
    let b = Computer::new(2);
    b.is_at(5000);
    b.about.entered(Provider::GitHub, Some("Conta"), None);
    b.hears(&a);
    a.hears(&b);
    assert_eq!(
        (a.name(), b.name()),
        (Some("Meu".into()), Some("Meu".into()))
    );
}

#[tokio::test]
async fn what_was_on_its_way_before_another_login_a_deletion_or_a_switch_is_dropped() {
    let other = Computer::new(2);
    other.about.rename("Antigo").unwrap();
    let told = other.about.told().name;
    for ends in [
        (|it| it.about.entered(Provider::Google, None, None)) as fn(&Computer),
        |it| it.about.account_was_deleted(),
        |it| it.about.is_over(),
    ] {
        let a = Computer::new(1);
        a.about.entered(Provider::GitHub, Some("Conta"), None);
        let login = a.about.login();
        ends(&a);
        a.about.account_photo_came(login, photo(1));
        a.about.take(login, told.clone(), None);
        assert_eq!((a.name(), a.photo()), (None, None));
        assert!(!a.about.you().has_account_photo);
    }
}

#[test]
fn after_a_deletion_nothing_comes_back_until_the_next_login() {
    let (a, b) = (Computer::new(1), Computer::new(2));
    b.about.rename("Antigo").unwrap();
    b.about.choose_photo(Some(photo(1))).unwrap();
    a.hears(&b);
    a.about.account_was_deleted();
    let a = a.opens_again(a.here);
    a.hears(&b);
    assert_eq!((a.name(), a.photo()), (None, None));
    a.about.entered(Provider::Google, None, None);
    a.hears(&b);
    assert_eq!(a.name().as_deref(), Some("Antigo"));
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
    b.about.take(0, Some(Dated { stamp, what }), None);
    assert_eq!(b.name().unwrap(), format!("x {}", "a".repeat(38)));
    let bad = Some(Dated {
        stamp: Stamp { at: 1001, ..stamp },
        what: "\u{200b}".into(),
    });
    b.about.take(0, bad, None);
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
