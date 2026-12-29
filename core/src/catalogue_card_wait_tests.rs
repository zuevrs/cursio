//! The Check of an agent whose card says that its start is long (`VendorSpec::initialize_within_secs`: the launcher of Hermes Agent syncs a new data root before it answers, 20 to 82 s) is given the wait that a
//! Thread gives it, and not the 15 s of `HANDSHAKE_WITHIN`, which said of an agent that was well that it had not answered. What the Check says when that wait is over names that wait. A program that no
//! card names keeps its 15 s and its line. None of these tests waits: the length is read off the `Launch` that the stand-in for the talk is given.

use super::*;
use std::cell::RefCell;

/// A folder of the test's own with a program called `name` in it, which is never run: the Check has to find it, and the stand-in for the talk is what is asked.
fn with_program(test: &str, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-catalogue-card-wait-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(unix)]
    crate::testkit::stage::executable(&dir.join(name), "#!/bin/sh\nexit 0\n");
    #[cfg(windows)]
    std::fs::write(dir.join(format!("{name}.exe")), b"").unwrap();
    dir
}

/// What the Check asks of an agent that says nothing: the waits it was given, one for each ask, and what it came to.
fn silent_check(entry: &Entry, dir: &Path) -> (Vec<Duration>, Checked) {
    let waits = RefCell::new(Vec::new());
    let silent = |launch: &Launch| {
        waits.borrow_mut().push(launch.within());
        Reply::Silent
    };
    let checked = check(entry, std::slice::from_ref(&dir.to_path_buf()), &HashSet::new(), false, &silent);
    (waits.into_inner(), checked)
}

#[test]
fn the_check_of_an_agent_whose_card_says_its_start_is_long_waits_that_long_and_says_so_when_it_is_over() {
    let own = Duration::from_secs(crate::vendors::VendorId::Hermes.spec().initialize_within_secs.expect("its card says that its start is slow"));
    assert!(own > HANDSHAKE_WITHIN, "else this says nothing");
    let entry = builtin().into_iter().find(|entry| entry.name == crate::vendors::hermes::NAME).expect("the Hermes card is in the roster");
    let dir = with_program("hermes", &entry.command[0]);
    let (waits, checked) = silent_check(&entry, &dir);
    assert_eq!(waits, [own], "the Check gave it the wait that its card says, and asked once");
    assert_eq!(checked.reply, Some(Reply::Silent), "the reply is as it was");
    assert_eq!(checked.state, State::Failed(format!("it did not answer in {}", crate::elapsed::span(own.as_secs()))), "the line says the wait that it had");

    // A program that no card names keeps its 15 s and its line.
    let plain = from_config(&AcpAgentConfig { name: "Stand-in".into(), command: "stand-in-agent".into(), args: Vec::new(), env: Vec::new(), cwd: None }).unwrap();
    let dir = with_program("plain", "stand-in-agent");
    let (waits, checked) = silent_check(&plain, &dir);
    assert_eq!(waits, [HANDSHAKE_WITHIN]);
    assert_eq!(checked.state, State::Failed("it did not answer in 15s".to_string()));
    let _ = std::fs::remove_dir_all(dir);
}
