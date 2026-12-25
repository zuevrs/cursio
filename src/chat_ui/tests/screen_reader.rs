//! What a screen reader is told of the Thread (`screen_reader`): the kind and the name of each row, a long answer read a block at a time, and the line of the work as a status whose
//! name does not tick. Data only: `window_tests::screen_reader_rows` reads what a window gives the reader.

use crate::acp::{Step, StepStatus};
use crate::chat::{Answer, Ask, AskKind, CiLine, Failure, GitCard, GitRow, HelpCard, HelpRow, How, Item, Tool, ToolState};
use crate::chat_ui::code_blocks::{SharedBlock, SharedBullet};
use crate::chat_ui::live_line::{LiveLine, stopping_words};
use crate::chat_ui::screen_reader::{block_words, read_aloud, status_words, voice_of};
use crate::gitops::turn::{Made, Turn};
use crate::wire::AgentState;
use gpui_kit::{Role, SharedString};

/// The kind and the name of the row of `item`, for an agent called `who`.
fn says(item: &Item, who: &str) -> Option<(Role, String)> {
    voice_of(item, who).map(|voice| (voice.role, voice.name))
}

fn tool(kind: &str, title: &str, state: ToolState) -> Item {
    Item::Tool(Tool {
        id: title.into(),
        title: title.into(),
        kind: kind.into(),
        state,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn user(text: &str, files: &[&str]) -> Item {
    Item::User { text: text.into(), queued: false, files: files.iter().map(|file| file.to_string()).collect() }
}

fn ask(what: AskKind, title: &str, offers: &[&str], answer: Option<Answer>) -> Item {
    Item::Ask(Box::new(Ask { id: 1, what, title: title.into(), details: Vec::new(), offers: offers.iter().map(|offer| offer.to_string()).collect(), shape: Default::default(), answer }))
}

fn step(what: &str, status: StepStatus) -> Step {
    Step { what: what.into(), status }
}

fn line(verb: &str, rest: &str) -> LiveLine {
    LiveLine { verb: verb.into(), rest: rest.into(), time: None, count: None, tries: None, stop: false, quiet: None, waits: None, not_stopped: None, ways: &[], again: false, why: None }
}

// ---- the rows ---------------------------------------------------------------------------------------------------------------------

#[test]
fn what_the_person_said_is_an_article_that_says_it_and_names_the_files_that_went_along() {
    assert_eq!(says(&user("fix the\n  build", &[]), ""), Some((Role::Article, "You: fix the build".to_string())), "the breaks of the lines are blanks");
    assert_eq!(
        says(&user("look at these", &["/tmp/shots/before.png", "notes.md"]), ""),
        Some((Role::Article, "You: look at these. Attached: before.png, notes.md.".to_string())),
        "a file is told by its name and not by the folder it came from"
    );
    assert_eq!(says(&user("", &["a.png"]), ""), Some((Role::Article, "Your message. Attached: a.png.".to_string())), "files with no words are still something that the person sent");
    assert_eq!(says(&user("why?", &["a.png"]), "").map(|(_, name)| name), Some("You: why? Attached: a.png.".to_string()), "a mark that ends the words is not given a full stop");
}

#[test]
fn a_message_that_waits_for_its_turn_is_not_a_row_and_says_nothing() {
    let waiting = Item::User { text: "and then the tests".into(), queued: true, files: Vec::new() };
    assert_eq!(says(&waiting, ""), None);
}

#[test]
fn an_answer_is_an_article_that_says_its_agent_first_and_then_the_words_without_the_marks_of_markdown() {
    let said = Item::Said("## Plan\n\n- **bold** step one\n- step two with `code`\n\nSee [the docs](https://example.com/x) now".into());
    assert_eq!(says(&said, "Claude Code"), Some((Role::Article, "Claude Code: Plan. bold step one. step two with code. See the docs now.".to_string())));
    assert_eq!(says(&Item::Said("Done.".into()), "  "), Some((Role::Article, "Agent: Done.".to_string())), "an agent that the Thread does not know by name is the agent");
    assert_eq!(says(&Item::Said("   \n".into()), "Codex"), None, "an answer of no words has no stop");
    assert_eq!(says(&Item::Said("```\n```".into()), "Codex"), None, "nor does a fence with nothing in it");
}

#[test]
fn the_code_and_the_tables_of_an_answer_are_read_where_its_plain_words_leave_them_out() {
    assert_eq!(read_aloud("Run it:\n```sh\ncargo test --release\n```\n| File | Lines |\n|---|---|\n| a.rs | 12 |\nDone"), "Run it: cargo test --release. File, Lines. a.rs, 12. Done.");
    assert_eq!(read_aloud("Look:\n~~~\nlet a = 1;\n~~~\nthat is all"), "Look: let a = 1; that is all.");
    // A fence that is never closed is code to the end, as the window draws it.
    assert_eq!(read_aloud("Then:\n```rust\nlet a = 1;\nlet b = 2;"), "Then: let a = 1; let b = 2;");
    // Four ticks open it and three do not close it.
    assert_eq!(read_aloud("````\n```\nstill code\n````\nafter"), "```. still code. after.");
}

#[test]
fn a_thought_a_call_and_a_plan_are_groups_that_say_what_they_are_about() {
    assert_eq!(says(&Item::Thought("**Mapping the loader**\nLooking at the files".into()), ""), Some((Role::Group, "Thought: Mapping the loader".to_string())), "the row says the title that the thought gave itself");
    assert_eq!(says(&Item::Thought("Looking at the files".into()), "").map(|(_, name)| name), Some("Thought".to_string()), "a thought that names nothing is still one, and says so: its words are behind the row's chevron");
    assert_eq!(says(&tool("read", "Read src/main.rs", ToolState::Done), ""), Some((Role::Group, "Read src/main.rs".to_string())));
    assert_eq!(says(&tool("execute", "cargo test", ToolState::Running), "").map(|(_, name)| name), Some("Running cargo test".to_string()));
    let plan = Item::Plan(vec![step("Read the parser", StepStatus::Done), step("Write the tests", StepStatus::Doing), step("Ship it", StepStatus::Pending)]);
    assert_eq!(says(&plan, ""), Some((Role::Group, "Plan: 1 of 3 done. Read the parser, done. Write the tests, in progress. Ship it, to do.".to_string())));
    assert_eq!(says(&Item::Plan(Vec::new()), ""), None, "a plan of no steps says nothing");
}

#[test]
fn a_call_that_did_not_go_well_says_how_it_ended_because_its_row_only_marks_it() {
    assert_eq!(says(&tool("execute", "cargo test", ToolState::Failed), "").map(|(_, name)| name), Some("Ran cargo test, failed".to_string()));
    // Mended to the new fact: the verb of a command that was stopped says it (`Stopped`), so the reader is not told twice; a call of another kind keeps its ending.
    assert_eq!(says(&tool("execute", "cargo test", ToolState::Stopped), "").map(|(_, name)| name), Some("Stopped cargo test".to_string()));
    assert_eq!(says(&tool("edit", "Edit src/main.rs", ToolState::Stopped), "").map(|(_, name)| name), Some("Edit src/main.rs, stopped".to_string()));
}

#[test]
fn a_question_of_the_agent_says_what_it_asks_what_it_offers_and_then_what_it_was_answered() {
    let permission = ask(AskKind::Permission, "Run rm -rf build", &["Allow once", "Deny"], None);
    assert_eq!(says(&permission, ""), Some((Role::Group, "Permission: Run rm -rf build. Choices: Allow once, Deny.".to_string())));
    let answered = ask(AskKind::Question, "Which folder?", &["src", "tests"], Some(Answer { label: Some("src".into()), ok: true }));
    assert_eq!(says(&answered, "").map(|(_, name)| name), Some("Question: Which folder? Answered: src.".to_string()), "what was offered is no longer asked");
    assert_eq!(says(&ask(AskKind::Plan, "Ship in two steps", &[], None), "").map(|(_, name)| name), Some("Plan to approve: Ship in two steps.".to_string()));
    // A secret that was typed is never in the row, only that it was given.
    let secret = ask(AskKind::Question, "GitHub token", &[], Some(Answer { label: Some(crate::chat::KEPT_PRIVATE.into()), ok: true }));
    assert_eq!(says(&secret, "").map(|(_, name)| name), Some("Question: GitHub token. Answered (kept private).".to_string()));
}

#[test]
fn the_end_of_a_turn_that_went_well_says_nothing_and_the_others_say_how_they_ended() {
    assert_eq!(says(&Item::Footer { how: How::Fine, words: "done".into(), secs: 9 }, ""), None, "what it draws is the buttons of the answer");
    // Mended to the new fact: the end of a turn that the person stopped says so, with the time at its end.
    assert_eq!(says(&Item::Footer { how: How::Stopped, words: "cancelled".into(), secs: 192 }, ""), Some((Role::Group, "You stopped this after 3m 12s".to_string())));
    assert_eq!(says(&Item::Footer { how: How::Failed, words: "model\n overloaded".into(), secs: 4 }, ""), Some((Role::Group, "Failed: model overloaded".to_string())));
}

#[test]
fn a_note_and_a_failure_are_notes_and_say_that_something_went_wrong() {
    assert_eq!(says(&Item::Note { text: "Your message is back in the queue.".into(), bad: false }, ""), Some((Role::Note, "Your message is back in the queue.".to_string())));
    assert_eq!(says(&Item::Note { text: "no network".into(), bad: true }, ""), Some((Role::Note, "Problem: no network".to_string())));
    assert_eq!(says(&Item::Note { text: " \n".into(), bad: true }, ""), None);
    let failure = |error: bool| Item::Failure(Failure { id: "f".into(), revision: 1, kind: Default::default(), error, title: "Model overloaded".into(), details: "529".into(), actions: Vec::new() });
    assert_eq!(says(&failure(true), ""), Some((Role::Note, "An error: Model overloaded".to_string())));
    assert_eq!(says(&failure(false), ""), Some((Role::Note, "A warning: Model overloaded".to_string())), "the details are behind a press and not read until it is pressed");
}

#[test]
fn what_a_helper_the_agent_started_said_is_read_after_the_helpers_name() {
    let report = |state, said: &str| Item::Report { task_key: None, pane: 3, name: "reviewer".into(), state, said: said.into() };
    assert_eq!(says(&report(AgentState::Waiting, "Run the tests?"), ""), Some((Role::Group, "reviewer needs you: Run the tests?".to_string())));
    assert_eq!(says(&report(AgentState::Waiting, ""), "").map(|(_, name)| name), Some("reviewer needs you".to_string()));
    assert_eq!(says(&report(AgentState::Working, "going on"), ""), None, "a helper at work has nothing to report");
}

#[test]
fn the_lines_of_checkpoints_undos_git_and_help_are_groups_that_say_what_they_hold() {
    let checkpoint = |files| Item::Checkpoint { turn: 1, scope: "s".into(), root: "/w".into(), files };
    assert_eq!(says(&checkpoint(3), ""), Some((Role::Group, "3 files changed".to_string())));
    assert_eq!(says(&checkpoint(1), "").map(|(_, name)| name), Some("1 file changed".to_string()));
    assert_eq!(says(&checkpoint(0), ""), None, "a turn that changed nothing draws a row of no height");
    let undone = Item::Undone { turn: 1, scope: "s".into(), again: false, words: "Undid 3 files\nfrom this turn".into(), root: "/w".into(), around: None };
    assert_eq!(says(&undone, ""), Some((Role::Group, "Undid 3 files from this turn".to_string())));
    let help = Item::Help(Box::new(HelpCard {
        who: "Codex".into(),
        window: vec![HelpRow { name: "/new".into(), note: "New Thread".into() }],
        agent: vec![HelpRow { name: "/review".into(), note: "Review".into() }],
    }));
    assert_eq!(says(&help, ""), Some((Role::Group, "Commands: /new, /review".to_string())));
}

#[test]
fn what_a_turn_did_in_git_and_how_its_checks_ended_are_read_in_one_line_each() {
    let made = |short: &str, subject: &str| Made { oid: short.repeat(6), short: short.to_string(), subject: subject.to_string(), files: 2, added: 4, removed: 1 };
    let card = |commits: Vec<Made>, more: usize, files: usize| {
        let turn = Turn { branch: Some("alpha".into()), commits, more, files, added: 9, removed: 1 };
        GitCard { root: "/w".into(), branch: Some("alpha".into()), turn, pull: None, pushing: false, rejected: None }
    };
    let git = |row: GitRow| Item::Git(Box::new(row));
    assert_eq!(says(&git(GitRow::Turn(card(vec![made("3f9a2c1", "Fix the parser")], 0, 2))), ""), Some((Role::Group, "Committed 3f9a2c1: Fix the parser. Changed 2 files.".to_string())));
    assert_eq!(
        says(&git(GitRow::Turn(card(vec![made("3f9a2c1", "Fix"), made("8d5f74b", "Test")], 1, 1))), "").map(|(_, name)| name),
        Some("Made 3 commits. Changed 1 file.".to_string()),
        "the commits that were not read are commits too"
    );
    let ci = |total, failed, hidden| CiLine { root: "/w".into(), number: 37, sha: "8d5f74b".into(), total, failed, at: 1_700_000_000_000, hidden };
    assert_eq!(says(&git(GitRow::Ci(ci(5, 0, false))), ""), Some((Role::Group, "Checks passed on pull request 37".to_string())));
    assert_eq!(says(&git(GitRow::Ci(ci(5, 2, false))), "").map(|(_, name)| name), Some("2 of 5 checks failed on pull request 37".to_string()));
    assert_eq!(says(&git(GitRow::Ci(ci(5, 2, true))), ""), None, "a line that the setting hides has no height and says nothing");
}

#[test]
fn a_name_that_is_a_page_long_is_cut_after_a_whole_letter_with_an_ellipsis() {
    let long = "a".repeat(2000);
    let (_, name) = says(&tool("execute", &long, ToolState::Done), "").unwrap();
    assert!(name.chars().count() <= 401 + "Ran ".len(), "{}", name.chars().count());
    assert!(name.ends_with('\u{2026}') && name.starts_with("Ran a"), "{name}");
    // A family of emoji is one letter: the cut never stands inside it.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let (_, name) = says(&Item::Note { text: family.repeat(300), bad: false }, "").unwrap();
    let kept = name.trim_end_matches('\u{2026}');
    assert!(kept.chars().count() <= 400, "{}", kept.chars().count());
    assert_eq!(kept.chars().filter(|ch| *ch == '\u{200d}').count() % 2, 0, "a family of three has two joiners: none was left alone");
    assert_eq!(kept.chars().filter(|ch| *ch == '\u{1f467}').count(), kept.chars().filter(|ch| *ch == '\u{1f468}').count(), "and none was cut short");
    // What is short is not touched.
    assert_eq!(says(&Item::Note { text: "short".into(), bad: false }, "").map(|(_, name)| name), Some("short".to_string()));
}

// ---- a long answer, a block at a time -------------------------------------------------------------------------------------------

#[test]
fn a_block_of_a_long_answer_is_read_as_its_kind_of_block_says_it() {
    let text = |words: &str| SharedString::from(words.to_string());
    assert_eq!(block_words(&SharedBlock::Prose(text("one **two** and `three`"))), "one two and three.");
    assert_eq!(block_words(&SharedBlock::Heading(2, text("Results"))), "Results.");
    assert_eq!(block_words(&SharedBlock::Quote(text("as they say"))), "as they say.");
    assert_eq!(block_words(&SharedBlock::Code { lang: "rust".into(), code: "let a = 1;\nlet b = 2;\n".into() }), "let a = 1; let b = 2;");
    assert_eq!(block_words(&SharedBlock::Call(text("cargo test\nrg parser"))), "cargo test. rg parser.");
    assert_eq!(block_words(&SharedBlock::Rule), "", "a rule has nothing to say");
    let bullets: Vec<SharedBullet> = ["first **one**", "second"].iter().map(|words| SharedBullet { depth: 0, marker: text("\u{2022}"), text: text(words) }).collect();
    assert_eq!(block_words(&SharedBlock::List(bullets.into())), "first one. second.");
    let fold = SharedBlock::Fold { summary: text("Details"), open: false, body: vec![SharedBlock::Prose(text("hidden words")), SharedBlock::Rule].into() };
    assert_eq!(block_words(&fold), "Details. hidden words.", "a fold is read by its head and what is in it, whether it is open or not");
}

// ---- the line of the work -----------------------------------------------------------------------------------------------------------

#[test]
fn the_status_is_working_for_as_long_as_the_agent_works_and_what_it_does_is_its_description() {
    assert_eq!(status_words(&line("Reading", "src/main.rs")), ("Agent is working".to_string(), "Reading src/main.rs".to_string()));
    assert_eq!(status_words(&line("Running", "cargo test --release")), ("Agent is working".to_string(), "Running cargo test --release".to_string()), "a new step changes what is described and never the name that is announced");
    assert_eq!(status_words(&line("Working", "")), ("Agent is working".to_string(), String::new()), "no step is no description, and the name is not said twice");
}

#[test]
fn the_seconds_that_tick_are_in_neither_the_name_nor_the_description() {
    let mut early = line("Reading", "src/main.rs");
    early.time = Some("1m 3s".into());
    early.count = Some("in 8s".into());
    let mut late = line("Reading", "src/main.rs");
    late.time = Some("1m 4s".into());
    late.count = Some("in 7s".into());
    assert_eq!(status_words(&early), status_words(&late));
    assert!(!status_words(&early).0.contains('1') && !status_words(&early).1.contains("1m"));
    // A silence is told by its own name and counts on in the line: the count is not in what a reader is told.
    let mut quiet = line("Reading", "src/main.rs");
    quiet.quiet = Some("no word from Claude Code for 1m 3s".into());
    let (name, doing) = status_words(&quiet);
    assert_eq!(name, "No word from the agent");
    assert_eq!(doing, "Reading src/main.rs");
    quiet.quiet = Some("no word from Claude Code for 1m 4s".into());
    assert_eq!(status_words(&quiet), (name, doing), "the next second is the same status");
}

#[test]
fn what_a_person_must_hear_when_it_begins_is_the_name_of_the_status() {
    let mut waits = line("Working", "");
    waits.waits = Some("Waiting for your answer".into());
    assert_eq!(status_words(&waits), ("Waiting for your answer".to_string(), String::new()));
    let mut not_stopped = line("Reading", "src/main.rs");
    not_stopped.not_stopped = Some("The Stop was not heard, the agent goes on".into());
    assert_eq!(status_words(&not_stopped), ("The Stop was not heard, the agent goes on".to_string(), "Reading src/main.rs".to_string()), "a Stop that was not heard comes before the quiet and the wait");
    not_stopped.waits = Some("Waiting for your answer".into());
    assert_eq!(status_words(&not_stopped).0, "The Stop was not heard, the agent goes on");
    let mut retry = line("Working", "");
    retry.tries = Some("Retry 2 of 3".into());
    assert_eq!(status_words(&retry), ("Retry 2 of 3".to_string(), String::new()));
    let stopping = stopping_words(2);
    let (verb, rest) = stopping.split_once(' ').unwrap();
    assert_eq!(status_words(&line(verb, rest)), (stopping.clone(), String::new()), "a Stop on its way is said whole, with the helpers it ends");
}

#[test]
fn why_a_stalled_turn_has_no_press_to_say_its_message_again_is_in_the_description_and_not_in_the_name() {
    // Mended to the new fact: the reason that a tool runs is said as a person says it (`a tool is still running`), where it was said in the engine's word for a call.
    let mut open = line("Running", "cargo build --release");
    open.why = Some("a tool is still running".into());
    assert_eq!(status_words(&open), ("Agent is working".to_string(), "Running cargo build --release, a tool is still running".to_string()));
    let mut changed = line("Working", "");
    changed.why = Some("this turn has changed files".into());
    assert_eq!(status_words(&changed), ("Agent is working".to_string(), "this turn has changed files".to_string()), "a line with no words of its own has the reason alone");
}

#[test]
fn how_many_of_how_many_checks_failed_is_said_with_the_noun_that_goes_with_the_whole() {
    let said = |total, failed| {
        let line = CiLine { root: "/w".into(), number: 37, sha: "8d5f74b".into(), total, failed, at: 1_700_000_000_000, hidden: false };
        says(&Item::Git(Box::new(GitRow::Ci(line))), "").map(|(_, name)| name)
    };
    assert_eq!(said(1, 1), Some("1 of 1 check failed on pull request 37".to_string()));
    assert_eq!(said(2, 1), Some("1 of 2 checks failed on pull request 37".to_string()));
    assert_eq!(said(21, 3), Some("3 of 21 checks failed on pull request 37".to_string()));
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (total, failed) in [(1, 1), (2, 1), (5, 2), (21, 3)] {
        assert_eq!(said(total, failed), Some(format!("Не прошли проверки пулл-реквеста 37: {failed} из {total}")), "{failed} of {total}");
    }
}
