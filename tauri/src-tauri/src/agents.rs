use std::path::Path;
use std::sync::Arc;

use bridge_core::agents::{self, AgentsView, ShellStatus};
use bridge_core::demo;
use bridge_core::log::{BridgeLog, LoggingRunner};
use bridge_core::session_end::{self, Confirmation, EndNotice};
use bridge_core::sessions::{
    self, CopyStop, Left, MessageAnswer, MessageOutcome, OpenAsk, OpenOutcome, OpenRequest,
    PtyAccepter, Session, Sessions, Woken,
};
use bridge_core::terminal::{
    self, NewConsole, NoTerminal, OpenTerminals, TerminalAsk, TerminalLauncher,
};
use bridge_core::terminal_window::{self, Desktop, WindowAsk};
use bridge_core::words::opening::{session_errors, session_errors_on_windows};
use bridge_core::{ClaudeHost, ClaudeModels, CommandRunner, Computer, ProcessRunner};
use bridge_core::{
    DefaultFolder, DefaultFolderView, FolderChoices, FolderChosen, OpenedFolders, OpenedPresets,
    ProjectFolders, ProjectFoldersView, needs_a_message,
};
use tauri::State;

use crate::game_mode::WindowsGameMode;
use crate::presets::Presets;
use crate::settings::SettingsFile;

pub struct Agents {
    sessions: Sessions,
    demo: bool,
    launcher: Arc<dyn TerminalLauncher>,
    desktop: Arc<dyn Desktop>,
    terminals: OpenTerminals,
    mcp_config: Option<String>,
}

#[cfg(windows)]
fn system_desktop() -> Arc<dyn Desktop> {
    Arc::new(terminal_window::SystemDesktop::default())
}

#[cfg(not(windows))]
fn system_desktop() -> Arc<dyn Desktop> {
    Arc::new(terminal_window::NoDesktop)
}

fn mcp_config_in(home: Option<&str>) -> Option<String> {
    let file = Path::new(home?).join(".claude").join("ccd-mcp.json");
    file.is_file().then(|| file.to_string_lossy().into_owned())
}

impl Agents {
    pub fn logging_to(log: Arc<BridgeLog>) -> Self {
        let host = ClaudeHost::detect();
        let runner: Arc<dyn CommandRunner> = Arc::new(LoggingRunner::new(ProcessRunner, log));
        let mcp_config = mcp_config_in(host.home.as_deref());
        Self {
            sessions: Sessions::new(host.clone(), runner)
                .with_accepter(Arc::new(PtyAccepter::new(host))),
            demo: false,
            launcher: Arc::new(NewConsole),
            desktop: system_desktop(),
            terminals: OpenTerminals::default(),
            mcp_config,
        }
    }
}

impl Agents {
    pub fn demo(runner: Arc<dyn CommandRunner>) -> Self {
        Self {
            sessions: demo::demo_sessions(Computer::current(), runner),
            demo: true,
            launcher: Arc::new(NoTerminal),
            desktop: Arc::new(demo::DemoDesktop),
            terminals: OpenTerminals::default(),
            mcp_config: None,
        }
    }

    pub const fn sessions(&self) -> &Sessions {
        &self.sessions
    }

    async fn session(&self, game: &WindowsGameMode, short_id: &str) -> Result<Session, String> {
        if !agents::is_attach_id(short_id) {
            return Err(session_errors::invalid_agent(short_id));
        }
        let listed = self.sessions.list().await;
        if let Some(problem) = listed.problem {
            return Err(problem);
        }
        let session = session_end::find(&listed, short_id)
            .filter(|session| session_end::can_end(session))
            .cloned()
            .ok_or_else(|| session_errors_on_windows::not_in_list(short_id))?;
        refuse_parked(game, session.session_id.as_deref())?;
        Ok(session)
    }
}

impl Agents {
    pub async fn label_of(&self, session: &str) -> Option<String> {
        let view = agents::view(&self.sessions.list().await);
        view.background
            .iter()
            .chain(&view.in_terminal)
            .find(|line| line.session_id.as_deref() == Some(session))
            .map(|line| line.label.clone())
    }
}

fn refuse_parked(game: &WindowsGameMode, session_id: Option<&str>) -> Result<(), String> {
    agents::refuse_parked(&game.parked(), session_id).map_err(str::to_owned)
}

#[tauri::command]
pub fn shell_status(agents: State<'_, Agents>) -> ShellStatus {
    ShellStatus { demo: agents.demo }
}

#[tauri::command]
pub async fn list_agents(
    agents: State<'_, Agents>,
    game: State<'_, WindowsGameMode>,
    presets: State<'_, Presets>,
    opened: State<'_, OpenedPresets>,
) -> Result<AgentsView, String> {
    let mut view = agents::listed(&agents.sessions).await;
    let preset_of = opened.presets();
    agents::wear_preset_roles(&mut view, |session| presets.role(&preset_of(session)?));
    agents::mark_parked(&mut view, &game.parked());
    Ok(view)
}

#[tauri::command]
pub async fn open_in_terminal(
    agents: State<'_, Agents>,
    game: State<'_, WindowsGameMode>,
    short_id: String,
) -> Result<String, String> {
    let list = agents.sessions.list().await;
    let parked = game.parked();
    terminal::open_attach(
        &TerminalAsk {
            computer: agents.sessions.computer(),
            claude: agents.sessions.claude_program(),
            list: &list,
            parked: &parked,
            short_id: &short_id,
        },
        agents.launcher.as_ref(),
        agents.desktop.as_ref(),
        &agents.terminals,
    )
}

#[tauri::command]
pub async fn go_to_terminal(
    agents: State<'_, Agents>,
    session_id: String,
) -> Result<String, String> {
    let list = agents.sessions.list().await;
    terminal_window::go_to_terminal(
        &WindowAsk {
            computer: agents.sessions.computer(),
            list: &list,
            session_id: &session_id,
        },
        agents.desktop.as_ref(),
    )
}

#[tauri::command]
pub async fn end_confirmation(
    agents: State<'_, Agents>,
    game: State<'_, WindowsGameMode>,
    short_id: String,
) -> Result<Confirmation, String> {
    let session = agents.session(&game, &short_id).await?;
    Ok(session_end::confirmation(
        &session,
        agents.sessions.computer(),
    ))
}

#[tauri::command]
pub async fn end_agent(
    agents: State<'_, Agents>,
    game: State<'_, WindowsGameMode>,
    short_id: String,
) -> Result<EndNotice, String> {
    let session = agents.session(&game, &short_id).await?;
    let outcome = session_end::end(&agents.sessions, &session).await;
    Ok(session_end::report(
        &outcome,
        &session,
        agents.sessions.computer(),
    ))
}

#[tauri::command]
pub async fn send_message(
    agents: State<'_, Agents>,
    game: State<'_, WindowsGameMode>,
    session_id: String,
    text: String,
) -> Result<MessageAnswer, String> {
    Ok(match refuse_parked(&game, Some(&session_id)) {
        Err(why) => MessageOutcome::NotDelivered(why),
        Ok(()) => agents.sessions.send(&text, &session_id).await,
    }
    .answer())
}

#[tauri::command]
pub async fn resume_agent(
    agents: State<'_, Agents>,
    game: State<'_, WindowsGameMode>,
    session_id: String,
) -> Result<Option<String>, String> {
    refuse_parked(&game, Some(&session_id))?;
    let by_hand = agents.sessions.wake_by_hand(&session_id).await;
    let left = by_hand.as_ref().map_or(Left::Going, |by_hand| by_hand.left);
    match by_hand.map(|by_hand| by_hand.woken) {
        Ok(Woken::AlreadyRunning(Some(CopyStop {
            short_id,
            problem: Some(error),
        }))) => Err(session_errors_on_windows::copy_not_stopped(
            &short_id,
            &error.to_string(),
        )),
        Ok(Woken::Back(copy)) if copy.is_copy() => {
            let agent = agents.label_of(&session_id).await.unwrap_or(session_id);
            Ok(Some(session_errors::copy_opened(&agent, &copy.short_id)))
        }
        Ok(Woken::Back(_)) if matches!(left, Left::Asking | Left::Unsure) => {
            let agent = agents.label_of(&session_id).await.unwrap_or(session_id);
            Ok(needs_a_message(left, &agent))
        }
        Ok(_) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

pub struct Folders {
    pub standard: DefaultFolder,
    pub opened: OpenedFolders,
    pub projects: ProjectFolders,
}

#[tauri::command]
pub async fn open_session(
    agents: State<'_, Agents>,
    presets: State<'_, Presets>,
    settings: State<'_, SettingsFile>,
    models: State<'_, ClaudeModels>,
    opened: State<'_, OpenedPresets>,
    folders: State<'_, Folders>,
    ask: OpenRequest,
) -> Result<OpenOutcome, String> {
    let preset = presets.find(&ask.preset_id)?;
    let folder = if ask.standard {
        match folders.standard.ready() {
            Ok(folder) => folder,
            Err(why) => return Ok(OpenOutcome::refused(why)),
        }
    } else {
        ask.folder.trim().to_owned()
    };
    let mut accepts = settings.accepted_steps();
    accepts.extend(ask.accepting);
    let outcome = sessions::open(
        &agents.sessions,
        OpenAsk {
            preset: &preset,
            models: &models.list(),
            mcp_config: agents.mcp_config.as_deref(),
            folder: &folder,
            name: &ask.name,
            message: &ask.message,
            accepts,
        },
    )
    .await;
    if let OpenOutcome::Started { short_id, .. } = &outcome {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        opened.remember(short_id, &preset.id, now.as_secs_f64());
        if !ask.standard {
            folders.opened.remember(&folder);
        }
    }
    Ok(outcome)
}

#[tauri::command]
pub async fn new_session_name(
    agents: State<'_, Agents>,
    presets: State<'_, Presets>,
    preset_id: String,
) -> Result<String, String> {
    let preset = presets.find(&preset_id)?;
    Ok(sessions::suggested_name(&agents.sessions, &preset.shortcut).await)
}

#[tauri::command]
pub async fn folder_choices(
    agents: State<'_, Agents>,
    folders: State<'_, Folders>,
) -> Result<FolderChoices, String> {
    let listed = agents.sessions.list().await;
    Ok(bridge_core::folder_choices(
        &folders.standard,
        &folders.opened,
        &listed.sessions,
    ))
}

#[tauri::command]
pub fn default_folder(folders: State<'_, Folders>) -> DefaultFolderView {
    folders.standard.view()
}

#[tauri::command]
pub async fn choose_default_folder(
    agents: State<'_, Agents>,
    folders: State<'_, Folders>,
    folder: Option<String>,
) -> Result<FolderChosen, String> {
    folders.standard.choose(folder.as_deref())?;
    let view = folders.standard.view();
    let trusted = match &view.folder {
        Some(folder) if view.chosen && !agents.demo => agents.sessions.trust(folder).await,
        _ => true,
    };
    Ok(FolderChosen { view, trusted })
}

#[tauri::command]
pub async fn project_folders(folders: State<'_, Folders>) -> Result<ProjectFoldersView, String> {
    Ok(folders.projects.view(&folders.standard))
}

#[tauri::command]
pub async fn keep_project_folder(
    folders: State<'_, Folders>,
    before: Option<String>,
    project: String,
    folder: String,
) -> Result<ProjectFoldersView, String> {
    let standard = &folders.standard;
    folders
        .projects
        .keep(before.as_deref(), &project, &folder, standard)?;
    Ok(folders.projects.view(standard))
}

#[tauri::command]
pub async fn forget_project_folder(
    folders: State<'_, Folders>,
    project: String,
) -> Result<ProjectFoldersView, String> {
    folders.projects.forget(&project)?;
    Ok(folders.projects.view(&folders.standard))
}
