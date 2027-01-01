#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use tokio::time::timeout;

use super::*;
use crate::marks::{CHANGES_AFTER, Holds, Stopped, Took};
use crate::net::WITHOUT_MARKS;

const SOON: Duration = Duration::from_secs(20);

struct Home {
    home: Side,
    vm: Side,
    clock: Arc<AtomicU64>,
}

fn as_today(builder: Builder) -> Pin<Box<dyn Future<Output = Endpoint> + Send>> {
    Box::pin(at_home(builder))
}

fn as_before_the_marks(builder: Builder) -> Pin<Box<dyn Future<Output = Endpoint> + Send>> {
    Box::pin(at_home(builder.alpns(vec![WITHOUT_MARKS.to_vec()])))
}

impl Home {
    async fn new() -> Self {
        let computers = [computer(), computer_that(Role::Receives)];
        let pair = pair_of(computers, true, as_today).await;
        let Pair {
            sides: [home, vm],
            clock,
        } = pair;
        home.goes_to_meet(&vm).await.unwrap();
        Self { home, vm, clock }
    }

    async fn copies(&self, side: &Side, opens: Opens) -> Side {
        let folder = Folder::new();
        copy(&side.folder.0, &folder.0);
        let other = if side.keys.0.role == Role::Controls {
            &self.vm
        } else {
            &self.home
        };
        let who = (side.keys.clone(), side.secret.clone());
        Side::at(folder, who, other.keys.identity(), &self.clock, opens).await
    }

    fn there(&self) -> MachineId {
        self.vm.keys.identity()
    }

    fn exchange(&self) -> Transcript {
        self.home.host.transcript_for_tests(self.there())
    }

    fn a_minute_goes_by(&self) {
        self.home.bridges.marks().grows_old();
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o700)).unwrap();
    for file in std::fs::read_dir(from).unwrap().flatten() {
        if file.file_name() != "lock" {
            std::fs::copy(file.path(), to.join(file.file_name())).unwrap();
        }
    }
}

struct Asked {
    line: Caller,
    _door: Endpoint,
}

impl Side {
    async fn new_door(&self) -> Endpoint {
        as_today(secured(self.secret.clone(), &[], self.host.guests())).await
    }

    async fn asks(&self, other: &Self) -> Result<Asked, CallError> {
        let bridged = self.bridges.of(other.keys.identity());
        let bridged = bridged.ok_or(CallError::Stopped)?;
        let address = other.address.clone();
        let door = self.new_door().await;
        let asked = self.bridges.meet(&door, address, &[], &bridged);
        let line = timeout(SOON, asked).await.unwrap()?;
        Ok(Asked { line, _door: door })
    }

    async fn calls(&self, other: &Self) -> Result<Asked, CallError> {
        let door = self.new_door().await;
        let line = Caller::dial(&door, other.address.clone(), &[]).await?;
        let mark = match self.holds(other) {
            Holds::Mark(mark) => Some(mark),
            _ => None,
        };
        let said = self.host.transcript_for_tests(other.keys.identity());
        line.is_the_same_marked(said, mark).await?;
        Ok(Asked { line, _door: door })
    }

    fn why(&self, other: &Self) -> Option<Stopped> {
        self.bridges.marks().why_stopped(other.keys.identity())
    }

    async fn tells(&self, other: &Self) -> Result<(), CallError> {
        let door = self.new_door().await;
        let told = self.host.go_tell(&door, other.address.clone(), &[]);
        timeout(SOON, told).await.unwrap()
    }

    fn holds(&self, of: &Side) -> Holds {
        let from = of.keys.identity();
        let marks = self.bridges.marks();
        marks.holds(from, self.host.transcript_for_tests(from))
    }

    fn number(&self, of: &Side) -> u64 {
        match self.holds(of) {
            Holds::Mark(mark) => mark.number,
            other => panic!("{other:?}"),
        }
    }
}

#[tokio::test]
async fn the_mark_changes_when_it_is_old_and_not_before() {
    let it = Home::new().await;
    let (home, vm) = (&it.home, &it.vm);
    assert_eq!(vm.holds(home), Holds::Nothing);
    for number in [1, 1, 1] {
        home.asks(vm).await.unwrap();
        assert_eq!(vm.number(home), number);
    }
    it.a_minute_goes_by();
    home.asks(vm).await.unwrap();
    assert_eq!((vm.number(home), home.why(vm)), (2, None));
    assert_eq!(CHANGES_AFTER, Duration::from_mins(1));
}

#[tokio::test]
async fn whichever_speaks_second_is_caught_and_both_stop() {
    for the_copy_speaks_first in [false, true] {
        let it = Home::new().await;
        let home = &it.home;
        home.asks(&it.vm).await.unwrap();
        let copied = it.copies(&it.vm, as_today).await;
        let (first, second) = if the_copy_speaks_first {
            (&copied, &it.vm)
        } else {
            (&it.vm, &copied)
        };
        it.a_minute_goes_by();
        home.asks(first).await.unwrap();
        assert_eq!(home.asks(second).await.err(), Some(CallError::Stopped));
        assert_eq!(home.why(second), Some(Stopped::TwoOfIt));
        assert!(home.bridges.machines().is_empty());
        assert!(home.asks(first).await.is_err() && home.asks(second).await.is_err());
        for side in [first, second] {
            assert_eq!(side.calls(home).await.err(), Some(CallError::NotTheSame));
        }
        let listed = home.host.listed().await.remove(0);
        assert_eq!(listed.stopped, Some(Stopped::TwoOfIt));
        let again = it.copies(home, as_today).await;
        assert_eq!(again.why(first), Some(Stopped::TwoOfIt), "after reopening");
        assert!(again.bridges.machines().is_empty());
    }
}

#[tokio::test]
async fn one_copied_before_the_first_mark_is_caught_too() {
    let it = Home::new().await;
    let copied = it.copies(&it.vm, as_today).await;
    it.home.asks(&it.vm).await.unwrap();
    assert!(it.home.asks(&copied).await.is_err());
    assert_eq!(it.home.why(&copied), Some(Stopped::TwoOfIt));
}

#[tokio::test]
async fn whoever_goes_back_in_time_is_caught_without_saying_it_is_a_copy_of_the_other() {
    let it = Home::new().await;
    it.home.asks(&it.vm).await.unwrap();
    let old_vm = it.copies(&it.vm, as_today).await;
    let old_home = it.copies(&it.home, as_today).await;
    it.a_minute_goes_by();
    it.home.asks(&it.vm).await.unwrap();
    assert!(old_home.asks(&it.vm).await.is_err());
    assert_eq!(old_home.why(&it.vm), Some(Stopped::OneWentBack));
    assert!(it.home.asks(&old_vm).await.is_err());
    assert_eq!(it.home.why(&old_vm), Some(Stopped::TwoOfIt));
}

#[tokio::test]
async fn a_change_cut_anywhere_never_stops_the_good_one() {
    for the_vm_took_it in [false, true] {
        for is_the_first in [false, true] {
            let it = Home::new().await;
            let (home, vm) = (&it.home, &it.vm);
            if !is_the_first {
                home.asks(vm).await.unwrap();
            }
            let marks = home.bridges.marks();
            let next = marks.was_cut_while_giving(it.there(), it.exchange());
            if the_vm_took_it {
                let from = home.keys.identity();
                let took = vm.bridges.marks().takes(from, it.exchange(), next);
                assert_eq!(took, Took::Kept);
            }
            assert_eq!(vm.tells(home).await.err(), Some(CallError::NotTheSame));
            home.asks(vm).await.unwrap();
            assert_eq!(vm.holds(home), Holds::Mark(next.next));
            vm.tells(home).await.unwrap();
            it.a_minute_goes_by();
            home.asks(vm).await.unwrap();
            assert_eq!(home.why(vm), None);
        }
    }
}

#[tokio::test]
async fn a_copy_that_slips_in_while_a_change_is_cut_is_caught_at_the_next() {
    let it = Home::new().await;
    let (home, vm) = (&it.home, &it.vm);
    home.asks(vm).await.unwrap();
    let copied = it.copies(vm, as_today).await;
    let next = home
        .bridges
        .marks()
        .was_cut_while_giving(it.there(), it.exchange());
    let from = home.keys.identity();
    vm.bridges.marks().takes(from, it.exchange(), next);
    home.asks(&copied).await.unwrap();
    it.a_minute_goes_by();
    home.asks(vm).await.unwrap();
    assert!(home.asks(&copied).await.is_err());
    assert_eq!(home.why(&copied), Some(Stopped::TwoOfIt));
}

#[tokio::test]
async fn many_lines_at_once_and_from_both_sides_never_look_like_a_copy() {
    let it = Home::new().await;
    let (home, vm) = (&it.home, &it.vm);
    for _ in 0..6 {
        it.a_minute_goes_by();
        let (a, b, c, _) =
            tokio::join!(home.asks(vm), home.asks(vm), home.asks(vm), vm.tells(home));
        assert!(a.is_ok() && b.is_ok() && c.is_ok());
    }
    assert_eq!(home.why(vm), None);
}

#[tokio::test]
async fn a_late_change_never_takes_it_back() {
    let it = Home::new().await;
    let (home, vm) = (&it.home, &it.vm);
    home.asks(vm).await.unwrap();
    let (marks, from) = (vm.bridges.marks(), home.keys.identity());
    let late = home
        .bridges
        .marks()
        .was_cut_while_giving(it.there(), it.exchange());
    home.asks(vm).await.unwrap();
    it.a_minute_goes_by();
    home.asks(vm).await.unwrap();
    assert_eq!(marks.takes(from, it.exchange(), late), Took::NotAfterMine);
    assert_eq!(vm.number(home), 3);
}

#[tokio::test]
async fn one_from_before_the_marks_goes_on_as_today_until_it_had_one() {
    let it = Home::new().await;
    let home = &it.home;
    let old = it.copies(&it.vm, as_before_the_marks).await;
    home.asks(&old).await.unwrap();
    assert_eq!(home.why(&old), None);
    home.asks(&it.vm).await.unwrap();
    assert!(home.asks(&old).await.is_err());
    assert_eq!(home.why(&old), Some(Stopped::OlderThere));
    home.asks(&it.vm).await.unwrap();
    assert_eq!(home.why(&it.vm), None, "updated, it comes back by itself");
}

#[tokio::test]
async fn a_copy_that_only_calls_is_asked_and_caught() {
    let it = Home::new().await;
    let (home, vm) = (&it.home, &it.vm);
    home.asks(vm).await.unwrap();
    let copied = it.copies(vm, as_today).await;
    it.a_minute_goes_by();
    home.asks(vm).await.unwrap();
    assert!(!home.host.has_to_tell(it.there()));
    vm.tells(home).await.unwrap();
    assert!(!home.host.has_to_tell(it.there()));
    assert_eq!(copied.tells(home).await.err(), Some(CallError::NotTheSame));
    assert_eq!(home.why(vm), None, "only the own question says it");
    assert!(home.host.has_to_tell(it.there()));
    assert_eq!(home.tells(&copied).await.err(), Some(CallError::Stopped));
    assert_eq!(home.why(&copied), Some(Stopped::TwoOfIt));
    assert!(!home.host.has_to_tell(it.there()));
}

#[cfg(unix)]
#[tokio::test]
async fn without_disk_there_nothing_goes_until_there_is_some() {
    let it = Home::new().await;
    let (home, vm) = (&it.home, &it.vm);
    home.asks(vm).await.unwrap();
    it.a_minute_goes_by();
    let may = |mode| std::fs::Permissions::from_mode(mode);
    std::fs::set_permissions(&vm.folder.0, may(0o500)).unwrap();
    assert!(home.asks(vm).await.is_err());
    assert_eq!(home.why(vm), Some(Stopped::NoDiskThere));
    assert!(!home.bridges.machines().is_empty(), "it is tried again");
    std::fs::set_permissions(&vm.folder.0, may(0o700)).unwrap();
    home.asks(vm).await.unwrap();
    assert_eq!((home.why(vm), vm.number(home)), (None, 2));
}

#[tokio::test]
async fn a_mark_nobody_can_read_stops_and_does_not_say_copy() {
    for is_here in [true, false] {
        let it = Home::new().await;
        let (home, vm) = (&it.home, &it.vm);
        home.asks(vm).await.unwrap();
        let (folder, name) = if is_here {
            (&home.folder.0, format!("mark-given-{}", it.there()))
        } else {
            (&vm.folder.0, format!("mark-mine-{}", home.keys.identity()))
        };
        std::fs::write(folder.join(name), "{").unwrap();
        assert!(home.asks(vm).await.is_err());
        assert_eq!(home.why(vm), Some(Stopped::Unreadable));
    }
}

#[tokio::test]
async fn one_that_lost_its_memory_goes_on_from_the_mark_it_is_shown() {
    let it = Home::new().await;
    let (home, vm) = (&it.home, &it.vm);
    home.asks(vm).await.unwrap();
    std::fs::remove_file(home.folder.0.join(format!("mark-given-{}", it.there()))).unwrap();
    home.asks(vm).await.unwrap();
    assert_eq!((vm.number(home), home.why(vm)), (2, None));
}

#[tokio::test]
async fn every_open_line_falls_when_a_copy_is_caught() {
    let it = Home::new().await;
    let (home, vm) = (&it.home, &it.vm);
    let ours = home.asks(vm).await.unwrap();
    let theirs = vm.calls(home).await.unwrap();
    let bridged = home.bridges.of(it.there()).unwrap();
    let copied = it.copies(vm, as_today).await;
    it.a_minute_goes_by();
    home.asks(&copied).await.unwrap();
    let gone = home.bridges.gone(it.there(), bridged.exchange);
    assert_eq!(
        home.bridges.check(&ours.line, &bridged).await,
        Err(CallError::Stopped),
        "a line already open is asked again"
    );
    timeout(SOON, gone).await.unwrap();
    timeout(SOON, theirs.line.connection().closed())
        .await
        .unwrap();
}

#[tokio::test]
async fn joined_again_it_starts_over() {
    let it = Home::new().await;
    let (home, vm) = (&it.home, &it.vm);
    home.asks(vm).await.unwrap();
    let copied = it.copies(vm, as_today).await;
    it.a_minute_goes_by();
    home.asks(vm).await.unwrap();
    assert!(home.asks(&copied).await.is_err());
    let (ours, theirs) = joined(&home.keys.0, &vm.keys.0);
    joins_again(home, &ours, "two");
    joins_again(vm, &theirs, "two");
    home.goes_to_meet(vm).await.unwrap();
    home.asks(vm).await.unwrap();
    assert_eq!((home.why(vm), vm.number(home)), (None, 1));
}

#[tokio::test]
async fn between_two_with_a_chip_there_is_no_mark() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    a.goes_to_meet(&b).await.unwrap();
    a.asks(&b).await.unwrap();
    b.asks(&a).await.unwrap();
    assert_eq!((a.holds(&b), b.holds(&a)), (Holds::Nothing, Holds::Nothing));
}

#[tokio::test]
async fn forgotten_after_the_stop_each_copy_hears_it_when_it_calls_and_may_start_over() {
    let it = Home::new().await;
    let (home, vm) = (&it.home, &it.vm);
    home.asks(vm).await.unwrap();
    let copied = it.copies(vm, as_today).await;
    it.a_minute_goes_by();
    home.asks(vm).await.unwrap();
    assert!(home.asks(&copied).await.is_err());
    assert!(home.host.leave(it.there(), Leaving::Forgotten).await);
    for side in [vm, &copied] {
        assert!(!side.list.lock().unwrap().was_shown_out());
        side.tells(home).await.unwrap();
        assert!(side.list.lock().unwrap().was_shown_out());
        assert!(home.asks(side).await.is_err());
    }
}

#[tokio::test]
async fn asking_for_the_mark_costs_little() {
    let home = Home::new().await;
    let there = home.there();
    let asked = home.home.asks(&home.vm).await.unwrap();
    let bridged = home.home.bridges.of(there).unwrap();
    let mut costs = Vec::new();
    for is_due in [false, true] {
        if is_due {
            home.a_minute_goes_by();
        }
        let sent = || {
            let all = asked.line.connection().stats();
            all.udp_tx.bytes + all.udp_rx.bytes
        };
        tokio::time::sleep(Duration::from_millis(300)).await;
        let (before, began) = (sent(), std::time::Instant::now());
        let checked = home.home.bridges.check(&asked.line, &bridged).await;
        checked.unwrap();
        let took = began.elapsed();
        tokio::time::sleep(Duration::from_millis(300)).await;
        costs.push(sent() - before);
        println!(
            "marca, vencida={is_due}: {took:?}, {} bytes",
            sent() - before
        );
    }
    assert!(costs[0] < 1024 && costs[1] < 2048, "{costs:?}");
}
