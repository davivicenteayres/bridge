use std::path::{Path, PathBuf};
use std::sync::Arc;

use bridge_accounts::settings::{is_origin, key};
use iroh_base::RelayUrl;
use rustls::ServerConfig;
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

use crate::gate::Speeds;

pub struct Settings {
    pub url: RelayUrl,
    pub accounts: String,
    pub port: u16,
    pub key: [u8; 32],
    pub tls: ServerConfig,
    pub speeds: Speeds,
}

impl Settings {
    pub fn read(var: impl Fn(&str) -> Option<String>) -> Result<Self, &'static str> {
        let origin = var("KB_ORIGIN").filter(|it| is_origin(it));
        let url: Option<RelayUrl> = origin.and_then(|it| it.parse().ok());
        let url = url.ok_or("KB_ORIGIN")?;
        let port = |name: &'static str| {
            let port = var(name).and_then(|it| it.parse::<u16>().ok());
            port.filter(|it| *it != 0).ok_or(name)
        };
        let speed = |name: &'static str| {
            let kilobytes = var(name).and_then(|it| it.parse::<u32>().ok());
            let kilobytes = kilobytes.filter(|it| *it != 0).ok_or(name)?;
            Ok::<_, &'static str>(u64::from(kilobytes) * 1024)
        };
        let secrets = PathBuf::from(var("CREDENTIALS_DIRECTORY").ok_or("CREDENTIALS_DIRECTORY")?);
        let host = url.host_str().ok_or("KB_ORIGIN")?.to_owned();
        Ok(Self {
            accounts: format!("http://127.0.0.1:{}", port("KB_PORT")?),
            port: port("KB_RELAY_PORT")?,
            key: key(&secrets.join("relay-key")).ok_or("relay-key")?,
            tls: tls(&secrets, &host).ok_or("certificates")?,
            speeds: Speeds {
                total: speed("KB_RELAY_TOTAL_KB")?,
                slow: speed("KB_RELAY_SLOW_KB")?,
            },
            url,
        })
    }
}

fn tls(secrets: &Path, host: &str) -> Option<ServerConfig> {
    let files = std::fs::read_dir(secrets).ok()?;
    let ending = format!("_{host}.crt");
    let named = files.flatten().map(|file| file.path()).filter(|path| {
        let name = path.file_name().and_then(|name| name.to_str());
        name.is_some_and(|name| name.ends_with(&ending))
    });
    let read = |place: PathBuf| {
        let changed = std::fs::metadata(&place).ok()?.modified().ok()?;
        let chain = CertificateDer::pem_file_iter(&place).ok()?;
        let chain: Vec<_> = chain.collect::<Result<_, _>>().ok()?;
        let key = PrivateKeyDer::from_pem_file(place.with_extension("key")).ok()?;
        let config = ServerConfig::builder_with_provider(Arc::new(default_provider()));
        let config = config.with_safe_default_protocol_versions().ok()?;
        let config = config.with_no_client_auth().with_single_cert(chain, key);
        Some((changed, config.ok()?))
    };
    let newest = named.filter_map(read).max_by_key(|(changed, _)| *changed);
    newest.map(|(_, config)| config)
}
