use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;
use tokio::time::timeout;

const LONGEST: Duration = Duration::from_secs(3);
const ADMINS: [&str; 5] = ["sudo", "wheel", "admin", "google-sudoers", "root"];

async fn said(program: &str, words: &[&str]) -> Option<String> {
    let mut asked = Command::new(program);
    asked
        .args(words)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let told = timeout(LONGEST, asked.output()).await.ok()?.ok()?;
    told.status
        .success()
        .then(|| String::from_utf8_lossy(&told.stdout).into_owned())
}

fn may_be_admin(groups: &str) -> bool {
    groups.split_whitespace().any(|one| ADMINS.contains(&one))
}

fn runs_all_freely(listed: &str) -> bool {
    let mut is_free = false;
    for line in listed.lines().map(str::trim) {
        let Some((whom, orders)) = line.strip_prefix('(').and_then(|it| it.split_once(')')) else {
            continue;
        };
        let users = whom.split(':').next().unwrap_or_default();
        if !users
            .split(',')
            .any(|it| matches!(it.trim(), "ALL" | "root"))
        {
            continue;
        }
        let mut asks_nothing = false;
        for order in orders.split(',') {
            let mut order = order.trim();
            while let Some((tag, rest)) = order.split_once(':')
                && !tag.is_empty()
                && tag.chars().all(|it| it.is_ascii_uppercase() || it == '_')
            {
                match tag {
                    "NOPASSWD" => asks_nothing = true,
                    "PASSWD" => asks_nothing = false,
                    _ => {}
                }
                order = rest.trim();
            }
            if order == "ALL" {
                is_free = asks_nothing;
            }
        }
    }
    is_free
}

pub async fn has_free_sudo() -> bool {
    let Some(groups) = said("/usr/bin/id", &["-nG"]).await else {
        return false;
    };
    may_be_admin(&groups)
        && said("/usr/bin/sudo", &["-k", "-n", "-l"])
            .await
            .is_some_and(|it| runs_all_freely(&it))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "Matching Defaults entries for dev on box:\n    env_reset, mail_badpass,\n    secure_path=/usr/local/sbin\\:/usr/local/bin\n\nUser dev may run the following commands on box:\n";

    #[test]
    fn only_the_whole_machine_with_no_password_is_told() {
        for (rules, wants) in [
            ("    (ALL : ALL) ALL\n    (ALL) NOPASSWD: ALL\n", true),
            ("    (ALL) NOPASSWD: ALL\n", true),
            ("    (root) NOPASSWD: SETENV: ALL\n", true),
            ("    (ALL) NOPASSWD: /usr/bin/apt, ALL\n", true),
            ("    (ALL : ALL) ALL\n", false),
            ("    (ALL) NOPASSWD: /usr/bin/apt\n", false),
            ("    (ALL) NOPASSWD: /usr/bin/apt, PASSWD: ALL\n", false),
            ("    (ALL) NOPASSWD: ALL\n    (ALL : ALL) ALL\n", false),
            ("    (postgres) NOPASSWD: ALL\n", false),
            ("", false),
        ] {
            assert_eq!(runs_all_freely(&format!("{HEAD}{rules}")), wants, "{rules}");
        }
        assert!(!runs_all_freely("sudo: a password is required"));
    }

    #[test]
    fn who_is_in_no_admin_group_is_never_asked_about() {
        assert!(may_be_admin("dev adm sudo docker\n"));
        assert!(may_be_admin("ec2-user adm wheel\n"));
        assert!(!may_be_admin("dev docker sudoers-read\n"));
        assert!(!may_be_admin(""));
    }

    #[tokio::test]
    async fn a_program_that_hangs_fails_or_is_missing_says_nothing() {
        let since = std::time::Instant::now();
        assert_eq!(said("/bin/sleep", &["30"]).await, None);
        assert!(since.elapsed() < Duration::from_secs(10));
        assert_eq!(said("/usr/bin/false", &[]).await, None);
        assert_eq!(said("/nowhere/sudo", &[]).await, None);
    }
}
