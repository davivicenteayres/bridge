use std::path::Path;

use bridge_core::sessions::PersonStep;
use bridge_core::{Computer, DefaultFolder, Preset, PresetStore, ProjectFolders, SettingsStore};

use crate::launch::Folders;
use crate::terminal::{Screen, decides};

#[cfg(test)]
mod tests;

const MAY_THEY: &str = "Os seus outros computadores podem abrir agentes aqui?";
const THESE_TOO: &str = "Estes também? Eles agem sem pedir confirmação.";
const NOTHING_CHANGED: &str = "Nada mudou. Para decidir depois: bridge-host allow";
const LATER: &str = "Certo. Para mudar depois, rode bridge-host allow.";
const NONE: &str = "Nenhum outro computador abre agentes aqui. Para mudar isso: bridge-host allow";
const UNREAD: &str = "Não consegui ler os presets deste computador, e por isso não mudei nada.";
const UNWRITTEN: &str =
    "Não consegui guardar a escolha toda, e alguns presets podem continuar abertos.";

pub const EXPLAINS: [&str; 4] = [
    "O Claude Code faz duas perguntas antes de abrir certos agentes em segundo plano, e a Bridge pode responder sim por você.",
    "Pasta nova: ele pergunta se você confia nela. Confiar libera, sem perguntar de novo, as permissões e os comandos que a própria pasta traz (em .claude e .mcp.json).",
    "Preset que age sem pedir confirmação: na primeira vez em cada computador, ele mostra o aviso do modo sem confirmação. Aceitar vale para todos os agentes que agem sem pedir confirmação neste computador: eles rodam comandos e mexem em arquivos sem perguntar. O próprio aviso diz que esse modo é pra um ambiente isolado.",
    "Com o sim, a Bridge aceita os dois sozinha, e só na pasta padrão e nas Pastas dos projetos.",
];
const MAY_IT_ANSWER: &str = "A Bridge pode aceitar sozinha os avisos do Claude Code?";
const NO_MORE: &str =
    "A Bridge deixa de responder por você. O que o Claude Code já aceitou continua aceito.";
const STILL_ANSWERS: &str = "Não consegui tirar o sim aos avisos do Claude Code: a Bridge ainda responde por você. Corra outra vez: bridge-host allow --off";
const NOT_KEPT: &str =
    "Não consegui guardar a resposta sobre os avisos. Corra outra vez: bridge-host allow";

pub async fn allow(ours: &Path, screen: &impl Screen) -> bool {
    let presets = PresetStore::new(ours.join("presets.json"));
    let Ok(all) = presets.load() else {
        screen.say(UNREAD);
        return false;
    };
    let (skipping, asking): (Vec<&Preset>, Vec<&Preset>) =
        all.iter().partition(|preset| preset.skip_permissions);
    let skipping = names(skipping.into_iter());
    let is_one_question = asking.is_empty();
    let first = if is_one_question {
        format!("{MAY_THEY} Eles agem sem pedir confirmação: {skipping}.")
    } else {
        MAY_THEY.to_owned()
    };
    let Some(may) = decides(&first, screen).await else {
        screen.say(NOTHING_CHANGED);
        return false;
    };
    if !may {
        let is_done = keep(&presets, all, |_| false, ("allow", LATER), screen);
        return no_more_answers(ours, screen) && is_done;
    }
    let these_too = if is_one_question || skipping.is_empty() {
        true
    } else {
        screen.say(&format!("Agem sem pedir confirmação: {skipping}."));
        let Some(these_too) = decides(THESE_TOO, screen).await else {
            screen.say(NOTHING_CHANGED);
            return false;
        };
        these_too
    };
    let acts_alone = these_too && !skipping.is_empty();
    let is_kept = |preset: &Preset| these_too || !preset.skip_permissions;
    keep(&presets, all, is_kept, ("allow", LATER), screen)
        && answers(ours, acts_alone, screen).await
}

async fn answers(ours: &Path, acts_alone: bool, screen: &impl Screen) -> bool {
    let settings = SettingsStore::new(ours.join("settings.json"));
    if settings.load().is_ok_and(|kept| kept.accepts_alone()) {
        return true;
    }
    for line in EXPLAINS {
        screen.say(line);
    }
    let does = decides(MAY_IT_ANSWER, screen).await;
    if let Some(does) = does
        && settings.set_accepts_warnings(does).is_err()
    {
        screen.say(NOT_KEPT);
        return false;
    }
    if does != Some(true) {
        let step = if acts_alone {
            PersonStep::AcceptBypass
        } else {
            PersonStep::TrustFolder
        };
        let words = [&["claude"], step.claude_arguments()].concat().join(" ");
        screen.say(&format!(
            "Então, antes de abrir um agente numa pasta, rode isto nela uma vez e responda: {words}"
        ));
    }
    true
}

fn no_more_answers(ours: &Path, screen: &impl Screen) -> bool {
    let settings = SettingsStore::new(ours.join("settings.json"));
    if settings.load().is_ok_and(|kept| !kept.accepts_alone()) {
        return true;
    }
    let is_done = settings.set_accepts_warnings(false).is_ok();
    screen.say(if is_done { NO_MORE } else { STILL_ANSWERS });
    is_done
}

pub fn allow_none(ours: &Path, screen: &impl Screen) -> bool {
    let presets = PresetStore::new(ours.join("presets.json"));
    let is_closed = presets.load().map_or_else(
        |_| {
            screen.say(UNREAD);
            false
        },
        |all| keep(&presets, all, |_| false, ("allow --off", NONE), screen),
    );
    no_more_answers(ours, screen) && is_closed
}

fn keep(
    presets: &PresetStore,
    all: Vec<Preset>,
    may_open: impl Fn(&Preset) -> bool,
    (command, none): (&str, &str),
    screen: &impl Screen,
) -> bool {
    let Some(open) = write(presets, all, may_open) else {
        screen.say(&format!(
            "{UNWRITTEN} Corra outra vez: bridge-host {command}"
        ));
        return false;
    };
    if open.is_empty() {
        screen.say(none);
    } else {
        screen.say(&format!(
            "Os seus outros computadores já podem abrir agentes aqui, com: {open}."
        ));
        screen.say("Para tirar: bridge-host allow --off");
    }
    true
}

fn write(
    presets: &PresetStore,
    mut all: Vec<Preset>,
    may_open: impl Fn(&Preset) -> bool,
) -> Option<String> {
    for preset in &mut all {
        let may = may_open(preset);
        if preset.open_from_others != may {
            preset.open_from_others = may;
            presets.save(preset).ok()?;
        }
    }
    Some(names(all.iter().filter(|preset| preset.open_from_others)))
}

fn names<'a>(presets: impl Iterator<Item = &'a Preset>) -> String {
    let names: Vec<&str> = presets.map(|preset| preset.name.as_str()).collect();
    names.join(", ")
}

pub fn folders(wish: Folders<'_>, ours: &Path, home: Option<String>, screen: &impl Screen) -> bool {
    let projects = ProjectFolders::at(ours.join("project-folders.json"));
    let file = ours.join("default-folder.json");
    let standard = DefaultFolder::at(file, Computer::current(), home);
    let done = match wish {
        Folders::List => list(&projects, &standard, screen),
        Folders::Add { folder, name } => real(folder).and_then(|folder| {
            let own = Path::new(&folder).file_name();
            let own = own.map(|own| own.to_string_lossy().into_owned());
            let name = name.map_or_else(|| own.unwrap_or_default(), str::to_owned);
            projects.keep(None, &name, &folder, &standard)?;
            screen.say(&format!("{} fica em {folder}.", name.trim()));
            screen.say("É por este nome que os outros computadores acham o projeto.");
            Ok(())
        }),
        Folders::Forget(name) => forget(&projects, name, screen),
        Folders::Default(folder) => real(folder).and_then(|folder| {
            standard.choose(Some(&folder))?;
            screen.say(&format!(
                "Sem projeto escolhido, um agente abre em {folder}."
            ));
            Ok(())
        }),
    };
    if let Err(why) = &done {
        screen.say(why);
        if why == bridge_core::NAME_TAKEN {
            screen.say("Assim: bridge-host folder add CAMINHO NOME");
        }
    }
    done.is_ok()
}

fn real(folder: &str) -> Result<String, String> {
    let real = Path::new(folder).canonicalize();
    let real = real.map_err(|_| bridge_core::NOT_THERE.to_owned())?;
    real.into_os_string()
        .into_string()
        .map_err(|_| format!("Pasta inválida: {folder}"))
}

fn forget(projects: &ProjectFolders, name: &str, screen: &impl Screen) -> Result<(), String> {
    if !projects.load()?.contains_key(name) {
        return Err(format!("Não há um projeto chamado {name} na lista."));
    }
    projects.forget(name)?;
    screen.say(&format!(
        "{name} saiu da lista. A pasta e os arquivos continuam no computador."
    ));
    Ok(())
}

fn list(
    projects: &ProjectFolders,
    standard: &DefaultFolder,
    screen: &impl Screen,
) -> Result<(), String> {
    let view = projects.view(standard);
    if let Some(problem) = view.problem {
        return Err(problem);
    }
    match standard.folder() {
        Ok(folder) => screen.say(&format!("Pasta padrão: {folder}")),
        Err(why) => screen.say(&why),
    }
    if view.kept.is_empty() {
        screen.say("Nenhum projeto. Para juntar um: bridge-host folder add CAMINHO");
    }
    for one in view.kept {
        let why = one.problem.map(|why| format!(" ({why})"));
        let why = why.unwrap_or_default();
        screen.say(&format!("{}: {}{why}", one.project, one.folder));
    }
    Ok(())
}
