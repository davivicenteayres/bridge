use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::computer::Computer;
use crate::elo::is_hidden;
use crate::sessions::{Kind, Session, folder_problem};

pub const FACTORY_NAME: &str = "Bridge";
pub const KEPT: usize = 20;
pub const WHOLE_HOME: &str =
    "Essa pasta alcança a tua pasta pessoal inteira. Escolha uma pasta de dentro dela.";
pub const WHOLE_DISK: &str = "Essa pasta é o disco inteiro. Escolha uma pasta de dentro dele.";
pub const NOT_THERE: &str = "Essa pasta não existe neste computador.";
pub const UNREADABLE: &str =
    "Não consegui ler qual é a pasta padrão deste computador. Escolha de novo nos Ajustes.";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<String>,
}

pub struct DefaultFolder {
    path: PathBuf,
    computer: Computer,
    home: Option<String>,
    makes: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DefaultFolderView {
    pub folder: Option<String>,
    pub factory: Option<String>,
    pub chosen: bool,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderChosen {
    pub view: DefaultFolderView,
    pub trusted: bool,
}

impl DefaultFolder {
    pub const fn at(path: PathBuf, computer: Computer, home: Option<String>) -> Self {
        Self {
            path,
            computer,
            home,
            makes: true,
        }
    }

    pub const fn for_demo(path: PathBuf, computer: Computer, home: String) -> Self {
        Self {
            path,
            computer,
            home: Some(home),
            makes: false,
        }
    }

    pub fn home(&self) -> Option<&str> {
        self.home.as_deref()
    }

    pub fn factory(&self) -> Result<String, String> {
        let home = self.home.as_deref().ok_or(UNREADABLE)?;
        let slash = match self.computer {
            Computer::Windows => '\\',
            Computer::Mac => '/',
        };
        Ok(format!(
            "{}{slash}{FACTORY_NAME}",
            home.trim_end_matches(['/', '\\'])
        ))
    }

    fn chosen(&self) -> Result<Option<String>, String> {
        let text = match std::fs::read(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(UNREADABLE.to_owned()),
        };
        let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text);
        let saved: Saved =
            serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(text)
                .and_then(|fields| serde_json::from_value(fields.into()))
                .map_err(|_| UNREADABLE.to_owned())?;
        match saved.folder {
            Some(folder) if folder_problem(self.computer, &folder).is_some() => {
                Err(UNREADABLE.to_owned())
            }
            folder => Ok(folder),
        }
    }

    pub fn folder(&self) -> Result<String, String> {
        self.chosen()?.map_or_else(|| self.factory(), Ok)
    }

    pub fn ready(&self) -> Result<String, String> {
        let chosen = self.chosen()?;
        let is_chosen = chosen.is_some();
        let folder = chosen.map_or_else(|| self.factory(), Ok)?;
        if !self.makes || Path::new(&folder).is_dir() {
            return Ok(folder);
        }
        if is_chosen {
            return Err(format!(
                "A pasta padrão, {folder}, não existe mais. Troque nos Ajustes."
            ));
        }
        std::fs::create_dir(&folder)
            .map_err(|_| format!("Não consegui criar a pasta padrão, {folder}."))?;
        Ok(folder)
    }

    pub fn view(&self) -> DefaultFolderView {
        let factory = self.factory().ok();
        match self.chosen() {
            Ok(chosen) => DefaultFolderView {
                chosen: chosen.is_some(),
                folder: chosen.or_else(|| factory.clone()),
                problem: factory.is_none().then(|| UNREADABLE.to_owned()),
                factory,
            },
            Err(problem) => DefaultFolderView {
                folder: None,
                factory,
                chosen: true,
                problem: Some(problem),
            },
        }
    }

    pub fn refusal(&self, folder: &str) -> Option<String> {
        if let Some(problem) = folder_problem(self.computer, folder) {
            return Some(problem);
        }
        if !self.makes {
            return None;
        }
        let Ok(real) = Path::new(folder).canonicalize() else {
            return Some(NOT_THERE.to_owned());
        };
        if !real.is_dir() {
            return Some(NOT_THERE.to_owned());
        }
        if !real
            .components()
            .any(|part| matches!(part, Component::Normal(_)))
        {
            return Some(WHOLE_DISK.to_owned());
        }
        let own = self
            .home
            .as_deref()
            .and_then(|home| Path::new(home).canonicalize().ok());
        own.is_some_and(|own| own.starts_with(&real))
            .then(|| WHOLE_HOME.to_owned())
    }

    pub fn choose(&self, folder: Option<&str>) -> Result<(), String> {
        let folder = folder.map(|typed| typed.trim_matches([' ', '\t']));
        if let Some(problem) = folder.and_then(|folder| self.refusal(folder)) {
            return Err(problem);
        }
        let factory = self.factory().ok();
        let saved = Saved {
            folder: folder
                .filter(|folder| {
                    factory
                        .as_deref()
                        .is_none_or(|own| key(own, self.computer) != key(folder, self.computer))
                })
                .map(str::to_owned),
        };
        write_json(&self.path, &saved).map_err(|error| format!("Não consegui gravar: {error}"))
    }
}

pub(crate) fn write_json(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(value)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension(format!("json.{}.tmp", std::process::id()));
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path).inspect_err(|_| {
        drop(std::fs::remove_file(&temporary));
    })
}

fn key(folder: &str, computer: Computer) -> String {
    let bare = if folder.len() > 1 {
        folder.strip_suffix(['/', '\\']).unwrap_or(folder)
    } else {
        folder
    };
    match computer {
        Computer::Windows => bare.replace('/', "\\").to_lowercase(),
        Computer::Mac => bare.to_owned(),
    }
}

fn distinct(folders: impl IntoIterator<Item = String>, computer: Computer) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    folders
        .into_iter()
        .filter(|folder| folder_problem(computer, folder).is_none() && !is_hidden(folder))
        .filter(|folder| seen.insert(key(folder, computer)))
        .collect()
}

pub struct OpenedFolders {
    path: PathBuf,
    computer: Computer,
}

impl OpenedFolders {
    pub const fn at(path: PathBuf, computer: Computer) -> Self {
        Self { path, computer }
    }

    const fn name(&self) -> &'static str {
        match self.computer {
            Computer::Windows => "windows",
            Computer::Mac => "mac",
        }
    }

    fn all(&self) -> BTreeMap<String, Vec<String>> {
        std::fs::read(&self.path)
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    pub fn load(&self) -> Vec<String> {
        self.all().remove(self.name()).unwrap_or_default()
    }

    pub fn remember(&self, folder: &str) -> bool {
        let mut all = self.all();
        let before = all.remove(self.name()).unwrap_or_default();
        let mut now = distinct(
            std::iter::once(folder.to_owned()).chain(before),
            self.computer,
        );
        now.truncate(KEPT);
        all.insert(self.name().to_owned(), now);
        write_json(&self.path, &all).is_ok()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderChoices {
    pub standard: Option<String>,
    pub used: Vec<String>,
    pub problem: Option<String>,
}

pub fn folder_choices(
    standard: &DefaultFolder,
    opened: &OpenedFolders,
    sessions: &[Session],
) -> FolderChoices {
    let computer = opened.computer;
    let (folder, problem) = match standard.folder() {
        Ok(folder) => (Some(folder), None),
        Err(problem) => (None, Some(problem)),
    };
    let hidden: Vec<String> = [folder.as_deref(), standard.home()]
        .into_iter()
        .flatten()
        .map(|folder| key(folder, computer))
        .collect();
    let mut running: Vec<&Session> = sessions
        .iter()
        .filter(|session| session.kind == Kind::Background)
        .collect();
    running.sort_by(|a, b| b.started_at_ms.total_cmp(&a.started_at_ms));
    let mut used = distinct(
        opened
            .load()
            .into_iter()
            .chain(running.into_iter().map(|session| session.cwd.clone())),
        computer,
    );
    used.retain(|folder| !hidden.contains(&key(folder, computer)));
    used.truncate(KEPT);
    FolderChoices {
        standard: folder,
        used,
        problem,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn the_folder_chosen_in_every_earlier_bridge_still_reads() {
        let now = Saved {
            folder: Some("C:\\Users\\dev\\code".to_owned()),
        };
        frozen::still_reads("default-folder", &now);
    }
}
