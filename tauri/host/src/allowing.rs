use std::path::Path;

use bridge_core::sessions::PersonStep;
use bridge_core::{Computer, DefaultFolder, Preset, PresetStore, ProjectFolders, SettingsStore};

use crate::launch::Folders;
use crate::terminal::{Screen, decides};
use bridge_core::words::linux::{linux_allow, linux_folders};
use bridge_core::words::opening::accepts_alone;

#[cfg(test)]
mod tests;

pub fn explains() -> [&'static str; 4] {
    [
        accepts_alone::two_questions(),
        accepts_alone::new_folder(),
        linux_allow::bypass(),
        linux_allow::choice(),
    ]
}

pub async fn allow(ours: &Path, screen: &impl Screen) -> bool {
    let presets = PresetStore::new(ours.join("presets.json"));
    let Ok(all) = presets.load() else {
        screen.say(linux_allow::unread());
        return false;
    };
    let (skipping, asking): (Vec<&Preset>, Vec<&Preset>) =
        all.iter().partition(|preset| preset.skip_permissions);
    let skipping = names(skipping.into_iter());
    let is_one_question = asking.is_empty();
    let first = if is_one_question {
        linux_allow::may_they_all(&skipping)
    } else {
        linux_allow::may_they().to_owned()
    };
    let Some(may) = decides(&first, screen).await else {
        screen.say(linux_allow::nothing_changed());
        return false;
    };
    if !may {
        let is_done = keep(
            &presets,
            all,
            |_| false,
            ("allow", linux_allow::later()),
            screen,
        );
        return no_more_answers(ours, screen) && is_done;
    }
    let these_too = if is_one_question || skipping.is_empty() {
        true
    } else {
        screen.say(&linux_allow::act_alone(&skipping));
        let Some(these_too) = decides(linux_allow::these_too(), screen).await else {
            screen.say(linux_allow::nothing_changed());
            return false;
        };
        these_too
    };
    let acts_alone = these_too && !skipping.is_empty();
    let is_kept = |preset: &Preset| these_too || !preset.skip_permissions;
    keep(
        &presets,
        all,
        is_kept,
        ("allow", linux_allow::later()),
        screen,
    ) && answers(ours, acts_alone, screen).await
}

async fn answers(ours: &Path, acts_alone: bool, screen: &impl Screen) -> bool {
    let settings = SettingsStore::new(ours.join("settings.json"));
    if settings.load().is_ok_and(|kept| kept.accepts_alone()) {
        return true;
    }
    for line in explains() {
        screen.say(line);
    }
    let does = decides(accepts_alone::question(), screen).await;
    if let Some(does) = does
        && settings.set_accepts_warnings(does).is_err()
    {
        screen.say(linux_allow::not_kept());
        return false;
    }
    if does != Some(true) {
        let step = if acts_alone {
            PersonStep::AcceptBypass
        } else {
            PersonStep::TrustFolder
        };
        let words = [&["claude"], step.claude_arguments()].concat().join(" ");
        screen.say(&linux_allow::answer_once(&words));
    }
    true
}

fn no_more_answers(ours: &Path, screen: &impl Screen) -> bool {
    let settings = SettingsStore::new(ours.join("settings.json"));
    if settings.load().is_ok_and(|kept| !kept.accepts_alone()) {
        return true;
    }
    let is_done = settings.set_accepts_warnings(false).is_ok();
    screen.say(if is_done {
        linux_allow::no_more()
    } else {
        linux_allow::still_answers()
    });
    is_done
}

pub fn allow_none(ours: &Path, screen: &impl Screen) -> bool {
    let presets = PresetStore::new(ours.join("presets.json"));
    let is_closed = presets.load().map_or_else(
        |_| {
            screen.say(linux_allow::unread());
            false
        },
        |all| {
            keep(
                &presets,
                all,
                |_| false,
                ("allow --off", linux_allow::none()),
                screen,
            )
        },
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
        screen.say(&linux_allow::unwritten(command));
        return false;
    };
    if open.is_empty() {
        screen.say(none);
    } else {
        screen.say(&linux_allow::allowed(&open));
        screen.say(linux_allow::to_stop());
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
            screen.say(&linux_folders::kept(name.trim(), &folder));
            screen.say(linux_folders::found_by_name());
            Ok(())
        }),
        Folders::Forget(name) => forget(&projects, name, screen),
        Folders::Default(folder) => real(folder).and_then(|folder| {
            standard.choose(Some(&folder))?;
            screen.say(&linux_folders::standard(&folder));
            Ok(())
        }),
    };
    if let Err(why) = &done {
        screen.say(why);
        if why == bridge_core::words::settings::settings_folder_not::name_taken() {
            screen.say(linux_folders::like_this());
        }
    }
    done.is_ok()
}

fn real(folder: &str) -> Result<String, String> {
    let real = Path::new(folder).canonicalize();
    let real = real
        .map_err(|_| bridge_core::words::settings::settings_folder_not::not_there().to_owned())?;
    real.into_os_string()
        .into_string()
        .map_err(|_| linux_folders::bad(folder))
}

fn forget(projects: &ProjectFolders, name: &str, screen: &impl Screen) -> Result<(), String> {
    if !projects.load()?.contains_key(name) {
        return Err(linux_folders::unknown(name));
    }
    projects.forget(name)?;
    screen.say(&linux_folders::forgotten(name));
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
        Ok(folder) => screen.say(&linux_folders::standard_is(&folder)),
        Err(why) => screen.say(&why),
    }
    if view.kept.is_empty() {
        screen.say(linux_folders::no_project());
    }
    for one in view.kept {
        let why = one.problem.map(|why| format!(" ({why})"));
        let why = why.unwrap_or_default();
        screen.say(&format!("{}: {}{why}", one.project, one.folder));
    }
    Ok(())
}
