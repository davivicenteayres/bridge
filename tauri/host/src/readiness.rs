use std::path::Path;
use std::time::Duration;

use bridge_core::{ClaudeHost, CommandRunner, PresetStore, SettingsStore};
use serde::{Deserialize, Serialize};
use tokio::time::sleep;

use crate::door::{Knock, NoAnswer, Says, Tells};
use crate::service::{self, System};
use crate::terminal::Screen;

#[cfg(test)]
mod tests;

pub const NOT_JOINED: &str =
    "Este computador ainda não está junto de nenhum outro. Rode: bridge-host join";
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

const HALFWAY: &str = "Uma instalação ficou pela metade. Para a terminar, rode outra vez, no programa que baixou: bridge-host install";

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
        screen.say(NOT_JOINED);
        return false;
    }
    if around.is_halfway {
        screen.say(HALFWAY);
        return false;
    }
    if is_open == Known::No
        && let Some(why) = (around.never_opens)()
    {
        screen.say(&why);
        return false;
    }
    screen.say("O que falta para os seus outros computadores abrirem um agente aqui:");
    let lines = [
        (
            is_open,
            "A Bridge está aberta neste computador.",
            "A Bridge não está aberta. Rode: bridge-host install",
            "se a Bridge está aberta",
        ),
        (
            stays,
            "Ela abre sozinha com este computador.",
            "Ela só fica aberta com o terminal. Rode: bridge-host install",
            "se ela abre sozinha",
        ),
        (
            lingers,
            "Ela continua aberta quando você sai, e volta depois de reiniciar.",
            "O sistema fecha-a quando você sai. Rode: sudo loginctl enable-linger \"$USER\"",
            "se ela continua aberta quando você sai",
        ),
        (
            ready.claude,
            "Achei o Claude.",
            "Não achei o Claude. Depois de o instalar, rode: bridge-host find-claude",
            "se o Claude está instalado",
        ),
        (
            ready.account,
            "O Claude está na conta dele.",
            "O Claude ainda não entrou na conta dele. Rode claude uma vez e entre na sua conta.",
            "se o Claude está na conta dele. Rode claude uma vez e veja",
        ),
        (
            ready.presets,
            "Os seus outros computadores podem abrir agentes aqui.",
            "Nenhum preset abre a partir de outro computador. Rode: bridge-host allow",
            "que presets podem abrir a partir de outro computador",
        ),
        (
            ready.answers,
            "A Bridge responde aos avisos do Claude Code por você.",
            "A Bridge não responde aos avisos do Claude Code por você: responda em cada pasta, ou rode bridge-host allow",
            "se a Bridge responde aos avisos do Claude Code por você",
        ),
    ];
    for (known, yes, no, what) in lines {
        screen.say(&match known {
            Known::Yes => format!("  ✓ {yes}"),
            Known::No => format!("  ✗ {no}"),
            Known::NotSeen => format!("  ? Não consegui ver {what}."),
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
