use std::time::{Duration, Instant};

use serde_json::json;

use super::two_computers::{Computer, PROJECT, Place, given, is_listed, join, step, text};
use super::two_houses::{UNTIL_BACK, UNTIL_NOTICED, router};

const PAST_THE_QUICK_TRIES: Duration = Duration::from_secs(140);
const THE_SCREEN_ASKS_EVERY: Duration = Duration::from_secs(20);
const MOST_CPU: f64 = 0.01;

fn waits_with_the_screen_open(home: &mut Computer, on: &str) {
    let (since, before) = (Instant::now(), home.spent());
    while since.elapsed() < PAST_THE_QUICK_TRIES {
        let next = Instant::now() + THE_SCREEN_ASKS_EVERY;
        let asked = home.does(&json!({"agents": {"on": on}}));
        assert!(asked["done"].is_null(), "it answered with no way: {asked}");
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    let spent = home.spent().checked_sub(before).unwrap();
    let part = spent.as_secs_f64() / since.elapsed().as_secs_f64();
    step(&format!(
        "à espera do outro, gastou {spent:.2?} de CPU em {:.0?}: {:.2}%",
        since.elapsed(),
        part * 100.0
    ));
    assert!(part < MOST_CPU, "it spends too much while it waits: {part}");
}

fn is_away(home: &mut Computer, on: &str, how: &str) {
    home.forgets_what_was_said();
    router(how);
    let took = home.is_told(on, &["none"], UNTIL_NOTICED);
    step(&format!("sem caminho, soube em {took:.0?}"));
    waits_with_the_screen_open(home, on);
    home.forgets_what_was_said();
}

fn links_itself(home: &mut Computer, on: &str, how: &str, agent: &str) {
    router(how);
    let took = home.is_told(on, &["direct", "internet"], UNTIL_BACK);
    step(&format!("com caminho, religou sozinho em {took:.0?}"));
    assert!(is_listed(&home.reaches(on), agent));
}

#[test]
#[ignore = "changes the network of the machine: only the CI runs it"]
fn a_computer_that_was_long_away_links_itself_again_wherever_it_opens() {
    let mut home = Place::new("home", true).opens();
    let mut server = Place::of(given("KB_HOST_AWAY"), "server", false).opens();
    home.enters();
    server.enters();
    let here = home.wants(&json!("join"));
    let [here, _] = join(&mut home, here, &mut server, true);
    let on = text(&here["joined"]["machine"]);
    server.place.types(&["allow"], "s\ns\n");
    home.reaches(&on);
    let opening = json!({"kind": "claude", "preset": server.place.preset, "project": PROJECT, "name": "docs-1", "message": "olá"});
    let opened = home.does(&json!({"open": {"on": on, "opening": opening}}));
    assert_eq!(opened["done"]["opened"]["name"], "docs-1", "{opened}");
    let agent = server.id_of("docs-1");

    step("quem manda fica muito tempo sem rede, e volta noutra com o mesmo endereço");
    is_away(&mut home, &on, "away");
    links_itself(&mut home, &on, "second", &agent);

    step("a internet cai por muito tempo e volta, sem nada mudar neste computador");
    is_away(&mut home, &on, "dead");
    links_itself(&mut home, &on, "alive", &agent);
}
