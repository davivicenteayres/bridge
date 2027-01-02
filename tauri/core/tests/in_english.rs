use std::time::Duration;

use bridge_core::language::{self, Language};
use bridge_core::log::place::open_outcome;
use bridge_core::{CommandRequest, CommandResult, CommandRunner, Computer, ProcessRunner};

#[tokio::test]
async fn what_goes_wrong_is_told_in_english_and_says_what_to_do() {
    language::speak(Language::En);

    let opened = open_outcome(Computer::Windows, &CommandResult::failure(-1, "não achei"));
    assert_eq!(
        opened,
        Err(
            "Bridge couldn't open the log folder. Open it in File Explorer: the path is shown above."
                .to_owned()
        )
    );

    let missing = "nao-existe-este-programa";
    let request = CommandRequest::new(missing, ["x"], Duration::from_secs(5));
    let result = ProcessRunner.run(request).await;
    assert_eq!(
        result.stderr,
        "Bridge couldn't open nao-existe-este-programa. Check that it's installed on this computer"
    );

    let request = CommandRequest::new(missing, ["x"], Duration::from_secs(5))
        .in_folder("/nao/existe/esta/pasta");
    let result = ProcessRunner.run(request).await;
    assert_eq!(
        result.stderr,
        "The folder /nao/existe/esta/pasta doesn't exist on that computer."
    );
}
