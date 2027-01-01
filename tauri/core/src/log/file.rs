use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError, TryLockError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::computer::Computer;

pub const MAX_BYTES: u64 = 2_000_000;
pub const KEEP: u32 = 3;
pub const MAX_AGE: Duration = Duration::from_secs(86_400);
pub const RETRY: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotation {
    NotDue,
    Done,
    Failed,
}

#[derive(Default)]
struct State {
    file: Option<File>,
    bytes: u64,
    opened: Option<SystemTime>,
    retry: Option<SystemTime>,
    closed: bool,
}

pub struct LogFile {
    folder: PathBuf,
    name: String,
    max_bytes: u64,
    keep: u32,
    max_age: Duration,
    state: Mutex<State>,
}

impl LogFile {
    pub fn new(folder: impl Into<PathBuf>, name: impl Into<String>) -> Self {
        Self {
            folder: folder.into(),
            name: name.into(),
            max_bytes: MAX_BYTES,
            keep: KEEP,
            max_age: MAX_AGE,
            state: Mutex::new(State::default()),
        }
    }

    #[must_use]
    pub const fn with_limits(mut self, max_bytes: u64, keep: u32, max_age: Duration) -> Self {
        self.max_bytes = max_bytes;
        self.keep = keep;
        self.max_age = max_age;
        self
    }

    pub fn standard(
        computer: Computer,
        local_app_data: Option<&str>,
        home: Option<&str>,
    ) -> Option<Self> {
        match computer {
            Computer::Windows => {
                let base = local_app_data.filter(|base| !base.is_empty())?;
                Some(Self::new(
                    Path::new(base).join("Bridge").join("Logs"),
                    "bridge",
                ))
            }
            Computer::Mac => {
                let home = home.filter(|home| !home.is_empty())?;
                Some(Self::new(
                    Path::new(home).join("Library").join("Logs").join("Bridge"),
                    "bridge-tauri",
                ))
            }
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn path(&self) -> PathBuf {
        self.folder.join(format!("{}.log", self.name))
    }

    fn old(&self, number: u32) -> PathBuf {
        self.folder.join(format!("{}.{number}.log", self.name))
    }

    pub fn files(&self) -> Vec<PathBuf> {
        std::iter::once(self.path())
            .chain((1..=self.keep.max(1)).map(|number| self.old(number)))
            .filter(|path| path.exists())
            .collect()
    }

    pub fn append(&self, line: &str, now: SystemTime) -> Rotation {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        self.append_to(&mut state, line, now)
    }

    pub fn try_append(&self, line: &str, now: SystemTime) -> Option<Rotation> {
        let mut state = match self.state.try_lock() {
            Ok(state) => state,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        Some(self.append_to(&mut state, line, now))
    }

    #[cfg(test)]
    pub(super) fn while_held<T>(&self, work: impl FnOnce() -> T) -> T {
        let _held = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        work()
    }

    pub fn release(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.file = None;
        state.closed = true;
    }

    pub fn reopen(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.closed = false;
    }

    fn append_to(&self, state: &mut State, line: &str, now: SystemTime) -> Rotation {
        if state.closed {
            return Rotation::NotDue;
        }
        if state.file.is_none() {
            self.open(state, now);
        }
        let length = line.len() as u64 + 1;
        let too_old = state
            .opened
            .and_then(|opened| now.duration_since(opened).ok())
            .is_some_and(|age| age > self.max_age);
        let due = state.file.is_some()
            && state.bytes > 0
            && (state.bytes + length > self.max_bytes || too_old);
        let waiting = state.retry.is_some_and(|retry| now < retry);
        let mut rotation = Rotation::NotDue;
        if due && !waiting {
            state.file = None;
            if self.rotate() {
                state.retry = None;
                rotation = Rotation::Done;
            } else {
                state.retry = now.checked_add(RETRY);
                rotation = Rotation::Failed;
            }
            self.open(state, now);
        }
        let Some(file) = state.file.as_mut() else {
            return rotation;
        };
        if writeln!(file, "{line}").is_ok() {
            state.bytes += length;
        } else {
            state.file = None;
        }
        rotation
    }

    fn open(&self, state: &mut State, now: SystemTime) {
        fs::create_dir_all(&self.folder).ok();
        let path = self.path();
        state.bytes = fs::metadata(&path).map_or(0, |known| known.len());
        state.opened = Some(first_stamp(&path).unwrap_or(now));
        let mut options = OpenOptions::new();
        options.append(true).create(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        state.file = options.open(&path).ok();
    }

    fn rotate(&self) -> bool {
        let moving = self.folder.join(format!("{}.girando.log", self.name));
        if fs::rename(self.path(), &moving).is_err() {
            return false;
        }
        fs::remove_file(self.old(self.keep)).ok();
        for number in (1..self.keep).rev() {
            fs::rename(self.old(number), self.old(number + 1)).ok();
        }
        fs::rename(&moving, self.old(1)).ok();
        true
    }
}

fn first_stamp(path: &Path) -> Option<SystemTime> {
    let mut start = [0_u8; 24];
    File::open(path).ok()?.read_exact(&mut start).ok()?;
    parse_stamp(std::str::from_utf8(&start).ok()?)
}

pub fn parse_stamp(text: &str) -> Option<SystemTime> {
    let bytes = text.as_bytes().get(..24)?;
    let marks = [
        (4, b'-'),
        (7, b'-'),
        (10, b'T'),
        (13, b':'),
        (16, b':'),
        (19, b'.'),
        (23, b'Z'),
    ];
    if marks.iter().any(|(at, mark)| bytes.get(*at) != Some(mark)) {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<u64> {
        bytes.get(from..to)?.iter().try_fold(0_u64, |total, byte| {
            byte.is_ascii_digit()
                .then(|| total * 10 + u64::from(byte - b'0'))
        })
    };
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    let sane = year >= 1970
        && (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && hour < 24
        && minute < 60
        && second < 60;
    if !sane {
        return None;
    }
    let seconds = days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second;
    UNIX_EPOCH.checked_add(Duration::from_millis(seconds * 1000 + number(20, 23)?))
}

const fn days_from_civil(year: u64, month: u64, day: u64) -> u64 {
    let year = if month <= 2 { year - 1 } else { year };
    let year_of_era = year % 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    year / 400 * 146_097 + day_of_era - 719_468
}

pub fn stamp(now: SystemTime) -> String {
    let since = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let seconds = since.as_secs();
    let (year, month, day) = civil(seconds / 86_400);
    let of_day = seconds % 86_400;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        of_day / 3600,
        of_day % 3600 / 60,
        of_day % 60,
        since.subsec_millis()
    )
}

const fn civil(days: u64) -> (u64, u64, u64) {
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use super::{LogFile, Rotation, parse_stamp, stamp};
    use crate::computer::Computer;

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn folder() -> PathBuf {
        std::env::temp_dir().join(format!(
            "kb-log-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ))
    }

    fn read(path: PathBuf) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn lines_are_appended_and_the_file_is_only_for_the_person() {
        let folder = folder();
        let file = LogFile::new(&folder, "bridge");
        file.append("um", SystemTime::now());
        file.append("dois", SystemTime::now());
        drop(file);
        let again = LogFile::new(&folder, "bridge");
        again.append("três", SystemTime::now());
        assert_eq!(read(again.path()), "um\ndois\ntrês\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(again.path()).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        fs::remove_dir_all(folder).ok();
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_the_file_in_the_persons_app_folder_is_closed_to_other_people() {
        const OPEN_TO_OTHERS: [&str; 3] = ["S-1-1-0", "S-1-5-11", "S-1-5-32-545"];
        let base = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap()).join(format!(
            "Bridge-teste-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let file = LogFile::new(base.join("Logs"), "bridge");
        file.append("uma linha", SystemTime::now());
        let listed = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "(Get-Acl -LiteralPath $env:KB_LOG_FILE).Access | ForEach-Object { $_.IdentityReference.Translate([Security.Principal.SecurityIdentifier]).Value }",
            ])
            .env("KB_LOG_FILE", file.path())
            .output()
            .unwrap();
        let allowed: Vec<String> = String::from_utf8_lossy(&listed.stdout)
            .lines()
            .map(|line| line.trim().to_owned())
            .filter(|line| !line.is_empty())
            .collect();
        fs::remove_dir_all(&base).ok();
        assert!(!allowed.is_empty(), "não li a permissão do arquivo");
        for group in OPEN_TO_OTHERS {
            assert!(!allowed.iter().any(|sid| sid == group), "{allowed:?}");
        }
    }

    #[test]
    fn a_full_file_turns_and_only_the_last_ones_are_kept() {
        let folder = folder();
        let file = LogFile::new(&folder, "bridge").with_limits(10, 2, Duration::from_secs(3600));
        for line in ["aaaaaa", "bbbbbb", "cccccc", "dddddd"] {
            file.append(line, SystemTime::now());
        }
        assert_eq!(read(file.path()), "dddddd\n");
        assert_eq!(read(folder.join("bridge.1.log")), "cccccc\n");
        assert_eq!(read(folder.join("bridge.2.log")), "bbbbbb\n");
        assert!(!folder.join("bridge.3.log").exists());
        assert_eq!(file.files().len(), 3);
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn a_day_old_file_turns_even_when_small() {
        let folder = folder();
        let file = LogFile::new(&folder, "bridge");
        let start = SystemTime::now();
        file.append("ontem", start);
        file.append("ainda ontem", start + Duration::from_secs(3600));
        file.append("hoje", start + Duration::from_secs(90_000));
        assert_eq!(read(file.path()), "hoje\n");
        assert_eq!(read(folder.join("bridge.1.log")), "ontem\nainda ontem\n");
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn the_age_of_a_file_comes_from_its_first_line_not_from_the_file_system() {
        let written = UNIX_EPOCH + Duration::from_millis(1_797_472_233_456);
        let first = format!("{} info app: abriu\n", stamp(written));

        let old = folder();
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("bridge.log"), &first).unwrap();
        let file = LogFile::new(&old, "bridge");
        assert_eq!(
            file.append("um dia depois", written + Duration::from_secs(90_000)),
            Rotation::Done
        );
        assert_eq!(read(file.path()), "um dia depois\n");
        assert_eq!(read(old.join("bridge.1.log")), first);
        fs::remove_dir_all(old).ok();

        let fresh = folder();
        fs::create_dir_all(&fresh).unwrap();
        fs::write(fresh.join("bridge.log"), &first).unwrap();
        let file = LogFile::new(&fresh, "bridge");
        assert_eq!(
            file.append("uma hora depois", written + Duration::from_secs(3600)),
            Rotation::NotDue
        );
        assert_eq!(read(file.path()), format!("{first}uma hora depois\n"));
        fs::remove_dir_all(fresh).ok();
    }

    #[test]
    fn the_time_written_on_a_line_reads_back_to_the_same_instant() {
        for millis in [
            0,
            86_399_999,
            951_782_400_000,
            1_797_472_233_456,
            4_102_444_799_999,
        ] {
            let instant = UNIX_EPOCH + Duration::from_millis(millis);
            assert_eq!(parse_stamp(&stamp(instant)), Some(instant), "{millis}");
        }
        assert_eq!(
            parse_stamp("2026-12-17T01:50:33.456Z info app: abriu"),
            Some(UNIX_EPOCH + Duration::from_millis(1_797_472_233_456))
        );
        for broken in [
            "",
            "um texto qualquer sem hora nenhuma",
            "2026-12-17 01:50:33.456Z",
            "2026-13-17T01:50:33.456Z",
            "2026-12-17T24:50:33.456Z",
            "1969-12-31T23:59:59.999Z",
            "2026-12-1７T01:50:33.456Z",
        ] {
            assert_eq!(parse_stamp(broken), None, "{broken}");
        }
    }

    fn three_files(folder: &std::path::Path, start: SystemTime) -> LogFile {
        let file = LogFile::new(folder, "bridge").with_limits(10, 2, Duration::from_secs(3600));
        for line in ["aaaaaa", "bbbbbb", "cccccc"] {
            file.append(line, start);
        }
        file
    }

    fn a_blocked_turn_loses_nothing(
        folder: &std::path::Path,
        file: &LogFile,
        start: SystemTime,
        unblock: impl FnOnce(),
    ) {
        let after = |seconds: u64| start + Duration::from_secs(seconds);
        assert_eq!(file.append("dddddd", start), Rotation::Failed);
        assert_eq!(file.append("eeeeee", after(1)), Rotation::NotDue);
        assert_eq!(read(file.path()), "cccccc\ndddddd\neeeeee\n");
        assert_eq!(read(folder.join("bridge.1.log")), "bbbbbb\n");
        assert_eq!(read(folder.join("bridge.2.log")), "aaaaaa\n");
        unblock();
        assert_eq!(file.append("ffffff", after(30)), Rotation::NotDue);
        assert_eq!(file.append("gggggg", after(61)), Rotation::Done);
        assert_eq!(read(file.path()), "gggggg\n");
        assert_eq!(
            read(folder.join("bridge.1.log")),
            "cccccc\ndddddd\neeeeee\nffffff\n"
        );
        assert_eq!(read(folder.join("bridge.2.log")), "bbbbbb\n");
    }

    #[cfg(unix)]
    #[test]
    fn a_turn_that_fails_keeps_the_old_files_and_waits_a_minute_to_try_again() {
        use std::os::unix::fs::PermissionsExt;

        let folder = folder();
        let start = SystemTime::now();
        let file = three_files(&folder, start);
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
        a_blocked_turn_loses_nothing(&folder, &file, start, || {
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
        });
        fs::remove_dir_all(folder).ok();
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_a_file_another_program_holds_open_is_not_turned_and_nothing_is_lost() {
        use std::os::windows::fs::OpenOptionsExt;

        const SHARE_READ_AND_WRITE: u32 = 3;
        let folder = folder();
        let start = SystemTime::now();
        let file = three_files(&folder, start);
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ_AND_WRITE)
            .open(file.path())
            .unwrap();
        a_blocked_turn_loses_nothing(&folder, &file, start, || drop(held));
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn a_line_that_cannot_wait_is_dropped_while_the_file_is_busy_instead_of_hanging() {
        let folder = folder();
        let file = LogFile::new(&folder, "bridge");
        let now = SystemTime::now();
        file.append("antes", now);
        assert_eq!(file.while_held(|| file.try_append("no meio", now)), None);
        assert_eq!(file.try_append("depois", now), Some(Rotation::NotDue));
        assert_eq!(read(file.path()), "antes\ndepois\n");
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn a_released_file_drops_what_comes_later_so_its_folder_can_go_away() {
        let folder = folder();
        let file = LogFile::new(&folder, "bridge");
        let now = SystemTime::now();
        file.append("antes", now);
        file.release();
        assert_eq!(file.append("depois", now), Rotation::NotDue);
        assert_eq!(
            file.try_append("depois também", now),
            Some(Rotation::NotDue)
        );
        assert_eq!(read(file.path()), "antes\n");
        fs::remove_dir_all(&folder).unwrap();
        file.append("mais uma", now);
        assert!(!folder.exists());
        file.reopen();
        file.append("de volta", now);
        assert_eq!(read(file.path()), "de volta\n");
    }

    #[test]
    fn a_line_bigger_than_the_limit_does_not_turn_an_empty_file() {
        let folder = folder();
        let file = LogFile::new(&folder, "bridge").with_limits(10, 2, Duration::from_secs(3600));
        let start = SystemTime::now();
        assert_eq!(
            file.append("uma linha bem comprida", start),
            Rotation::NotDue
        );
        assert_eq!(file.append("outra", start), Rotation::Done);
        assert_eq!(
            read(folder.join("bridge.1.log")),
            "uma linha bem comprida\n"
        );
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn a_folder_that_cannot_exist_loses_the_line_and_nothing_else() {
        let blocker = folder();
        fs::create_dir_all(blocker.parent().unwrap()).unwrap();
        fs::write(&blocker, "um arquivo no lugar da pasta").unwrap();
        let file = LogFile::new(blocker.join("Logs"), "bridge");
        file.append("perdida", SystemTime::now());
        assert!(file.files().is_empty());
        fs::remove_file(blocker).ok();
    }

    #[test]
    fn each_computer_has_its_folder_and_the_mac_does_not_share_the_swift_file() {
        let windows = LogFile::standard(
            Computer::Windows,
            Some("C:\\Users\\dev\\AppData\\Local"),
            None,
        )
        .unwrap();
        assert!(
            windows
                .path()
                .ends_with(PathBuf::from("Bridge").join("Logs").join("bridge.log"))
        );
        let mac = LogFile::standard(Computer::Mac, None, Some("/Users/dev")).unwrap();
        assert_eq!(
            mac.path(),
            PathBuf::from("/Users/dev/Library/Logs/Bridge/bridge-tauri.log")
        );
        assert!(LogFile::standard(Computer::Windows, None, Some("/Users/dev")).is_none());
        assert!(LogFile::standard(Computer::Mac, None, Some("")).is_none());
    }

    #[test]
    fn the_time_is_written_in_utc_with_milliseconds() {
        assert_eq!(stamp(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            stamp(UNIX_EPOCH + Duration::from_millis(1_797_472_233_456)),
            "2026-12-17T01:50:33.456Z"
        );
        assert_eq!(
            stamp(UNIX_EPOCH + Duration::from_secs(1_709_251_199)),
            "2024-02-29T23:59:59.000Z"
        );
    }
}
