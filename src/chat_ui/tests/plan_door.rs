//! The door from a plan to the work: the plan as words, what the Thread starts a new conversation with, and when a plan card has its two buttons
//! (`Copy plan`, `Implement in a new Thread`). Pure: the words are made from the steps or the ask as the window gets them, the state of the door from the
//! log; the drawing and the new Thread are in `window_tests::plan_door` and `workspace::plan_door_tests`.

use crate::chat::{self, Ask, AskKind, ChatLog, Detail, Event, How, Item, Step, StepStatus};
use crate::chat_ui::plan_door::{Card, Door, LEAD, asked_plan_text, card_at, door, door_at, draft, plan_text, text_of};

fn step(what: &str, status: StepStatus) -> Step {
    Step { what: what.into(), status }
}

fn pending(words: &[&str]) -> Vec<Step> {
    words.iter().map(|what| step(what, StepStatus::Pending)).collect()
}

/// Whether a fence that a reader of markdown opens is closed again by the end of `text`: a list that goes on after it is a list and not a code block.
fn fences_balance(text: &str) -> bool {
    let mut open: Option<(char, usize)> = None;
    for line in text.lines() {
        let line = line.trim_start();
        let Some(mark) = line.chars().next().filter(|c| matches!(c, '`' | '~')) else { continue };
        let run = line.chars().take_while(|c| *c == mark).count();
        if run < 3 {
            continue;
        }
        match open {
            Some((m, n)) if m == mark && run >= n && line.chars().all(|c| c == mark) => open = None,
            None => open = Some((mark, run)),
            _ => {}
        }
    }
    open.is_none()
}

// ---- the words of a plan ----

#[test]
fn a_plan_with_no_steps_or_only_blank_ones_has_no_words() {
    assert_eq!(plan_text(&[]), None);
    assert_eq!(plan_text(&pending(&["", "   ", "\n\t\n"])), None);
    // A step of nothing but the characters that turn a line round is as blank as one of spaces: nothing is left of it.
    assert_eq!(plan_text(&pending(&["\u{202e}\u{2066}"])), None);
}

#[test]
fn one_step_is_a_list_of_one() {
    assert_eq!(plan_text(&pending(&["Read `src/parse.rs`"])).as_deref(), Some("1. Read `src/parse.rs`"));
}

#[test]
fn the_steps_are_numbered_from_one_as_the_agent_worded_them_and_the_text_has_no_newline_at_its_end() {
    let steps = vec![step("Read the parser", StepStatus::Done), step("Split `parse` in two", StepStatus::Doing), step("Run the tests", StepStatus::Pending)];
    // What was done is in the plan as well: the words are the plan, and a mark of where it stands would be words that the agent did not say.
    assert_eq!(plan_text(&steps).as_deref(), Some("1. Read the parser\n2. Split `parse` in two\n3. Run the tests"));
}

#[test]
fn two_hundred_steps_are_numbered_to_two_hundred_and_the_second_line_of_a_step_stands_under_its_words() {
    let mut steps: Vec<Step> = (1..=200).map(|n| step(&format!("step {n}"), StepStatus::Pending)).collect();
    steps[9].what = "step 10\nsecond line of ten".into();
    steps[149].what = "step 150\nsecond line of a hundred and fifty".into();
    let text = plan_text(&steps).expect("a plan");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 202, "200 steps and two lines that go on");
    assert_eq!(lines[0], "1. step 1");
    assert_eq!(lines[9], "10. step 10");
    assert_eq!(lines[10], "    second line of ten", "under the words of `10. `: four columns");
    assert_eq!(lines[150], "150. step 150");
    assert_eq!(lines[151], "     second line of a hundred and fifty", "under the words of `150. `: five columns");
    assert_eq!(*lines.last().unwrap(), "200. step 200");
    assert!(!text.ends_with('\n'));
}

#[test]
fn a_blank_step_is_left_out_and_the_numbers_do_not_skip() {
    assert_eq!(plan_text(&pending(&["first", "", "  ", "second"])).as_deref(), Some("1. first\n2. second"));
}

#[test]
fn a_fence_that_a_step_opens_and_does_not_close_is_closed_so_that_the_steps_after_it_stay_a_list() {
    let text = plan_text(&pending(&["Add the test:\n```rust\nfn a() {}", "Run it"])).expect("a plan");
    assert!(fences_balance(&text), "no step is left holding the rest of the plan in a block of code: {text:?}");
    assert!(text.contains("\n2. Run it"), "the next step is a step of the list: {text:?}");
    assert_eq!(text, "1. Add the test:\n   ```rust\n   fn a() {}\n   ```\n2. Run it");
    // A fence of tildes is closed with tildes, and of four marks with four.
    let tildes = plan_text(&pending(&["~~~~\nopen", "next"])).expect("a plan");
    assert_eq!(tildes, "1. ~~~~\n   open\n   ~~~~\n2. next");
}

#[test]
fn a_fence_that_a_step_closes_is_left_as_it_is() {
    let words = "Add the test:\n```\nfn a() {}\n```\nthen look";
    let text = plan_text(&pending(&[words, "Run it"])).expect("a plan");
    assert_eq!(text, "1. Add the test:\n   ```\n   fn a() {}\n   ```\n   then look\n2. Run it");
    assert!(fences_balance(&text));
}

#[test]
fn links_code_and_marks_of_a_step_are_not_touched() {
    let words = "Read [the docs](https://example.com/a_(b)) and `x_y` for **both** <b>things</b> & more";
    assert_eq!(plan_text(&pending(&[words])).unwrap(), format!("1. {words}"));
}

#[test]
fn words_that_run_right_to_left_stay_as_they_are_and_the_characters_that_turn_a_line_round_are_taken_out() {
    let hebrew = "\u{5e7}\u{5e8}\u{5d0} \u{5d0}\u{5ea} \u{5d4}\u{5de}\u{5e0}\u{5ea}\u{5d7} src/parse.rs";
    let arabic = "\u{627}\u{642}\u{631}\u{623} \u{627}\u{644}\u{645}\u{644}\u{641}";
    let text = plan_text(&pending(&[hebrew, arabic])).unwrap();
    assert_eq!(text, format!("1. {hebrew}\n2. {arabic}"));
    // The nine of the Trojan Source: an override that makes `txt.seton` read as `notes.txt`.
    assert_eq!(plan_text(&pending(&["Read \u{202e}txt.seton\u{202c} first"])).as_deref(), Some("1. Read txt.seton first"));
    // A mark of direction that makes no line read another way is kept.
    assert!(plan_text(&pending(&["a\u{200f}b"])).unwrap().contains('\u{200f}'));
}

#[test]
fn a_step_with_windows_line_ends_is_read_as_lines() {
    assert_eq!(plan_text(&pending(&["one\r\ntwo"])).as_deref(), Some("1. one\n   two"));
}

// ---- the plan of an ask ----

fn approve(plan: Option<&str>) -> Ask {
    Ask {
        id: 7,
        what: AskKind::Permission,
        title: "Approve Plan".into(),
        details: Vec::new(),
        offers: vec!["Yes, and manually approve edits".into(), "No, keep planning".into()],
        shape: chat::Shape { call: Some("plan-1".into()), ways: vec!["allow_once".into(), "reject_once".into()], plan: plan.map(str::to_string), ..Default::default() },
        answer: None,
    }
}

#[test]
fn the_plan_an_agent_asked_to_approve_is_its_words_as_written_without_the_blank_lines_at_its_ends() {
    let plan = "\n\n# Tidy the parser\n\n1. Read `src/parse.rs`\n2. Split `parse` in two  \n\n   a note under it\n\n\n";
    assert_eq!(
        asked_plan_text(&approve(Some(plan))).as_deref(),
        Some("# Tidy the parser\n\n1. Read `src/parse.rs`\n2. Split `parse` in two  \n\n   a note under it"),
        "its own blank lines and the spaces that make a line break are in it"
    );
    assert_eq!(asked_plan_text(&approve(Some("  indented first line\nsecond"))).as_deref(), Some("  indented first line\nsecond"), "a first line keeps its indent");
    assert_eq!(asked_plan_text(&approve(Some("1. Read \u{202e}txt.seton\n2. Done"))).as_deref(), Some("1. Read txt.seton\n2. Done"));
}

#[test]
fn an_ask_with_no_plan_or_a_blank_one_has_no_words() {
    assert_eq!(asked_plan_text(&approve(None)), None);
    assert_eq!(asked_plan_text(&approve(Some(" \n\t\n "))), None);
    assert_eq!(asked_plan_text(&approve(Some("\u{202e}"))), None);
    // What Cursor asks to accept is a message and a name: no plan in the ask to carry.
    let mut cursor = approve(None);
    cursor.what = AskKind::Plan;
    cursor.details = vec![Detail::Output("an overview".into())];
    assert_eq!(asked_plan_text(&cursor), None);
}

#[test]
fn the_words_of_a_row_are_the_steps_of_a_plan_card_or_the_plan_of_an_ask_and_nothing_else() {
    assert_eq!(text_of(&Item::Plan(pending(&["a", "b"]))).as_deref(), Some("1. a\n2. b"));
    assert_eq!(text_of(&Item::Ask(Box::new(approve(Some("1. a"))))).as_deref(), Some("1. a"));
    assert_eq!(text_of(&Item::Ask(Box::new(approve(None)))), None);
    assert_eq!(text_of(&Item::Said("1. a".into())), None);
    assert_eq!(text_of(&Item::Plan(Vec::new())), None);
}

#[test]
fn the_draft_of_a_new_thread_says_what_the_plan_is_for_and_is_the_plan_whole_under_it() {
    assert_eq!(draft("1. a\n2. b"), format!("{LEAD}\n\n1. a\n2. b"));
    assert!(LEAD.ends_with(':') && !LEAD.contains('\n'), "one line that leads to the plan: {LEAD:?}");
}

// ---- the door ----

#[test]
fn the_door_by_the_state_of_the_card() {
    let table = [
        (Card::Asking, false, Door::Shut),
        (Card::Asking, true, Door::Shut),
        (Card::AtWork, false, Door::Shut),
        (Card::AtWork, true, Door::Shut),
        (Card::Older, false, Door::Shut),
        (Card::Older, true, Door::Shut),
        (Card::Left { undone: 0 }, false, Door::Shut),
        (Card::Left { undone: 0 }, true, Door::Shut),
        (Card::Left { undone: 1 }, false, Door::Both),
        (Card::Left { undone: 5 }, true, Door::Copy),
        (Card::Decided, false, Door::Both),
        (Card::Decided, true, Door::Copy),
    ];
    for (card, busy, want) in table {
        assert_eq!(door(card, busy), want, "{card:?}, busy: {busy}");
    }
}

fn user() -> Event {
    Event::User { text: "plan it".into(), queued: false, files: Vec::new() }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

fn ask_event(id: u64, plan: Option<&str>) -> Event {
    let ask = approve(plan);
    Event::Ask { id, what: ask.what, title: ask.title, details: ask.details, offers: ask.offers, shape: ask.shape }
}

fn log_of(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn asks_of(log: &ChatLog) -> Vec<usize> {
    log.items.iter().enumerate().filter_map(|(at, item)| matches!(item, Item::Ask(_)).then_some(at)).collect()
}

fn plans_of(log: &ChatLog) -> Vec<usize> {
    log.items.iter().enumerate().filter_map(|(at, item)| matches!(item, Item::Plan(_)).then_some(at)).collect()
}

#[test]
fn a_plan_that_the_agent_asks_to_approve_has_no_door_while_it_waits_and_both_buttons_once_it_was_answered_either_way() {
    let waiting = || log_of(vec![user(), Event::Started, ask_event(1, Some("1. a\n2. b"))]);
    let mut log = waiting();
    let at = asks_of(&log)[0];
    assert_eq!(card_at(&log, at), Some(Card::Asking));
    assert_eq!(door_at(&log, at), Door::Shut, "the card over the field is the place of the question: the row has nothing");
    for (label, ok) in [("Yes, and manually approve edits", true), ("No, keep planning", false)] {
        let mut answered = waiting();
        answered.apply(Event::Answered { id: 1, label: Some(label.into()), ok });
        assert_eq!(card_at(&answered, at), Some(Card::Decided), "{label}");
        // The agent goes on with its turn after the answer (it builds, or it goes on planning): the Thread is busy, and the door only copies.
        assert_eq!(door_at(&answered, at), Door::Copy, "{label}: the turn goes on");
        answered.apply(done());
        assert_eq!(door_at(&answered, at), Door::Both, "{label}: the turn is over");
    }
    // A turn that ended with no answer to the ask is an ask that was given up: it is decided too (the line says `Not approved`).
    log.apply(Event::Done { how: How::Stopped, words: "stopped".into(), secs: 1 });
    assert_eq!(card_at(&log, at), Some(Card::Decided));
    assert_eq!(door_at(&log, at), Door::Both);
}

#[test]
fn an_ask_with_no_plan_in_it_has_no_card_and_no_door() {
    let mut log = log_of(vec![user(), Event::Started, ask_event(1, None), Event::Answered { id: 1, label: Some("Yes".into()), ok: true }, done()]);
    let at = asks_of(&log)[0];
    assert_eq!(card_at(&log, at), None);
    assert_eq!(door_at(&log, at), Door::Shut);
    log.apply(Event::Said { text: "a message".into(), fresh: true });
    assert_eq!(card_at(&log, log.items.len() - 1), None, "a message is no plan card");
    assert_eq!(door_at(&log, 99), Door::Shut, "no row at all");
}

#[test]
fn the_plan_of_a_turn_that_goes_on_has_no_door_and_at_the_end_of_the_turn_it_has_one() {
    let steps = vec![step("a", StepStatus::Doing), step("b", StepStatus::Pending)];
    let mut log = log_of(vec![user(), Event::Started, Event::Plan { steps }]);
    let at = plans_of(&log)[0];
    assert_eq!(card_at(&log, at), Some(Card::AtWork));
    assert_eq!(door_at(&log, at), Door::Shut, "it changes under the eyes and nothing is decided about it");
    log.apply(done());
    assert_eq!(card_at(&log, at), Some(Card::Left { undone: 2 }));
    assert_eq!(door_at(&log, at), Door::Both);
}

#[test]
fn a_plan_with_every_step_done_has_no_door_and_one_with_a_step_left_has_it() {
    let all = vec![step("a", StepStatus::Done), step("b", StepStatus::Done)];
    let log = log_of(vec![user(), Event::Started, Event::Plan { steps: all }, done()]);
    let at = plans_of(&log)[0];
    assert_eq!(card_at(&log, at), Some(Card::Left { undone: 0 }));
    assert_eq!(door_at(&log, at), Door::Shut, "there is nothing left to build");
    let some = vec![step("a", StepStatus::Done), step("b", StepStatus::Doing), step("c", StepStatus::Pending)];
    let log = log_of(vec![user(), Event::Started, Event::Plan { steps: some }, done()]);
    assert_eq!(card_at(&log, plans_of(&log)[0]), Some(Card::Left { undone: 2 }));
    assert_eq!(door_at(&log, plans_of(&log)[0]), Door::Both);
}

#[test]
fn only_the_newest_plan_card_has_its_buttons_and_a_plan_that_was_asked_after_it_does_not_take_them_away() {
    let log = log_of(vec![
        user(),
        Event::Started,
        Event::Plan { steps: vec![step("old", StepStatus::Pending)] },
        done(),
        user(),
        Event::Started,
        Event::Plan { steps: vec![step("new", StepStatus::Pending)] },
        ask_event(1, Some("1. a plan")),
        Event::Answered { id: 1, label: Some("Yes, and manually approve edits".into()), ok: true },
        done(),
    ]);
    let (plans, asks) = (plans_of(&log), asks_of(&log));
    assert_eq!((plans.len(), asks.len()), (2, 1));
    assert_eq!(card_at(&log, plans[0]), Some(Card::Older));
    assert_eq!(door_at(&log, plans[0]), Door::Shut, "the lists of to-dos that every turn tells would leave a pair of buttons under each");
    assert_eq!(door_at(&log, plans[1]), Door::Both);
    // The two kinds do not take each other's place: the list of to-dos that came with an approved plan does not take its buttons away.
    assert_eq!(door_at(&log, asks[0]), Door::Both);
}

#[test]
fn a_plan_that_the_agent_asked_again_in_the_same_turn_has_no_buttons_and_the_plan_of_an_earlier_turn_keeps_its_own() {
    let answer = |id: u64, ok: bool| Event::Answered { id, label: Some(if ok { "Yes, and manually approve edits" } else { "No, keep planning" }.into()), ok };
    let log = log_of(vec![
        user(),
        Event::Started,
        ask_event(1, Some("1. first")),
        answer(1, false),
        ask_event(2, Some("1. second")),
        answer(2, true),
        done(),
        user(),
        Event::Started,
        ask_event(3, Some("1. third")),
        answer(3, true),
        done(),
    ]);
    let asks = asks_of(&log);
    assert_eq!(asks.len(), 3);
    assert_eq!(card_at(&log, asks[0]), Some(Card::Older), "the plan that was refused and asked again in the same turn");
    assert_eq!(door_at(&log, asks[0]), Door::Shut);
    assert_eq!(card_at(&log, asks[1]), Some(Card::Decided), "the one that was approved: a decision of its turn, which a later turn does not take back");
    assert_eq!(door_at(&log, asks[1]), Door::Both);
    assert_eq!(card_at(&log, asks[2]), Some(Card::Decided));
    assert_eq!(door_at(&log, asks[2]), Door::Both);
}

#[test]
fn a_door_under_the_plan_of_an_earlier_turn_only_copies_while_a_later_turn_works() {
    let mut log = log_of(vec![user(), Event::Started, Event::Plan { steps: pending(&["a", "b"]) }, done()]);
    let at = plans_of(&log)[0];
    assert_eq!(door_at(&log, at), Door::Both);
    log.apply(user());
    log.apply(Event::Started);
    assert_eq!(card_at(&log, at), Some(Card::Left { undone: 2 }), "the turn that works has no plan of its own yet");
    assert_eq!(door_at(&log, at), Door::Copy, "a second agent on the same folder while the first one works is not offered");
    // A plan that this turn tells makes the old one older, and it is the one at work.
    log.apply(Event::Plan { steps: pending(&["c"]) });
    assert_eq!(card_at(&log, at), Some(Card::Older));
    assert_eq!(card_at(&log, plans_of(&log)[1]), Some(Card::AtWork));
}

#[test]
fn a_question_that_waits_is_busy_as_a_turn_that_goes_on_is() {
    let mut log = log_of(vec![user(), Event::Started, Event::Plan { steps: pending(&["a"]) }, done()]);
    let at = plans_of(&log)[0];
    assert_eq!(door_at(&log, at), Door::Both);
    // A question of its own that waits, with no turn working (an agent that asks between turns).
    log.apply(Event::Ask {
        id: 9,
        what: AskKind::Question,
        title: "Which folder?".into(),
        details: Vec::new(),
        offers: vec!["here".into()],
        shape: chat::Shape::default(),
    });
    assert_eq!(door_at(&log, at), Door::Copy);
}
