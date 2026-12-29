//! What the command line says of `cursio notify` (`build109`, t5): its line of the usage and of the skill, what `--json` prints, the code each answer
//! of the server earns (told 0, no window 3, over the pane's count 5, a fault 2) and the words of the refusals. The server's side (which windows are
//! told, the count, the words made plain) is `server_banner_tests.rs`; the whole walk through a real window is `notify_verb_gui.sh`.

use super::*;

/// The lines of one entry of the usage, as one line of single spaces (a phrase may break at the end of a line).
fn entry(verb: &str, lines: usize) -> String {
    let said: Vec<&str> = USAGE.lines().skip_while(|line| !line.contains(&format!("cursio {verb}"))).take(lines).collect();
    said.join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn banner(windows: u32, dropped: bool) -> Reply {
    Reply::Banner { pane: Some(3), title: Some("Build done".to_string()), text: "tests are green".to_string(), windows, dropped, noted: false }
}

#[test]
fn the_usage_says_what_notify_does_what_it_refuses_and_that_it_is_no_tool_of_mcp_and_it_is_a_command_of_the_line() {
    let said = entry("notify", 7);
    assert!(said.contains("TEXT... [--title TITLE] [--pane N] [--json]"), "{said}");
    assert!(said.contains("at most 200 letters"), "{said}");
    assert!(said.contains("A pane may ask 5 times in a minute") && said.contains("exit 5") && said.contains("`refused:`"), "{said}");
    assert!(said.contains("exits 3"), "the line says what no window earns: {said}");
    assert!(said.contains("Not an MCP tool"), "{said}");
    assert!(!said.contains("cursio tab new"), "the entry ends before the next command's: {said}");
    assert!(run_known("notify"), "the binary hands the word to this module");
}

#[test]
fn the_skill_that_an_agent_reads_has_the_verb_and_its_limits_and_says_it_is_no_tool_of_mcp() {
    let skill: String = skill_markdown().split_whitespace().collect::<Vec<_>>().join(" ");
    let at = skill.find("`cursio notify <text...>").expect("the verb is in the skill");
    let line = &skill[at..skill.len().min(at + 700)];
    assert!(line.contains("200 letters at most"), "{line}");
    assert!(line.contains("5 times in a minute") && line.contains("exit `5`"), "{line}");
    assert!(line.contains("Exit `3` means no window is open"), "{line}");
    assert!(line.contains("not an MCP tool"), "{line}");
}

#[test]
fn the_json_says_what_was_shown_and_whether_any_window_was_told() {
    assert_eq!(
        notified_json(Some(3), Some("Build done"), "tests are green", 2),
        json!({ "told": true, "windows": 2, "pane": 3, "title": "Build done", "text": "tests are green" })
    );
    assert_eq!(notified_json(None, None, "hello", 0), json!({ "told": false, "windows": 0, "pane": null, "title": null, "text": "hello" }));
}

#[test]
fn an_answer_that_was_told_to_a_window_ends_0_and_one_told_to_none_ends_3_and_none_is_a_silent_success() {
    assert_eq!(banner_told(banner(1, false), false), Ok(0));
    assert_eq!(banner_told(banner(2, false), false), Ok(0), "two windows: still well");
    assert_eq!(banner_told(banner(1, false), true), Ok(0), "and the JSON says so too");
    assert_eq!(banner_told(banner(0, false), false), Ok(3), "no window is open: nothing was shown, and the code says so");
    assert_eq!(banner_told(banner(0, false), true), Ok(3), "the JSON is printed and the code is the same");
    assert_eq!(exit_of(banner_told(banner(0, false), false)), 3);
}

#[test]
fn a_pane_that_is_over_its_count_is_refused_in_words_that_end_5_and_name_the_pane() {
    let refused = banner_told(banner(0, true), false).expect_err("the sixth is refused");
    assert!(refused.starts_with("refused:"), "{refused}");
    assert!(refused.contains("pane 3") && refused.contains("5 banners") && refused.contains("dropped"), "{refused}");
    assert_eq!(exit_of(Err(refused)), EXIT_REFUSED);
    let outside = too_many_banners(None);
    assert!(outside.starts_with("refused:") && outside.contains("a command that runs in no pane"), "{outside}");
    assert_eq!(exit_of(Err(outside)), 5);
    // The count is the one the server keeps, not a number that this module has of its own.
    assert!(too_many_banners(Some(1)).contains(&crate::notify_verb::PER_SPAN.to_string()));
}

#[test]
fn a_fault_of_the_server_is_its_own_words_and_ends_2_and_an_answer_of_another_kind_is_told() {
    let fault = Reply::Error { pane: Some(9), message: "there is no pane 9 (`cursio ps` lists them)".to_string() };
    assert_eq!(banner_told(fault, false), Err("there is no pane 9 (`cursio ps` lists them)".to_string()));
    let other = banner_told(Reply::Panes(Vec::new()), false).expect_err("a list of panes is not an answer to a banner");
    assert_eq!(other, "the server answered something else");
    assert_eq!(exit_of(Err(other)), 2);
}

#[test]
fn the_words_for_an_older_server_and_for_no_window_name_the_request_and_the_way_out() {
    assert!(OLDER_SERVER_FOR_NOTIFY.contains("`notify`") && OLDER_SERVER_FOR_NOTIFY.contains("Quit and End All Panes"), "{OLDER_SERVER_FOR_NOTIFY}");
    assert!(NO_WINDOW_FOR_NOTIFY.contains("no window is open") && NO_WINDOW_FOR_NOTIFY.contains("open Cursio on that computer"), "{NO_WINDOW_FOR_NOTIFY}");
}

#[test]
fn no_words_is_asked_for_in_words_and_ends_2_before_any_server_is_asked() {
    // None of these reaches a connection: the text is looked at first, so no session server is needed (nor started) to read this.
    for words in [vec![], vec![String::new()], vec!["   ".to_string()], vec!["\u{200b}".to_string()], vec!["--title".to_string(), "Only a title".to_string()]] {
        let said = notify(&words).expect_err("a banner of no words is not made");
        assert!(said.starts_with("notify what?"), "{words:?}: {said}");
        assert_eq!(exit_of(Err(said)), 2);
    }
}
