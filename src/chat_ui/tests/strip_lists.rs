//! The two lists that the log keeps for the strip at the side of a Thread (`ChatLog::listed`: the numbers of the person's messages and of the
//! agent's answers, made again only from the first item that can have changed) are what a whole read of the items makes of them, whatever
//! way the items changed since the strip last asked. That is the one property that lets a frame at rest read nothing and a token read one
//! answer, so it is held on Threads built by chance: every kind of change to the items, in batches of one to four between two questions (a
//! frame hears many events), and now and then no question at all for a few batches. The oracle is the whole read as it was written before
//! the log kept the lists, copied as it stood; `marks_of` and `answers_of` are held to it as well.

use super::*;
use crate::chat::{AskKind, ChatLog, Event, How, Shape};
use crate::chat_ui::history_rail::{answers_of, lists_from, marks_of, reset_scans, scans};
use crate::testkit::mutate::Rng;
use std::rc::Rc;

/// The whole read of the person's messages, as it was before the log kept the lists.
fn whole_marks(items: &[Item]) -> Vec<usize> {
    let folds = chat::folds(items);
    items
        .iter()
        .enumerate()
        .filter(|(ix, item)| {
            folds.get(*ix).copied() != Some(chat::Fold::Again)
                && matches!(item, Item::User { text, queued: false, files } if !text.trim().is_empty() || !files.is_empty())
        })
        .map(|(ix, _)| ix)
        .collect()
}

/// The whole read of the agent's answers, as it was before the log kept the lists.
fn whole_answers(items: &[Item]) -> Vec<usize> {
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item, Item::Said(text) if !text.trim().is_empty() && !crate::chat_ui::history_rail::answer_words(text).is_empty()))
        .map(|(ix, _)| ix)
        .collect()
}

/// What happens to a log: told by the program, put there by the window, or a way back that the window spent.
enum Op {
    Tell(Event),
    Put(Item),
    Spent(usize),
}

fn apply(log: &mut ChatLog, op: Op) {
    match op {
        Op::Tell(event) => log.apply(event),
        Op::Put(item) => log.put(item),
        Op::Spent(at) => log.spent(at),
    }
}

const PROMPTS: &[&str] = &["fix the build", "add a test", "  ", "", "why does it fail?", "run the suite", "ok"];

/// Answers with words, without any (nothing, blanks, an empty fence, a lone list mark) and with only code.
const ANSWERS: &[&str] = &[
    "The build passes now.",
    "   ",
    "",
    "```\n```",
    "```rust\nfn main() {}\n```",
    "## Plan\n\nRead the module first.",
    "-",
    "> a line of the log",
    "1. one\n2. two",
    "\n\n",
];

/// What an answer grows by, a token at a time: words, a break, the half of a fence, a blank.
const TOKENS: &[&str] = &[" more words", "\n\n", "```\n", " ", "-", "text", "\n"];

fn prompt(rng: &mut Rng, log: &ChatLog) -> String {
    // The same words as the last message of the person, now and then: the try after one that failed is one that the strip does not count.
    let last = log.items.iter().rev().find_map(|item| match item {
        Item::User { text, queued: false, .. } => Some(text.clone()),
        _ => None,
    });
    match last {
        Some(last) if rng.below(3) == 0 => last,
        _ => PROMPTS[rng.below(PROMPTS.len())].to_string(),
    }
}

fn files(rng: &mut Rng) -> Vec<String> {
    if rng.below(5) == 0 { vec!["shot.png".to_string()] } else { Vec::new() }
}

/// One change of a log, picked by chance from every way that the items of a log can change, with numbers that are in range most of the time
/// (so that the change is made and not refused).
fn op(rng: &mut Rng, log: &ChatLog) -> Op {
    let len = log.items.len();
    let queued = log.items.iter().filter(|item| matches!(item, Item::User { queued: true, .. })).count();
    let id = format!("t{}", rng.below(4));
    let event = match rng.below(100) {
        0..=11 => Event::User { text: prompt(rng, log), queued: false, files: files(rng) },
        12..=16 => Event::User { text: prompt(rng, log), queued: true, files: files(rng) },
        17..=27 => Event::Said { text: ANSWERS[rng.below(ANSWERS.len())].to_string(), fresh: true },
        28..=29 => Event::Said { text: "an answer that is long enough to be cut where it is read. ".repeat(40), fresh: true },
        30..=44 => Event::Said { text: TOKENS[rng.below(TOKENS.len())].to_string(), fresh: false },
        45..=47 => Event::Thought { text: "thinking".to_string() },
        48..=52 => Event::ToolBegan { id, title: "Read src/a.rs".to_string(), kind: "read".to_string(), parent: None, agent: None, args: None },
        53..=57 => Event::ToolEnded { id, title: "Read src/a.rs".to_string(), ok: rng.below(2) == 0, details: Vec::new(), stopped: false },
        58..=59 => Event::Plan { steps: Vec::new() },
        60..=62 => Event::Ask {
            id: rng.below(3) as u64,
            what: AskKind::Question,
            title: "Which?".to_string(),
            details: Vec::new(),
            offers: vec!["A".to_string()],
            shape: Shape::default(),
        },
        63..=64 => Event::Answered { id: rng.below(3) as u64, label: None, ok: true },
        65..=69 => Event::Started,
        70..=71 => Event::Working { doing: None, secs: 1 },
        72..=79 => Event::Done { how: [How::Fine, How::Failed, How::Stopped][rng.below(3)], words: "ended".to_string(), secs: 1 },
        80..=81 => Event::Note { text: "a note".to_string(), bad: rng.below(2) == 0 },
        82 => Event::Checkpoint { turn: 1, scope: "s".to_string(), root: "/w".to_string(), files: 2 },
        83..=85 => Event::Hello { who: "Claude".to_string(), cwd: "/w".to_string(), ready: rng.below(3) != 0, session: None },
        86 => Event::Over,
        87 => Event::Beat,
        88 => Event::Reset,
        89..=90 => Event::Unqueued { at: rng.below(queued + 1) },
        91..=92 => Event::Truncated { keep: rng.below(len + 2) },
        93 => Event::QueueMoved { from: rng.below(queued + 1), to: rng.below(queued + 1) },
        94 => return Op::Put(Item::Note { text: "what the window said".to_string(), bad: false }),
        95 => return Op::Put(Item::Undone { turn: 1, scope: String::new(), again: false, words: "Undid it".to_string(), root: String::new(), around: None }),
        96 => return Op::Spent(rng.below(len + 1)),
        97 => return Op::Spent(ChatLog::UNQUEUE_TAG + rng.below(queued + 1)),
        98 => return Op::Spent(ChatLog::QUEUE_SWAP_TAG + ((rng.below(queued + 1) << 12) | rng.below(queued + 1))),
        _ => return Op::Spent(ChatLog::TRUNCATE_TAG + rng.below(len + 2)),
    };
    Op::Tell(event)
}

/// What the strip would read for a question if it read the whole Thread: every answer that has any words at all in its text.
fn answers_to_read(log: &ChatLog) -> usize {
    log.items.iter().filter(|item| matches!(item, Item::Said(text) if !text.trim().is_empty())).count()
}

#[test]
fn the_lists_that_the_log_keeps_are_what_a_whole_read_makes_after_any_way_the_items_change() {
    let (mut asked, mut whole_cost, mut kept_cost, mut people, mut agents, mut moved) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    for seed in 1..=200u64 {
        let mut rng = Rng::new(seed);
        let mut log = ChatLog::default();
        let mut last: Option<Rc<Vec<usize>>> = None;
        for step in 0..150 {
            for _ in 0..=rng.below(4) {
                let change = op(&mut rng, &log);
                apply(&mut log, change);
            }
            // A frame asks; a few batches go by with none, and the next question has to find what all of them changed.
            if rng.below(4) == 0 {
                continue;
            }
            reset_scans();
            let (marks, says) = log.listed(lists_from);
            kept_cost += scans().answers;
            whole_cost += answers_to_read(&log);
            asked += 1;
            let at = format!("seed {seed}, step {step}, {} items", log.items.len());
            assert_eq!(*marks, whole_marks(&log.items), "the messages of the person ({at})");
            assert_eq!(*says, whole_answers(&log.items), "the answers of the agent ({at})");
            assert_eq!(marks_of(&log.items), whole_marks(&log.items), "marks_of keeps the rule it had ({at})");
            assert_eq!(answers_of(&log.items), whole_answers(&log.items), "answers_of keeps the rule it had ({at})");
            people += marks.len();
            agents += says.len();
            // A question with nothing told since is answered with the very lists, and reads nothing.
            reset_scans();
            let again = log.listed(lists_from);
            assert!(Rc::ptr_eq(&again.0, &marks) && Rc::ptr_eq(&again.1, &says), "nothing was told: the same lists ({at})");
            assert_eq!((scans().lists, scans().answers), (0, 0), "nothing was told: nothing is read ({at})");
            if last.as_ref().is_some_and(|was| **was != *marks) {
                moved += 1;
            }
            last = Some(marks);
        }
    }
    assert!(asked > 20_000, "the Threads were asked about often: {asked}");
    assert!(people > 20_000 && agents > 20_000, "the lists had something in them: {people} messages and {agents} answers over {asked} questions");
    assert!(moved > 1_000, "the list of messages changed often enough to be a test: {moved}");
    assert!(kept_cost * 3 < whole_cost, "the lists are made from where it changed and not from the first item: {kept_cost} answers read, {whole_cost} for the whole");
}

#[test]
fn a_change_that_adds_nothing_to_either_list_leaves_them_the_very_lists_they_were() {
    // The strip asks for a frame when its lists are not what they were: a log that told something else (the agent's usage, its title, a
    // setting, that it works) must not hand it new lists, or every token of a turn would wake it.
    for seed in 1..=100u64 {
        let mut rng = Rng::new(seed);
        let mut log = ChatLog::default();
        for _ in 0..80 {
            let change = op(&mut rng, &log);
            apply(&mut log, change);
        }
        let (marks, says) = log.listed(lists_from);
        let quiet = [
            Event::Usage { used: 1, size: 2, cost: None },
            Event::Titled { title: Some("a title".to_string()) },
            Event::Settings { items: Vec::new() },
            Event::Working { doing: Some("reading".to_string()), secs: 3 },
            Event::Forkable { can: true },
        ];
        for event in quiet {
            log.apply(event);
            reset_scans();
            let (now_marks, now_says) = log.listed(lists_from);
            assert!(Rc::ptr_eq(&marks, &now_marks) && Rc::ptr_eq(&says, &now_says), "seed {seed}: the lists were made again for something that is none of theirs");
            assert_eq!(scans().answers, 0, "seed {seed}: no answer is read for it");
        }
    }
}
