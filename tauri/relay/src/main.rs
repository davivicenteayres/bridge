use std::net::{Ipv4Addr, Ipv6Addr, TcpListener};
use std::process::ExitCode;
use std::time::Duration;

use bridge_relay::door::Accounts;
use bridge_relay::settings::Settings;
use bridge_relay::{Place, Relay};
use iroh_relay::defaults::DEFAULT_RELAY_QUIC_PORT;

const COUNTS_EVERY: Duration = Duration::from_secs(60 * 60);

#[tokio::main]
async fn main() -> ExitCode {
    std::panic::set_hook(Box::new(|panic| {
        let place = panic.location();
        let place = place.map_or_else(String::new, |it| format!("{}:{}", it.file(), it.line()));
        eprintln!("bridge-relay: um erro em {place}.");
    }));
    let why = match run().await {
        Ok(()) => "fechou".to_owned(),
        Err(why) => why,
    };
    eprintln!("bridge-relay: {why}.");
    ExitCode::FAILURE
}

async fn run() -> Result<(), String> {
    let settings = Settings::read(|name| std::env::var(name).ok());
    let settings = settings.map_err(|name| format!("falta ou está errado: {name}"))?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, settings.port));
    let listener = listener.map_err(|why| format!("não abri a porta: {why}"))?;
    let accounts = Accounts::new(&settings.accounts, &settings.key);
    let accounts = accounts.ok_or("não preparei a pergunta ao servidor")?;
    let everywhere = (Ipv6Addr::UNSPECIFIED, DEFAULT_RELAY_QUIC_PORT).into();
    let place = Place {
        url: settings.url,
        listener,
        finds_addresses: Some((everywhere, settings.tls)),
        speeds: settings.speeds,
    };
    let relay = Relay::open(place, accounts).await;
    let relay = relay.map_err(|why| format!("não abri o relé: {why}"))?;
    let counts = async {
        loop {
            let counts = relay.counts();
            eprintln!(
                "bridge-relay: {} dentro, {} recusados, {} MB passados.",
                counts.inside, counts.refused, counts.megabytes
            );
            tokio::time::sleep(COUNTS_EVERY).await;
        }
    };
    tokio::select! {
        () = counts => Ok(()),
        () = relay.keep_asking() => Ok(()),
    }
}
