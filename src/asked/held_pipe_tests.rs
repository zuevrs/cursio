//! A program that has said its sessions and ended is not waited for until the helper that it left running ends too: the helper has the program's output and its errors
//! open, and what was printed comes back when the program is over. The stand-in is a shell of the test's own and a `sleep` that it leaves behind; no agent is started.

#[cfg(unix)]
use super::*;

#[cfg(unix)]
#[test]
fn a_helper_that_holds_the_pipes_open_after_the_program_has_answered_does_not_hold_the_answer() {
    let began = Instant::now();
    // The shell prints one session and ends at once. The sleep that it starts has the same pipes and keeps them for far longer than the answer is waited for.
    let mut command = Command::new("sh");
    command.arg("-c").arg(r#"echo '[{"sessionId":"s1","cwd":"/work/app","resume":"session/resume"}]'; sleep 12 &"#);
    let said = ask_with(command, Duration::from_secs(60)).expect("an answer");
    assert_eq!(said.len(), 1, "what was printed before the program ended is the answer: {said:?}");
    assert!(
        began.elapsed() < crate::testkit::slack_below(Duration::from_secs(8), Duration::from_secs(12)),
        "the pipes were waited for to their end: {:?}",
        began.elapsed()
    );
}
