use serde::{Deserialize, Serialize};

use crate::demo::wants_demo;
use crate::glass::Glass;

pub const DEMO_TRACE_FLAG: &str = "--demo-trace";
pub const TRACE_PREFIX: &str = "Fluidez: ";
pub const TRACE_STOPPED_PREFIX: &str = "Fluidez parou: ";
pub const TRACE_HANDS_LINE: &str = "Fluidez pede a mão: arrastar a janela.";
pub const ROUTE: [&str; 14] = [
    "aba Ponte",
    "abrir um cartão",
    "arrastar a janela",
    "aba Agentes",
    "abrir a folha Novo agente",
    "fechar a folha",
    "apertar Parar",
    "Cancelar",
    "aba Presets",
    "escolher outro preset",
    "aba Ajustes",
    "escolher um tema",
    "sair pra aba Histórico",
    "virar pra aba Agentes no meio",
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
    pub script_ms: u32,
    pub settled_ms: u32,
    pub dropped_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LongTask {
    pub ms: u32,
    pub start_ms: u32,
    pub step: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SlowFrame {
    pub step: String,
    pub ms: u32,
    pub blocking_ms: u32,
    pub before_render_ms: u32,
    pub callbacks_ms: u32,
    pub layout_paint_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TraceReport {
    pub steps: Vec<StepTime>,
    pub slow_frames: Vec<SlowFrame>,
    pub long_tasks: Vec<LongTask>,
    pub frames: u32,
    pub dropped_frames: u32,
    pub idle_seconds: u32,
    pub idle_animation_frames: u32,
    pub idle_animations: u32,
    pub reduced_motion: bool,
    pub window_glass: Glass,
    pub warm_ups: WarmUps,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WarmMark {
    pub from_ms: u32,
    pub commit_ms: u32,
    pub to_ms: u32,
    pub step: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WarmUps {
    pub presets: Option<WarmMark>,
    pub sheet: Option<WarmMark>,
    pub ponte: Option<WarmMark>,
    pub route_from_ms: u32,
    pub route_to_ms: u32,
    pub first_frame_ms: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "at", rename_all = "camelCase", deny_unknown_fields)]
pub enum TraceStop {
    Ready,
    Step { index: usize },
    Report,
    Error,
}

pub fn stopped_line(stop: TraceStop) -> Result<String, String> {
    let why = match stop {
        TraceStop::Ready => {
            "a demonstração não chegou à aba Agentes com agentes em 30 s.".to_owned()
        }
        TraceStop::Step { index } => match ROUTE.get(index) {
            Some(step) => format!(
                "o roteiro parou em \"{step}\": o botão não estava na tela, ou a mudança ou o fim da animação não veio em 5 s."
            ),
            None => return Err("o trace parou num passo que o roteiro não tem.".to_owned()),
        },
        TraceStop::Report => {
            "o relatório não chegou ao log (o núcleo recusou ou a página falhou ao montar)."
                .to_owned()
        }
        TraceStop::Error => "a página deu um erro durante o roteiro.".to_owned(),
    };
    Ok(format!("{TRACE_STOPPED_PREFIX}{why}"))
}

pub fn report_line(report: &TraceReport) -> Result<String, String> {
    let names: Vec<&str> = report.steps.iter().map(|step| step.step.as_str()).collect();
    if names != ROUTE {
        return Err("o roteiro do trace veio com outros passos.".to_owned());
    }
    if report.steps.iter().any(|step| step.settled_ms < step.ms) {
        return Err("um passo do trace terminou a animação antes do primeiro quadro.".to_owned());
    }
    if report.slow_frames.len() > MAX_LONG_TASKS
        || report
            .slow_frames
            .iter()
            .any(|frame| !ROUTE.contains(&frame.step.as_str()))
    {
        return Err("o trace trouxe um quadro lento fora do roteiro.".to_owned());
    }
    if report.long_tasks.iter().any(|task| {
        task.step
            .as_deref()
            .is_some_and(|step| !ROUTE.contains(&step))
    }) {
        return Err("o trace trouxe uma tarefa longa num passo fora do roteiro.".to_owned());
    }
    let warm = [
        &report.warm_ups.presets,
        &report.warm_ups.sheet,
        &report.warm_ups.ponte,
    ];
    if warm.iter().copied().flatten().any(|mark| {
        mark.commit_ms < mark.from_ms
            || mark.to_ms < mark.commit_ms
            || mark
                .step
                .as_deref()
                .is_some_and(|step| !ROUTE.contains(&step))
    }) || report.warm_ups.route_to_ms < report.warm_ups.route_from_ms
        || report.warm_ups.first_frame_ms.is_some_and(|first| {
            warm.iter()
                .copied()
                .flatten()
                .any(|mark| mark.from_ms < first)
        })
    {
        return Err("o trace trouxe um aquecimento fora da conta.".to_owned());
    }
    let warm_numbers = warm
        .into_iter()
        .flatten()
        .flat_map(|mark| [mark.from_ms, mark.commit_ms, mark.to_ms])
        .chain([report.warm_ups.route_from_ms, report.warm_ups.route_to_ms])
        .chain(report.warm_ups.first_frame_ms);
    let frame_numbers = report.slow_frames.iter().flat_map(|frame| {
        [
            frame.ms,
            frame.blocking_ms,
            frame.before_render_ms,
            frame.callbacks_ms,
            frame.layout_paint_ms,
        ]
    });
    let numbers = report
        .steps
        .iter()
        .flat_map(|step| {
            [
                step.ms,
                step.script_ms,
                step.settled_ms,
                step.dropped_frames,
            ]
        })
        .chain(
            report
                .long_tasks
                .iter()
                .flat_map(|task| [task.ms, task.start_ms]),
        )
        .chain(frame_numbers)
        .chain(warm_numbers)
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

pub const PASSAGE_PREFIX: &str = "Primeira abertura: ";
const MAX_US: u32 = 60_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FirstOpenPassage {
    pub frames_per_second: u32,
    pub seconds: u32,
    pub frames: u32,
    pub dropped_frames: u32,
    pub draw_us_median: u32,
    pub draw_us_longest: u32,
    pub long_tasks: u32,
    pub longest_task_ms: u32,
}

pub fn passage_line(passage: &FirstOpenPassage) -> Result<String, String> {
    let small = [
        passage.frames_per_second,
        passage.seconds,
        passage.frames,
        passage.dropped_frames,
        passage.long_tasks,
        passage.longest_task_ms,
    ];
    if small.into_iter().any(|n| n > MAX_MS)
        || passage.draw_us_median > passage.draw_us_longest
        || passage.draw_us_longest > MAX_US
    {
        return Err("a medida da primeira abertura trouxe um número fora da conta.".to_owned());
    }
    serde_json::to_string(passage)
        .map(|json| format!("{PASSAGE_PREFIX}{json}"))
        .map_err(|error| format!("a medida da primeira abertura não virou texto: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_opening_measure_becomes_one_line_and_refuses_odd_numbers() {
        let passage = FirstOpenPassage {
            frames_per_second: 30,
            seconds: 25,
            frames: 750,
            dropped_frames: 1,
            draw_us_median: 1200,
            draw_us_longest: 5400,
            long_tasks: 0,
            longest_task_ms: 0,
        };
        assert_eq!(
            passage_line(&passage).as_deref(),
            Ok(
                r#"Primeira abertura: {"framesPerSecond":30,"seconds":25,"frames":750,"droppedFrames":1,"drawUsMedian":1200,"drawUsLongest":5400,"longTasks":0,"longestTaskMs":0}"#
            )
        );
        for odd in [
            FirstOpenPassage {
                frames: u32::MAX,
                ..passage
            },
            FirstOpenPassage {
                draw_us_median: 5401,
                ..passage
            },
            FirstOpenPassage {
                draw_us_longest: u32::MAX,
                ..passage
            },
        ] {
            assert!(passage_line(&odd).is_err());
        }
    }

    fn report() -> TraceReport {
        TraceReport {
            steps: ROUTE
                .iter()
                .map(|step| StepTime {
                    step: (*step).to_owned(),
                    ms: 24,
                    script_ms: 9,
                    settled_ms: 310,
                    dropped_frames: 2,
                })
                .collect(),
            slow_frames: vec![SlowFrame {
                step: "aba Presets".to_owned(),
                ms: 76,
                blocking_ms: 26,
                before_render_ms: 28,
                callbacks_ms: 6,
                layout_paint_ms: 42,
            }],
            long_tasks: vec![LongTask {
                ms: 70,
                start_ms: 1180,
                step: None,
            }],
            frames: 120,
            dropped_frames: 2,
            idle_seconds: 5,
            idle_animation_frames: 0,
            idle_animations: 0,
            reduced_motion: false,
            window_glass: Glass::Nenhum,
            warm_ups: WarmUps {
                presets: Some(WarmMark {
                    from_ms: 1210,
                    commit_ms: 1225,
                    to_ms: 1245,
                    step: None,
                }),
                sheet: Some(WarmMark {
                    from_ms: 1260,
                    commit_ms: 1270,
                    to_ms: 1290,
                    step: Some("aba Ponte".to_owned()),
                }),
                ponte: Some(WarmMark {
                    from_ms: 1300,
                    commit_ms: 1310,
                    to_ms: 1330,
                    step: None,
                }),
                route_from_ms: 1250,
                route_to_ms: 9800,
                first_frame_ms: Some(1100),
            },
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
        assert!(line.contains(r#""longTasks":[{"ms":70,"startMs":1180,"step":null}]"#));
        assert!(line.contains(r#""slowFrames":[{"step":"aba Presets","ms":76,"blockingMs":26,"beforeRenderMs":28,"callbacksMs":6,"layoutPaintMs":42}]"#));
        assert!(line.contains(r#""idleAnimationFrames":0"#));
        assert!(line.contains(r#""settledMs":310,"droppedFrames":2"#));
        assert!(line.contains(r#""reducedMotion":false,"windowGlass":"nenhum""#));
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
        let mut backwards = report();
        backwards.steps[1].settled_ms = 10;
        assert!(report_line(&backwards).is_err());
        let mut slow = report();
        slow.steps[1].settled_ms = MAX_MS + 1;
        assert!(report_line(&slow).is_err());
        let mut janky = report();
        janky.steps[2].dropped_frames = MAX_MS + 1;
        assert!(report_line(&janky).is_err());
        let mut many = report();
        many.long_tasks = vec![
            LongTask {
                ms: 60,
                start_ms: 2000,
                step: None,
            };
            MAX_LONG_TASKS + 1
        ];
        assert!(report_line(&many).is_err());
        let mut outside = report();
        outside.slow_frames[0].step = "http://tauri.localhost/x.js".to_owned();
        assert!(report_line(&outside).is_err());
        let mut long = report();
        long.slow_frames[0].layout_paint_ms = MAX_MS + 1;
        assert!(report_line(&long).is_err());
        let mut crowded = report();
        crowded.slow_frames = vec![crowded.slow_frames[0].clone(); MAX_LONG_TASKS + 1];
        assert!(report_line(&crowded).is_err());
    }

    #[test]
    fn a_stop_names_only_a_step_of_the_route() -> Result<(), String> {
        let stop: TraceStop = serde_json::from_str(r#"{"at":"step","index":4}"#)
            .map_err(|error| error.to_string())?;
        assert_eq!(
            stopped_line(stop)?,
            "Fluidez parou: o roteiro parou em \"abrir a folha Novo agente\": o botão não estava na tela, ou a mudança ou o fim da animação não veio em 5 s."
        );
        assert!(stopped_line(TraceStop::Ready)?.starts_with(TRACE_STOPPED_PREFIX));
        assert!(stopped_line(TraceStop::Report)?.starts_with(TRACE_STOPPED_PREFIX));
        assert_eq!(
            stopped_line(
                serde_json::from_str(r#"{"at":"error"}"#).map_err(|error| error.to_string())?
            )?,
            "Fluidez parou: a página deu um erro durante o roteiro."
        );
        assert!(stopped_line(TraceStop::Step { index: ROUTE.len() }).is_err());
        assert!(serde_json::from_str::<TraceStop>(r#"{"at":"step","index":1,"why":"x"}"#).is_err());
        assert!(serde_json::from_str::<TraceStop>(r#"{"at":"C:\Users"}"#).is_err());
        Ok(())
    }

    #[test]
    fn the_route_goes_through_presets_and_a_theme_and_comes_back_to_agents() {
        assert_eq!(
            ROUTE[8..],
            [
                "aba Presets",
                "escolher outro preset",
                "aba Ajustes",
                "escolher um tema",
                "sair pra aba Histórico",
                "virar pra aba Agentes no meio"
            ]
        );
        assert_eq!(
            stopped_line(TraceStop::Step { index: 9 }),
            Ok("Fluidez parou: o roteiro parou em \"escolher outro preset\": o botão não estava na tela, ou a mudança ou o fim da animação não veio em 5 s.".to_owned())
        );
    }

    #[test]
    fn the_window_glass_is_one_of_the_three_words() {
        let line = r#"{"steps":[],"slowFrames":[],"longTasks":[],"frames":0,"droppedFrames":0,"idleSeconds":5,"idleAnimationFrames":0,"idleAnimations":0,"reducedMotion":false,"warmUps":{"presets":null,"sheet":null,"ponte":null,"routeFromMs":0,"routeToMs":0,"firstFrameMs":null},"windowGlass":"#;
        assert!(serde_json::from_str::<TraceReport>(&format!(r#"{line}"mica"}}"#)).is_ok());
        assert!(serde_json::from_str::<TraceReport>(&format!(r#"{line}"vidro"}}"#)).is_err());
    }

    #[test]
    fn a_warm_up_carries_numbers_and_at_most_a_step_of_the_route() {
        assert!(report_line(&report()).is_ok());
        let mut backwards = report();
        if let Some(mark) = backwards.warm_ups.presets.as_mut() {
            mark.to_ms = 1000;
        }
        assert!(report_line(&backwards).is_err());
        let mut early_commit = report();
        if let Some(mark) = early_commit.warm_ups.presets.as_mut() {
            mark.commit_ms = 1200;
        }
        assert!(report_line(&early_commit).is_err());
        let mut late_commit = report();
        if let Some(mark) = late_commit.warm_ups.presets.as_mut() {
            mark.commit_ms = 1300;
        }
        assert!(report_line(&late_commit).is_err());
        let mut elsewhere = report();
        if let Some(mark) = elsewhere.warm_ups.sheet.as_mut() {
            mark.step = Some("C:\\Users".to_owned());
        }
        assert!(report_line(&elsewhere).is_err());
        let mut third = report();
        if let Some(mark) = third.warm_ups.ponte.as_mut() {
            mark.to_ms = 1200;
        }
        assert!(report_line(&third).is_err());
        let mut late = report();
        late.warm_ups.route_to_ms = MAX_MS + 1;
        assert!(report_line(&late).is_err());
        let mut before = report();
        before.warm_ups.first_frame_ms = Some(1300);
        assert!(report_line(&before).is_err());
        let mut far = report();
        far.warm_ups.first_frame_ms = Some(MAX_MS + 1);
        assert!(report_line(&far).is_err());
        let mut none = report();
        none.warm_ups.presets = None;
        none.warm_ups.sheet = None;
        none.warm_ups.ponte = None;
        assert!(report_line(&none).is_ok());
    }

    #[test]
    fn a_long_task_says_when_it_started_and_at_most_a_step_of_the_route() {
        let mut in_step = report();
        in_step.long_tasks[0].step = Some("aba Ponte".to_owned());
        assert!(report_line(&in_step).is_ok());
        let mut elsewhere = report();
        elsewhere.long_tasks[0].step = Some("C:\\Users".to_owned());
        assert!(report_line(&elsewhere).is_err());
        let mut late = report();
        late.long_tasks[0].start_ms = MAX_MS + 1;
        assert!(report_line(&late).is_err());
    }

    #[test]
    fn a_field_the_core_does_not_know_is_refused() {
        let extra = r#"{"steps":[],"slowFrames":[],"longTasks":[],"frames":0,"droppedFrames":0,"idleSeconds":5,"idleAnimationFrames":0,"idleAnimations":0,"reducedMotion":false,"windowGlass":"nenhum","warmUps":{"presets":null,"sheet":null,"ponte":null,"routeFromMs":0,"routeToMs":0,"firstFrameMs":null},"path":"x"}"#;
        assert!(serde_json::from_str::<TraceReport>(extra).is_err());
    }
}
