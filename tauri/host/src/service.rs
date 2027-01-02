use std::env::var_os;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use bridge_core::language::{TOLD_IN, now};

use crate::readiness::Known;

pub const NAME: &str = "bridge-host.service";
const MARK: &str = "# Escrito pelo bridge-host. Para o tirar: bridge-host uninstall\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    NoFolder,
    OddPath,
    NotOurs,
    NotWritten,
    System,
}

pub trait System {
    fn run(&self, program: &str, words: &[&str]) -> Option<String>;
}

pub struct Here;

impl System for Here {
    fn run(&self, program: &str, words: &[&str]) -> Option<String> {
        let mut command = Command::new(program);
        let told = command.args(words).stdin(Stdio::null()).output().ok()?;
        let said = String::from_utf8(told.stdout).ok()?;
        told.status.success().then(|| said.trim().to_owned())
    }
}

pub fn folder() -> Option<PathBuf> {
    let set = |name| {
        var_os(name)
            .map(PathBuf::from)
            .filter(|it| it.is_absolute())
    };
    let settings = set("XDG_CONFIG_HOME").or_else(|| Some(set("HOME")?.join(".config")))?;
    Some(settings.join("systemd").join("user"))
}

pub fn text(program: &Path) -> Option<String> {
    let path = program.to_str().filter(|_| program.is_absolute())?;
    let is_plain = |it: char| it.is_alphanumeric() || "/._+-@ ".contains(it);
    path.chars().all(is_plain).then(|| {
        format!(
            "{MARK}[Unit]\nDescription=Bridge\n\n[Service]\nEnvironment={TOLD_IN}={}\n\
             ExecStart=\"{path}\"\n\
             KillMode=process\nRestart=on-failure\nRestartSec=5\n\
             RestartPreventExitStatus=2 3 5\n\n[Install]\nWantedBy=default.target\n",
            now().code()
        )
    })
}

fn is_ours(place: &Path) -> io::Result<Option<bool>> {
    match fs::read_to_string(place) {
        Ok(text) => Ok(Some(text.starts_with(MARK))),
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(why) => Err(why),
    }
}

pub fn is_of_another(place: &Path) -> bool {
    !matches!(is_ours(place), Ok(None | Some(true)))
}

pub fn is_installed(folder: &Path) -> bool {
    matches!(is_ours(&folder.join(NAME)), Ok(Some(true)))
}

pub fn install(system: &impl System, folder: &Path, program: &Path) -> Result<(), Failed> {
    let text = text(program).ok_or(Failed::OddPath)?;
    let place = folder.join(NAME);
    if !is_ours(&place)
        .map_err(|_| Failed::NotWritten)?
        .unwrap_or(true)
    {
        return Err(Failed::NotOurs);
    }
    let written = fs::create_dir_all(folder).and_then(|()| fs::write(&place, text));
    written.map_err(|_| Failed::NotWritten)?;
    let user = |words: &[&str]| system.run("systemctl", &[&["--user"], words].concat());
    let is_on = user(&["daemon-reload"]).is_some() && user(&["enable", "--now", NAME]).is_some();
    is_on.then_some(()).ok_or(Failed::System)
}

pub fn uninstall(system: &impl System, folder: &Path) -> Result<bool, Failed> {
    let place = folder.join(NAME);
    match is_ours(&place).map_err(|_| Failed::NotWritten)? {
        None => return Ok(false),
        Some(false) => return Err(Failed::NotOurs),
        Some(true) => {}
    }
    let user = |words: &[&str]| system.run("systemctl", &[&["--user"], words].concat());
    user(&["disable", "--now", NAME]).ok_or(Failed::System)?;
    fs::remove_file(&place).map_err(|_| Failed::NotWritten)?;
    let _ = user(&["daemon-reload"]);
    Ok(true)
}

pub fn stopped_while<T, E>(
    system: &impl System,
    folder: Option<&Path>,
    acts: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    let Some(folder) = folder.filter(|it| is_installed(it)) else {
        return acts();
    };
    let user = |words: &[&str]| system.run("systemctl", &[&["--user"], words].concat());
    let was_on = user(&["is-active", NAME]).is_some();
    let _ = user(&["stop", NAME]);
    let done = acts();
    if done.is_ok() {
        let _ = uninstall(system, folder);
    } else if was_on {
        let _ = user(&["start", NAME]);
    }
    done
}

pub fn is_on(system: &impl System, folder: &Path) -> Known {
    if !is_installed(folder) {
        return Known::No;
    }
    let words = [
        "--user",
        "show",
        NAME,
        "--property=UnitFileState",
        "--value",
    ];
    match system.run("systemctl", &words).as_deref() {
        Some("enabled") => Known::Yes,
        Some("disabled") => Known::No,
        _ => Known::NotSeen,
    }
}

pub fn lingers(system: &impl System, user: u32) -> Known {
    let user = user.to_string();
    let words = ["show-user", &user, "--property=Linger", "--value"];
    match system.run("loginctl", &words).as_deref() {
        Some("yes") => Known::Yes,
        Some("no") => Known::No,
        _ => Known::NotSeen,
    }
}

pub fn stays_after_leaving(system: &impl System, user: u32) -> bool {
    lingers(system, user) == Known::Yes
}

pub fn stay_after_leaving(system: &impl System, user: u32) -> bool {
    let number = user.to_string();
    let words = ["--no-ask-password", "enable-linger", &number];
    stays_after_leaving(system, user)
        || (system.run("loginctl", &words).is_some() && stays_after_leaving(system, user))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::roster::tests::Folder;

    #[derive(Default)]
    struct Fake {
        ran: RefCell<Vec<String>>,
        refuses: &'static str,
        lingers: RefCell<bool>,
    }

    impl System for Fake {
        fn run(&self, program: &str, words: &[&str]) -> Option<String> {
            let line = format!("{program} {}", words.join(" "));
            let is_refused = !self.refuses.is_empty() && line.contains(self.refuses);
            self.ran.borrow_mut().push(line);
            if is_refused {
                return None;
            }
            if words.contains(&"enable-linger") {
                self.lingers.replace(true);
            }
            let lingers = if *self.lingers.borrow() { "yes" } else { "no" };
            Some(lingers.to_owned())
        }
    }

    const PROGRAM: &str = "/home/some one/.local/bin/bridge-host";

    #[test]
    fn it_is_installed_and_one_command_undoes_it() {
        let (folder, system) = (Folder::new(), Fake::default());
        let units = folder.0.join("systemd").join("user");
        assert_eq!(uninstall(&system, &units), Ok(false));
        assert!(!is_installed(&units));
        install(&system, &units, Path::new(PROGRAM)).unwrap();
        assert!(is_installed(&units));
        let text = fs::read_to_string(units.join(NAME)).unwrap();
        assert!(text.contains(&format!("\nExecStart=\"{PROGRAM}\"\n")));
        assert!(text.contains("\nEnvironment=BRIDGE_LANGUAGE=pt\n"));
        assert!(text.contains("\nKillMode=process\n"));
        install(&system, &units, Path::new(PROGRAM)).unwrap();
        system.ran.borrow_mut().clear();
        assert_eq!(uninstall(&system, &units), Ok(true));
        assert!(!units.join(NAME).exists());
        let ran = system.ran.borrow().join("\n");
        assert!(ran.starts_with("systemctl --user disable --now bridge-host.service"));
    }

    #[test]
    fn a_service_we_did_not_write_is_left_alone() {
        let (folder, system) = (Folder::new(), Fake::default());
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(folder.0.join(NAME), "[Service]\n").unwrap();
        let installed = install(&system, &folder.0, Path::new(PROGRAM));
        assert_eq!(installed, Err(Failed::NotOurs));
        assert_eq!(uninstall(&system, &folder.0), Err(Failed::NotOurs));
        assert!(system.ran.borrow().is_empty());
        assert!(folder.0.join(NAME).exists());
    }

    #[test]
    fn one_that_did_not_stop_is_not_said_to_be_gone() {
        let (folder, mut system) = (Folder::new(), Fake::default());
        install(&system, &folder.0, Path::new(PROGRAM)).unwrap();
        system.refuses = "disable";
        assert_eq!(uninstall(&system, &folder.0), Err(Failed::System));
        assert!(folder.0.join(NAME).exists());
    }

    #[test]
    fn what_needs_it_stopped_leaves_it_out_only_when_it_was_done() {
        let (folder, system) = (Folder::new(), Fake::default());
        let units = Some(folder.0.as_path());
        let none = stopped_while(&system, units, || Ok::<_, ()>(1));
        assert!(none == Ok(1) && system.ran.borrow().is_empty());
        install(&system, &folder.0, Path::new(PROGRAM)).unwrap();
        let last = || system.ran.borrow().last().cloned().unwrap();
        let refused = stopped_while(&system, units, || {
            assert!(last().contains(" stop "));
            Err::<(), _>(1)
        });
        assert!(refused == Err(1) && is_installed(&folder.0));
        assert!(last().contains(" start "));
        assert_eq!(stopped_while(&system, units, || Ok::<_, ()>(1)), Ok(1));
        assert!(!is_installed(&folder.0));
    }

    #[test]
    fn a_service_that_was_off_is_not_turned_on() {
        let (folder, mut system) = (Folder::new(), Fake::default());
        install(&system, &folder.0, Path::new(PROGRAM)).unwrap();
        system.refuses = "is-active";
        let _ = stopped_while(&system, Some(&folder.0), || Err::<(), _>(1));
        assert!(!system.ran.borrow().iter().any(|it| it.contains(" start ")));
    }

    #[test]
    fn a_path_the_system_would_read_otherwise_is_refused() {
        for odd in ["/a/\"b", "/a/%h/b", "/a/$b", "/a\nb", "/a\\b", "a/b"] {
            assert_eq!(text(Path::new(odd)), None, "{odd}");
        }
    }

    #[test]
    #[ignore = "the CI installs it for a real user: scripts/test-host-terminal.sh"]
    fn installs_in_a_real_system() {
        let program = var_os("KB_PROGRAM").unwrap();
        install(&Here, &folder().unwrap(), Path::new(&program)).unwrap();
    }

    #[test]
    fn it_says_it_stays_only_when_the_system_says_so() {
        let system = Fake::default();
        assert!(!stays_after_leaving(&system, 1000));
        assert!(stay_after_leaving(&system, 1000));
        let refuses = Fake {
            refuses: "enable-linger",
            ..Fake::default()
        };
        assert!(!stay_after_leaving(&refuses, 1000));
    }
}
