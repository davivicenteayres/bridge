#![cfg(target_os = "linux")]

use std::process::{Command, Stdio};

#[test]
fn without_the_system_certificates_it_says_what_to_install_and_does_not_open() {
    let folder = std::env::temp_dir().join(format!("kb-no-trust-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let opened = Command::new(env!("CARGO_BIN_EXE_bridge-host"))
        .arg("--weigh")
        .env("HOME", &folder)
        .env("XDG_DATA_HOME", folder.join("data"))
        .env("SSL_CERT_FILE", "/dev/null")
        .env_remove("SSL_CERT_DIR")
        .stdin(Stdio::null())
        .output();
    std::fs::remove_dir_all(&folder).unwrap();
    let opened = opened.unwrap();
    let said = String::from_utf8(opened.stderr).unwrap();
    assert!(said.contains("ca-certificates"), "{said}");
    assert_eq!(opened.status.code(), Some(1), "{said}");
}
