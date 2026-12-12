//! An agent that only the person's own shell finds (a version manager or a startup file put its folder on the PATH of a terminal, and on no PATH of an app that was opened from the Dock) is
//! asked what it says of itself like any other, by the way that the shell gave (`agents::ShellHas::ways`); one that the shell has as an alias or a function, which has no way, is found and no more.
//! The shell is the test's own: what it says is handed in, and no login shell of the computer is started.
#![cfg(unix)]

use super::*;

/// Everything that `probe_in_background_with` tells of `row` up to `Done`, with `shell` for what the person's shell says and `known` for what the session knows (the answers of the look are kept
/// there: a test has a session of its own, and what other tests keep of the agents is not looked at).
fn told_with(row: &Row, home: &Path, shell: agents::ShellHas, known: &Known) -> Vec<Found> {
    let (tx, rx) = std::sync::mpsc::channel();
    let sender = Mutex::new(tx);
    let asking = Asking { shell: Arc::new(move |_: &[String]| shell.clone()), known: known.clone(), ..Asking::real() };
    probe_in_background_with(std::slice::from_ref(row), Some(home.to_path_buf()), asking, move |found| {
        let _ = sender.lock().unwrap().send(found);
    });
    let mut told = Vec::new();
    loop {
        let found = rx.recv_timeout(Duration::from_secs(60)).expect("the last thing told is Done");
        if found == Found::Done {
            return told;
        }
        told.push(found);
    }
}

/// A session that knows nothing yet.
fn a_session() -> Known {
    Arc::new(Mutex::new(HashMap::new()))
}

/// Hermes Agent: no other test of the first run asks for it, and its card names no command that says whether it is signed in, so what it says of itself here is its version and no more.
fn hermes() -> Agent {
    Agent::of_program("hermes").expect("Hermes Agent has a card")
}

fn not_here(agent: Agent) -> Row {
    Row { agent, here: false, program: None, probe: Probe::Pending, hooks: Standing::Open }
}

fn has(names: &[&str], ways: &[(&str, PathBuf)]) -> agents::ShellHas {
    agents::ShellHas {
        found: names.iter().map(|name| name.to_string()).collect(),
        ways: ways.iter().map(|(name, way)| (name.to_string(), way.clone())).collect(),
        ..agents::ShellHas::default()
    }
}

#[test]
fn an_agent_that_only_the_persons_shell_finds_is_asked_what_it_says_of_itself_by_the_way_the_shell_gave() {
    let dir = temp("by-shell");
    let home = temp("by-shell-home");
    let program = stand_in(&dir, "hermes", "echo 'hermes 0.5'");
    let told = told_with(&not_here(hermes()), &home, has(&["hermes"], &[("hermes", program.clone())]), &a_session());
    assert_eq!(
        told,
        [Found::ByShell(hermes()), Found::Probed(hermes(), Probe::Answered { version: Some("hermes 0.5".into()), signed_in: None })],
        "it is found first, and then it says what it is"
    );
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn an_agent_that_the_shell_has_with_no_way_is_found_and_not_run() {
    let home = temp("by-shell-alias");
    let told = told_with(&not_here(hermes()), &home, has(&["hermes"], &[]), &a_session());
    assert_eq!(told, [Found::ByShell(hermes())], "an alias has no program to run, so nothing is asked of it");
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn a_shell_that_has_none_of_them_tells_nothing_and_an_answer_that_is_kept_is_not_asked_for_again() {
    let dir = temp("by-shell-none");
    let home = temp("by-shell-none-home");
    let session = a_session();
    assert_eq!(told_with(&not_here(hermes()), &home, has(&[], &[]), &session), Vec::<Found>::new());
    // What the session already knows of the agent is told at once, and the program is not run again: this one says another version the second time.
    let program = stand_in(&dir, "hermes", "echo 'hermes 1.0'");
    let first = told_with(&not_here(hermes()), &home, has(&["hermes"], &[("hermes", program.clone())]), &session);
    let program = stand_in(&dir, "hermes", "echo 'hermes 2.0'");
    let second = told_with(&not_here(hermes()), &home, has(&["hermes"], &[("hermes", program.clone())]), &session);
    assert_eq!(first, second, "the second look is the first one's answer");
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(home);
}
