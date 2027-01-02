use bridge_core::log::{self, Area, Level};
use bridge_core::trace::{
    TRACE_HANDS_LINE, TraceReport, TraceStop, report_line, stopped_line, wants_demo_trace,
};
use tauri::State;

pub struct TraceMode(bool);

impl TraceMode {
    pub fn from_args() -> Self {
        Self(wants_demo_trace(std::env::args()))
    }
}

#[tauri::command]
pub fn trace_wanted(mode: State<'_, TraceMode>) -> bool {
    mode.0
}

#[tauri::command]
pub fn trace_hands(mode: State<'_, TraceMode>) -> Result<(), String> {
    if !mode.0 {
        return Err("o trace só roda na demonstração aberta com --demo-trace.".to_owned());
    }
    log::write(Level::Info, Area::App, TRACE_HANDS_LINE);
    Ok(())
}

#[tauri::command]
pub fn trace_report(mode: State<'_, TraceMode>, report: TraceReport) -> Result<(), String> {
    if !mode.0 {
        return Err("o trace só roda na demonstração aberta com --demo-trace.".to_owned());
    }
    let line = report_line(&report)?;
    log::write(Level::Info, Area::App, &line);
    Ok(())
}

#[tauri::command]
pub fn trace_failed(mode: State<'_, TraceMode>, stop: TraceStop) -> Result<(), String> {
    if !mode.0 {
        return Err("o trace só roda na demonstração aberta com --demo-trace.".to_owned());
    }
    let line = stopped_line(stop)?;
    log::write(Level::Error, Area::App, &line);
    Ok(())
}
