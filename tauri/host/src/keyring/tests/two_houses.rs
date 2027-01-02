use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::two_computers::{
    Computer, PROJECT, Place, Programs, Windows, asks_first, given, is_copied_and_caught,
    is_listed, is_untouched, join, seen, step, text, until_true,
};

const ENDS_KEPT: &str = "one\r\ntwo\r\n";
const ENDS_NEW: &str = "one\r\ntwo\nthree\r\n";
const BIG: usize = 3 * 1024 * 1024;
const LITTLE: u64 = 512 * 1024;
const FIVE_OPENINGS: u64 = 100 * 1024;
const FIVE_ANSWERS: u64 = 50 * 1024;
const UNTIL_DIRECT: Duration = Duration::from_secs(60);
pub(super) const UNTIL_NOTICED: Duration = Duration::from_secs(90);
pub(super) const UNTIL_BACK: Duration = Duration::from_mins(1);
const STAYS_RELAYED: Duration = Duration::from_secs(20);

fn relayed() -> u64 {
    let said = std::fs::read_to_string(given("KB_TWO_RELAYED")).unwrap();
    said.trim().parse().unwrap()
}

pub(super) fn the_windows(name: &'static str, home: &str) -> Place {
    let folder = given("KB_TWO_WINDOWS");
    let seen = given("KB_TWO_WINDOWS_SEEN").to_str().unwrap().to_owned();
    let programs = Programs {
        host: PathBuf::from(format!("{seen}\\bin\\bridge-host.exe")),
        claude: folder.join("bin/fake-claude.exe"),
        windows: Some(Windows {
            opener: folder.join("bin/person.exe"),
            killer: PathBuf::from("/mnt/c/Windows/System32/taskkill.exe"),
            folder: format!("{seen}\\{home}"),
        }),
        mac_opener: None,
    };
    Place::with(name, folder.join(home), true, programs)
}

fn by_the_direct_road() -> Option<u64> {
    let counted = std::env::var_os("KB_TWO_DIRECT")?;
    let said = std::fs::read_to_string(counted).unwrap();
    Some(said.trim().parse().unwrap())
}

struct Roads {
    relayed: u64,
    direct: Option<u64>,
}

impl Roads {
    fn now() -> Self {
        Self {
            relayed: relayed(),
            direct: by_the_direct_road(),
        }
    }

    fn since(&self) -> Self {
        let now = Self::now();
        Self {
            relayed: now.relayed - self.relayed,
            direct: now
                .direct
                .zip(self.direct)
                .map(|(now, before)| now - before),
        }
    }

    fn is_direct(&self, at_least: u64) -> bool {
        self.direct.map_or(self.relayed == 0, |direct| {
            direct >= at_least && self.relayed < FIVE_OPENINGS
        })
    }
}

impl std::fmt::Display for Roads {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(to, "{} bytes pelo relé", self.relayed)?;
        self.direct.map_or(Ok(()), |direct| {
            write!(to, ", {direct} pelo caminho direto")
        })
    }
}

fn the_mac() -> Place {
    let folder = given("KB_TWO_MAC");
    let programs = Programs {
        host: folder.join("bin/bridge-host"),
        claude: folder.join("bin/fake-claude"),
        windows: None,
        mac_opener: Some(given("KB_TWO_MAC_OPENER")),
    };
    Place::with("mac", folder.join("home"), true, programs)
}

pub(super) fn the_linux(name: &'static str) -> Place {
    linux(name, false)
}

pub(super) fn a_linux_that_controls(name: &'static str) -> Place {
    linux(name, true)
}

fn linux(name: &'static str, controls: bool) -> Place {
    let programs = Programs {
        host: given("KB_REAL_HOST"),
        claude: given("KB_FAKE_CLAUDE"),
        windows: None,
        mac_opener: None,
    };
    let folder = given("KB_TWO_FOLDER").join(name);
    Place::with(name, folder, controls, programs)
}

fn heavy(seed: u32) -> Vec<u8> {
    let mut state = seed;
    let next = |_| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state.to_le_bytes()[0]
    };
    (0..BIG).map(next).collect()
}

fn same_project(home: &Place, there: &Place) {
    there.git(&["init", "-q", "-b", "main"]);
    there.write("a.txt", "a\n");
    there.git(&["add", "-A"]);
    there.git(&["commit", "-qm", "first"]);
    there.git(&["bundle", "create", "-q", ".git/all", "main"]);
    let all = home.root.join("all");
    let bundle = std::fs::read(there.root.join(PROJECT).join(".git/all")).unwrap();
    std::fs::write(&all, bundle).unwrap();
    home.git(&["clone", "-q", "-b", "main", &home.sees(&all), "."]);
}

fn moves(one: &mut Computer, what: &Value) -> Roads {
    let before = Roads::now();
    let errand = one.wants(what);
    loop {
        let (word, said) = asks_first(one, errand);
        if word == "ended" {
            assert_eq!(said["moved"]["arrived"], "awake", "{said}");
            return before.since();
        }
        assert_eq!(word, "ordersClaude", "{said}");
        one.tells(&json!({"goesOn": {"errand": errand}}));
    }
}

fn becomes_direct(home: &mut Computer, on: &str) {
    let until = Instant::now() + UNTIL_DIRECT;
    loop {
        let before = Roads::now();
        for _ in 0..5 {
            home.reaches(on);
        }
        let passed = before.since();
        step(&format!("cinco perguntas, {passed}"));
        if passed.is_direct(FIVE_ANSWERS) {
            return;
        }
        assert!(Instant::now() < until, "it never left the relay");
        std::thread::sleep(Duration::from_secs(1));
    }
}

pub(super) fn router(wanted: &str) {
    let folder = given("KB_TWO_FOLDER");
    std::fs::write(folder.join("road"), wanted).unwrap();
    until_true("the router changed", || {
        let now = std::fs::read_to_string(folder.join("road-now"));
        now.is_ok_and(|now| now.trim() == wanted)
    });
}

fn changes_network(home: &mut Computer, on: &str, to: &str, seen_from: &str) {
    home.forgets_what_was_said();
    router("away");
    let took = home.is_told(on, &["none"], UNTIL_NOTICED);
    step(&format!("sem rede, a tela soube em {took:.0?}"));
    let asked = home.does(&json!({"agents": {"on": on}}));
    assert!(
        asked["done"].is_null(),
        "it answered with no network: {asked}"
    );
    home.forgets_what_was_said();
    router(to);
    let seen = std::fs::read_to_string(given("KB_TWO_FOLDER").join("road-seen")).unwrap();
    assert_eq!(seen.trim(), format!("heard {seen_from}"));
    let took = home.is_told(on, &["direct", "internet"], UNTIL_BACK);
    step(&format!("na outra rede, religou sozinho em {took:.0?}"));
}

fn only_goes_by_the_relay(home: &mut Computer, on: &str) {
    home.reaches(on);
    let until = Instant::now() + STAYS_RELAYED;
    while Instant::now() < until {
        let before = relayed();
        home.reaches(on);
        std::thread::sleep(Duration::from_millis(500));
        assert!(relayed() > before, "it left the relay, and no road is open");
    }
}

#[test]
#[ignore = "opens a real Windows program and a real Linux one in two networks: only the CI runs it"]
fn a_windows_and_a_linux_in_two_houses_join_and_use_each_other_until_one_forgets() {
    they_join_and_use_each_other_until_one_forgets(
        the_windows("windows", "home"),
        the_linux("linux"),
    );
}

#[test]
#[ignore = "opens a real Mac program and a real Linux one in two networks: only the CI runs it"]
fn a_mac_and_a_linux_in_two_houses_join_and_use_each_other_until_one_forgets() {
    they_join_and_use_each_other_until_one_forgets(the_mac(), the_linux("linux"));
}

fn they_join_and_use_each_other_until_one_forgets(home: Place, server: Place) {
    let (here_is, has_a_window) = (home.name, home.has_a_window());
    let (mut home, mut server) = (home.opens(), server.opens());

    step("entrar na mesma conta, e um número errado não junta");
    home.enters();
    server.enters();
    let here = home.wants(&json!("join"));
    let [wrong, _] = join(&mut home, here, &mut server, false);
    assert_eq!(wrong["notDone"], "wrongNumber");

    assert_eq!(home.was_asked("acceptJoin"), 0);

    step("os números certos, mas a pessoa diz que não: não junta");
    home.declines(true);
    let here = home.wants(&json!("join"));
    let [no, there] = join(&mut home, here, &mut server, true);
    assert_eq!(no["notDone"], "notAccepted", "{no}");
    assert!(there["joined"].is_null(), "{there}");
    assert_eq!(home.was_asked("acceptJoin"), 1);
    home.declines(false);

    step("os dois números juntam-nos");
    let here = home.wants(&json!("join"));
    let [here, there] = join(&mut home, here, &mut server, true);
    assert_eq!(home.was_asked("acceptJoin"), 2);
    let on = text(&here["joined"]["machine"]);
    let ours = text(&there["joined"]["machine"]);
    home.is_held_until_the_person_says_yes(&on);
    home.declines(false);
    let asked = home.was_asked("confirm");
    assert!(asked > 0);
    assert_eq!(home.reaches(&on)["presets"], json!([]));
    let once_a_day = asked + 1;
    assert_eq!(home.was_asked("confirm"), once_a_day);
    becomes_direct(&mut home, &on);

    step(&format!("marcar os presets no Linux, e abrir do {here_is}"));
    server.place.types(&["allow"], "s\ns\n");
    let preset = server.place.preset.clone();
    let list = home.reaches(&on);
    let presets = list["presets"].as_array().unwrap();
    assert!(
        presets.iter().any(|it| it["id"] == preset.as_str()),
        "{list}"
    );
    let open = |name: &str| {
        let opening = json!({"kind": "claude", "preset": preset, "project": PROJECT, "name": name, "message": "olá"});
        json!({"open": {"on": on, "opening": opening}})
    };
    let opened = home.does(&open("docs-1"));
    assert_eq!(opened["done"]["opened"]["name"], "docs-1", "{opened}");
    let first = server.id_of("docs-1");
    assert!(is_listed(&home.reaches(&on), &first));

    step("mandar mensagem");
    let saying = json!({"agent": first, "text": "duas linhas\ne um é"});
    let said = home.does(&json!({"say": {"on": on, "saying": saying}}));
    assert_eq!(said["done"]["said"], "delivered", "{said}");
    assert!(server.place.talk(&first).contains("e um é"));

    step("trazer e levar só a conversa");
    let here = json!({"kind": "claude", "name": "docs-1", "preset": home.place.preset, "project": PROJECT});
    let there = json!({"kind": "claude", "name": "docs-1", "preset": preset, "project": PROJECT});
    moves(
        &mut home,
        &json!({"bringHere": {"from": on, "agent": first, "landing": here}}),
    );
    assert_eq!(server.agent("docs-1"), None);
    assert_eq!(home.id_of("docs-1"), first);
    assert!(home.place.talk(&first).contains("e um é"));
    moves(
        &mut home,
        &json!({"sendAway": {"to": on, "agent": first, "landing": there}}),
    );
    assert_eq!(home.agent("docs-1"), None);
    assert_eq!(server.id_of("docs-1"), first);

    step("com commits que só existem no Linux, trazer só a conversa é recusado");
    same_project(&home.place, &server.place);
    let alone = home.wants(&json!({"bringHere": {"from": on, "agent": first, "landing": here}}));
    let (word, said) = asks_first(&mut home, alone);
    assert_eq!(word, "ended", "{said}");
    assert_eq!(said["moved"]["stayed"]["refused"], "codeToSend", "{said}");
    assert_eq!(server.id_of("docs-1"), first);

    step("trazer com o código: abre numa pasta à parte, e o projeto daqui fica como estava");
    let place = &server.place;
    place.git(&["switch", "-q", "-c", "work"]);
    place.write("b.txt", "committed\n");
    place.write("kept.txt", ENDS_KEPT);
    place.git(&["add", "-A"]);
    place.git(&["commit", "-qm", "second"]);
    place.write("a.txt", "changed\n");
    place.write("new.txt", "new\n");
    place.write("ends.txt", ENDS_NEW);
    let there_now = place.root.join(PROJECT);
    std::fs::write(there_now.join("big.bin"), heavy(7)).unwrap();
    let code = seen(&mut home, &json!(on), &first);
    let bring = json!({"bringHere": {"from": on, "agent": first, "landing": here, "code": code}});
    let passed = moves(&mut home, &bring);
    step(&format!("3 MB de código, {passed}"));
    assert!(
        passed.relayed < LITTLE && (passed.direct.is_none() || passed.is_direct(BIG as u64)),
        "the code went by the relay: {passed}"
    );
    assert_eq!(server.agent("docs-1"), None);
    is_untouched(&home);
    let agent = home.agent("docs-1").unwrap();
    let apart = home.place.finds(agent["cwd"].as_str().unwrap());
    assert_ne!(apart, home.place.root.join(PROJECT));
    let branch = home.place.git_in(&apart, &["branch", "--show-current"]);
    assert_eq!(branch, "work");
    for (path, wanted) in [
        ("a.txt", "changed\n"),
        ("b.txt", "committed\n"),
        ("new.txt", "new\n"),
    ] {
        let read = std::fs::read_to_string(apart.join(path)).unwrap();
        assert_eq!(read.replace("\r\n", "\n"), wanted, "{path}");
    }
    for (path, wanted) in [("kept.txt", ENDS_KEPT), ("ends.txt", ENDS_NEW)] {
        let read = std::fs::read_to_string(apart.join(path)).unwrap();
        assert_eq!(read, wanted, "{path}");
    }
    assert_eq!(std::fs::read(apart.join("big.bin")).unwrap(), heavy(7));

    step(
        "o roteador dá uma porta nova a cada destino: só se passa pelo relé, e por lá vai o código",
    );
    router("relay");
    only_goes_by_the_relay(&mut home, &on);
    std::fs::write(apart.join("a.txt"), "changed here\n").unwrap();
    std::fs::write(apart.join("big.bin"), heavy(8)).unwrap();
    let code = seen(&mut home, &Value::Null, &first);
    let send = json!({"sendAway": {"to": on, "agent": first, "landing": there, "code": code}});
    let passed = moves(&mut home, &send);
    step(&format!("3 MB de volta, {passed}"));
    assert!(
        passed.relayed >= BIG as u64 && passed.direct.is_none_or(|direct| direct < FIVE_ANSWERS),
        "the code found another road: {passed}"
    );
    assert_eq!(home.agent("docs-1"), None);
    assert_eq!(server.id_of("docs-1"), first);
    for (path, wanted) in [
        ("a.txt", "changed here\n"),
        ("b.txt", "committed\n"),
        ("new.txt", "new\n"),
        ("kept.txt", ENDS_KEPT),
        ("ends.txt", ENDS_NEW),
    ] {
        let read = std::fs::read_to_string(there_now.join(path)).unwrap();
        assert_eq!(read, wanted, "{path}");
    }
    assert_eq!(std::fs::read(there_now.join("big.bin")).unwrap(), heavy(8));
    let changed = server.place.git(&["status", "--porcelain"]);
    assert_eq!(changed, "M  a.txt\nA  big.bin\nA  ends.txt\nA  new.txt");

    assert_eq!(home.was_asked("confirm"), once_a_day);

    step("o roteador volta ao que era: a ligação volta a ser direta");
    router("direct");
    becomes_direct(&mut home, &on);

    step("o Linux muda de rede com tudo aberto, e volta à de antes");
    for (to, seen_from) in [("second", "10.88.0.3"), ("first", "10.88.0.2")] {
        changes_network(&mut home, &on, to, seen_from);
        assert!(is_listed(&home.reaches(&on), &first));
        let saying = json!({"agent": first, "text": format!("olá de {to}")});
        let said = home.does(&json!({"say": {"on": on, "saying": saying}}));
        assert_eq!(said["done"]["said"], "delivered", "{said}");
        assert!(server.place.talk(&first).contains(&format!("olá de {to}")));
    }

    let (mut home, server) = if has_a_window {
        step("a janela verdadeira do Windows mostra o Linux e o agente dele, e deixa de o contar");
        let name = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap();
        let [home, server] = home.shows_in_the_window(server, name.trim(), "docs-1");
        (home, server)
    } else {
        (home, server)
    };
    assert!(is_listed(&home.reaches(&on), &first));

    step("fechar e reabrir os dois, e parar");
    let (mut home, server) = (home.reopens(), server.reopens());
    assert!(is_listed(&home.reaches(&on), &first));

    step(&format!(
        "o programa do {here_is} fechado à força a meio de trazer: o agente fica só no Linux"
    ));
    server.place.write(".claude/settings.json", "{}\n");
    let code = seen(&mut home, &json!(on), &first);
    let bring = json!({"bringHere": {"from": on, "agent": first, "landing": here, "code": code}});
    let errand = home.wants(&bring);
    let (word, said) = asks_first(&mut home, errand);
    assert_eq!(word, "ordersClaude", "{said}");
    let is_awake = |it: Option<Value>| it.is_some_and(|it| !it["pid"].is_null());
    assert!(!is_awake(server.agent("docs-1")), "it was not halfway");
    let mut home = home.dies_and_reopens();
    until_true("the agent is back", || is_awake(server.agent("docs-1")));
    assert_eq!(server.id_of("docs-1"), first);
    assert_eq!(home.agent("docs-1"), None);
    is_untouched(&home);
    assert!(is_listed(&home.reaches(&on), &first));
    std::fs::remove_file(there_now.join(".claude/settings.json")).unwrap();

    step(
        "sem servidor nem relé: os dois abrem, com os agentes deles, e nenhum tira o outro da lista",
    );
    router("alone");
    let (mut home, mut server) = (home.reopens(), server.reopens());
    home.still_has(&on);
    server.still_has(&ours);
    assert_eq!(server.id_of("docs-1"), first);
    step("sem servidor nem relé, abrir no outro, mandar mensagem e parar");
    assert!(is_listed(&home.reaches(&on), &first));
    let opened = home.does(&open("sem-servidor"));
    assert_eq!(opened["done"]["opened"]["name"], "sem-servidor", "{opened}");
    let alone = server.id_of("sem-servidor");
    let saying = json!({"agent": alone, "text": "sem ninguém no meio"});
    let said = home.does(&json!({"say": {"on": on, "saying": saying}}));
    assert_eq!(said["done"]["said"], "delivered", "{said}");
    assert!(server.place.talk(&alone).contains("sem ninguém no meio"));
    let stopped = home.does(&json!({"stop": {"on": on, "agent": {"agent": alone}}}));
    assert!(stopped["done"]["stopped"].is_object(), "{stopped}");
    until_true("it stopped with no server", || {
        let left = server.agent("sem-servidor");
        left.is_none_or(|it| it["pid"].is_null())
    });
    router("direct");
    assert!(is_listed(&home.reaches(&on), &first));
    let stopped = home.does(&json!({"stop": {"on": on, "agent": {"agent": first}}}));
    assert!(stopped["done"]["stopped"].is_object(), "{stopped}");
    until_true("it stopped there", || {
        let left = server.agent("docs-1");
        left.is_none_or(|it| it["pid"].is_null())
    });

    let caught = is_copied_and_caught(home, server, &on);
    let (mut home, mut server, on) = caught.the_good_one_comes_back();
    let opening = json!({"kind": "claude", "preset": preset, "project": PROJECT, "name": "depois", "message": "olá"});
    let open = json!({"open": {"on": on, "opening": opening}});

    step(&format!(
        "esquecer no Linux: o {here_is} deixa de lhe chegar"
    ));
    assert_eq!(server.does(&json!({"forget": {"machine": ours}})), "forgot");
    assert_eq!(home.does(&open), "forgotten");
    let (mut home, server) = (home.reopens(), server.reopens());
    let refused = home.does(&open);
    assert!(refused == "noRoad" || refused == "forgotten", "{refused}");
    assert_eq!(server.agent("depois"), None);
}
