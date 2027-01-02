use std::error::Error;
use std::net::SocketAddr;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use bridge_host::net::relay_config;
use bridge_host::trust::authorities;
use iroh::endpoint::{Connection, RecvStream, SendStream, presets};
use iroh::{Endpoint, EndpointAddr, PublicKey, RelayMap, RelayMode, RelayUrl, SecretKey};
use rustls::crypto::aws_lc_rs;
use tokio::io::{AsyncWriteExt, copy};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};

#[cfg(not(debug_assertions))]
compile_error!("the road between two test machines never ships: build it without --release");

const MARK: &str = "prova: a estrada entre duas máquinas do GitHub";
const USAGE: &str = "far_away gives|takes MY_KEY THEIR_KEY ADDRESS";
const ROAD: &[u8] = b"bridge-prova/far-away/1";
const UNTIL_LINKED: Duration = Duration::from_mins(5);
const LOOK_EVERY: Duration = Duration::from_secs(1);
const STRANGER: u32 = 1;
const NOT_PROVEN: u8 = 3;

type Fallible<T> = Result<T, Box<dyn Error + Send + Sync>>;

async fn opens(relays: Vec<RelayUrl>) -> Fallible<Endpoint> {
    let mode = if relays.is_empty() {
        RelayMode::Disabled
    } else {
        RelayMode::Custom(RelayMap::from_iter(relays.iter().map(relay_config)))
    };
    let endpoint = Endpoint::builder(presets::Empty)
        .crypto_provider(Arc::new(aws_lc_rs::default_provider()))
        .secret_key(SecretKey::generate())
        .alpns(vec![ROAD.to_vec()])
        .relay_mode(mode)
        .ca_tls_config(authorities())
        .bind()
        .await?;
    Ok(endpoint)
}

fn tells_my_key(endpoint: &Endpoint, file: &Path) -> Fallible<()> {
    let next = file.with_extension("next");
    std::fs::write(&next, endpoint.id().to_string())?;
    std::fs::rename(next, file)?;
    Ok(())
}

async fn hears_their_key(file: &Path) -> Fallible<PublicKey> {
    loop {
        if let Ok(said) = std::fs::read_to_string(file) {
            return Ok(said.trim().parse()?);
        }
        sleep(LOOK_EVERY).await;
    }
}

async fn is_called_by(endpoint: &Endpoint, them: PublicKey) -> Fallible<Connection> {
    while let Some(incoming) = endpoint.accept().await {
        let Ok(connection) = incoming.await else {
            continue;
        };
        if connection.remote_id() == them {
            return Ok(connection);
        }
        connection.close(STRANGER.into(), b"stranger");
        println!("far-away: recusei uma chave que não é a do outro.");
    }
    Err("a estrada fechou antes de o outro chegar".into())
}

async fn calls(endpoint: &Endpoint, them: EndpointAddr) -> Connection {
    loop {
        if let Ok(connection) = endpoint.connect(them.clone(), ROAD).await {
            return connection;
        }
        sleep(LOOK_EVERY).await;
    }
}

async fn carries(stream: TcpStream, mut out: SendStream, mut back: RecvStream) {
    let (mut reads, mut writes) = stream.into_split();
    let goes = async {
        let _ = copy(&mut reads, &mut out).await;
        let _ = out.finish();
    };
    let comes = async {
        let _ = copy(&mut back, &mut writes).await;
        let _ = writes.shutdown().await;
    };
    tokio::join!(goes, comes);
}

async fn gives(connection: Connection, to: SocketAddr) -> Fallible<()> {
    loop {
        let (out, back) = connection.accept_bi().await?;
        tokio::spawn(async move {
            if let Ok(stream) = TcpStream::connect(to).await {
                carries(stream, out, back).await;
            }
        });
    }
}

async fn takes(connection: Connection, door: TcpListener) -> Fallible<()> {
    loop {
        tokio::select! {
            why = connection.closed() => return Err(why.into()),
            came = door.accept() => {
                let (stream, _) = came?;
                let (out, back) = connection.open_bi().await?;
                tokio::spawn(carries(stream, out, back));
            }
        }
    }
}

async fn runs() -> Fallible<ExitCode> {
    println!("{MARK}");
    if std::env::var_os("GITHUB_ACTIONS").is_none_or(|it| it != "true") {
        return Err("it leaves through the internet: only the CI runs it".into());
    }
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [does, mine, theirs, address] = words.as_slice() else {
        return Err(USAGE.into());
    };
    let (is_giver, address) = (does == "gives", address.parse::<SocketAddr>()?);
    if !is_giver && (does != "takes" || !address.ip().is_loopback()) {
        return Err(USAGE.into());
    }
    let relay = iroh::defaults::prod::default_relay_map()
        .urls::<Vec<RelayUrl>>()
        .into_iter()
        .min()
        .ok_or("no public relay")?;
    let endpoint = opens(vec![relay.clone()]).await?;
    let links = async {
        endpoint.online().await;
        tells_my_key(&endpoint, Path::new(mine))?;
        let them = hears_their_key(Path::new(theirs)).await?;
        if is_giver {
            is_called_by(&endpoint, them).await
        } else {
            Ok(calls(&endpoint, EndpointAddr::new(them).with_relay_url(relay)).await)
        }
    };
    let Ok(linked) = timeout(UNTIL_LINKED, links).await else {
        println!("far-away: não se conseguiu provar, a estrada não abriu a tempo.");
        return Ok(ExitCode::from(NOT_PROVEN));
    };
    let connection = linked?;
    if is_giver {
        println!("far-away: ligado.");
        gives(connection, address).await?;
    } else {
        let door = TcpListener::bind(address).await?;
        println!("far-away: ligado.");
        takes(connection, door).await?;
    }
    Ok(ExitCode::SUCCESS)
}

#[tokio::main]
async fn main() -> ExitCode {
    runs().await.unwrap_or_else(|why| {
        eprintln!("far-away: {why}");
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use tokio::io::AsyncReadExt;

    use super::*;

    const HERE: SocketAddr = SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 0);

    async fn on_this_machine() -> Endpoint {
        opens(Vec::new()).await.unwrap()
    }

    fn at(endpoint: &Endpoint) -> EndpointAddr {
        let sockets = endpoint.bound_sockets();
        let port = sockets.iter().find(|it| it.is_ipv4()).unwrap().port();
        EndpointAddr::new(endpoint.id()).with_ip_addr((Ipv4Addr::LOCALHOST, port).into())
    }

    #[tokio::test]
    async fn what_enters_on_one_side_reaches_the_one_address_on_the_other() {
        let (giver, taker) = (on_this_machine().await, on_this_machine().await);
        let (there, them) = (at(&giver), taker.id());
        let server = TcpListener::bind(HERE).await.unwrap();
        let to = server.local_addr().unwrap();
        tokio::spawn(async move {
            let connection = is_called_by(&giver, them).await.unwrap();
            let _ = gives(connection, to).await;
        });
        tokio::spawn(async move {
            let (mut stream, _) = server.accept().await.unwrap();
            let mut said = Vec::new();
            stream.read_to_end(&mut said).await.unwrap();
            said.reverse();
            stream.write_all(&said).await.unwrap();
        });
        let door = TcpListener::bind(HERE).await.unwrap();
        let enters = door.local_addr().unwrap();
        let connection = calls(&taker, there).await;
        tokio::spawn(takes(connection, door));
        let mut stream = TcpStream::connect(enters).await.unwrap();
        let sent: Vec<u8> = (0..=255).cycle().take(200_000).collect();
        stream.write_all(&sent).await.unwrap();
        stream.shutdown().await.unwrap();
        let mut heard = Vec::new();
        stream.read_to_end(&mut heard).await.unwrap();
        heard.reverse();
        assert!(heard == sent, "it changed on the way");
    }

    #[tokio::test]
    async fn another_key_is_refused_and_the_right_one_still_enters() {
        let (giver, taker) = (on_this_machine().await, on_this_machine().await);
        let stranger = on_this_machine().await;
        let (there, them) = (at(&giver), taker.id());
        let waits = tokio::spawn(async move {
            let connection = is_called_by(&giver, them).await.unwrap();
            (connection, giver)
        });
        let refused = calls(&stranger, there.clone()).await;
        let why = timeout(Duration::from_secs(10), refused.closed()).await;
        assert!(why.unwrap().to_string().contains("stranger"));
        let _right = calls(&taker, there).await;
        let (connection, _giver) = waits.await.unwrap();
        assert_eq!(connection.remote_id(), them);
    }
}
