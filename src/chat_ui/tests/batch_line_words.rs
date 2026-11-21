//! The line of a batch says what it does while the batch is open and what it did when it has settled (his A987a, b2489: `Running 69 commands` turns to `Ran 69 commands`),
//! in the words and the parts of Cursor (b2488: `Editing 8 files, explored 5 files, ran 92 commands +17`). A batch is open while the agent is at work and nothing
//! follows its calls but what belongs to them or waits for the end of the turn: what the agent says, a person's message, a question and the end of the turn end it.
//! The drawing is in `window_tests/batch_line.rs`.

use crate::chat::{Item, Tool, ToolState};
use crate::chat_ui::rows::{batch_open, fold_phrase_of_run, line_inks};
use crate::theme::{Appearance, Theme};

fn call(id: &str, title: &str, kind: &str) -> Item {
    Item::Tool(Tool { id: id.into(), title: title.into(), kind: kind.into(), state: ToolState::Done, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

fn person(text: &str, queued: bool) -> Item {
    Item::User { text: text.into(), queued, files: Vec::new() }
}

/// A turn that has run three commands and read a file after what the person said (the run is the items 1 to 4).
fn at_work() -> Vec<Item> {
    vec![person("tidy the parser", false), call("1", "cargo build", "execute"), call("2", "cargo test", "execute"), call("3", "Read src/parser.rs", "read"), call("4", "cargo fmt", "execute")]
}

fn words(items: &[Item], batch: bool, tell_took: bool, worked: Option<u64>) -> String {
    fold_phrase_of_run(items, 1, 4, tell_took, batch, worked, None, |_| false).0.plain()
}

#[test]
fn the_line_of_an_open_batch_says_the_present_verb_and_the_line_of_a_settled_one_the_past_with_the_same_numbers() {
    let items = at_work();
    assert_eq!(words(&items, true, true, None), "Exploring 1 file, ran 3 commands");
    assert_eq!(words(&items, false, true, None), "Explored 1 file, ran 3 commands");
    // The line of a run that says no time of its calls says what is done in the same tense.
    assert_eq!(words(&items, true, false, None), "Exploring 1 file, ran 3 commands");
    assert_eq!(words(&items, false, false, None), "Explored 1 file, ran 3 commands");
    // A run that is only commands leads with the command's own verb.
    let commands = vec![person("go", false), call("1", "cargo build", "execute"), call("2", "cargo test", "execute"), call("3", "cargo fmt", "execute"), call("4", "cargo doc", "execute")];
    assert_eq!(words(&commands, true, true, None), "Running 4 commands");
    assert_eq!(words(&commands, false, true, None), "Ran 4 commands");
}

#[test]
fn the_line_of_a_batch_does_not_begin_with_the_time_of_the_turn_and_the_time_of_its_calls_follows_its_stat_where_it_is_told() {
    // Mended to the new fact (b2499, b2111): the closed line was the time and no more (`Worked for 45s`, b2039); a line says what was done, shut or open, whatever time is
    // told of the turn (it is the title of the stamp under the answer), and a Thread that groups its calls tells how long they took after the words once the run is over.
    let items = at_work();
    assert_eq!(words(&items, false, true, Some(45)), "Explored 1 file, ran 3 commands");
    assert_eq!(words(&items, false, false, Some(45)), "Explored 1 file, ran 3 commands");
    let took = |batch: bool, secs: u64| fold_phrase_of_run(&items, 1, 4, true, batch, None, Some(secs), |_| false).0.plain();
    assert_eq!(took(false, 14), "Explored 1 file, ran 3 commands \u{b7} 14s");
    assert_eq!(took(true, 14), "Exploring 1 file, ran 3 commands \u{b7} 14s", "the time of the calls does not change the tense of the words");
    assert_eq!(took(false, 0), "Explored 1 file, ran 3 commands", "calls that took less than a second say nothing of it");
}

#[test]
fn a_batch_is_open_while_the_agent_is_at_work_and_nothing_that_ends_a_batch_follows_it() {
    let mut items = at_work();
    let end = items.len();
    assert!(batch_open(&items, end, true, |_| false), "the calls are the last of the Thread and the agent is at work");
    assert!(!batch_open(&items, end, false, |_| false), "the turn is over: the batch has settled");
    // What the agent says ends a batch, and so does a message of the person, a question and the end of the turn.
    items.push(Item::Said("I will run the tests.".into()));
    assert!(!batch_open(&items, end, true, |_| false), "the agent said something after it: it is a batch that ended");
    let mut after_person = at_work();
    after_person.push(person("and the docs", false));
    assert!(!batch_open(&after_person, end, true, |_| false), "a person said something after it");
    let mut after_footer = at_work();
    after_footer.push(Item::Footer { how: crate::chat::How::Fine, words: "done".into(), secs: 1 });
    assert!(!batch_open(&after_footer, end, true, |_| false), "the turn ended");
    // A message that waits for the end of the turn, and the calls of a helper that the batch started, do not end it.
    let mut waiting = at_work();
    waiting.push(person("and the docs", true));
    assert!(batch_open(&waiting, end, true, |_| false), "a queued message waits for the end of the turn");
    let mut helper = at_work();
    helper.push(call("5", "Read src/lib.rs", "read"));
    assert!(batch_open(&helper, end, true, |at| at == end), "the call of a helper belongs to the batch");
    assert!(!batch_open(&helper, end, true, |_| false), "and a call of the agent's own that is not in the run is not of it");
}

#[test]
fn the_line_that_is_open_is_drawn_from_the_batch_and_not_from_the_turn() {
    // A run that something follows is a settled batch even though the turn goes on: its line says what it did.
    let mut items = at_work();
    items.push(Item::Said("The build is red.".into()));
    items.push(call("5", "cargo build", "execute"));
    let (first, second) = (batch_open(&items, 5, true, |_| false), batch_open(&items, 7, true, |_| false));
    assert_eq!((first, second), (false, true), "the first run is followed by the answer, the second is the last of the Thread");
}

#[test]
fn the_action_is_a_step_brighter_than_the_details_and_the_stat_is_green_and_red() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let inks = line_inks(theme);
        let on = crate::chat_ui::pane(theme);
        // The chat's own contrast, which lays an ink that lets some of the pane through over the pane first (the quiet ink of a dark look is one).
        let (action, details) = (crate::chat_ui::contrast(inks.action, on), crate::chat_ui::contrast(inks.details, on));
        assert!(action > details, "{appearance:?}: the action reads stronger than the details: {action} against {details}");
        assert!(details >= 4.5, "{appearance:?}: the details are words and read at 4.5 to 1: {details}");
        assert_ne!(inks.plus, inks.minus, "{appearance:?}: the two sides of a stat are not one colour");
    }
}
