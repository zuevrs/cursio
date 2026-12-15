//! A find that reads a long Thread in turns (`Budget`, `Find::go_on_rows`) says, once its turns are over, what a find that reads it in one go says: the same matches in the same order, the same number of places
//! in each, and the item that was looked at stays the one, whatever came between the turns: rows that grew, were put in, taken out, swapped, cut off or answered, and words that were typed on or taken back.
//! While the turns are not over the bar knows of no match and says no count. What is counted is rows, matches and places, which no machine changes, and never a time.
use super::*;
use crate::chat::{Answer, Ask, AskKind, Rows, Shape, Tool, ToolState};
use crate::testkit::mutate::Rng;

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn call(id: &str, title: &str, state: ToolState, printed: &[&str]) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: title.into(),
        kind: "execute".into(),
        state,
        details: printed.iter().map(|text| Detail::Output(text.to_string())).collect(),
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn permission(id: u64, title: &str, call_id: &str) -> Item {
    Item::Ask(Box::new(Ask {
        id,
        what: AskKind::Permission,
        title: title.into(),
        details: vec![Detail::Added(format!("run {title}"))],
        offers: vec!["Allow".into(), "Reject".into()],
        shape: Shape { call: Some(call_id.into()), ..Default::default() },
        answer: None,
    }))
}

/// A conversation of `exchanges` turns, with words in two scripts: the message, a thought, two calls with what they printed, and the answer (which says some of the words more than once).
fn conversation(exchanges: usize) -> Vec<Item> {
    let mut items = Vec::with_capacity(exchanges * 5 + 4);
    for turn in 0..exchanges {
        items.push(user(&format!("Ход {turn}: слияние веток {turn} and the merge of its folds")));
        items.push(Item::Thought(format!("Reading module {turn}: the merge of Слияние.")));
        items.push(call(&format!("a{turn}"), &format!("cargo test --lib mod_{turn}"), ToolState::Done, &["running 4 tests", "test smoke ... ok"]));
        items.push(call(&format!("b{turn}"), &format!("Edit src/mod_{turn}.rs"), ToolState::Done, &["+pub fn render_row() {}"]));
        items.push(Item::Said(format!("### Module {turn}\n\nThe merge of frame {turn} runs once and the **fold** of the rows is kept; the merge is cheap.\n\n- слияние {turn}\n- needle {}", turn % 7)));
    }
    items.push(call("run", "cargo merge", ToolState::Running, &[]));
    items.push(permission(1, "cargo merge", "run"));
    items
}

/// The matches, the places in each and how many there are all together.
fn said(find: &Find) -> (Vec<usize>, Vec<Places>, usize) {
    (find.matches.clone(), find.counts.clone(), find.total)
}

/// What a find that is opened on `rows` and asked `words` says, with the thoughts left out as the one under test leaves them out: every item is read, in one go.
fn from_scratch(rows: &Rows, words: &str, thoughts_left_out: bool) -> (Vec<usize>, Vec<Places>, usize) {
    let mut find = Find::default();
    find.leave_out_thoughts(thoughts_left_out, rows);
    find.open(rows);
    find.ask(rows, words);
    said(&find)
}

/// The turns of a pass that was left, one after the other, over the rows as they are: how many it took.
fn finish(find: &mut Find, rows: &Rows) -> usize {
    let mut turns = 0;
    while find.is_pending() {
        find.go_on_rows(rows);
        turns += 1;
        assert!(turns < 1_000_000, "the pass does not end");
    }
    turns
}

fn asked(find: &mut Find, rows: &Rows, words: &str) {
    find.see_rows(rows);
    find.ask(rows, words);
}

#[test]
fn the_words_typed_one_letter_at_a_time_are_found_in_turns_as_in_one_go() {
    let rows = Rows::new(conversation(120));
    let typed = ["m", "me", "mer", "merge", "merge ", "merge of", "merge o", "merge", "mer", "сл", "слия", "слияние", "Слияние", "needle 3", "needle", "zebrafish", "z", "", "fold"];
    for budget in [Budget::Items(1), Budget::Items(5), Budget::Items(37), Budget::Items(1000), Budget::Whole] {
        let mut find = Find::default();
        find.set_budget(budget);
        find.see_rows(&rows);
        find.open(&rows);
        let mut turned = false;
        for words in typed {
            asked(&mut find, &rows, words);
            let turns = finish(&mut find, &rows);
            turned |= turns > 0;
            assert_eq!(said(&find), from_scratch(&rows, words, false), "{budget:?}, `{words}`");
        }
        assert_eq!(turned, matches!(budget, Budget::Items(1 | 5 | 37)), "{budget:?}: the passes that are longer than a turn take more turns, and no others do");
    }
}

#[test]
fn while_the_rows_are_being_read_the_bar_knows_of_no_match_and_says_no_count() {
    let rows = Rows::new(conversation(40));
    let mut find = Find::default();
    find.set_budget(Budget::Items(3));
    find.see_rows(&rows);
    find.open(&rows);
    asked(&mut find, &rows, "merge");
    assert!(find.is_pending());
    assert_eq!((find.item(), find.label(), find.nothing_found(), find.count(), find.places()), (None, String::new(), false, 0, 0));
    assert!(find.step(true), "a step that comes while the rows are read is kept for when they are");
    assert_eq!((find.item(), find.label()), (None, String::new()), "and it takes the walk nowhere yet");
    assert!(find.hit(4).is_none() && find.row_hit(4).is_none() && find.words_of(4).is_none(), "no row is lit");
    assert!(!find.go_on_rows(&rows), "a turn is not the end of it");
    finish(&mut find, &rows);
    assert!(!find.is_pending());
    assert_eq!(find.item(), Some(1), "the step that was kept is taken from the first row that says the words, which is the first place");
    assert_eq!(find.label(), format!("2 of {}", find.places()));
    assert_ne!(find.label(), "No matches");
}

#[test]
fn steps_that_come_while_the_rows_are_read_are_taken_when_they_are_read_and_none_is_taken_for_other_words() {
    let rows = Rows::new(conversation(60));
    let steps: [&[bool]; 6] = [&[true], &[true, true, true], &[false], &[true, false, false], &[true; 400], &[false; 123]];
    for steps in steps {
        let (mut whole, mut turns) = (Find::default(), Find::default());
        turns.set_budget(Budget::Items(9));
        for find in [&mut whole, &mut turns] {
            find.see_rows(&rows);
            find.open(&rows);
            asked(find, &rows, "merge");
        }
        assert!(turns.is_pending() && !whole.is_pending());
        for &forward in steps {
            whole.step(forward);
            assert!(turns.step(forward));
        }
        finish(&mut turns, &rows);
        assert_eq!(
            (turns.item(), turns.inner_place(), turns.label()),
            (whole.item(), whole.inner_place(), whole.label()),
            "{} steps",
            steps.len()
        );
    }
    // A step that was asked while some words were read is not taken by the words that are asked in their place: the walk begins at their first place.
    let mut find = Find::default();
    find.set_budget(Budget::Items(9));
    find.see_rows(&rows);
    find.open(&rows);
    asked(&mut find, &rows, "merg");
    assert!(find.is_pending() && find.step(true) && find.step(true));
    asked(&mut find, &rows, "merge");
    finish(&mut find, &rows);
    assert_eq!((find.item(), find.inner_place()), (Some(0), 0));
    // The bar is shut before the rows are read: no step is left to be taken when it opens again.
    asked(&mut find, &rows, "fold");
    assert!(find.is_pending() && find.step(true));
    find.close();
    find.open(&rows);
    finish(&mut find, &rows);
    assert_eq!((find.item(), find.inner_place()), (Some(0), 0), "the walk begins at the first place");
}

#[test]
fn the_row_that_was_looked_at_stays_the_one_through_the_turns_of_the_words_that_follow() {
    let rows = Rows::new(conversation(80));
    let (mut whole, mut turns) = (Find::default(), Find::default());
    turns.set_budget(Budget::Items(7));
    for find in [&mut whole, &mut turns] {
        find.see_rows(&rows);
        find.open(&rows);
        asked(find, &rows, "merge");
        finish(find, &rows);
        for _ in 0..23 {
            find.step(true);
        }
    }
    assert_eq!((whole.item(), whole.inner_place()), (turns.item(), turns.inner_place()));
    let looked_at = whole.item();
    assert!(looked_at.is_some_and(|at| at > 0));
    // The words go on, and the row that says them stays the one that is looked at, with the place in it, while it still says them.
    for words in ["merge o", "merge of", "merge of f", "merge of fr"] {
        for find in [&mut whole, &mut turns] {
            asked(find, &rows, words);
        }
        assert!(turns.is_pending() && turns.item().is_none(), "`{words}`");
        finish(&mut turns, &rows);
        assert_eq!((whole.item(), whole.inner_place(), said(&whole)), (turns.item(), turns.inner_place(), said(&turns)), "`{words}`");
    }
    assert_eq!(turns.item(), looked_at, "the row stands where it stood");
    // The words are taken back, and typed on again before the turns of the taking back are over: the row that was looked at is still the one that the bar goes back to, as it is not taken from it until a pass is over.
    asked(&mut turns, &rows, "zebrafish");
    assert!(turns.is_pending());
    asked(&mut turns, &rows, "merge of f");
    finish(&mut turns, &rows);
    asked(&mut whole, &rows, "merge of f");
    assert_eq!(said(&whole), said(&turns));
    assert_eq!(turns.item(), looked_at);
}

#[test]
fn words_that_are_typed_on_while_the_pass_is_left_narrow_from_the_last_matches_that_were_found() {
    let rows = Rows::new(conversation(200));
    let mut find = Find::default();
    find.see_rows(&rows);
    find.open(&rows);
    asked(&mut find, &rows, "m");
    assert!(!find.is_pending(), "a find of the whole in one go is over in one go");
    find.set_budget(Budget::Items(10));
    // Each letter comes before the turns of the one before it are over: they are let go of, and what the last pass that was over found is what the next narrows from.
    for words in ["me", "mer", "merg", "merge", "merge ", "merge o"] {
        asked(&mut find, &rows, words);
        assert!(find.is_pending(), "`{words}`");
        find.go_on_rows(&rows);
    }
    finish(&mut find, &rows);
    assert_eq!(said(&find), from_scratch(&rows, "merge o", false));
    // The pass that reads every row (the words are shorter than the last that was found) is let go of in the same way, and a change of the switches is read again from the first row.
    asked(&mut find, &rows, "mer");
    find.go_on_rows(&rows);
    find.see_rows(&rows);
    find.turn(Switch::Case, &rows);
    finish(&mut find, &rows);
    let mut twin = Find::default();
    twin.open(&rows);
    twin.turn(Switch::Case, &rows);
    twin.ask(&rows, "mer");
    assert_eq!(said(&find), said(&twin));
}

#[test]
fn what_the_find_says_of_rows_that_change_between_its_turns_is_what_a_pass_that_reads_everything_says() {
    let words = ["merge", "needle 3", "слияние", "fold", "no such file", "m"];
    let kinds = |rng: &mut Rng, at: usize| -> Item {
        let word = ["merge", "needle 3", "слияние", "plain words"][rng.below(4)];
        match rng.below(6) {
            0 => user(&format!("Turn {at}: say {word}")),
            1 => Item::Thought(format!("Thinking about {word} at {at}.")),
            2 => call(&format!("c{at}"), &format!("cargo test {word}"), ToolState::Done, &["running 4 tests", word]),
            3 => {
                let said = format!("error: {word}");
                call(&format!("c{at}"), &format!("Run {at}"), ToolState::Failed, &[said.as_str()])
            }
            4 => Item::Said(format!("### Answer {at}\n\nThe {word} is said here, and the {word} again.")),
            _ => Item::Note { text: format!("Note about {word}"), bad: false },
        }
    };
    for (seed, most) in [(3_u64, 1), (11, 4), (29, 9), (47, 30), (53, 2)] {
        let mut rng = Rng::new(seed);
        let mut rows = Rows::new(conversation(14));
        let (mut query, mut thoughts_left_out) = (words[0], false);
        let mut find = Find::default();
        find.set_budget(Budget::Items(most));
        find.see_rows(&rows);
        find.open(&rows);
        asked(&mut find, &rows, query);
        for step in 0..220 {
            let len = rows.len();
            let what = match rng.below(15) {
                0..=2 => {
                    let item = kinds(&mut rng, step);
                    rows.push(item);
                    "push"
                }
                3 | 4 => {
                    if let Some(Item::Said(text)) = rows.last_mut() {
                        text.push_str(" and the merge again");
                    } else if let Some(last) = rows.last_mut() {
                        *last = Item::Said("An answer that began.".into());
                    }
                    "last_mut"
                }
                5 => {
                    let at = rng.below(len);
                    let item = kinds(&mut rng, step);
                    rows[at] = item;
                    "index_mut"
                }
                6 => {
                    let at = rng.below(len);
                    if let Some(Item::Said(text) | Item::Thought(text)) = rows.get_mut(at) {
                        text.push_str(" fold");
                    }
                    "get_mut"
                }
                7 => {
                    let at = rng.below(len + 1);
                    let item = kinds(&mut rng, step);
                    rows.insert(at, item);
                    "insert"
                }
                8 if len > 6 => {
                    let at = rng.below(len);
                    let _ = rows.remove(at);
                    "remove"
                }
                9 if len > 6 => {
                    let (one, other) = (rng.below(len), rng.below(len));
                    rows.swap(one, other);
                    "swap"
                }
                10 if len > 12 && rng.below(3) == 0 => {
                    rows.truncate(len - 1 - rng.below(4));
                    "truncate"
                }
                11 => {
                    let at = rng.below(len);
                    for item in rows.iter_mut().skip(at).take(2) {
                        if let Item::Said(text) = item {
                            text.push_str(" and the needle 3");
                        }
                    }
                    "iter_mut"
                }
                12 => {
                    let asks: Vec<usize> = rows.iter().enumerate().filter(|(_, item)| matches!(item, Item::Ask(_))).map(|(at, _)| at).collect();
                    if let Some(&at) = asks.get(rng.below(asks.len().max(1)))
                        && let Some(Item::Ask(ask)) = rows.get_mut(at)
                    {
                        ask.answer = Some(Answer { ok: true, label: Some("Allow".into()) });
                    }
                    "answer"
                }
                13 => {
                    // A call that was hidden by its permission is shown again, and the other way: the permission goes to another call.
                    let calls: Vec<usize> = rows.iter().enumerate().filter(|(_, item)| matches!(item, Item::Tool(_))).map(|(at, _)| at).collect();
                    if let Some(&at) = calls.get(rng.below(calls.len().max(1)))
                        && let Some(Item::Tool(tool)) = rows.get_mut(at)
                    {
                        tool.id = "run".into();
                    }
                    "call_id"
                }
                _ => {
                    // The bar's own changes: other words, or the thoughts left out or let in.
                    if rng.below(3) > 0 {
                        query = words[rng.below(words.len())];
                        asked(&mut find, &rows, query);
                    } else {
                        thoughts_left_out = !thoughts_left_out;
                        find.see_rows(&rows);
                        find.leave_out_thoughts(thoughts_left_out, &rows);
                    }
                    "bar"
                }
            };
            // The window goes on with the pass when a frame is drawn, and when the conversation tells it of a change (`find_refresh`).
            find.see_rows(&rows);
            match rng.below(3) {
                0 => {
                    find.refresh_rows(&rows);
                }
                1 => {
                    find.go_on_rows(&rows);
                }
                _ => {}
            }
            if find.is_pending() {
                assert_eq!((find.item(), find.label(), find.count(), find.places()), (None, String::new(), 0, 0), "seed {seed}, step {step}, after `{what}`: nothing is known while the rows are read");
            }
            if step % 9 == 0 || step == 219 {
                // The rows are seen again before the turns that end it, as the window sees them each time it goes on.
                finish(&mut find, &rows);
                if !find.is_pending() {
                    find.refresh_rows(&rows);
                }
                finish(&mut find, &rows);
                assert_eq!(said(&find), from_scratch(&rows, query, thoughts_left_out), "seed {seed} (turns of {most}), step {step}, after `{what}` ({} rows, asking `{query}`)", rows.len());
            }
        }
    }
}
