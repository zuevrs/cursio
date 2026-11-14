//! What the command line says of `cursio agent start --notify` (the study of how Orca and bb run a Manager's helpers): the word that says when a helper wakes the
//! Manager that started it. The rule is the server's (`server_wake_mode_tests.rs`); here are the words it is given in, what a start that cannot keep it is told
//! before anything is started, and where an agent reads of it.

use super::*;
use crate::os_socket::Stream as UnixStream;
use crate::wire::{VERSION, WakeMode, control, read_raw};
use std::io::Write as _;

/// A line to a stand-in server that greets with these `reads` and then says nothing, as the server of an older build does.
fn line_greeted_with(reads: &[&str]) -> Line {
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let reads: Vec<String> = reads.iter().map(|word| word.to_string()).collect();
    std::thread::spawn(move || {
        let mut stream = server_stream;
        let mut hello = std::io::BufReader::new(stream.try_clone().unwrap());
        let _ = read_raw(&mut hello);
        let welcome = Reply::Welcome {
            version: VERSION,
            server_id: 7,
            pid: 1,
            panes: Vec::new(),
            chat_tokens: true,
            parent_panes: Vec::new(),
            plugins: false,
            manager: true,
            wake: None,
            park: true,
            reads,
            build: None,
        };
        let _ = stream.write_all(&control(&welcome));
        let mut rest = Vec::new();
        let _ = std::io::Read::read_to_end(&mut stream, &mut rest);
    });
    Line::over(client_stream).unwrap()
}

/// The lines of the usage that belong to `cursio agent start`, as single spaces.
fn usage_of_start() -> String {
    let said: Vec<&str> = USAGE.lines().skip_while(|line| !line.contains("cursio agent start")).take(16).collect();
    said.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_three_words_are_read_in_any_case_and_end_is_what_every_helper_does_and_is_not_sent() {
    assert_eq!(wake_mode_given(None), Ok(None));
    assert_eq!(wake_mode_given(Some("end")), Ok(None), "the way it always was needs no word on the wire");
    assert_eq!(wake_mode_given(Some("stuck")), Ok(Some(WakeMode::Stuck)));
    assert_eq!(wake_mode_given(Some(" OFF ")), Ok(Some(WakeMode::Off)));
}

#[test]
fn another_word_is_refused_in_words_that_name_the_three_and_cut_what_was_typed() {
    let refused = wake_mode_given(Some("sometimes")).expect_err("no such mode");
    assert!(refused.contains("`end`, `stuck` or `off`") && refused.contains("`sometimes`"), "{refused}");
    let long = "x".repeat(400);
    let refused = wake_mode_given(Some(&long)).expect_err("no such mode");
    assert!(refused.len() < 120, "a long word is cut, not put whole into a line: {} bytes", refused.len());
    let empty = wake_mode_given(Some("")).expect_err("an empty word names none");
    assert!(empty.contains("`end`, `stuck` or `off`"), "{empty}");
}

#[test]
fn a_start_that_cannot_keep_the_word_is_told_so_before_it_starts_anything() {
    assert!(NO_MANAGER_FOR_NOTIFY.contains("starts from its own pane") && NO_MANAGER_FOR_NOTIFY.contains("no pane started"), "{NO_MANAGER_FOR_NOTIFY}");
    assert!(OLDER_SERVER_FOR_WAKE_MODE.contains("`--notify`") && OLDER_SERVER_FOR_WAKE_MODE.contains("Quit and End All Panes"), "{OLDER_SERVER_FOR_WAKE_MODE}");
    let before = line_greeted_with(&["float", "restart", "notify"]);
    assert!(!before.serves(crate::wire::READS_WAKE_MODE), "a server of the build before says no `wake_mode`: it would hang up on the request");
    let this = line_greeted_with(&["float", "restart", "notify", "wake_mode"]);
    assert!(this.serves(crate::wire::READS_WAKE_MODE));
}

#[test]
fn the_usage_the_skill_and_the_completions_say_the_flag_and_its_three_words() {
    let usage = usage_of_start();
    assert!(usage.contains("[--notify end|stuck|off]"), "{usage}");
    assert!(usage.contains("--notify says when the helper wakes its Manager") && usage.contains("stuck only when it asks or fails"), "{usage}");
    assert!(usage.contains("the person's window shows every end of it either way"), "the flag is no silence for the person: {usage}");
    let skill: String = skill_markdown().split_whitespace().collect::<Vec<_>>().join(" ");
    let at = skill.find("`cursio agent start [--name").expect("the verb is in the skill");
    let line = &skill[at..skill.len().min(at + 3200)];
    assert!(line.contains("[--notify <end|stuck|off>]"), "{line}");
    assert!(line.contains("`stuck` only when the helper asks or fails, `off` never"), "{line}");
    assert!(line.contains("it needs a parent pane"), "{line}");
    // Fish says a long option as `-l notify`, the others as the flag itself.
    for (shell, said) in [(crate::completions::Shell::Zsh, "--notify"), (crate::completions::Shell::Bash, "--notify"), (crate::completions::Shell::Fish, "-l notify")] {
        assert!(crate::completions::script(shell).contains(said), "{shell:?} offers the flag after `agent start`");
    }
}

#[test]
fn whoami_tells_a_helper_how_it_is_heard_only_where_that_is_not_every_end() {
    let config = Config::default();
    let mut panes = vec![crate::wire::PaneInfo { name: Some("lead".into()), children: vec![2, 3, 4], ..crate::wire::pane_info_for_test(1) }];
    for (id, mode) in [(2, None), (3, Some(WakeMode::Stuck)), (4, Some(WakeMode::Off))] {
        panes.push(crate::wire::PaneInfo { name: Some(format!("helper-{id}")), parent: Some(1), wake_mode: mode, ..crate::wire::pane_info_for_test(id) });
    }
    let usual = whoami_value(&panes, Some(2), &config);
    assert_eq!(usual["notify"], Value::Null, "the usual is no entry, as it is on the wire");
    assert!(!whoami_text(&usual).contains("notify"), "and no line: {}", whoami_text(&usual));
    let stuck = whoami_value(&panes, Some(3), &config);
    assert_eq!(stuck["notify"], "stuck");
    assert!(whoami_text(&stuck).contains("notify:   stuck (your parent is woken only when you ask or fail)\n"), "{}", whoami_text(&stuck));
    let off = whoami_value(&panes, Some(4), &config);
    assert_eq!(off["notify"], "off");
    assert!(whoami_text(&off).contains("notify:   off (your parent is never woken by you; the person still sees every end)\n"), "{}", whoami_text(&off));
    assert_eq!(whoami_value(&panes, Some(1), &config)["notify"], Value::Null, "the Manager itself is heard as usual");
}
