mod lines;
mod link;
mod others;
mod ours;
mod route;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const FAKE_HOME: &str = "KB_FAKE_CLAUDE_HOME";
const USAGE: &str = "kb-prova --data PASTA (--fake CAMINHO | --real | --elo | --elo-key)

  --data PASTA    pasta absoluta só da prova: tudo o que ela grava fica ali
  --fake CAMINHO  usa o claude de mentira (é o que o CI faz)
  --elo-key       cria a chave de teste, se faltar, e diz a parte pública
  --elo           fala com o Mac pela entrada e saída; quem a chama é a prova do Mac
  --real          usa o Claude Code deste computador; a pasta tem de estar dentro da pessoal";
const MARK: &str = "kb-prova.txt";

pub struct Place {
    pub data: PathBuf,
    pub base: PathBuf,
    pub home: PathBuf,
    pub fake: Option<String>,
}

impl Place {
    pub fn lock(&self) -> PathBuf {
        match self.fake {
            Some(_) => self.data.join("prova.lock"),
            None => std::env::temp_dir().join("kb-prova.lock"),
        }
    }
}

enum Work {
    Fake(String),
    Real,
    Link,
    LinkKey,
}

struct Asked {
    data: PathBuf,
    work: Work,
}

fn asked(arguments: &[String]) -> Result<Asked, String> {
    let mut data = None;
    let mut works = Vec::new();
    let mut left = arguments.iter();
    while let Some(word) = left.next() {
        match word.as_str() {
            "--data" => data = left.next().map(PathBuf::from),
            "--fake" => works.extend(left.next().cloned().map(Work::Fake)),
            "--real" => works.push(Work::Real),
            "--elo" => works.push(Work::Link),
            "--elo-key" => works.push(Work::LinkKey),
            other => return Err(format!("não conheço {other}\n\n{USAGE}")),
        }
    }
    let data = data.ok_or_else(|| format!("falta --data\n\n{USAGE}"))?;
    if !data.is_absolute() {
        return Err("--data tem de ser um caminho absoluto".to_owned());
    }
    match (works.pop(), works.is_empty()) {
        (Some(work), true) => Ok(Asked { data, work }),
        _ => Err(format!("escolha uma só forma de correr\n\n{USAGE}")),
    }
}

fn own_folder(data: &Path) -> Result<(), String> {
    let mark = data.join(MARK);
    if mark.is_file() {
        return Ok(());
    }
    let taken = std::fs::read_dir(data).is_ok_and(|mut inside| inside.next().is_some());
    if taken {
        return Err(format!(
            "{} já tem coisas que não são da prova: escolha uma pasta nova",
            data.display()
        ));
    }
    std::fs::create_dir_all(data)
        .and_then(|()| std::fs::write(mark, "Pasta da kb-prova. Pode apagar.\n"))
        .map_err(|error| format!("não consegui criar {}: {error}", data.display()))
}

fn personal_folder() -> Option<PathBuf> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(name)
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
}

fn place(data: PathBuf, fake: Option<String>) -> Result<Place, String> {
    if fake.is_some() {
        own_folder(&data)?;
        let home = data.join("home");
        std::fs::create_dir_all(&home).map_err(|error| error.to_string())?;
        return Ok(Place {
            base: home.clone(),
            home,
            data,
            fake,
        });
    }
    let home = personal_folder().ok_or("não sei qual é a pasta pessoal")?;
    if data == home || !data.starts_with(&home) {
        return Err("com --real, --data tem de ser uma pasta de dentro da pessoal".to_owned());
    }
    own_folder(&data)?;
    Ok(Place {
        base: data.clone(),
        home,
        data,
        fake,
    })
}

fn again_with_the_fake_home(home: &Path) -> Result<ExitCode, String> {
    let me = std::env::current_exe().map_err(|error| error.to_string())?;
    let ran = std::process::Command::new(me)
        .args(std::env::args_os().skip(1))
        .env(FAKE_HOME, home)
        .status()
        .map_err(|error| error.to_string())?;
    Ok(ran
        .code()
        .and_then(|code| u8::try_from(code).ok())
        .map_or(ExitCode::FAILURE, ExitCode::from))
}

fn run() -> Result<ExitCode, String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Asked { data, work } = asked(&arguments)?;
    let fake = match work {
        Work::Fake(claude) => Some(claude),
        Work::Real => None,
        Work::LinkKey => {
            own_folder(&data)?;
            println!("{}", link::public_key(&data)?);
            return Ok(ExitCode::SUCCESS);
        }
        Work::Link => {
            own_folder(&data)?;
            return wait_for(link::run(&data));
        }
    };
    let place = place(data, fake)?;
    if place.fake.is_some()
        && std::env::var_os(FAKE_HOME).as_deref() != Some(place.home.as_os_str())
    {
        return again_with_the_fake_home(&place.home);
    }
    wait_for(route::run(&place))
}

fn wait_for(work: impl Future<Output = bool>) -> Result<ExitCode, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    let passed = runtime.block_on(work);
    runtime.shutdown_background();
    Ok(if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    run().unwrap_or_else(|why| {
        eprintln!("kb-prova: {why}");
        ExitCode::from(2)
    })
}
