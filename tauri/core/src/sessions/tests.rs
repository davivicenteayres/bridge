use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use super::checks::{self, parse_list, parse_started};
use super::{
    AcceptFuture, CopyStop, Kind, Left, NewSession, OpenAsk, OpenOutcome, OpenRequest, PersonStep,
    Refusal, Session, SessionError, SessionList, SessionResume, SessionStart, Sessions,
    SessionsConfig, State, Status, Up, WarningAccepter, Woken, WokenByHand, explain, live_names,
    open, options, person_step, powershell_command, request, suggest_name, suggested_name,
};
use crate::claude::{CLAUDE_MISSING, ClaudeHost, FOLDER_MISSING};
use crate::command::CommandResult;
use crate::computer::Computer;
use crate::fake::{Call, FakeRunner};
use crate::models::ModelList;
use crate::presets::{MCP_CONFIG_PATH, Preset, PresetModel, PresetTools};

static MODELS: LazyLock<ModelList> = LazyLock::new(ModelList::in_code);

const MAC_WORKING: &str = r#"{"pid":60552,"id":"5af853de","cwd":"/private/tmp/work","kind":"background","startedAt":1797268338669,"sessionId":"5af853de-38d0-483b-94c0-0f58eb87dc79","name":"side-project-b1","status":"busy","state":"working"}"#;
const MAC_STOPPED: &str = r#"{"id":"5af853de","cwd":"/private/tmp/work","kind":"background","startedAt":1797268338014,"sessionId":"5af853de-38d0-483b-94c0-0f58eb87dc79","name":"side-project-b1","state":"done"}"#;
const WIN_IDLE: &str = r#"{"pid":13196,"id":"4c86d518","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797261269617,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-rev","status":"idle","state":"done"}"#;
const WIN_ASLEEP: &str = r#"{"id":"4c86d518","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797256610638,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-rev","state":"done"}"#;
const WIN_STOPPED: &str = r#"{"id":"4c86d518","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797256610638,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-rev","state":"stopped"}"#;
const INTERACTIVE: &str = r#"{"pid":5715,"cwd":"/Users/dev/code/work/web-server","kind":"interactive","startedAt":1797200000000,"sessionId":"0b1c2d3e-4f50-4617-8899-aabbccddeeff","name":"web-server","status":"idle"}"#;
const STARTED: &str = "Starting background service…\nbackgrounded · 7c5dcf5d · side-project-b1\n  claude agents             list sessions\n  claude attach 7c5dcf5d    open in this terminal\n";
const WIN_SESSION: &str = "4c86d518-b982-4015-a022-6f47f914e501";
const WIN_FAILED: &str = r#"{"id":"4c86d518","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797256610638,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-rev","state":"failed","status":"session not found"}"#;
const WIN_COPY: &str = r#"{"pid":13950,"id":"c9f0f45b","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797261290000,"sessionId":"c9f0f45b-1a2b-4c3d-8e4f-5a6b7c8d9e0f","name":"side-project-rev","status":"idle","state":"done"}"#;
const WOKE: &str = "note: woke session 4c86d518 with its saved options (--name, --model).\nbackgrounded · 4c86d518 · side-project-rev\n";
const COPIED: &str = "note: 4c86d518 is already running in the background, so this started a copy.\nbackgrounded · c9f0f45b · side-project-rev\n";

fn resuming(
    before: &'static [&'static str],
    after: &'static [&'static str],
    said: &'static str,
) -> impl Fn(&Call) -> CommandResult + Send + Sync + 'static {
    let resumed = AtomicBool::new(false);
    move |call| {
        if is_list(call) {
            list_of(if resumed.load(Ordering::SeqCst) {
                after
            } else {
                before
            })
        } else if claude_arguments(call).first().map(String::as_str) == Some("--resume") {
            resumed.store(true, Ordering::SeqCst);
            CommandResult::success(said)
        } else {
            CommandResult::success(STARTED)
        }
    }
}

fn list_of(entries: &[&str]) -> CommandResult {
    CommandResult::success(format!("[\n  {}\n]\n", entries.join(",\n  ")))
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|text| (*text).to_owned()).collect()
}

fn looking_once() -> SessionsConfig {
    SessionsConfig {
        came_back_wait: std::time::Duration::from_millis(1),
        seen_within: std::time::Duration::ZERO,
        settles_within: std::time::Duration::ZERO,
        ..SessionsConfig::default()
    }
}

fn mac(
    answer: impl Fn(&Call) -> CommandResult + Send + Sync + 'static,
) -> (Sessions, Arc<FakeRunner>) {
    let runner = Arc::new(FakeRunner::new(answer));
    let host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
    (
        Sessions::new(host, runner.clone()).with_config(looking_once()),
        runner,
    )
}

fn windows(
    answer: impl Fn(&Call) -> CommandResult + Send + Sync + 'static,
) -> (Sessions, Arc<FakeRunner>) {
    let runner = Arc::new(FakeRunner::new(answer));
    let host = ClaudeHost::new(Computer::Windows, Some("C:\\bin\\claude.exe".to_owned()))
        .with_folder_check(|_| true);
    (
        Sessions::new(host, runner.clone()).with_config(looking_once()),
        runner,
    )
}

fn claude_arguments(call: &Call) -> Vec<String> {
    if call.executable == crate::claude::LOGIN_SHELL {
        call.arguments.iter().skip(6).cloned().collect()
    } else {
        call.arguments.clone()
    }
}

fn is_list(call: &Call) -> bool {
    claude_arguments(call).first().map(String::as_str) == Some("agents")
}

fn start_in(folder: &str) -> SessionStart {
    SessionStart {
        name: "side-project-b1".to_owned(),
        folder: folder.to_owned(),
        prompt: Some("entre no canal".to_owned()),
        options: strings(&["--model", "opus"]),
    }
}

#[tokio::test]
async fn the_mac_samples_decode() {
    let (sessions, runner) = mac(|_| list_of(&[MAC_WORKING, INTERACTIVE]));
    let list = sessions.list().await;
    assert_eq!(list.problem, None);
    assert_eq!(list.computer, Computer::Mac);
    let first = &list.sessions[0];
    assert_eq!(first.short_id.as_deref(), Some("5af853de"));
    assert_eq!(
        first.session_id.as_deref(),
        Some("5af853de-38d0-483b-94c0-0f58eb87dc79")
    );
    assert_eq!(first.name.as_deref(), Some("side-project-b1"));
    assert_eq!(first.cwd, "/private/tmp/work");
    assert_eq!(first.kind, Kind::Background);
    assert_eq!(first.state, Some(State::Working));
    assert_eq!(first.status, Some(Status::Busy));
    assert_eq!(first.pid, Some(60552));
    assert!(first.is_alive() && !first.is_asleep());
    assert!(
        first
            .started_at_ms
            .is_some_and(|at| (at - 1_797_268_338_669.0).abs() < 0.5)
    );
    let second = &list.sessions[1];
    assert_eq!(second.kind, Kind::Interactive);
    assert_eq!(second.short_id, None);
    assert_eq!(second.state, None);
    assert_eq!(
        claude_arguments(&runner.calls()[0]),
        ["agents", "--json", "--all"]
    );
}

#[test]
fn asleep_is_normal_and_stopped_is_not_asleep() {
    let asleep = parse_list(&list_of(&[WIN_ASLEEP]).stdout).unwrap();
    assert!(asleep[0].is_asleep() && !asleep[0].is_alive());
    let done_on_mac = parse_list(&list_of(&[MAC_STOPPED]).stdout).unwrap();
    assert!(done_on_mac[0].is_asleep());
    let stopped = parse_list(&list_of(&[WIN_STOPPED]).stdout).unwrap();
    assert!(!stopped[0].is_asleep() && !stopped[0].is_alive());
    let idle = parse_list(&list_of(&[WIN_IDLE]).stdout).unwrap();
    assert!(idle[0].is_alive() && !idle[0].is_asleep());
}

#[test]
fn unknown_values_and_broken_entries_do_not_break_the_list() {
    let odd = r#"{"cwd":"/x","kind":"daemon","startedAt":1,"state":"paused","status":"napping"}"#;
    let broken = r#"{"kind":"background"}"#;
    let sessions = parse_list(&list_of(&[odd, broken, "42", MAC_WORKING]).stdout).unwrap();
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions[0].kind, Kind::Other("daemon".to_owned()));
    assert_eq!(sessions[0].state, Some(State::Other("paused".to_owned())));
    assert_eq!(
        sessions[0].status,
        Some(Status::Other("napping".to_owned()))
    );
    assert_eq!(sessions[1].name.as_deref(), Some("side-project-b1"));
}

#[test]
fn an_agent_without_its_start_stays_and_one_without_folder_is_told_by_its_fields_only() {
    let no_start = r#"{"pid":7,"id":"aa11bb22","cwd":"/x","kind":"background","state":"done"}"#;
    let sessions = parse_list(&list_of(&[no_start]).stdout).unwrap();
    assert_eq!(sessions[0].started_at_ms, None);
    assert!(sessions[0].is_alive());
    let secret = serde_json::json!({"name": "segredo", "startedAt": 1});
    let line = checks::left_out(&secret);
    assert!(line.contains("cwd nem kind") && !line.contains("segredo"));
    let typed = serde_json::json!({"cwd": "/x", "kind": "background", "pid": "sete"});
    assert!(checks::left_out(&typed).contains("não sei ler"));
}

#[test]
fn shell_noise_before_the_json_and_an_empty_list_are_fine() {
    let noisy = format!(
        "bem-vindo ao shell\naviso: algo\n{}",
        list_of(&[MAC_WORKING]).stdout
    );
    assert_eq!(parse_list(&noisy).unwrap().len(), 1);
    assert_eq!(parse_list("[]\n").unwrap().len(), 0);
    assert_eq!(parse_list("nada de json aqui"), None);
    assert_eq!(parse_list("[ isto não fecha"), None);
}

#[tokio::test]
async fn a_list_that_fails_says_why_in_plain_words() {
    let (sessions, _) = mac(|_| CommandResult::failure(CLAUDE_MISSING, ""));
    assert_eq!(
        sessions.list().await.problem.as_deref(),
        Some("Não achei o Claude Code nesse computador.")
    );
    let (sessions, _) = mac(|_| CommandResult::failure(2, "\n  boom: algo quebrou\nmais"));
    assert_eq!(
        sessions.list().await.problem.as_deref(),
        Some("A lista de agentes saiu com erro 2: boom: algo quebrou")
    );
    let (sessions, _) = mac(|_| CommandResult::success("oi"));
    assert_eq!(
        sessions.list().await.problem.as_deref(),
        Some("O Claude Code do Mac respondeu num formato que não conheço.")
    );
    let (sessions, _) = mac(|_| CommandResult {
        timed_out: true,
        ..CommandResult::failure(-1, "")
    });
    assert_eq!(
        sessions.list().await.problem.as_deref(),
        Some("A lista de agentes passou do tempo.")
    );
}

#[tokio::test]
async fn starting_on_the_mac_runs_claude_in_the_folder_with_the_preset_options() {
    let (sessions, runner) = mac(|_| CommandResult::success(STARTED));
    let started = sessions
        .start(&start_in("/Users/dev/code/side-project"))
        .await
        .unwrap();
    assert_eq!(started.short_id, "7c5dcf5d");
    assert_eq!(started.name.as_deref(), Some("side-project-b1"));
    assert!(!started.is_copy());
    let call = &runner.calls()[0];
    assert_eq!(call.executable, crate::claude::LOGIN_SHELL);
    assert_eq!(call.arguments[4], "/Users/dev/code/side-project");
    assert_eq!(call.arguments[5], "/opt/claude");
    assert_eq!(
        claude_arguments(call),
        [
            "--bg",
            "--name",
            "side-project-b1",
            "--model",
            "opus",
            "entre no canal"
        ]
    );
    assert_eq!(call.stdin, None);
}

#[tokio::test]
async fn starting_on_windows_runs_claude_directly_and_arguments_arrive_untouched() {
    let (sessions, runner) = windows(|_| CommandResult::success(STARTED));
    let mut request = start_in("C:\\Users\\dev\\code\\side-project");
    request.prompt = Some("diga \"oi\" pro canal\ne siga".to_owned());
    sessions.start(&request).await.unwrap();
    let call = &runner.calls()[0];
    assert_eq!(call.executable, "C:\\bin\\claude.exe");
    assert_eq!(
        call.folder.as_deref(),
        Some("C:\\Users\\dev\\code\\side-project")
    );
    assert_eq!(
        call.arguments,
        [
            "--bg",
            "--name",
            "side-project-b1",
            "--model",
            "opus",
            "diga \"oi\" pro canal\ne siga"
        ]
    );
}

#[test]
fn the_started_line_gives_the_id_and_a_note_alone_is_not_a_copy() {
    let idle = parse_started("backgrounded · 2821b18a · espera (idle — send a prompt to start)\n")
        .unwrap();
    assert_eq!(
        (idle.short_id.as_str(), idle.name.as_deref()),
        ("2821b18a", Some("espera"))
    );
    let nameless =
        parse_started("backgrounded · a216dfbd (idle — send a prompt to start)\n").unwrap();
    assert_eq!(
        (nameless.short_id.as_str(), nameless.name),
        ("a216dfbd", None)
    );
    let named = parse_started("backgrounded · 2821b18a · b1 (rascunho)\n").unwrap();
    assert_eq!(named.name.as_deref(), Some("b1 (rascunho)"));
    let plain = parse_started("backgrounded · abc123\n").unwrap();
    assert_eq!((plain.short_id.as_str(), plain.name), ("abc123", None));
    let copy = parse_started(
        "Note: session was still running\nbackgrounded · 9f8e7d6c · side-project-b1\r\nnote: forked a copy\n",
    )
    .unwrap();
    assert_eq!(copy.short_id, "9f8e7d6c");
    assert!(!copy.is_copy());
    assert_eq!(
        copy.note.as_deref(),
        Some("session was still running forked a copy")
    );
    assert_eq!(parse_started("backgrounded · tem espaco · x"), None);
    assert_eq!(parse_started("nada aqui"), None);
}

#[tokio::test]
async fn no_id_in_the_output_and_a_missing_folder_are_errors() {
    let (sessions, _) = mac(|_| CommandResult::success("pronto"));
    assert_eq!(
        sessions.start(&start_in("/tmp/x")).await,
        Err(SessionError::MayHaveOpened(
            "Abrir o agente: o Claude Code não disse qual agente abriu.".to_owned()
        ))
    );
    let (sessions, _) = mac(|_| CommandResult::failure(FOLDER_MISSING, ""));
    let error = sessions
        .start(&start_in("/tmp/nao-existe"))
        .await
        .unwrap_err();
    assert_eq!(
        error,
        SessionError::FolderMissing("/tmp/nao-existe".to_owned())
    );
    assert_eq!(
        error.to_string(),
        "A pasta /tmp/nao-existe não existe nesse computador."
    );
}

#[tokio::test]
async fn bad_names_folders_prompts_and_options_never_reach_claude() {
    let (sessions, runner) = mac(|_| CommandResult::success(STARTED));
    let long_name = "a".repeat(65);
    for name in [
        "",
        "-h",
        "a b",
        "x;y",
        "ação",
        long_name.as_str(),
        "../x",
        "a/b",
    ] {
        let mut request = start_in("/tmp/x");
        request.name = name.to_owned();
        assert!(
            matches!(
                sessions.start(&request).await,
                Err(SessionError::Invalid(_))
            ),
            "{name}"
        );
    }
    let long_folder = format!("/{}", "a".repeat(1024));
    for folder in [
        "",
        "tmp/x",
        "/tmp/../etc",
        "/tmp/x\u{7}",
        long_folder.as_str(),
        "C:\\Users\\dev",
    ] {
        assert!(
            matches!(
                sessions.start(&start_in(folder)).await,
                Err(SessionError::Invalid(_))
            ),
            "{folder}"
        );
    }
    let long_prompt = "a".repeat(4001);
    for prompt in [
        "",
        "  \n ",
        "-p oi",
        "oi\u{1B}[2~",
        "oi\r",
        long_prompt.as_str(),
    ] {
        let mut request = start_in("/tmp/x");
        request.prompt = Some(prompt.to_owned());
        assert!(
            matches!(
                sessions.start(&request).await,
                Err(SessionError::Invalid(_))
            ),
            "{prompt:?}"
        );
    }
    let bad_options: [&[&str]; 8] = [
        &["--bg"],
        &["-p"],
        &["--print"],
        &["--resume", "x"],
        &["--name", "x"],
        &["--name=x"],
        &["-c"],
        &["--model", "a\u{7}"],
    ];
    for options in bad_options {
        let mut request = start_in("/tmp/x");
        request.options = strings(options);
        assert!(
            matches!(
                sessions.start(&request).await,
                Err(SessionError::Invalid(_))
            ),
            "{options:?}"
        );
    }
    assert_eq!(runner.calls(), []);
}

#[tokio::test]
async fn windows_folders_follow_the_windows_rules() {
    let (sessions, runner) = windows(|_| CommandResult::success(STARTED));
    for folder in [
        "/tmp/x",
        "C:",
        "C:x",
        "1:\\x",
        "C:\\a\\..\\b",
        "C:\\a\"b",
        "\\\\server\\share",
    ] {
        assert!(
            matches!(
                sessions.start(&start_in(folder)).await,
                Err(SessionError::Invalid(_))
            ),
            "{folder}"
        );
    }
    assert_eq!(runner.calls(), []);
    for folder in ["C:\\Users\\dev\\code", "D:/code/side-project"] {
        assert!(sessions.start(&start_in(folder)).await.is_ok(), "{folder}");
    }
}

#[tokio::test]
async fn a_command_too_long_for_windows_is_refused_before_running() {
    let (sessions, runner) = windows(|_| CommandResult::success(STARTED));
    let mut request = start_in("C:\\Users\\dev\\code");
    request.options = (0..9)
        .flat_map(|_| ["--append-system-prompt".to_owned(), "a".repeat(3990)])
        .collect();
    let error = sessions.start(&request).await.unwrap_err();
    assert_eq!(
        error,
        SessionError::Invalid(
            "O comando ficou grande demais pro Windows; encurte o prompt ou as opções.".to_owned()
        )
    );
    assert_eq!(runner.calls(), []);
    let (sessions, _) = mac(|_| CommandResult::success(STARTED));
    request.folder = "/tmp/x".to_owned();
    assert!(sessions.start(&request).await.is_ok());
}

#[tokio::test]
async fn a_timeout_is_a_success_only_if_the_session_shows_up_alive() {
    let timed_out = || CommandResult {
        timed_out: true,
        ..CommandResult::failure(-1, "")
    };
    let (sessions, runner) = mac(move |call| {
        if is_list(call) {
            list_of(&[MAC_WORKING])
        } else {
            timed_out()
        }
    });
    let started = sessions
        .start(&start_in("/private/tmp/work"))
        .await
        .unwrap();
    assert_eq!(started.short_id, "5af853de");
    assert_eq!(started.seen, Up::Running);
    assert_eq!(runner.calls().len(), 3);
    let (sessions, _) = mac(move |call| {
        if is_list(call) {
            list_of(&[MAC_STOPPED])
        } else {
            timed_out()
        }
    });
    assert_eq!(
        sessions.start(&start_in("/private/tmp/work")).await,
        Err(SessionError::MayHaveOpened(
            "Abrir o agente passou do tempo e o agente não apareceu na lista. Confira a lista antes de tentar de novo."
                .to_owned()
        ))
    );
}

fn resume_of(id: &str, folder: Option<&str>) -> SessionResume {
    SessionResume {
        session_id: id.to_owned(),
        folder: folder.map(str::to_owned),
        message: Some("voltei".to_owned()),
        options: strings(&["--model", "opus"]),
        name: None,
    }
}

#[tokio::test]
async fn a_known_session_goes_without_name_and_options_and_an_unknown_one_with_both() {
    let (sessions, runner) = windows(resuming(&[WIN_ASLEEP], &[WIN_IDLE], WOKE));
    let mut request = resume_of(WIN_SESSION, None);
    request.name = Some("side-project-rev".to_owned());
    sessions.resume(&request).await.unwrap();
    assert_eq!(
        claude_arguments(&runner.calls()[1]),
        strings(&["--resume", WIN_SESSION, "--bg", "voltei"])
    );

    let (sessions, runner) = windows(resuming(&[], &[WIN_IDLE], WOKE));
    request.folder = Some("C:\\Users\\dev\\code\\side-project".to_owned());
    sessions.resume(&request).await.unwrap();
    assert_eq!(
        claude_arguments(&runner.calls()[1]),
        strings(&[
            "--resume",
            WIN_SESSION,
            "--bg",
            "--name",
            "side-project-rev",
            "--model",
            "opus",
            "voltei"
        ])
    );
    request.name = Some("--model x".to_owned());
    assert!(matches!(
        sessions.resume(&request).await,
        Err(SessionError::Invalid(_))
    ));
    assert_eq!(runner.calls().len(), 3);

    let (sessions, runner) = windows(resuming(&[], &[WIN_IDLE], WOKE));
    request.name = Some("revisão de textos".to_owned());
    sessions.resume(&request).await.unwrap();
    assert!(claude_arguments(&runner.calls()[1]).contains(&"revisão de textos".to_owned()));
}

#[test]
fn a_kept_name_may_have_spaces_but_never_looks_like_an_option() {
    for good in [
        "revisão de textos",
        "b-1",
        r#"diz "oi" já"#,
        &"é".repeat(200),
    ] {
        assert_eq!(checks::kept_name_problem(good), None, "{good}");
    }
    for bad in ["", "  ", "--print", "a\nb", &"é".repeat(201)] {
        assert!(checks::kept_name_problem(bad).is_some(), "{bad}");
    }
    assert!(checks::name_problem("revisão de textos").is_some());
}

#[tokio::test]
async fn a_live_session_is_never_resumed() {
    let (sessions, runner) = windows(|_| list_of(&[WIN_IDLE]));
    let error = sessions
        .resume(&resume_of(WIN_SESSION, None))
        .await
        .unwrap_err();
    assert_eq!(error, SessionError::StillRunning(WIN_SESSION.to_owned()));
    assert_eq!(
        error.to_string(),
        format!("O agente {WIN_SESSION} ainda está rodando: retomar agora criaria uma cópia.")
    );
    assert_eq!(runner.calls().len(), 1);
}

#[tokio::test]
async fn an_asleep_session_wakes_in_its_folder_with_the_same_id() {
    let (sessions, runner) = windows(resuming(&[WIN_ASLEEP], &[WIN_IDLE], WOKE));
    let started = sessions
        .resume(&resume_of(WIN_SESSION, None))
        .await
        .unwrap();
    assert_eq!(started.short_id, "4c86d518");
    assert_eq!(started.session_id.as_deref(), Some(WIN_SESSION));
    assert!(!started.is_copy());
    assert_eq!(
        started.note.as_deref(),
        Some("woke session 4c86d518 with its saved options (--name, --model).")
    );
    let call = &runner.calls()[1];
    assert_eq!(
        call.folder.as_deref(),
        Some("C:\\Users\\dev\\code\\side-project")
    );
    assert_eq!(call.arguments, ["--resume", WIN_SESSION, "--bg", "voltei"]);
    assert!(is_list(&runner.calls()[2]));
}

#[tokio::test]
async fn a_copy_is_told_by_the_id_and_brings_the_new_id_from_the_list() {
    let (sessions, _) = windows(resuming(&[WIN_ASLEEP], &[WIN_IDLE, WIN_COPY], COPIED));
    let started = sessions
        .resume(&resume_of(WIN_SESSION, None))
        .await
        .unwrap();
    assert!(started.is_copy());
    assert_eq!(started.short_id, "c9f0f45b");
    assert_eq!(
        started.session_id.as_deref(),
        Some("c9f0f45b-1a2b-4c3d-8e4f-5a6b7c8d9e0f")
    );
}

#[tokio::test]
async fn a_resume_that_exits_well_counts_only_if_the_session_stays_up() {
    let quick = SessionsConfig {
        came_back_wait: std::time::Duration::ZERO,
        settles_within: std::time::Duration::ZERO,
        ..SessionsConfig::default()
    };
    let (sessions, _) = windows(resuming(&[WIN_ASLEEP], &[WIN_FAILED], WOKE));
    let error = sessions
        .with_config(quick.clone())
        .resume(&resume_of(WIN_SESSION, None))
        .await
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "O agente não voltou: o Claude Code marcou o agente como falha."
    );

    let (sessions, runner) = windows(resuming(&[WIN_ASLEEP], &[WIN_ASLEEP], WOKE));
    let sessions = sessions.with_config(quick.clone());
    assert_eq!(
        sessions.resume(&resume_of(WIN_SESSION, None)).await,
        Err(SessionError::NotBack(
            "ele não ficou de pé depois de retomar".to_owned()
        ))
    );
    assert_eq!(runner.calls().iter().filter(|c| is_list(c)).count(), 6);

    let (sessions, _) = windows(resuming(&[WIN_ASLEEP], &[], WOKE));
    assert_eq!(
        sessions
            .with_config(quick)
            .resume(&resume_of(WIN_SESSION, None))
            .await,
        Err(SessionError::NotBack(
            "ele não apareceu na lista depois de retomar".to_owned()
        ))
    );
}

#[tokio::test]
async fn waking_stops_a_copy_and_says_the_session_was_already_running() {
    let (sessions, runner) = windows(resuming(&[WIN_ASLEEP], &[WIN_IDLE, WIN_COPY], COPIED));
    assert_eq!(
        sessions.wake(&resume_of(WIN_SESSION, None)).await,
        Ok(Woken::AlreadyRunning(Some(CopyStop {
            short_id: "c9f0f45b".to_owned(),
            problem: None,
        })))
    );
    assert_eq!(
        claude_arguments(runner.calls().last().unwrap()),
        strings(&["stop", "c9f0f45b"])
    );

    let (sessions, runner) = windows(resuming(&[WIN_IDLE], &[WIN_IDLE], WOKE));
    assert_eq!(
        sessions.wake(&resume_of(WIN_SESSION, None)).await,
        Ok(Woken::AlreadyRunning(None))
    );
    assert_eq!(runner.calls().len(), 1);

    let (sessions, _) = windows(resuming(&[WIN_ASLEEP], &[WIN_IDLE], WOKE));
    assert!(matches!(
        sessions.wake(&resume_of(WIN_SESSION, None)).await,
        Ok(Woken::Back(started)) if started.session_id.as_deref() == Some(WIN_SESSION)
    ));
}

#[tokio::test]
async fn waking_by_hand_decides_by_the_list_it_just_read() {
    let blocked = WIN_ASLEEP.replace(r#""state":"done""#, r#""state":"blocked""#);
    let blocked: &'static str = Box::leak(blocked.into_boxed_str());
    for (before, says, left) in [
        (blocked, 3, Left::Asking),
        (WIN_ASLEEP, 4, Left::Going),
        (WIN_STOPPED, 4, Left::Going),
    ] {
        let list: &'static [&'static str] = Box::leak(Box::new([before]));
        let (sessions, runner) = windows(resuming(list, &[WIN_IDLE], WOKE));
        let woken = sessions.wake_by_hand(WIN_SESSION).await;
        assert!(
            matches!(&woken, Ok(WokenByHand { woken: Woken::Back(_), left: found }) if *found == left),
            "{woken:?}"
        );
        let calls = runner.calls();
        let resume = calls.iter().find(|call| !is_list(call)).unwrap();
        assert_eq!(claude_arguments(resume).len(), says, "{before}");
    }

    let (sessions, runner) = windows(|_| CommandResult::failure(1, "sem daemon"));
    assert!(sessions.wake_by_hand(WIN_SESSION).await.is_err());
    assert_eq!(runner.calls().len(), 1);

    let (sessions, runner) = windows(resuming(&[], &[WIN_IDLE], WOKE));
    assert_eq!(
        sessions.wake_by_hand(WIN_SESSION).await,
        Err(SessionError::NotFound(WIN_SESSION.to_owned()))
    );
    assert_eq!(runner.calls().len(), 1);
}

struct Fallen {
    sessions: Sessions,
    runner: Arc<FakeRunner>,
    home: std::path::PathBuf,
}

impl Drop for Fallen {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.home).unwrap();
    }
}

fn fallen(
    kept: Option<&str>,
    after: &'static [&'static [&'static str]],
    rewritten: Option<&'static str>,
) -> Fallen {
    fallen_from(WIN_FAILED, kept, after, rewritten)
}

fn fallen_from(
    before: &'static str,
    kept: Option<&str>,
    after: &'static [&'static [&'static str]],
    rewritten: Option<&'static str>,
) -> Fallen {
    static HOMES: AtomicUsize = AtomicUsize::new(0);
    let number = HOMES.fetch_add(1, Ordering::SeqCst);
    let home = std::env::temp_dir().join(format!("kb-fallen-{}-{number}", std::process::id()));
    let job = home.join(".claude").join("jobs").join("4c86d518");
    std::fs::create_dir_all(&job).unwrap();
    let state = job.join("state.json");
    if let Some(kept) = kept {
        std::fs::write(&state, kept).unwrap();
    }
    let looks = AtomicUsize::new(0);
    let resumed = AtomicBool::new(false);
    let runner = Arc::new(FakeRunner::new(move |call: &Call| {
        if !is_list(call) {
            resumed.store(true, Ordering::SeqCst);
            if let Some(rewritten) = rewritten {
                std::fs::write(&state, rewritten).unwrap();
            }
            return CommandResult::success(WOKE);
        }
        if !resumed.load(Ordering::SeqCst) {
            return list_of(&[before]);
        }
        let look = looks.fetch_add(1, Ordering::SeqCst);
        list_of(after[look.min(after.len() - 1)])
    }));
    let mut host = ClaudeHost::new(Computer::Windows, Some("C:\\bin\\claude.exe".to_owned()))
        .with_folder_check(|_| true);
    host.home = home.to_str().map(str::to_owned);
    let sessions = Sessions::new(host, runner.clone()).with_config(looking_once());
    Fallen {
        sessions,
        runner,
        home,
    }
}

impl Fallen {
    fn said(&self) -> Vec<String> {
        let calls = self.runner.calls();
        let resumes: Vec<&Call> = calls.iter().filter(|call| !is_list(call)).collect();
        assert_eq!(resumes.len(), 1);
        claude_arguments(resumes[0])[3..].to_vec()
    }

    fn looks(&self) -> usize {
        let calls = self.runner.calls();
        calls.iter().filter(|call| is_list(call)).count() - 1
    }
}

const COMING: &str =
    r#"{"state":"starting","tempo":"idle","updatedAt":"2027-01-02T05:41:18.441Z"}"#;
const FELL: &str = r#"{"state":"working","tempo":"active","updatedAt":"2027-01-02T05:40:40.636Z"}"#;
const FELL_AGAIN: &str =
    r#"{"state":"crashed","tempo":"idle","updatedAt":"2027-01-02T05:41:20.002Z"}"#;

#[derive(serde::Deserialize)]
struct LastMoment {
    name: String,
    left: Left,
    job: serde_json::Value,
}

#[tokio::test]
async fn whoever_fell_comes_back_without_a_word_unless_it_surely_was_not_asking() {
    let cases: Vec<LastMoment> =
        serde_json::from_str(include_str!("../../../../Tests/shared/fallen-agents.json")).unwrap();
    let job = |case: &LastMoment| Some(case.job.to_string());
    let broken = [
        (None, "no file"),
        (Some("{\"tempo\":".to_owned()), "broken"),
    ];
    let all = cases
        .iter()
        .map(|case| (job(case), case.name.as_str(), case.left))
        .chain(broken.map(|(job, name)| (job, name, Left::Unsure)));
    for (job, name, left) in all {
        let fallen = fallen(job.as_deref(), &[&[WIN_IDLE]], Some(COMING));
        let woken = fallen.sessions.wake_by_hand(WIN_SESSION).await.unwrap();
        assert_eq!(woken.left, left, "{name}");
        assert!(
            matches!(woken.woken, Woken::Back(back) if !back.is_copy()),
            "{name}"
        );
        assert_eq!(fallen.said().is_empty(), left != Left::Going, "{name}");
    }
}

const KILLED: &str = r#"{"id":"4c86d518","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797256610638,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-rev","state":"blocked"}"#;

#[tokio::test]
async fn resuming_right_after_the_fall_waits_for_the_list_to_say_it() {
    let asked_after = async |settles_within: u64, lists: Vec<&'static str>| {
        let looks = AtomicUsize::new(0);
        let (sessions, runner) = windows(move |call| {
            let look = looks.fetch_add(1, Ordering::SeqCst);
            if is_list(call) {
                list_of(&[lists[look.min(lists.len() - 1)]])
            } else {
                CommandResult::success(WOKE)
            }
        });
        let sessions = sessions.with_config(SessionsConfig {
            settles_within: std::time::Duration::from_millis(settles_within),
            ..looking_once()
        });
        if settles_within == 30 {
            sessions.clone().list().await;
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        let _ = sessions.wake_by_hand(WIN_SESSION).await;
        let calls = runner.calls();
        calls.iter().position(|call| !is_list(call)).unwrap()
    };
    let falls = vec![KILLED, KILLED, KILLED, WIN_FAILED];
    assert_eq!(asked_after(60_000, falls.clone()).await, 4);
    assert_eq!(asked_after(0, falls).await, 1);
    assert_eq!(asked_after(60_000, vec![WIN_STOPPED]).await, 1);
    assert!(asked_after(20, vec![KILLED]).await > 1);
    assert_eq!(asked_after(30, vec![KILLED]).await, 2);
}

#[tokio::test]
async fn what_was_kept_when_parking_decides_once_the_list_no_longer_knows() {
    let gone = r#"{"id":"00000000","cwd":"C:\\x","kind":"background","sessionId":"00000000-0000-4000-8000-000000000000","state":"done"}"#;
    for (listed, kept, left) in [
        (WIN_STOPPED, Some(Left::Asking), Left::Asking),
        (WIN_ASLEEP, Some(Left::Asking), Left::Asking),
        (gone, Some(Left::Asking), Left::Asking),
        (gone, Some(Left::New), Left::New),
        (gone, None, Left::Unsure),
        (WIN_STOPPED, None, Left::Unsure),
        (gone, Some(Left::Going), Left::Going),
        (WIN_FAILED, Some(Left::Going), Left::Asking),
    ] {
        let fallen = fallen_from(listed, Some(ASKED), &[&[WIN_IDLE]], Some(COMING));
        let mut request = resume_of(WIN_SESSION, Some("C:\\Users\\dev\\code"));
        request.message = Some("volta".to_owned());
        let woken = fallen.sessions.wake_parked(&request, kept).await.unwrap();
        assert_eq!(woken.left, left, "{listed} {kept:?}");
        let has_spoken = fallen.said().iter().any(|word| word == "volta");
        assert_eq!(has_spoken, left == Left::Going, "{listed} {kept:?}");
    }
}

#[tokio::test]
async fn parking_keeps_whether_the_agent_was_asking() {
    let idle = r#"{"state":"working","tempo":"idle"}"#;
    let fresh = r#"{"state":"working","tempo":"blocked","needs":"send a prompt to start"}"#;
    let waiting = WIN_IDLE.replace(
        r#""status":"idle""#,
        r#""status":"waiting","waitingFor":"permission prompt""#,
    );
    assert_ne!(waiting, WIN_IDLE);
    let waiting: &'static str = waiting.leak();
    for (listed, saved, left) in [
        (WIN_IDLE, Some(idle), Left::Going),
        (WIN_IDLE, Some(ASKED), Left::Asking),
        (WIN_IDLE, Some(fresh), Left::New),
        (WIN_IDLE, None, Left::Going),
        (waiting, Some(idle), Left::Asking),
        (waiting, None, Left::Asking),
        (KILLED, None, Left::Asking),
        (WIN_FAILED, None, Left::Unsure),
    ] {
        let fallen = fallen_from(listed, saved, &[&[WIN_IDLE]], None);
        let session = &fallen.sessions.list().await.sessions[0];
        assert_eq!(
            fallen.sessions.left_when_parked(session),
            left,
            "{listed} {saved:?}"
        );
    }
}

const ASKED: &str = r#"{"state":"working","tempo":"blocked","needs":"answer: Qual?","detail":"Qual?","updatedAt":"2027-01-02T07:33:57.696Z"}"#;
const WORKED: &str = r#"{"state":"working","tempo":"active","detail":"Lendo","updatedAt":"2027-01-02T07:33:58.271Z"}"#;

const MARKED: &str =
    r#"{"state":"failed","tempo":"idle","detail":"Lendo","updatedAt":"2027-01-02T07:34:05.760Z"}"#;

fn marked(detail: &str) -> String {
    format!(
        r#"{{"state":"failed","tempo":"idle","detail":"{detail}","updatedAt":"2027-01-02T07:34:05.760Z"}}"#
    )
}

#[tokio::test]
async fn what_the_service_erases_when_another_comes_back_was_read_before() {
    for (kept, then, left) in [
        (Some(ASKED), marked("Qual?"), Left::Asking),
        (Some(WORKED), marked("Lendo"), Left::Going),
        (Some(WORKED), marked("Outra coisa"), Left::Unsure),
        (Some(WORKED), ASKED.to_owned(), Left::Asking),
        (None, marked("Lendo"), Left::Unsure),
    ] {
        let fallen = fallen(kept, &[&[WIN_IDLE]], Some(COMING));
        let state = fallen.home.join(".claude/jobs/4c86d518/state.json");
        fallen.sessions.list().await;
        std::fs::write(&state, &then).unwrap();
        fallen.sessions.list().await;
        let woken = fallen.sessions.wake_by_hand(WIN_SESSION).await.unwrap();
        assert_eq!(woken.left, left, "{kept:?} {then}");
    }
}

#[tokio::test]
async fn a_fall_is_forgotten_when_the_agent_comes_back() {
    let fallen = fallen(
        Some(WORKED),
        &[&[WIN_IDLE], &[WIN_FAILED], &[WIN_FAILED], &[WIN_IDLE]],
        Some(COMING),
    );
    let state = fallen.home.join(".claude/jobs/4c86d518/state.json");
    let first = fallen.sessions.wake_by_hand(WIN_SESSION).await.unwrap();
    std::fs::write(&state, marked("Lendo")).unwrap();
    fallen.sessions.list().await;
    let second = fallen.sessions.wake_by_hand(WIN_SESSION).await.unwrap();
    assert_eq!((first.left, second.left), (Left::Going, Left::Unsure));
}

#[tokio::test]
async fn the_fall_from_before_is_not_taken_for_a_new_one() {
    for (kept, rewritten) in [
        (Some(FELL), Some(COMING)),
        (Some(FELL), None),
        (None, Some(COMING)),
        (None, None),
    ] {
        let fallen = fallen(
            kept,
            &[&[WIN_FAILED], &[WIN_FAILED], &[WIN_IDLE]],
            rewritten,
        );
        let woken = fallen.sessions.wake_by_hand(WIN_SESSION).await;
        assert!(
            matches!(
                &woken,
                Ok(WokenByHand {
                    woken: Woken::Back(_),
                    ..
                })
            ),
            "{woken:?}"
        );
        assert_eq!(fallen.looks(), 3);
    }
}

#[tokio::test]
async fn whoever_has_a_process_came_back_even_if_the_service_marked_it_as_fallen() {
    const MARKED_ALIVE: &str = r#"{"pid":13196,"id":"4c86d518","cwd":"C:\\Users\\dev\\code\\side-project","kind":"background","startedAt":1797261269617,"sessionId":"4c86d518-b982-4015-a022-6f47f914e501","name":"side-project-rev","status":"idle","state":"failed"}"#;
    for before in [WIN_FAILED, WIN_ASLEEP] {
        let fallen = fallen_from(
            before,
            Some(WORKED),
            &[&[WIN_FAILED], &[WIN_FAILED], &[MARKED_ALIVE]],
            Some(MARKED),
        );
        let woken = fallen.sessions.wake_by_hand(WIN_SESSION).await.unwrap();
        assert!(matches!(woken.woken, Woken::Back(_)), "{before}");
        assert_eq!(fallen.looks(), 3);
    }
}

#[tokio::test]
async fn whoever_falls_again_did_not_come_back_and_nobody_keeps_trying() {
    let not_back = Err(SessionError::NotBack(
        "o Claude Code marcou o agente como falha".to_owned(),
    ));
    let at_once = fallen(Some(FELL), &[&[WIN_FAILED]], Some(FELL_AGAIN));
    assert_eq!(at_once.sessions.wake_by_hand(WIN_SESSION).await, not_back);
    assert_eq!((at_once.looks(), at_once.said().len()), (1, 1));

    let never = fallen(Some(FELL), &[&[WIN_FAILED]], Some(COMING));
    assert_eq!(never.sessions.wake_by_hand(WIN_SESSION).await, not_back);
    assert_eq!((never.looks(), never.said().len()), (5, 1));
}

#[tokio::test]
async fn a_copy_woken_by_hand_is_stopped_only_when_the_agent_is_running() {
    let (sessions, _) = windows(resuming(&[WIN_ASLEEP], &[WIN_IDLE, WIN_COPY], COPIED));
    assert!(matches!(
        sessions.wake_by_hand(WIN_SESSION).await.unwrap().woken,
        Woken::AlreadyRunning(Some(CopyStop { problem: None, .. }))
    ));

    let (sessions, runner) = windows(resuming(&[WIN_ASLEEP], &[WIN_ASLEEP, WIN_COPY], COPIED));
    assert!(matches!(
        sessions.wake_by_hand(WIN_SESSION).await.unwrap().woken,
        Woken::Back(copy) if copy.is_copy() && copy.short_id == "c9f0f45b"
    ));
    assert!(
        !runner
            .calls()
            .iter()
            .any(|call| claude_arguments(call).first().map(String::as_str) == Some("stop"))
    );
}

#[tokio::test]
async fn a_copy_while_the_session_is_stopped_is_the_one_that_came_back() {
    let (sessions, runner) = windows(resuming(&[], &[WIN_STOPPED, WIN_COPY], COPIED));
    let mut request = resume_of(WIN_SESSION, Some("C:\\Users\\dev\\code\\side-project"));
    request.name = Some("side-project-rev".to_owned());
    let woken = sessions.wake(&request).await;
    assert!(
        matches!(
            &woken,
            Ok(Woken::Back(started))
                if started.is_copy()
                    && started.session_id.as_deref() == Some("c9f0f45b-1a2b-4c3d-8e4f-5a6b7c8d9e0f")
        ),
        "{woken:?}"
    );
    assert!(
        !runner
            .calls()
            .iter()
            .any(|c| claude_arguments(c).first().map(String::as_str) == Some("stop"))
    );
}

#[tokio::test]
async fn a_session_that_shows_up_a_moment_later_still_counts() {
    let looks = AtomicUsize::new(0);
    let (sessions, _) = windows(move |call| {
        if is_list(call) {
            match looks.fetch_add(1, Ordering::SeqCst) {
                0 | 1 => list_of(&[WIN_ASLEEP]),
                _ => list_of(&[WIN_IDLE]),
            }
        } else {
            CommandResult::success(WOKE)
        }
    });
    let sessions = sessions.with_config(SessionsConfig {
        came_back_wait: std::time::Duration::ZERO,
        settles_within: std::time::Duration::ZERO,
        ..SessionsConfig::default()
    });
    let started = sessions
        .resume(&resume_of(WIN_SESSION, None))
        .await
        .unwrap();
    assert_eq!(started.session_id.as_deref(), Some(WIN_SESSION));
}

fn opened_as(state: &str) -> String {
    format!(
        r#"{{"id":"7c5dcf5d","cwd":"/private/tmp/work","kind":"background","startedAt":1797268338669,"sessionId":"7c5dcf5d-38d0-483b-94c0-0f58eb87dc79","name":"side-project-b1",{state}}}"#
    )
}

async fn seen_after(looks_within: u64, lists: Vec<CommandResult>) -> (Up, usize) {
    seen_with(
        SessionsConfig {
            seen_within: std::time::Duration::from_millis(looks_within),
            ..SessionsConfig::default()
        },
        lists,
    )
    .await
}

async fn seen_with(config: SessionsConfig, lists: Vec<CommandResult>) -> (Up, usize) {
    let looks = AtomicUsize::new(0);
    let (sessions, runner) = mac(move |call| {
        if is_list(call) {
            let look = looks.fetch_add(1, Ordering::SeqCst);
            lists[look.min(lists.len() - 1)].clone()
        } else {
            CommandResult::success(STARTED)
        }
    });
    let sessions = sessions.with_config(SessionsConfig {
        came_back_wait: std::time::Duration::from_millis(1),
        ..config
    });
    let started = sessions
        .start(&start_in("/private/tmp/work"))
        .await
        .unwrap();
    (
        started.seen,
        runner.calls().iter().filter(|call| is_list(call)).count(),
    )
}

#[tokio::test]
async fn opening_says_what_the_list_shows_and_not_that_it_opened() {
    let of = |state: &str| list_of(&[opened_as(state).as_str()]);
    let running = of(r#""pid":7,"status":"busy","state":"working""#);
    assert_eq!(seen_after(0, vec![running.clone()]).await, (Up::Running, 1));
    for (state, seen) in [
        (r#""state":"done""#, Up::Running),
        (r#""state":"stopped""#, Up::Running),
        (r#""state":"failed""#, Up::Failed),
        (r#""state":"blocked""#, Up::NotYet),
        (r#""state":"working""#, Up::NotYet),
    ] {
        assert_eq!(seen_after(0, vec![of(state)]).await, (seen, 1), "{state}");
    }
    assert_eq!(seen_after(0, vec![list_of(&[])]).await.0, Up::Unseen);
    let unread = CommandResult::failure(1, "sem daemon");
    assert_eq!(seen_after(0, vec![unread.clone()]).await.0, Up::Unseen);

    let late = vec![unread, of(r#""state":"working""#), running];
    assert_eq!(seen_after(60_000, late).await, (Up::Running, 3));

    let no_time_left = SessionsConfig {
        start_timeout: std::time::Duration::ZERO,
        ..SessionsConfig::default()
    };
    let slow = vec![of(r#""state":"working""#)];
    assert_eq!(seen_with(no_time_left, slow).await, (Up::NotYet, 1));
}

#[tokio::test]
async fn an_arriving_session_uses_the_given_folder_and_an_unknown_one_needs_it() {
    let (sessions, runner) = mac(resuming(&[], &[WIN_IDLE], WOKE));
    assert_eq!(
        sessions.resume(&resume_of(WIN_SESSION, None)).await,
        Err(SessionError::NotFound(WIN_SESSION.to_owned()))
    );
    sessions
        .resume(&resume_of(
            WIN_SESSION,
            Some("/Users/dev/code/side-project"),
        ))
        .await
        .unwrap();
    assert_eq!(
        runner.calls()[2].arguments[4],
        "/Users/dev/code/side-project"
    );
    assert!(claude_arguments(&runner.calls()[2]).contains(&"--model".to_owned()));
}

#[tokio::test]
async fn a_list_failure_or_a_bad_id_stops_the_resume() {
    let (sessions, runner) = mac(|_| CommandResult::failure(1, "sem daemon"));
    assert_eq!(
        sessions
            .resume(&resume_of(WIN_SESSION, Some("/tmp/x")))
            .await,
        Err(SessionError::Failed(
            "A lista de agentes saiu com erro 1: sem daemon".to_owned()
        ))
    );
    assert_eq!(runner.calls().len(), 1);
    let long_id = "a".repeat(65);
    for id in ["", "-h", "a b", "x;rm", long_id.as_str()] {
        assert!(
            matches!(
                sessions.resume(&resume_of(id, None)).await,
                Err(SessionError::Invalid(_))
            ),
            "{id}"
        );
    }
    assert_eq!(runner.calls().len(), 1);
}

#[tokio::test]
async fn stopping_one_and_stopping_all() {
    let (sessions, runner) = mac(|_| CommandResult::success(""));
    assert_eq!(sessions.stop("5af853de").await, Ok(()));
    assert_eq!(sessions.stop_all().await, Ok(()));
    let calls = runner.calls();
    assert_eq!(claude_arguments(&calls[0]), ["stop", "5af853de"]);
    assert_eq!(calls[0].arguments[4], "~");
    assert_eq!(claude_arguments(&calls[1]), ["daemon", "stop", "--any"]);
    for id in ["", "-h", "a b", "x;rm", "--any"] {
        assert!(
            matches!(sessions.stop(id).await, Err(SessionError::Invalid(_))),
            "{id}"
        );
    }
    assert_eq!(runner.calls().len(), 2);
    let (sessions, _) = mac(|_| CommandResult::failure(1, "No session matching"));
    assert_eq!(
        sessions.stop("5af853de").await,
        Err(SessionError::Failed(
            "Parar o agente saiu com erro 1: No session matching".to_owned()
        ))
    );
}

#[tokio::test]
async fn only_a_session_that_stopped_leaves_the_list() {
    let (sessions, runner) = mac(|call| {
        if is_list(call) {
            list_of(&[MAC_STOPPED])
        } else {
            CommandResult::success("")
        }
    });
    assert_eq!(sessions.remove("5af853de").await, Ok(()));
    let calls = runner.calls();
    assert_eq!(claude_arguments(&calls[1]), ["rm", "5af853de"]);
    assert!(calls[1].dies_with_bridge);
    assert_eq!(
        sessions.remove("0a0b0c0d").await,
        Err(SessionError::NotFound("0a0b0c0d".to_owned()))
    );

    let (sessions, runner) = mac(|_| list_of(&[MAC_WORKING]));
    assert_eq!(
        sessions.remove("5af853de").await,
        Err(SessionError::Invalid(
            "O agente 5af853de ainda está rodando: ele só sai da lista depois de parar.".to_owned()
        ))
    );
    assert_eq!(runner.calls().len(), 1);
    for id in ["", "-h", "a b", "x;rm", "--all"] {
        assert!(
            matches!(sessions.remove(id).await, Err(SessionError::Invalid(_))),
            "{id}"
        );
    }
    assert_eq!(runner.calls().len(), 1);

    let (sessions, _) = mac(|call| {
        if is_list(call) {
            list_of(&[MAC_STOPPED])
        } else {
            CommandResult::failure(1, "busy")
        }
    });
    assert_eq!(
        sessions.remove("5af853de").await,
        Err(SessionError::Failed(
            "o claude saiu com erro 1: busy".to_owned()
        ))
    );
}

#[test]
fn the_name_comes_from_the_shortcut_and_the_first_free_number() {
    assert_eq!(suggest_name("b1", &[]), "b1-1");
    let taken = strings(&["REV-1", "rev-3"]);
    assert_eq!(suggest_name("rev", &taken), "rev-2");
    assert_eq!(suggest_name("", &[]), "agente-1");
    assert_eq!(suggest_name("ação", &[]), "a--o-1");
    assert_eq!(suggest_name(&"p".repeat(80), &[]).chars().count(), 50);
}

fn listed(entries: &[&str]) -> SessionList {
    SessionList {
        computer: Computer::Mac,
        sessions: parse_list(&list_of(entries).stdout).unwrap(),
        problem: None,
    }
}

fn new_session(name: &str) -> NewSession {
    NewSession {
        folder: "  /Users/dev/code/side-project ".to_owned(),
        name: format!(" {name} "),
        message: "kiwi join abc".to_owned(),
        options: strings(&["--model", "opus"]),
    }
}

#[test]
fn the_message_is_the_first_prompt_and_the_options_go_as_given() {
    let start = request(&new_session("side-project-b2"), &listed(&[MAC_WORKING])).unwrap();
    assert_eq!(
        start,
        SessionStart {
            name: "side-project-b2".to_owned(),
            folder: "/Users/dev/code/side-project".to_owned(),
            prompt: Some("kiwi join abc".to_owned()),
            options: strings(&["--model", "opus"]),
        }
    );
}

#[test]
fn a_name_of_a_live_session_is_refused_and_one_that_sleeps_or_runs_in_a_terminal_is_not() {
    let live = listed(&[MAC_WORKING]);
    assert_eq!(live_names(&live.sessions), ["side-project-b1"]);
    let refused = request(&new_session("Side-Project-B1"), &live).unwrap_err();
    assert_eq!(refused, Refusal::NameTaken("Side-Project-B1".to_owned()));
    assert!(refused.to_string().contains("Side-Project-B1"));
    assert!(request(&new_session("side-project-b1"), &listed(&[MAC_STOPPED])).is_ok());
    assert!(request(&new_session("web-server"), &listed(&[INTERACTIVE])).is_ok());
}

#[test]
fn a_list_that_could_not_be_read_or_a_missing_folder_starts_nothing() {
    let unread = SessionList {
        computer: Computer::Mac,
        sessions: Vec::new(),
        problem: Some("sem daemon".to_owned()),
    };
    assert_eq!(
        request(&new_session("x"), &unread),
        Err(Refusal::ListUnread("sem daemon".to_owned()))
    );
    let mut no_folder = new_session("x");
    no_folder.folder = "  ".to_owned();
    assert_eq!(request(&no_folder, &unread), Err(Refusal::NoFolder));
}

#[tokio::test]
async fn an_empty_message_opens_the_session_without_a_first_message_on_both_computers() {
    let mut no_message = new_session("side-project-b1");
    no_message.message = " \n ".to_owned();
    let mut start = request(&no_message, &listed(&[])).unwrap();
    assert_eq!(start.prompt, None);
    let expected = ["--bg", "--name", "side-project-b1", "--model", "opus"];
    let (sessions, runner) = mac(|_| CommandResult::success(STARTED));
    sessions.start(&start).await.unwrap();
    assert_eq!(claude_arguments(&runner.calls()[0]), expected);
    start.folder = "C:\\Users\\dev\\code\\side-project".to_owned();
    let (sessions, runner) = windows(|_| CommandResult::success(STARTED));
    sessions.start(&start).await.unwrap();
    assert_eq!(runner.calls()[0].arguments, expected);
}

fn failed(why: &str) -> SessionError {
    SessionError::Failed(why.to_owned())
}

#[test]
fn only_the_right_errors_ask_for_a_person_step() {
    let untrusted =
        failed("Abrir o agente saiu com erro 1: Workspace not trusted. Run claude in /x first");
    assert_eq!(person_step(&untrusted), Some(PersonStep::TrustFolder));
    let home =
        failed("Abrir o agente saiu com erro 1: not trusted: the home directory can't be trusted");
    assert_eq!(person_step(&home), None);
    assert!(explain(&home, Computer::Windows).contains("pasta pessoal do Windows"));
    let bypass = failed("erro 1: accept the disclaimer for --dangerously-skip-permissions first");
    assert_eq!(person_step(&bypass), Some(PersonStep::AcceptBypass));
    let bypass_mode = failed("erro 1: Disclaimer not accepted for bypassPermissions mode");
    assert_eq!(person_step(&bypass_mode), Some(PersonStep::AcceptBypass));
    assert_eq!(person_step(&failed("erro 1: disclaimer")), None);
    assert_eq!(person_step(&failed("erro 1: outra coisa")), None);
    assert_eq!(
        person_step(&SessionError::Invalid("not trusted".to_owned())),
        None
    );
    assert_eq!(explain(&untrusted, Computer::Mac), untrusted.to_string());
}

struct CountingAccepter {
    answer: bool,
    asked: Mutex<Vec<(PersonStep, String)>>,
}

impl WarningAccepter for CountingAccepter {
    fn accept<'a>(&'a self, step: PersonStep, folder: &'a str) -> AcceptFuture<'a> {
        self.asked.lock().unwrap().push((step, folder.to_owned()));
        Box::pin(std::future::ready(self.answer))
    }
}

fn accepting(
    steps: &[PersonStep],
    answer: bool,
) -> (Sessions, Arc<FakeRunner>, Arc<CountingAccepter>) {
    let attempts = AtomicUsize::new(0);
    let (sessions, runner) = mac(move |_| match attempts.fetch_add(1, Ordering::SeqCst) {
        0 => CommandResult::failure(1, "disclaimer: accept bypassPermissions first"),
        1 => CommandResult::failure(1, "Workspace not trusted"),
        _ => CommandResult::success(STARTED),
    });
    let accepter = Arc::new(CountingAccepter {
        answer,
        asked: Mutex::new(Vec::new()),
    });
    let config = SessionsConfig {
        accepts: steps.iter().copied().collect::<HashSet<_>>(),
        ..looking_once()
    };
    (
        sessions.with_config(config).with_accepter(accepter.clone()),
        runner,
        accepter,
    )
}

#[tokio::test]
async fn with_the_accept_on_each_warning_is_accepted_once_and_the_start_tried_again() {
    let both = [PersonStep::TrustFolder, PersonStep::AcceptBypass];
    let (sessions, runner, accepter) = accepting(&both, true);
    let started = sessions.start(&start_in("/tmp/novo")).await.unwrap();
    assert_eq!(started.short_id, "7c5dcf5d");
    assert_eq!(runner.calls().len(), 4);
    assert_eq!(
        *accepter.asked.lock().unwrap(),
        [
            (PersonStep::AcceptBypass, "/tmp/novo".to_owned()),
            (PersonStep::TrustFolder, "/tmp/novo".to_owned())
        ]
    );
}

#[tokio::test]
async fn without_the_accept_or_when_it_fails_the_error_goes_to_the_person() {
    let (sessions, runner, accepter) = accepting(&[], true);
    let error = sessions.start(&start_in("/tmp/novo")).await.unwrap_err();
    assert_eq!(person_step(&error), Some(PersonStep::AcceptBypass));
    assert_eq!(runner.calls().len(), 1);
    assert_eq!(accepter.asked.lock().unwrap().len(), 0);

    let (sessions, runner, accepter) = accepting(&[PersonStep::AcceptBypass], false);
    let error = sessions.start(&start_in("/tmp/novo")).await.unwrap_err();
    assert_eq!(person_step(&error), Some(PersonStep::AcceptBypass));
    assert_eq!(runner.calls().len(), 1);
    assert_eq!(accepter.asked.lock().unwrap().len(), 1);

    let (sessions, runner, _) = accepting(&[PersonStep::AcceptBypass], true);
    let error = sessions.start(&start_in("/tmp/novo")).await.unwrap_err();
    assert_eq!(person_step(&error), Some(PersonStep::TrustFolder));
    assert_eq!(runner.calls().len(), 2);
}

#[test]
fn a_session_the_list_gives_is_what_the_seat_matches_by_id() {
    let session: Session = parse_list(&list_of(&[WIN_IDLE]).stdout).unwrap().remove(0);
    assert_eq!(session.session_id.as_deref(), Some(WIN_SESSION));
}

#[tokio::test]
async fn a_session_is_never_tied_to_the_bridge_but_the_short_commands_around_it_are() {
    let (sessions, runner) = windows(resuming(&[WIN_ASLEEP], &[WIN_IDLE], WOKE));
    sessions
        .start(&start_in("C:\\Users\\dev\\code\\side-project"))
        .await
        .unwrap();
    sessions
        .resume(&resume_of(WIN_SESSION, None))
        .await
        .unwrap();
    sessions.list().await;
    sessions.stop("5af853de").await.unwrap();
    sessions.stop_all().await.unwrap();
    let tied: Vec<(String, bool)> = runner
        .calls()
        .iter()
        .map(|call| {
            let what = claude_arguments(call)
                .iter()
                .find(|argument| ["--bg", "agents", "stop", "daemon"].contains(&argument.as_str()))
                .cloned()
                .unwrap_or_default();
            (what, call.dies_with_bridge)
        })
        .collect();
    assert_eq!(
        tied,
        [
            ("--bg".to_owned(), false),
            ("agents".to_owned(), true),
            ("agents".to_owned(), true),
            ("--bg".to_owned(), false),
            ("agents".to_owned(), true),
            ("agents".to_owned(), true),
            ("stop".to_owned(), true),
            ("daemon".to_owned(), true),
        ]
    );
}

fn builder() -> Preset {
    Preset::built_ins()
        .into_iter()
        .find(|preset| preset.id == "builder")
        .unwrap()
}

#[tokio::test]
async fn a_model_out_of_the_list_is_refused_with_a_reason_and_nothing_runs() {
    let runner = Arc::new(FakeRunner::new(|_| CommandResult::success("[]")));
    let sessions = Sessions::new(
        ClaudeHost::new(Computer::Mac, Some("/bin/claude".to_owned())),
        runner.clone(),
    );
    let preset = Preset {
        model: PresetModel::of_family("saga").unwrap(),
        ..Preset::blank("x", "X")
    };
    let outcome = open(
        &sessions,
        OpenAsk {
            preset: &preset,
            models: &ModelList::in_code(),
            mcp_config: None,
            folder: "/Users/dev/code/side-project",
            name: "x",
            message: "convite",
            accepts: HashSet::new(),
        },
    )
    .await;
    assert!(matches!(outcome, OpenOutcome::Refused { why, .. } if why.contains("Saga")));
    assert!(runner.calls().is_empty());
    assert!(
        options(&preset, None, &ModelList::in_code())
            .iter()
            .all(|word| !word.contains("opus"))
    );
}

#[test]
fn a_lean_preset_without_the_mcp_file_opens_without_it_and_with_it_points_at_it() {
    let lean = builder();
    let tools = PresetTools::LEAN_LIST.join(",");
    let without = options(&lean, None, &ModelList::in_code());
    assert_eq!(
        without[..4],
        strings(&["--tools", &tools, "--strict-mcp-config", "--settings"])
    );
    assert!(
        !without
            .iter()
            .any(|word| word == "--mcp-config" || word == MCP_CONFIG_PATH)
    );
    let file = "C:\\Users\\dev\\.claude\\ccd-mcp.json";
    let with = options(&lean, Some(file), &ModelList::in_code());
    assert_eq!(
        with[..5],
        strings(&[
            "--tools",
            &tools,
            "--mcp-config",
            file,
            "--strict-mcp-config"
        ])
    );
    assert_eq!(with[5..], without[3..]);
    let mut full = builder();
    full.tools = PresetTools::Full;
    assert_eq!(
        options(&full, None, &ModelList::in_code()),
        full.claude_args(&ModelList::in_code(), MCP_CONFIG_PATH, &[])
    );
    assert_eq!(
        options(&full, Some(file), &ModelList::in_code()),
        options(&full, None, &ModelList::in_code())
    );
    assert!(without.contains(&"--dangerously-skip-permissions".to_owned()));
    assert_eq!(
        without[without.len() - 4..],
        strings(&["--model", "claude-opus-5-6", "--effort", "high"])
    );
}

#[test]
fn the_powershell_line_quotes_the_folder_and_refuses_one_it_cannot_quote() {
    assert_eq!(
        powershell_command(
            PersonStep::TrustFolder,
            " C:\\Users\\dev\\code\\side-project "
        ),
        Some("Set-Location -LiteralPath 'C:\\Users\\dev\\code\\side-project'; claude".to_owned())
    );
    assert_eq!(
        powershell_command(PersonStep::AcceptBypass, "C:\\code\\it's\u{2019}x"),
        Some(
            "Set-Location -LiteralPath 'C:\\code\\it''s\u{2019}\u{2019}x'; claude --dangerously-skip-permissions"
                .to_owned()
        )
    );
    for bad in [
        "",
        "side-project",
        "/Users/dev/code",
        "C:\\code\\a\"b",
        "C:\\code\\a\nb",
        "C:\\code\\..\\x",
        "C:\\code\\a\u{1b}b",
    ] {
        assert_eq!(
            powershell_command(PersonStep::TrustFolder, bad),
            None,
            "{bad:?}"
        );
    }
}

const PROJECT: &str = "C:\\Users\\dev\\code\\side-project";

fn opening(start: CommandResult) -> (Sessions, Arc<FakeRunner>) {
    windows(move |call| {
        if is_list(call) {
            list_of(&[WIN_IDLE])
        } else {
            start.clone()
        }
    })
}

fn ask<'a>(preset: &'a Preset, name: &'a str, message: &'a str) -> OpenAsk<'a> {
    OpenAsk {
        models: &MODELS,
        preset,
        mcp_config: None,
        folder: " C:\\Users\\dev\\code\\side-project ",
        name,
        message,
        accepts: HashSet::new(),
    }
}

fn started_args(runner: &FakeRunner) -> Vec<Vec<String>> {
    runner
        .calls()
        .iter()
        .filter(|call| !is_list(call))
        .map(claude_arguments)
        .collect()
}

#[test]
fn the_page_reads_every_outcome_exactly_as_it_is_told() {
    let started = |seen, note: Option<&str>| OpenOutcome::Started {
        name: "b1".to_owned(),
        note: note.map(str::to_owned),
        short_id: "7c5dcf5d".to_owned(),
        seen,
    };
    let person = |step, tried, command: Option<&str>| OpenOutcome::NeedsPerson {
        step,
        tried,
        command: command.map(str::to_owned),
    };
    let told = [
        started(Up::Running, None),
        started(Up::NotYet, Some("Ele abriu sem isso.")),
        started(Up::Failed, None),
        started(Up::Unseen, None),
        person(PersonStep::TrustFolder, true, Some("claude")),
        person(PersonStep::AcceptBypass, false, None),
        OpenOutcome::refused("Escolha uma pasta.".to_owned()),
    ];
    let shared = include_str!("../../../../Tests/shared/open-outcomes.json");
    assert_eq!(
        serde_json::to_value(told).unwrap(),
        serde_json::from_str::<serde_json::Value>(shared).unwrap()
    );
}

#[tokio::test]
async fn opening_goes_in_the_background_with_the_preset_the_name_and_the_invite_last() {
    let preset = builder();
    let (sessions, runner) = opening(CommandResult::success(STARTED));
    let outcome = open(&sessions, ask(&preset, " b1 ", "kiwi join abc\n")).await;
    assert_eq!(
        outcome,
        OpenOutcome::Started {
            name: "side-project-b1".to_owned(),
            note: None,
            short_id: "7c5dcf5d".to_owned(),
            seen: Up::Unseen,
        }
    );
    let calls = started_args(&runner);
    let mut want = strings(&["--bg", "--name", "b1"]);
    want.extend(options(&preset, None, &ModelList::in_code()));
    want.push("kiwi join abc".to_owned());
    assert_eq!(calls, [want]);
    let folders: Vec<Option<String>> = runner
        .calls()
        .iter()
        .filter(|call| !is_list(call))
        .map(|call| call.folder.clone())
        .collect();
    assert_eq!(folders, [Some(PROJECT.to_owned())]);
}

#[tokio::test]
async fn without_a_name_it_takes_the_suggested_one_and_skips_a_live_one() {
    let preset = builder();
    let (sessions, runner) = opening(CommandResult::success(STARTED));
    assert_eq!(suggested_name(&sessions, &preset.shortcut).await, "b-1");
    assert_eq!(
        suggested_name(&sessions, "side-project").await,
        "side-project-1"
    );
    open(&sessions, ask(&preset, " ", "kiwi join abc")).await;
    assert_eq!(
        started_args(&runner)[0][..3],
        strings(&["--bg", "--name", "b-1"])
    );
    let mut rev = builder();
    rev.shortcut = "side-project".to_owned();
    let mut asked = ask(&rev, "", "kiwi join abc");
    asked.folder = "C:\\x\\rev";
    open(&sessions, asked).await;
    assert_eq!(
        started_args(&runner)[1][..3],
        strings(&["--bg", "--name", "side-project-1"])
    );
}

#[tokio::test]
async fn a_taken_name_starts_nothing() {
    let preset = builder();
    let (sessions, runner) = opening(CommandResult::success(STARTED));
    match open(&sessions, ask(&preset, "Side-Project-Rev", "")).await {
        OpenOutcome::Refused { why, .. } => assert!(
            why.starts_with("Já existe um agente rodando com o nome Side-Project-Rev"),
            "{why}"
        ),
        other => panic!("{other:?}"),
    }
    assert!(started_args(&runner).is_empty());
}

#[tokio::test]
async fn a_warning_asks_the_person_with_the_powershell_line_and_says_if_the_bridge_tried() {
    let preset = builder();
    let (sessions, _) = opening(CommandResult::failure(1, "Workspace not trusted"));
    assert_eq!(
        open(&sessions, ask(&preset, "b1", "kiwi join abc")).await,
        OpenOutcome::NeedsPerson {
            step: PersonStep::TrustFolder,
            tried: false,
            command: Some(format!("Set-Location -LiteralPath '{PROJECT}'; claude")),
        }
    );
    let (sessions, runner) = opening(CommandResult::failure(
        1,
        "accept the disclaimer for --dangerously-skip-permissions first",
    ));
    let mut asked = ask(&preset, "b1", "kiwi join abc");
    asked.accepts = HashSet::from([PersonStep::AcceptBypass]);
    assert_eq!(
        open(&sessions, asked).await,
        OpenOutcome::NeedsPerson {
            step: PersonStep::AcceptBypass,
            tried: true,
            command: Some(format!(
                "Set-Location -LiteralPath '{PROJECT}'; claude --dangerously-skip-permissions"
            )),
        }
    );
    assert_eq!(started_args(&runner).len(), 1);
    let (sessions, _) = opening(CommandResult::failure(
        1,
        "not trusted: the home directory can't be trusted",
    ));
    match open(&sessions, ask(&preset, "b1", "kiwi join abc")).await {
        OpenOutcome::Refused { why, .. } => {
            assert!(why.contains("pasta pessoal do Windows"), "{why}")
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn an_accepted_step_is_answered_by_the_accepter_and_then_it_opens() {
    let preset = builder();
    let tries = Arc::new(AtomicUsize::new(0));
    let counted = tries.clone();
    let (sessions, runner) = windows(move |call| {
        if is_list(call) {
            list_of(&[])
        } else if counted.fetch_add(1, Ordering::SeqCst) == 0 {
            CommandResult::failure(1, "Workspace not trusted")
        } else {
            CommandResult::success(STARTED)
        }
    });
    let accepter = Arc::new(CountingAccepter {
        answer: true,
        asked: Mutex::new(Vec::new()),
    });
    let sessions = sessions.with_accepter(accepter.clone());
    let mut asked = ask(&preset, "b1", "kiwi join abc");
    asked.accepts = HashSet::from([PersonStep::TrustFolder]);
    assert!(matches!(
        open(&sessions, asked).await,
        OpenOutcome::Started { .. }
    ));
    assert_eq!(
        *accepter.asked.lock().unwrap(),
        [(PersonStep::TrustFolder, PROJECT.to_owned())]
    );
    assert_eq!(started_args(&runner).len(), 2);
    let (plain, _) = opening(CommandResult::failure(1, "Workspace not trusted"));
    let plain = plain.with_accepter(accepter.clone());
    assert!(matches!(
        open(&plain, ask(&preset, "b1", "kiwi join abc")).await,
        OpenOutcome::NeedsPerson { tried: false, .. }
    ));
    assert_eq!(accepter.asked.lock().unwrap().len(), 1);
}

#[test]
fn the_outcome_goes_to_the_screen_in_camel_case() {
    let json = serde_json::to_string(&OpenOutcome::NeedsPerson {
        step: PersonStep::AcceptBypass,
        tried: true,
        command: None,
    })
    .unwrap();
    assert_eq!(
        json,
        r#"{"outcome":"needsPerson","step":"acceptBypass","tried":true,"command":null}"#
    );
    let asked: OpenRequest = serde_json::from_str(
        r#"{"presetId":"builder","standard":false,"folder":"C:\\x","name":"","message":"kiwi join abc","accepting":["trustFolder","acceptBypass"]}"#,
    )
    .unwrap();
    assert_eq!(
        asked,
        OpenRequest {
            preset_id: "builder".to_owned(),
            standard: false,
            folder: "C:\\x".to_owned(),
            name: String::new(),
            message: "kiwi join abc".to_owned(),
            accepting: vec![PersonStep::TrustFolder, PersonStep::AcceptBypass],
        }
    );
}

#[tokio::test]
async fn a_message_claude_would_run_is_refused_here_too_and_nothing_starts() {
    let preset = builder();
    let (sessions, runner) = opening(CommandResult::success(STARTED));
    for message in ["/rename x", "\n!ls", "- x", "a\u{202E}b"] {
        match open(&sessions, ask(&preset, "b1", message)).await {
            OpenOutcome::Refused { why, .. } => {
                assert_eq!(crate::elo::message_problem(message.trim()), Some(why));
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(started_args(&runner).is_empty());
}
