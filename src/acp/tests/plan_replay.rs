//! The plan as a document, told by a Thread that is loaded (`session/load`) and by one that is live, and told again as it is edited, repeated and taken away
//! (`transcript::plan_document`). Only the transcript is run, with synthetic updates: nothing here starts an agent.
//!
//! A Thread that is loaded is told what was said a record at a time, with no turn of ours begun, and the engine does not call `Transcript::stepped` for the calls
//! of a session that it loads; a live Thread is in a turn, and each call that begins is a step. What a person reads of the plan must be the same either way, so
//! most tests run one script twice and hold the two to the same words (`both`). What a loaded Thread is not told is the person's own messages and the engine's
//! own rows between two updates, which end the row of a plan in a live Thread: no script here has one between its updates. (The empty list that the engine tells
//! the window for a removal is told in both, and `Thread` counts it as the row that it is.)

use crate::acp::transcript::{Draw, Transcript, is_helpers_plan};
use serde_json::{Value, json};

const ONE: &str = "# Plan\n\n1. Read the parser\n";
const TWO: &str = "# Plan\n\n1. Read the parser\n2. Split it in two\n";

/// A plan of the kind `markdown`, as the adapter of Claude Code and the app server of Codex send it.
fn plan(id: &str, content: &str) -> Value {
    json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "planId": id, "content": content}})
}

/// A plan of the kind `items`: the card of steps.
fn steps(id: &str, entries: &[(&str, &str)]) -> Value {
    let entries: Vec<Value> = entries.iter().map(|(what, status)| json!({"content": what, "priority": "medium", "status": status})).collect();
    json!({"sessionUpdate": "plan_update", "plan": {"type": "items", "planId": id, "entries": entries}})
}

fn removed(id: &str) -> Value {
    json!({"sessionUpdate": "plan_removed", "planId": id})
}

/// A removal that names no plan.
fn removed_nothing() -> Value {
    json!({"sessionUpdate": "plan_removed"})
}

/// A piece of what the agent says.
fn says(words: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": words}})
}

fn call(id: &str) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": "Read", "kind": "read", "status": "pending"})
}

/// What the agent says that is no part of a conversation: a count of tokens, the mode it is in, the commands it has.
fn quiet() -> [Value; 3] {
    [
        json!({"sessionUpdate": "usage_update", "used": 10, "size": 1000}),
        json!({"sessionUpdate": "current_mode_update", "currentModeId": "default"}),
        json!({"sessionUpdate": "available_commands_update", "availableCommands": []}),
    ]
}

/// What a transcript tells, as a window holds it: the messages of the agent in order, the words of a plan that went on from a message that was not the last
/// thing drawn (they would stand alone under what was), and what was drawn.
struct Thread {
    transcript: Transcript,
    live: bool,
    rows: Vec<String>,
    alone: Vec<String>,
    words_last: bool,
    told: Vec<Draw>,
}

impl Thread {
    /// A Thread in a turn of ours: a call that begins is a step (`Engine::show`).
    fn live() -> Thread {
        let mut transcript = Transcript::default();
        transcript.began_turn();
        Thread { transcript, live: true, rows: Vec::new(), alone: Vec::new(), words_last: false, told: Vec::new() }
    }

    /// A Thread that a session is loaded into: no turn, and the engine calls no step.
    fn loaded() -> Thread {
        Thread { transcript: Transcript::default(), live: false, rows: Vec::new(), alone: Vec::new(), words_last: false, told: Vec::new() }
    }

    /// The agent tells `update`.
    fn hears(&mut self, update: Value) -> &mut Thread {
        let of_a_plan = update.get("sessionUpdate").and_then(Value::as_str) == Some("plan_update");
        // The engine tells the window an empty list for a removal that it does not ignore, whether or not there is a card to take away, and that is a row between
        // two messages: it ignores the removal of the document, of a helper's list and of a plan that the Thread has no list of (`Engine::learn`).
        if update.get("sessionUpdate").and_then(Value::as_str) == Some("plan_removed") {
            let id = update.get("planId").and_then(Value::as_str);
            if !(self.transcript.holds_document(id) || is_helpers_plan(id) || self.transcript.is_unknown_plan(id)) {
                self.words_last = false;
            }
        }
        for draw in self.transcript.update(&update) {
            match &draw {
                Draw::Said { text, fresh } => {
                    match self.rows.last_mut() {
                        Some(row) if !*fresh && self.words_last => row.push_str(text),
                        _ => {
                            // The words of a plan that go on from words that are not the last thing drawn are a few lines alone under it.
                            if !*fresh && of_a_plan {
                                self.alone.push(text.clone());
                            }
                            self.rows.push(text.clone());
                        }
                    }
                    self.words_last = true;
                }
                Draw::Began { .. } => {
                    self.words_last = false;
                    if self.live {
                        self.transcript.stepped();
                    }
                }
                Draw::Thought(_) | Draw::Plan(_) | Draw::Asked(..) => self.words_last = false,
                _ => {}
            }
            self.told.push(draw);
        }
        self
    }

    /// The agent tells all of these, one after the other.
    fn hears_all(&mut self, updates: impl IntoIterator<Item = Value>) -> &mut Thread {
        for update in updates {
            self.hears(update);
        }
        self
    }

    /// The messages of the agent as a window holds them.
    fn rows(&self) -> Vec<&str> {
        self.rows.iter().map(String::as_str).collect()
    }

    /// How many times the card of steps was drawn, and how many of those left it with no step in it.
    fn cards(&self) -> (usize, usize) {
        let all: Vec<&Vec<_>> = self.told.iter().filter_map(|draw| if let Draw::Plan(steps) = draw { Some(steps) } else { None }).collect();
        (all.len(), all.iter().filter(|steps| steps.is_empty()).count())
    }
}

/// The messages that a Thread holds when the same updates are told live and told by a load: the two are held to the same words, to the same drawing, and to
/// no words of a plan that stand alone under something else. Returns the messages.
fn both(script: impl Fn(&mut Thread)) -> Vec<String> {
    let (mut live, mut loaded) = (Thread::live(), Thread::loaded());
    script(&mut live);
    script(&mut loaded);
    assert_eq!(live.told, loaded.told, "a loaded Thread tells what a live one does");
    assert!(live.alone.is_empty(), "words of a plan that go on from a message that is not the last thing: {:?}", live.alone);
    live.rows
}

// ---- the same plan, told as it grows: loaded and live

#[test]
fn a_plan_that_grows_is_one_message_loaded_and_live() {
    let rows = both(|thread| {
        thread.hears(plan("p", ONE)).hears(plan("p", TWO)).hears(plan("p", TWO));
    });
    assert_eq!(rows, [TWO.trim_end()]);
}

#[test]
fn what_only_says_how_things_are_does_not_end_the_message_of_a_plan() {
    let rows = both(|thread| {
        thread.hears(plan("p", ONE)).hears_all(quiet()).hears(plan("p", TWO));
    });
    assert_eq!(rows, [TWO.trim_end()]);
}

#[test]
fn a_call_between_two_tellings_makes_the_second_a_message_of_its_own_loaded_and_live() {
    let rows = both(|thread| {
        thread.hears(plan("p", ONE)).hears(call("c1")).hears(plan("p", TWO));
    });
    assert_eq!(rows, [ONE.trim_end(), TWO.trim_end()]);
}

#[test]
fn what_the_agent_says_after_a_plan_is_a_message_of_its_own_and_the_plan_after_that_is_whole_again() {
    let rows = both(|thread| {
        thread.hears(plan("p", ONE)).hears(says("Starting now.")).hears(says(" More.")).hears(plan("p", TWO));
    });
    assert_eq!(rows, [ONE.trim_end(), "Starting now. More.", TWO.trim_end()]);
}

// ---- two ids, edits, and what is told twice

const A1: &str = "# A\n\n1. one\n";
const A2: &str = "# A\n\n1. one\n2. two\n";
const B1: &str = "# B\n\n1. uno\n";
const B2: &str = "# B\n\n1. uno\n2. dos\n";

#[test]
fn two_plans_that_grow_by_turns_are_each_a_whole_message_every_time() {
    let rows = both(|thread| {
        thread.hears(plan("a", A1)).hears(plan("b", B1)).hears(plan("a", A2)).hears(plan("b", B2));
    });
    assert_eq!(rows, [A1.trim_end(), B1.trim_end(), A2.trim_end(), B2.trim_end()]);
}

#[test]
fn an_edit_that_does_not_begin_with_the_plan_before_it_is_a_message_of_its_own_and_goes_on_as_one() {
    let rows = both(|thread| {
        thread.hears(plan("a", A1)).hears(plan("a", "# A (edited)\n\n1. one\n")).hears(plan("a", "# A (edited)\n\n1. one\n2. two\n"));
    });
    assert_eq!(rows, [A1.trim_end(), "# A (edited)\n\n1. one\n2. two"]);
}

#[test]
fn a_plan_that_lost_its_last_line_is_told_whole_again() {
    let rows = both(|thread| {
        thread.hears(plan("a", A2)).hears(plan("a", A1));
    });
    assert_eq!(rows, [A2.trim_end(), A1.trim_end()]);
}

#[test]
fn a_plan_that_changes_only_in_its_blank_lines_or_in_its_id_is_not_drawn_again() {
    let rows = both(|thread| {
        thread.hears(plan("a", "x\n\ny")).hears(plan("a", "x\ny")).hears(plan("b", "x   y"));
    });
    assert_eq!(rows, ["x\n\ny"]);
}

#[test]
fn a_plan_that_comes_back_after_another_is_told_again() {
    let rows = both(|thread| {
        thread.hears(plan("a", A1)).hears(plan("b", B1)).hears(plan("a", A1));
    });
    assert_eq!(rows, [A1.trim_end(), B1.trim_end(), A1.trim_end()]);
}

// ---- the last update told again, as an agent says it when the Thread comes back to it

#[test]
fn the_last_update_told_again_is_not_drawn_again_whatever_came_after_it() {
    // Nothing between, only what says how things are, a call, and words of the agent.
    for between in 0..4 {
        let rows = both(|thread| {
            thread.hears(plan("p", ONE));
            match between {
                0 => {}
                1 => {
                    thread.hears_all(quiet());
                }
                2 => {
                    thread.hears(call("c1"));
                }
                _ => {
                    thread.hears(says("Starting."));
                }
            }
            thread.hears(plan("p", ONE));
        });
        let said_after: &[&str] = if between == 3 { &["Starting."] } else { &[] };
        let mut expected = vec![ONE.trim_end()];
        expected.extend_from_slice(said_after);
        assert_eq!(rows, expected, "after kind {between}");
    }
}

#[test]
fn a_plan_that_was_removed_may_be_told_again_and_a_removal_told_twice_takes_nothing_more() {
    let rows = both(|thread| {
        thread.hears(plan("p", ONE)).hears(removed("p")).hears(removed("p")).hears(plan("p", ONE)).hears(plan("p", ONE));
    });
    assert_eq!(rows, [ONE.trim_end(), ONE.trim_end()]);
}

#[test]
fn a_plan_that_the_agent_said_first_is_drawn_once_however_often_it_is_sent_as_a_document() {
    let message = format!("Here is the plan.\n\n{TWO}");
    let rows = both(|thread| {
        thread.hears(says(&message)).hears(plan("p", TWO)).hears(plan("p", TWO));
    });
    assert_eq!(rows, [message.as_str()]);
}

// ---- the removal of a plan

#[test]
fn the_removal_of_a_plan_that_the_thread_has_nothing_of_draws_nothing() {
    let mut thread = Thread::loaded();
    thread.hears(removed("nobody")).hears(removed_nothing()).hears(removed("plan:toolu_1"));
    assert!(thread.told.is_empty(), "{:?}", thread.told);
    thread.hears(plan("p", ONE));
    assert_eq!(thread.rows(), [ONE.trim_end()]);
}

#[test]
fn a_list_of_steps_is_taken_away_once_and_the_removal_of_another_id_leaves_it() {
    let mut thread = Thread::live();
    thread.hears(steps("plan", &[("one", "pending")]));
    thread.hears(removed("other")).hears(removed("plan:toolu_1")).hears(removed_nothing());
    assert_eq!(thread.cards(), (1, 0), "the list stays");
    thread.hears(removed("plan")).hears(removed("plan"));
    assert_eq!(thread.cards(), (2, 1), "it goes once");
}

#[test]
fn a_list_of_steps_that_has_no_id_answers_to_any_removal_once() {
    let mut thread = Thread::loaded();
    thread.hears(json!({"sessionUpdate": "plan", "entries": [{"content": "one", "priority": "medium", "status": "pending"}]}));
    thread.hears(removed_nothing()).hears(removed_nothing());
    assert_eq!(thread.cards(), (2, 1));
}

#[test]
fn the_removal_of_the_plan_that_was_drawn_as_a_document_takes_no_list_away() {
    let mut thread = Thread::loaded();
    thread.hears(steps("plan", &[("one", "pending")])).hears(plan("plan-mode", ONE));
    thread.hears(removed("plan-mode")).hears(removed("plan-mode"));
    assert_eq!(thread.cards(), (1, 0));
    assert_eq!(thread.rows(), [ONE.trim_end()], "the Thread is a record: nothing of it is taken back");
}

#[test]
fn which_plans_the_thread_holds() {
    let mut transcript = Transcript::default();
    transcript.update(&plan("plan-mode", ONE));
    assert!(transcript.holds_document(Some("plan-mode")));
    assert!(!transcript.holds_document(Some("other")) && !transcript.holds_document(None));
    // With no list of steps no id is unknown to it; with one that has an id, every other id is, and a removal that names none.
    assert!(!transcript.is_unknown_plan(Some("anything")));
    transcript.update(&steps("plan", &[("one", "pending")]));
    assert!(transcript.is_unknown_plan(Some("other")) && transcript.is_unknown_plan(None));
    assert!(!transcript.is_unknown_plan(Some("plan")));
    // A helper's list has the word `plan`, a colon and its call; nothing else that looks like it is one.
    for (id, helper) in [("plan:toolu_1", true), ("plan:", true), ("plans:x", false), ("Plan:x", false), ("plan", false), ("plan-mode", false)] {
        assert_eq!(is_helpers_plan(Some(id)), helper, "{id}");
    }
    assert!(!is_helpers_plan(None));
}

// ---- the plan that a person approved, and what comes after it

const APPROVED: &str = "# Plan (as approved)\n\n1. Read the parser\n";

#[test]
fn the_plan_as_approved_told_again_late_is_not_drawn_again() {
    let rows = both(|thread| {
        thread.hears(plan("plan-mode", ONE)).hears(call("ask1")).hears(plan("plan-mode", APPROVED)).hears(plan("plan-mode", APPROVED));
    });
    assert_eq!(rows, [ONE.trim_end(), APPROVED.trim_end()]);
}

#[test]
fn the_plan_as_approved_goes_on_through_what_only_says_how_things_are_and_is_whole_after_the_agent_spoke() {
    let rows = both(|thread| {
        thread.hears(call("ask1")).hears(plan("plan-mode", ONE)).hears_all(quiet()).hears(plan("plan-mode", TWO));
    });
    assert_eq!(rows, [TWO.trim_end()]);
    let rows = both(|thread| {
        thread.hears(plan("plan-mode", ONE)).hears(says("Plan approved, starting.")).hears(plan("plan-mode", TWO));
    });
    assert_eq!(rows, [ONE.trim_end(), "Plan approved, starting.", TWO.trim_end()]);
}

// ---- payloads with nothing in them, or not all of it

/// Plans of the kind `markdown` that have no words to draw: none, blank, or something that is no text.
fn no_words() -> Vec<Value> {
    let with = |content: Value| json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "planId": "p", "content": content}});
    vec![
        plan("p", ""),
        plan("p", "\n\n"),
        plan("p", "  \t "),
        plan("p", "\u{a0}\u{3000}"),
        json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "planId": "p"}}),
        with(Value::Null),
        with(json!(7)),
        with(json!(["a"])),
        with(json!({"text": "a"})),
    ]
}

#[test]
fn a_plan_with_no_words_draws_nothing_and_changes_nothing() {
    let rows = both(|thread| {
        thread.hears_all(no_words());
    });
    assert!(rows.is_empty());
    // A plan that goes on after them goes on from where it was.
    let rows = both(|thread| {
        thread.hears(plan("p", ONE)).hears_all(no_words()).hears(plan("p", TWO));
    });
    assert_eq!(rows, [TWO.trim_end()]);
}

#[test]
fn a_plan_with_no_words_for_the_id_of_a_list_takes_the_card_away_and_says_nothing() {
    let mut thread = Thread::loaded();
    thread.hears(steps("p", &[("one", "pending")])).hears(plan("p", "")).hears(plan("p", ""));
    assert_eq!(thread.cards(), (2, 1));
    assert!(thread.rows().is_empty());
}

#[test]
fn a_plan_of_a_kind_that_nobody_reads_draws_nothing_but_replaces_the_list_that_has_its_id() {
    let kind = |kind: Value| json!({"sessionUpdate": "plan_update", "plan": {"type": kind, "planId": "p", "uri": "file:///plan.md"}});
    let mut thread = Thread::loaded();
    thread.hears(json!({"sessionUpdate": "plan_update", "plan": {"planId": "p", "content": ONE}})).hears(kind(json!(3))).hears(kind(json!("file")));
    assert!(thread.told.is_empty(), "{:?}", thread.told);
    thread.hears(steps("p", &[("one", "pending")])).hears(kind(json!("file")));
    assert_eq!(thread.cards(), (2, 1));
}

#[test]
fn a_plan_with_no_id_and_a_plan_with_an_empty_id_are_one_plan() {
    let rows = both(|thread| {
        thread
            .hears(json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "content": ONE}}))
            .hears(json!({"sessionUpdate": "plan_update", "plan": {"type": "markdown", "planId": "", "content": TWO}}));
    });
    assert_eq!(rows, [TWO.trim_end()]);
}

#[test]
fn markdown_that_is_cut_inside_a_fence_or_a_table_goes_on_by_its_bytes() {
    let whole = "# Plan\n\n```rust\nfn main() {\n}\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |";
    let rows = both(|thread| {
        for upto in ["# Plan\n\n```rust\nfn main() {", "# Plan\n\n```rust\nfn main() {\n}\n```\n\n| a | b |\n|---|", whole] {
            thread.hears(plan("p", upto));
        }
    });
    assert_eq!(rows, [whole]);
}

// ---- the words as they were, cut anywhere

/// Texts that have what a cut can tear: a flag of two letters, a family joined by joiners, a letter and the accent that is a char of its own, a keycap, the
/// two chars of a line end of Windows, spaces that no space bar makes, marks that turn a line round, and a sequence of tags.
const UNICODE: [&str; 4] = [
    "Fl\u{1f1e9}\u{1f1ea} Fam\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} caf\u{e9} e\u{301} 1\u{fe0f}\u{20e3} end",
    "# T\r\n\r\n1. a\u{a0}b\r\n2. c\u{3000}d\t\r\n3. e\u{2028}f\u{85}g\r\n",
    "ab\u{202e}cd\u{202c} \u{5d0}\u{5d1}\u{5d2} \u{200b}z\u{feff}y \u{1f3f4}\u{e0067}\u{e0062}\u{e007f}",
    "\u{1112}\u{1161}\u{11ab} \u{915}\u{94d}\u{937}\u{93f} \u{1f9d1}\u{1f3fd}\u{200d}\u{1f4bb}",
];

#[test]
fn a_plan_told_cut_at_every_char_with_each_cut_told_twice_is_kept_exactly() {
    for whole in UNICODE {
        let cuts: Vec<usize> = whole.char_indices().map(|(at, _)| at).chain([whole.len()]).collect();
        let rows = both(|thread| {
            for &at in &cuts {
                thread.hears(plan("p", &whole[..at])).hears(plan("p", &whole[..at]));
            }
        });
        assert_eq!(rows, [whole.trim_end()], "{whole:?}");
    }
}

#[test]
fn what_the_agent_says_in_pieces_cut_anywhere_is_kept_exactly_and_the_plan_with_its_words_adds_nothing() {
    for whole in UNICODE {
        let pieces: Vec<String> = whole.chars().map(String::from).collect();
        let rows = both(|thread| {
            for piece in &pieces {
                thread.hears(says(piece));
            }
            thread.hears(plan("p", whole));
        });
        assert_eq!(rows, [whole], "{whole:?}");
    }
}

#[test]
fn a_plan_over_the_cap_is_cut_inside_its_one_long_line_at_a_whole_grapheme() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let line = format!("x{}", family.repeat(20_000));
    let rows = both(|thread| {
        thread.hears(plan("p", &line)).hears(plan("p", &line));
    });
    assert_eq!(rows, [format!("x{}\u{2026}", family.repeat(11_999))]);
}

// ---- a plan that is what is left of the one before it

#[test]
fn a_plan_that_is_what_is_left_once_its_first_lines_were_cut_away_is_drawn() {
    let before = "# Plan\n\nWhy: speed.\n\n1. one\n2. two\n";
    let after = "1. one\n2. two\n";
    let rows = both(|thread| {
        thread.hears(plan("plan-mode", before)).hears(plan("plan-mode", after));
    });
    assert_eq!(rows, [before.trim_end(), after.trim_end()]);
    // A Thread that is loaded keeps the words from before a call, and must tell what a live one does after it.
    let rows = both(|thread| {
        thread.hears(plan("plan-mode", before)).hears(call("c1")).hears(plan("plan-mode", after));
    });
    assert_eq!(rows, [before.trim_end(), after.trim_end()]);
}

// ---- a removal of a plan

#[test]
fn a_removal_that_the_thread_ignores_leaves_the_message_of_a_plan_open() {
    // The list of a helper is not the Thread's: a window is told nothing of its removal.
    let rows = both(|thread| {
        thread.hears(plan("p", ONE)).hears(removed("plan:toolu_1")).hears(plan("p", TWO));
    });
    assert_eq!(rows, [TWO.trim_end()]);
    // A removal for a plan that the Thread has no list of, where it has one with another id, is ignored as well.
    let rows = both(|thread| {
        thread.hears(steps("plan", &[("one", "pending")])).hears(plan("plan-mode", ONE)).hears(removed("other")).hears(plan("plan-mode", TWO));
    });
    assert_eq!(rows, [TWO.trim_end()]);
}

#[test]
fn a_removal_that_a_window_is_told_of_ends_the_message_of_a_plan_whether_or_not_there_was_a_card_to_take() {
    // A removal that is not ignored tells the window an empty list, and that is a row of its own between the plan and what comes after it.
    for ended in [removed("nobody"), removed_nothing()] {
        let rows = both(|thread| {
            thread.hears(plan("p", ONE)).hears(ended.clone()).hears(plan("p", TWO));
        });
        assert_eq!(rows, [ONE.trim_end(), TWO.trim_end()], "{ended}");
    }
    let rows = both(|thread| {
        thread.hears(steps("plan", &[("one", "pending")])).hears(plan("plan-mode", ONE)).hears(removed("plan")).hears(plan("plan-mode", TWO));
    });
    assert_eq!(rows, [ONE.trim_end(), TWO.trim_end()]);
}

#[test]
fn the_removal_of_the_plan_that_was_drawn_as_a_document_ends_its_message() {
    let rows = both(|thread| {
        thread.hears(plan("p", ONE)).hears(removed("p")).hears(plan("p", TWO));
    });
    assert_eq!(rows, [ONE.trim_end(), TWO.trim_end()]);
}

// ---- a card of steps that is drawn after a plan

#[test]
fn a_card_of_steps_that_is_drawn_after_a_plan_ends_its_message() {
    let rows = both(|thread| {
        thread.hears(plan("plan-mode", ONE)).hears(steps("plan", &[("one", "pending")])).hears(plan("plan-mode", TWO));
    });
    assert_eq!(rows, [ONE.trim_end(), TWO.trim_end()]);
}

#[test]
fn a_card_that_changes_between_two_tellings_of_a_plan_ends_its_message_and_one_that_does_not_change_ends_nothing() {
    let list = [("one", "pending")];
    let rows = both(|thread| {
        thread.hears(steps("plan", &list)).hears(plan("plan-mode", ONE)).hears(steps("plan", &[("one", "in_progress")])).hears(plan("plan-mode", TWO));
    });
    assert_eq!(rows, [ONE.trim_end(), TWO.trim_end()]);
    let rows = both(|thread| {
        thread.hears(steps("plan", &list)).hears(plan("plan-mode", ONE)).hears(steps("plan", &list)).hears(plan("plan-mode", TWO));
    });
    assert_eq!(rows, [TWO.trim_end()]);
    // The list of a helper is never drawn, so it is no card to end the message.
    let rows = both(|thread| {
        thread.hears(plan("plan-mode", ONE)).hears(steps("plan:toolu_1", &list)).hears(plan("plan-mode", TWO));
    });
    assert_eq!(rows, [TWO.trim_end()]);
}

#[test]
fn a_plan_that_takes_the_card_of_its_id_away_is_told_whole() {
    let list = [("one", "pending")];
    let rows = both(|thread| {
        thread.hears(steps("p", &list)).hears(plan("p", ONE)).hears(steps("p", &list)).hears(plan("p", TWO));
    });
    assert_eq!(rows, [ONE.trim_end(), TWO.trim_end()]);
}

// ---- a plan over the cap that goes on growing

#[test]
fn a_plan_over_the_cap_that_grows_is_not_drawn_again_for_the_count_in_the_words_that_say_the_cut() {
    let line = |n: usize| format!("{n:04} {}\n", "x".repeat(94));
    let upto = |lines: usize| (0..lines).map(line).collect::<String>();
    let grows = |thread: &mut Thread| {
        for lines in [590, 600, 610, 620, 630, 640, 640] {
            thread.hears(plan("p", &upto(lines)));
        }
    };
    let rows = both(grows);
    // One message: what fits under the cap as it came, and the words that say how many lines are left out as of the first telling over it.
    assert_eq!(rows.len(), 1, "{} messages", rows.len());
    assert!(rows[0].starts_with("0000 x") && rows[0].ends_with("\n\n\u{2026} 10 more lines"), "{:?}", &rows[0][rows[0].len() - 40..]);
    let mut thread = Thread::live();
    grows(&mut thread);
    let drawn: usize = thread.told.iter().map(|draw| if let Draw::Said { text, .. } = draw { text.len() } else { 0 }).sum();
    assert_eq!(drawn, rows[0].len(), "nothing is told twice");
}

#[test]
fn a_plan_over_the_cap_that_is_edited_inside_what_is_shown_is_told_whole() {
    let line = |n: usize| format!("{n:04} {}\n", "x".repeat(94));
    let upto = |lines: usize| (0..lines).map(line).collect::<String>();
    let edited = upto(640).replacen("0100 ", "0100!", 1);
    let rows = both(|thread| {
        thread.hears(plan("p", &upto(620))).hears(plan("p", &edited));
    });
    assert_eq!(rows.len(), 2, "{} messages", rows.len());
}
