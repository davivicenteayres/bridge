use serde::{Deserialize, Serialize};

use crate::demo::wants_demo;

pub const DEMO_TRACE_FLAG: &str = "--demo-trace";
pub const TRACE_PREFIX: &str = "Fluidez: ";
pub const ROUTE: [&str; 6] = [
    "aba Ponte",
    "aba Agentes",
    "abrir a folha Nova sessão",
    "fechar a folha",
    "apertar Parar",
    "Cancelar",
];
const MAX_MS: u32 = 60_000;
const MAX_LONG_TASKS: usize = 64;

pub fn wants_demo_trace<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    let words: Vec<S> = arguments.into_iter().collect();
    wants_demo(words.iter().map(AsRef::as_ref))
        && words
            .iter()
            .any(|argument| argument.as_ref() == DEMO_TRACE_FLAG)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepTime {
    pub step: String,
    pub ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TraceReport {
    pub steps: Vec<StepTime>,
    pub long_tasks: Vec<u32>,
    pub frames: u32,
    pub dropped_frames: u32,
    pub idle_seconds: u32,
    pub idle_animation_frames: u32,
    pub idle_animations: u32,
}

pub fn report_line(report: &TraceReport) -> Result<String, String> {
    let names: Vec<&str> = report.steps.iter().map(|step| step.step.as_str()).collect();
    if names != ROUTE {
        return Err("o roteiro do trace veio com outros passos.".to_owned());
    }
    let numbers = report
        .steps
        .iter()
        .map(|step| step.ms)
        .chain(report.long_tasks.iter().copied())
        .chain([
            report.frames,
            report.dropped_frames,
            report.idle_seconds,
            report.idle_animation_frames,
            report.idle_animations,
        ]);
    if report.long_tasks.len() > MAX_LONG_TASKS || numbers.into_iter().any(|n| n > MAX_MS) {
        return Err("o trace trouxe um número fora da conta.".to_owned());
    }
    serde_json::to_string(report)
        .map(|json| format!("{TRACE_PREFIX}{json}"))
        .map_err(|error| format!("o trace não virou texto: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> TraceReport {
        TraceReport {
            steps: ROUTE
                .iter()
                .map(|step| StepTime {
                    step: (*step).to_owned(),
                    ms: 24,
                })
                .collect(),
            long_tasks: vec![70],
            frames: 120,
            dropped_frames: 2,
            idle_seconds: 5,
            idle_animation_frames: 0,
            idle_animations: 0,
        }
    }

    #[test]
    fn only_the_demo_with_the_flag_traces() {
        assert!(wants_demo_trace(["bridge", "--demo", "--demo-trace"]));
        assert!(!wants_demo_trace(["bridge", "--demo-trace"]));
        assert!(!wants_demo_trace(["bridge", "--demo"]));
    }

    #[test]
    fn the_report_becomes_one_line_of_numbers() -> Result<(), String> {
        let line = report_line(&report())?;
        assert!(line.starts_with(TRACE_PREFIX));
        assert!(line.contains(r#""longTasks":[70]"#));
        assert!(line.contains(r#""idleAnimationFrames":0"#));
        assert!(!line.contains('\n'));
        Ok(())
    }

    #[test]
    fn a_step_out_of_the_route_or_a_number_out_of_bounds_never_reaches_the_log() {
        let mut renamed = report();
        renamed.steps[0].step = "C:\\Users\\dev".to_owned();
        assert!(report_line(&renamed).is_err());
        let mut short = report();
        short.steps.pop();
        assert!(report_line(&short).is_err());
        let mut huge = report();
        huge.frames = MAX_MS + 1;
        assert!(report_line(&huge).is_err());
        let mut many = report();
        many.long_tasks = vec![60; MAX_LONG_TASKS + 1];
        assert!(report_line(&many).is_err());
    }

    #[test]
    fn a_field_the_core_does_not_know_is_refused() {
        let extra = r#"{"steps":[],"longTasks":[],"frames":0,"droppedFrames":0,"idleSeconds":5,"idleAnimationFrames":0,"idleAnimations":0,"path":"x"}"#;
        assert!(serde_json::from_str::<TraceReport>(extra).is_err());
    }
}
