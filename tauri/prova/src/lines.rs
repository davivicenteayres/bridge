use std::io::Write as _;
use std::path::PathBuf;
use std::time::Instant;

pub type Step<T = ()> = Result<T, String>;

pub struct Lines {
    pub failed: bool,
    started: Instant,
    file: Option<PathBuf>,
}

impl Lines {
    pub fn new(file: Option<PathBuf>) -> Self {
        Self {
            failed: false,
            started: Instant::now(),
            file,
        }
    }

    fn write(&mut self, line: &str) {
        let Some(file) = &self.file else {
            println!("{line}");
            return;
        };
        let wrote = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
            .and_then(|mut file| writeln!(file, "{line}"));
        if let Err(error) = wrote {
            self.failed = true;
            eprintln!("kb-prova: não gravei o resultado: {error}");
        }
    }

    pub fn say(&mut self, what: &str, since: Instant, result: &Step) -> bool {
        let took = since.elapsed().as_secs_f64();
        match result {
            Ok(()) => self.write(&format!("ok     {what} ({took:.1} s)")),
            Err(why) => {
                self.failed = true;
                self.write(&format!("FALHOU {what} ({took:.1} s): {why}"));
            }
        }
        result.is_ok()
    }

    pub fn end(mut self) -> bool {
        let all = self.started.elapsed().as_secs_f64();
        self.write(&format!("{all:.1} s ao todo"));
        !self.failed
    }
}

macro_rules! steps {
    ($lines:ident, $($what:literal => $step:expr),+ $(,)?) => {
        'steps: {
            $(
                let since = std::time::Instant::now();
                let result: $crate::lines::Step = $step.await;
                if !$lines.say($what, since, &result) {
                    break 'steps;
                }
            )+
        }
    };
}

pub(crate) use steps;
