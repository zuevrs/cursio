//! The clause of the built-in skill about Claude's sandbox: a Manager reads, where it reads how a helper is started, that a sandbox that the person turned on in
//! Claude Code makes `git worktree add` and a worker's commit fail read-only, and the two ways round it. The same words come as the line of a refusal
//! (`worktree/sandbox_note_tests.rs`); the skill is no longer than it was, for the clause is one more sentence of an existing line.

use super::*;

/// A text as it reads when its lines are joined.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_skill_says_what_a_claude_sandbox_does_to_a_worktree_and_to_a_commit_and_the_two_ways_round_it() {
    for name_tabs in [false, true] {
        let skill = flat(&builtin_cursio_skill_md_with(name_tabs));
        for words in [
            "If the person turned on Claude's sandbox, `git worktree add` and a worker's commit fail read-only:",
            "use the `worktree_new` tool, or put `cursio` in `sandbox.excludedCommands`.",
        ] {
            assert!(skill.contains(words), "the skill (names on: {name_tabs}) does not say {words:?}: {skill}");
        }
    }
}

#[test]
fn the_clause_is_in_the_line_that_says_how_a_helper_is_started_and_no_line_of_its_own() {
    let body = builtin_cursio_skill_body(false);
    let line = body.lines().find(|line| line.contains("sandbox.excludedCommands")).expect("a line of the skill says it");
    assert!(line.starts_with("- `cursio agent start --name N"), "{line}");
    assert_eq!(body.matches("sandbox").count(), 2, "Claude's sandbox and `sandbox.excludedCommands`, once each: {body}");
}

#[test]
fn what_the_skill_said_before_is_among_the_texts_that_are_brought_up_to_this_one() {
    // The text that the skill was before this clause is one of the older texts that Cursio recognises as its own and replaces (`older_skill_tests.rs` holds the whole list).
    // Mended to the new fact (his A984d): the skill changed once more after the clause, on the line of the several helpers, so the text from before the clause is today's with
    // that line as it was as well: the sentence of the next task is out again and the first turn is "the fastest way to give work, no second call" (the second replace).
    // Mended again (`pack_agents_one_briefing_1128`): today's skill is the briefing's words and no longer the text from which those three edits are made, so they start from the text
    // that Cursio wrote just before it, the newest of the older ones (`older_skill_tests::older`), which has the three things in it as they were.
    // Mended to the new fact (`agent start --tab` taken out again): the list of older texts keeps the two texts that said it, so that a copy that carries one is brought up to date, and
    // the newest older text is no longer the one that has the three things as they were; the three edits start from the text of `2026-11-26 16882933d`, the last one before the briefing.
    let newest_older = super::older_skill_tests::older().into_iter().find(|block| block.label == "2026-11-26 16882933d").expect("the text of 2026-11-26 is listed").text;
    let before = newest_older
        .replace(" If the person turned on Claude's sandbox, `git worktree add` and a helper's commit fail read-only: use the `worktree_new` tool, or put `cursio` in `sandbox.excludedCommands`.", "")
        .replace(
            "A helper that is there keeps its context and gets the next task: `agent_prompt` to ITS pane, also for what the person says of it (\"let it ...\"), never a new `agent_start`; a new helper is for separate work that has to run beside it. Several helpers: `agent_start` each with its `prompt` (its first turn) or",
            "Several helpers: `agent_start` each with its `prompt` (its first turn: the fastest way to give work, no second call) or",
        )
        // Mended to the new fact (b2606): the line about plugins now says Rust, Python or Node and sends an agent to `cursio plugin --skill`, so the text from before has the line as it was (the third replace).
        .replace(
            "A Cursio plugin is Rust, Python or Node: `cursio plugin new NAME`; `cursio plugin --skill` has the guide.",
            "Cursio plugins are small Rust programs: `cursio plugin new NAME`; `cursio --skill` has the whole guide.",
        );
    assert_ne!(before, newest_older);
    assert_eq!(older_skill_text(&before), Some(false), "the text from before the clause is not in older_skill_texts.txt");
}
