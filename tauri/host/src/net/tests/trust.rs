use std::net::{Ipv4Addr, TcpListener};
use std::time::Duration;

use iroh::endpoint::Builder;
use iroh::tls::CaTlsConfig;
use iroh::{RelayUrl, SecretKey, Watcher};
use iroh_relay::server::{CertConfig, RelayConfig, RelayUrls, Server, ServerConfig, TlsConfig};
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use tokio::time::timeout;

use crate::net::{Guests, has_a_trust_list, secured};

const SOON: Duration = Duration::from_secs(30);
const A_MOMENT: Duration = Duration::from_secs(5);

async fn relay_signed_by_itself() -> (Server, RelayUrl, CertificateDer<'static>) {
    let signed = rcgen::generate_simple_self_signed(["127.0.0.1".to_owned()]).unwrap();
    let certificate = signed.cert.der().clone();
    let key = PrivatePkcs8KeyDer::from(signed.signing_key.serialize_der());
    let tls = rustls::ServerConfig::builder_with_provider(aws_lc_rs::default_provider().into())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![certificate.clone()], key.into())
        .unwrap();
    let door = || TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let secure = door();
    let url: RelayUrl = format!("https://{}", secure.local_addr().unwrap())
        .parse()
        .unwrap();
    let cert = CertConfig::Manual { server_config: tls };
    let mut relay = RelayConfig::from_http_listener(door()).unwrap();
    relay.tls = Some(TlsConfig::from_https_listener(secure, cert).unwrap());
    relay.relay_urls = Some(RelayUrls::new([url.clone()]).unwrap());
    let mut config = ServerConfig::default();
    config.relay = Some(relay);
    (Server::spawn(config).await.unwrap(), url, certificate)
}

async fn finds_it(builder: Builder) -> bool {
    let endpoint = builder.bind().await.unwrap();
    let mut reports = endpoint.net_report();
    let looked = async {
        loop {
            if let Some(report) = reports.updated().await.unwrap() {
                return report.relay_latency.iter().next().is_some();
            }
        }
    };
    let found = timeout(SOON, looked).await.unwrap();
    let is_online = timeout(A_MOMENT, endpoint.online()).await.is_ok();
    endpoint.close().await;
    assert_eq!(found, is_online);
    is_online
}

#[test]
fn this_system_has_a_trust_list() {
    assert!(has_a_trust_list());
}

#[tokio::test]
async fn a_relay_whose_authority_the_system_does_not_know_is_refused() {
    let (_server, url, certificate) = relay_signed_by_itself().await;
    let ours = || {
        secured(
            SecretKey::generate(),
            std::slice::from_ref(&url),
            Guests::default(),
        )
    };

    let known = CaTlsConfig::custom_roots([certificate]);
    assert!(finds_it(ours().ca_tls_config(known)).await);
    assert!(!finds_it(ours()).await);
}
