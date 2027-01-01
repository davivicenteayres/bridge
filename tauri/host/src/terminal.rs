use std::future::pending;
use std::io::{BufRead, Write, stdin, stdout};
use std::path::Path;
use std::time::Duration;

use tokio::sync::{Mutex, mpsc};
use tokio::time::sleep;

use crate::account::{Done, Why};
use crate::claude_path::Search;
use crate::client::System;
use crate::door::{Knock, NoAnswer, Says, Speaks, Tells};
use crate::login::Provider;

#[cfg(test)]
pub(crate) mod tests;

const TRIES: usize = 20;
const TRIES_EVERY: Duration = Duration::from_millis(100);
const DIGITS: usize = 6;
const ASKS_AGAIN: usize = 5;
const ANYWAY: &str = "Recomeçar mesmo assim?";
const NOBODY_TO_ASK: &str =
    "Nada mudou. Para recomeçar sem perguntas: bridge-host start-over --anyway";
const KEEPS_CHANGING: &str =
    "Nada mudou: os agentes continuam mudando de computador. Tente daqui a pouco.";

pub trait Screen {
    fn say(&self, line: &str);
    fn ask(&self, line: &str) -> impl Future<Output = Option<String>>;
}

pub struct Terminal(Mutex<mpsc::Receiver<String>>);

impl Terminal {
    pub fn open() -> Self {
        let (says, typed) = mpsc::channel(1);
        std::thread::spawn(move || {
            for line in stdin().lock().lines() {
                let Ok(line) = line else { return };
                if says.blocking_send(line).is_err() {
                    return;
                }
            }
        });
        Self(Mutex::new(typed))
    }
}

impl Screen for Terminal {
    fn say(&self, line: &str) {
        drop(writeln!(stdout(), "{line}"));
    }

    async fn ask(&self, line: &str) -> Option<String> {
        drop(write!(stdout(), "{line} ").and_then(|()| stdout().flush()));
        self.0.lock().await.recv().await
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Entered,
    Joined,
    StartedOver,
    Not,
}

pub async fn login(
    place: &Path,
    with: Option<Provider>,
    known: impl AsyncFn() -> Vec<Provider>,
    screen: &impl Screen,
) -> Ended {
    let with = match with {
        Some(with) => with,
        None => match provider(&known().await, screen).await {
            Some(with) => with,
            None => return Ended::Not,
        },
    };
    match one(place, Says::Login { with }, screen).await {
        Some(Done::Entered { name }) => {
            screen.say(&match name {
                Some(name) => format!("Este computador entrou na conta de {name}."),
                None => "Este computador entrou na conta.".to_owned(),
            });
            Ended::Entered
        }
        done => not(done, screen),
    }
}

pub async fn join(
    place: &Path,
    known: impl AsyncFn() -> Vec<Provider>,
    screen: &impl Screen,
) -> Ended {
    let mut has_entered = false;
    loop {
        match one(place, Says::Join, screen).await {
            Some(Done::Joined { .. }) => {
                screen.say("Os dois computadores estão juntos.");
                return Ended::Joined;
            }
            Some(Done::NotDone(Why::NotInAnAccount)) if !has_entered => {
                has_entered = true;
                screen.say("Primeiro, este computador entra na sua conta.");
                if login(place, None, &known, screen).await != Ended::Entered {
                    return Ended::Not;
                }
            }
            done => return not(done, screen),
        }
    }
}

pub async fn agrees_to_start_over(screen: &impl Screen) -> bool {
    screen
        .say("As pontes deste computador caem, e ele sai da conta. Os agentes abertos continuam.");
    let typed = screen.ask("Para recomeçar, escreva sim:").await;
    let agrees = typed.is_some_and(|typed| typed.trim().to_lowercase() == "sim");
    if !agrees {
        screen.say("Nada mudou.");
    }
    agrees
}

pub async fn agrees_to_erase(screen: &impl Screen) -> bool {
    screen.say(
        "Sai deste computador: as pontes, as chaves, a conta, os ajustes e o serviço da Bridge.",
    );
    screen.say("Fica: os agentes, as conversas, o código e este programa.");
    let typed = screen.ask("Para apagar, escreva sim:").await;
    let agrees = typed.is_some_and(|typed| typed.trim().to_lowercase() == "sim");
    if !agrees {
        screen.say("Nada mudou.");
    }
    agrees
}

async fn asks_to_start_over(
    place: &Path,
    anyway: bool,
    screen: &impl Screen,
) -> Result<bool, Ended> {
    let mut first = Says::StartOver;
    for _ in 0..ASKS_AGAIN {
        let knock = match knock(place).await {
            Ok(knock) => knock,
            Err(why) => {
                screen.say(why_not(why));
                return Err(Ended::Not);
            }
        };
        let (mut hears, mut speaks) = knock.split();
        speaks.say(&first).await;
        let asks = match hears.next().await {
            Some(Tells::StartedOver { has_left }) => return Ok(has_left),
            Some(Tells::Ended(done)) => return Err(not(Some(done), screen)),
            Some(Tells::AsksFirst(asks)) => asks,
            _ => {
                screen.say(
                    "O bridge-host fechou a meio e não sei se recomeçou. Corra outra vez: bridge-host start-over",
                );
                return Err(Ended::Not);
            }
        };
        asks.lines.iter().for_each(|it| screen.say(it));
        if !anyway {
            let says = decides(ANYWAY, screen).await;
            if says != Some(true) {
                screen.say(if says.is_none() {
                    NOBODY_TO_ASK
                } else {
                    "Nada mudou."
                });
                return Err(Ended::Not);
            }
        }
        first = Says::StartOverAnyway { seen: asks.seen };
    }
    screen.say(KEEPS_CHANGING);
    Err(Ended::Not)
}

pub async fn start_over(place: &Path, anyway: bool, screen: &impl Screen) -> Ended {
    let has_left = match asks_to_start_over(place, anyway, screen).await {
        Ok(has_left) => has_left,
        Err(ended) => return ended,
    };
    screen.say("Este computador recomeçou, e as pontes dele caíram.");
    if !has_left {
        screen.say("O servidor não respondeu, por isso o antigo ainda aparece na conta.");
    }
    screen.say(
        "Nos seus outros computadores ele ainda aparece, sem ligação. Escolha Esquecer nele, em cada um, antes de juntar de novo.",
    );
    screen.say("Para juntar este de novo: bridge-host join");
    Ended::StartedOver
}

pub fn say_search(search: &Search, joins: bool, screen: &impl Screen) {
    match search {
        Search::Found(_) if joins => {}
        Search::Found(place) => screen.say(&format!("Achei o Claude em {}.", place.display())),
        Search::OthersMayChange(place) => screen.say(&format!(
            "Achei o Claude em {}, mas outros usuários deste computador podem alterá-lo, e por isso não o uso.",
            place.display()
        )),
        Search::Nowhere if joins => screen.say(
            "Não achei o Claude neste computador. A ponte fica feita, mas os agentes só aparecem com ele. Depois de o instalar, corra bridge-host find-claude.",
        ),
        Search::Nowhere => screen.say(
            "Não achei o Claude neste computador. Depois de o instalar, corra outra vez: bridge-host find-claude",
        ),
    }
}

const ONLY_GITHUB: &str = "Entrar com o GitHub, a única entrada que o servidor tem. Se nos outros computadores você entrou com o Google, esta é outra conta.";
const UNTOLD: &str = "Não consegui saber que entradas o servidor tem. Vou pelo GitHub; para entrar com o Google: bridge-host login google";

async fn provider(known: &[Provider], screen: &impl Screen) -> Option<Provider> {
    if !known.contains(&Provider::Google) {
        screen.say(if known.is_empty() {
            UNTOLD
        } else {
            ONLY_GITHUB
        });
        return Some(Provider::GitHub);
    }
    loop {
        let typed = screen.ask("Entrar com: 1 GitHub, 2 Google.").await?;
        match typed.trim().to_lowercase().as_str() {
            "1" | "github" => return Some(Provider::GitHub),
            "2" | "google" => return Some(Provider::Google),
            _ => screen.say("Digite 1 ou 2."),
        }
    }
}

pub async fn yes(question: &str, screen: &impl Screen) -> bool {
    decides(question, screen).await == Some(true)
}

pub async fn decides(question: &str, screen: &impl Screen) -> Option<bool> {
    loop {
        let typed = screen.ask(&format!("{question} (s/n)")).await?;
        match typed.trim().to_lowercase().as_str() {
            "s" | "sim" => return Some(true),
            "n" | "não" | "nao" => return Some(false),
            _ => {}
        }
    }
}

pub async fn knock(place: &Path) -> Result<Knock, NoAnswer> {
    let mut why = NoAnswer::NobodyThere;
    for _ in 0..TRIES {
        match Knock::at(place).await {
            Ok(knock) => return Ok(knock),
            Err(NoAnswer::Busy) => why = NoAnswer::Busy,
            Err(why) => return Err(why),
        }
        sleep(TRIES_EVERY).await;
    }
    Err(why)
}

pub const fn why_not(why: NoAnswer) -> &'static str {
    match why {
        NoAnswer::NobodyThere => "O bridge-host fechou. Tente outra vez.",
        NoAnswer::NotUs => {
            "Quem responde aqui não é o seu usuário. Nada foi feito, e nada foi digitado para ele."
        }
        NoAnswer::Busy => "Já há outro terminal juntando ou entrando neste computador.",
        NoAnswer::OtherVersion => {
            "O serviço aberto é de outra versão. Abra-o outra vez: systemctl --user restart bridge-host"
        }
    }
}

async fn one(place: &Path, first: Says, screen: &impl Screen) -> Option<Done> {
    let knock = match knock(place).await {
        Ok(knock) => knock,
        Err(why) => {
            screen.say(why_not(why));
            return None;
        }
    };
    screen.say("Falando com o servidor…");
    let (mut hears, mut speaks) = knock.split();
    let (tells, mut told) = mpsc::unbounded_channel();
    let listens = async move {
        while let Some(what) = hears.next().await {
            drop(tells.send(what));
        }
        drop(tells);
        pending::<()>().await;
    };
    let talks = async {
        speaks.say(&first).await;
        let done = talk(&mut told, &mut speaks, screen).await;
        if done.is_none() {
            screen.say(why_not(NoAnswer::NobodyThere));
        }
        done
    };
    tokio::select! {
        () = listens => None,
        done = talks => done,
    }
}

async fn talk(
    told: &mut mpsc::UnboundedReceiver<Tells>,
    speaks: &mut Speaks,
    screen: &impl Screen,
) -> Option<Done> {
    let mut asks = false;
    loop {
        let what = tokio::select! {
            what = told.recv() => what?,
            number = number(screen), if asks => {
                asks = false;
                match number {
                    Some(number) => speaks.say(&Says::Number(number)).await,
                    None => speaks.say(&Says::GivesUp).await,
                };
                continue;
            }
        };
        match what {
            Tells::Code(code) => {
                let minutes = code.life / 60;
                screen.say(&format!(
                    "Abra {} em qualquer aparelho e digite este código: {}",
                    code.page, code.code
                ));
                screen.say(&format!(
                    "Vale {minutes} minutos. Nunca digite um código que outra pessoa mandou."
                ));
            }
            Tells::WaitsForOther => {
                screen.say("À espera do outro computador, até 5 minutos.");
                screen.say("Nele, abra a Bridge, na aba Ponte, e escolha \"Juntar computador\".");
            }
            Tells::Met { number, with, .. } => {
                let system = match with.says_it_is {
                    System::Mac => "um Mac",
                    System::Windows => "um Windows",
                    System::Linux => "um Linux",
                    System::Unknown => "um computador",
                };
                screen.say(&format!("Encontrei {system} da sua conta."));
                screen.say(&format!("Digite no outro computador este número: {number}"));
                screen.say("Digite aqui só um número que você está vendo num computador seu.");
                asks = true;
            }
            Tells::WaitsForTheirYes => screen.say("À espera do sim no outro computador."),
            Tells::WaitsForAVouch => screen.say(
                "Este Servidor já tem outro computador ligado. Agora abra a Bridge nesse e digite lá o número que o computador novo mostra.",
            ),
            Tells::Ended(done) => return Some(done),
            Tells::Open { .. } | Tells::Busy | Tells::StartedOver { .. } | Tells::AsksFirst(_) | Tells::Ready(_) | Tells::Closed | Tells::Moving => {}
        }
    }
}

async fn number(screen: &impl Screen) -> Option<String> {
    loop {
        let typed = screen.ask("O número que o outro mostra:").await?;
        let digits: String = typed.chars().filter(|it| !it.is_whitespace()).collect();
        if digits.len() == DIGITS && digits.bytes().all(|it| it.is_ascii_digit()) {
            return Some(digits);
        }
        screen.say("São 6 algarismos.");
    }
}

fn not(done: Option<Done>, screen: &impl Screen) -> Ended {
    match done {
        Some(Done::NotDone(why)) => screen.say(said(why)),
        Some(Done::GivenUp) => screen.say("Desistiu. Nada mudou."),
        Some(_) => screen.say(
            "A ligação caiu a meio e não sei se ficou feito. Veja na Bridge do outro computador.",
        ),
        None => {}
    }
    Ended::Not
}

const fn said(why: Why) -> &'static str {
    match why {
        Why::NoServer => "Esta versão do bridge-host ainda não tem login.",
        Why::NoAnswer => "O servidor da Bridge não respondeu. Veja a internet e tente outra vez.",
        Why::ProviderBusy | Why::ProviderNoAnswer => {
            "O GitHub ou o Google não respondeu. Tente daqui a pouco."
        }
        Why::ProviderClosed => {
            "Esta entrada ainda não está disponível. Use a outra: bridge-host login"
        }
        Why::Expired => "O tempo acabou. Nada mudou; comece de novo.",
        Why::SaidNo => "O login foi recusado na página. Nada mudou.",
        Why::Busy => "Há outro pedido a andar. Tente daqui a pouco.",
        Why::InAnotherAccount | Why::AnotherAccount => {
            "Este computador já está noutra conta. Para trocar, corra bridge-host start-over e junte de novo."
        }
        Why::NotOpenYet => "A Bridge ainda não está aberta a novas contas.",
        Why::NotInAnAccount => "Este computador ainda não está na conta: bridge-host login",
        Why::TwoOthers => "Há mais de um computador à espera. Deixe só o que quer juntar.",
        Why::OnlyReceives => {
            "Os dois computadores só recebem. Junte este com um Mac ou um Windows com a Bridge."
        }
        Why::WrongNumber => {
            "Os números não são iguais. Nada foi ligado. Se foi engano, comece de novo nos dois."
        }
        Why::WrongNumberThere => {
            "O número digitado no outro computador não confere. Nada foi ligado. Comece de novo nos dois."
        }
        Why::NotVouched => "Disseram que não no computador que já estava ligado. Nada foi ligado.",
        Why::OtherStopped => "O outro computador parou. Nada foi ligado.",
        Why::NotAccepted => "O outro computador não aceitou. Nada foi ligado.",
        Why::Incomplete => {
            "Este aceitou, mas não sei se o outro terminou. Veja nele e, se for preciso, junte os dois de novo."
        }
        Why::ForgottenHere | Why::Forgotten => {
            "Este computador foi esquecido na sua conta. Para voltar, corra bridge-host start-over e junte de novo."
        }
        Why::Moving => "Há um agente mudando de computador. Espere ele chegar e tente de novo.",
        Why::TooManyMachines | Why::TooManyToday | Why::TooManyTries => {
            "Foram tentativas ou computadores demais. Tente mais tarde."
        }
        _ => "Não deu certo, e nada mudou. Tente outra vez.",
    }
}
