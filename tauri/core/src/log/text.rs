use crate::sessions::{SessionError, is_home_folder, needs_bypass_accept, needs_trust};
use std::time::Duration;

const PERSON: &str = "‹pessoa›";

pub fn scrub(text: &str, home: &str) -> String {
    let text: Vec<char> = home_relative(text, home).chars().collect();
    let text = replace_people(&text);
    replace_secrets(&text)
}

pub fn home_relative(text: &str, home: &str) -> String {
    let base = home.trim_end_matches(['/', '\\']);
    if base.chars().count() <= 1 {
        return text.to_owned();
    }
    let forms: Vec<Vec<char>> = [
        base.to_owned(),
        base.replace('/', "\\/"),
        base.replace('\\', "\\\\"),
    ]
    .iter()
    .map(|form| form.chars().collect())
    .collect();
    let text: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while let Some(character) = text.get(at) {
        if let Some(form) = forms.iter().find(|form| is_home(&text, at, form)) {
            out.push('~');
            at += form.len();
        } else {
            out.push(*character);
            at += 1;
        }
    }
    out
}

fn is_home(text: &[char], at: usize, base: &[char]) -> bool {
    text.get(at..at + base.len()).is_some_and(|found| {
        found
            .iter()
            .zip(base)
            .all(|(found, wanted)| found.eq_ignore_ascii_case(wanted))
    }) && text.get(at + base.len()).is_none_or(|next| {
        next.is_whitespace() || matches!(next, '/' | '\\' | '"' | '\'') || ends_a_name(*next)
    })
}

pub fn command(executable: &str, arguments: &[String], home: &str) -> String {
    let mut parts = vec![program_name(executable).to_owned()];
    let mut words = 0;
    let mut saw_flag = false;
    let opens = arguments.iter().any(|argument| argument == "--bg");
    for (at, argument) in arguments.iter().enumerate() {
        if opens && at + 1 == arguments.len() && !is_flag(argument) {
            parts.push(format!("‹{}›", argument.chars().count()));
        } else if is_flag(argument) {
            parts.push(match argument.split_once('=') {
                Some((name, _)) => format!("{name}=‹…›"),
                None => argument.clone(),
            });
            saw_flag = true;
        } else if !saw_flag && words < 3 && is_word(argument) {
            parts.push(argument.clone());
            words += 1;
        } else if is_session_id(argument) {
            parts.push(argument.clone());
        } else if is_path(argument) {
            parts.push(home_relative(argument, home));
        } else {
            parts.push(format!("‹{}›", argument.chars().count()));
        }
    }
    parts.join(" ")
}

pub fn program_name(executable: &str) -> &str {
    executable.rsplit(['/', '\\']).next().unwrap_or(executable)
}

pub fn duration(elapsed: Duration) -> String {
    if elapsed < Duration::from_secs(1) {
        return format!("{} ms", (elapsed.as_secs_f64() * 1000.0).round());
    }
    format!("{:.1} s", elapsed.as_secs_f64())
}

pub fn kind(stderr: &str) -> Option<&'static str> {
    first_line(stderr)?;
    let error = SessionError::Failed(stderr.to_owned());
    Some(if needs_bypass_accept(&error) {
        "aviso do modo sem confirmação não aceito"
    } else if is_home_folder(&error) {
        "pasta pessoal, sem confiança guardada"
    } else if needs_trust(&error) {
        "pasta não confiada"
    } else {
        "‹motivo fora do log›"
    })
}

pub fn first_line(text: &str) -> Option<String> {
    let line: String = text
        .lines()
        .find(|line| !line.is_empty())?
        .chars()
        .take(200)
        .collect();
    (!line.trim().is_empty()).then_some(line)
}

const fn ends_a_name(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
        )
}

fn name_after(text: &[char], from: usize) -> Option<usize> {
    let name: Vec<&char> = text
        .get(from..)?
        .iter()
        .take_while(|character| !ends_a_name(**character))
        .collect();
    let spaces = name
        .iter()
        .rev()
        .take_while(|character| character.is_whitespace())
        .count();
    (name.len() > spaces).then_some(from + name.len() - spaces)
}

fn starts_with(text: &[char], at: usize, word: &str) -> bool {
    word.chars().enumerate().all(|(offset, wanted)| {
        text.get(at + offset)
            .is_some_and(|found| found.eq_ignore_ascii_case(&wanted))
    })
}

fn separator(text: &[char], at: usize) -> Option<usize> {
    match (text.get(at)?, text.get(at + 1)) {
        ('/', _) => Some(at + 1),
        ('\\', Some('\\' | '/')) => Some(at + 2),
        ('\\', _) => Some(at + 1),
        _ => None,
    }
}

fn folder_named(text: &[char], at: usize, word: &str) -> Option<usize> {
    let start = separator(text, at)?;
    starts_with(text, start, word)
        .then(|| separator(text, start + word.len()))
        .flatten()
}

fn begins_a_path(text: &[char], at: usize) -> bool {
    at.checked_sub(1)
        .and_then(|before| text.get(before))
        .is_none_or(|before| {
            !before.is_alphanumeric() && !matches!(before, '_' | '-' | '.' | '/' | '\\')
        })
}

fn root_folder_named(text: &[char], at: usize, word: &str) -> Option<usize> {
    let slashes = text
        .get(at..)?
        .iter()
        .take_while(|character| matches!(character, '/' | '\\'))
        .count();
    (slashes > 0 && starts_with(text, at + slashes, word))
        .then(|| separator(text, at + slashes + word.len()))
        .flatten()
}

fn short_name_after(text: &[char], from: usize) -> Option<usize> {
    let length = text
        .get(from..)?
        .iter()
        .take_while(|character| {
            !ends_a_name(**character) && !character.is_whitespace() && **character != '\''
        })
        .count();
    (length > 0).then_some(from + length)
}

fn is_shared(text: &[char], from: usize, end: usize) -> bool {
    end - from == 6 && starts_with(text, from, "shared")
}

fn person_folder(text: &[char], at: usize) -> Option<(usize, usize, bool)> {
    let letter = |at: usize| text.get(at).is_some_and(char::is_ascii_alphabetic);
    if letter(at)
        && text.get(at + 1) == Some(&':')
        && let Some(name) = folder_named(text, at + 2, "users")
    {
        return Some((name, name_after(text, name)?, true));
    }
    if !begins_a_path(text, at) {
        return None;
    }
    let mounted = ["/mnt/", "/cygdrive/", "/"]
        .iter()
        .find(|mount| starts_with(text, at, mount) && letter(at + mount.len()))
        .and_then(|mount| folder_named(text, at + mount.len() + 1, "users"));
    if let Some(name) = mounted {
        return Some((name, name_after(text, name)?, false));
    }
    let users = root_folder_named(text, at, "users");
    let name = users.or_else(|| root_folder_named(text, at, "home"))?;
    let windows = text
        .get(at..name)?
        .iter()
        .all(|character| *character != '/');
    if windows {
        return Some((name, name_after(text, name)?, false));
    }
    let end = short_name_after(text, name)?;
    (users.is_none() || !is_shared(text, name, end)).then_some((name, end, false))
}

fn replace_people(text: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while let Some(character) = text.get(at) {
        match person_folder(text, at) {
            Some((_, end, true)) => {
                out.extend("%USERPROFILE%".chars());
                at = end;
            }
            Some((name, end, false)) => {
                out.extend(text.get(at..name).unwrap_or_default());
                out.extend(PERSON.chars());
                at = end;
            }
            None => {
                out.push(*character);
                at += 1;
            }
        }
    }
    out
}

const fn in_token(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '+' | '/' | '=' | '.')
}

const fn in_piece(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-' | '+' | '=')
}

fn hidden(length: usize) -> String {
    format!("‹{length} caracteres›")
}

fn replace_runs(text: &[char], inside: fn(char) -> bool, replace: fn(&[char]) -> String) -> String {
    let mut out = String::new();
    let mut at = 0;
    while let Some(character) = text.get(at) {
        let length = text
            .get(at..)
            .unwrap_or_default()
            .iter()
            .take_while(|character| inside(**character))
            .count();
        if length >= 20 {
            out.push_str(&replace(text.get(at..at + length).unwrap_or_default()));
            at += length;
        } else if length > 0 {
            out.extend(text.get(at..at + length).unwrap_or_default());
            at += length;
        } else {
            out.push(*character);
            at += 1;
        }
    }
    out
}

fn replace_secrets(text: &[char]) -> String {
    replace_runs(text, in_token, |run| {
        if looks_like_secret(run) {
            return hidden(run.len());
        }
        replace_runs(run, in_piece, |piece| {
            if looks_like_secret(piece) {
                hidden(piece.len())
            } else {
                piece.iter().collect()
            }
        })
    })
}

fn is_signed_token(text: &[char]) -> bool {
    let text: String = text.iter().collect();
    let text = text.strip_suffix('.').unwrap_or(&text);
    let parts: Vec<&str> = text.trim_end_matches('=').split('.').collect();
    parts.len() == 3
        && parts.iter().all(|part| {
            part.len() >= 8
                && part.chars().all(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
                })
        })
}

fn looks_like_secret(text: &[char]) -> bool {
    let whole: String = text.iter().collect();
    if is_session_id(&whole) {
        return false;
    }
    if is_signed_token(text) {
        return true;
    }
    let count = |test: fn(&char) -> bool| text.iter().filter(|character| test(character)).count();
    let digits = count(char::is_ascii_digit);
    let upper = count(char::is_ascii_uppercase);
    let lower = count(char::is_ascii_lowercase);
    if !text.contains(&'/') && !text.contains(&'.') {
        return digits > 0 && upper + lower > 0;
    }
    digits >= 2 && upper >= 3 && lower >= 3 && upper * 5 >= upper + lower
}

fn is_flag(text: &str) -> bool {
    let name = text.split_once('=').map_or(text, |(name, _)| name);
    let name = name
        .strip_prefix("--")
        .or_else(|| name.strip_prefix('-'))
        .unwrap_or_default();
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && name.len() <= 41
        && characters.all(|character| character.is_ascii_alphanumeric() || character == '-')
}

fn is_word(text: &str) -> bool {
    let lower = |part: &str| {
        (2..=16).contains(&part.len())
            && part.chars().all(|character| character.is_ascii_lowercase())
    };
    match text.split_once('-') {
        Some((first, second)) => lower(first) && lower(second),
        None => lower(text),
    }
}

pub fn is_session_id(text: &str) -> bool {
    let groups: Vec<&str> = text.split('-').collect();
    groups.len() == 5
        && groups.iter().zip([8, 4, 4, 4, 12]).all(|(group, length)| {
            group.len() == length
                && group
                    .chars()
                    .all(|character| character.is_ascii_digit() || ('a'..='f').contains(&character))
        })
}

fn is_path(text: &str) -> bool {
    let characters: Vec<char> = text.chars().collect();
    let drive = characters.first().is_some_and(char::is_ascii_alphabetic)
        && starts_with(&characters, 1, ":\\");
    (text.starts_with('/') || text.starts_with("~/") || drive)
        && characters.len() <= 300
        && !text.contains(char::is_whitespace)
        && !text.contains("..")
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{command, duration, first_line, scrub};

    const HOME: &str = "/Users/dev";
    const BASE64: &str = "Qm9yZ2Vz/aW5mT3JtYXRp+b24xMjM0NTY3OA==";
    const JWT: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    const SHORT_BASE64: &str = "aB3dE5/gH7jK9mN1+pQ=";
    const SESSION: &str = "4c86d518-b982-4015-a022-6f47f914e501";

    fn arguments(list: &[&str]) -> Vec<String> {
        list.iter().map(|text| (*text).to_owned()).collect()
    }

    #[test]
    fn the_kind_of_an_error_never_repeats_its_words() {
        for (said, kind) in [
            ("error: bad '1234'", Some("‹motivo fora do log›")),
            ("Workspace not trusted. Run it", Some("pasta não confiada")),
            (
                "--bg with bypassPermissions requires accepting the disclaimer first",
                Some("aviso do modo sem confirmação não aceito"),
            ),
            (" \n", None),
        ] {
            assert_eq!(super::kind(said), kind);
        }
    }

    #[test]
    fn the_cases_shared_with_the_swift_bridge_come_out_the_same() {
        let cases = include_str!("../../../../Tests/shared/log-scrub.tsv");
        let mut checked = 0;
        let mut wrong = Vec::new();
        for line in cases.lines().skip(1).filter(|line| !line.is_empty()) {
            let fields: Vec<&str> = line.split('\t').collect();
            let [home, text, expected] = fields[..] else {
                panic!("linha sem três campos: {line}");
            };
            checked += 1;
            let clean = scrub(text, home);
            if clean != expected {
                wrong.push(format!("{home} | {text} | saiu {clean} | devia {expected}"));
            }
        }
        assert!(checked >= 20, "só {checked} casos lidos");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_command_keeps_its_shape_and_loses_every_value() {
        let invite = "kiwi join mac-win-sync-code --token abcdef0123456789abcdef0123456789";
        assert_eq!(
            command(
                "/opt/homebrew/bin/kiwi",
                &arguments(&[
                    "seat",
                    "bind",
                    "--harness",
                    "claude",
                    "--session",
                    SESSION,
                    invite
                ]),
                HOME
            ),
            format!(
                "kiwi seat bind --harness ‹6› --session {SESSION} ‹{}›",
                invite.chars().count()
            )
        );
        assert_eq!(
            command(
                "/usr/bin/ssh",
                &arguments(&[
                    "windows",
                    "powershell",
                    "-EncodedCommand",
                    "SQBuAHYAbwBrAGUA"
                ]),
                HOME
            ),
            "ssh windows powershell -EncodedCommand ‹16›"
        );
        assert_eq!(
            command(
                "/usr/bin/git",
                &arguments(&["-C", "/Users/dev/code/side-project", "status"]),
                HOME
            ),
            "git -C ~/code/side-project ‹6›"
        );
        assert_eq!(
            command(
                "/opt/claude",
                &arguments(&["--name=segredo-do-convite"]),
                HOME
            ),
            "claude --name=‹…›"
        );
    }

    #[test]
    fn a_windows_command_keeps_only_the_program_name_and_the_folder() {
        assert_eq!(
            command(
                "C:\\Users\\dev\\.local\\bin\\claude.exe",
                &arguments(&["--bg", "--name", "side-project-b1", "diga oi pro canal"]),
                "C:\\Users\\dev"
            ),
            "claude.exe --bg --name ‹15› ‹17›"
        );
        assert_eq!(
            command(
                "git",
                &arguments(&["-C", "C:\\Users\\dev\\code\\side-project", "status"]),
                "C:\\Users\\dev"
            ),
            "git -C ~\\code\\side-project ‹6›"
        );
    }

    #[test]
    fn folders_of_people_lose_the_name() {
        assert_eq!(
            scrub(
                "em /Users/dev/code e C:\\Users\\dev\\code e /Users/outra/x e /home/dev/y",
                HOME
            ),
            "em ~/code e %USERPROFILE%\\code e /Users/‹pessoa›/x e /home/‹pessoa›/y"
        );
        assert_eq!(
            scrub(
                "em C:\\Users\\dev\\code e C:\\Users\\outra\\x",
                "C:\\Users\\dev"
            ),
            "em ~\\code e %USERPROFILE%\\x"
        );
    }

    #[test]
    fn the_windows_user_never_stays_whatever_the_case_the_slash_or_the_spaces() {
        let home = "C:\\Users\\Dev Test";
        for (text, expected) in [
            ("abriu c:\\users\\dev test\\code\\app", "abriu ~\\code\\app"),
            ("abriu C:\\USERS\\DEV TEST", "abriu ~"),
            ("abriu C:\\Users\\Dev Testing\\x", "abriu %USERPROFILE%\\x"),
            (
                "abriu C:\\Users\\Outra Pessoa\\code",
                "abriu %USERPROFILE%\\code",
            ),
            ("abriu D:\\Users\\outra pessoa", "abriu %USERPROFILE%"),
            (
                "abriu C:\\USERS\\DEVTEST\\code",
                "abriu %USERPROFILE%\\code",
            ),
            ("abriu C:/Users/Dev Test/code", "abriu %USERPROFILE%/code"),
            (
                "abriu /mnt/c/Users/Dev Test/code",
                "abriu /mnt/c/Users/‹pessoa›/code",
            ),
            (
                "{\"cwd\":\"C:\\\\Users\\\\devtest\\\\code\"}",
                "{\"cwd\":\"%USERPROFILE%\\\\code\"}",
            ),
            (
                "erro em \"C:\\Users\\Dev Test\" agora",
                "erro em \"~\" agora",
            ),
            (
                "{\"cwd\":\"C:\\\\Users\\\\Dev Test\\\\code\"}",
                "{\"cwd\":\"~\\\\code\"}",
            ),
            ("em C:\\Users\\O'Brien\\x", "em %USERPROFILE%\\x"),
            (
                "falhou: C:\\Users\\Outra Pessoa: acesso negado",
                "falhou: %USERPROFILE%: acesso negado",
            ),
        ] {
            let clean = scrub(text, home);
            assert_eq!(clean, expected);
            let lower = clean.replace("‹pessoa›", "").to_lowercase();
            for name in ["dev", "test", "outra", "pessoa"] {
                assert!(!lower.contains(name), "{clean}");
            }
        }
        assert_eq!(
            command(
                "c:\\users\\dev test\\.local\\bin\\claude.exe",
                &arguments(&[
                    "--add-dir",
                    "c:\\users\\devtest\\code",
                    "c:\\users\\dev test\\code"
                ]),
                home
            ),
            "claude.exe --add-dir c:\\users\\devtest\\code ‹22›"
        );
        assert_eq!(
            scrub("claude.exe --add-dir c:\\users\\devtest\\code ‹22›", home),
            "claude.exe --add-dir %USERPROFILE%\\code ‹22›"
        );
    }

    #[test]
    fn a_folder_of_a_person_goes_even_escaped_in_json_in_another_case_or_with_spaces() {
        for (text, expected) in [
            (
                "{\"cwd\":\"\\/Users\\/dev\\/code\\/app\"}",
                "{\"cwd\":\"~\\/code\\/app\"}",
            ),
            (
                "{\"cwd\":\"\\/Users\\/outra\\/code\"}",
                "{\"cwd\":\"\\/Users\\/‹pessoa›\\/code\"}",
            ),
            (
                "{\"cwd\":\"C:\\\\Users\\\\outra\\\\code\"}",
                "{\"cwd\":\"%USERPROFILE%\\\\code\"}",
            ),
            ("em /USERS/outra/code", "em /USERS/‹pessoa›/code"),
            ("em C:\\USERS\\OUTRA\\code", "em %USERPROFILE%\\code"),
            (
                "em /Users/Outra Pessoa/code",
                "em /Users/‹pessoa› Pessoa/code",
            ),
            (
                "em /home/outra pessoa/code",
                "em /home/‹pessoa› pessoa/code",
            ),
            (
                "não achei /Users/outra e depois deu erro 42",
                "não achei /Users/‹pessoa› e depois deu erro 42",
            ),
            (
                "em \\Users\\Outra Pessoa\\code",
                "em \\Users\\‹pessoa›\\code",
            ),
            (
                "em file:///Users/outra/x.txt",
                "em file:///Users/‹pessoa›/x.txt",
            ),
            ("em '/Users/outra' e parou", "em '/Users/‹pessoa›' e parou"),
            (
                "falhou: /Users/outra: sem acesso",
                "falhou: /Users/‹pessoa›: sem acesso",
            ),
        ] {
            let clean = scrub(text, HOME);
            assert_eq!(clean, expected);
            let lower = clean.to_lowercase();
            assert!(
                !lower.contains("outra") && !lower.contains("dev"),
                "{clean}"
            );
        }
    }

    #[test]
    fn the_windows_disk_seen_from_wsl_git_bash_or_cygwin_is_a_windows_folder() {
        for (text, expected) in [
            (
                "falhou em /c/Users/outra/code",
                "falhou em /c/Users/‹pessoa›/code",
            ),
            ("/c/Users/Outra Pessoa/x", "/c/Users/‹pessoa›/x"),
            ("/cygdrive/c/Users/outra/x", "/cygdrive/c/Users/‹pessoa›/x"),
            ("/mnt/d/USERS/Outra O'Pessoa/x", "/mnt/d/USERS/‹pessoa›/x"),
            ("em src/c/Users/x", "em src/c/Users/x"),
            ("em lib/mnt/c/Users/x", "em lib/mnt/c/Users/x"),
            ("em /cd/Users/x", "em /cd/Users/x"),
        ] {
            assert_eq!(scrub(text, HOME), expected);
        }
    }

    #[test]
    fn the_shared_folder_of_the_mac_is_nobody() {
        for text in [
            "espelho em /Users/Shared/kiwibridge/mirrors",
            "espelho em /Users/Shared",
            "{\"f\":\"\\/Users\\/Shared\\/x\"}",
        ] {
            assert_eq!(scrub(text, HOME), text);
        }
        assert_eq!(scrub("em /Users/Sharedx/y", HOME), "em /Users/‹pessoa›/y");
        assert_eq!(scrub("em /home/Shared/y", HOME), "em /home/‹pessoa›/y");
        assert_eq!(
            scrub("em C:\\Users\\Shared\\y", HOME),
            "em %USERPROFILE%\\y"
        );
    }

    #[test]
    fn a_folder_called_users_or_home_inside_a_project_is_not_a_person() {
        for text in [
            "em src/users/model.rs",
            "em C:\\code\\users\\list.txt",
            "em ~/code/side-project/home/index.html",
            "em app.users/x",
        ] {
            assert_eq!(scrub(text, HOME), text);
        }
    }

    #[test]
    fn a_name_that_only_starts_like_the_persons_folder_is_another_person() {
        assert_eq!(scrub("em /Users/developer/x", HOME), "em /Users/‹pessoa›/x");
        assert_eq!(scrub("em /Users/dev e /Users/dev/x", HOME), "em ~ e ~/x");
    }

    #[test]
    fn a_token_goes_as_one_block() {
        let with_token = format!("token={BASE64}");
        let with_bearer = format!("Bearer {JWT}.");
        for secret in [
            BASE64,
            JWT,
            SHORT_BASE64,
            with_token.as_str(),
            with_bearer.as_str(),
        ] {
            let text = scrub(&format!("o kiwi disse: {secret} e parou"), HOME);
            for piece in ["Qm9y", "eyJ", "aB3d", "aW5m", "dBjf", "gH7j"] {
                assert!(!text.contains(piece), "{text}");
            }
            assert!(
                text.starts_with("o kiwi disse: ") && text.ends_with(" e parou"),
                "{text}"
            );
        }
    }

    #[test]
    fn paths_names_and_session_ids_stay() {
        for text in [
            "~/code/side-project/Sources/BridgeCore/BridgeLog.swift",
            "/private/tmp/kb-r-12/notes2024.txt",
            SESSION,
            "git bundle T3177-filtro no Windows",
            "kiwibridge-demo/stay-here.json",
            "status do Windows → 0 em 846 ms",
            "C:\\code\\side-project\\README.md",
            "arquivo no Windows: info ~/code/work/web-server/.claude/x1.json",
            "mac-win-sync-code personal-projects 4c86d518-b982-4015-a022-6f47f914e501",
        ] {
            assert_eq!(scrub(text, HOME), text);
        }
    }

    #[test]
    fn a_lowercase_token_stuck_to_a_dot_or_a_slash_still_goes() {
        for (text, expected) in [
            (
                "recusado o token 3f9ac2e1b7d04a5e9c8f1b2a3d4e5f60.",
                "recusado o token ‹32 caracteres›.",
            ),
            (
                "GET https://host/api/seat/3f9ac2e1b7d04a5e9c8f1b2a3d4e5f60 falhou",
                "GET https://host/api/seat/‹32 caracteres› falhou",
            ),
            (
                "token kq7zx2lm9pw4rt8vb3nc4hd/aa venceu",
                "token ‹23 caracteres›/aa venceu",
            ),
            (
                "o token 3f9ac2e1b7d04a5e9c8f1b2a3d4e5f60 venceu",
                "o token ‹32 caracteres› venceu",
            ),
            (
                "token Qm9yZ2VzaWxvcmVuYXRpdmFkZWJ/AbCdEf venceu",
                "token ‹34 caracteres› venceu",
            ),
        ] {
            assert_eq!(scrub(text, HOME), expected);
        }
    }

    #[test]
    fn time_is_short_and_an_error_gives_only_its_first_line() {
        assert_eq!(duration(Duration::from_millis(846)), "846 ms");
        assert_eq!(duration(Duration::from_millis(2340)), "2.3 s");
        assert_eq!(
            first_line("\n  boom: quebrou\nmais").as_deref(),
            Some("  boom: quebrou")
        );
        assert_eq!(first_line("  \n"), None);
        assert_eq!(
            first_line(&"x".repeat(500)).map(|line| line.len()),
            Some(200)
        );
    }
}
