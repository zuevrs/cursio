//! What the log of a Thread keeps of its items so that one more event does not read all of them again (`Scans`: where the turn that goes on
//! begins, the places of the tools, the questions and the calls that they stand for; the mends of `night_scaling_not_quadratic`). The loops that
//! these places took the place of are written out here as the definition, and a long run of random events (a person's messages, some of them
//! waiting, the calls and their ends, questions told and told again, a cut of the items, the end of a turn) holds the log to them after every event.

use super::*;
use crate::testkit::mutate::Rng;
use std::collections::HashSet;

fn person(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

fn began(id: &str, title: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: "execute".into(), parent: None, agent: None, args: None }
}

fn ended(id: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: String::new(), ok: true, details: Vec::new(), stopped: false }
}

fn permission(id: u64, title: &str, call: Option<&str>) -> Event {
    Event::Ask {
        id,
        what: AskKind::Permission,
        title: title.into(),
        details: Vec::new(),
        offers: vec!["Allow".into(), "Reject".into()],
        shape: Shape { call: call.map(str::to_string), ..Shape::default() },
    }
}

fn told(events: impl IntoIterator<Item = Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn states(log: &ChatLog) -> Vec<(String, ToolState)> {
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Tool(tool) => Some((tool.id.clone(), tool.state)),
            _ => None,
        })
        .collect()
}

/// The items in a line, for the message of a test that fails: `U` a message, `q` one that waits, `id~` a tool at work and `id.` one that is over,
/// `?n` a question, `F` the end of a turn.
fn trace(items: &[Item]) -> String {
    items
        .iter()
        .map(|item| match item {
            Item::User { queued: false, .. } => "U".to_string(),
            Item::User { queued: true, .. } => "q".to_string(),
            Item::Tool(tool) => format!("{}{}", tool.id, if tool.state == ToolState::Running { "~" } else { "." }),
            Item::Ask(ask) => format!("?{}", ask.id),
            Item::Footer { .. } => "F".to_string(),
            _ => "-".to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Where the turn that goes on begins, by reading the items from the end.
fn turn_by_reading(items: &[Item]) -> usize {
    items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).map_or(0, |at| at + 1)
}

/// The place of the last tool of this id in the turn, by reading the turn; and, where there is none, the last one of this id that still runs
/// before it, after the last footer.
fn tool_by_reading(items: &[Item], id: &str) -> (Option<usize>, Option<usize>) {
    let turn = turn_by_reading(items);
    let in_turn = items[turn..].iter().rposition(|item| matches!(item, Item::Tool(tool) if tool.id == id)).map(|pos| turn + pos);
    let after_footer = items.iter().rposition(|item| matches!(item, Item::Footer { .. })).map_or(0, |at| at + 1);
    let running = if after_footer >= turn {
        None
    } else {
        items[after_footer..turn]
            .iter()
            .rposition(|item| matches!(item, Item::Tool(tool) if tool.id == id && tool.state == ToolState::Running))
            .map(|pos| after_footer + pos)
    };
    (in_turn, running)
}

/// The call that a question about this title is paired with, by reading the turn: the latest call that no other question names, whose title
/// or command is the question's.
fn call_by_reading(items: &[Item], id: u64, title: &str, details: &[Detail]) -> Option<String> {
    let turn = turn_by_reading(items);
    let claimed: HashSet<&str> = items[turn..]
        .iter()
        .filter_map(|item| match item {
            Item::Ask(other) if other.id != id => other.call(),
            _ => None,
        })
        .collect();
    let ask_clean = clean_shell_for_pair(title.trim().trim_end_matches('?'));
    let ask_cmd = details
        .iter()
        .find_map(|d| match d {
            Detail::Output(line) => line.strip_prefix("$ "),
            _ => None,
        })
        .map(clean_shell_for_pair)
        .unwrap_or("");
    items[turn..].iter().rev().find_map(|item| match item {
        Item::Tool(tool) if !tool.id.is_empty() && !claimed.contains(tool.id.as_str()) => {
            let tool_clean = clean_shell_for_pair(tool.title.trim());
            let same_title = !title.is_empty() && tool.title == title;
            let same_clean = (!ask_clean.is_empty() && (tool_clean == ask_clean || tool.args.as_deref().map(clean_shell_for_pair) == Some(ask_clean)))
                || (!ask_cmd.is_empty() && (tool_clean == ask_cmd || tool.args.as_deref().map(clean_shell_for_pair) == Some(ask_cmd)));
            (same_title || same_clean).then(|| tool.id.clone())
        }
        _ => None,
    })
}

const TITLES: [&str; 4] = ["Run cargo test", "Run cargo build", "Edit src/main.rs", "Read Cargo.toml"];

fn some_event(rng: &mut Rng, log: &ChatLog) -> Event {
    let tool = format!("t{}", rng.below(6));
    let title = TITLES[rng.below(TITLES.len())];
    match rng.below(18) {
        0 | 1 => person(&format!("say {}", rng.below(5)), false),
        2 => person(&format!("then {}", rng.below(5)), true),
        3 => Event::Started,
        4 => Event::Said { text: "words".into(), fresh: rng.below(2) == 0 },
        5 | 6 => began(&tool, title),
        7 | 8 => ended(&tool),
        9..=11 => {
            let call = (rng.below(5) == 0).then(|| format!("t{}", rng.below(6)));
            permission(rng.below(5) as u64, title, call.as_deref())
        }
        12 => Event::Answered { id: rng.below(5) as u64, label: Some("Allow".into()), ok: true },
        13 => Event::Unqueued { at: rng.below(2) },
        14 => Event::QueueMoved { from: 0, to: 1 },
        15 => Event::Done { how: How::Fine, words: "Worked".into(), secs: 1 },
        _ => Event::Truncated { keep: rng.below(log.items.len() + 1) },
    }
}

#[test]
fn what_the_log_keeps_of_its_items_is_what_reading_them_would_say_after_every_event() {
    for seed in 0..120_u64 {
        let mut rng = Rng::new(0x5ca1e + seed);
        let mut log = told([Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s".into()) }]);
        for step in 0..60 {
            let event = some_event(&mut rng, &log);
            // What the question is about, when it is one that is told for the first time or again: the loop's answer before the event.
            let paired = match &event {
                Event::Ask { id, what: AskKind::Permission, title, details, shape, .. } if shape.call.is_none() => call_by_reading(&log.items, *id, title, details),
                _ => None,
            };
            // The last question of this number: whether it was answered, the call it had, and whether it was asked in the words that the event says.
            let before = match &event {
                Event::Ask { id, title, details, offers, .. } => log.items.iter().rev().find_map(|item| match item {
                    Item::Ask(ask) if ask.id == *id => Some((ask.answer.is_some(), ask.shape.call.clone(), ask.title == *title && ask.details == *details && ask.offers == *offers)),
                    _ => None,
                }),
                _ => None,
            };
            let asked = match &event {
                Event::Ask { id, shape, .. } => Some((*id, shape.call.clone())),
                _ => None,
            };
            let shown = format!("{event:?}");
            log.apply(event);
            let at = format!("seed {seed}, step {step}, after {shown}");
            let items = trace(&log.items);
            assert_eq!(log.turn_start(), turn_by_reading(&log.items), "{at}: where the turn begins; items {items}");
            for tool in 0..6 {
                let id = format!("t{tool}");
                let (in_turn, running) = tool_by_reading(&log.items, &id);
                let got = log.tool_at(&id);
                match in_turn {
                    Some(place) => assert_eq!(got, Some(place), "{at}: the last tool {id} of the turn; items {items}"),
                    None => assert_eq!(got, running, "{at}: no tool {id} in the turn, the last that still runs before it; items {items}"),
                }
            }
            if let Some((id, told_call)) = asked {
                let now = log.items.iter().rev().find_map(|item| match item {
                    Item::Ask(ask) if ask.id == id => Some(ask.shape.call.clone()),
                    _ => None,
                });
                let expected = match before {
                    // The question is told again while it waits: the call that it says or is paired with, and else the one it had.
                    Some((false, had, _)) => Some(told_call.or(paired).or(had)),
                    // Told again in the same words after it was answered, it is the same question and has what it had.
                    Some((true, had, true)) => Some(had),
                    // Told in other words with the number of one that was answered (a program that is run again counts from 1), or told for the first time: a new question, with the call
                    // that it says or is paired with. It was dropped as the old one told again before, and its call was the old one's.
                    Some((true, _, false)) | None => Some(told_call.or(paired)),
                };
                assert_eq!(now, expected, "{at}: the call of question {id}; items {items}");
            }
        }
    }
}

#[test]
fn a_result_finds_its_call_among_many_in_whatever_order_and_a_call_told_again_is_the_same_call() {
    let mut log = told([Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s".into()) }, person("do it all", false), Event::Started]);
    for number in 0..40 {
        log.apply(began(&format!("t{number}"), &format!("Run step {number}")));
    }
    let calls = log.items.len();
    // Told again, with more words: no second row.
    log.apply(began("t7", "Run step seven"));
    assert_eq!(log.items.len(), calls, "a call told again is the same row");
    for number in (0..40).rev() {
        log.apply(ended(&format!("t{number}")));
    }
    assert_eq!(log.items.len(), calls, "no result made a row of its own");
    assert!(states(&log).iter().all(|(_, state)| *state == ToolState::Done), "every call is ended: {:?}", states(&log));
    let seven = log.items.iter().find_map(|item| match item {
        Item::Tool(tool) if tool.id == "t7" => Some(tool.title.clone()),
        _ => None,
    });
    assert_eq!(seven.as_deref(), Some("Run step seven"));
}

#[test]
fn a_call_that_ended_in_an_earlier_turn_is_not_found_in_the_next_but_one_that_still_runs_is() {
    let mut log = told([Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s".into()) }, person("first", false), Event::Started]);
    log.apply(began("a", "Run a"));
    log.apply(began("b", "Run b"));
    log.apply(ended("a"));
    // A message is steered in while `b` runs: the turn that goes on begins after it, and `b` is still found, by the end that it gets.
    log.apply(person("and also", false));
    let rows = log.items.len();
    log.apply(ended("b"));
    assert_eq!(log.items.len(), rows, "`b` was found before the message and ended there");
    assert_eq!(states(&log), vec![("a".to_string(), ToolState::Done), ("b".to_string(), ToolState::Done)]);
    // `a` ended and is not at work: an end that is told of it again is a call of the turn that goes on, which is a row of its own.
    log.apply(ended("a"));
    assert_eq!(log.items.len(), rows + 1, "an end for a call that is not at work and not in this turn is a new row");
}

#[test]
fn a_call_that_was_cut_away_is_not_found_by_the_place_that_was_kept_for_it() {
    let mut log = told([Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s".into()) }, person("go", false), Event::Started]);
    log.apply(began("a", "Run a"));
    log.apply(began("b", "Run b"));
    let rows = log.items.len();
    log.apply(Event::Truncated { keep: rows - 1 });
    // `b` was the last row and is gone; another call takes its place, and `b` is told of again: it is no call that is there.
    log.apply(began("c", "Run c"));
    assert_eq!(log.items.len(), rows);
    log.apply(ended("b"));
    assert_eq!(log.items.len(), rows + 1, "the end of a call that is gone is a row of its own, and does not end `c` at the place that was kept");
    let c = log.items.iter().find_map(|item| match item {
        Item::Tool(tool) if tool.id == "c" => Some(tool.state),
        _ => None,
    });
    assert_eq!(c, Some(ToolState::Running));
}

#[test]
fn a_call_that_stands_twice_in_the_turn_is_found_at_the_earlier_row_when_the_later_one_is_cut_away() {
    let mut log = told([Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s".into()) }, person("first", false), Event::Started]);
    log.apply(began("x", "Run x"));
    log.apply(ended("x"));
    // A message that comes while the agent works is a turn's end for the calls before it ...
    log.apply(person("again", false));
    // ... and `x` told of again is not the call before it, which is over: a row of its own.
    log.apply(began("x", "Run x"));
    let first = log.items.iter().position(|item| matches!(item, Item::User { text, .. } if text == "first")).expect("the first message");
    assert_eq!(log.turn_start(), first + 3, "the turn begins after `again`; items {}", trace(&log.items));
    // The same words sent as a message that waits are the steered message, which goes to the end: the turn is the one that `first` began, with
    // both rows of `x` in it.
    log.apply(person("again", true));
    assert_eq!(log.turn_start(), first + 1, "items {}", trace(&log.items));
    let later = log.items.iter().rposition(|item| matches!(item, Item::Tool(tool) if tool.id == "x")).expect("the later row of x");
    assert_eq!(log.tool_at("x"), Some(later));
    // The later row is cut away: the earlier one is the last of `x` again.
    log.apply(Event::Truncated { keep: later });
    assert_eq!(log.tool_at("x"), Some(first + 1), "items {}", trace(&log.items));
    let rows = log.items.len();
    log.apply(ended("x"));
    assert_eq!(log.items.len(), rows, "the end of `x` is for the row that stands there");
}

#[test]
fn a_message_that_waits_does_not_end_the_turn_and_the_first_of_those_that_wait_is_the_one_a_turn_takes() {
    let mut log = told([Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s".into()) }, person("go", false), Event::Started]);
    log.apply(began("a", "Run a"));
    log.apply(person("second", true));
    log.apply(person("third", true));
    // The calls that come while two messages wait stand before them, in the turn.
    log.apply(began("b", "Run b"));
    log.apply(ended("a"));
    log.apply(ended("b"));
    let waiting = |log: &ChatLog| -> Vec<(String, bool)> {
        log.items
            .iter()
            .filter_map(|item| match item {
                Item::User { text, queued, .. } => Some((text.clone(), *queued)),
                _ => None,
            })
            .collect()
    };
    assert_eq!(waiting(&log), vec![("go".to_string(), false), ("second".to_string(), true), ("third".to_string(), true)]);
    assert!(matches!(log.items[log.items.len() - 3], Item::Tool(_)), "the calls are before the messages that wait");
    log.apply(Event::Done { how: How::Fine, words: "Worked".into(), secs: 1 });
    log.apply(Event::Started);
    assert_eq!(waiting(&log), vec![("go".to_string(), false), ("second".to_string(), false), ("third".to_string(), true)]);
    assert_eq!(log.turn_start(), turn_by_reading(&log.items));
    // A turn that begins with nothing waiting changes nothing.
    let before = waiting(&log);
    log.apply(Event::Done { how: How::Fine, words: "Worked".into(), secs: 1 });
    log.apply(Event::Started);
    log.apply(Event::Started);
    assert_eq!(waiting(&log).iter().filter(|(_, queued)| *queued).count(), 0, "the third began its turn, and the next start finds none that waits: {before:?}");
}

#[test]
fn a_permission_is_paired_with_the_latest_call_that_no_other_question_names() {
    let mut log = told([Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s".into()) }, person("go", false), Event::Started]);
    log.apply(began("t1", "Run cargo test"));
    log.apply(began("t2", "Run cargo build"));
    let call_of = |log: &ChatLog, id: u64| {
        log.items.iter().find_map(|item| match item {
            Item::Ask(ask) if ask.id == id => Some(ask.shape.call.clone()),
            _ => None,
        })
    };
    log.apply(permission(1, "Run cargo build", None));
    assert_eq!(call_of(&log, 1), Some(Some("t2".to_string())));
    // A second question for the same words does not take the call that the first has: there is no other call of those words.
    log.apply(permission(2, "Run cargo build", None));
    assert_eq!(call_of(&log, 2), Some(None));
    log.apply(permission(3, "Run cargo test", None));
    assert_eq!(call_of(&log, 3), Some(Some("t1".to_string())));
    // A question that names its call takes it from the one that would have been paired with it: the call is not taken twice.
    log.apply(began("t3", "Edit src/main.rs"));
    log.apply(permission(4, "something else", Some("t3")));
    log.apply(permission(5, "Edit src/main.rs", None));
    assert_eq!(call_of(&log, 5), Some(None), "t3 is the call of question 4");
    // Told again while it waits, the question keeps the call that it had and says the new one when it has one.
    log.apply(permission(1, "Run cargo build", None));
    assert_eq!(call_of(&log, 1), Some(Some("t2".to_string())));
    log.apply(permission(1, "Run cargo build", Some("t1")));
    assert_eq!(call_of(&log, 1), Some(Some("t1".to_string())));
    // t2 is no longer named by question 1: a new question for its words is paired with it.
    log.apply(permission(6, "Run cargo build", None));
    assert_eq!(call_of(&log, 6), Some(Some("t2".to_string())));
    // An answer for a question that was never asked is no row.
    let rows = log.items.len();
    log.apply(Event::Answered { id: 99, label: Some("Allow".into()), ok: true });
    assert_eq!(log.items.len(), rows);
}
