//! The Check of an agent that a launcher starts (`npx -y`, `bunx`, `pnpx`, `uvx`, `pipx`: `asked::fetches`) is given the wait that a Thread
//! gives the same agent (`acp::FETCHING_START_WITHIN`). The launcher asks the registry and downloads what it runs before the agent can say
//! hello, and the first Check after a release took longer than the 15 s of `HANDSHAKE_WITHIN`: an agent that was fine was said not to have
//! answered (b106). When even that is not enough, the Check says what usually holds it up, in the words that a Thread says it in. Every
//! other program keeps its 15 s and its old line. None of these tests waits for the long time: the length is read off the `Launch`, and the
//! line is made from a program that hangs and a talk that is given a limit of its own.

use super::*;
#[cfg(unix)]
use std::cell::RefCell;

#[cfg(unix)]
fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-catalogue-launcher-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A program of a test's own: a shell script, never an agent, staged by an atomic rename (`testkit::stage`).
#[cfg(unix)]
fn program(dir: &Path, name: &str, body: &str) -> PathBuf {
    crate::testkit::stage::executable(&dir.join(name), format!("#!/bin/sh\n{body}\n"))
}

/// An agent of the person's own that is run by `command` with the words of an adapter.
fn entry_of(command: &str) -> Entry {
    let own = AcpAgentConfig { name: "Stand-in".into(), command: command.into(), args: vec!["-y".into(), "an-adapter".into()], env: Vec::new(), cwd: None };
    from_config(&own).unwrap()
}

#[cfg(unix)]
const LAUNCHERS: [&str; 5] = ["npx", "bunx", "pnpx", "uvx", "pipx"];
/// Programs that are not launchers, near enough to one to show that it is the name that counts: another runner, a name that begins like one,
/// one that ends like one, and an agent's own.
#[cfg(unix)]
const OTHERS: [&str; 5] = ["cursiox", "npm", "node", "npx-cli", "agent"];

/// What the Check says of a launcher that said nothing (`Reply::Silent`) in the wait it was given: the words of a Thread's launcher
/// (`acp::tests::launcher_start` has them as the engine says them), here with no button to press, for the row has Check.
#[cfg(unix)]
fn held_up(name: &str, registry: &str) -> String {
    format!(
        "`{name}` did not start the agent in 2m: a slow or missing network is the usual cause. It asks {registry} when it starts and downloads a new release first."
    )
}

#[cfg(unix)]
#[test]
fn a_launcher_has_the_wait_of_a_session_and_any_other_program_has_fifteen_seconds() {
    let dir = temp("within");
    let dirs = vec![dir.clone()];
    for name in LAUNCHERS.iter().chain(&OTHERS) {
        program(&dir, name, "exit 0");
    }
    assert_eq!(HANDSHAKE_WITHIN, Duration::from_secs(15), "the other catalogue limits are not the matter");
    assert!(crate::acp::FETCHING_START_WITHIN > HANDSHAKE_WITHIN, "else the pins below say nothing");
    for name in LAUNCHERS {
        // By its name, and by a path to it: the program that is named is what counts.
        let by_path = dir.join(name).display().to_string();
        for command in [name, by_path.as_str()] {
            let launch = launch_of(&entry_of(command), &dirs, &HashSet::new()).unwrap();
            assert_eq!(launch.within(), crate::acp::FETCHING_START_WITHIN, "{command}: the wait that a session gives it, from the one constant");
            assert_eq!(launch.launcher.as_deref(), Some(command));
        }
    }
    for name in OTHERS {
        let by_path = dir.join(name).display().to_string();
        for command in [name, by_path.as_str()] {
            let launch = launch_of(&entry_of(command), &dirs, &HashSet::new()).unwrap();
            assert_eq!(launch.within(), HANDSHAKE_WITHIN, "{command}");
            assert_eq!(launch.launcher, None, "{command}");
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_launcher_that_only_the_persons_shell_finds_is_run_by_the_shell_and_has_the_long_wait_too() {
    let by_shell = HashSet::from(["npx".to_string(), "agent-elsewhere".to_string()]);
    // A shell that is not a POSIX one does not run it at all (as in the first Check's test of the same route).
    match launch_of(&entry_of("npx"), &[], &by_shell) {
        Ok(launch) => {
            assert_eq!(launch.args[4], "npx", "it is the shell that is run, with the launcher as its word");
            assert_eq!(launch.launcher.as_deref(), Some("npx"));
            assert_eq!(launch.within(), crate::acp::FETCHING_START_WITHIN);
            let other = launch_of(&entry_of("agent-elsewhere"), &[], &by_shell).unwrap();
            assert_eq!((other.launcher.as_deref(), other.within()), (None, HANDSHAKE_WITHIN), "the same shell runs a program that is no launcher");
        }
        Err(why) => assert!(why.contains("was not found"), "{why}"),
    }
}

#[cfg(unix)]
#[test]
fn a_launcher_that_said_nothing_is_told_by_what_usually_holds_it_up_and_a_program_that_is_not_one_as_before() {
    let dir = temp("words");
    let dirs = vec![dir.clone()];
    for name in ["npx", "bunx", "uvx", "pipx", "cursiox"] {
        program(&dir, name, "exit 0");
    }
    let waits = RefCell::new(Vec::new());
    let silent = |launch: &Launch| {
        waits.borrow_mut().push(launch.within());
        Reply::Silent
    };
    let by_path = |name: &str| dir.join(name).display().to_string();
    for (command, line) in [
        ("npx".to_string(), held_up("npx", "the npm registry")),
        ("bunx".to_string(), held_up("bunx", "the npm registry")),
        ("uvx".to_string(), held_up("uvx", "PyPI")),
        ("pipx".to_string(), held_up("pipx", "PyPI")),
        (by_path("npx"), held_up("npx", "the npm registry")),
        // fix125: the word is `answer` now (the check said `initialize`, the protocol's own word for the first message).
        ("cursiox".to_string(), "it did not answer in 15s".to_string()),
    ] {
        let checked = check(&entry_of(&command), &dirs, &HashSet::new(), false, &silent);
        assert_eq!(checked.state, State::Failed(line), "{command}");
        assert_eq!(checked.reply, Some(Reply::Silent), "the reply is as it was");
    }
    assert_eq!(waits.borrow().len(), 6, "each was asked once");
    // The words are the ones that the Thread's engine says: its sentence is made in one place.
    assert_eq!(held_up("npx", "the npm registry"), crate::acp::launcher_silent_words("npx", ""));
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn what_else_a_launcher_does_is_worded_as_it_was() {
    let dir = temp("else");
    let dirs = vec![dir.clone()];
    program(&dir, "npx", "exit 0");
    for (reply, line) in [
        (Reply::Ended { code: Some(1), printed: "npm ERR! code ETIMEDOUT".into() }, "it ended with exit code 1; it printed: npm ERR! code ETIMEDOUT"),
        (Reply::Refused("no key".into()), "no key"),
        (Reply::NotAcp("npm WARN deprecated".into()), "it does not seem to speak the Agent Client Protocol; the first it printed was: npm WARN deprecated"),
        (Reply::Unstarted("it could not be run".into()), "it could not be run"),
    ] {
        let checked = check(&entry_of("npx"), &dirs, &HashSet::new(), false, &|_| reply.clone());
        assert_eq!(checked.state, State::Failed(line.into()), "{reply:?}");
    }
    let init = Reply::Initialized { who: Some("Stand-in 1.0".into()), ways: Vec::new(), signed_in: None, not_required: false };
    assert_eq!(check(&entry_of("npx"), &dirs, &HashSet::new(), false, &|_| init.clone()).state, State::Ready);
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn a_launcher_that_hangs_is_given_up_on_at_the_limit_it_is_given_and_the_check_says_what_held_it_up() {
    let dir = temp("hang");
    program(&dir, "npx", "sleep 30");
    // The limit is the test's own, a third of a second: what is under test is the line that a program that hangs ends in.
    let talk = |launch: &Launch| talk_within(launch, Duration::from_millis(300));
    let checked = check(&entry_of("npx"), std::slice::from_ref(&dir), &HashSet::new(), false, &talk);
    assert_eq!(checked.reply, Some(Reply::Silent), "it said nothing and was given up on");
    assert_eq!(checked.state, State::Failed(held_up("npx", "the npm registry")));
    let _ = std::fs::remove_dir_all(dir);
}
