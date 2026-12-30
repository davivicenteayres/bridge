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
pub mod tests;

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
    Expired,
    NotAllowed,
    Busy,
}

pub struct App {
    pub id: String,
    pub secret: String,
}

struct Site {
    app: App,
    code_app: Option<App>,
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
    google_user: String,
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
}

#[derive(Deserialize)]
struct Error {
    error: Option<String>,
    error_code: Option<String>,
}

#[derive(Deserialize)]
struct GoogleUser {
    sub: String,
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
    pub fn new(origin: &str, github: App, google: App, google_codes: App) -> Result<Self, Failed> {
        let revoke = format!("https://api.github.com/applications/{}/token", github.id);
        let github = Site {
            app: github,
            code_app: None,
            authorize: "https://github.com/login/oauth/authorize".to_owned(),
            token: "https://github.com/login/oauth/access_token".to_owned(),
            device: "https://github.com/login/device/code".to_owned(),
            revoke,
        };
        let google = Site {
            app: google,
            code_app: Some(google_codes),
            authorize: "https://accounts.google.com/o/oauth2/v2/auth".to_owned(),
            token: "https://oauth2.googleapis.com/token".to_owned(),
            device: "https://oauth2.googleapis.com/device/code".to_owned(),
            revoke: "https://oauth2.googleapis.com/revoke".to_owned(),
        };
        let users = [
            "https://api.github.com/user",
            "https://openidconnect.googleapis.com/v1/userinfo",
        ];
        Self::at(origin, github, google, users.map(str::to_owned), true)
    }

    fn at(
        origin: &str,
        github: Site,
        google: Site,
        [github_user, google_user]: [String; 2],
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
            google_user,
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
        let tokens = tokens.await?.map_err(|error| why(&error))?;
        self.read_and_revoke(provider, &site.app, tokens, now).await
    }

    pub async fn open_code(&self, provider: Provider) -> Result<(Opened, Shown), Failed> {
        let site = self.site(provider);
        let mut form = vec![("client_id", site.code_app().id.as_str())];
        if provider == Provider::Google {
            form.push(("scope", "openid"));
        }
        let device = self.answer(self.client.post(&site.device).form(&form));
        let device: Device = device.await?.map_err(|error| why(&error))?;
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
        let app = site.code_app();
        let mut form = vec![
            ("client_id", app.id.as_str()),
            ("device_code", &opened.device_code),
            ("grant_type", DEVICE_GRANT),
        ];
        if opened.provider == Provider::Google {
            form.push(("client_secret", &app.secret));
        }
        let tokens = self.answer(self.client.post(&site.token).form(&form));
        let tokens = match tokens.await? {
            Ok(tokens) => tokens,
            Err(error) => {
                return match error.as_str() {
                    "authorization_pending" => Ok(Polled::NotYet),
                    "slow_down" => Ok(Polled::SlowDown),
                    "expired_token" | "invalid_grant" => Ok(Polled::Expired),
                    "access_denied" => Ok(Polled::SaidNo),
                    _ => Err(why(&error)),
                };
            }
        };
        let number = self.read_and_revoke(opened.provider, app, tokens, now);
        Ok(Polled::Number(number.await?))
    }

    async fn read_and_revoke(
        &self,
        provider: Provider,
        app: &App,
        tokens: Tokens,
        now: u64,
    ) -> Result<String, Failed> {
        let token = tokens.access_token.ok_or(Failed::Strange)?;
        let number = match (provider, tokens.id_token) {
            (Provider::GitHub, _) => self.github_number(&token).await,
            (Provider::Google, Some(proof)) => google_number(&proof, &app.id, now),
            (Provider::Google, None) => self.google_number(&token).await,
        };
        if !self.revoke(provider, &token).await {
            self.not_revoked.fetch_add(1, Ordering::Relaxed);
        }
        number
    }

    async fn github_number(&self, token: &str) -> Result<String, Failed> {
        let user = self.client.get(&self.github_user).bearer_auth(token);
        let user: GitHubUser = self.answer(user).await?.map_err(|_| Failed::Strange)?;
        Ok(user.id.to_string())
    }

    async fn google_number(&self, token: &str) -> Result<String, Failed> {
        let user = self.client.get(&self.google_user).bearer_auth(token);
        let user: GoogleUser = self.answer(user).await?.map_err(|_| Failed::Strange)?;
        is_number(&user.sub)
            .then_some(user.sub)
            .ok_or(Failed::Strange)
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

    async fn answer<T: DeserializeOwned>(
        &self,
        request: RequestBuilder,
    ) -> Result<Result<T, String>, Failed> {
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
        let said: Error = serde_json::from_slice(&bytes).map_err(|_| Failed::Strange)?;
        if let Some(error) = said.error.or(said.error_code) {
            return Ok(Err(error));
        }
        let good = serde_json::from_slice(&bytes);
        good.map(Ok).map_err(|_| Failed::Strange)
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

impl Site {
    fn code_app(&self) -> &App {
        self.code_app.as_ref().unwrap_or(&self.app)
    }
}

pub fn why(error: &str) -> Failed {
    match error {
        "access_denied" => Failed::SaidNo,
        "bad_verification_code" | "invalid_grant" => Failed::Expired,
        "admin_policy_enforced" | "org_internal" => Failed::NotAllowed,
        "rate_limit_exceeded" => Failed::Busy,
        _ => Failed::Strange,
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
    if !is_google.contains(&claims.iss.as_str())
        || claims.aud != app
        || claims.exp <= now
        || !is_number(&claims.sub)
    {
        return Err(Failed::Strange);
    }
    Ok(claims.sub)
}

fn is_number(text: &str) -> bool {
    (1..=LONGEST_NUMBER).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_plain(text: &str) -> bool {
    (1..=LONGEST_SHOWN).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_graphic())
}
