use std::sync::Arc;

use bridge_core::agents::{self, AgentsView, RESUME_MESSAGE};
use bridge_core::sessions::{SessionError, SessionResume, Sessions};
use bridge_core::{ClaudeHost, ProcessRunner};
use tauri::State;

pub struct Agents(Sessions);

impl Default for Agents {
    fn default() -> Self {
        Self(Sessions::new(ClaudeHost::detect(), Arc::new(ProcessRunner)))
    }
}

#[tauri::command]
pub async fn list_agents(agents: State<'_, Agents>) -> Result<AgentsView, String> {
    Ok(agents::view(&agents.0.list().await))
}

#[tauri::command]
pub async fn stop_agent(agents: State<'_, Agents>, short_id: String) -> Result<(), String> {
    if !agents::is_attach_id(&short_id) {
        return Err(format!("Sessão inválida: {short_id}"));
    }
    agents
        .0
        .stop(&short_id)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn resume_agent(agents: State<'_, Agents>, session_id: String) -> Result<(), String> {
    let request = SessionResume {
        session_id,
        folder: None,
        message: RESUME_MESSAGE.to_owned(),
        options: Vec::new(),
    };
    match agents.0.resume(&request).await {
        Ok(_) | Err(SessionError::StillRunning(_)) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}
