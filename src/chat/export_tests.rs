//! A Thread as Markdown (`chat::export`): who is under which heading, what is left out, what is quoted and what is a list, and the hostile cases (a title with ticks in it, a
//! command that spans lines, a title that is too long, a block that an answer left open). Pure: no window, no agent.

use super::export::{has_words, thread_markdown};
use super::*;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn tool(title: &str, kind: &str, state: ToolState) -> Item {
    Item::Tool(Tool { id: "t".into(), title: title.into(), kind: kind.into(), state, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

fn footer(how: How, words: &str) -> Item {
    Item::Footer { how, words: words.into(), secs: 3 }
}

#[test]
fn a_thread_is_a_document_with_the_person_and_the_agent_under_their_headings() {
    let items = vec![
        user("how do I build it"),
        Item::Thought("**Looking**\n\nthe manifest".into()),
        Item::Said("Run this:\n\n```sh\nls\n```".into()),
        tool("Read src/loader.rs", "read", ToolState::Done),
        tool("cargo test loader", "execute", ToolState::Failed),
        Item::Said("It failed.".into()),
        footer(How::Fine, "done"),
    ];
    let expected = "# Thread with Claude Code\n\n## You\n\nhow do I build it\n\n## Claude Code\n\nRun this:\n\n```sh\nls\n```\n\n- `Read src/loader.rs`\n- `cargo test loader` (failed)\n\nIt failed.\n";
    assert_eq!(thread_markdown("Claude Code", &items), expected, "thoughts and a turn that ended well are left out; the tools are one list");
}

#[test]
fn each_speaker_has_one_heading_for_as_long_as_it_goes_on_and_a_new_one_when_the_other_speaks() {
    let items = vec![user("one"), user("two"), Item::Said("a".into()), tool("Read a.rs", "read", ToolState::Done), Item::Said("b".into()), user("three"), Item::Said("c".into())];
    let said = thread_markdown("omp", &items);
    assert_eq!(said.matches("## You").count(), 2, "{said}");
    assert_eq!(said.matches("## omp").count(), 2, "{said}");
    let order: Vec<&str> = said.lines().filter(|line| line.starts_with("## ")).collect();
    assert_eq!(order, ["## You", "## omp", "## You", "## omp"]);
}

#[test]
fn a_thread_with_nothing_said_has_no_document() {
    assert_eq!(thread_markdown("Codex", &[]), "");
    assert_eq!(thread_markdown("Codex", &[Item::Thought("hm".into()), footer(How::Fine, "done")]), "", "thoughts alone are not a conversation");
    assert_eq!(thread_markdown("Codex", &[Item::Said("   \n".into())]), "", "nor is an answer of blanks");
    assert!(!has_words(&[]) && !has_words(&[Item::Thought("hm".into())]) && has_words(&[user("")]) && has_words(&[Item::Said("a".into())]), "what has_words says is what the document is made of");
}

#[test]
fn what_went_wrong_is_quoted_and_what_went_well_is_not_said() {
    let items = vec![
        user("go"),
        Item::Said("Trying.".into()),
        footer(How::Failed, "The model refused the request\n\nTry again later"),
        Item::Note { text: "Switched to Codex".into(), bad: false },
        Item::Note { text: "Could not reach the server".into(), bad: true },
        footer(How::Stopped, "Stopped"),
        footer(How::Fine, "done"),
    ];
    let said = thread_markdown("Claude Code", &items);
    assert!(said.contains("\n> The model refused the request\n>\n> Try again later\n"), "one quote with the blank line in it: {said}");
    assert!(said.contains("\n> Could not reach the server\n"), "{said}");
    assert!(said.contains("\n> Stopped\n"), "{said}");
    assert!(!said.contains("Switched to Codex") && !said.contains("done"), "a quiet note and a turn that went well are left out: {said}");
}

#[test]
fn a_plan_is_a_list_of_boxes_and_a_message_with_files_names_them() {
    let steps = vec![
        Step { what: "Read the loader".into(), status: StepStatus::Done },
        Step { what: "Fix the blank line".into(), status: StepStatus::Doing },
        Step { what: "Run the tests".into(), status: StepStatus::Pending },
    ];
    let items = vec![Item::User { text: "look at this".into(), queued: false, files: vec!["shot.png".into(), "src/a b.rs".into()] }, Item::Plan(steps), tool("Read x", "read", ToolState::Running)];
    let said = thread_markdown("Cursor Agent", &items);
    assert!(said.contains("Attached: `shot.png`, `src/a b.rs`"), "{said}");
    assert!(said.contains("\n- [x] Read the loader\n- [ ] Fix the blank line (in progress)\n- [ ] Run the tests\n"), "{said}");
    assert!(said.contains("\n- `Read x` (still running)\n"), "the tools are a list of their own, not a part of the plan's: {said}");
}

/// Hostile text: a title that holds ticks, a command that spans lines, a title a page long.
#[test]
fn a_title_that_holds_ticks_or_lines_or_is_too_long_cannot_break_the_document() {
    let items = vec![
        user("x"),
        tool("echo `date` and ``two``", "execute", ToolState::Done),
        tool("`starts and ends with ticks`", "execute", ToolState::Done),
        tool("cargo test\n  --release\n\n  -- loader", "execute", ToolState::Done),
        tool(&"e\u{301}\u{302}".repeat(200), "execute", ToolState::Done),
    ];
    let said = thread_markdown("Claude Code", &items);
    assert!(said.contains("\n- ``` echo `date` and ``two`` ```\n") || said.contains("\n- ```echo `date` and ``two```\n"), "ticks outside the longest run inside: {said}");
    assert!(said.contains("\n- `` `starts and ends with ticks` ``\n"), "a title that starts with a tick has a space inside the ticks: {said}");
    assert!(said.contains("\n- `cargo test --release -- loader`\n"), "one line: {said}");
    let long = said.lines().find(|line| line.starts_with("- `e")).expect("the long title is a line of the list");
    let inner = long.trim_start_matches("- `").trim_end_matches('`');
    assert!(inner.chars().count() <= 200 && inner.chars().count() % 3 == 0, "cut at 200 letters and only between whole clusters of three: {} chars", inner.chars().count());
    assert_eq!(said.matches("\n## ").count(), 2, "only the two speakers have a heading, nothing in a title became one: {said}");
}

/// Hostile text: an answer that opens a block and never closes it would hold what follows it.
#[test]
fn an_open_block_is_shut_before_the_next_heading() {
    let items = vec![
        user("show me\n```\nnot closed"),
        Item::Said("Here:\n\n```rust\nfn main() {".into()),
        user("and ~~~\nthis"),
        Item::Said("Closed already:\n\n```sh\nls\n```".into()),
        Item::Said("Longer fence:\n\n````md\n```\ninside\n```\n````".into()),
        Item::Said("Tilde:\n\n~~~\nopen".into()),
    ];
    let said = thread_markdown("Claude Code", &items);
    let fences = |from: &str, to: &str| {
        let start = said.find(from).expect(from);
        let end = said[start..].find(to).map_or(said.len(), |at| start + at);
        said[start..end].lines().filter(|line| line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~")).count()
    };
    assert_eq!(fences("show me", "## Claude Code") % 2, 0, "{said}");
    assert!(said.contains("fn main() {\n```\n\n## You"), "the open block of an answer is shut where the answer ends: {said}");
    assert!(said.contains("Closed already:\n\n```sh\nls\n```\n"), "a block that is closed is left as it was: {said}");
    assert!(said.contains("````md\n```\ninside\n```\n````"), "a longer fence holds the shorter one: {said}");
    assert!(said.trim_end().ends_with("~~~\nopen\n~~~"), "a tilde block is shut with tildes: {said}");
}
