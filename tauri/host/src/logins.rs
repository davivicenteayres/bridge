use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::client::{Call, Line};
use crate::kept;
use crate::login::Provider;

const FILE: &str = "logins.json";
const LONGEST: usize = 4 * 1024;

#[derive(Deserialize)]
struct Told {
    logins: Vec<Value>,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    server: String,
    logins: Vec<Provider>,
}

#[derive(Serialize)]
struct Tells<'a> {
    logins: &'a [Provider],
}

pub async fn ask(
    line: &impl Line,
    server: &str,
    folder: Option<&Path>,
    says: impl Fn(&[Provider]),
) {
    let known = folder.and_then(|folder| kept(folder, server));
    if let Some(known) = &known {
        says(known);
    }
    let call = Call {
        path: "/v1/logins".to_owned(),
        signed: None,
    };
    let said = line.call(call).await.filter(|it| it.is_good);
    let Some(now) = said.and_then(|it| read(&it.body)) else {
        return;
    };
    if known.as_ref() != Some(&now) {
        if let Some(folder) = folder {
            keep(folder, server, &now);
        }
        says(&now);
    }
}

pub fn line(logins: &[Provider]) -> String {
    serde_json::to_string(&Tells { logins }).unwrap_or_default()
}

fn read(body: &[u8]) -> Option<Vec<Provider>> {
    if body.len() > LONGEST {
        return None;
    }
    let told: Told = serde_json::from_slice(body).ok()?;
    let told: Vec<Provider> = told
        .logins
        .into_iter()
        .filter_map(|it| serde_json::from_value(it).ok())
        .collect();
    let all = [Provider::GitHub, Provider::Google].into_iter();
    let known: Vec<Provider> = all.filter(|it| told.contains(it)).collect();
    (!known.is_empty()).then_some(known)
}

fn kept(folder: &Path, server: &str) -> Option<Vec<Provider>> {
    let kept: Kept = kept::read(folder, FILE)?;
    (kept.server == server && !kept.logins.is_empty()).then_some(kept.logins)
}

fn keep(folder: &Path, server: &str, logins: &[Provider]) {
    let kept = Kept {
        server: server.to_owned(),
        logins: logins.to_vec(),
    };
    if let Ok(bytes) = serde_json::to_vec(&kept) {
        drop(kept::write(folder, FILE, &bytes));
    }
}

#[cfg(test)]
mod tests;
