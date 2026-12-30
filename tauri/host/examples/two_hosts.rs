use std::error::Error;
use std::fs;
use std::sync::Arc;
use std::time::Duration;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use bridge_host::confirm::Role;
use bridge_host::desk::{Desk, NONCE_LIFE};
use bridge_host::hands::CoreHands;
use bridge_host::net::{Answer, CallError, Caller, Guests, Host, UNKNOWN_MACHINE, secured};
use bridge_host::peers::{MachineId, OrderKey, Peer, Peers};
use bridge_host::signing::{OrderSigner, Unsigned};
use iroh::endpoint::Builder;
use iroh::{Endpoint, EndpointAddr, RelayUrl, SecretKey};
use tokio::time::timeout;

#[cfg(not(debug_assertions))]
compile_error!("the test order key never ships: build this example without --release");

type Fallible<T> = Result<T, Box<dyn Error>>;

struct TestKey(EcdsaKeyPair);

impl OrderSigner for TestKey {
    async fn sign(&self, order: &Unsigned) -> Option<[u8; 64]> {
        let text = order.text();
        let signature = self.0.sign(&SystemRandom::new(), text.as_bytes()).ok()?;
        signature.as_ref().try_into().ok()
    }
}

fn relays() -> Vec<RelayUrl> {
    iroh::defaults::prod::default_relay_map().urls()
}

fn id_of(identity: &SecretKey) -> MachineId {
    MachineId::new(*identity.public().as_bytes())
}

async fn open(builder: Builder) -> Fallible<Endpoint> {
    let endpoint = builder.bind().await?;
    timeout(Duration::from_secs(20), endpoint.online()).await?;
    Ok(endpoint)
}

fn make(folder: &str) -> Fallible<()> {
    fs::create_dir_all(format!("{folder}/private"))?;
    fs::create_dir_all(format!("{folder}/public"))?;
    let identity = SecretKey::generate();
    let key = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING)?;
    fs::write(format!("{folder}/private/identity"), identity.to_bytes())?;
    fs::write(format!("{folder}/private/order"), key.to_pkcs8v1()?)?;
    fs::write(
        format!("{folder}/public/identity"),
        identity.public().as_bytes(),
    )?;
    fs::write(format!("{folder}/public/order"), key.public_key())?;
    Ok(())
}

async fn host(address: &str, seconds: u64, callers: &[String]) -> Fallible<()> {
    let mut peers = Peers::default();
    for folder in callers {
        let id: [u8; 32] = fs::read(format!("{folder}/identity"))?
            .as_slice()
            .try_into()?;
        let point: [u8; 65] = fs::read(format!("{folder}/order"))?.as_slice().try_into()?;
        let orders = Some(OrderKey::new(point).ok_or("not an order key")?);
        peers.add(
            MachineId::new(id),
            Peer {
                orders,
                confirms: None,
            },
        );
    }
    let identity = SecretKey::generate();
    let host = Host::new(
        Desk::new(id_of(&identity), Role::Receives, peers),
        Box::new(CoreHands::here(
            std::env::temp_dir().join("two-hosts"),
            false,
        )),
        Box::new(|line| println!("{line}")),
    );
    let endpoint = open(secured(identity, &relays(), host.guests())).await?;
    fs::write(address, serde_json::to_string(&endpoint.addr())?)?;
    println!("the host is up on {}", std::env::consts::OS);
    let served = timeout(
        Duration::from_secs(seconds),
        Arc::clone(&host).serve(endpoint.clone()),
    );
    println!("the host stopped by itself: {}", served.await.is_ok());
    println!("missed: {:?}", host.guests().take_missed());
    endpoint.close().await;
    Ok(())
}

async fn call(address: &str, folder: &str) -> Fallible<()> {
    let address: EndpointAddr = serde_json::from_str(&fs::read_to_string(address)?)?;
    let identity: [u8; 32] = fs::read(format!("{folder}/private/identity"))?
        .as_slice()
        .try_into()?;
    let order = fs::read(format!("{folder}/private/order"))?;
    let key = TestKey(EcdsaKeyPair::from_pkcs8(
        &ECDSA_P256_SHA256_FIXED_SIGNING,
        &order,
    )?);
    let stranger = TestKey(EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING)?);
    let guests = Guests::new([MachineId::new(*address.id.as_bytes())]);
    let known = open(secured(
        SecretKey::from_bytes(&identity),
        &relays(),
        guests.clone(),
    ))
    .await?;
    let caller = Caller::dial(&known, address.clone(), &relays())
        .await
        .map_err(|why| format!("{why:?}"))?;
    let seen = caller.see(&key).await;
    println!("signed see: {seen:?}");
    tokio::time::sleep(NONCE_LIFE + Duration::from_secs(5)).await;
    let late = caller.see(&key).await;
    println!("signed see on a line older than a number: {late:?}");
    let forged = caller.see(&stranger).await;
    println!("signed by another key: {forged:?}");
    let line = caller.connection().clone();
    let mut paths = line.paths_stream();
    let direct = timeout(
        Duration::from_secs(20),
        paths.wait_any(|path| path.is_selected() && path.is_ip()),
    )
    .await;
    println!("direct within 20 s: {}", matches!(direct, Ok(Some(_))));
    let again = caller.see(&key).await;
    println!("signed see again: {again:?}");
    known.close().await;
    let unknown = open(secured(SecretKey::generate(), &relays(), guests)).await?;
    let outside = Caller::dial(&unknown, address, &relays()).await.err();
    println!("a machine outside the list: {outside:?}");
    unknown.close().await;
    let is_right = [&seen, &late, &again]
        .iter()
        .all(|answer| matches!(answer, Ok(Answer::Seen(_))))
        && forged == Ok(Answer::Refused)
        && matches!(
            outside,
            Some(CallError::Closed(Some(UNKNOWN_MACHINE)) | CallError::Unreachable)
        );
    if is_right {
        Ok(())
    } else {
        Err("one of the answers is wrong".into())
    }
}

#[tokio::main]
async fn main() -> Fallible<()> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["make", folder] => make(folder),
        ["host", address, seconds, callers @ ..] => {
            let callers: Vec<String> = callers.iter().map(|&folder| folder.to_owned()).collect();
            host(address, seconds.parse()?, &callers).await
        }
        ["call", address, folder] => call(address, folder).await,
        _ => Err("make FOLDER | host ADDRESS SECONDS CALLER... | call ADDRESS FOLDER".into()),
    }
}
