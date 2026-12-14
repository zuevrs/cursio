//! The return trip (`handoff::back`): what a Thread keeps of an agent's stay, how it chooses between opening that agent's own session again and beginning a new one, the notes that say which
//! it was, and the brief of what the agent has not seen. No agent runs and no disk is read: the rows are made here, and the choices that the window makes from the card and the disk are the
//! arguments of the chooser.

use super::back::*;
use super::*;
use crate::acp::Detail;
use crate::chat::{How, Tool, ToolState};

fn asks(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn says(text: &str) -> Item {
    Item::Said(text.into())
}

fn footer() -> Item {
    Item::Footer { how: How::Fine, words: "Done".into(), secs: 2 }
}

fn edits(path: &str) -> Item {
    Item::Tool(Tool {
        id: path.into(),
        title: format!("Edit {path}"),
        kind: "edit".into(),
        state: ToolState::Done,
        details: vec![Detail::File(path.into()), Detail::Added("x".into())],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn note(text: &str) -> Item {
    Item::Note { text: text.into(), bad: false }
}

fn stay(agent: &str, session: Option<&str>, from: usize, seen: usize, tail: &str) -> Visit {
    Visit { agent: agent.into(), session: session.map(str::to_string), from, seen, tail: tail.into(), touched: Vec::new(), at: 1_797_171_000, refused: false }
}

/// The record of a Thread whose stays are these, the oldest first.
fn visits_of(stays: Vec<Visit>) -> Visits {
    let mut visits = Visits::default();
    for visit in stays {
        visits.leave(visit);
    }
    visits
}

#[test]
fn a_session_is_opened_again_only_when_the_card_the_id_the_file_and_the_rows_all_allow_it() {
    // (the card says the adapter can load, the id is known, a load was refused, the file is there, the rows are where it left them) -> why not
    let table = [
        ((true, true, false, true, true), None),
        ((false, true, false, true, true), Some(Why::CannotLoad)),
        ((true, false, false, true, true), Some(Why::NoSession)),
        ((true, true, true, true, true), Some(Why::Refused)),
        ((true, true, false, false, true), Some(Why::FileGone)),
        ((true, true, false, true, false), Some(Why::RowsMoved)),
        // Where more than one is wrong, the first in this order is what is said: the card, the id, the refusal, the file, the rows.
        ((false, false, true, false, false), Some(Why::CannotLoad)),
        ((true, false, true, false, false), Some(Why::NoSession)),
        ((true, true, true, false, false), Some(Why::Refused)),
        ((true, true, false, false, false), Some(Why::FileGone)),
    ];
    for ((can_load, id_known, refused, file_there, rows_there), expected) in table {
        assert_eq!(why_not(can_load, id_known, refused, file_there, rows_there), expected, "{can_load} {id_known} {refused} {file_there} {rows_there}");
    }
    // And over every one of the thirty-two: it is opened again in exactly one of them.
    let opened = (0..32u8)
        .filter(|bits| why_not(bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0, bits & 16 != 0).is_none())
        .count();
    assert_eq!(opened, 1);
}

#[test]
fn the_start_is_the_agents_own_session_when_it_can_be_opened_and_a_new_one_with_the_reason_when_not() {
    let visits = visits_of(vec![stay("Claude Code", Some("a1"), 0, 3, "f:Done")]);
    let here = |_: &Visit| true;
    let on_disk = |_: &str| true;
    // An agent that was never in the Thread begins as a switch always began.
    assert_eq!(start_for("Codex", &visits, true, on_disk, here), Start::First);
    assert_eq!(start_for("Claude Code", &Visits::default(), true, on_disk, here), Start::First);
    // One that was, and can be gone back to, is.
    assert_eq!(start_for("Claude Code", &visits, true, on_disk, here), Start::Back(visits.as_slice()[0].clone()));
    // One that cannot, or whose file is gone, or whose rows moved, begins a new session and says why.
    assert_eq!(start_for("Claude Code", &visits, false, on_disk, here), Start::Fresh(Why::CannotLoad));
    assert_eq!(start_for("Claude Code", &visits, true, |_| false, here), Start::Fresh(Why::FileGone));
    assert_eq!(start_for("Claude Code", &visits, true, on_disk, |_| false), Start::Fresh(Why::RowsMoved));
    // The file that is looked for is the one of the session that the stay had.
    assert_eq!(start_for("Claude Code", &visits, true, |id| id == "a1", here), Start::Back(visits.as_slice()[0].clone()));
    assert_eq!(start_for("Claude Code", &visits, true, |id| id == "other", here), Start::Fresh(Why::FileGone));
    // A stay with no id, and a session that was asked for and did not open.
    let unknown = visits_of(vec![stay("Claude Code", None, 0, 3, "f:Done")]);
    assert_eq!(start_for("Claude Code", &unknown, true, on_disk, here), Start::Fresh(Why::NoSession));
    let mut refused = visits.clone();
    refused.refuse("Claude Code", "a1");
    assert_eq!(start_for("Claude Code", &refused, true, on_disk, here), Start::Fresh(Why::Refused));
}

#[test]
fn an_older_session_stays_on_the_record_after_a_newer_one_and_is_gone_back_to_when_the_newer_cannot_be_opened() {
    let mut visits = visits_of(vec![stay("Claude Code", Some("a1"), 0, 3, "f:Done"), stay("Codex", Some("b1"), 4, 8, "f:Done"), stay("Claude Code", Some("a2"), 8, 12, "f:Done")]);
    let here = |_: &Visit| true;
    let on_disk = |_: &str| true;
    // The latest session is the one that is gone back to, with the rows it saw.
    assert!(matches!(start_for("Claude Code", &visits, true, on_disk, here), Start::Back(visit) if visit.session.as_deref() == Some("a2") && visit.seen == 12));
    // It was asked for and did not open: the record keeps both ids, and the next return goes to the older one, which is told more.
    visits.refuse("Claude Code", "a2");
    assert!(matches!(start_for("Claude Code", &visits, true, on_disk, here), Start::Back(visit) if visit.session.as_deref() == Some("a1") && visit.seen == 3));
    assert_eq!(visits.as_slice().iter().filter(|visit| visit.agent == "Claude Code").count(), 2, "the id of the session that did not open is not taken off the record");
    // Where none opens, the reason is the latest stay's, the first of the order that `why_not` keeps: the newer one was refused, and that is said before its file is gone.
    assert_eq!(start_for("Claude Code", &visits, true, |_| false, here), Start::Fresh(Why::Refused));
    assert_eq!(start_for("Claude Code", &visits, true, |id| id == "a2", here), Start::Fresh(Why::Refused));
    // Where nothing was refused, it is the file that is gone.
    let unrefused = visits_of(vec![stay("Claude Code", Some("a1"), 0, 3, "f:Done"), stay("Codex", Some("b1"), 4, 8, "f:Done"), stay("Claude Code", Some("a2"), 8, 12, "f:Done")]);
    assert_eq!(start_for("Claude Code", &unrefused, true, |_| false, here), Start::Fresh(Why::FileGone));
}

#[test]
fn the_note_says_which_session_and_when_and_is_read_back_by_its_words() {
    assert_eq!(back_note("Claude Code", "14:10"), "Back in Claude Code's session of 14:10");
    assert_eq!(fresh_note("Claude Code", Why::Refused), "A new session of Claude Code: the old one could not be opened");
    assert_eq!(fresh_note("Claude Code", Why::FileGone), "A new session of Claude Code: the old one could not be opened");
    assert_eq!(fresh_note("pi", Why::CannotLoad), "A new session of pi: it cannot open an old one");
    for text in ["Back in Claude Code's session of 14:10", "Back in Claude Code's session of 2026-12-12 14:10", "A new session of Codex: the old one could not be opened", "A new session of omp: it cannot open an old one"] {
        assert!(is_note(text), "{text}");
    }
    assert_eq!(read_note("Back in Claude Code's session of 14:10"), Some(Note::Back { agent: "Claude Code", clock: "14:10" }));
    assert_eq!(read_note("A new session of Codex: the old one could not be opened"), Some(Note::Fresh { agent: "Codex", why: "the old one could not be opened" }));
    // What only looks like it is none: a person's words, a note of the engine, a time that is no time.
    for text in [
        "",
        "Back in the saddle",
        "Back in Claude Code's session of lunch",
        "Back in Claude Code's session of 14:1",
        "Back in 's session of 14:10",
        "Back in Claude Code's session of 14:10\nand more",
        "A new session of Codex: it was a good one",
        "A new session of : the old one could not be opened",
        "A new session of Codex",
        "Started a new session: Pi cannot go back to an earlier one",
        "Continued with Codex \u{b7} Full",
    ] {
        assert!(!is_note(text), "{text:?} is no note of a return");
    }
    // Both kinds of divider are seams; no other note is.
    assert!(is_seam("Continued with Codex \u{b7} Full") && is_seam("Back in Claude Code's session of 14:10") && is_seam("A new session of Codex: it cannot open an old one"));
    assert!(!is_seam("Model set to Claude Opus 4.1.") && !is_seam(""));
}

#[test]
fn the_time_of_a_session_is_the_time_of_day_and_names_the_day_where_it_is_not_today() {
    let (at, now) = (1_797_171_000, 1_797_204_600); // 2026-12-13 14:10 and 23:30 UTC
    assert_eq!(clock_words(at, now, 0), "14:10");
    assert_eq!(clock_words(at, at, 0), "14:10");
    // The day is the day of the person's clock: three hours on, the same two moments are two days.
    assert_eq!(clock_words(at, now, 3 * 3600), "2026-12-13 17:10");
    assert_eq!(clock_words(at, at, -5 * 3600), "09:10");
    assert_eq!(clock_words(1_797_119_400, at, 0), "2026-12-12 23:50");
    assert_eq!(clock_words(1_767_225_600, at, 0), "2026-01-01 00:00");
    assert_eq!(clock_words(1_835_395_260, at, 0), "2028-02-29 00:01", "a leap day");
}

#[test]
fn a_stay_that_said_nothing_leaves_no_visit_and_one_that_did_leaves_where_it_stood_and_what_it_changed() {
    let rows = vec![asks("fix the parser"), edits("src/parser.rs"), says("fixed"), footer()];
    let seed = crate::chat_restart::seed_for_switch(&rows);
    let visit = departure("Claude Code", Some("a1"), &rows, &seed.from, 1_797_171_000).expect("it said something");
    assert_eq!((visit.agent.as_str(), visit.session.as_deref(), visit.from, visit.seen), ("Claude Code", Some("a1"), 0, 3), "the call is not kept for the next agent, and the three rows are");
    assert_eq!(visit.touched, vec!["src/parser.rs".to_string()], "but the file that it changed is");
    assert!(rows_match(&seed.items, &visit), "the rows that go on are the rows that a return is asked about");
    // A stay of questions that the agent never answered has no session worth going back to.
    let unanswered = vec![asks("hello")];
    assert_eq!(departure("Claude Code", Some("a1"), &unanswered, &crate::chat_restart::seed_for_switch(&unanswered).from, 0), None);
    // An id that cannot be one is no id.
    let odd = departure("Claude Code", Some("not an id"), &rows, &seed.from, 0).expect("a stay");
    assert_eq!(odd.session, None);
    // The rows that are not where the stay left them are told apart: where the rows were cut short, or shifted, the row at the place of the last one it saw is another.
    assert!(!rows_match(&seed.items[..2], &visit));
    assert!(!rows_match(&[note("shifted"), asks("fix the parser"), says("fixed"), footer()], &visit));
}

#[test]
fn what_the_agent_has_not_seen_is_what_stands_after_the_rows_it_left_with_without_the_marks_of_a_hand_over() {
    let pointer = first_prompt("Claude Code", "/work/app", Where::Inline("# Handoff brief\n\n## Goal\n\n> fix the parser\n"));
    let quiet = format!("{}\n\nnow the lexer", quiet_prelude(&pointer));
    let rows = vec![
        asks("fix the parser"),
        says("fixed"),
        footer(),
        note("Continued with Codex \u{b7} Full"),
        asks(&pointer),
        asks("also the lexer"),
        edits("src/lexer.rs"),
        says("lexed"),
        footer(),
        note("Model set to Codex."),
        asks(&quiet),
    ];
    let unseen = unseen(&rows, 3);
    assert!(!unseen.iter().any(|row| matches!(row, Item::Note { text, .. } if is_seam(text))), "the seam is no news");
    assert!(!unseen.iter().any(|row| matches!(row, Item::User { text, .. } if carried_from(text).is_some())), "nor is the pointer that began the stay");
    assert!(unseen.contains(&asks("also the lexer")) && unseen.contains(&says("lexed")), "what was asked and said since is");
    assert!(unseen.contains(&asks("now the lexer")), "the words that went with a pointer are the person's own, without it");
    assert!(unseen.iter().any(|row| matches!(row, Item::Tool(_))), "and the calls stay, which name the files");
    assert!(!unseen.contains(&asks("fix the parser")), "what the agent saw is not");
    // A count that is past the rows, or at the end of them, leaves nothing.
    assert!(super::back::unseen(&rows, rows.len()).is_empty() && super::back::unseen(&rows, rows.len() + 5).is_empty());
}

fn origin(agent: &str, session: &str) -> Origin {
    Origin { product: agent.into(), session: Some(session.into()), folder: "/work/app".into(), branch: None }
}

#[test]
fn the_brief_of_what_was_not_seen_has_the_other_agents_words_and_files_and_nothing_the_agent_did_itself() {
    let rows = [asks("also the lexer"), edits("src/lexer.rs"), says("lexed it, the tests pass"), footer()];
    let touched = vec!["src/lexer.rs".to_string(), "docs/lexer.md".to_string()];
    let markdown = delta_markdown(origin("Codex", "b1"), &rows, &touched, false, DEFAULT_LIMIT).expect("something happened since");
    assert!(markdown.contains("since you were last here") && markdown.contains("while Codex had it"), "{markdown}");
    assert!(markdown.contains("> lexed it, the tests pass") || markdown.contains("lexed it, the tests pass"), "where it stopped: {markdown}");
    assert!(markdown.contains("also the lexer"), "what was asked since: {markdown}");
    assert!(markdown.contains("- src/lexer.rs") && markdown.contains("- docs/lexer.md"), "the files that were changed, those of the calls and those that the stays in between named: {markdown}");
    assert!(markdown.contains("- Came from: Codex, session b1"), "{markdown}");
    assert!(!markdown.contains("fix the parser") && !markdown.contains("src/parser.rs"), "nothing of what the agent had seen: {markdown}");
    assert_eq!(session_of_brief(&markdown).as_deref(), Some("b1"), "it names the session it came from as every brief does");
    // The files of an agent whose calls are no longer among the rows (a third agent went on from it) are still told, from the record.
    let words_only = [asks("also the lexer"), says("lexed it"), footer()];
    let from_the_record = delta_markdown(origin("Codex", "b1"), &words_only, &touched, false, DEFAULT_LIMIT).expect("words and files");
    assert!(from_the_record.contains("- src/lexer.rs") && from_the_record.contains("- docs/lexer.md"), "{from_the_record}");
    // Nothing at all since: nothing to say to the agent.
    assert_eq!(delta_markdown(origin("Codex", "b1"), &[], &[], false, DEFAULT_LIMIT), None);
    assert_eq!(delta_markdown(origin("Codex", "b1"), &[note("Model set to Codex.")], &[], false, DEFAULT_LIMIT), None);
}

#[test]
fn the_brief_of_what_was_not_seen_is_cut_to_its_limit_and_says_so() {
    let rows: Vec<Item> = (0..30).flat_map(|n| [asks(&format!("ask number {n} {}", "word ".repeat(80))), says(&format!("answer {n} {}", "word ".repeat(80))), footer()]).collect();
    let markdown = delta_markdown(origin("Codex", "b1"), &rows, &[], false, 1_500).expect("something happened since");
    assert!(markdown.chars().count() <= 1_500, "{} characters", markdown.chars().count());
    assert!(markdown.contains("## Left out to fit"), "{markdown}");
}

#[test]
fn the_first_message_of_a_return_is_read_back_as_the_pointer_of_a_hop_in_both_forms() {
    let inline = first_prompt_back("Codex", "/work/app", Where::Inline("# Handoff brief: since you were last here\n"));
    assert_eq!(carried_from(&inline), Some(Carried { from: "Codex".into(), folder: "/work/app".into(), file: None }));
    assert!(inline.contains("since you were last in it"), "{inline}");
    let file = first_prompt_back("Codex", "/work/app", Where::File(Path::new("/data/handoffs/2026-12-13-codex-to-claude-code.md")));
    assert_eq!(
        carried_from(&file),
        Some(Carried { from: "Codex".into(), folder: "/work/app".into(), file: Some(PathBuf::from("/data/handoffs/2026-12-13-codex-to-claude-code.md")) })
    );
}

#[test]
fn what_the_stays_in_between_changed_is_told_from_the_first_row_that_the_agent_did_not_see() {
    let mut codex = stay("Codex", Some("b1"), 4, 8, "f:Done");
    codex.touched = vec!["src/lexer.rs".into(), "src/shared.rs".into()];
    let mut gemini = stay("Gemini CLI", Some("c1"), 8, 11, "f:Done");
    gemini.touched = vec!["src/shared.rs".into(), "README.md".into()];
    let mut claude = stay("Claude Code", Some("a1"), 0, 3, "f:Done");
    claude.touched = vec!["src/parser.rs".into()];
    let visits = visits_of(vec![claude, codex, gemini]);
    assert_eq!(visits.touched_since(3), vec!["src/lexer.rs".to_string(), "src/shared.rs".to_string(), "README.md".to_string()], "each once, in the order it was first changed, and none of the agent's own");
    assert_eq!(visits.touched_since(8), vec!["src/shared.rs".to_string(), "README.md".to_string()]);
    assert!(visits.touched_since(11).is_empty());
}

#[test]
fn the_record_is_kept_within_its_caps_and_read_back_whole_from_a_file_with_what_is_no_stay_left_out() {
    let mut visits = Visits::default();
    for n in 0..(MOST_VISITS + 6) {
        visits.leave(stay("Codex", Some(&format!("s{n}")), n, n + 1, "f:Done"));
    }
    assert_eq!(visits.as_slice().len(), MOST_VISITS, "the oldest go first");
    assert_eq!(visits.as_slice()[0].session.as_deref(), Some("s6"));
    // The same stay told twice is one.
    let mut again = visits_of(vec![stay("Codex", Some("b1"), 0, 3, "f:Done")]);
    again.leave(stay("Codex", Some("b1"), 0, 3, "f:Done"));
    assert_eq!(again.as_slice().len(), 1);
    // A file says what it says: a stay with no agent, none seen, or a beginning after its end is none, and an id that is no id is no id.
    let mut mixed = vec![stay("Codex", Some("b1"), 0, 3, "f:Done"), stay("  ", Some("x"), 0, 3, ""), stay("Codex", Some("y"), 0, 0, ""), stay("Codex", Some("z"), 5, 2, ""), stay("Codex", Some("has space"), 0, 4, "f:Done")];
    mixed[0].touched = vec!["a.rs".into()];
    let read = Visits::from_saved(mixed);
    assert_eq!(read.as_slice().len(), 2);
    assert_eq!((read.as_slice()[0].session.as_deref(), read.as_slice()[1].session.as_deref()), (Some("b1"), None));
    // And in the words of the file: what is empty is not written, and a file of a build that did not know a field reads as the stay it was.
    let mut refused = stay("Codex", Some("b1"), 0, 3, "f:Done");
    refused.refused = true;
    refused.touched = vec!["a.rs".into()];
    let text = serde_json::to_string(&refused).expect("words");
    assert_eq!(serde_json::from_str::<Visit>(&text).expect("read"), refused);
    let plain = serde_json::to_string(&stay("Codex", Some("b1"), 0, 3, "f:Done")).expect("words");
    assert!(!plain.contains("refused") && !plain.contains("touched"), "{plain}");
    assert_eq!(serde_json::from_str::<Visit>(r#"{"agent":"Codex","session":"b1","seen":3}"#).expect("an older file").seen, 3);
}

/// The order of events of a Thread that goes to another agent and back, as the window runs it (`continue_in_place`): the rows of each agent's pane, the stay that is kept as it leaves, and
/// what each start is. The first agent's own session is what the third start opens, and what it is told is the other agent's work and nothing else.
#[test]
fn a_thread_that_goes_from_one_agent_to_another_and_back_opens_the_first_ones_session_and_tells_it_only_the_others_rows() {
    let agent_of_a = "Claude Code";
    let agent_of_b = "Codex";
    let folder = "/work/app";
    let on_disk = |id: &str| id == "a1" || id == "b1";
    let mut visits = Visits::default();

    // The first start: A, a new session (the Thread has no stay yet). It is asked, and answers.
    assert_eq!(start_for(agent_of_a, &visits, true, on_disk, |_| true), Start::First);
    let a_rows = vec![asks("fix the parser"), edits("src/parser.rs"), says("parser fixed"), footer()];

    // The switch to B: A leaves after the rows that go on, and B was never there.
    let seed_a = crate::chat_restart::seed_for_switch(&a_rows);
    visits.leave(departure(agent_of_a, Some("a1"), &a_rows, &seed_a.from, 1_797_171_000).expect("A said something"));
    assert_eq!(start_for(agent_of_b, &visits, true, on_disk, |_| true), Start::First, "B was never in the Thread: a new session, the whole brief, and the note that always was");
    let brief_for_b = first_prompt(agent_of_a, folder, Where::Inline("# Handoff brief\n\n## Goal\n\n> fix the parser\n"));
    let mut b_rows = seed_a.items.clone();
    b_rows.push(note("Continued with Codex \u{b7} Full"));
    b_rows.push(asks(&brief_for_b));
    b_rows.extend([asks("also the lexer"), edits("src/lexer.rs"), says("lexer done"), footer()]);

    // The switch back to A: B leaves, and A was in the Thread with a session whose file is there and whose rows are where it left them.
    let seed_b = crate::chat_restart::seed_for_switch(&b_rows);
    visits.leave(departure(agent_of_b, Some("b1"), &b_rows, &seed_b.from, 1_797_174_600).expect("B said something"));
    let start = start_for(agent_of_a, &visits, true, on_disk, |visit| rows_match(&b_rows, visit));
    let Start::Back(visit) = start else { panic!("the third start goes back to A's session: {start:?}") };
    assert_eq!((visit.session.as_deref(), visit.seen), (Some("a1"), 3), "the id of A's last session and how far the Thread had gone when A last saw it");
    assert_eq!(Start::Back(visit.clone()).note(agent_of_a, 1_797_204_600, 0).as_deref(), Some("Back in Claude Code's session of 14:10"));

    // What A is told: B's rows and B's files, and none of its own.
    let news = unseen(&b_rows, visit.seen);
    let markdown = delta_markdown(origin(agent_of_b, "b1"), &news, &visits.touched_since(visit.seen), false, DEFAULT_LIMIT).expect("B did something");
    for must in ["also the lexer", "lexer done", "- src/lexer.rs"] {
        assert!(markdown.contains(must), "{must}: {markdown}");
    }
    for must_not in ["fix the parser", "parser fixed", "src/parser.rs", "You are continuing work"] {
        assert!(!markdown.contains(must_not), "{must_not}: {markdown}");
    }
    let prompt = first_prompt_back(agent_of_b, folder, Where::Inline(&markdown));
    assert_eq!(carried_from(&prompt).map(|carried| carried.from).as_deref(), Some("Codex"), "the Thread shows it as the card of a hop");

    // A new session of A instead (its file went while B worked): the whole brief, and the note that says so; the older id is still on the record.
    let gone = start_for(agent_of_a, &visits, true, |id| id == "b1", |visit| rows_match(&b_rows, visit));
    assert_eq!(gone, Start::Fresh(Why::FileGone));
    assert_eq!(gone.note(agent_of_a, 0, 0).as_deref(), Some("A new session of Claude Code: the old one could not be opened"));
    assert!(visits.of(agent_of_a).iter().any(|stay| stay.session.as_deref() == Some("a1")));
}

#[test]
fn the_plan_of_a_switch_makes_the_brief_of_what_was_not_seen_only_where_the_agents_own_session_is_gone_back_to() {
    let visits = visits_of(vec![stay("Claude Code", Some("a1"), 0, 3, "f:Done")]);
    let rows = vec![asks("fix the parser"), says("fixed"), footer(), asks("then the lexer"), says("lexer done"), footer()];
    let made = std::cell::Cell::new(0);
    let brief = |news: &[Item], touched: &[String]| {
        made.set(made.get() + 1);
        delta_markdown(origin("Codex", "b1"), news, touched, false, DEFAULT_LIMIT)
    };
    // It goes back, and is told the rows after the ones it saw.
    let plan = plan_for("Claude Code", &visits, &rows, true, |_| true, brief);
    assert!(matches!(&plan.start, Start::Back(visit) if visit.session.as_deref() == Some("a1")), "{plan:?}");
    let told = plan.delta.expect("something happened since");
    assert!(told.contains("then the lexer") && !told.contains("fix the parser"), "{told}");
    assert_eq!(made.get(), 1);
    // Nothing happened since it left: it goes back and is told nothing.
    let quiet = plan_for("Claude Code", &visits, &rows[..3], true, |_| true, brief);
    assert!(matches!(quiet.start, Start::Back(_)) && quiet.delta.is_none());
    // It cannot go back, or was never there: the start is the one of a switch, and no brief of what was not seen is made at all.
    made.set(0);
    assert_eq!(plan_for("Claude Code", &visits, &rows, false, |_| true, brief), Plan { start: Start::Fresh(Why::CannotLoad), delta: None });
    assert_eq!(plan_for("Codex", &visits, &rows, true, |_| true, brief), Plan { start: Start::First, delta: None });
    assert_eq!(plan_for("Claude Code", &visits, &rows[..2], true, |_| true, brief), Plan { start: Start::Fresh(Why::RowsMoved), delta: None });
    assert_eq!(made.get(), 0);
}

#[test]
fn the_agent_that_was_asked_for_a_session_has_come_back_only_when_it_says_that_same_session() {
    assert!(came_back("a1", Some("a1")));
    assert!(!came_back("a1", Some("a2")) && !came_back("a1", Some("")) && !came_back("a1", None));
}

#[test]
fn a_line_that_drives_the_agent_by_its_own_rpc_words_is_told_from_one_that_does_not() {
    for line in [
        r#""$CURSIO_BIN" acp --name "omp" --tools all -- omp --mode rpc"#,
        r#""$CURSIO_BIN" acp --name omp --mode rpc -- omp"#,
        "cursio acp --name omp -- omp --mode rpc-ui",
        "cursio acp --omp-rpc -- omp",
    ] {
        assert!(speaks_own_rpc(line), "{line}");
    }
    for line in [
        r#""$CURSIO_BIN" acp --name "Claude Code" -- npx claude-agent-acp"#,
        "cursio acp --name omp -- omp acp",
        "cursio acp --name pi -- pi --mode json",
        "cursio acp -- ./run.sh --moderate rpc",
        "",
    ] {
        assert!(!speaks_own_rpc(line), "{line}");
    }
}
