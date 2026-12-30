use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bridge_accounts::book::{AccountKey, Book};
use bridge_accounts::providers::Providers;
use bridge_accounts::settings::Settings;
use bridge_accounts::web::Server;

const COUNTS_EVERY: Duration = Duration::from_secs(60 * 60);

#[tokio::main]
async fn main() -> ExitCode {
    std::panic::set_hook(Box::new(|panic| {
        let place = panic.location();
        let place = place.map_or_else(String::new, |it| format!("{}:{}", it.file(), it.line()));
        eprintln!("bridge-accounts: um erro em {place}.");
    }));
    let why = match run().await {
        Ok(()) => "fechou".to_owned(),
        Err(why) => why,
    };
    eprintln!("bridge-accounts: {why}.");
    ExitCode::FAILURE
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
