#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

#[test]
fn without_the_system_certificates_it_says_what_to_install_and_still_opens() {
    let folder = std::env::temp_dir().join(format!("kb-no-trust-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut opened = Command::new(env!("CARGO_BIN_EXE_bridge-host"))
        .arg("--weigh")
        .env("HOME", &folder)
        .env("XDG_DATA_HOME", folder.join("data"))
        .env("SSL_CERT_FILE", "/dev/null")
        .env_remove("SSL_CERT_DIR")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = Vec::new();
    for line in BufReader::new(opened.stderr.take().unwrap()).lines() {
        said.push(line.unwrap());
        if said.last().is_some_and(|line| line.ends_with("aberto.")) {
            break;
        }
    }
    drop(opened.stdin.take());
    opened.kill().unwrap();
    opened.wait().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(
        said.iter().any(|line| line.contains("ca-certificates")),
        "{said:?}"
    );
    assert!(
        said.iter().any(|line| line.ends_with("aberto.")),
        "{said:?}"
    );
}
