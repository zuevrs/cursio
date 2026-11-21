//! The closed line of a run says `last command failed` when the LAST command of its turn did not go well and the turn is over (`fix186` t2, b768; the grill's
//! F7 and his answer A544a to its Q4). A turn that ran eleven commands and ended on a test that failed read the same as a clean one, and the agent's answer
//! may say that it is done. It is a signal and not a count: agents run a command that fails all day (`rg` ends with 1 when it finds nothing), so only the last
//! one of the turn is told, and only once the turn is over. This file is the rule; the drawing is `window_tests/fold_failures.rs`.

use super::*;
use turn::last_command_failed;

fn command(id: &str, state: ToolState, details: Vec<Detail>) -> Item {
    Item::Tool(Tool { id: id.into(), title: "cargo test".into(), kind: "execute".into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

fn call(id: &str, kind: &str, state: ToolState) -> Item {
    Item::Tool(Tool { id: id.into(), title: format!("a {kind}"), kind: kind.into(), state, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn said() -> Item {
    Item::Said("All of it ran.".into())
}

fn footer(how: How) -> Item {
    Item::Footer { how, words: String::new(), secs: 1 }
}

fn failed() -> Item {
    command("f", ToolState::Failed, vec![Detail::Exit(101)])
}

fn fine() -> Item {
    command("k", ToolState::Done, vec![Detail::Output("ok".into())])
}

#[test]
fn only_a_run_that_holds_the_last_command_of_a_turn_that_is_over_says_that_it_failed() {
    // What each case says: its name, the items of the Thread, the run that is asked about (`first..end`) and whether its line says that the last command failed.
    type Case = (&'static str, Vec<Item>, (usize, usize), bool);
    let cases: [Case; 13] = [
        ("the last command failed and the turn ended well", vec![user(), fine(), failed(), said(), footer(How::Fine)], (1, 3), true),
        ("a command that ended with 1 is one that failed (`rg` that found nothing, OpenCode's `completed`)", vec![user(), command("1", ToolState::Done, vec![Detail::Exit(1)]), said(), footer(How::Fine)], (1, 2), true),
        ("an earlier command failed and the last went well: the agent went on from it", vec![user(), failed(), fine(), said(), footer(How::Fine)], (1, 3), false),
        ("the turn goes on: the agent may try again", vec![user(), fine(), failed()], (1, 3), false),
        ("the failure ended the turn: the footer says that already", vec![user(), fine(), failed(), footer(How::Failed)], (1, 3), false),
        ("the turn failed for what came after the command", vec![user(), fine(), failed(), said(), footer(How::Failed)], (1, 3), true),
        ("a command that the person stopped did not fail", vec![user(), command("1", ToolState::Stopped, vec![Detail::Exit(143)]), footer(How::Stopped)], (1, 2), false),
        ("a call that is not a command is not told, however it ended", vec![user(), fine(), call("e", "edit", ToolState::Failed), said(), footer(How::Fine)], (1, 3), false),
        ("a run of reads has no command", vec![user(), call("r", "read", ToolState::Done), said(), footer(How::Fine)], (1, 2), false),
        ("the run before the last command of its turn is not where the turn ends", vec![user(), failed(), said(), fine(), footer(How::Fine)], (1, 2), false),
        ("and the run that has it says it when it failed", vec![user(), fine(), said(), failed(), footer(How::Fine)], (3, 4), true),
        ("the failure of the turn before is not the next turn's", vec![user(), failed(), footer(How::Fine), user(), fine(), said(), footer(How::Fine)], (4, 5), false),
        ("and the next turn's failure is not the one before's", vec![user(), fine(), footer(How::Fine), user(), failed(), said(), footer(How::Fine)], (1, 2), false),
    ];
    for (name, items, (first, end), expected) in cases {
        assert_eq!(last_command_failed(&items, first, end, |_| false), expected, "{name}");
    }
}

#[test]
fn the_steps_of_a_child_agent_are_no_commands_of_the_turn_and_a_run_that_is_cut_short_does_not_panic() {
    // The command at place 2 is a step of a child agent: the last command of the turn is the one at place 1, which went well.
    let items = vec![user(), fine(), failed(), said(), footer(How::Fine)];
    assert!(last_command_failed(&items, 1, 3, |_| false), "as its own command it is the last, and it failed");
    assert!(!last_command_failed(&items, 1, 3, |at| at == 2), "as a step of a child it is not");
    // Places past the end of the log are what a run that is being made looks at for a frame: nothing stands after it, so the turn is not over.
    assert!(!last_command_failed(&items, 1, 99, |_| false));
    assert!(!last_command_failed(&[], 0, 0, |_| false));
}

#[test]
fn the_words_are_the_ones_the_owner_chose_in_the_quiet_tone_and_the_count_is_still_not_told() {
    assert_eq!(activity::LAST_COMMAND_FAILED, "last command failed");
    // The line of a run keeps saying nothing of how many failed: the note is a separate thing and the words are what they were.
    let items = vec![user(), fine(), failed(), failed(), said(), footer(How::Fine)];
    let (words, count) = rows::fold_words_of_run(&items, 1, 3, Some(3), None, |_| false);
    // Mended to the new fact (b2499): a run's line says what was done and the time of the turn is the title of the stamp under the answer, so the time told here is not in it.
    assert_eq!(words, "Ran 3 commands");
    assert_eq!(count, 2);
    assert!(last_command_failed(&items, 1, 4, |_| false));
}
