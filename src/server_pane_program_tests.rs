//! What a pane is when a window asked for a program and the program cannot start (`server_pane_program.rs`). The rule these pin: a pane that was asked for NO program is the login shell; a pane that was asked for one is that
//! program, or a pane that did not start with the cause of the start, and never the login shell in its place (where `STRICT` is on: Windows). Nothing starts here: the program and the login shell are stand-ins that note how they
//! were asked and answer with the failure that a case models. The numbers are those that `CreateProcessW` gives for the case; the code does not read them, for any failure of a start is the same to it.

use super::pane_program::{Asked, STRICT, asked, start};
use crate::wire::Spawn;
use std::cell::RefCell;
use std::io;

/// A path from the root of the system that runs the test: a drive and backslashes on Windows, where a path that begins with a slash has no drive.
fn full(name: &str) -> String {
    if cfg!(windows) { format!(r"C:\Users\me\My Tools\{name}") } else { format!("/Users/me/My Tools/{name}") }
}

/// A `Spawn` that asks for `program` and has the line that starts an agent to type once the pane is up.
fn spawn(program: Option<&[&str]>) -> Spawn {
    Spawn {
        pane: 1,
        cols: 80,
        rows: 24,
        cell_w: 8,
        cell_h: 16,
        cwd: None,
        input: Some("claude --resume\n".to_string()),
        scrollback: 1000,
        history_at_once: true,
        shell_integration: true,
        tsp: false,
        revive: None,
        parent_pane: None,
        program: program.map(|words| words.iter().map(|word| word.to_string()).collect()),
    }
}

/// How a start ended, and how the stand-ins were asked, in order.
struct Run {
    ended: io::Result<&'static str>,
    calls: Vec<String>,
}

/// Runs `start` with a program that answers `program_gives` and a login shell that answers `login_gives`.
fn run(spec: &Spawn, strict: bool, program_gives: impl FnOnce() -> io::Result<&'static str>, login_gives: impl FnOnce() -> io::Result<&'static str>) -> Run {
    let calls = RefCell::new(Vec::new());
    let ended = start(
        spec,
        strict,
        |words| {
            calls.borrow_mut().push(format!("program {words:?}"));
            program_gives()
        },
        || {
            calls.borrow_mut().push("login shell".to_string());
            login_gives()
        },
    );
    Run { ended, calls: calls.into_inner() }
}

/// A stand-in that starts.
fn starts() -> io::Result<&'static str> {
    Ok("started")
}

/// The failures of a start of a program, each as what happened and the error of it: the number that Windows gives for the case, or the refusal of the launch line before the system is asked.
fn failures() -> Vec<(&'static str, io::Error)> {
    vec![
        ("the image is not there (2)", io::Error::from_raw_os_error(2)),
        ("the folder of the image is not there (3)", io::Error::from_raw_os_error(3)),
        ("the image is denied (5)", io::Error::from_raw_os_error(5)),
        ("the image is not a program of this system (193)", io::Error::from_raw_os_error(193)),
        ("the image asks for more rights (740)", io::Error::from_raw_os_error(740)),
        ("the launch line refuses a word", io::Error::new(io::ErrorKind::InvalidInput, "cannot start the program: a word has a line break")),
        ("a failure that has no kind of its own", io::Error::other("the system gave no reason")),
    ]
}

#[test]
fn a_pane_that_was_asked_for_no_program_is_the_login_shell() {
    for strict in [true, false] {
        for program in [None, Some(&[][..])] {
            let spec = spawn(program);
            assert_eq!(asked(&spec), Asked::Nothing, "{program:?}");
            let run = run(&spec, strict, || panic!("a program that was not asked for is not started"), starts);
            assert_eq!(run.ended.unwrap(), "started", "strict {strict}, {program:?}");
            assert_eq!(run.calls, ["login shell"], "strict {strict}, {program:?}");
        }
    }
}

#[test]
fn a_program_that_starts_is_the_pane_and_no_login_shell_is_started_beside_it() {
    // Spaces, quotes, letters of other scripts and an empty word reach the program as they were said, and in their order: nothing here splits, joins or looks at a word.
    let words = [full("agent.cmd"), "--title=Café ☕ \"quoted\"".to_string(), "два слова".to_string(), "C:\\Users\\Zoë Müller\\notes.txt".to_string(), String::new(), "it's".to_string()];
    let said: Vec<&str> = words.iter().map(String::as_str).collect();
    for strict in [true, false] {
        let spec = spawn(Some(&said));
        assert!(matches!(asked(&spec), Asked::Program(got) if got == words), "{words:?}");
        let run = run(&spec, strict, starts, || panic!("the login shell is not started beside a program that started"));
        assert_eq!(run.ended.unwrap(), "started");
        assert_eq!(run.calls, [format!("program {words:?}")], "strict {strict}");
    }
}

#[test]
fn a_program_that_cannot_start_ends_the_start_with_the_cause_and_the_login_shell_is_not_asked() {
    let spec = spawn(Some(&[&full("agent.cmd"), "--resume"]));
    for (case, failure) in failures() {
        let (kind, raw, text) = (failure.kind(), failure.raw_os_error(), failure.to_string());
        let run = run(&spec, true, || Err(failure), || panic!("{case}: the login shell is not what was asked for"));
        let error = run.ended.expect_err(case);
        assert_eq!(error.kind(), kind, "{case}");
        assert_eq!(error.raw_os_error(), raw, "{case}");
        assert_eq!(error.to_string(), text, "{case}: the cause is the one of the start, as it was");
        assert_eq!(run.calls.len(), 1, "{case}: the program is asked once, {:?}", run.calls);
        assert!(run.calls[0].starts_with("program "), "{case}: {:?}", run.calls);
    }
}

#[test]
fn where_the_rule_is_off_a_program_that_cannot_start_is_the_login_shell_in_its_place_as_before() {
    let spec = spawn(Some(&[&full("agent.cmd"), "--resume"]));
    for (case, failure) in failures() {
        let run = run(&spec, false, || Err(failure), starts);
        assert_eq!(run.ended.unwrap(), "started", "{case}");
        // The login shell is asked with nothing of what the program was asked: the words stay with the program that did not start.
        assert_eq!(run.calls.len(), 2, "{case}: {:?}", run.calls);
        assert!(run.calls[0].starts_with("program "), "{case}: {:?}", run.calls);
        assert_eq!(run.calls[1], "login shell", "{case}");
    }
    // Both fail: the end is the one of the login shell, as the start of a pane that was asked for no program ends.
    let both = run(&spec, false, || Err(io::Error::from_raw_os_error(2)), || Err(io::Error::from_raw_os_error(5)));
    assert_eq!(both.ended.unwrap_err().raw_os_error(), Some(5));
    assert_eq!(both.calls.len(), 2);
}

#[test]
fn a_program_with_no_path_from_the_root_is_a_program_that_was_asked_for_and_not_no_program() {
    let mut named: Vec<Vec<&str>> = vec![vec!["fish"], vec!["./fish"], vec!["~/fish"], vec!["C:fish.exe"], vec!["fish", "-l"], vec![""], vec!["", "--resume"]];
    if cfg!(windows) {
        // A drive is part of a path from the root on Windows: a path with a slash and no drive, as a Mac or a Linux writes it, has none.
        named.extend([vec!["/usr/bin/fish"], vec![r"\fish.exe"]]);
    }
    for words in named {
        let spec = spawn(Some(&words));
        assert_eq!(asked(&spec), Asked::Unusable(words[0]), "{words:?}");
        // With the rule on, the start ends with a line that says which program it was, and nothing at all is started: no program, no login shell.
        let run = run(&spec, true, || panic!("a program that is no path from the root is never handed to a start"), || panic!("the login shell is not what was asked for"));
        let error = run.ended.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{words:?}");
        if words[0].is_empty() {
            assert_eq!(error.to_string(), "cannot start the program: it has no name");
        } else {
            assert_eq!(error.to_string(), format!("cannot start {}: it is not a full path", words[0]));
        }
        assert!(run.calls.is_empty(), "{words:?}");
        // With it off, the login shell starts, as it did.
        let before = run_off(&spec);
        assert_eq!(before.ended.unwrap(), "started", "{words:?}");
        assert_eq!(before.calls, ["login shell"], "{words:?}");
    }
}

/// The run of a pane where the rule is off, with a program that must not be asked.
fn run_off(spec: &Spawn) -> Run {
    run(spec, false, || panic!("a program that is no path from the root is never handed to a start"), starts)
}

#[test]
fn what_is_a_program_to_run_is_decided_once_by_the_spawn_and_this_follows_it() {
    let lists: [Option<Vec<&str>>; 9] = [
        None,
        Some(vec![]),
        Some(vec![""]),
        Some(vec!["fish"]),
        Some(vec!["./fish"]),
        Some(vec!["C:fish.exe"]),
        Some(vec!["/usr/bin/fish", "-l"]),
        Some(vec![r"C:\Tools\fish.exe", "-l"]),
        Some(vec!["/opt/fish", "two words"]),
    ];
    for list in lists {
        let spec = spawn(list.as_deref());
        match asked(&spec) {
            Asked::Program(words) => assert_eq!(spec.program_to_run(), Some(words), "{list:?}"),
            Asked::Unusable(first) => {
                assert_eq!(spec.program_to_run(), None, "{list:?}");
                assert_eq!(spec.program.as_ref().and_then(|words| words.first()).map(String::as_str), Some(first), "{list:?}");
            }
            Asked::Nothing => {
                assert_eq!(spec.program_to_run(), None, "{list:?}");
                assert!(spec.program.as_ref().is_none_or(|words| words.is_empty()), "{list:?}");
            }
        }
    }
}

#[test]
fn a_failed_start_leaves_nothing_behind_for_the_next_one() {
    // The pane that was asked for a program that is not there ends as a pane that did not start; a pane that is asked for no program next (the window's fall back after its own line, a restarted shell) is the login shell,
    // and the same program, once it is there again, starts: nothing is kept of the start that failed.
    let program = spawn(Some(&[&full("agent.cmd"), "--resume"]));
    let failed = run(&program, true, || Err(io::Error::from_raw_os_error(2)), || panic!("not asked"));
    assert!(failed.ended.is_err());
    let default = run(&spawn(None), true, || panic!("not asked"), starts);
    assert_eq!(default.ended.unwrap(), "started");
    assert_eq!(default.calls, ["login shell"]);
    let back = run(&program, true, starts, || panic!("not asked"));
    assert_eq!(back.ended.unwrap(), "started");
    assert_eq!(back.calls.len(), 1);
}

#[test]
fn the_rule_is_on_where_it_was_asked_for_and_nowhere_else() {
    assert_eq!(STRICT, cfg!(windows), "one word moves it to another system, and that is looked at first");
}
