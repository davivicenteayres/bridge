use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use data_encoding::{BASE64URL_NOPAD, HEXLOWER};
use reqwest::redirect::Policy;
use reqwest::{Client, RequestBuilder, Url};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::codes::Opened;
use crate::login::{Leaving, Provider, Returned, Secret, hash};

#[cfg(test)]
mod tests;

const ANSWER_LIFE: Duration = Duration::from_secs(5);
const LONGEST_ANSWER: usize = 64 * 1024;
const LONGEST_NUMBER: usize = 64;
const LONGEST_SHOWN: usize = 200;
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    NoAnswer,
    Strange,
    SaidNo,
}

pub struct App {
    pub id: String,
    pub secret: String,
}

struct Site {
    app: App,
    authorize: String,
    token: String,
    device: String,
    revoke: String,
}

pub struct Providers {
    client: Client,
    origin: String,
    github: Site,
    github_user: String,
    google: Site,
    not_revoked: AtomicU64,
}

pub struct Shown {
    pub code: String,
    pub page: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Polled {
    NotYet,
    SlowDown,
    Expired,
    SaidNo,
    Number(String),
}

#[derive(Deserialize)]
struct Tokens {
    access_token: Option<String>,
    id_token: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Device {
    device_code: String,
    user_code: String,
    #[serde(alias = "verification_url")]
    verification_uri: String,
    expires_in: u64,
    #[serde(default)]
    interval: u64,
}

#[derive(Deserialize)]
struct GitHubUser {
    id: u64,
}

#[derive(Deserialize)]
struct GoogleClaims {
    iss: String,
    aud: String,
    exp: u64,
    sub: String,
}

#[derive(Serialize)]
struct Revoked<'a> {
    access_token: &'a str,
}

impl Providers {
    pub fn new(origin: &str, github: App, google: App) -> Result<Self, Failed> {
        let revoke = format!("https://api.github.com/applications/{}/token", github.id);
        let github = Site {
            app: github,
            authorize: "https://github.com/login/oauth/authorize".to_owned(),
            token: "https://github.com/login/oauth/access_token".to_owned(),
            device: "https://github.com/login/device/code".to_owned(),
            revoke,
        };
        let google = Site {
            app: google,
            authorize: "https://accounts.google.com/o/oauth2/v2/auth".to_owned(),
            token: "https://oauth2.googleapis.com/token".to_owned(),
            device: "https://oauth2.googleapis.com/device/code".to_owned(),
            revoke: "https://oauth2.googleapis.com/revoke".to_owned(),
        };
        let user = "https://api.github.com/user".to_owned();
        Self::at(origin, github, user, google, true)
    }

    fn at(
        origin: &str,
        github: Site,
        github_user: String,
        google: Site,
        only_https: bool,
    ) -> Result<Self, Failed> {
        let client = Client::builder()
            .https_only(only_https)
            .redirect(Policy::none())
            .timeout(ANSWER_LIFE)
            .user_agent("KiwiBridge")
            .build()
            .map_err(|_| Failed::Strange)?;
        Ok(Self {
            client,
            origin: origin.to_owned(),
            github,
            github_user,
            google,
            not_revoked: AtomicU64::new(0),
        })
    }

    pub fn not_revoked(&self) -> u64 {
        self.not_revoked.load(Ordering::Relaxed)
    }

    pub fn page(&self, leaving: &Leaving) -> Result<String, Failed> {
        let site = self.site(leaving.provider);
        let (state, challenge) = (
            HEXLOWER.encode(&leaving.state),
            BASE64URL_NOPAD.encode(&hash(verifier(&leaving.verifier).as_bytes())),
        );
        let back = self.back(leaving.provider);
        let mut query = vec![
            ("client_id", site.app.id.as_str()),
            ("redirect_uri", &back),
            ("response_type", "code"),
            ("state", &state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("prompt", "select_account"),
        ];
        if leaving.provider == Provider::Google {
            query.push(("scope", "openid"));
        }
        let page = Url::parse_with_params(&site.authorize, query);
        page.map(String::from).map_err(|_| Failed::Strange)
    }

    pub async fn number(
        &self,
        returned: &Returned,
        code: &str,
        now: u64,
    ) -> Result<String, Failed> {
        let provider = returned.provider();
        let site = self.site(provider);
        let form = [
            ("client_id", site.app.id.as_str()),
            ("client_secret", &site.app.secret),
            ("code", code),
            ("redirect_uri", &self.back(provider)),
            ("code_verifier", &verifier(&returned.verifier)),
            ("grant_type", "authorization_code"),
        ];
        let tokens = self.answer(self.client.post(&site.token).form(&form));
        let tokens: Tokens = tokens.await?;
        if tokens.error.is_some() {
            return Err(Failed::SaidNo);
        }
        self.read_and_revoke(provider, tokens, now).await
    }

    pub async fn open_code(&self, provider: Provider) -> Result<(Opened, Shown), Failed> {
        let site = self.site(provider);
        let mut form = vec![("client_id", site.app.id.as_str())];
        if provider == Provider::Google {
            form.push(("scope", "openid"));
        }
        let device = self.answer(self.client.post(&site.device).form(&form));
        let device: Device = device.await?;
        let is_page = device.verification_uri.starts_with("https://");
        if !is_page || !is_plain(&device.user_code) || !is_plain(&device.verification_uri) {
            return Err(Failed::Strange);
        }
        let opened = Opened {
            provider,
            device_code: device.device_code,
            life: Duration::from_secs(device.expires_in),
            wait: Duration::from_secs(device.interval),
        };
        let shown = Shown {
            code: device.user_code,
            page: device.verification_uri,
        };
        Ok((opened, shown))
    }

    pub async fn poll(&self, opened: &Opened, now: u64) -> Result<Polled, Failed> {
        let site = self.site(opened.provider);
        let mut form = vec![
            ("client_id", site.app.id.as_str()),
            ("device_code", &opened.device_code),
            ("grant_type", DEVICE_GRANT),
        ];
        if opened.provider == Provider::Google {
            form.push(("client_secret", &site.app.secret));
        }
        let tokens = self.answer(self.client.post(&site.token).form(&form));
        let tokens: Tokens = tokens.await?;
        match tokens.error.as_deref() {
            None => {
                let number = self.read_and_revoke(opened.provider, tokens, now).await?;
                Ok(Polled::Number(number))
            }
            Some("authorization_pending") => Ok(Polled::NotYet),
            Some("slow_down") => Ok(Polled::SlowDown),
            Some("expired_token") => Ok(Polled::Expired),
            Some("access_denied") => Ok(Polled::SaidNo),
            Some(_) => Err(Failed::Strange),
        }
    }

    async fn read_and_revoke(
        &self,
        provider: Provider,
        tokens: Tokens,
        now: u64,
    ) -> Result<String, Failed> {
        let token = tokens.access_token.ok_or(Failed::Strange)?;
        let number = match (provider, tokens.id_token) {
            (Provider::GitHub, _) => self.github_number(&token).await,
            (Provider::Google, Some(proof)) => google_number(&proof, &self.google.app.id, now),
            (Provider::Google, None) => Err(Failed::Strange),
        };
        if !self.revoke(provider, &token).await {
            self.not_revoked.fetch_add(1, Ordering::Relaxed);
        }
        number
    }

    async fn github_number(&self, token: &str) -> Result<String, Failed> {
        let user = self.client.get(&self.github_user).bearer_auth(token);
        let user: GitHubUser = self.answer(user).await?;
        Ok(user.id.to_string())
    }

    async fn revoke(&self, provider: Provider, token: &str) -> bool {
        let site = self.site(provider);
        let request = match provider {
            Provider::GitHub => self
                .client
                .delete(&site.revoke)
                .basic_auth(&site.app.id, Some(&site.app.secret))
                .json(&Revoked {
                    access_token: token,
                }),
            Provider::Google => self.client.post(&site.revoke).form(&[("token", token)]),
        };
        let answer = request.send().await;
        answer.is_ok_and(|answer| answer.status().is_success())
    }

    async fn answer<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T, Failed> {
        let request = request.header("accept", "application/json");
        let mut answer = request.send().await.map_err(|_| Failed::NoAnswer)?;
        if answer.status().is_server_error() {
            return Err(Failed::NoAnswer);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = answer.chunk().await.map_err(|_| Failed::NoAnswer)? {
            if bytes.len() + chunk.len() > LONGEST_ANSWER {
                return Err(Failed::Strange);
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(|_| Failed::Strange)
    }

    const fn site(&self, provider: Provider) -> &Site {
        match provider {
            Provider::GitHub => &self.github,
            Provider::Google => &self.google,
        }
    }

    fn back(&self, provider: Provider) -> String {
        let name = match provider {
            Provider::GitHub => "github",
            Provider::Google => "google",
        };
        format!("{}/back/{name}", self.origin)
    }
}

fn verifier(secret: &Secret) -> String {
    HEXLOWER.encode(secret)
}

fn google_number(proof: &str, app: &str, now: u64) -> Result<String, Failed> {
    let middle = proof.split('.').nth(1).ok_or(Failed::Strange)?;
    let bytes = BASE64URL_NOPAD
        .decode(middle.as_bytes())
        .map_err(|_| Failed::Strange)?;
    let claims: GoogleClaims = serde_json::from_slice(&bytes).map_err(|_| Failed::Strange)?;
    let is_google = ["https://accounts.google.com", "accounts.google.com"];
    let is_number = (1..=LONGEST_NUMBER).contains(&claims.sub.len())
        && claims.sub.bytes().all(|b| b.is_ascii_digit());
    if !is_google.contains(&claims.iss.as_str())
        || claims.aud != app
        || claims.exp <= now
        || !is_number
    {
        return Err(Failed::Strange);
    }
    Ok(claims.sub)
}

fn is_plain(text: &str) -> bool {
    (1..=LONGEST_SHOWN).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_graphic())
}
