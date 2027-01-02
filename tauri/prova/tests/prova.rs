#[cfg(test)]
mod tests {
    use std::io::Write as _;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output, Stdio};

    use serde_json::Value;

    const FAKE: &str = env!("CARGO_BIN_EXE_fake-claude");
    const PROVA: &str = env!("CARGO_BIN_EXE_kb-prova");
    const ASKS: &str = env!("CARGO_BIN_EXE_kb-asks");

    #[test]
    fn what_opens_and_kills_the_real_claude_refuses_outside_the_ci() {
        for arguments in [
            vec!["--claude", FAKE],
            vec!["--wake", "0a1b2c3d-0000-4000-8000-000000000000", FAKE],
        ] {
            let out = Command::new(ASKS)
                .args(&arguments)
                .env_remove("GITHUB_ACTIONS")
                .env("CLAUDE_CONFIG_DIR", std::env::temp_dir().join("kb-nada"))
                .output()
                .unwrap();
            let why = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && why.contains("só corre no CI"),
                "{arguments:?}: {why}"
            );
        }
    }

    struct World(PathBuf);

    impl World {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("kb-prova-{name}-{}", std::process::id()));
            std::fs::remove_dir_all(&root).ok();
            std::fs::create_dir_all(root.join("alheio")).unwrap();
            std::fs::write(root.join("kb-prova.txt"), "teste").unwrap();
            Self(root)
        }

        fn claude(&self, arguments: &[&str]) -> Output {
            self.claude_in(&self.0.join("alheio"), arguments)
        }

        fn claude_in(&self, folder: &Path, arguments: &[&str]) -> Output {
            let mut child = Command::new(FAKE)
                .args(arguments)
                .current_dir(folder)
                .env("KB_FAKE_CLAUDE_HOME", self.0.join("home"))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            child.stdin.take().unwrap().write_all(b"\n").unwrap();
            child.wait_with_output().unwrap()
        }

        fn trust_in(&self, folder: &Path) {
            let answered = self.claude_in(folder, &["--settings", "{}"]);
            assert!(answered.status.success());
        }

        fn agents(&self) -> Vec<Value> {
            let listed = self.claude(&["agents", "--json", "--all"]);
            serde_json::from_slice(&listed.stdout).unwrap()
        }

        fn prova(&self, version: &str) -> (bool, String) {
            self.prova_with(version, None)
        }

        fn prova_with(&self, version: &str, only_mode: Option<&str>) -> (bool, String) {
            let ran = Command::new(PROVA)
                .envs(only_mode.map(|mode| ("KB_FAKE_CLAUDE_ONLY_MODE", mode)))
                .args(["--data", self.0.to_str().unwrap(), "--fake", FAKE])
                .env("KB_FAKE_CLAUDE_VERSION", version)
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&ran.stdout).into_owned();
            print!("{said}{}", String::from_utf8_lossy(&ran.stderr));
            (ran.status.success(), said)
        }
    }

    impl Drop for World {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    fn open_someone_elses(world: &World, message: &str) -> Value {
        world.trust_in(&world.0.join("alheio"));
        let opened = world.claude(&["--bg", "--name", "da-pessoa", message]);
        assert!(
            opened.status.success(),
            "{}",
            String::from_utf8_lossy(&opened.stderr)
        );
        world.agents().remove(0)
    }

    #[test]
    fn the_whole_route_passes_and_leaves_the_other_agent_as_it_was() {
        let world = World::new("inteira");
        let other = open_someone_elses(&world, "[kb:ocupado]");
        let (passed, said) = world.prova("2.1.358");
        assert!(passed, "{said}");
        assert!(said.contains("ok     recusar um agente que não é da prova"));
        assert_eq!(
            said.contains("ok     arquivo de fora com o hook a falhar: pede"),
            cfg!(windows)
        );
        assert_eq!(world.agents(), [other]);
        assert!(!world.0.join("home").join("Bridge").exists());
    }

    #[test]
    fn an_agent_in_the_test_folder_or_another_proof_running_opens_nothing() {
        let world = World::new("alheio-na-pasta");
        let inside = world.0.join("home").join("Bridge");
        std::fs::create_dir_all(&inside).unwrap();
        world.trust_in(&inside);
        assert!(
            world
                .claude_in(&inside, &["--bg", "--name", "da-pessoa", "oi"])
                .status
                .success()
        );
        let other = world.agents();
        let (passed, said) = world.prova("2.1.358");
        assert!(
            !passed && said.contains("há um agente que esta prova não abriu"),
            "{said}"
        );
        assert!(said.contains("nada foi aberto"));

        let lock = std::fs::File::create(world.0.join("prova.lock")).unwrap();
        lock.lock().unwrap();
        let (passed, said) = world.prova("2.1.358");
        assert!(
            !passed && said.contains("há outra prova a correr"),
            "{said}"
        );
        assert!(said.contains("nada foi aberto"));
        assert_eq!(world.agents(), other);
    }

    #[test]
    fn a_computer_in_auto_mode_does_not_change_the_proof() {
        let world = World::new("auto");
        let claude = world.0.join("home").join(".claude");
        std::fs::create_dir_all(&claude).unwrap();
        std::fs::write(
            claude.join("settings.json"),
            r#"{"permissions":{"defaultMode":"auto"}}"#,
        )
        .unwrap();
        let (passed, said) = world.prova("2.1.358");
        assert!(passed, "{said}");
    }

    #[test]
    fn an_agent_that_reads_without_asking_fails_at_once_and_the_rest_still_runs() {
        let world = World::new("sem-pedir");
        let started = std::time::Instant::now();
        let (passed, said) = world.prova_with("2.1.358", Some("auto"));
        assert!(!passed);
        assert!(said.contains("caixinha desligada: pede"), "{said}");
        assert!(said.contains("): leu sem pedir"), "{said}");
        assert!(
            said.contains("ok     as mensagens não estão no log"),
            "{said}"
        );
        assert!(started.elapsed().as_secs() < 60, "{said}");
        assert_eq!(world.agents(), [] as [Value; 0]);
    }

    #[cfg(windows)]
    #[test]
    fn a_failed_step_does_not_hide_the_next_and_closes_what_it_opened() {
        let world = World::new("falha");
        let (passed, said) = world.prova("2.1.200");
        assert!(!passed);
        assert!(
            said.contains("FALHOU arquivo de fora com a caixinha ligada: lê"),
            "{said}"
        );
        assert!(said.contains("ok     arquivo de fora com o hook a falhar: pede"));
        assert!(said.contains("ok     fechar só o que a prova abriu"));
        assert_eq!(world.agents(), [] as [Value; 0]);
    }

    #[test]
    fn a_folder_with_other_things_is_refused() {
        let world = World::new("ocupada");
        std::fs::remove_file(world.0.join("kb-prova.txt")).unwrap();
        let (passed, said) = world.prova("2.1.358");
        assert!(!passed && said.is_empty(), "{said}");
        assert!(!world.0.join("log").exists());
    }

    #[test]
    fn it_asks_for_a_folder_and_for_one_claude() {
        let folder = std::env::temp_dir().join("kb-prova-nunca");
        let folder = folder.to_str().unwrap();
        for arguments in [
            &["--fake", FAKE][..],
            &["--data", folder],
            &["--data", folder, "--real", "--fake", FAKE],
            &["--data", "relativa", "--fake", FAKE],
            &["--data", folder, "--real", "--any"],
        ] {
            let ran = Command::new(PROVA).args(arguments).output().unwrap();
            assert_eq!(ran.status.code(), Some(2), "{arguments:?}");
        }
        assert!(!Path::new(folder).exists());
    }
}
