//! What the command line says of `cursio agent start --tab` (an agent that the person asked for as a tab of their own, not a helper): the word that goes to the server,
//! the mark that its first prompt carries (`[cursio: from pane N as a tab (NAME)] `, read back by `untagged`, which is all that the Thread reads of it), what a start that
//! asks for both a tab and a wake is told before anything starts, and where the usage, the skill and the completions say it. The rule is the server's
//! (`server_tab_start_tests.rs`) and the Thread's (`chat_ui::tests::helper_intro_tab`).

use super::*;
use crate::os_socket::Stream as UnixStream;

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

const OPTIONS: [&str; 8] = ["--name", "--cwd", "--prompt", "--timeout", "--idem", "--model", "--profile", "--notify"];
const FLAGS: [&str; 5] = ["--wait", "--terminal", "--same-folder", "--json", "--tab"];

/// A line to a real server of this process that has a Manager, pane 1, which is a Thread.
fn line_to_a_server_with_a_manager() -> Line {
    let server = crate::server::Server::new_test_server();
    let _manager = server.add_test_pane(1, None, "cursio", Some("omp"));
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    std::thread::spawn(move || server.serve(server_stream));
    Line::over(client_stream).unwrap()
}

#[test]
fn the_word_goes_to_the_server_only_when_it_is_given() {
    let given = Args::read(&words(&["--tab", "--name", "docs"]), &FLAGS, &OPTIONS).unwrap();
    assert!(agent_start_launch(&given, "claude", Some(7), None).tab, "a start that says --tab is asked as a tab");
    let plain = Args::read(&words(&["--name", "docs"]), &FLAGS, &OPTIONS).unwrap();
    assert!(!agent_start_launch(&plain, "claude", Some(7), None).tab, "a start without it is a helper, as it was");
    // What the server does with it is its own: it reads the word where the start has a parent, and a start from no pane has none.
    assert_eq!(agent_start_launch(&given, "claude", None, None).parent_pane, None);
}

#[test]
fn a_tab_that_is_asked_to_wake_its_starter_is_told_so_before_anything_is_started() {
    for notify in ["stuck", "off"] {
        let refused = agent_start(&words(&["--tab", "--notify", notify, "claude"])).expect_err("a tab wakes nobody");
        assert_eq!(refused, NOTIFY_WITH_TAB, "--notify {notify}");
    }
    assert!(NOTIFY_WITH_TAB.contains("--tab") && NOTIFY_WITH_TAB.contains("wakes nobody"), "{NOTIFY_WITH_TAB}");
}

#[test]
fn the_mark_of_a_start_as_a_tab_says_so_and_is_read_back() {
    assert_eq!(tagged_for_tab("Write the schema", Some(2), Some("manager")), "[cursio: from pane 2 as a tab (manager)] Write the schema");
    assert_eq!(tagged_for_tab("Write the schema", Some(12), None), "[cursio: from pane 12 as a tab] Write the schema");
    assert_eq!(tagged_for_tab("Write the schema", None, Some("manager")), "Write the schema", "no pane is the caller: a person, or another computer");
    assert_eq!(tagged_for_tab("  \n", Some(2), None), "  \n", "a mark alone would be a prompt of its own");
    for (said, name) in [(tagged_for_tab("go", Some(7), Some("lead")), Some("lead")), (tagged_for_tab("go", Some(7), None), None)] {
        assert_eq!(untagged(&said), Some(Sender { pane: 7, name, words: "go", tab: true }), "{said}");
    }
    // The helper's mark is read as a helper's, and its words are the ones it always had.
    assert_eq!(untagged(&tagged("go", Some(7), Some("lead"))), Some(Sender { pane: 7, name: Some("lead"), words: "go", tab: false }));
    assert!(tagged("go", Some(7), Some("lead")).starts_with("[cursio: from pane 7"), "both begin as the briefing says");
    assert!(tagged_for_tab("go", Some(7), Some("lead")).starts_with("[cursio: from pane 7"), "both begin as the briefing says");
}

#[test]
fn words_that_only_look_like_the_mark_of_a_tab_are_no_mark_and_a_name_that_holds_its_end_loses_no_words() {
    for text in ["[cursio: from pane 7 as a tabby] go", "[cursio: from pane 7 as a tab go", "[cursio: from pane 7 as a tab] ", "[cursio: from pane as a tab] go", "[cursio: from pane 7 as tab] go"] {
        assert_eq!(untagged(text), None, "{text:?}");
    }
    let said = tagged_for_tab("do the work", Some(2), Some("a)] b"));
    let sender = untagged(&said).expect("a mark with a name that holds its end");
    assert!(sender.tab && sender.pane == 2, "{sender:?}");
    assert!(format!("{} {}", sender.name.unwrap_or_default(), sender.words).contains("do the work"), "the words are never lost: {sender:?}");
}

#[test]
fn a_start_that_says_tab_marks_its_first_prompt_as_one_and_any_other_start_as_a_helpers() {
    let tab = Launch { tab: true, ..Launch::default() };
    assert_eq!((Mark::of_start(&tab), Mark::of_start(&Launch::default())), (Mark::Tab, Mark::Helper));
    assert_eq!(Mark::Tab.put_on("go", Some(7), Some("lead")), tagged_for_tab("go", Some(7), Some("lead")));
    assert_eq!(Mark::Helper.put_on("go", Some(7), Some("lead")), tagged("go", Some(7), Some("lead")));
}

// Not on Windows, for the reason that `a_prompt_from_no_pane_is_saved_as_it_was_said` gives: a message does not go in a file there.
#[cfg(not(windows))]
#[test]
fn the_first_message_that_goes_with_the_start_of_a_tab_carries_the_mark_of_a_tab() {
    const THREAD_LINE: &str = "\"$CURSIO_BIN\" acp --name \"omp\" -- omp acp";
    let mut line = line_to_a_server_with_a_manager();
    let mut request = Launch { input: Some(format!("{THREAD_LINE}\r")), parent_pane: Some(1), tab: true, ..Launch::default() };
    let file = put_prompt_in_start(&mut line, &mut request, THREAD_LINE, "review the diff", Some(1)).expect("the message is saved");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "[cursio: from pane 1 as a tab (pane-1)] review the diff");
    crate::start_prompt::discard(&file);
    // The same start as a helper's says what it always did.
    let mut request = Launch { input: Some(format!("{THREAD_LINE}\r")), parent_pane: Some(1), ..Launch::default() };
    let file = put_prompt_in_start(&mut line, &mut request, THREAD_LINE, "review the diff", Some(1)).expect("the message is saved");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "[cursio: from pane 1 (pane-1)] review the diff");
    crate::start_prompt::discard(&file);
}

/// What `prompt_agent_marked` types into pane 2 (a program with its own screen, bracketed paste on) when pane 1 sends "do the work" with `mark`.
fn typed_with(mark: Mark) -> String {
    let server = crate::server::Server::new_test_server();
    let _sender = server.add_test_pane(1, None, "claude", None);
    let written = server.add_test_pane(2, None, "claude", None);
    server.feed_test_pane(2, "\x1b[?2004hready\r\n");
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let s = server.clone();
    std::thread::spawn(move || s.serve(server_stream));
    let mut line = Line::over(client_stream).unwrap();
    prompt_agent_marked((&mut line, Some(1)), 2, "do the work", false, None, (false, false, false), mark).expect("the prompt was said");
    let mut all = Vec::new();
    while let Ok(chunk) = written.recv_timeout(crate::testkit::slack_for(Duration::from_millis(600))) {
        all.extend(chunk);
    }
    String::from_utf8_lossy(&all).into_owned()
}

#[test]
fn a_prompt_that_is_typed_to_a_tab_after_it_is_up_carries_the_mark_of_a_tab_and_a_helpers_the_mark_it_had() {
    let to_a_tab = typed_with(Mark::Tab);
    assert!(to_a_tab.contains("\x1b[200~[cursio: from pane 1 as a tab (pane-1)] do the work\x1b[201~"), "{to_a_tab:?}");
    let to_a_helper = typed_with(Mark::Helper);
    assert!(to_a_helper.contains("\x1b[200~[cursio: from pane 1 (pane-1)] do the work\x1b[201~"), "{to_a_helper:?}");
}

#[test]
fn the_usage_the_skill_and_the_completions_say_the_flag_and_what_it_is_for() {
    let usage: String = USAGE.lines().skip_while(|line| !line.contains("cursio agent start")).take(18).collect::<Vec<_>>().join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(usage.contains("[--same-folder] [--tab] [--json]"), "{usage}");
    assert!(usage.contains("--tab is for an agent that the person asked for as a tab of their own: no helper (not nested, wakes nobody)"), "{usage}");
    assert!(usage.contains("the cap on agents each and the power of the agent that starts it still hold for it"), "{usage}");
    let skill: String = skill_markdown().split_whitespace().collect::<Vec<_>>().join(" ");
    let at = skill.find("`cursio agent start [--name").expect("the verb is in the skill");
    let line = &skill[at..skill.len().min(at + 3600)];
    assert!(line.contains("[--same-folder] [--tab] [--json]"), "{line}");
    assert!(line.contains("`--tab` is for an agent that the person asked for as a tab of their own"), "{line}");
    assert!(line.contains("the cap on agents each and the power of its starter still hold for it"), "{line}");
    // Fish says a long option as `-l tab`, the others as the flag itself.
    for (shell, said) in [(crate::completions::Shell::Zsh, "--tab"), (crate::completions::Shell::Bash, "--tab"), (crate::completions::Shell::Fish, "-l tab")] {
        assert!(crate::completions::script(shell).contains(said), "{shell:?} offers the flag after `agent start`");
    }
}
