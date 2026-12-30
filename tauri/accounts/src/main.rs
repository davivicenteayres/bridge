use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bridge_accounts::book::{AccountKey, Book};
use bridge_accounts::providers::Providers;
use bridge_accounts::settings::{Admin, Settings};
use bridge_accounts::web::{ADMIN, Server};
use serde::Deserialize;

const PLACE: &str = "/etc/bridge-accounts";
const PATIENCE: Duration = Duration::from_secs(10);
const COUNTS_EVERY: Duration = Duration::from_secs(60 * 60);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", tag = "state")]
enum State {
    Closed,
    Nobody,
    Entered { at: u64, seconds: u64 },
    Undone,
}

#[tokio::main]
async fn main() -> ExitCode {
    std::panic::set_hook(Box::new(|panic| {
        let place = panic.location();
        let place = place.map_or_else(String::new, |it| format!("{}:{}", it.file(), it.line()));
        eprintln!("bridge-accounts: um erro em {place}.");
    }));
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let ended = match words.as_slice() {
        [] => run().await,
        ["allow-next"] => return told(allow_next().await),
        ["status"] => return told(status().await),
        ["allow-undo"] => return told(allow_undo().await),
        _ => Err("só conheço status, allow-next e allow-undo".to_owned()),
    };
    let why = match ended {
        Ok(()) => "fechou".to_owned(),
        Err(why) => why,
    };
    eprintln!("bridge-accounts: {why}.");
    ExitCode::FAILURE
}

fn told(done: Result<String, String>) -> ExitCode {
    match done {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("bridge-accounts: {why}.");
            ExitCode::FAILURE
        }
    }
}

#[derive(Deserialize)]
struct Month {
    percent: u64,
    slow: usize,
}

async fn status() -> Result<String, String> {
    let said = asked("status", "").await?;
    let Month { percent, slow } =
        serde_json::from_str(&said).map_err(|_| "não entendi o servidor".to_owned())?;
    let slow = match slow {
        0 => "Nenhuma conta vai devagar".to_owned(),
        1 => "1 conta vai devagar".to_owned(),
        many => format!("{many} contas vão devagar"),
    };
    Ok(format!("A passagem gastou {percent}% do mês. {slow}."))
}

async fn allow_next() -> Result<String, String> {
    asked("allow-next", "").await?;
    Ok("Entra uma conta nova, nos próximos 10 minutos. Depois fecha sozinho.".to_owned())
}

async fn allow_undo() -> Result<String, String> {
    let mut state = undoing(None).await?;
    if let State::Entered { at, seconds } = state {
        println!("A última conta entrou {}.", ago(seconds));
        println!("Tirá-la da lista e apagar tudo o que ela tem neste servidor? Escreva sim:");
        let mut typed = String::new();
        let read = std::io::stdin().read_line(&mut typed);
        if read.is_err() || typed.trim() != "sim" {
            return Ok("Nada mudou.".to_owned());
        }
        state = undoing(Some(at)).await?;
    }
    let said = match state {
        State::Closed => "Ninguém tinha entrado. Fechei a porta, e não apaguei nada.",
        State::Nobody => "Não há uma conta que tenha entrado na última hora. Nada mudou.",
        State::Entered { .. } => "Entrou outra conta entretanto. Nada mudou; tente outra vez.",
        State::Undone => "A última conta saiu da lista e foi apagada.",
    };
    Ok(said.to_owned())
}

fn ago(seconds: u64) -> String {
    match seconds / 60 {
        0 => "há menos de um minuto".to_owned(),
        1 => "há 1 minuto".to_owned(),
        minutes => format!("há {minutes} minutos"),
    }
}

async fn undoing(at: Option<u64>) -> Result<State, String> {
    let agreed = at.map_or_else(|| "null".to_owned(), |at| at.to_string());
    let said = asked("allow-undo", &format!(r#"{{"at":{agreed}}}"#)).await?;
    serde_json::from_str(&said).map_err(|_| "não entendi o servidor".to_owned())
}

async fn asked(action: &str, body: &str) -> Result<String, String> {
    let folder = std::env::var_os("KB_PLACE").unwrap_or_else(|| PLACE.into());
    let admin = Admin::read(Path::new(&folder));
    let admin = admin.map_err(|name| format!("não li {name}; tente com sudo"))?;
    let key: String = AccountKey::new(&admin.key)
        .admin()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let client = reqwest::Client::builder().no_proxy().timeout(PATIENCE);
    let client = client.build().map_err(|_| "não preparei o pedido")?;
    let place = format!("http://127.0.0.1:{}/{action}", admin.port);
    let request = client.post(place).header(ADMIN, key).body(body.to_owned());
    let answer = request.send().await;
    let answer = answer.map_err(|_| "o servidor não respondeu, e não sei se mudou alguma coisa")?;
    let is_good = answer.status().is_success();
    let said = answer.text().await.unwrap_or_default();
    if is_good {
        return Ok(said);
    }
    Err(if said.contains("unreadable") {
        "a lista de contas está estragada, e ninguém novo entra".to_owned()
    } else {
        "o servidor recusou; tente outra vez".to_owned()
    })
}

async fn run() -> Result<(), String> {
    let settings = Settings::read(|name| std::env::var(name).ok());
    let settings = settings.map_err(|name| format!("falta ou está errado: {name}"))?;
    let (github, google, codes) = (settings.github, settings.google, settings.google_codes);
    let providers = Providers::new(&settings.origin, github, google, codes);
    let providers = providers.map_err(|_| "não preparei o GitHub e o Google")?;
    let book = Book::open(&settings.folder, AccountKey::new(&settings.key));
    let book = book
        .map_err(|why| format!("não abri as contas: {why}"))?
        .with_caps(settings.caps);
    let server = Server::new(
        &settings.origin,
        settings.relay,
        providers,
        book,
        Box::new(Instant::now),
    );
    let server = server.ok_or("não preparei o servidor")?;
    let door = Server::door(settings.port).await;
    let door = door.map_err(|why| format!("não abri a porta: {why}"))?;
    let counted = Arc::clone(&server);
    let counts = async {
        loop {
            let counts = counted.counts();
            eprintln!(
                "bridge-accounts: {} contas, {} ilegíveis, {} logins por revogar.",
                counts.accounts, counts.unreadable, counts.not_revoked
            );
            tokio::time::sleep(COUNTS_EVERY).await;
        }
    };
    tokio::select! {
        ended = server.serve(door) => ended.map_err(|why| why.to_string()),
        () = counts => Ok(()),
    }
}
