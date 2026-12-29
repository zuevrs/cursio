//! The foot of a brief that left something out says where the whole of the earlier Thread is (`fix165_agent_pipes_and_words`, B7): the session
//! id and the tool that reads it, so that the next agent can look up what the brief had no room for. Since `fix179` t8 (b627) the tool is named only where
//! the Thread that takes the brief up has it (`Extras::reads_threads`): a Thread begun with no Cursio tools is told where the earlier Thread is, its agent, its
//! session and its folder, and nothing of a tool that is not there. A brief that left nothing out says nothing of it, and neither does one whose origin has no
//! session id. The first message (`first_prompt`) keeps its words, which `carried_from` reads back.

use super::*;
use std::path::Path;

fn origin(session: Option<&str>) -> Origin {
    Origin { product: "Claude Code".into(), session: session.map(str::to_string), folder: "/work/proj".into(), branch: Some("main".into()) }
}

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

/// What the foot says of the earlier Thread, as the brief words it, for a Thread that has the tool that reads it.
fn line_of(session: &str) -> String {
    format!("- Earlier Thread, session {session}: read it with the `thread_read` tool\n")
}

/// What the foot says of it for a Thread that has no such tool: where the earlier Thread is, and no word of a tool.
fn where_line_of(session: &str) -> String {
    format!("- Earlier Thread: Claude Code, session {session}, in /work/proj\n")
}

/// What the window says of the Thread that takes the brief up: it has the tool, or it has none.
fn with_tool() -> Extras {
    Extras { reads_threads: true, ..Extras::default() }
}

/// A Thread of forty long messages: the brief has the first and the last five, and says what it left out.
fn long_thread() -> Vec<Item> {
    (1..=40).map(|n| user(&format!("message number {n}: {}", "word ".repeat(120)))).collect()
}

fn brief_of(items: &[Item], session: Option<&str>) -> Brief {
    Brief::from(&View { origin: origin(session), items, changed: &[] })
}

#[test]
fn a_brief_that_left_something_out_names_the_earlier_thread_and_the_tool_once_for_a_thread_that_has_the_tool() {
    // Mended to the new fact (fix179 t8): this brief is made for a Thread that HAS the tool, which is now said (`reads_threads`), and not by default.
    let text = brief_of(&long_thread(), Some("abc-123")).to_markdown_for(HandoffMode::Full, &with_tool(), DEFAULT_LIMIT);
    let (_, foot) = text.split_once("## Left out to fit\n\n").unwrap_or_else(|| panic!("the brief left something out:\n{text}"));
    assert_eq!(text.matches(&line_of("abc-123")).count(), 1, "the line is there once:\n{text}");
    assert!(foot.ends_with(&line_of("abc-123")), "and it is the end of the foot:\n{foot}");
    assert!(!text.contains(&where_line_of("abc-123")), "and it is not said twice in two ways:\n{text}");
    assert!(text.chars().count() <= DEFAULT_LIMIT, "{}", text.chars().count());
}

#[test]
fn a_brief_for_a_thread_with_no_tool_says_where_the_earlier_thread_is_and_names_no_tool() {
    // `to_markdown` is the brief of a reader that was not said to have the tool: the same as `reads_threads` false.
    let plain = brief_of(&long_thread(), Some("abc-123")).to_markdown(DEFAULT_LIMIT);
    let said = brief_of(&long_thread(), Some("abc-123")).to_markdown_for(HandoffMode::Full, &Extras::default(), DEFAULT_LIMIT);
    assert_eq!(plain, said);
    let (_, foot) = said.split_once("## Left out to fit\n\n").unwrap_or_else(|| panic!("the brief left something out:\n{said}"));
    assert!(!said.contains("thread_read"), "a Thread with no such tool is not sent to it:\n{said}");
    assert_eq!(said.matches(&where_line_of("abc-123")).count(), 1, "the place is said once:\n{said}");
    assert!(foot.ends_with(&where_line_of("abc-123")), "and it is the end of the foot:\n{foot}");
    // A brief that was made with no folder says the place without it.
    let no_folder = Brief::from(&View { origin: Origin { folder: String::new(), ..origin(Some("abc-123")) }, items: &long_thread(), changed: &[] }).to_markdown(DEFAULT_LIMIT);
    assert!(no_folder.ends_with("- Earlier Thread: Claude Code, session abc-123\n"), "{no_folder}");
}

#[test]
fn the_two_lean_briefs_that_left_something_out_say_it_too_and_once() {
    let steps: Vec<Step> = (0..80).map(|n| Step { what: format!("step {n}"), status: StepStatus::Pending }).collect();
    let items = vec![user("Make the parser keep going"), Item::Plan(steps)];
    let brief = brief_of(&items, Some("abc-123"));
    for mode in [HandoffMode::SummaryAndDiff, HandoffMode::PlanOnly] {
        // Mended to the new fact (fix179 t8): the tool is named for a Thread that has it, and the place alone for one that has not.
        let text = brief.to_markdown_for(mode, &with_tool(), DEFAULT_LIMIT);
        assert!(text.contains("## Left out to fit"), "{mode:?}: the plan did not fit:\n{text}");
        assert_eq!(text.matches(&line_of("abc-123")).count(), 1, "{mode:?}:\n{text}");
        let text = brief.to_markdown_for(mode, &Extras::default(), DEFAULT_LIMIT);
        assert!(!text.contains("thread_read"), "{mode:?}: no tool is there to be named:\n{text}");
        assert_eq!(text.matches(&where_line_of("abc-123")).count(), 1, "{mode:?}:\n{text}");
    }
}

#[test]
fn a_brief_that_left_nothing_out_says_nothing_of_the_tool() {
    let items = vec![user("Make the parser keep going"), Item::Said("Done.".into())];
    for mode in [HandoffMode::Full, HandoffMode::SummaryAndDiff, HandoffMode::PlanOnly] {
        for extras in [Extras::default(), with_tool()] {
            let text = brief_of(&items, Some("abc-123")).to_markdown_for(mode, &extras, DEFAULT_LIMIT);
            assert!(!text.contains("Left out to fit"), "{mode:?}:\n{text}");
            assert!(!text.contains("thread_read") && !text.contains("Earlier Thread"), "{mode:?}:\n{text}");
        }
    }
}

#[test]
fn an_origin_with_no_session_id_or_one_that_the_tool_would_refuse_names_no_thread() {
    let long = long_thread();
    for session in [None, Some(""), Some("two words"), Some("a`b"), Some("line\nbreak")] {
        for extras in [Extras::default(), with_tool()] {
            let text = brief_of(&long, session).to_markdown_for(HandoffMode::Full, &extras, DEFAULT_LIMIT);
            assert!(text.contains("## Left out to fit"), "{session:?}: the brief left something out:\n{text}");
            assert!(!text.contains("thread_read") && !text.contains("Earlier Thread"), "{session:?}:\n{text}");
        }
    }
}

#[test]
fn the_first_prompt_keeps_its_words_and_is_still_read_back_with_a_brief_that_names_the_tool() {
    let text = brief_of(&long_thread(), Some("abc-123")).to_markdown_for(HandoffMode::Full, &with_tool(), DEFAULT_LIMIT);
    assert!(text.contains("thread_read"), "{text}");
    let by_file = first_prompt("Claude Code", "/work/proj", Where::File(Path::new("/data/handoffs/brief.md")));
    assert_eq!(
        by_file,
        "You are continuing work that was started in Claude Code, in /work/proj. Read the handoff brief at /data/handoffs/brief.md first: it says what was asked, \
         which files were touched, the plan and where it stopped. It is a brief and not a transcript, so look at the files yourself before you rely on it. \
         Then carry on from where it stopped."
    );
    assert_eq!(carried_from(&by_file), Some(Carried { from: "Claude Code".into(), folder: "/work/proj".into(), file: Some(PathBuf::from("/data/handoffs/brief.md")) }));
    let inline = first_prompt("Claude Code", "/work/proj", Where::Inline(&text));
    assert_eq!(carried_from(&inline), Some(Carried { from: "Claude Code".into(), folder: "/work/proj".into(), file: None }));
    assert!(inline.ends_with(&text), "the brief follows the words as it was made");
}
