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
    text.replace(base, "~")
}

pub fn command(executable: &str, arguments: &[String], home: &str) -> String {
    let mut parts = vec![program_name(executable).to_owned()];
    let mut words = 0;
    let mut saw_flag = false;
    for argument in arguments {
        if is_flag(argument) {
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

pub fn first_line(text: &str) -> Option<String> {
    let line: String = text
        .lines()
        .find(|line| !line.is_empty())?
        .chars()
        .take(200)
        .collect();
    (!line.trim().is_empty()).then_some(line)
}

fn ends_a_name(character: char) -> bool {
    character.is_whitespace() || matches!(character, '/' | '\\' | '"' | '\'')
}

fn name_after(text: &[char], from: usize) -> Option<usize> {
    let length = text
        .get(from..)?
        .iter()
        .take_while(|character| !ends_a_name(**character))
        .count();
    (length > 0).then_some(from + length)
}

fn starts_with(text: &[char], at: usize, word: &str) -> bool {
    word.chars()
        .enumerate()
        .all(|(offset, wanted)| text.get(at + offset).is_some_and(|found| *found == wanted))
}

fn users_folder(text: &[char], at: usize, slash: char) -> Option<usize> {
    let first = *text.get(at + 1)?;
    let fits = *text.get(at)? == slash
        && (first == 'U' || first == 'u')
        && starts_with(text, at + 2, "sers")
        && *text.get(at + 6)? == slash;
    fits.then_some(at + 7)
}

fn person_folder(text: &[char], at: usize) -> Option<(usize, String)> {
    let drive = text.get(at).is_some_and(char::is_ascii_alphabetic)
        && text.get(at + 1).is_some_and(|character| *character == ':');
    if drive && let Some(name) = users_folder(text, at + 2, '\\') {
        return Some((name_after(text, name)?, "%USERPROFILE%".to_owned()));
    }
    if let Some(name) = users_folder(text, at, '/') {
        return Some((name_after(text, name)?, format!("/Users/{PERSON}")));
    }
    if starts_with(text, at, "/home/") {
        return Some((name_after(text, at + 6)?, format!("/home/{PERSON}")));
    }
    None
}

fn replace_people(text: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while let Some(character) = text.get(at) {
        if let Some((end, with)) = person_folder(text, at) {
            out.extend(with.chars());
            at = end;
        } else {
            out.push(*character);
            at += 1;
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
