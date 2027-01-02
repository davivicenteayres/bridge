use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Output, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use bridge_core::Preset;
use serde_json::{Value, json};

use super::bridge::Bridge;
use crate::proof_folder::MADE_FOR_IT;

const PATIENCE: Duration = Duration::from_secs(90);
const AFTER_REOPENING: Duration = Duration::from_secs(15);
const UNTIL_THE_WINDOW_SHOWS: Duration = Duration::from_secs(10 * 60);
const UNTIL_NOBODY_ANSWERS: Duration = Duration::from_secs(5 * 60 + 30);
pub(super) const PROJECT: &str = "side-project";

#[derive(Clone)]
pub(super) struct Windows {
    pub(super) opener: PathBuf,
    pub(super) killer: PathBuf,
    pub(super) folder: String,
}

#[derive(Clone)]
pub(super) struct Programs {
    pub(super) host: PathBuf,
    pub(super) claude: PathBuf,
    pub(super) windows: Option<Windows>,
    pub(super) mac_opener: Option<PathBuf>,
}

pub(super) struct Place {
    pub(super) root: PathBuf,
    pub(super) name: &'static str,
    controls: bool,
    bridge: Bridge,
    pub(super) preset: String,
    programs: Programs,
}

pub(super) struct Typed {
    place: Place,
    program: Child,
    keyboard: ChildStdin,
    said: Arc<Mutex<String>>,
}

pub(super) struct Computer {
    pub(super) place: Place,
    program: Child,
    says: Arc<Mutex<ChildStdin>>,
    heard: mpsc::Receiver<Value>,
    unread: Vec<Value>,
    errands: u64,
}

pub(super) fn given(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("no {name}")))
}

impl Place {
    pub(super) fn new(name: &'static str, controls: bool) -> Self {
        Self::of(given("KB_REAL_HOST"), name, controls)
    }

    pub(super) fn of(host: PathBuf, name: &'static str, controls: bool) -> Self {
        let root = given("KB_TWO_FOLDER").join(name);
        std::fs::create_dir_all(root.join(PROJECT)).unwrap();
        let programs = Programs {
            host,
            claude: given("KB_FAKE_CLAUDE"),
            windows: None,
            mac_opener: None,
        };
        Self::with(name, root, controls, programs)
    }

    pub(super) fn with(
        name: &'static str,
        root: PathBuf,
        controls: bool,
        programs: Programs,
    ) -> Self {
        let place = Self {
            root,
            name,
            controls,
            bridge: Bridge::default(),
            preset: Preset::built_ins().remove(0).id,
            programs,
        };
        let project = place.root.join(PROJECT);
        place.makes(&project);
        let claude = place.claude_program();
        place.makes(claude.parent().unwrap());
        let data = if place.programs.mac_opener.is_some() {
            Some("Library/Application Support/KiwiBridge")
        } else {
            let windows = place.programs.windows.as_ref();
            windows.map(|_| "AppData/Roaming/KiwiBridge")
        };
        if let Some(data) = data {
            if place.programs.windows.is_some() {
                std::fs::write(&claude, std::fs::read(&place.programs.claude).unwrap()).unwrap();
            } else {
                std::fs::copy(&place.programs.claude, &claude).unwrap();
            }
            let ours = place.root.join(data);
            place.makes(&ours);
            let projects = json!({PROJECT: place.sees(&project)}).to_string();
            std::fs::write(ours.join("project-folders.json"), projects).unwrap();
            std::fs::write(ours.join(MADE_FOR_IT), "").unwrap();
        } else {
            std::fs::copy(&place.programs.claude, &claude).unwrap();
            let said = place.types(&["folder", "add", &place.sees(&project)], "");
            assert!(said.contains(PROJECT), "{said}");
        }
        place.claude(&["--settings", "{}"]);
        place
    }

    pub(super) fn has_a_window(&self) -> bool {
        self.programs.windows.is_some()
    }

    fn claude_program(&self) -> PathBuf {
        let windows = self.programs.windows.as_ref();
        let name = windows.map_or("claude", |_| "claude.exe");
        self.root.join(".local/bin").join(name)
    }

    fn makes(&self, folder: &Path) {
        if self.programs.windows.is_none() {
            return std::fs::create_dir_all(folder).unwrap();
        }
        let words = ["/d", "/c", "mkdir", &self.sees(folder)];
        let made = self.runs(Path::new("cmd.exe"), &words, &[], &self.root);
        assert!(output(made).status.success(), "{folder:?}");
    }

    pub(super) fn sees(&self, path: &Path) -> String {
        let inside = |it: &Windows| {
            let rest = path.strip_prefix(&self.root).ok()?.to_str()?;
            let whole = format!("{}\\{}", it.folder, rest.replace('/', "\\"));
            Some(whole.trim_end_matches('\\').to_owned())
        };
        let windows = self.programs.windows.as_ref();
        let plain = || path.to_str().unwrap().to_owned();
        windows.and_then(inside).unwrap_or_else(plain)
    }

    pub(super) fn finds(&self, said: &str) -> PathBuf {
        let Some(windows) = &self.programs.windows else {
            return PathBuf::from(said);
        };
        let (start, rest) = said.split_at(windows.folder.len());
        assert!(start.eq_ignore_ascii_case(&windows.folder), "{said}");
        let rest = rest.replace('\\', "/");
        self.root.join(rest.trim_start_matches('/'))
    }

    fn sets(&self) -> Vec<(&'static str, String)> {
        let root = self.sees(&self.root);
        if self.programs.mac_opener.is_some() {
            return vec![
                ("HOME", root.clone()),
                ("KB_FAKE_CLAUDE_HOME", root),
                ("BRIDGE_LANGUAGE", "pt".to_owned()),
            ];
        }
        if self.programs.windows.is_some() {
            return vec![
                ("USERPROFILE", root.clone()),
                ("APPDATA", self.sees(&self.root.join("AppData/Roaming"))),
                ("LOCALAPPDATA", self.sees(&self.root.join("AppData/Local"))),
                ("KB_FAKE_CLAUDE_HOME", root),
                ("BRIDGE_LANGUAGE", "pt".to_owned()),
            ];
        }
        vec![
            ("HOME", root.clone()),
            ("XDG_DATA_HOME", self.sees(&self.root.join("data"))),
            ("XDG_RUNTIME_DIR", self.sees(&session_folder(&self.root))),
            ("KB_FAKE_CLAUDE_HOME", root),
            ("BRIDGE_LANGUAGE", "pt".to_owned()),
        ]
    }

    fn runs(
        &self,
        program: &Path,
        words: &[&str],
        sets: &[(&str, String)],
        folder: &Path,
    ) -> Command {
        let windows = self.programs.windows.as_ref().map(|it| &it.opener);
        let Some(opener) = windows.or(self.programs.mac_opener.as_ref()) else {
            let mut plain = Command::new(program);
            let sets = sets.iter().map(|(name, value)| (name, value));
            plain.args(words).envs(sets).current_dir(folder);
            return plain;
        };
        let mut opener = Command::new(opener);
        opener.arg(self.sees(folder)).arg(sets.len().to_string());
        opener.args(sets.iter().map(|(name, value)| format!("{name}={value}")));
        opener.arg(self.sees(program)).args(words);
        opener
    }

    pub(super) fn types(&self, words: &[&str], answers: &str) -> String {
        let mut program = self.runs(&self.programs.host, words, &self.sets(), &self.root);
        program.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut program = program.spawn().unwrap();
        let mut keyboard = program.stdin.take().unwrap();
        keyboard.write_all(answers.as_bytes()).unwrap();
        drop(keyboard);
        let said = program.wait_with_output().unwrap();
        assert!(said.status.success(), "{words:?}: {said:?}");
        String::from_utf8(said.stdout).unwrap()
    }

    pub(super) fn at_the_window(
        &self,
        script: &str,
        words: &[&str],
        mut meanwhile: impl FnMut(&Path),
    ) {
        let window = self.root.join("window");
        self.makes(&window.join("asks"));
        let home = &self.programs.windows.as_ref().unwrap().folder;
        let (beside, _) = home.rsplit_once('\\').unwrap();
        let steps = self.root.join("../window/shots").join(script);
        let steps = steps.with_extension("txt");
        std::fs::create_dir_all(steps.parent().unwrap()).unwrap();
        let writes = std::fs::File::create(&steps).unwrap();
        let mut shows = Command::new(given("KB_TWO_SHELL"))
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(format!("{beside}\\window\\{script}"))
            .args(words)
            .stdin(Stdio::null())
            .stderr(writes.try_clone().unwrap())
            .stdout(writes)
            .spawn()
            .unwrap();
        let until = Instant::now() + UNTIL_THE_WINDOW_SHOWS;
        let has_shown = loop {
            for ask in std::fs::read_dir(window.join("asks")).unwrap() {
                let ask = ask.unwrap().path();
                if ask.extension().is_none_or(|it| it != "ask") {
                    continue;
                }
                let line: Value = serde_json::from_slice(&std::fs::read(&ask).unwrap()).unwrap();
                let answer = self.bridge.answers(&line).unwrap();
                std::fs::remove_file(&ask).unwrap();
                let part = ask.with_extension("answer");
                std::fs::write(&part, format!("{answer}\n")).unwrap();
                std::fs::rename(part, ask.with_extension("said")).unwrap();
            }
            meanwhile(&window);
            if let Some(ended) = shows.try_wait().unwrap() {
                break ended.success();
            }
            if Instant::now() > until {
                shows.kill().unwrap();
                break false;
            }
            std::thread::sleep(Duration::from_millis(30));
        };
        let said = String::from_utf8_lossy(&std::fs::read(&steps).unwrap()).into_owned();
        assert!(has_shown, "the window did not show it:\n{said}");
        println!("{said}");
    }

    pub(super) fn declines(&self, does: bool) {
        self.bridge.chip.lock().unwrap().declines = does;
    }

    fn copied(&self, name: &'static str) -> Self {
        let root = self.root.with_file_name(name);
        let copy = Command::new("cp")
            .arg("-a")
            .args([&self.root, &root])
            .status();
        assert!(copy.unwrap().success());
        Self {
            root,
            name,
            controls: self.controls,
            bridge: self.bridge.clone(),
            preset: self.preset.clone(),
            programs: self.programs.clone(),
        }
    }

    fn starts_over(&self) -> String {
        let mut program = self.runs(
            &self.programs.host,
            &["start-over"],
            &self.sets(),
            &self.root,
        );
        program
            .env("SSL_CERT_FILE", given("KB_TWO_ROOT"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut program = program.spawn().unwrap();
        let mut keyboard = program.stdin.take().unwrap();
        keyboard.write_all(b"sim\n").unwrap();
        drop(keyboard);
        let said = program.wait_with_output().unwrap();
        String::from_utf8(said.stdout).unwrap()
    }

    fn now_runs(mut self, host: &Path) -> Self {
        host.clone_into(&mut self.programs.host);
        self
    }

    fn claude(&self, words: &[&str]) -> String {
        let (claude, project) = (self.claude_program(), self.root.join(PROJECT));
        let said = output(self.runs(&claude, words, &self.sets(), &project));
        assert!(said.status.success(), "{words:?}: {said:?}");
        String::from_utf8(said.stdout).unwrap()
    }

    pub(super) fn agents(&self) -> Vec<Value> {
        serde_json::from_str(&self.claude(&["agents", "--json", "--all"])).unwrap()
    }

    pub(super) fn talk(&self, agent: &str) -> String {
        let projects = std::fs::read_dir(self.root.join(".claude/projects")).unwrap();
        let mut files = projects.map(|it| it.unwrap().path().join(format!("{agent}.jsonl")));
        let file = files.find(|it| it.is_file());
        file.map(|it| std::fs::read_to_string(it).unwrap())
            .unwrap_or_default()
    }

    pub(super) fn git(&self, words: &[&str]) -> String {
        self.git_in(&self.root.join(PROJECT), words)
    }

    pub(super) fn git_in(&self, folder: &Path, words: &[&str]) -> String {
        let nowhere = self
            .programs
            .windows
            .as_ref()
            .map_or("/dev/null", |_| "NUL");
        let sets = [("GIT_CONFIG_GLOBAL", nowhere.to_owned())];
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.invalid"];
        let words = [&who, words].concat();
        let name = self.programs.windows.as_ref().map_or("git", |_| "git.exe");
        let said = output(self.runs(Path::new(name), &words, &sets, folder));
        assert!(said.status.success(), "{words:?}: {said:?}");
        String::from_utf8(said.stdout).unwrap().trim().to_owned()
    }

    pub(super) fn write(&self, path: &str, text: &str) {
        let path = self.root.join(PROJECT).join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    pub(super) fn opens(self) -> Computer {
        let host = &self.programs.host;
        let mut program = self.runs(host, &["--join"], &self.sets(), &self.root);
        program
            .env("SSL_CERT_FILE", given("KB_TWO_ROOT"))
            .env_remove("KB_TEST_THIS_LINUX_CONTROLS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        if self.controls && self.programs.windows.is_none() {
            program.env("KB_TEST_THIS_LINUX_CONTROLS", "1");
        }
        let mut program = program.spawn().unwrap();
        let says = Arc::new(Mutex::new(program.stdin.take().unwrap()));
        let hears = BufReader::new(program.stdout.take().unwrap());
        let (tells, heard) = mpsc::channel();
        let (bridge, answers) = (self.bridge.clone(), Arc::clone(&says));
        std::thread::spawn(move || {
            for line in hears.lines().map_while(Result::ok) {
                let line: Value = serde_json::from_str(&line).unwrap();
                if let Some(answer) = bridge.answers(&line) {
                    let sent = writeln!(answers.lock().unwrap(), "{answer}");
                    if sent.is_err() {
                        return;
                    }
                } else if tells.send(line).is_err() {
                    return;
                }
            }
        });
        let mut computer = Computer {
            place: self,
            program,
            says,
            heard,
            unread: Vec::new(),
            errands: 0,
        };
        computer.until("it is ready", |line| line.get("ready").cloned());
        if computer.place.controls {
            computer.tells(&json!({"watch": true}));
        }
        computer
    }
}

impl Typed {
    pub(super) fn at(place: Place, words: &[&str]) -> Self {
        let host = &place.programs.host;
        let mut program = place.runs(host, words, &place.sets(), &place.root);
        program
            .env("SSL_CERT_FILE", given("KB_TWO_ROOT"))
            .env_remove("KB_TEST_THIS_LINUX_CONTROLS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        let mut program = program.spawn().unwrap();
        let keyboard = program.stdin.take().unwrap();
        let mut screen = program.stdout.take().unwrap();
        let said = Arc::new(Mutex::new(String::new()));
        let hears = Arc::clone(&said);
        std::thread::spawn(move || {
            let mut whole = Vec::new();
            let mut piece = [0; 1024];
            while let Ok(count @ 1..) = screen.read(&mut piece) {
                whole.extend_from_slice(&piece[..count]);
                *hears.lock().unwrap() = String::from_utf8_lossy(&whole).into_owned();
            }
        });
        Self {
            place,
            program,
            keyboard,
            said,
        }
    }

    pub(super) fn shows(&self, what: &str) -> String {
        let until = Instant::now() + PATIENCE;
        loop {
            let said = self.said.lock().unwrap().clone();
            if let Some((_, after)) = said.split_once(what) {
                return after.to_owned();
            }
            assert!(Instant::now() < until, "never showed {what}: {said}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    pub(super) fn types(&mut self, line: &str) {
        writeln!(self.keyboard, "{line}").unwrap();
    }

    pub(super) fn ends(mut self) -> Place {
        assert!(self.program.wait().unwrap().success());
        self.place
    }

    pub(super) fn root(&self) -> &Path {
        &self.place.root
    }

    pub(super) fn has_said(&self) -> String {
        self.said.lock().unwrap().clone()
    }

    pub(super) fn is_cut(mut self) -> Place {
        self.program.kill().unwrap();
        self.program.wait().unwrap();
        self.place
    }

    fn closes(self) {
        self.is_cut();
    }
}

fn session_folder(root: &Path) -> PathBuf {
    let folder = root.join("run");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
    folder
}

fn joins_by_the_terminal(home: &mut Computer) -> (Typed, String) {
    let mut enters = Typed::at(Place::new("third", false), &["login"]);
    enters.shows("Entrar com: 1 GitHub, 2 Google.");
    enters.types("1");
    enters.shows("digite este código: AB-CD");
    enters.shows("Este computador entrou na conta");
    let mut third = Typed::at(enters.ends(), &["join"]);
    third.shows("À espera do outro computador");
    let said = third.said.lock().unwrap().clone();
    assert!(!said.contains("Entrar com"), "{said}");
    let here = home.wants(&json!("join"));
    let shown_here = shown(&home.news(here, "met"));
    let after = third.shows("Digite no outro computador este número: ");
    let shown_there: String = after.chars().take(6).collect();
    third.shows("O número que o outro mostra:");
    third.types(&shown_here);
    types(home, here, &shown_there);
    let joined = home.news(here, "ended");
    let machine = text(&joined["joined"]["machine"]);
    third.shows("Os dois computadores estão juntos.");
    third.shows("Eles agem sem pedir confirmação");
    third.types("s");
    third.shows("já podem abrir agentes aqui");
    third.shows("A Bridge pode aceitar sozinha os avisos do Claude Code?");
    third.types("s");
    third.shows("como serviço do seu usuário?");
    third.types("n");
    third.shows("enquanto este terminal estiver aberto");
    for done in [
        "A Bridge está aberta",
        "Achei o Claude",
        "O Claude está na conta dele",
        "Os seus outros computadores podem",
        "A Bridge responde aos avisos",
    ] {
        third.shows(&format!("✓ {done}"));
    }
    (third, machine)
}

impl Computer {
    fn until(&mut self, what: &str, wants: impl Fn(&Value) -> Option<Value>) -> Value {
        self.until_within(PATIENCE, what, wants)
    }

    fn until_within(
        &mut self,
        patience: Duration,
        what: &str,
        wants: impl Fn(&Value) -> Option<Value>,
    ) -> Value {
        if let Some(at) = self.unread.iter().position(|line| wants(line).is_some()) {
            return wants(&self.unread.remove(at)).unwrap();
        }
        let until = Instant::now() + patience;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let line = self.heard.recv_timeout(left);
            let name = self.place.name;
            let line = line.unwrap_or_else(|why| {
                panic!("{name}, until {what}: {why}; unread {:?}", self.unread)
            });
            if let Some(found) = wants(&line) {
                return found;
            }
            self.unread.push(line);
        }
    }

    pub(super) fn tells(&self, what: &Value) {
        writeln!(self.says.lock().unwrap(), "{what}").unwrap();
    }

    pub(super) fn wants(&mut self, what: &Value) -> u64 {
        self.errands += 1;
        self.tells(&json!({"wants": {"errand": self.errands, "what": what}}));
        self.errands
    }

    pub(super) fn news(&mut self, errand: u64, name: &str) -> Value {
        self.until(name, |line| {
            let news = &line["news"];
            let what = &news["what"];
            if news["errand"] == json!(errand) && *what == json!(name) {
                return Some(json!(null));
            }
            let ended = &what["ended"];
            assert!(
                news["errand"] != json!(errand) || name == "ended" || ended.is_null(),
                "it ended before {name}: {ended}"
            );
            let is_it = news["errand"] == json!(errand);
            is_it.then(|| what.get(name).cloned()).flatten()
        })
    }

    fn has_ended(&mut self, errand: u64, within: Duration) -> Option<Value> {
        let until = Instant::now() + within;
        while let Ok(line) = self
            .heard
            .recv_timeout(until.saturating_duration_since(Instant::now()))
        {
            self.unread.push(line);
        }
        let ended = |line: &Value| {
            let (news, what) = (&line["news"], &line["news"]["what"]["ended"]);
            news["errand"] == json!(errand) && !what.is_null()
        };
        let at = self.unread.iter().position(ended)?;
        Some(self.unread.remove(at)["news"]["what"]["ended"].clone())
    }

    pub(super) fn does(&mut self, what: &Value) -> Value {
        let errand = self.wants(what);
        self.news(errand, "ended")
    }

    pub(super) fn enters(&mut self) {
        let errand = self.wants(&json!({"login": {"with": "github"}}));
        let page = self.news(errand, "openPage");
        let place = &self.place;
        let jar = place.sees(&place.root.join("cookies"));
        let root = given("KB_TWO_ROOT");
        let (curl, trusts) = if place.programs.windows.is_some() {
            ("C:\\Windows\\System32\\curl.exe", vec!["--ssl-no-revoke"])
        } else {
            ("curl", vec!["--cacert", root.to_str().unwrap()])
        };
        let beside = place.programs.host.with_file_name("curl");
        let curl = if beside.is_file() {
            beside
        } else {
            PathBuf::from(curl)
        };
        let url = page["url"].as_str().unwrap();
        let words = ["-sSfL", "--max-time", "30", "-b", "", "-c", &jar, url];
        let words = [words.as_slice(), trusts.as_slice()].concat();
        let said = output(place.runs(&curl, &words, &[], &place.root));
        assert!(said.status.success(), "{said:?}");
        let ended = self.news(errand, "ended");
        assert_eq!(ended["entered"]["name"], "pessoa", "{ended}");
    }

    pub(super) fn closes(mut self) -> Place {
        let keeps_none = Command::new("true")
            .stdin(Stdio::piped())
            .spawn()
            .unwrap()
            .stdin
            .take()
            .unwrap();
        drop(std::mem::replace(
            &mut *self.says.lock().unwrap(),
            keeps_none,
        ));
        assert!(self.program.wait().unwrap().success());
        self.place
    }

    pub(super) fn shows_in_the_window(self, other: Self, name: &str, agent: &str) -> [Self; 2] {
        let (place, mut other) = (self.closes(), Some(other));
        let mut closed = None;
        let words = ["-Linux", name, "-Agent", agent];
        place.at_the_window("ponte-windows.ps1", &words, |window| {
            if closed.is_none() && window.join("seen").exists() {
                closed = other.take().map(Self::closes);
            }
        });
        [place.opens(), closed.unwrap().opens()]
    }

    pub(super) fn reopens(self) -> Self {
        self.closes().opens()
    }

    fn changes_to(self, host: &Path) -> Self {
        self.closes().now_runs(host).opens()
    }

    pub(super) fn spent(&self) -> Duration {
        let said = std::fs::read_to_string(format!("/proc/{}/stat", self.program.id())).unwrap();
        let (_, after_the_name) = said.rsplit_once(')').unwrap();
        let ticks: u64 = after_the_name
            .split_whitespace()
            .skip(11)
            .take(4)
            .map(|it| it.parse::<u64>().unwrap())
            .sum();
        Duration::from_millis(ticks * 10)
    }

    pub(super) fn dies(&mut self) {
        if let Some(windows) = &self.place.programs.windows {
            let mut kills = Command::new(&windows.killer);
            kills.args(["/F", "/IM", "bridge-host.exe"]);
            assert!(output(kills).status.success());
        } else if self.place.programs.mac_opener.is_some() {
            let words = ["-KILL", "-x", "bridge-host"];
            let (kills, root) = (Path::new("/usr/bin/pkill"), &self.place.root);
            let killed = output(self.place.runs(kills, &words, &[], root));
            assert!(killed.status.success());
        } else {
            self.program.kill().unwrap();
        }
        self.program.wait().unwrap();
    }

    pub(super) fn dies_and_reopens(mut self) -> Self {
        self.dies();
        self.place.opens()
    }

    pub(super) fn agent(&self, name: &str) -> Option<Value> {
        let mut agents = self.place.agents().into_iter();
        agents.find(|it| it["name"] == name)
    }

    pub(super) fn id_of(&self, name: &str) -> String {
        let agent = self.agent(name);
        let agent = agent.unwrap_or_else(|| panic!("no {name} in {:?}", self.place.agents()));
        agent["sessionId"].as_str().unwrap().to_owned()
    }

    pub(super) fn was_asked(&self, what: &str) -> usize {
        let chip = self.place.bridge.chip.lock().unwrap();
        chip.asked.get(what).copied().unwrap_or_default()
    }

    pub(super) fn declines(&self, does: bool) {
        self.place.declines(does);
    }

    pub(super) fn is_held_until_the_person_says_yes(&mut self, other: &str) {
        self.declines(true);
        let until = Instant::now() + PATIENCE;
        loop {
            let ended = self.does(&json!({"agents": {"on": other}}));
            if ended == "notConfirmed" {
                return;
            }
            assert!(ended["done"].is_null(), "it saw without a yes: {ended}");
            assert!(Instant::now() < until, "it never asked the person: {ended}");
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    fn comes_back_to(&mut self, other: &str, agent: &str) -> Duration {
        let since = Instant::now();
        assert!(is_listed(&self.reaches(other), agent));
        let took = since.elapsed();
        step(&format!("voltou a chegar em {took:.1?}"));
        assert!(took < AFTER_REOPENING, "too slow for a person: {took:?}");
        took
    }

    pub(super) fn still_has(&mut self, other: &str) {
        self.until("the other in the list", |line| {
            let all = line["computers"].as_array()?;
            let has = all.iter().any(|it| it["machine"] == other);
            has.then_some(Value::Null)
        });
    }

    pub(super) fn forgets_what_was_said(&mut self) {
        while self.heard.try_recv().is_ok() {}
        self.unread.clear();
    }

    pub(super) fn is_told(&mut self, other: &str, hows: &[&str], within: Duration) -> Duration {
        let since = Instant::now();
        self.until_within(within, &format!("the road is {hows:?}"), |line| {
            let path = &line["path"];
            let is_it = path["machine"] == other && hows.iter().any(|how| path["how"] == *how);
            is_it.then_some(Value::Null)
        });
        since.elapsed()
    }

    pub(super) fn reaches(&mut self, other: &str) -> Value {
        let until = Instant::now() + PATIENCE;
        loop {
            let ended = self.does(&json!({"agents": {"on": other}}));
            if ended["done"]["agents"].is_object() {
                return ended["done"]["agents"].clone();
            }
            assert!(
                Instant::now() < until,
                "it never reached the other: {ended}"
            );
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

impl Computer {
    fn finds_two_of(&mut self, other: &str) {
        let until = Instant::now() + PATIENCE;
        let is_it = |one: &Value| one["machine"] == other && one["stopped"] == "twoOfIt";
        loop {
            let ended = self.does(&json!({"agents": {"on": other}}));
            assert!(ended["done"]["agents"].is_null(), "the copy answered");
            let all = self
                .unread
                .iter()
                .filter_map(|it| it["computers"].as_array());
            if all.flatten().any(is_it) {
                return;
            }
            assert!(Instant::now() < until, "it never saw the copy: {ended}");
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    fn sends_nothing_to(&mut self, other: &str) {
        let until = Instant::now() + AFTER_REOPENING;
        while Instant::now() < until {
            let ended = self.does(&json!({"agents": {"on": other}}));
            assert!(ended == "noRoad" || ended == "forgotten", "{ended}");
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    fn hears_it_was_forgotten(&mut self) {
        self.until("it was forgotten", |line| {
            let by = line["forgotYou"].as_array()?;
            (!by.is_empty()).then_some(Value::Null)
        });
    }
}

pub(super) struct Copied {
    pub(super) home: Computer,
    pub(super) server: Computer,
    copy: Place,
    on: String,
}

pub(super) fn is_copied_and_caught(home: Computer, server: Computer, on: &str) -> Copied {
    step("copiar a pasta do que recebe, e seguir com o original: nada muda");
    let place = server.closes();
    let copy = place.copied("copy");
    let server = place.opens();
    let mut home = home.reopens();
    home.reaches(on);

    step("fechar o original e abrir a cópia: é apanhada, e nenhuma ordem passa");
    let place = server.closes();
    let copied = copy.opens();
    home.finds_two_of(on);
    home.sends_nothing_to(on);
    let copy = copied.closes();

    step("o original também fica parado, mesmo depois de reabrir os dois");
    let server = place.opens();
    let mut home = home.reopens();
    home.finds_two_of(on);
    home.sends_nothing_to(on);
    Copied {
        home,
        server,
        copy,
        on: on.to_owned(),
    }
}

impl Copied {
    pub(super) fn the_good_one_comes_back(self) -> (Computer, Computer, String) {
        let Self {
            mut home,
            mut server,
            copy,
            on,
        } = self;
        step("esquecer aqui, e recomeçar e juntar o bom");
        assert_eq!(home.does(&json!({"forget": {"machine": on}})), "forgot");
        server.hears_it_was_forgotten();
        let place = server.closes();
        let said = place.starts_over();
        assert!(said.contains("Este computador recomeçou"), "{said}");
        let mut server = place.opens();
        server.enters();
        let here = home.wants(&json!("join"));
        let [here, _] = join(&mut home, here, &mut server, true);
        let now = text(&here["joined"]["machine"]);
        assert_ne!(now, on);
        home.reaches(&now);

        step("a cópia que ficou de fora continua de fora");
        let copied = copy.opens();
        home.sends_nothing_to(&on);
        home.reaches(&now);
        copied.closes();
        (home, server, now)
    }
}

fn shown(met: &Value) -> String {
    text(&met["number"])
}

fn types(one: &Computer, errand: u64, number: &str) {
    one.tells(&json!({"typed": {"errand": errand, "number": number}}));
}

pub(super) fn join(
    one: &mut Computer,
    here: u64,
    other: &mut Computer,
    is_right: bool,
) -> [Value; 2] {
    let there = other.wants(&json!("join"));
    let shown_here = shown(&one.news(here, "met"));
    let shown_there = shown(&other.news(there, "met"));
    assert_ne!(shown_here, shown_there);
    let number = if is_right { &shown_there } else { &shown_here };
    types(one, here, number);
    types(other, there, &shown_here);
    [one.news(here, "ended"), other.news(there, "ended")]
}

struct AsksForAYes {
    at_server: u64,
    at_new: u64,
    request: Value,
    shown_by_new: String,
}

fn asks_for_a_yes(
    home: &mut Computer,
    server: &mut Computer,
    new: &mut Computer,
    on: &str,
) -> AsksForAYes {
    let (at_server, at_new) = (server.wants(&json!("join")), new.wants(&json!("join")));
    let shown_by_server = shown(&server.news(at_server, "met"));
    let shown_by_new = shown(&new.news(at_new, "met"));
    types(server, at_server, &shown_by_new);
    types(new, at_new, &shown_by_server);
    server.news(at_server, "waitsForAVouch");
    new.news(at_new, "waitsForAVouch");
    let request = home.until("it is asked for a yes", |line| {
        let asked = line["vouchAsked"].as_array()?.first()?;
        assert_eq!(asked["on"], on, "{asked}");
        (asked["answered"] == false).then(|| asked["request"].clone())
    });
    AsksForAYes {
        at_server,
        at_new,
        request,
        shown_by_new,
    }
}

fn is_asked_nothing(home: &mut Computer) {
    home.until("nothing is asked any more", |line| {
        let asked = line["vouchAsked"].as_array()?;
        asked.is_empty().then_some(Value::Null)
    });
}

fn a_second_one_that_controls_needs_a_yes(home: &mut Computer, server: &mut Computer, on: &str) {
    let mut second = Place::new("second", true).opens();
    second.enters();

    step("um segundo que controla: o número errado não o deixa entrar");
    let asks = asks_for_a_yes(home, server, &mut second, on);
    let number = &asks.shown_by_new;
    let wrong = if number == "000000" {
        "000001"
    } else {
        "000000"
    };
    let answer = json!({"vouch": {"request": asks.request, "typed": wrong}});
    assert_eq!(home.does(&answer)["notDone"], "wrongNumber");
    let ended = server.news(asks.at_server, "ended");
    assert_eq!(ended["notDone"], "wrongNumberThere", "{ended}");
    let ended = second.news(asks.at_new, "ended");
    assert_eq!(ended["notDone"], "wrongNumberThere", "{ended}");
    is_asked_nothing(home);

    step("um segundo que controla: sem resposta, o tempo acaba e nada fica ligado");
    let asks = asks_for_a_yes(home, server, &mut second, on);
    for (one, errand) in [(&mut *server, asks.at_server), (&mut second, asks.at_new)] {
        let ended = one.until_within(UNTIL_NOBODY_ANSWERS, "nobody answered", |line| {
            let news = &line["news"];
            let ended = &news["what"]["ended"];
            (news["errand"] == json!(errand) && !ended.is_null()).then(|| ended.clone())
        });
        let why = &ended["notDone"];
        assert!(why == "expired" || why == "otherStopped", "{ended}");
    }
    is_asked_nothing(home);
    let refused = second.does(&json!({"agents": {"on": on}}));
    assert!(refused["done"].is_null(), "it saw without a yes: {refused}");

    step("um segundo que controla: com o sim, entra, e o primeiro continua");
    let asks = asks_for_a_yes(home, server, &mut second, on);
    let answer = json!({"vouch": {"request": asks.request, "typed": asks.shown_by_new}});
    assert_eq!(home.does(&answer), "vouched");
    let ended = server.news(asks.at_server, "ended");
    assert!(ended["joined"].is_object(), "{ended}");
    let ended = second.news(asks.at_new, "ended");
    assert_eq!(ended["joined"]["machine"], on, "{ended}");
    is_asked_nothing(home);
    second.reaches(on);
    home.reaches(on);
}

fn gives_up(one: &mut Computer, errand: u64) {
    one.tells(&json!({"givesUp": {"errand": errand}}));
    assert_eq!(one.news(errand, "ended"), "givenUp");
}

fn waits_while_the_other_gives_up(one: &mut Computer, other: &mut Computer) -> u64 {
    for _ in 0..5 {
        let here = one.wants(&json!("join"));
        one.news(here, "waitsForOther");
        let there = other.wants(&json!("join"));
        gives_up(other, there);
        match one.has_ended(here, Duration::from_secs(4)) {
            None => return here,
            Some(ended) => assert_eq!(ended["notDone"], "otherStopped"),
        }
    }
    panic!("it never waited for another try");
}

fn output(mut program: Command) -> Output {
    program.stdin(Stdio::null()).output().unwrap()
}

pub(super) fn seen(home: &mut Computer, on: &Value, agent: &str) -> Value {
    let looked = home.does(&json!({"code": {"on": on, "agent": agent}}));
    assert!(looked["code"]["seen"].is_string(), "{looked}");
    looked["code"]["seen"].clone()
}

pub(super) fn asks_first(home: &mut Computer, errand: u64) -> (String, Value) {
    home.until("a question or the end", |line| {
        let news = &line["news"];
        let which = ["ordersClaude", "ended"];
        let which = which.iter().find(|it| !news["what"][**it].is_null())?;
        let is_it = news["errand"] == json!(errand);
        is_it.then(|| json!([which, news["what"][*which]]))
    })
    .as_array()
    .map(|it| (text(&it[0]), it[1].clone()))
    .unwrap()
}

pub(super) fn until_true(what: &str, is_true: impl Fn() -> bool) {
    let until = Instant::now() + PATIENCE;
    while !is_true() {
        assert!(Instant::now() < until, "never: {what}");
        std::thread::sleep(Duration::from_millis(500));
    }
}

pub(super) fn is_untouched(home: &Computer) {
    let place = &home.place;
    assert_eq!(place.git(&["branch", "--show-current"]), "main");
    assert_eq!(place.git(&["status", "--porcelain"]), "");
}

fn moves_with_its_code(
    mut home: Computer,
    server: &mut Computer,
    on: &str,
    agent: &str,
    preset: &str,
) -> Computer {
    let there = &server.place;
    there.git(&["init", "-q", "-b", "main"]);
    there.write("a.txt", "a\n");
    there.write(".gitignore", ".env\n");
    there.git(&["add", "-A"]);
    there.git(&["commit", "-qm", "first"]);
    let source = there.root.join(PROJECT);
    home.place
        .git(&["clone", "-q", source.to_str().unwrap(), "."]);
    there.git(&["switch", "-q", "-c", "work"]);
    there.write("b.txt", "committed\n");
    there.git(&["add", "-A"]);
    there.git(&["commit", "-qm", "second"]);
    there.write("a.txt", "changed\n");
    there.write("new.txt", "new\n");
    there.write(".env", "only-there\n");
    there.write(".claude/settings.json", "{}\n");
    let landing = json!({"kind": "claude", "name": "docs-1", "preset": home.place.preset, "project": PROJECT});
    let bring = |seen: Value| json!({"bringHere": {"from": on, "agent": agent, "landing": landing, "code": seen}});

    step("trazer com o código: dizer não às ordens do Claude deixa tudo como estava");
    let sha = seen(&mut home, &json!(on), agent);
    let errand = home.wants(&bring(sha.clone()));
    let (which, asked) = asks_first(&mut home, errand);
    assert_eq!(which, "ordersClaude", "{asked}");
    assert_eq!(asked["changes"][0]["path"], ".claude/settings.json");
    home.tells(&json!({"givesUp": {"errand": errand}}));
    let ended = home.news(errand, "ended");
    assert!(!ended["moved"]["stayed"].is_null(), "{ended}");
    is_untouched(&home);
    let is_back = |server: &Computer| {
        server
            .agent("docs-1")
            .is_some_and(|it| !it["pid"].is_null())
    };
    until_true("the agent is back", || is_back(server));

    step("trazer com o código: a Bridge morre a meio da pergunta, e o agente volta a ligar-se");
    let errand = home.wants(&bring(sha.clone()));
    assert_eq!(asks_first(&mut home, errand).0, "ordersClaude");
    home = home.dies_and_reopens();
    until_true("the agent is back", || is_back(server));
    is_untouched(&home);
    assert_eq!(home.agent("docs-1"), None);

    step("trazer com o código: com o sim, abre numa pasta à parte");
    home.reaches(on);
    let sha = seen(&mut home, &json!(on), agent);
    let errand = home.wants(&bring(sha));
    assert_eq!(asks_first(&mut home, errand).0, "ordersClaude");
    home.tells(&json!({"goesOn": {"errand": errand}}));
    let ended = home.news(errand, "ended");
    assert_eq!(ended["moved"]["arrived"], "awake", "{ended}");
    assert_eq!(server.agent("docs-1"), None);
    is_untouched(&home);
    let here = home.agent("docs-1").unwrap();
    let apart = PathBuf::from(here["cwd"].as_str().unwrap());
    assert_ne!(apart, home.place.root.join(PROJECT));
    let read = |path: &str| std::fs::read_to_string(apart.join(path)).ok();
    assert_eq!(
        home.place.git_in(&apart, &["branch", "--show-current"]),
        "work"
    );
    assert_eq!(read("a.txt").as_deref(), Some("changed\n"));
    assert_eq!(read("b.txt").as_deref(), Some("committed\n"));
    assert_eq!(read("new.txt").as_deref(), Some("new\n"));
    assert_eq!(read(".env"), None);

    step("levar de volta com o código: o que mudou aqui chega lá");
    std::fs::write(apart.join("a.txt"), "changed here\n").unwrap();
    let sha = seen(&mut home, &Value::Null, agent);
    let landing = json!({"kind": "claude", "name": "docs-1", "preset": preset, "project": PROJECT});
    let send = json!({"sendAway": {"to": on, "agent": agent, "landing": landing, "code": sha}});
    let errand = home.wants(&send);
    let (word, ended) = asks_first(&mut home, errand);
    assert_eq!(word, "ended", "{ended}");
    assert_eq!(ended["moved"]["arrived"], "awake", "{ended}");
    assert_eq!(home.agent("docs-1"), None);
    let there = server.place.root.join(PROJECT);
    let text = std::fs::read_to_string(there.join("a.txt")).unwrap();
    assert_eq!(text, "changed here\n");
    assert_eq!(
        std::fs::read_to_string(there.join(".env")).unwrap(),
        "only-there\n"
    );
    home
}

pub(super) fn text(value: &Value) -> String {
    value.as_str().unwrap().to_owned()
}

fn the_server_answers(does: bool) {
    let signal = if does { "-CONT" } else { "-STOP" };
    let mut kill = Command::new("kill");
    let told = kill.arg(signal).arg(given("KB_TWO_DOOR")).status();
    assert!(told.unwrap().success());
}

pub(super) fn step(what: &str) {
    eprintln!("dois computadores: {what}");
}

pub(super) fn is_listed(list: &Value, agent: &str) -> bool {
    let agents = list["agents"].as_array().unwrap();
    agents.iter().any(|it| it["id"] == agent)
}

#[test]
#[ignore = "opens two real programs on the network and a server: only the CI runs it"]
fn two_real_computers_enter_join_and_use_each_other_until_one_forgets() {
    let mut home = Place::new("home", true).opens();
    let mut server = Place::new("server", false).opens();

    step("entrar na mesma conta");
    home.enters();
    server.enters();

    step("um número errado não junta");
    let here = home.wants(&json!("join"));
    let [wrong, _] = join(&mut home, here, &mut server, false);
    assert_eq!(wrong["notDone"], "wrongNumber");

    step("um desiste depois de o outro ver o número");
    let (here, there) = (home.wants(&json!("join")), server.wants(&json!("join")));
    home.news(here, "met");
    server.news(there, "met");
    gives_up(&mut server, there);
    assert_eq!(home.news(here, "ended")["notDone"], "otherStopped");

    step("um desiste antes, o outro espera, e a segunda tentativa junta-os");
    let here = waits_while_the_other_gives_up(&mut home, &mut server);
    let [here, there] = join(&mut home, here, &mut server, true);
    let on = text(&here["joined"]["machine"]);
    let ours = text(&there["joined"]["machine"]);
    assert_ne!(on, ours);

    step("sem o sim da pessoa, nem ver nem abrir");
    let preset = server.place.preset.clone();
    let open = |name: &str| {
        let opening = json!({"kind": "claude", "preset": preset, "project": PROJECT, "name": name, "message": "olá"});
        json!({"open": {"on": on, "opening": opening}})
    };
    home.is_held_until_the_person_says_yes(&on);
    assert_eq!(home.does(&open("recusado")), "notConfirmed");
    assert_eq!(server.agent("recusado"), None);
    home.declines(false);

    step("com o sim do dia, ver; abrir, só depois do sim dado no terminal do outro");
    let list = home.reaches(&on);
    assert_eq!(list["agents"], json!([]));
    assert_eq!(list["presets"], json!([]));
    assert_eq!(
        home.does(&open("cedo")),
        json!({"done": {"notDone": "presetClosed"}})
    );
    let said = server.place.types(&["allow"], "\nn\n");
    assert!(said.contains("Eles agem sem pedir confirmação"), "{said}");
    assert_eq!(home.reaches(&on)["presets"], json!([]));
    server.place.types(&["allow"], "s\ns\n");
    let list = home.reaches(&on);
    let presets = list["presets"].as_array().unwrap();
    assert!(
        presets.iter().any(|it| it["id"] == preset.as_str()),
        "{list}"
    );
    assert_eq!(list["projects"], json!([PROJECT]));
    let opened = home.does(&open("docs-1"));
    assert_eq!(opened["done"]["opened"]["name"], "docs-1", "{opened}");
    let first = server.id_of("docs-1");
    assert!(is_listed(&home.reaches(&on), &first));

    step("mandar mensagem");
    let words = "duas linhas\ne um é";
    let say = json!({"say": {"on": on, "saying": {"agent": first, "text": words}}});
    let said = home.does(&say);
    assert_eq!(said["done"]["said"], "delivered", "{said}");
    assert!(server.place.talk(&first).contains("e um é"));

    step("trazer");
    let landing = json!({"kind": "claude", "name": "docs-1", "preset": home.place.preset, "project": PROJECT});
    let bring = json!({"bringHere": {"from": on, "agent": first, "landing": landing}});
    let moved = home.does(&bring);
    assert_eq!(moved["moved"]["arrived"], "awake", "{moved}");
    assert_eq!(server.agent("docs-1"), None);
    assert_eq!(home.id_of("docs-1"), first);
    assert!(home.place.talk(&first).contains("e um é"));

    step("levar de volta");
    let landing = json!({"kind": "claude", "name": "docs-1", "preset": preset, "project": PROJECT});
    let send = json!({"sendAway": {"to": on, "agent": first, "landing": landing}});
    let moved = home.does(&send);
    assert_eq!(moved["moved"]["arrived"], "awake", "{moved}");
    assert_eq!(home.agent("docs-1"), None);
    assert_eq!(server.id_of("docs-1"), first);

    let home = moves_with_its_code(home, &mut server, &on, &first, &preset);

    step("fechar e reabrir os dois");
    let (mut home, mut server) = (home.reopens(), server.reopens());
    let since = Instant::now();
    home.is_held_until_the_person_says_yes(&on);
    let took = since.elapsed();
    step(&format!("os dois acharam-se em {took:.1?}"));
    assert!(took < AFTER_REOPENING, "too slow for a person: {took:?}");
    home.declines(false);
    assert!(is_listed(&home.reaches(&on), &first));

    let mut slowest = took;
    for (is_up, how) in [(true, "com o servidor"), (false, "com o servidor calado")] {
        the_server_answers(is_up);
        step(&format!("reabrir só quem controla, {how}"));
        home = home.reopens();
        slowest = slowest.max(home.comes_back_to(&on, &first));
        step(&format!("reabrir só quem recebe, {how}"));
        server = server.reopens();
        slowest = slowest.max(home.comes_back_to(&on, &first));
        step(&format!("reabrir os dois, {how}"));
        (home, server) = (home.reopens(), server.reopens());
        slowest = slowest.max(home.comes_back_to(&on, &first));
    }
    the_server_answers(true);

    step("parar");
    let stop = json!({"stop": {"on": on, "agent": {"agent": first}}});
    let stopped = home.does(&stop);
    assert!(stopped["done"]["stopped"].is_object(), "{stopped}");
    let left = server.agent("docs-1");
    assert!(left.is_none_or(|it| it["pid"].is_null()));

    step("um terceiro entra e junta-se só pelo terminal, e abre na pasta padrão");
    let (third, by_terminal) = joins_by_the_terminal(&mut home);
    let list = home.reaches(&by_terminal);
    let presets = list["presets"].as_array().unwrap();
    assert!(
        presets.iter().any(|it| it["id"] == preset.as_str()),
        "{list}"
    );
    let opening = json!({"kind": "claude", "preset": preset, "name": "novo", "message": "olá"});
    let opened = home.does(&json!({"open": {"on": by_terminal, "opening": opening}}));
    assert_eq!(opened["done"]["opened"]["name"], "novo", "{opened}");
    let agents = third.place.agents();
    let opened = agents.iter().find(|it| it["name"] == "novo").unwrap();
    let folder = opened["cwd"].as_str().unwrap();
    assert!(folder.ends_with("/Bridge"), "{agents:?}");
    third.closes();

    a_second_one_that_controls_needs_a_yes(&mut home, &mut server, &on);

    step("sair da conta: não atende, e o outro continua");
    assert_eq!(server.does(&json!("logout")), "leftAccount");
    let until = Instant::now() + AFTER_REOPENING;
    while Instant::now() < until {
        let refused = home.does(&open("fora"));
        assert!(refused["done"].is_null(), "{refused}");
        std::thread::sleep(Duration::from_secs(1));
    }
    assert_eq!(server.agent("fora"), None);
    let still = home.does(&json!("account"));
    assert!(still["account"].is_object(), "{still}");

    step("entrar outra vez na mesma conta: volta sem juntar");
    server.enters();
    home.reaches(&on);

    step("esquecer");
    assert_eq!(server.does(&json!({"forget": {"machine": ours}})), "forgot");
    let refused = home.does(&open("depois"));
    assert_eq!(refused, "forgotten");
    let (mut home, server) = (home.reopens(), server.reopens());
    let until = Instant::now() + slowest + AFTER_REOPENING;
    let mut said = Vec::new();
    while Instant::now() < until {
        let refused = home.does(&open("depois"));
        assert!(refused == "noRoad" || refused == "forgotten", "{refused}");
        if said.last() != Some(&refused) {
            said.push(refused);
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    assert_eq!(server.agent("depois"), None);
    step(&format!(
        "recusado sempre, por {:.0?}: {said:?}",
        slowest + AFTER_REOPENING
    ));
}

#[test]
#[ignore = "opens two real programs on the network and a server: only the CI runs it"]
fn a_copied_computer_is_caught_with_the_server_silent_and_the_good_one_comes_back() {
    let mut home = Place::new("at-home", true).opens();
    let mut server = Place::new("machine", false).opens();
    home.enters();
    server.enters();
    let here = home.wants(&json!("join"));
    let [here, _] = join(&mut home, here, &mut server, true);
    let on = text(&here["joined"]["machine"]);
    home.reaches(&on);
    the_server_answers(false);
    let caught = is_copied_and_caught(home, server, &on);
    the_server_answers(true);
    caught.the_good_one_comes_back();
}

struct Pair {
    home: Computer,
    server: Computer,
    on: String,
    agent: String,
}

impl Pair {
    fn awake_on(one: &Computer) -> Value {
        let agent = one.agent("docs-1").unwrap();
        assert!(!agent["pid"].is_null(), "{agent}");
        agent["pid"].clone()
    }

    fn still_works(&mut self, how: &str) {
        step(&format!(
            "{how}: veem-se sem juntar de novo, e a mensagem chega"
        ));
        let list = self.home.reaches(&self.on);
        assert!(is_listed(&list, &self.agent), "{list}");
        let presets = list["presets"].as_array().unwrap();
        let preset = self.server.place.preset.as_str();
        assert!(presets.iter().any(|it| it["id"] == preset), "{list}");
        assert_eq!(list["projects"], json!([PROJECT]));
        let saying = json!({"agent": self.agent, "text": how});
        let said = self
            .home
            .does(&json!({"say": {"on": self.on, "saying": saying}}));
        assert_eq!(said["done"]["said"], "delivered", "{how}: {said}");
        assert!(self.server.place.talk(&self.agent).contains(how));
    }

    fn goes_and_comes_back(&mut self, how: &str) {
        step(&format!("{how}: trazer e levar de volta"));
        let (on, agent) = (&self.on, &self.agent);
        let landing = |place: &Place| json!({"kind": "claude", "name": "docs-1", "preset": place.preset, "project": PROJECT});
        let landing_here = landing(&self.home.place);
        let bring = json!({"bringHere": {"from": on, "agent": agent, "landing": landing_here}});
        let moved = self.home.does(&bring);
        assert_eq!(moved["moved"]["arrived"], "awake", "{how}: {moved}");
        assert_eq!(self.server.agent("docs-1"), None);
        assert_eq!(&self.home.id_of("docs-1"), agent);
        assert!(self.home.place.talk(agent).contains(how));
        let landing_there = landing(&self.server.place);
        let send = json!({"sendAway": {"to": on, "agent": agent, "landing": landing_there}});
        let moved = self.home.does(&send);
        assert_eq!(moved["moved"]["arrived"], "awake", "{how}: {moved}");
        assert_eq!(self.home.agent("docs-1"), None);
        assert_eq!(&self.server.id_of("docs-1"), agent);
    }

    fn changes(mut self, home: &Path, server: &Path, how: &str) -> Self {
        let pid = Self::awake_on(&self.server);
        if self.home.place.programs.host != home {
            self.home = self.home.changes_to(home);
        }
        if self.server.place.programs.host != server {
            self.server = self.server.changes_to(server);
        }
        assert_eq!(Self::awake_on(&self.server), pid, "{how}: the agent stays");
        self.still_works(how);
        self.goes_and_comes_back(how);
        self
    }

    fn changes_halfway(mut self, home: &Path, how: &str) -> Self {
        step(&format!(
            "{how}: a mudança a meio desfaz-se, e o agente volta"
        ));
        let on = json!(self.on);
        let sha = seen(&mut self.home, &on, &self.agent);
        let landing = json!({"kind": "claude", "name": "docs-1", "preset": self.home.place.preset, "project": PROJECT});
        let bring = json!({"bringHere": {"from": on, "agent": self.agent, "landing": landing, "code": sha}});
        let errand = self.home.wants(&bring);
        let (which, asked) = asks_first(&mut self.home, errand);
        assert_eq!(which, "ordersClaude", "{asked}");
        self.home.dies();
        self.home = self.home.place.now_runs(home).opens();
        let server = &self.server;
        let is_back = || {
            let agent = server.agent("docs-1");
            agent.is_some_and(|it| !it["pid"].is_null())
        };
        until_true("the agent is back", is_back);
        is_untouched(&self.home);
        assert_eq!(self.home.agent("docs-1"), None);
        self.still_works(how);
        self
    }

    fn has_code(&self) {
        let there = &self.server.place;
        there.git(&["init", "-q", "-b", "main"]);
        there.write("a.txt", "a\n");
        there.git(&["add", "-A"]);
        there.git(&["commit", "-qm", "first"]);
        let source = there.root.join(PROJECT);
        let source = source.to_str().unwrap();
        self.home.place.git(&["clone", "-q", source, "."]);
        there.write(".claude/settings.json", "{}\n");
    }
}

#[test]
#[ignore = "opens two real programs on the network and a server: only the CI runs it"]
fn an_update_on_one_side_at_a_time_and_the_way_back_lose_nothing() {
    let (before, now) = (given("KB_BEFORE_HOST"), given("KB_REAL_HOST"));
    let opens = |name, controls| Place::of(before.clone(), name, controls).opens();
    let (mut home, mut server) = (opens("home-before", true), opens("server-before", false));
    step("com a versão de antes nos dois: entrar, juntar e abrir um agente");
    home.enters();
    server.enters();
    let here = home.wants(&json!("join"));
    let [here, _] = join(&mut home, here, &mut server, true);
    let on = text(&here["joined"]["machine"]);
    server.place.types(&["allow"], "s\ns\n");
    home.reaches(&on);
    let preset = &server.place.preset;
    let opening = json!({"kind": "claude", "preset": preset, "project": PROJECT, "name": "docs-1", "message": "olá"});
    let opened = home.does(&json!({"open": {"on": on, "opening": opening}}));
    assert_eq!(opened["done"]["opened"]["name"], "docs-1", "{opened}");
    let agent = server.id_of("docs-1");
    let mut pair = Pair {
        home,
        server,
        on,
        agent,
    };
    pair.still_works("antes de atualizar");
    pair = pair
        .changes(&before, &now, "novo só em quem recebe")
        .changes(&now, &before, "novo só em quem manda")
        .changes(&now, &now, "novo nos dois")
        .changes(&before, &before, "de volta à versão de antes")
        .changes(&now, &now, "novo nos dois outra vez");
    pair.has_code();
    pair.changes_halfway(&before, "voltar atrás a meio de uma mudança")
        .changes_halfway(&now, "atualizar a meio de uma mudança");
}
