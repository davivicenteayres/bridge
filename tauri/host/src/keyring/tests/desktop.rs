use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::two_computers::{
    Computer, PROJECT, Place, given, is_listed, shown, step, text, types, until_true,
};
use super::two_houses::UNTIL_NOTICED;

const A_PERSON_IS_SLOW: Duration = Duration::from_secs(150);
const LOOKS_EVERY: Duration = Duration::from_millis(200);
const WAITS: &str = "À espera do outro computador";
const THEIR_NUMBER: &str = "Digite no outro computador este número: ";
const ASKS_THE_NUMBER: &str = "O número que o outro mostra:";

struct Desk(PathBuf);

fn plain(said: &str) -> String {
    said.split_whitespace().collect()
}

impl Desk {
    fn does(&self, wish: &str) -> String {
        let (part, granted) = (self.0.join("wish.part"), self.0.join("granted"));
        std::fs::write(&part, wish).unwrap();
        std::fs::rename(part, self.0.join("wish")).unwrap();
        let until = Instant::now() + A_PERSON_IS_SLOW;
        while !granted.exists() {
            assert!(Instant::now() < until, "the desktop never did: {wish}");
            std::thread::sleep(LOOKS_EVERY);
        }
        let said = std::fs::read_to_string(&granted).unwrap();
        std::fs::remove_file(granted).unwrap();
        assert!(!said.starts_with("FAILED"), "{wish}: {said}");
        said.trim().to_owned()
    }

    fn types(&self, line: &str) {
        self.does(&format!("types {line}"));
    }

    fn shows(&self, what: &str) -> String {
        let until = Instant::now() + A_PERSON_IS_SLOW;
        loop {
            let said = plain(&self.does("reads"));
            if let Some((_, after)) = said.rsplit_once(&plain(what)) {
                return after.to_owned();
            }
            assert!(
                Instant::now() < until,
                "the window never said {what}: {said}"
            );
            std::thread::sleep(LOOKS_EVERY);
        }
    }

    fn runs(&self, line: &str) -> String {
        self.clears();
        self.types(&format!("{line}; echo saiu:$?"));
        let ended = |said: &str| {
            let (_, code) = said.rsplit_once("saiu:")?;
            code.starts_with(|it: char| it.is_ascii_digit())
                .then_some(())
        };
        let until = Instant::now() + A_PERSON_IS_SLOW;
        loop {
            let said = self.does("reads");
            if ended(&said).is_some() {
                return said;
            }
            assert!(Instant::now() < until, "{line} never ended: {said}");
            std::thread::sleep(LOOKS_EVERY);
        }
    }

    fn picture(&self, name: &str) {
        self.does(&format!("picture {name}"));
    }

    fn clears(&self) {
        self.types("clear");
        until_true("the window is clear", || {
            !plain(&self.does("reads")).contains("clear")
        });
    }
}

fn meets(home: &mut Computer, desk: &Desk) -> (u64, String, String) {
    desk.shows(WAITS);
    let here = home.wants(&json!("join"));
    let shown_here = shown(&home.news(here, "met"));
    let after = desk.shows(THEIR_NUMBER);
    desk.shows(ASKS_THE_NUMBER);
    (here, shown_here, after.chars().take(6).collect())
}

fn is_not_joined(ended: &Value) {
    assert!(ended.get("joined").is_none(), "it joined: {ended}");
}

#[test]
#[ignore = "types in the window of a real desktop: only the CI runs it"]
fn a_person_joins_by_the_terminal_of_a_desktop_and_it_stays_after_they_leave() {
    let desk = Desk(given("KB_DESK"));
    let mut home = Place::new("home", true).opens();
    home.enters();

    step("a pessoa abre o Terminal, extrai o pacote e pede para juntar");
    desk.does("terminal");
    desk.types("tar xzf ~/Downloads/bridge-host-linux-x86_64.tar.gz");
    desk.types("./bridge-host join");
    desk.shows("Entrar com: 1 GitHub, 2 Google.");
    desk.picture("1-login");
    desk.types("1");
    desk.shows("Este computador entrou na conta");

    step("o número errado não junta");
    let (here, _, shown_there) = meets(&mut home, &desk);
    desk.picture("2-number");
    desk.types(&shown_there);
    types(&home, here, &shown_there);
    desk.shows("Os números não são iguais. Nada foi ligado.");
    is_not_joined(&home.news(here, "ended"));
    desk.picture("3-wrong");

    step("desistir a meio não junta");
    desk.clears();
    desk.types("./bridge-host join");
    let (here, _, _) = meets(&mut home, &desk);
    desk.does("gives-up");
    let ended = home.news(here, "ended");
    assert_eq!(ended["notDone"], "otherStopped", "{ended}");
    desk.shows("Desistiu. Nada mudou.");
    desk.picture("4-gave-up");

    step("fechar o Terminal a meio também avisa o outro");
    desk.clears();
    desk.types("./bridge-host join");
    let (here, _, _) = meets(&mut home, &desk);
    desk.does("closes-halfway");
    let ended = home.news(here, "ended");
    assert_eq!(ended["notDone"], "otherStopped", "{ended}");
    desk.does("terminal");

    step("o número certo junta, e a pessoa deixa a Bridge sempre aberta");
    desk.clears();
    desk.types("./bridge-host join");
    let (here, shown_here, shown_there) = meets(&mut home, &desk);
    desk.types(&shown_here);
    types(&home, here, &shown_there);
    let joined = home.news(here, "ended");
    let on = text(&joined["joined"]["machine"]);
    desk.shows("Os dois computadores estão juntos.");
    desk.shows("Eles agem sem pedir confirmação");
    desk.types("s");
    desk.shows("já podem abrir agentes aqui");
    desk.types("s");
    desk.shows("como serviço do seu usuário?");
    desk.types("s");
    desk.shows("A Bridge fica aberta neste computador.");
    std::thread::sleep(Duration::from_secs(3));
    desk.picture("5-joined");
    let in_the_end = desk.does("reads");
    step(&format!("a tela no fim:\n{in_the_end}"));

    step("o nome bridge-host, no mesmo terminal");
    let by_name = desk.runs("bridge-host status");
    step(&format!("pelo nome:\n{by_name}"));
    let warned = plain(&in_the_end).contains(&plain("Neste terminal, escreva o caminho inteiro"));
    assert_eq!(warned, !by_name.contains("saiu:0"), "{in_the_end}");
    desk.picture("6-by-name");
    let added = desk.runs(&format!("~/.local/bin/bridge-host folder add ~/{PROJECT}"));
    assert!(added.contains("saiu:0"), "{added}");

    step("o outro abre um agente aqui");
    let opening = json!({"kind": "claude", "preset": home.place.preset, "project": PROJECT, "name": "docs-1", "message": "olá"});
    let opened = home.does(&json!({"open": {"on": on, "opening": opening}}));
    assert_eq!(opened["done"]["opened"]["name"], "docs-1", "{opened}");
    let agent = desk.does("agent docs-1");
    assert!(is_listed(&home.reaches(&on), &agent));
    let service = desk.does("service");
    step(&format!("o serviço: {service}"));

    step("a pessoa fecha o Terminal");
    desk.does("closes");
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!(desk.does("service"), service);
    assert!(is_listed(&home.reaches(&on), &agent));
    desk.picture("7-closed");

    step("a pessoa sai da sessão");
    desk.does("leaves");
    std::thread::sleep(Duration::from_secs(20));
    assert_eq!(desk.does("service"), service);
    assert!(is_listed(&home.reaches(&on), &agent));

    step("a pessoa entra outra vez");
    desk.does("enters");
    assert_eq!(desk.does("service"), service);
    assert!(is_listed(&home.reaches(&on), &agent));
    desk.does("terminal");
    let by_name = desk.runs("bridge-host status");
    step(&format!(
        "pelo nome, depois de entrar outra vez:\n{by_name}"
    ));
    assert!(by_name.contains("saiu:0"), "{by_name}");
    desk.picture("8-again");

    step("contraprova: sem ficar depois de sair, sair corta o outro");
    desk.does("stays-no-more");
    home.forgets_what_was_said();
    desk.does("leaves");
    let took = home.is_told(&on, &["none"], UNTIL_NOTICED);
    step(&format!("o outro soube em {took:.0?}"));
    assert_eq!(desk.does("service"), "nobody");
}
