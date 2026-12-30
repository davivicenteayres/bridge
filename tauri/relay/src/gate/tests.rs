use iroh_base::SecretKey;

use super::*;

const MANY: u64 = 1 << 30;

fn machine(seed: u8) -> EndpointId {
    SecretKey::from_bytes(&[seed; 32]).public()
}

struct Wire {
    outside: TcpStream,
    inside: TcpStream,
    name: String,
}

impl Wire {
    async fn sends(&mut self, bytes: usize) {
        self.outside.write_all(&vec![7; bytes]).await.unwrap();
    }

    async fn gets(&mut self, bytes: usize) {
        self.inside.read_exact(&mut vec![0; bytes]).await.unwrap();
    }

    async fn takes(self, bytes: usize) -> Duration {
        let (mut from, mut to) = (self.inside, self.outside);
        let began = Instant::now();
        let sends = async { to.write_all(&vec![7; bytes]).await.unwrap() };
        let mut heard = vec![0; bytes];
        let gets = async { from.read_exact(&mut heard).await.unwrap() };
        tokio::join!(sends, gets);
        began.elapsed()
    }
}

struct Bench {
    gate: Arc<Gate>,
    door: SocketAddr,
    relay: TcpListener,
}

async fn bench(speeds: Speeds) -> Bench {
    let here = "127.0.0.1:0";
    let (door, relay) = (TcpListener::bind(here), TcpListener::bind(here));
    let (door, relay) = (door.await.unwrap(), relay.await.unwrap());
    let gate = Gate::new(speeds);
    let place = door.local_addr().unwrap();
    tokio::spawn(Arc::clone(&gate).keep(door, relay.local_addr().unwrap()));
    Bench {
        gate,
        door: place,
        relay,
    }
}

impl Bench {
    async fn opens(&self, of: Option<EndpointId>) -> Wire {
        let mut outside = TcpStream::connect(self.door).await.unwrap();
        let head = b"GET /relay HTTP/1.1\r\nKB-Line: mine\r\nHost: ours\r\nUpgrade: x\r\n\r\n";
        outside.write_all(head).await.unwrap();
        let (mut inside, _) = self.relay.accept().await.unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            head.push(inside.read_u8().await.unwrap());
        }
        let head = String::from_utf8(head).unwrap();
        let [first, line, host, "Upgrade: x", "", ""] = head.split("\r\n").collect::<Vec<_>>()[..]
        else {
            panic!("{head}");
        };
        assert_eq!((first, host), ("GET /relay HTTP/1.1", "Host: ours"));
        let name = line.strip_prefix("kb-line: ").unwrap().to_owned();
        assert_eq!(name.len(), 32);
        assert!(!self.gate.knows("mine", machine(9)));
        if let Some(of) = of {
            assert!(self.gate.knows(&name, of));
            assert!(!self.gate.knows(&name, machine(9)), "a line has one owner");
        }
        Wire {
            outside,
            inside,
            name,
        }
    }
}

const FAST: Speeds = Speeds {
    total: MANY,
    slow: 64 * 1024,
};

#[tokio::test]
async fn what_passes_is_counted_for_who_sent_it_and_said_once() {
    let bench = bench(FAST).await;
    let (mut one, mut other) = (
        bench.opens(Some(machine(1))).await,
        bench.opens(Some(machine(2))).await,
    );
    one.sends(100_000).await;
    one.gets(100_000).await;
    other.sends(5).await;
    other.gets(5).await;
    let expected = BTreeMap::from([(machine(1), 100_000), (machine(2), 5)]);
    assert_eq!(bench.gate.passed(), expected);
    one.inside.write_all(&[1; 50_000]).await.unwrap();
    let mut heard = vec![0; 50_000];
    one.outside.read_exact(&mut heard).await.unwrap();
    let nothing = BTreeMap::from([(machine(1), 0), (machine(2), 0)]);
    assert_eq!(bench.gate.passed(), nothing, "what comes back is not");
    let name = one.name.clone();
    drop(one);
    while bench.gate.passed().contains_key(&machine(1)) {
        sleep(Duration::from_millis(5)).await;
    }
    assert!(!bench.gate.knows(&name, machine(1)), "the line is gone");
}

#[tokio::test]
async fn a_slow_computer_is_slow_over_its_two_lines_and_nobody_else() {
    let bench = bench(FAST).await;
    let (one, other) = (machine(1), machine(2));
    let first = bench.opens(Some(one)).await;
    let asked = BTreeSet::from([one, other]);
    bench.gate.slows(&asked, &BTreeSet::from([one]));
    let second = bench.opens(Some(one)).await;
    let quick = bench.opens(Some(other)).await;
    let (first, second, quick) = tokio::join!(
        first.takes(32 * 1024),
        second.takes(32 * 1024),
        quick.takes(1024 * 1024)
    );
    let both = first.max(second);
    assert!(both > Duration::from_millis(800), "{both:?}");
    assert!(both < Duration::from_secs(3), "{both:?}");
    assert!(quick < Duration::from_millis(500), "{quick:?}");
    bench.gate.slows(&asked, &BTreeSet::new());
    let again = bench.opens(Some(one)).await.takes(1024 * 1024).await;
    assert!(again < Duration::from_millis(500), "{again:?}");
}

#[tokio::test]
async fn near_the_total_each_computer_gets_the_same_however_many_lines_it_has() {
    let total = 1024 * 1024;
    let bench = bench(Speeds { total, slow: MANY });
    let bench = bench.await;
    let mut greedy = Vec::new();
    for _ in 0..4 {
        greedy.push(bench.opens(Some(machine(1))).await);
    }
    let alone = bench.opens(Some(machine(2))).await;
    let floods = greedy.into_iter().map(|it| tokio::spawn(it.takes(1 << 24)));
    let floods: Vec<_> = floods.collect();
    sleep(Duration::from_millis(200)).await;
    let took = alone.takes(512 * 1024).await;
    for flood in floods {
        flood.abort();
    }
    assert!(took > Duration::from_millis(700), "{took:?}");
    assert!(took < Duration::from_millis(1800), "{took:?}");
}
