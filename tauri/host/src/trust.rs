use std::fmt;
use std::future::{Future, pending};
use std::io;
use std::sync::{Arc, OnceLock};

use iroh::tls::CaTlsConfig;
use reqwest::{Client, ClientBuilder};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, aws_lc_rs};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, DigitallySignedStruct, Error, SignatureScheme};
use tokio::runtime::{Builder, Handle};
use tokio::task::JoinSet;

#[cfg(test)]
mod tests;

static APART: OnceLock<Option<Handle>> = OnceLock::new();

type Verifier = Arc<dyn ServerCertVerifier>;
type Opens = Box<dyn Fn() -> Option<Verifier> + Send + Sync>;

struct OurListFirst {
    ours: Verifier,
    system: OnceLock<Option<Verifier>>,
    opens: Opens,
}

pub fn authorities() -> CaTlsConfig {
    CaTlsConfig::custom_server_cert_verifier(Arc::new(|provider| {
        let ours = CaTlsConfig::embedded().server_cert_verifier(Arc::clone(&provider))?;
        let opens = Box::new(move || system(&provider));
        Ok(Arc::new(OurListFirst::new(ours, opens)))
    }))
}

pub fn client() -> io::Result<ClientBuilder> {
    let mut tls = authorities().client_config(Arc::new(aws_lc_rs::default_provider()))?;
    tls.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Client::builder().tls_backend_preconfigured(tls))
}

pub async fn apart<T: Send + 'static>(what: impl Future<Output = T> + Send + 'static) -> Option<T> {
    let there = APART.get_or_init(another_thread).as_ref()?;
    let mut one = JoinSet::new();
    one.spawn_on(what, there);
    one.join_next().await?.ok()
}

fn another_thread() -> Option<Handle> {
    let runtime = Builder::new_current_thread().enable_all().build().ok()?;
    let handle = runtime.handle().clone();
    let named = std::thread::Builder::new().name("server".to_owned());
    named
        .spawn(move || runtime.block_on(pending::<()>()))
        .ok()?;
    Some(handle)
}

fn system(provider: &Arc<CryptoProvider>) -> Option<Verifier> {
    let it = rustls_platform_verifier::Verifier::new(Arc::clone(provider)).ok()?;
    Some(Arc::new(it))
}

impl OurListFirst {
    fn new(ours: Verifier, opens: Opens) -> Self {
        Self {
            ours,
            system: OnceLock::new(),
            opens,
        }
    }
}

impl fmt::Debug for OurListFirst {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OurListFirst")
    }
}

impl ServerCertVerifier for OurListFirst {
    fn verify_server_cert(
        &self,
        server: &CertificateDer<'_>,
        between: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        stapled: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let said = self
            .ours
            .verify_server_cert(server, between, name, stapled, now);
        match said {
            Err(Error::InvalidCertificate(CertificateError::UnknownIssuer)) => {
                match self.system.get_or_init(&self.opens) {
                    Some(system) => system.verify_server_cert(server, between, name, stapled, now),
                    None => said,
                }
            }
            said => said,
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        server: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.ours.verify_tls12_signature(message, server, signed)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        server: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.ours.verify_tls13_signature(message, server, signed)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.ours.supported_verify_schemes()
    }
}
