//! What a person is told when git cannot be asked about a branch name (`worktree::says_yes_within`): the line of why, and never a refusal of a name that git did not read. Real git, in a
//! folder of its own; the slow one is git running an alias that sleeps, ended when the time given is up.

use super::*;
use crate::testkit::scratch::Scratch;

/// A folder that git takes for a repository: `init` alone, with nothing in it.
fn a_repository(name: &str) -> Option<(Scratch, PathBuf)> {
    let scratch = Scratch::new(&format!("says-yes-{name}"));
    let top = scratch.create().join("app");
    fs::create_dir_all(&top).unwrap();
    let init = run(&top, &["init", "-q"], Duration::from_secs(60)).ok()?;
    init.ok.then_some((scratch, top))
}

#[test]
fn a_question_git_answers_is_a_yes_or_a_no_and_one_it_does_not_answer_in_time_is_neither() {
    let Some((_scratch, top)) = a_repository("answers") else {
        println!("SKIPPED: git cannot make a repository here");
        return;
    };
    let patience = crate::testkit::slack_for(Duration::from_secs(60));
    assert_eq!(says_yes_within(&top, &["check-ref-format", "refs/heads/cursio/fine"], patience), Ok(true), "a name that git takes is a yes");
    assert_eq!(says_yes_within(&top, &["check-ref-format", "refs/heads/not..fine"], patience), Ok(false), "a name that git refuses is a no");
    #[cfg(unix)]
    {
        // `slow` is an alias that runs a shell that sleeps for a minute: git answers nothing until it is ended, which is `patience` after it began.
        let began = Instant::now();
        let short = Duration::from_millis(300);
        let told = says_yes_within(&top, &["-c", "alias.slow=!sleep 60", "slow"], short);
        let took = began.elapsed();
        match told {
            Err(words) => assert!(words.starts_with("git did not answer in "), "what a person is told: {words}"),
            other => panic!("a git that did not answer in time was taken for an answer: {other:?}"),
        }
        assert!(took >= short, "git was given up on after {took:?}, before the time it was given");
        assert!(took < crate::testkit::slack_below(Duration::from_secs(30), Duration::from_secs(60)), "git was waited for {took:?}, which is not what the time it was given says");
    }
}
