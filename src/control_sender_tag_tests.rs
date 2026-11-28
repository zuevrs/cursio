// The mark that an agent's prompt carries (b181, `control::tagged`): its words, when it is not put, what the server is given, what the
// echo of a marked prompt does to the wait, and that the hint every agent gets says what the mark means. The script that runs it with a
// real server is `manager_start_thread_gui.sh`, whose stand-in agent records the mark it is given; `cli1.sh` and `acp1.sh` run in no pane
// of Cursio's (no `CURSIO_PANE`), so what they type is never marked.
use super::*;

#[test]
fn a_prompt_from_an_agent_in_a_pane_starts_with_the_pane_and_its_name() {
    assert_eq!(tagged("Write the schema", Some(2), Some("manager")), "[cursio: from pane 2 (manager)] Write the schema");
    assert_eq!(tagged("Write the schema", Some(12), None), "[cursio: from pane 12] Write the schema");
    // Lines after the first are the sender's own; the mark is once, in front.
    assert_eq!(tagged("one\ntwo\n", Some(3), Some("lead")), "[cursio: from pane 3 (lead)] one\ntwo\n");
}

#[test]
fn a_person_and_an_empty_prompt_are_not_marked() {
    assert_eq!(tagged("Write the schema", None, Some("manager")), "Write the schema", "no pane is the caller: a person, or another computer");
    assert_eq!(tagged("Write the schema", None, None), "Write the schema");
    for blank in ["", " ", "\n", " \t\r\n"] {
        assert_eq!(tagged(blank, Some(2), Some("manager")), blank, "a mark alone would be a prompt of its own: {blank:?}");
    }
}

#[test]
fn a_name_goes_in_on_one_line_and_is_cut_at_a_whole_character_never_in_a_family() {
    assert_eq!(tagged("x", Some(2), Some("two\nlines\x07 here")), "[cursio: from pane 2 (two lines here)] x", "a name is one line, whatever it holds");
    assert_eq!(tagged("x", Some(2), Some(" \n\t ")), "[cursio: from pane 2] x", "a name of blanks is no name");
    assert_eq!(tagged("x", Some(2), Some("")), "[cursio: from pane 2] x");
    // A name the server never makes (`wire::tidy_name` stops at `MAX_NAME`): the mark's own cut is the second fence.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let long = format!("{}{family}", "a".repeat(crate::wire::MAX_NAME - 1));
    let said = tagged("x", Some(2), Some(&long));
    assert_eq!(said, format!("[cursio: from pane 2 ({})] x", "a".repeat(crate::wire::MAX_NAME - 1)), "{said}");
    let whole = format!("{}{family}", "a".repeat(crate::wire::MAX_NAME - 5));
    assert_eq!(tagged("x", Some(2), Some(&whole)), format!("[cursio: from pane 2 ({whole})] x"), "a family that fits whole is kept whole");
}

// Mended to the new fact (`pack_agents_one_briefing_1128`, rule 8): the sentence about the mark was a constant of `hint.rs` that four places pasted; it is the fact `Who` of the briefing now, so the test
// asks the briefing for its words and holds that each place that tells it carries them.
#[test]
fn the_hint_names_the_mark_that_tagged_puts_in_front_and_every_agent_with_a_hook_is_told_it() {
    use crate::briefing::{Fact, Surface, fact_words};
    let said = tagged("go", Some(7), Some("lead"));
    assert!(said.starts_with("[cursio: from pane 7"), "{said}");
    let who = fact_words(Fact::Who, Surface::Terminal);
    // The hint says the beginning of the mark with N for the number, and that it is no permission of the user's.
    assert!(who.contains("`[cursio: from pane N`"), "{who}");
    assert!(who.contains("not from the user") && who.contains("permission"), "{who}");
    // What each agent that gets the hint from its hook is given (Grok, Pi, OpenCode and Oh My Pi print nothing there: the MCP
    // instructions and the skill carry the same text for them).
    let start = json!({"hook_event_name": "SessionStart"});
    for agent in ["claude", "gemini"] {
        let out = crate::hooks::session_start_reply(agent, Some(&start), true, || true).expect(agent);
        let parsed: Value = serde_json::from_str(&out).unwrap();
        let text = parsed["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
        assert!(text.contains(&who), "{agent}: {text}");
    }
    let cursor = crate::hooks::session_start_reply("cursor", Some(&json!({"hook_event_name": "sessionStart"})), true, || true).unwrap();
    let parsed: Value = serde_json::from_str(&cursor).unwrap();
    assert!(parsed["additional_context"].as_str().unwrap().contains(&who), "cursor");
    let codex = crate::hooks::session_start_reply("codex", Some(&start), true, || true).unwrap();
    assert!(codex.contains(&who), "codex");
    let dsh = crate::hooks::session_start_reply("dsh", Some(&json!({"event": "session-start"})), true, || true).unwrap();
    assert!(dsh.contains(&who), "dsh");
    // The skill, the tool server and the Thread's briefing are made from the same words (the skill's are those of the surface that cannot tell which it is on).
    assert!(crate::library::builtin_cursio_skill_md().contains(&fact_words(Fact::Who, Surface::Either)));
    assert_eq!(fact_words(Fact::Who, Surface::Either), who, "the fact is the same words on every surface");
}

/// What `prompt_agent_from` types into pane 2 (a program with its own screen, bracketed paste on) when `caller` sends "do the work": the
/// bytes that the server's pane was given, as they came.
fn typed_by(caller: Option<u32>) -> String {
    use crate::os_socket::Stream as UnixStream;
    let server = crate::server::Server::new_test_server();
    let _sender = server.add_test_pane(1, None, "claude", None);
    let written = server.add_test_pane(2, Some(1), "claude", None);
    server.feed_test_pane(2, "\x1b[?2004hready\r\n");
    let (client_stream, server_stream) = UnixStream::pair().unwrap();
    let s = server.clone();
    std::thread::spawn(move || s.serve(server_stream));
    let mut line = Line::over(client_stream).unwrap();
    prompt_agent_from(&mut line, caller, 2, "do the work", false, None).expect("the prompt was said");
    let mut all = Vec::new();
    while let Ok(chunk) = written.recv_timeout(crate::testkit::slack_for(Duration::from_millis(600))) {
        all.extend(chunk);
    }
    String::from_utf8_lossy(&all).into_owned()
}

#[test]
fn the_server_is_given_the_marked_text_when_a_pane_sends_and_the_plain_text_when_a_person_does() {
    let from_a_pane = typed_by(Some(1));
    assert!(
        from_a_pane.contains("\x1b[200~[cursio: from pane 1 (pane-1)] do the work\x1b[201~"),
        "the paste that the program got: {from_a_pane:?}"
    );
    let from_a_person = typed_by(None);
    assert!(from_a_person.contains("\x1b[200~do the work\x1b[201~"), "{from_a_person:?}");
    assert!(!from_a_person.contains("[cursio"), "a person's prompt is typed as it was written: {from_a_person:?}");
}

#[test]
fn the_echo_of_a_marked_prompt_is_news_like_any_other_and_is_told_before_the_answer() {
    // The baseline is read before the prompt is typed, so it never holds the mark; what a program that says nothing of itself shows
    // afterwards (the echo of the prompt, then its answer) is new line by line, in order, marked or not.
    let before = "% claude\n> \n";
    let echo = "> [cursio: from pane 1 (lead)] do the work";
    let now = format!("{before}{echo}\nWrote the schema.\nDone.\n");
    assert_eq!(new_on_screen(before, &now, NEWS), vec![echo.to_string(), "Wrote the schema.".to_string(), "Done.".to_string()]);
    // The same without the mark: the mark adds one more thing to the echo and changes nothing about how it is told.
    let plain = "> do the work";
    let now = format!("{before}{plain}\nWrote the schema.\nDone.\n");
    assert_eq!(new_on_screen(before, &now, NEWS), vec![plain.to_string(), "Wrote the schema.".to_string(), "Done.".to_string()]);
    // A long prompt is clipped in the echo as before; the answer lines are not lost behind it.
    let long = format!("> [cursio: from pane 1 (lead)] {}", "word ".repeat(80));
    let now = format!("{before}{long}\nWrote the schema.\n");
    let told = new_on_screen(before, &now, NEWS);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[0].starts_with("> [cursio: from pane 1 (lead)] word") && told[0].chars().count() <= 201, "{:?}", told[0]);
    assert_eq!(told[1], "Wrote the schema.");
}

// ---- the mark read back (b852, fix202 t6): the Thread of a helper says who sent a prompt -----------------------------------------------------------

#[test]
fn a_marked_prompt_is_read_back_into_its_pane_its_name_and_its_words() {
    for (text, pane, name) in [("Write the schema", 2, Some("manager")), ("x", 12, None), ("one\ntwo\n", 3, Some("lead")), ("   spaced", 4, Some("Ревизор")), ("\u{1f468}\u{200d}\u{1f469} go", 5, Some("Бригада \u{1f468}\u{200d}\u{1f469}"))] {
        let said = tagged(text, Some(pane), name);
        let sender = untagged(&said).unwrap_or_else(|| panic!("a marked prompt has a sender: {said:?}"));
        assert_eq!((sender.pane, sender.name, sender.words), (pane, name, text), "{said:?}");
    }
}

#[test]
fn text_that_a_person_wrote_is_no_marked_prompt_whatever_it_looks_like() {
    for text in [
        "",
        "lead said do it",
        "[cursio: from pane] x",
        "[cursio: from pane x] y",
        "[cursio: from pane 2]x",
        "[cursio: from pane 2 (lead)]x",
        "[cursio: from pane 2 (lead)] ",
        "[cursio: from pane 2] ",
        "[cursio: from pane 99999999999 (lead)] x",
        "[cursio: from pane -2] x",
        " [cursio: from pane 2] x",
        "[Cursio: from pane 2] x",
        "[cursio: from pane 2 (never closed] x",
    ] {
        assert_eq!(untagged(text), None, "{text:?}");
    }
}

#[test]
fn a_name_that_holds_the_end_of_the_mark_ends_where_it_stands_and_no_word_is_lost() {
    let said = tagged("do the work", Some(2), Some("a)] b"));
    let sender = untagged(&said).expect("it is still a marked prompt");
    assert_eq!(sender.name, Some("a"));
    assert!(sender.words.ends_with("do the work") && sender.words.starts_with("b)] "), "the rest of the name is among the words: {sender:?}");
}

#[test]
fn no_hostile_name_or_words_make_a_marked_prompt_that_panics_or_loses_its_words() {
    for (kind, text) in crate::testkit::hostile::texts() {
        for name in [Some(text.as_str()), None] {
            let said = tagged(&text, Some(5), name);
            match untagged(&said) {
                None => assert!(text.trim().is_empty(), "{kind}: a prompt with words has a sender: {said:?}"),
                Some(sender) => {
                    assert_eq!((sender.pane, sender.words), (5, text.as_str()), "{kind}: {said:?}");
                    assert!(sender.name.is_none_or(|name| !name.contains('\n') && !name.is_empty()), "{kind}: {sender:?}");
                }
            }
        }
    }
}
