use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use iroh::tls::CaTlsConfig;
use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, DnType, IsCa, KeyPair, date_time_ymd,
};
use rustls::client::danger::ServerCertVerifier;
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, Error};

use super::{OurListFirst, Verifier, apart, authorities, client};

const NAME: &str = "conta.exemplo.test";

struct Authority(CertifiedIssuer<'static, KeyPair>);

impl Authority {
    fn new() -> Self {
        Self::named("autoridade")
    }

    fn named(name: &str) -> Self {
        let mut it = CertificateParams::new(Vec::new()).unwrap();
        it.distinguished_name.push(DnType::CommonName, name);
        it.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        Self(CertifiedIssuer::self_signed(it, KeyPair::generate().unwrap()).unwrap())
    }

    fn vouches(&self, name: &str, is_over: bool) -> CertificateDer<'static> {
        let mut it = CertificateParams::new(vec![name.to_owned()]).unwrap();
        if is_over {
            it.not_after = date_time_ymd(2001, 1, 1);
        }
        let key = KeyPair::generate().unwrap();
        it.signed_by(&key, &self.0).unwrap().der().clone()
    }

    fn list(&self) -> Verifier {
        let list = CaTlsConfig::custom_roots([self.0.der().clone()]);
        let provider = Arc::new(aws_lc_rs::default_provider());
        list.server_cert_verifier(provider).unwrap()
    }
}

fn asks(ours: &Authority, system: Option<&Authority>) -> (OurListFirst, Arc<AtomicUsize>) {
    let times = Arc::new(AtomicUsize::new(0));
    let (counts, system) = (Arc::clone(&times), system.map(Authority::list));
    let opens = Box::new(move || {
        counts.fetch_add(1, Ordering::Relaxed);
        system.clone()
    });
    (OurListFirst::new(ours.list(), opens), times)
}

fn says(list: &OurListFirst, server: &CertificateDer<'_>) -> Result<(), Error> {
    let now = UnixTime::since_unix_epoch(Duration::from_secs(1_800_000_000));
    let name = ServerName::try_from(NAME).unwrap();
    list.verify_server_cert(server, &[], &name, &[], now)
        .map(drop)
}

#[test]
fn who_our_list_knows_is_never_asked_to_the_system() {
    let ours = Authority::new();
    let (list, asked) = asks(&ours, Some(&Authority::named("empresa")));
    assert_eq!(says(&list, &ours.vouches(NAME, false)), Ok(()));
    assert_eq!(asked.load(Ordering::Relaxed), 0);
}

#[test]
fn a_company_authority_the_system_trusts_is_accepted() {
    let company = Authority::named("empresa");
    let (list, asked) = asks(&Authority::new(), Some(&company));
    for _ in 0..2 {
        assert_eq!(says(&list, &company.vouches(NAME, false)), Ok(()));
    }
    assert_eq!(asked.load(Ordering::Relaxed), 1);
}

#[test]
fn a_wrong_certificate_is_refused_without_asking_the_system() {
    let ours = Authority::new();
    let (list, asked) = asks(&ours, Some(&ours));
    assert!(says(&list, &ours.vouches(NAME, true)).is_err());
    assert!(says(&list, &ours.vouches("outro.exemplo.test", false)).is_err());
    assert_eq!(asked.load(Ordering::Relaxed), 0);
}

#[test]
fn a_certificate_with_a_known_name_and_another_key_is_refused_without_asking() {
    let (ours, copy) = (Authority::new(), Authority::new());
    let (list, asked) = asks(&ours, Some(&copy));
    let said = says(&list, &copy.vouches(NAME, false));
    assert_eq!(
        said,
        Err(Error::InvalidCertificate(CertificateError::BadSignature))
    );
    assert_eq!(asked.load(Ordering::Relaxed), 0);
}

#[test]
fn a_wrong_certificate_from_a_company_is_refused_too() {
    let company = Authority::named("empresa");
    let (list, _) = asks(&Authority::new(), Some(&company));
    for (name, is_over) in [(NAME, true), ("outro.exemplo.test", false)] {
        assert!(says(&list, &company.vouches(name, is_over)).is_err());
    }
}

#[tokio::test]
async fn a_slow_answer_from_the_system_holds_nothing_else() {
    let held = apart(async {
        std::thread::sleep(Duration::from_millis(400));
        "respondeu"
    });
    let ticks = Arc::new(AtomicUsize::new(0));
    let counts = async {
        loop {
            tokio::time::sleep(Duration::from_millis(10)).await;
            ticks.fetch_add(1, Ordering::Relaxed);
        }
    };
    let said = tokio::select! {
        said = held => said,
        () = counts => None,
    };
    assert_eq!(said, Some("respondeu"));
    assert!(ticks.load(Ordering::Relaxed) >= 5);
}

#[tokio::test]
async fn who_stops_waiting_stops_the_request() {
    let (tells, told) = tokio::sync::oneshot::channel::<()>();
    let asks = apart(async move {
        std::future::pending::<()>().await;
        drop(tells);
    });
    assert!(
        tokio::time::timeout(Duration::from_millis(50), asks)
            .await
            .is_err()
    );
    let ended = tokio::time::timeout(Duration::from_secs(5), told).await;
    assert!(ended.is_ok_and(|it| it.is_err()));
}

#[test]
fn nobody_knows_a_stranger_even_without_a_system_list() {
    let stranger = Authority::named("estranha").vouches(NAME, false);
    let unknown = Err(Error::InvalidCertificate(CertificateError::UnknownIssuer));
    let ours = Authority::new();
    assert_eq!(says(&asks(&ours, None).0, &stranger), unknown);
    assert_eq!(
        says(
            &asks(&ours, Some(&Authority::named("empresa"))).0,
            &stranger
        ),
        unknown
    );
}

#[test]
fn the_same_list_serves_the_relay_and_the_server() {
    let provider = Arc::new(aws_lc_rs::default_provider());
    assert!(authorities().server_cert_verifier(provider).is_ok());
    assert!(client().unwrap().build().is_ok());
}
