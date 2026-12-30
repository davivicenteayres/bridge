use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bridge_accounts::book::{AccountKey, Book};
use bridge_accounts::providers::Providers;
use bridge_accounts::settings::{Admin, Settings};
use bridge_accounts::web::{ADMIN, Server};

const PLACE: &str = "/etc/bridge-accounts";
const PATIENCE: Duration = Duration::from_secs(10);
const COUNTS_EVERY: Duration = Duration::from_secs(60 * 60);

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
        [action @ ("allow-next" | "allow-undo")] => match asked(action).await {
            Ok(said) => {
                println!("{said}");
                return ExitCode::SUCCESS;
            }
            Err(why) => Err(why),
        },
        _ => Err("só conheço allow-next e allow-undo".to_owned()),
    };
    let why = match ended {
        Ok(()) => "fechou".to_owned(),
        Err(why) => why,
    };
    eprintln!("bridge-accounts: {why}.");
    ExitCode::FAILURE
}

async fn asked(action: &str) -> Result<&'static str, String> {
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
    let answer = client.post(place).header(ADMIN, key).send().await;
    let answer = answer.map_err(|_| "o servidor não respondeu; nada mudou")?;
    let is_good = answer.status().is_success();
    let said = answer.text().await.unwrap_or_default();
    match (is_good, said.as_str(), action) {
        (true, _, "allow-next") => {
            Ok("Entra uma conta nova, nos próximos 10 minutos. Depois fecha sozinho.")
        }
        (true, r#"{"isDone":true}"#, _) => Ok("A última conta saiu da lista e foi apagada."),
        (true, _, _) => Ok("Não há uma última conta para tirar."),
        _ if said.contains("unreadable") => {
            Err("a lista de contas está estragada, e ninguém novo entra".to_owned())
        }
        _ => Err("o servidor recusou; nada mudou".to_owned()),
    }
}

async fn run() -> Result<(), String> {
    let settings = Settings::read(|name| std::env::var(name).ok());
    let settings = settings.map_err(|name| format!("falta ou está errado: {name}"))?;
    let (github, google, codes) = (settings.github, settings.google, settings.google_codes);
    let providers = Providers::new(&settings.origin, github, google, codes);
    let providers = providers.map_err(|_| "não preparei o GitHub e o Google")?;
    let book = Book::open(&settings.folder, AccountKey::new(&settings.key));
    let book = book.map_err(|why| format!("não abri as contas: {why}"))?;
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
