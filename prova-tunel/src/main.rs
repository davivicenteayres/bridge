use std::{
    collections::HashMap,
    error::Error,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayConfig, RelayMap, RelayMode, RelayUrl, SecretKey,
    TransportAddr, Watcher,
    endpoint::{
        AfterHandshakeOutcome, Connection, EndpointHooks, RecvStream, SendStream, VarInt, presets,
    },
};
use noq::crypto::rustls::HandshakeData;
use rustls::{
    NamedGroup,
    crypto::{CryptoProvider, aws_lc_rs},
    pki_types::{CertificateDer, pem::PemObject},
};
use tokio::time::timeout;

type Fallible<T> = Result<T, Box<dyn Error + Send + Sync>>;

const ALPN: &[u8] = b"kiwibridge/prova-tunel/0";
const UNKNOWN: u32 = 41;
const WEAK: u32 = 42;
const MEGABYTE: usize = 1024 * 1024;
static DELIVERED: AtomicU64 = AtomicU64::new(0);

struct Options(HashMap<String, String>);

impl Options {
    fn read(arguments: impl Iterator<Item = String>) -> Fallible<Self> {
        let mut found = HashMap::new();
        let mut arguments = arguments.peekable();
        while let Some(name) = arguments.next() {
            let name = name
                .strip_prefix("--")
                .ok_or(format!("opção estranha: {name}"))?
                .to_owned();
            let value = arguments
                .next()
                .ok_or(format!("falta o valor de --{name}"))?;
            found.insert(name, value);
        }
        Ok(Self(found))
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    fn need(&self, name: &str) -> Fallible<&str> {
        self.get(name)
            .ok_or_else(|| format!("falta --{name}").into())
    }

    fn number(&self, name: &str, usual: u64) -> Fallible<u64> {
        self.get(name).map_or(Ok(usual), |value| Ok(value.parse()?))
    }
}

fn provider(kind: &str) -> Fallible<Arc<CryptoProvider>> {
    let hybrid = aws_lc_rs::kx_group::X25519MLKEM768;
    let classic = aws_lc_rs::kx_group::X25519;
    let kx_groups = match kind {
        "so-pq" => vec![hybrid],
        "pq-primeiro" => vec![hybrid, classic],
        "classica" => vec![classic],
        other => return Err(format!("cifra desconhecida: {other}").into()),
    };
    Ok(Arc::new(CryptoProvider {
        kx_groups,
        ..aws_lc_rs::default_provider()
    }))
}

fn group(conn: &Connection) -> Option<NamedGroup> {
    conn.handshake_data()?
        .downcast::<HandshakeData>()
        .ok()?
        .negotiated_key_exchange_group
}

#[derive(Debug)]
struct Gate {
    allowed: Option<PathBuf>,
    needs_hybrid: bool,
}

impl Gate {
    fn knows(&self, id: EndpointId) -> bool {
        let Some(file) = &self.allowed else {
            return true;
        };
        std::fs::read_to_string(file)
            .is_ok_and(|text| text.lines().any(|line| line.trim() == id.to_string()))
    }
}

impl EndpointHooks for Gate {
    async fn after_handshake<'a>(&'a self, conn: &'a Connection) -> AfterHandshakeOutcome {
        let found = group(conn);
        let id = conn.remote_id();
        if self.needs_hybrid && found != Some(NamedGroup::X25519MLKEM768) {
            println!(
                "RECUSADO {}: grupo negociado {found:?}, e só vale X25519MLKEM768",
                id.fmt_short()
            );
            return AfterHandshakeOutcome::Reject {
                error_code: WEAK.into(),
                reason: b"grupo de chaves fraco".to_vec(),
            };
        }
        if !self.knows(id) {
            println!(
                "RECUSADO {}: identidade desconhecida; dados entregues ao programa até agora: {} bytes",
                id.fmt_short(),
                DELIVERED.load(Ordering::SeqCst)
            );
            return AfterHandshakeOutcome::Reject {
                error_code: UNKNOWN.into(),
                reason: b"identidade desconhecida".to_vec(),
            };
        }
        println!(
            "aceito {}: grupo negociado {found:?}, lido da ligação ({:?})",
            id.fmt_short(),
            conn.side()
        );
        AfterHandshakeOutcome::accept()
    }
}

fn key(options: &Options) -> Fallible<SecretKey> {
    let Some(file) = options.get("key") else {
        return Ok(SecretKey::generate());
    };
    if let Ok(bytes) = std::fs::read(file) {
        let bytes: [u8; 32] = bytes.try_into().map_err(|_| "chave de tamanho errado")?;
        return Ok(SecretKey::from_bytes(&bytes));
    }
    let made = SecretKey::generate();
    std::fs::write(file, made.to_bytes())?;
    Ok(made)
}

async fn endpoint(options: &Options) -> Fallible<Endpoint> {
    let relay = options.get("relay").unwrap_or("publico");
    let mode = match relay {
        "publico" => RelayMode::Default,
        "nenhum" => RelayMode::Disabled,
        url => RelayMode::Custom(RelayMap::from_iter([RelayConfig::new(
            url.parse::<RelayUrl>()?,
            Some(Default::default()),
        )])),
    };
    let mut builder = Endpoint::builder(presets::Empty)
        .crypto_provider(provider(options.get("cifra").unwrap_or("pq-primeiro"))?)
        .secret_key(key(options)?)
        .alpns(vec![ALPN.to_vec()])
        .relay_mode(mode)
        .hooks(Gate {
            allowed: options.get("lista").map(PathBuf::from),
            needs_hybrid: options.get("exige-pq") != Some("nao"),
        });
    if let Some(file) = options.get("raiz") {
        let root = CertificateDer::from_pem_file(file)?;
        builder = builder.ca_tls_config(iroh::tls::CaTlsConfig::custom_roots([root]));
    }
    if options.get("caminho") == Some("passagem") {
        builder = builder.clear_ip_transports();
    }
    let started = Instant::now();
    let endpoint = builder.bind().await?;
    if relay != "nenhum" {
        match timeout(Duration::from_secs(20), endpoint.online()).await {
            Ok(()) => println!(
                "servidor de passagem ligado em {} ms",
                started.elapsed().as_millis()
            ),
            Err(_) => println!(
                "SEM servidor de passagem depois de 20 s: {:?}",
                endpoint.home_relay_status().get()
            ),
        }
        if options.get("caminho") != Some("passagem")
            && let Ok(report) =
                timeout(Duration::from_secs(10), endpoint.net_report().initialized()).await
        {
            println!(
                "rede vista pelo iroh: UDP IPv4 {}, UDP IPv6 {}, porta pública muda com o destino: {:?}",
                report.udp_v4, report.udp_v6, report.mapping_varies_by_dest_ipv4
            );
        }
    }
    Ok(endpoint)
}

fn kind(addr: &TransportAddr) -> String {
    match addr {
        TransportAddr::Relay(url) => format!("PASSAGEM ({url})"),
        TransportAddr::Ip(addr) => {
            let private = match addr.ip() {
                std::net::IpAddr::V4(ip) => {
                    ip.is_private() || ip.is_loopback() || ip.is_link_local()
                }
                std::net::IpAddr::V6(ip) => {
                    ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local()
                }
            };
            format!(
                "DIRETO (endereço {})",
                if private { "privado" } else { "público" }
            )
        }
        _ => "outro".to_owned(),
    }
}

fn origin(addr: &TransportAddr, servers: &[std::net::IpAddr], asked: &str) -> String {
    let TransportAddr::Ip(addr) = addr else {
        return String::new();
    };
    let ip = addr.ip().to_canonical();
    if servers.contains(&ip) {
        format!(", SERVIDOR DO IROH, porta {} [{asked}]", addr.port())
    } else {
        format!(", outro computador, porta {} [{asked}]", addr.port())
    }
}

fn path(conn: &Connection) -> String {
    conn.paths()
        .iter()
        .find(|path| path.is_selected())
        .map_or("nenhum".to_owned(), |path| kind(path.remote_addr()))
}

async fn serve(options: Options) -> Fallible<()> {
    let endpoint = endpoint(&options).await?;
    let addr = endpoint.addr();
    println!(
        "eu sou {}; endereços: {}",
        addr.id.fmt_short(),
        addr.addrs.iter().map(kind).collect::<Vec<_>>().join(", ")
    );
    std::fs::write(options.need("saida")?, serde_json::to_string(&addr)?)?;
    let mut servers = Vec::new();
    for host in ["use1-1", "usw1-1", "euc1-1", "aps1-1"] {
        if let Ok(found) = tokio::net::lookup_host(format!("{host}.relay.n0.iroh.link:443")).await {
            servers.extend(found.map(|addr| addr.ip()));
        }
    }
    println!("servidores públicos do iroh conhecidos: {} endereços", servers.len());
    let asked = std::env::var("CASO").unwrap_or_default();
    let born = Instant::now();
    let until = tokio::time::sleep(Duration::from_secs(options.number("segundos", 600)?));
    tokio::pin!(until);
    loop {
        tokio::select! {
                    () = &mut until => break,
                    incoming = endpoint.accept() => {
                        let Some(incoming) = incoming else { break };
                let remote = incoming.remote_addr().into(); let from = format!("{}{}", kind(&remote), origin(&remote, &servers, &asked));
                        tokio::spawn(async move {
                            match incoming.await {
                                Ok(conn) => {
                                    let who = conn.remote_id().fmt_short().to_string();
        println!("{who}: quadros de dados recebidos antes do \"pode falar\": {}", conn.stats().frame_rx.stream);
        if let Err(problem) = say_go(&conn).await {
            println!("{who}: não consegui dizer \"pode falar\": {problem}");
            return;
        }
                                    while let Ok((send, recv)) = conn.accept_bi().await {
                                        tokio::spawn(answer(send, recv));
                                    }
                                    println!("fim de {who}: {:?}", conn.close_reason());
                                }
                                Err(problem) => println!("+{:.0} s: ligação que não se fez, vinda de {from}: {problem:?}", born.elapsed().as_secs_f64()),
                            }
                        });
                    }
                }
    }
    println!(
        "total entregue ao programa: {} bytes",
        DELIVERED.load(Ordering::SeqCst)
    );
    endpoint.close().await;
    Ok(())
}

async fn say_go(conn: &Connection) -> Fallible<()> {
    let mut send = conn.open_uni().await?;
    send.write_all(b"pode falar").await?;
    send.finish()?;
    Ok(())
}

async fn hear_go(conn: &Connection) -> Fallible<()> {
    let mut recv = conn.accept_uni().await?;
    if recv.read_to_end(16).await? != b"pode falar" {
        return Err("o outro lado não disse \"pode falar\"".into());
    }
    Ok(())
}

async fn answer(mut send: SendStream, mut recv: RecvStream) -> Fallible<()> {
    let mut first = [0u8; 1];
    recv.read_exact(&mut first).await?;
    DELIVERED.fetch_add(1, Ordering::SeqCst);
    if first[0] == b'e' {
        let mut data = [0u8; 64];
        while recv.read_exact(&mut data).await.is_ok() {
            DELIVERED.fetch_add(64, Ordering::SeqCst);
            send.write_all(&data).await?;
        }
    } else {
        let mut data = vec![0u8; 64 * 1024];
        let mut total = 0u64;
        while let Some(count) = recv.read(&mut data).await? {
            total += count as u64;
        }
        DELIVERED.fetch_add(total, Ordering::SeqCst);
        send.write_all(&total.to_be_bytes()).await?;
    }
    send.finish()?;
    Ok(())
}

async fn megabyte(conn: &Connection) -> Fallible<()> {
    let (mut send, mut recv) = conn.open_bi().await?;
    send.write_all(b"s").await?;
    send.write_all(&vec![9u8; MEGABYTE]).await?;
    send.finish()?;
    let mut total = [0u8; 8];
    recv.read_exact(&mut total).await?;
    if u64::from_be_bytes(total) != MEGABYTE as u64 {
        return Err("o MB não chegou inteiro".into());
    }
    Ok(())
}

async fn round(send: &mut SendStream, recv: &mut RecvStream, number: u64) -> Fallible<Duration> {
    let mut data = [7u8; 64];
    data[..8].copy_from_slice(&number.to_be_bytes());
    let started = Instant::now();
    send.write_all(&data).await?;
    let mut back = [0u8; 64];
    recv.read_exact(&mut back).await?;
    if back != data {
        return Err("a volta veio diferente".into());
    }
    Ok(started.elapsed())
}

fn millis(duration: Duration) -> String {
    format!("{:.1}", duration.as_secs_f64() * 1000.0)
}

async fn reach(options: &Options) -> Fallible<(Endpoint, Connection)> {
    let endpoint = endpoint(options).await?;
    let mut addr: EndpointAddr =
        serde_json::from_str(&std::fs::read_to_string(options.need("outro")?)?)?;
    if options.get("caminho") == Some("passagem") {
        addr.addrs.retain(|addr| addr.is_relay());
    }
    if let Some(expected) = options.get("finge") {
        addr.id = expected.parse()?;
    }
    let started = Instant::now();
    let conn = timeout(Duration::from_secs(30), endpoint.connect(addr, ALPN))
        .await
        .map_err(|_| "TEMPO ESGOTADO ao ligar")??;
    println!(
        "primeira ligação em {} ms; caminho {}; grupo {:?}",
        started.elapsed().as_millis(),
        path(&conn),
        group(&conn)
    );
    if options.get("codigo").is_none() {
        timeout(Duration::from_secs(10), hear_go(&conn))
            .await
            .map_err(|_| "o outro lado não disse \"pode falar\" em 10 s")??;
        println!(
            "o outro lado leu o grupo, aceitou e disse \"pode falar\" em {} ms",
            started.elapsed().as_millis()
        );
    }
    Ok((endpoint, conn))
}

async fn connect(options: Options) -> Fallible<()> {
    let (endpoint, conn) = reach(&options).await?;
    let started = Instant::now();
    if options.get("caminho") != Some("passagem") {
        let mut paths = conn.paths_stream();
        match timeout(
            Duration::from_secs(30),
            paths.wait_any(|path| path.is_selected() && path.is_ip()),
        )
        .await
        {
            Ok(Some(_)) => println!(
                "caminho direto em {} ms depois de ligar",
                started.elapsed().as_millis()
            ),
            _ => println!("NÃO ficou direto em 30 s: segue pela passagem"),
        }
    }
    let (mut send, mut recv) = conn.open_bi().await?;
    send.write_all(b"e").await?;
    let before = path(&conn);
    let mut times = Vec::new();
    let mut other = 0;
    for number in 0..options.number("voltas", 500)? {
        times.push(round(&mut send, &mut recv, number).await?);
        other += u32::from(path(&conn) != before);
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    send.finish()?;
    times.sort();
    let at = |part: usize| millis(times[(times.len() * part / 100).min(times.len() - 1)]);
    println!(
        "ida e volta de 64 bytes: {} amostras; p50 {} ms, p95 {} ms, maior {} ms",
        times.len(),
        at(50),
        at(95),
        at(100)
    );
    println!(
        "caminho no início: {before}; no fim: {}; voltas por outro caminho: {other}",
        path(&conn)
    );
    let before = path(&conn);
    let limit = Duration::from_secs(options.number("prazo", 90)?);
    let started = Instant::now();
    let mut slowest = Duration::ZERO;
    let mut arrived = 0u32;
    let sent: Fallible<()> = async {
        for _ in 0..50 {
            let left = limit
                .checked_sub(started.elapsed())
                .ok_or("acabou o prazo")?;
            let one = Instant::now();
            timeout(left, megabyte(&conn))
                .await
                .map_err(|_| "acabou o prazo")??;
            slowest = slowest.max(one.elapsed());
            arrived += 1;
            if arrived == 1 || arrived == 10 {
                println!(
                    "  {arrived} MB confirmados em {:.2} s",
                    started.elapsed().as_secs_f64()
                );
            }
        }
        Ok(())
    }
    .await;
    let took = started.elapsed().as_secs_f64();
    println!(
        "{arrived} de 50 MB confirmados em {took:.2} s ({:.2} MB/s; o MB mais lento, {:.2} s); caminho no início: {before}; no fim: {}",
        f64::from(arrived) / took,
        slowest.as_secs_f64(),
        path(&conn)
    );
    if let Err(problem) = sent {
        println!("os 50 MB NÃO passaram: {problem}");
    }
    conn.close(0u32.into(), b"fim");
    endpoint.close().await;
    Ok(())
}

async fn refused(options: Options) -> Fallible<()> {
    let expected = VarInt::from_u32(options.need("codigo")?.parse()?);
    let outcome = reach(&options).await;
    let (endpoint, conn) = match outcome {
        Ok(pair) => pair,
        Err(problem) => {
            println!("recusado ainda ao ligar: {problem:?}");
            return Ok(());
        }
    };
    let tried: Fallible<Duration> = async {
        let (mut send, mut recv) = conn.open_bi().await?;
        send.write_all(b"e").await?;
        round(&mut send, &mut recv, 0).await
    }
    .await;
    if tried.is_ok() {
        return Err("DEVIA ser recusado, e respondeu".into());
    }
    match timeout(Duration::from_secs(10), conn.closed()).await {
        Ok(iroh::endpoint::ConnectionError::ApplicationClosed(close))
            if close.error_code == expected =>
        {
            println!(
                "recusado pelo outro lado, código {expected}: {}",
                String::from_utf8_lossy(&close.reason)
            );
        }
        other => return Err(format!("recusado por outro motivo: {other:?}").into()),
    }
    endpoint.close().await;
    Ok(())
}

async fn watch(options: Options) -> Fallible<()> {
    let (endpoint, mut conn) = reach(&options).await?;
    let start = Instant::now();
    let length = Duration::from_secs(options.number("segundos", 60)?);
    let mut last = Instant::now();
    let mut shown = String::new();
    let (mut number, mut dials) = (0u64, 0u32);
    let mut stream = None;
    while start.elapsed() < length {
        if conn.close_reason().is_some() {
            println!(
                "+{:.1} s: a ligação caiu ({:?}); ligo de novo",
                start.elapsed().as_secs_f64(),
                conn.close_reason()
            );
            let addr: EndpointAddr =
                serde_json::from_str(&std::fs::read_to_string(options.need("outro")?)?)?;
            stream = None;
            dials += 1;
            match timeout(Duration::from_secs(10), endpoint.connect(addr, ALPN)).await {
                Ok(Ok(next))
                    if timeout(Duration::from_secs(10), hear_go(&next))
                        .await
                        .is_ok_and(|heard| heard.is_ok()) =>
                {
                    println!(
                        "+{:.1} s: religado; grupo lido outra vez: {:?}",
                        start.elapsed().as_secs_f64(),
                        group(&next)
                    );
                    conn = next
                }
                other => {
                    println!(
                        "+{:.1} s: ainda não ({})",
                        start.elapsed().as_secs_f64(),
                        if other.is_err() { "tempo" } else { "erro" }
                    );
                    tokio::time::sleep(Duration::from_millis(500)).await;
                    continue;
                }
            }
        }
        if stream.is_none() {
            let (mut send, recv) = match conn.open_bi().await {
                Ok(pair) => pair,
                Err(_) => continue,
            };
            if send.write_all(b"e").await.is_err() {
                continue;
            }
            stream = Some((send, recv));
        }
        let Some((send, recv)) = stream.as_mut() else {
            continue;
        };
        number += 1;
        if round(send, recv, number).await.is_ok() {
            let gap = last.elapsed();
            last = Instant::now();
            if gap > Duration::from_millis(1000) {
                println!(
                    "+{:.1} s: voltou depois de {:.1} s parado, por {}",
                    start.elapsed().as_secs_f64(),
                    gap.as_secs_f64(),
                    path(&conn)
                );
            }
        } else {
            stream = None;
        }
        let now = path(&conn);
        if now != shown {
            println!("+{:.1} s: caminho {now}", start.elapsed().as_secs_f64());
            shown = now;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    println!(
        "fim: {number} voltas, {dials} religações, último sinal há {} ms, caminho {}",
        last.elapsed().as_millis(),
        path(&conn)
    );
    let alive = last.elapsed() < Duration::from_secs(2);
    conn.close(0u32.into(), b"fim");
    endpoint.close().await;
    if alive {
        Ok(())
    } else {
        Err("não voltou".into())
    }
}

#[tokio::main]
async fn main() -> Fallible<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "error".into()),
        )
        .with_writer(std::io::stderr)
        .init();
    let mut arguments = std::env::args().skip(1);
    let command = arguments.next().unwrap_or_default();
    let options = Options::read(arguments)?;
    match command.as_str() {
        "chave" => {
            println!("{}", key(&options)?.public());
            Ok(())
        }
        "atende" => serve(options).await,
        "liga" => connect(options).await,
        "recusa" => refused(options).await,
        "vigia" => watch(options).await,
        other => Err(format!("comando desconhecido: {other}").into()),
    }
}
