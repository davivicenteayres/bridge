use std::error::Error;
use std::net::SocketAddr;
use std::time::Instant;

use bridge_host::net::{Guests, secured};
use bridge_host::peers::MachineId;
use iroh::endpoint::Connection;
use iroh::{Endpoint, EndpointAddr, SecretKey};

type Fallible<T> = Result<T, Box<dyn Error + Send + Sync>>;

const PIECE: usize = 1 << 20;
const PIECES: usize = 200;
const SMALL: usize = 2000;
const ROUNDS: usize = 7;

async fn open(identity: &SecretKey, other: &SecretKey) -> Fallible<Endpoint> {
    let guest = MachineId::new(*other.public().as_bytes());
    let builder = secured(identity.clone(), &[], Guests::new([guest]));
    Ok(builder.clear_ip_transports().bind_addr("127.0.0.1:0")?.bind().await?)
}

async fn serve(line: Connection) -> Fallible<()> {
    let piece = vec![7_u8; PIECE];
    while let Ok((mut send, mut recv)) = line.accept_bi().await {
        let asked = recv.read_to_end(1024).await?;
        let size = if asked[0] == 1 { PIECE } else { 100 };
        send.write_all(&piece[..size]).await?;
        send.finish()?;
    }
    Ok(())
}

async fn ask(line: &Connection, what: u8) -> Fallible<usize> {
    let (mut send, mut recv) = line.open_bi().await?;
    send.write_all(&[what; 200]).await?;
    send.finish()?;
    Ok(recv.read_to_end(PIECE).await?.len())
}

fn middle(mut all: Vec<f64>) -> f64 {
    all.sort_by(f64::total_cmp);
    all[all.len() / 2]
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Fallible<()> {
    let (a, b) = (SecretKey::generate(), SecretKey::generate());
    let (here, there) = (open(&a, &b).await?, open(&b, &a).await?);
    let port = there.bound_sockets()[0].port();
    let place = SocketAddr::from(([127, 0, 0, 1], port));
    let address = EndpointAddr::new(there.id()).with_ip_addr(place);
    let host = there.clone();
    let alpn = std::env::args().nth(1).ok_or("the ALPN")?;
    tokio::spawn(async move {
        if let Some(coming) = host.accept().await {
            let _ends = serve(coming.await?).await;
        }
        Fallible::Ok(())
    });
    let line = here.connect(address, alpn.as_bytes()).await?;
    let (mut big, mut small) = (Vec::new(), Vec::new());
    for _ in 0..ROUNDS {
        let since = Instant::now();
        for _ in 0..PIECES {
            assert_eq!(ask(&line, 1).await?, PIECE);
        }
        big.push(PIECES as f64 / since.elapsed().as_secs_f64());
        let since = Instant::now();
        for _ in 0..SMALL {
            assert_eq!(ask(&line, 0).await?, 100);
        }
        small.push(since.elapsed().as_secs_f64() * 1e6 / SMALL as f64);
    }
    println!("RAPIDEZ {:.0} MB/s, pedido pequeno {:.0} us", middle(big), middle(small));
    Ok(())
}
