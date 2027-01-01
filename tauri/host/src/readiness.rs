use std::path::Path;
use std::time::Duration;

use bridge_core::{ClaudeHost, CommandRunner, PresetStore, SettingsStore};
use serde::{Deserialize, Serialize};
use tokio::time::sleep;

use crate::door::{Knock, NoAnswer, Says, Tells};
use crate::service::{self, System};
use crate::terminal::Screen;
use bridge_core::words::linux::linux_status;

#[cfg(test)]
mod tests;

const ANSWERS_IN: Duration = Duration::from_secs(20);
const TRIES: usize = 25;
const TRIES_EVERY: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Known {
    Yes,
    No,
    NotSeen,
}

impl From<bool> for Known {
    fn from(is_so: bool) -> Self {
        if is_so { Self::Yes } else { Self::No }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ready {
    pub claude: Known,
    pub account: Known,
    pub presets: Known,
    pub answers: Known,
}

impl Ready {
    const NOT_SEEN: Self = Self {
        claude: Known::NotSeen,
        account: Known::NotSeen,
        presets: Known::NotSeen,
        answers: Known::NotSeen,
    };
}

pub async fn look(claude: &ClaudeHost, runner: &dyn CommandRunner, ours: &Path) -> Ready {
    let is_found = claude.is_found();
    let presets = PresetStore::new(ours.join("presets.json")).load();
    let settings = SettingsStore::new(ours.join("settings.json")).load();
    Ready {
        claude: is_found.into(),
        account: if is_found {
            in_its_account(claude, runner).await
        } else {
            Known::NotSeen
        },
        presets: presets.map_or(Known::NotSeen, |all| {
            all.iter().any(|preset| preset.open_from_others).into()
        }),
        answers: settings.map_or(Known::NotSeen, |all| all.accepts_alone().into()),
    }
}

async fn in_its_account(claude: &ClaudeHost, runner: &dyn CommandRunner) -> Known {
    let words = ["auth", "status"].map(str::to_owned);
    let Ok(asked) = claude.request(&words, None, ANSWERS_IN) else {
        return Known::NotSeen;
    };
    let asked = asked.expecting([1]).hiding_its_output();
    let said = runner.run(asked).await;
    match said.exit_code {
        _ if said.timed_out => Known::NotSeen,
        0 => Known::Yes,
        1 => Known::No,
        _ => Known::NotSeen,
    }
}

pub struct Around<'a, S> {
    pub system: &'a S,
    pub services: Option<&'a Path>,
    pub user: u32,
    pub is_joined: bool,
    pub is_halfway: bool,
    pub never_opens: &'a dyn Fn() -> Option<String>,
}

pub async fn status(place: &Path, around: Around<'_, impl System>, screen: &impl Screen) -> bool {
    let asked = asked(place).await;
    let is_open = match asked {
        Ok(_) => Known::Yes,
        Err(NoAnswer::NobodyThere) => Known::No,
        Err(_) => Known::NotSeen,
    };
    let ready = asked.unwrap_or(Ready::NOT_SEEN);
    let stays = around.services.map_or(Known::NotSeen, |services| {
        service::is_on(around.system, services)
    });
    let lingers = service::lingers(around.system, around.user);
    if is_open == Known::No && !around.is_joined {
        screen.say(linux_status::not_joined());
        return false;
    }
    if around.is_halfway {
        screen.say(linux_status::halfway());
        return false;
    }
    if is_open == Known::No
        && let Some(why) = (around.never_opens)()
    {
        screen.say(&why);
        return false;
    }
    screen.say(linux_status::title());
    let lines = [
        (
            is_open,
            linux_status::open(),
            linux_status::not_open(),
            linux_status::if_open(),
        ),
        (
            stays,
            linux_status::starts(),
            linux_status::does_not_start(),
            linux_status::if_starts(),
        ),
        (
            lingers,
            linux_status::lingers(),
            linux_status::does_not_linger(),
            linux_status::if_lingers(),
        ),
        (
            ready.claude,
            linux_status::claude(),
            linux_status::no_claude(),
            linux_status::if_claude(),
        ),
        (
            ready.account,
            linux_status::account(),
            linux_status::no_account(),
            linux_status::if_account(),
        ),
        (
            ready.presets,
            linux_status::presets(),
            linux_status::no_presets(),
            linux_status::if_presets(),
        ),
        (
            ready.answers,
            linux_status::answers(),
            linux_status::no_answers(),
            linux_status::if_answers(),
        ),
    ];
    for (known, yes, no, what) in lines {
        screen.say(&match known {
            Known::Yes => format!("  ✓ {yes}"),
            Known::No => format!("  ✗ {no}"),
            Known::NotSeen => format!("  ? {}", linux_status::not_seen(what)),
        });
    }
    lines.iter().all(|line| line.0 == Known::Yes)
}

async fn asked(place: &Path) -> Result<Ready, NoAnswer> {
    let mut tries = 0;
    let knock = loop {
        match Knock::at(place).await {
            Err(NoAnswer::NobodyThere | NoAnswer::Busy) if tries < TRIES => {
                tries += 1;
                sleep(TRIES_EVERY).await;
            }
            knock => break knock?,
        }
    };
    let (mut hears, mut speaks) = knock.split();
    speaks.say(&Says::Status).await;
    match hears.next().await {
        Some(Tells::Ready(ready)) => Ok(ready),
        _ => Err(NoAnswer::OtherVersion),
    }
}
