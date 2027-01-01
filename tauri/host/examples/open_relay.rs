use std::error::Error;
use std::fs;
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::time::Duration;

use iroh::RelayUrl;
use iroh_relay::server::{QuicConfig, RelayConfig, RelayUrls, Server, ServerConfig};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

#[cfg(not(debug_assertions))]
compile_error!(
    "the open relay lets anyone in and never ships: build this example without --release"
);

const USAGE: &str = "open_relay URL PORT FINDS_ADDRESSES CERTIFICATE KEY SAID";
const LOOK_EVERY: Duration = Duration::from_millis(100);

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    if std::env::var_os("GITHUB_ACTIONS").is_none_or(|it| it != "true") {
        return Err("it lets anyone in: only the CI runs it".into());
    }
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [url, port, finds, certificate, key, said] = words.as_slice() else {
        return Err(USAGE.into());
    };
    let url: RelayUrl = url.parse()?;
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, port.parse()?))?;
    let mut relay = RelayConfig::from_http_listener(door)?;
    relay.relay_urls = Some(RelayUrls::new([url])?);
    let chain: Result<Vec<_>, _> = CertificateDer::pem_file_iter(certificate)?.collect();
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    let tls = rustls::ServerConfig::builder_with_provider(provider.into())
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_no_client_auth()
        .with_single_cert(chain?, PrivateKeyDer::from_pem_file(key)?)?;
    let mut quic = QuicConfig::new(finds.parse::<SocketAddr>()?);
    quic.server_config = Some(tls);
    let mut config = ServerConfig::default();
    config.relay = Some(relay);
    config.quic = Some(quic);
    let server = Server::spawn(config).await?;
    println!("the open relay is up");
    loop {
        let passed = server.metrics().server.bytes_sent.get();
        fs::write(format!("{said}.next"), passed.to_string())?;
        fs::rename(format!("{said}.next"), said)?;
        tokio::time::sleep(LOOK_EVERY).await;
    }
}
