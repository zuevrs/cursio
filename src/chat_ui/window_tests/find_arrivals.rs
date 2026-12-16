//! The find of a Thread while the agent is still answering: what is said, typed, taken back and told again while the bar is open is counted as a plain search of the rows counts it. Each test
//! reads a count, a place, a row or a word, which no machine changes, and compares the bar with a search that is made over the rows as they stand (`plainly`) and not with what the bar said
//! before. No time is asserted: the turns of the find are the moments of the test's own clock. What the find makes of its items is pinned in `chat_ui::find`, and the reading of a long
//! Thread in turns in `find_long_thread.rs`.

use super::follow_idle::{frames, moment};
use super::*;
use crate::chat::{CiLine, GitCard, GitRow, How, Pull, PullState};
use crate::chat_ui::find::Budget;
use crate::gitops::turn::{Made, Turn};

/// `turns` turns of a message, an answer that says `needle N` once and the end of the turn.
fn told(turns: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for turn in 0..turns {
        said.push(Event::User { text: format!("Message {turn}: the merge of frame {turn}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {turn}: the merge is cheap.\n\n- needle {}", turn % 5), fresh: true });
        said.push(Event::Done { how: How::Fine, words: String::new(), secs: 1 });
    }
    said
}

/// The pieces of an answer as the agent tells them one after the other: they cut the words that are looked for, and say them in capitals, twice in a line and on lines of their own.
const PIECES: [&str; 12] = ["Needle", " by ne", "edle, and ", "NEEDLE", " and needle", "needle.\n\n", "- nee", "dle\n", "- the merge of folds\n", "- needle ", "of ", "the needle"];

/// The rows that a plain search of the items finds, each with the places that it has: an answer has a place for each time it says the words, the other rows one. Capitals count as small letters.
fn plainly(items: &[Item], words: &str) -> Vec<(usize, usize)> {
    let words = words.to_lowercase();
    items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| {
            let places = match item {
                Item::Said(text) => text.to_lowercase().matches(&words).count(),
                Item::User { text, .. } => usize::from(text.to_lowercase().contains(&words)),
                _ => 0,
            };
            (places > 0).then_some((at, places))
        })
        .collect()
}

/// The items of the conversation as it stands.
fn items_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<Item> {
    cx.update(|cx| terminal.read(cx).chat().expect("a conversation").items.to_vec())
}

/// What the bar says: how many rows say the words, how many places they say them in, its count and the row that is looked at.
fn bar(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (usize, usize, String, Option<usize>) {
    cx.update(|cx| {
        let find = &view.read(cx).find;
        (find.count(), find.places(), find.label(), find.item())
    })
}

/// The turns of the find that the window goes on with between its frames, until every row is read.
fn read_through(cx: &mut TestAppContext, view: &Entity<ChatView>) {
    let mut moments = 0;
    while cx.update(|cx| view.read(cx).find.is_pending()) {
        moment(cx, 1);
        moments += 1;
        assert!(moments < 2_000, "the turns of the find do not come to an end");
    }
}

/// The agent says `told`, and the Thread's observers are told after them as they are after a batch of what the program said.
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, told: &[Event]) {
    terminal.update(cx, |terminal, cx| {
        terminal.hears(told, cx);
        cx.notify();
    });
    cx.run_until_parked();
}

/// `words` are typed in the bar, as the input method does, and the bar is told as the field tells it.
fn type_in_the_bar(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.find_type(words, window, cx);
            view.find_changed(cx);
        });
    })
    .unwrap();
}

/// The bar is open with `budget` for the rows that a turn reads.
fn open_with(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, budget: Budget) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.find.set_budget(budget);
            view.open_find(window, cx);
        });
    })
    .unwrap();
}

/// Every row is read, and the bar says what a plain search of the rows says: the rows, the places, the words of its count, and a place that is one of those places. `why` says where the test stands.
fn is_as_plain_search(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, words: &str, why: &str) {
    read_through(cx, view);
    let items = items_of(cx, terminal);
    let plain = plainly(&items, words);
    let (rows, places): (usize, usize) = (plain.len(), plain.iter().map(|&(_, places)| places).sum());
    let (count, total, label, item) = bar(cx, view);
    let lit: Vec<usize> = cx.update(|cx| (0..items.len()).filter(|&ix| view.read(cx).find.hit(ix).is_some()).collect());
    assert_eq!((count, total), (rows, places), "{why}: what the bar counts of `{words}`; it lights the rows {lit:?}, a plain search finds {plain:?}");
    if rows == 0 {
        assert_eq!((label.as_str(), item), ("No matches", None), "{why}");
    } else {
        assert!(item.is_some_and(|at| plain.iter().any(|&(row, _)| row == at)), "{why}: it looks at a row that says it: {item:?} of {plain:?}");
        assert!(label.ends_with(&format!(" of {places}")), "{why}: the bar says {label:?} for {places} places");
    }
}

/// The places of the rows that say `words`, in the order that the walk takes them: (row, place of the row).
fn walk_of(plain: &[(usize, usize)]) -> Vec<(usize, usize)> {
    plain.iter().flat_map(|&(row, places)| (0..places).map(move |place| (row, place))).collect()
}

/// A turn of the walk by the key: `keys` is `enter` or `shift-enter`. Where it stands then: the row and the place of the row.
fn walk(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, keys: &str) -> (Option<usize>, usize) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).unwrap();
    read_through(cx, view);
    cx.update(|cx| (view.read(cx).find.item(), view.read(cx).find.inner_place()))
}

#[gpui_kit::test]
fn an_answer_that_grows_under_an_open_bar_is_counted_as_a_plain_search_counts_it_and_the_walk_takes_its_places_in_turn(cx: &mut TestAppContext) {
    // The rows are read in one go, in turns of seven rows, and in turns of one: what an arrival does to a pass that is not over is the same.
    for (turns, budget) in [(30, Budget::Whole), (30, Budget::Items(7)), (4, Budget::Items(1))] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, told(turns));
        frames(cx, handle, &view, 700.0);
        open_with(cx, handle, &view, budget);
        type_in_the_bar(cx, handle, &view, "needle");
        is_as_plain_search(cx, &terminal, &view, "needle", "the rows as they were");
        hear(cx, &terminal, &[Event::User { text: "Say it again".into(), queued: false, files: Vec::new() }, Event::Started]);
        is_as_plain_search(cx, &terminal, &view, "needle", "a message that came");
        for (n, piece) in PIECES.iter().enumerate() {
            hear(cx, &terminal, &[Event::Said { text: (*piece).into(), fresh: n == 0 }]);
            if n % 3 == 1 {
                moment(cx, 1);
            }
            is_as_plain_search(cx, &terminal, &view, "needle", &format!("after piece {n} ({turns} turns, {budget:?})"));
        }
        hear(cx, &terminal, &[Event::Done { how: How::Fine, words: String::new(), secs: 1 }]);
        is_as_plain_search(cx, &terminal, &view, "needle", "the end of the turn");
        // The walk goes through every place of every row that says the words, forward and back, and round at the ends.
        let walked = walk_of(&plainly(&items_of(cx, &terminal), "needle"));
        let at = cx.update(|cx| (view.read(cx).find.item(), view.read(cx).find.inner_place()));
        let start = walked.iter().position(|&(row, place)| (Some(row), place) == at).expect("the walk stands on a place that says the words");
        for step in 1..=walked.len() + 2 {
            let (row, place) = walked[(start + step) % walked.len()];
            assert_eq!(walk(cx, handle, &view, "enter"), (Some(row), place), "step {step} forward ({turns} turns, {budget:?})");
        }
        // The way back begins where the way on ended, which is `walked.len() + 2` places after `start`.
        let from = start + walked.len() + 2;
        for step in 1..=walked.len() + 2 {
            let (row, place) = walked[(from + walked.len() * 3 - step) % walked.len()];
            assert_eq!(walk(cx, handle, &view, "shift-enter"), (Some(row), place), "step {step} back ({turns} turns, {budget:?})");
        }
    }
}

#[gpui_kit::test]
fn words_typed_one_letter_at_a_time_while_an_answer_grows_are_found_as_a_plain_search_finds_them(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(24));
    frames(cx, handle, &view, 700.0);
    open_with(cx, handle, &view, Budget::Items(5));
    hear(cx, &terminal, &[Event::Started, Event::Said { text: "Needle".into(), fresh: true }]);
    let mut typed = String::new();
    for (n, letter) in "needle".chars().enumerate() {
        typed.push(letter);
        type_in_the_bar(cx, handle, &view, &letter.to_string());
        hear(cx, &terminal, &[Event::Said { text: PIECES[n + 1].into(), fresh: false }]);
        if n % 2 == 1 {
            moment(cx, 1);
        }
        is_as_plain_search(cx, &terminal, &view, &typed, &format!("`{typed}` typed with a piece of the answer after each letter"));
    }
}

#[gpui_kit::test]
fn words_that_are_taken_back_while_an_answer_grows_leave_nothing_lit_and_the_words_that_follow_are_found_from_the_first_row(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(24));
    frames(cx, handle, &view, 700.0);
    open_with(cx, handle, &view, Budget::Items(4));
    hear(cx, &terminal, &[Event::Started, Event::Said { text: "Needle".into(), fresh: true }]);
    type_in_the_bar(cx, handle, &view, "needle");
    is_as_plain_search(cx, &terminal, &view, "needle", "the words are asked");
    // An Enter that comes while the rows are read is owed to the words that are asked, and is taken back with them.
    type_in_the_bar(cx, handle, &view, " 3");
    assert!(cx.update(|cx| view.read(cx).find.is_pending()), "the rows are not read yet");
    cx.update_window(handle, |_, window, cx| window.press("enter", cx)).unwrap();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.find_empty(window, cx))).unwrap();
    for (n, piece) in PIECES.iter().enumerate().skip(1).take(4) {
        hear(cx, &terminal, &[Event::Said { text: (*piece).into(), fresh: false }]);
        moment(cx, 1);
        assert_eq!(bar(cx, &view), (0, 0, String::new(), None), "the words are taken back: piece {n} lights nothing");
        assert!(cx.update(|cx| view.read(cx).find_line()).is_some_and(|line| line == "find: done \n"), "and the bar has nothing left to read");
    }
    let rows = items_of(cx, &terminal).len();
    assert!(cx.update(|cx| (0..rows).all(|ix| view.read(cx).find.hit(ix).is_none())), "no row is lit by words that are none");
    type_in_the_bar(cx, handle, &view, "needle");
    is_as_plain_search(cx, &terminal, &view, "needle", "the words are asked again");
    assert_eq!(cx.update(|cx| view.read(cx).find.inner_place()), 0, "from the first place: the Enter that was owed to the words that were taken back is not kept");
    let first = plainly(&items_of(cx, &terminal), "needle").first().map(|&(row, _)| row);
    assert_eq!(bar(cx, &view).3, first, "and the row that is looked at is the first that says them");
}

/// A session that is told again from its beginning (the agent was switched, or the session is asked for once more): the replies of the other session are what the rows are.
fn told_again(turns: usize, session: &str) -> Vec<Event> {
    let mut said = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some(session.into()) }];
    said.extend(told(turns));
    said
}

#[gpui_kit::test]
fn a_thread_that_is_told_again_while_its_rows_are_read_is_read_from_its_first_row_and_says_what_a_plain_search_says(cx: &mut TestAppContext) {
    for (before, after) in [(120, 7), (120, 120), (6, 90)] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, told(before));
        frames(cx, handle, &view, 700.0);
        open_with(cx, handle, &view, Budget::Items(30));
        type_in_the_bar(cx, handle, &view, "needle 3");
        for _ in 0..2 {
            moment(cx, 1);
        }
        // The session is told again from its beginning while the rows are read (the rows are other rows now, fewer or more).
        hear(cx, &terminal, &told_again(after, "s2"));
        is_as_plain_search(cx, &terminal, &view, "needle 3", &format!("{before} turns told again as {after}"));
        let items = items_of(cx, &terminal);
        assert!(cx.update(|cx| (0..items.len() + 400).filter(|&ix| view.read(cx).find.hit(ix).is_some()).all(|ix| ix < items.len())), "no row that is not there is lit");
        assert_eq!(cx.update(|cx| view.read(cx).find_line()), Some(format!("find: done {}\n", bar(cx, &view).2)), "the bar says it has read them");
        // The walk is over the rows that are there.
        let walked = walk_of(&plainly(&items, "needle 3"));
        let (row, place) = walked[0];
        assert_eq!((bar(cx, &view).3, cx.update(|cx| view.read(cx).find.inner_place())), (Some(row), place), "it begins at the first place");
        for step in 1..=walked.len() {
            let (row, place) = walked[step % walked.len()];
            assert_eq!(walk(cx, handle, &view, "enter"), (Some(row), place), "step {step}");
        }
    }
}

#[gpui_kit::test]
fn a_bar_that_is_shut_and_opened_again_counts_what_was_said_while_it_was_shut_and_the_keyboard_goes_where_it_was_taken_from(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(10));
    frames(cx, handle, &view, 700.0);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.open_find(window, cx));
        assert!(view.read(cx).find_has_keyboard(window, cx), "the keyboard is in the field of the bar that opened");
    })
    .unwrap();
    type_in_the_bar(cx, handle, &view, "needle 3");
    is_as_plain_search(cx, &terminal, &view, "needle 3", "the bar is open");
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        assert!(!view.read(cx).find.is_open(), "Escape shut the bar");
        assert!(view.read(cx).focus.contains_focused(window, cx), "and the keyboard is back in the field of the message: {}", view.read(cx).find_report(window, cx));
    })
    .unwrap();
    // The agent says the words twice more while the bar is shut: a bar that is shut counts nothing, and lights no row.
    hear(cx, &terminal, &[Event::Started, Event::Said { text: "Needle 3 and needle 3.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }]);
    let (count, places, _, item) = bar(cx, &view);
    assert_eq!((count, places, item), (0, 0, None), "a bar that is shut has no count");
    let rows = items_of(cx, &terminal).len();
    assert!(cx.update(|cx| (0..rows).all(|ix| view.read(cx).find.hit(ix).is_none())), "and no row is lit");
    // Command-F: the bar opens on the words that were looked for, as the rows are now, with the keyboard in it and the words selected, so that what is typed replaces them.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.find_by_key(window, cx));
        assert!(view.read(cx).find_has_keyboard(window, cx), "the keyboard is in the field again: {}", view.read(cx).find_report(window, cx));
    })
    .unwrap();
    is_as_plain_search(cx, &terminal, &view, "needle 3", "the bar is open again");
    assert_eq!(bar(cx, &view).1, 4, "the two answers of the Thread that said `needle 3` and the one that came with two places");
    // A press of Enter walks on from the first place, as it does in a bar that was never shut.
    let walked = walk_of(&plainly(&items_of(cx, &terminal), "needle 3"));
    assert_eq!(walk(cx, handle, &view, "enter"), (Some(walked[1].0), walked[1].1));
    // What is typed now takes the place of the words, which were selected, and the rows are looked in for the new words.
    type_in_the_bar(cx, handle, &view, "merge");
    assert_eq!(cx.update(|cx| view.read(cx).find_field.read(cx).text().to_string()), "merge", "the typed words took the place of the selected ones");
    is_as_plain_search(cx, &terminal, &view, "merge", "other words in a bar that was opened again");
    // Escape again, and the keyboard is back in the field of the message once more.
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        assert!(!view.read(cx).find.is_open() && view.read(cx).focus.contains_focused(window, cx), "{}", view.read(cx).find_report(window, cx));
    })
    .unwrap();
}

/// What a turn did in git, as the window puts it under the end of the turn: one commit, and no pull request yet.
fn card_of_git() -> GitRow {
    let made = Made { oid: "3".repeat(40), short: "3f9a2c1".into(), subject: "Repair the tokenizer".into(), files: 2, added: 4, removed: 1 };
    GitRow::Turn(GitCard {
        root: "/work/app".into(),
        branch: Some("alpha".into()),
        turn: Turn { branch: Some("alpha".into()), commits: vec![made], more: 0, files: 2, added: 4, removed: 1 },
        pull: None,
        pushing: false,
        rejected: None,
    })
}

#[gpui_kit::test]
fn a_card_of_git_that_the_window_changes_where_it_stands_is_counted_as_it_says_things_by_a_bar_that_is_open(cx: &mut TestAppContext) {
    let events = vec![Event::User { text: "ship it".into(), queued: false, files: Vec::new() }, Event::Started, Event::Done { how: How::Fine, words: String::new(), secs: 1 }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, events);
    frames(cx, handle, &view, 700.0);
    assert!(terminal.update(cx, |terminal, cx| terminal.chat_put_under_turn(1, card_of_git(), cx)));
    cx.run_until_parked();
    open_with(cx, handle, &view, Budget::Items(1));
    type_in_the_bar(cx, handle, &view, "fix the parser span");
    read_through(cx, &view);
    assert_eq!(bar(cx, &view), (0, 0, "No matches".to_string(), None), "the card has no pull request yet");
    terminal.update(cx, |terminal, cx| {
        terminal.chat_git_edit(
            |card, _| {
                card.pull = Some(Pull { number: 37, title: "Fix the parser span".into(), state: PullState::Open, url: "https://example.test/pull/37".into() });
                true
            },
            cx,
        )
    });
    cx.run_until_parked();
    read_through(cx, &view);
    assert_eq!(bar(cx, &view), (1, 1, "1 of 1".to_string(), Some(2)), "the pull request that came to the card is found in it");
    // A line of how the checks ended: it comes, the setting hides it, and the setting shows it again.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.find_empty(window, cx))).unwrap();
    type_in_the_bar(cx, handle, &view, "9ab8c7d");
    read_through(cx, &view);
    assert_eq!(bar(cx, &view).0, 0, "no line says the commit yet");
    let checks = CiLine { root: "/work/app".into(), number: 37, sha: "9ab8c7d".into(), total: 14, failed: 2, at: 0, hidden: false };
    terminal.update(cx, |terminal, cx| terminal.chat_put_ci(checks, cx));
    cx.run_until_parked();
    read_through(cx, &view);
    assert_eq!(bar(cx, &view).0, 1, "the line says the commit that the checks ran at");
    terminal.update(cx, |terminal, cx| terminal.chat_hide_ci(true, cx));
    cx.run_until_parked();
    read_through(cx, &view);
    assert_eq!(bar(cx, &view), (0, 0, "No matches".to_string(), None), "a line that the setting hides says nothing");
    terminal.update(cx, |terminal, cx| terminal.chat_hide_ci(false, cx));
    cx.run_until_parked();
    read_through(cx, &view);
    assert_eq!(bar(cx, &view).0, 1, "and it says the commit again where the setting shows it");
}

#[gpui_kit::test]
fn a_bar_that_reads_a_long_thread_in_turns_is_not_sent_back_by_the_looks_of_the_window_at_the_cards_of_git(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(150));
    frames(cx, handle, &view, 700.0);
    let footer = items_of(cx, &terminal).len() - 1;
    assert!(terminal.update(cx, |terminal, cx| terminal.chat_put_under_turn(footer, card_of_git(), cx)));
    cx.run_until_parked();
    open_with(cx, handle, &view, Budget::Items(10));
    type_in_the_bar(cx, handle, &view, "needle 3");
    let mut moments = 0;
    while cx.update(|cx| view.read(cx).find.is_pending()) {
        // The window asks the cards for news, and the line of checks whether the setting hides it, at each frame while a turn goes on under a pull request whose checks are done.
        terminal.update(cx, |terminal, cx| {
            terminal.chat_git_edit(|_, _| false, cx);
            terminal.chat_hide_ci(false, cx);
        });
        moment(cx, 1);
        moments += 1;
        assert!(moments < 100, "{moments} turns of ten rows have not read the rows of 150 turns: the looks at the cards sent the reading back");
    }
    is_as_plain_search(cx, &terminal, &view, "needle 3", "the rows were read while the window looked at the cards");
}
