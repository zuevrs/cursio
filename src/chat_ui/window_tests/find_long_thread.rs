//! The find of a Thread of some hundreds of rows reads them in turns, so that one letter typed in the bar does not hold the window up for a pass over all of them (`Find::go_on_rows`,
//! `ChatView::find_go_on`). What each test holds is a count, a place or a word, which no machine changes: the count that the bar settles on is the count that a find made in one go says, whatever the
//! agent said or changed while the turns went on, and the words in the field, the files that go along and the place that is read are where they were when the bar is shut. No time is asserted: the
//! turns are the moments of the test's own clock. The same tests run in the window of a Windows computer, where no scripted run does.

use super::follow_idle::{frames, moment};
use super::*;
use crate::chat::{Detail, How};
use crate::chat_ui::find::{Budget, matches};

/// The answer of turn `turn`: it says the merge once, a word of another script, and a line of its own that the words `needle N` look for.
fn answer(turn: usize) -> String {
    format!("Answer {turn}: the merge of frame {turn} is cheap, and the слияние of its folds too.\n\n- needle {}", turn % 7)
}

/// `turns` turns: a message, an answer and the end of the turn each, so three items for each turn.
pub(super) fn told(turns: usize) -> Vec<Event> {
    let mut said = Vec::with_capacity(turns * 3);
    for turn in 0..turns {
        said.push(Event::User { text: format!("Ход {turn}: слияние веток {turn} and the merge of its folds"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: answer(turn), fresh: true });
        said.push(Event::Done { how: How::Fine, words: String::new(), secs: 1 });
    }
    said
}

/// A call that begins at the top and does not say its end (it is at work), and then `turns` turns of a message and an answer each with no end of a turn, so that the call stays at work and the
/// end that it says later changes the row at the top, after the rows below it were read.
fn told_with_a_call_at_work(turns: usize) -> Vec<Event> {
    let mut said = vec![
        Event::User { text: "Begin with the merge".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "late".into(), title: "Run the merge".into(), kind: "execute".into(), parent: None, agent: None, args: None },
    ];
    for turn in 0..turns {
        said.push(Event::User { text: format!("Ход {turn}: слияние веток {turn} and the merge of its folds"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: answer(turn), fresh: true });
    }
    said
}

/// The items of the conversation as it stands.
pub(super) fn items_of(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<Item> {
    cx.update(|cx| terminal.read(cx).chat().expect("a conversation").items.to_vec())
}

/// What the bar says: how many rows say the words, how many places they say them in, its count and the row that is looked at.
pub(super) fn bar(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (usize, usize, String, Option<usize>) {
    cx.update(|cx| {
        let find = &view.read(cx).find;
        (find.count(), find.places(), find.label(), find.item())
    })
}

/// The turns of the find that the window goes on with between its frames, one for each moment that passes (a moment of one millisecond is the time between two turns), until every row
/// is read: how many moments it took.
pub(super) fn read_through(cx: &mut TestAppContext, view: &Entity<ChatView>) -> usize {
    let mut moments = 0;
    while cx.update(|cx| view.read(cx).find.is_pending()) {
        moment(cx, 1);
        moments += 1;
        assert!(moments < 2_000, "the turns of the find do not come to an end");
    }
    moments
}

/// The agent says `told`, and the Thread's observers are told after them as they are after a batch of what the program said (the pump of the terminal tells them once; `hears` alone tells nobody).
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, told: &[Event]) {
    terminal.update(cx, |terminal, cx| {
        terminal.hears(told, cx);
        cx.notify();
    });
    cx.run_until_parked();
}

/// What the log, the bar and the turns of the find stand at, in words, for a test that does not hold to say where it stands.
fn state(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>) -> String {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().map(|log| (log.told, log.items.len()));
        let view = view.read(cx);
        format!(
            "the log (told, rows) {log:?}; the bar was told {}, counts {}, places {}, says {:?}, looks at {:?}, left for the turns {}, turns going {}, line {:?}",
            view.find_told,
            view.find.count(),
            view.find.places(),
            view.find.label(),
            view.find.item(),
            view.find.is_pending(),
            view.find_task.is_some(),
            view.find_line(),
        )
    })
}

/// `words` are typed in the bar, as the input method does, and the bar is told as the field tells it.
pub(super) fn type_in_the_bar(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.find_type(words, window, cx);
            view.find_changed(cx);
        });
    })
    .unwrap();
}

/// What is in the field of the Thread and which files go along with it.
pub(super) fn field(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (String, Vec<String>) {
    cx.update(|cx| (view.read(cx).draft(cx), view.read(cx).attached()))
}

/// Where the Thread is read (the message at the top of the list, none at its end) and whether the list goes with its end.
pub(super) fn reading(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Option<usize>, bool) {
    cx.update(|cx| (view.read(cx).reading_place(cx), view.read(cx).list.read(cx).is_following_tail()))
}

#[gpui_kit::test]
fn the_find_of_a_long_thread_is_read_in_turns_and_says_what_a_find_in_one_go_says(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(240));
    frames(cx, handle, &view, 700.0);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.find.set_budget(Budget::Items(60));
            view.open_find(window, cx);
        });
    })
    .unwrap();
    type_in_the_bar(cx, handle, &view, "merge");
    let (pending, task, line) = cx.update(|cx| (view.read(cx).find.is_pending(), view.read(cx).find_task.is_some(), view.read(cx).find_line()));
    assert!(pending && task, "seven hundred rows are more than a turn reads: the rest is left for the turns that follow");
    assert_eq!(bar(cx, &view), (0, 0, String::new(), None), "nothing is known while the rows are read, and the bar says no count");
    assert_eq!(line.as_deref(), Some("find: reading \n"));
    assert!(read_through(cx, &view) > 1, "the turns came one after the other");
    assert!(cx.update(|cx| view.read(cx).find_task.is_none()), "the turns end with the pass");
    let items = items_of(cx, &terminal);
    let found = matches(&items, "merge");
    let (count, places, label, item) = bar(cx, &view);
    assert_eq!((count, item), (found.len(), found.first().copied()));
    assert_eq!(label, format!("1 of {places}"));
    assert_eq!(cx.update(|cx| view.read(cx).find_line()).as_deref(), Some(format!("find: done {label}\n").as_str()));
    // The words are typed on, and every letter is read in turns as the last one that was read to the end is narrowed.
    for (typed, words) in [(" of", "merge of"), (" fr", "merge of fr")] {
        type_in_the_bar(cx, handle, &view, typed);
        assert!(cx.update(|cx| view.read(cx).find.is_pending()), "`{words}`");
        read_through(cx, &view);
        assert_eq!(bar(cx, &view).0, matches(&items, words).len(), "`{words}`");
    }
    // Words that are taken back (the field is emptied) say nothing, and other words are found again from the first row.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.find_empty(window, cx))).unwrap();
    assert_eq!(bar(cx, &view), (0, 0, String::new(), None));
    assert!(cx.update(|cx| !view.read(cx).find.is_pending()), "words that are none are read at once");
    type_in_the_bar(cx, handle, &view, "слияние");
    read_through(cx, &view);
    let (count, places, _, _) = bar(cx, &view);
    assert_eq!(count, matches(&items, "слияние").len());
    assert_eq!(places, count, "each row that says it says it in one place");
    // An Enter that comes while the rows are being read is not lost: when they are read the walk is on the second place, where an Enter after the rows were read in one go takes it.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.find_empty(window, cx))).unwrap();
    type_in_the_bar(cx, handle, &view, "merge");
    assert!(cx.update(|cx| view.read(cx).find.is_pending()));
    cx.update_window(handle, |_, window, cx| window.press("enter", cx)).unwrap();
    assert_eq!(bar(cx, &view), (0, 0, String::new(), None), "the step is kept, and the bar still knows of no place");
    read_through(cx, &view);
    let found = matches(&items, "merge");
    let (count, places, label, item) = bar(cx, &view);
    assert_eq!((count, item), (found.len(), found.get(1).copied()), "the walk went on to the second row that says it");
    assert_eq!(label, format!("2 of {places}"));
}

/// The bar is open on words that some rows say, and the agent says one more answer that says them (the words of an answer of turn 2, said again): the bar counts it, as a find made over the rows as
/// they are now counts it. `budget` is how much of the rows a turn of the find reads.
fn news_is_counted(cx: &mut TestAppContext, budget: Budget) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(160));
    frames(cx, handle, &view, 700.0);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.find.set_budget(budget);
            view.open_find(window, cx);
        });
    })
    .unwrap();
    type_in_the_bar(cx, handle, &view, "needle 2");
    read_through(cx, &view);
    let before = matches(&items_of(cx, &terminal), "needle 2").len();
    assert_eq!(bar(cx, &view).0, before, "the rows are read: {}", state(cx, &terminal, &view));
    let more = [Event::Said { text: answer(2), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }];
    hear(cx, &terminal, &more);
    let found = matches(&items_of(cx, &terminal), "needle 2");
    assert_eq!(found.len(), before + 1, "the answer that is said again is a row of its own: {}", state(cx, &terminal, &view));
    read_through(cx, &view);
    let (count, places, label, item) = bar(cx, &view);
    assert_eq!(count, found.len(), "the bar counts the answer that came: {}", state(cx, &terminal, &view));
    assert_eq!((item, label), (found.first().copied(), format!("1 of {places}")));
}

#[gpui_kit::test]
fn what_the_agent_says_while_the_bar_is_open_is_counted_when_the_rows_are_read_in_one_go(cx: &mut TestAppContext) {
    news_is_counted(cx, Budget::Whole);
}

#[gpui_kit::test]
fn what_the_agent_says_while_the_bar_is_open_is_counted_when_the_rows_are_read_in_turns(cx: &mut TestAppContext) {
    news_is_counted(cx, Budget::Items(50));
}

#[gpui_kit::test]
fn letters_typed_one_after_the_other_while_the_rows_are_read_leave_the_count_of_the_whole_words(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(160));
    frames(cx, handle, &view, 700.0);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.find.set_budget(Budget::Items(40));
            view.open_find(window, cx);
        });
    })
    .unwrap();
    // Each letter comes before the rows are read for the one before it: the reading that was left is let go of, and the words are read from the first row.
    for letter in "needle 2".chars() {
        type_in_the_bar(cx, handle, &view, &letter.to_string());
        moment(cx, 1);
    }
    assert!(cx.update(|cx| view.read(cx).find.is_pending()), "the words are not read yet: {}", state(cx, &terminal, &view));
    read_through(cx, &view);
    let found = matches(&items_of(cx, &terminal), "needle 2");
    let (count, places, label, item) = bar(cx, &view);
    assert_eq!((count, item, label), (found.len(), found.first().copied(), format!("1 of {places}")), "{}", state(cx, &terminal, &view));
}

#[gpui_kit::test]
fn a_bar_that_is_shut_while_the_rows_are_read_leaves_none_of_the_reading_behind(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(160));
    frames(cx, handle, &view, 700.0);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.find.set_budget(Budget::Items(40));
            view.open_find(window, cx);
        });
    })
    .unwrap();
    type_in_the_bar(cx, handle, &view, "needle 2");
    assert!(cx.update(|cx| view.read(cx).find.is_pending()), "the rows are not read yet: {}", state(cx, &terminal, &view));
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    assert_eq!(cx.update(|cx| (view.read(cx).find.is_open(), view.read(cx).find.is_pending())), (false, false), "{}", state(cx, &terminal, &view));
    moment(cx, 5);
    assert!(cx.update(|cx| view.read(cx).find_task.is_none()), "the turns end with the bar: {}", state(cx, &terminal, &view));
    let (count, places, _, item) = bar(cx, &view);
    assert_eq!((count, places, item), (0, 0, None), "a bar that is shut counts nothing: {}", state(cx, &terminal, &view));
    let rows = items_of(cx, &terminal).len();
    assert!(cx.update(|cx| (0..rows).all(|ix| view.read(cx).find.hit(ix).is_none())), "no row is lit by a bar that is shut");
}

#[gpui_kit::test]
fn what_the_agent_says_and_changes_while_the_find_is_read_in_turns_is_counted_as_if_it_was_said_before(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, told_with_a_call_at_work(150));
    frames(cx, handle, &view, 700.0);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.find.set_budget(Budget::Items(30));
            view.open_find(window, cx);
        });
    })
    .unwrap();
    type_in_the_bar(cx, handle, &view, "needle 3");
    for _ in 0..3 {
        moment(cx, 1);
    }
    assert!(cx.update(|cx| view.read(cx).find.is_pending()), "a part of the rows is read, and not all: {}", state(cx, &terminal, &view));
    // The call at the top ends with what it printed after it was read, the same answer is said once more, and a message comes, while the rest of the rows is being read.
    let ended = Event::ToolEnded { id: "late".into(), title: "Run the merge".into(), ok: true, details: vec![Detail::Output("needle 3 was printed late".into())], stopped: false };
    let again = [
        ended,
        Event::User { text: "Say it once more".into(), queued: false, files: Vec::new() },
        Event::Said { text: answer(3), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 1 },
    ];
    let rows = items_of(cx, &terminal).len();
    hear(cx, &terminal, &again);
    read_through(cx, &view);
    let items = items_of(cx, &terminal);
    assert_eq!(items.len(), rows + 3, "the end of the call is said in the row at the top, and it has no row of its own: {}", state(cx, &terminal, &view));
    let found = matches(&items, "needle 3");
    assert!(found.contains(&1), "the call that ended late says the words: {found:?}, {}", state(cx, &terminal, &view));
    let repeated = items.iter().filter(|item| matches!(item, Item::Said(text) if *text == answer(3))).count();
    assert!(
        repeated >= 2 && found.iter().filter(|&&at| matches!(&items[at], Item::Said(text) if *text == answer(3))).count() == repeated,
        "every time the same answer is said it is a row of its own: {}",
        state(cx, &terminal, &view)
    );
    let (count, places, label, item) = bar(cx, &view);
    assert_eq!((count, item), (found.len(), found.first().copied()), "the bar counts what is said now: {}", state(cx, &terminal, &view));
    assert_eq!(label, format!("1 of {places}"));
    // The search is cleared: no row is lit, and the bar has no count.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.find_empty(window, cx))).unwrap();
    assert_eq!(bar(cx, &view), (0, 0, String::new(), None));
    assert_eq!(cx.update(|cx| (view.read(cx).find.is_pending(), view.read(cx).find_line())), (false, Some("find: done \n".to_string())));
    assert!(cx.update(|cx| (0..items.len()).all(|ix| view.read(cx).find.hit(ix).is_none())), "no row is lit by words that are none");
}

#[gpui_kit::test]
fn a_find_that_is_used_and_shut_in_a_long_thread_leaves_the_words_the_files_and_the_place_that_is_read(cx: &mut TestAppContext) {
    let words = "Привет, мир — 你好 🌍";
    let file = a_file("notes.md");
    let files = vec![file.to_string_lossy().into_owned()];
    let (_guard, handle, terminal, view) = chat_window(cx, true, told(160));
    frames(cx, handle, &view, 700.0);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.find.set_budget(Budget::Items(50));
            view.attach(&[file.clone()], cx);
            view.type_text(words, window, cx);
        });
    })
    .unwrap();
    assert_eq!(field(cx, &view), (words.to_string(), files.clone()), "what was written is in the field, with the file that goes along");
    assert_eq!(reading(cx, &view).0, None, "a Thread that is at its end has no place to keep");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_find(window, cx))).unwrap();
    type_in_the_bar(cx, handle, &view, "needle 2");
    read_through(cx, &view);
    let mut trace = vec![format!("the words are read: {}", state(cx, &terminal, &view))];
    // A walk to the third row that says it after the first takes the list there, away from the end.
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| window.press("enter", cx)).unwrap();
        moment(cx, 600);
    }
    frames(cx, handle, &view, 700.0);
    let (place, follows) = reading(cx, &view);
    trace.push(format!("the walk is over, the Thread is read at {place:?} and follows its end: {follows}: {}", state(cx, &terminal, &view)));
    assert!(place.is_some(), "the walk took the reader away from the end:\n{}", trace.join("\n"));
    let said_before = matches(&items_of(cx, &terminal), "needle 2").len();
    assert_eq!(bar(cx, &view).0, said_before, "the rows are read:\n{}", trace.join("\n"));
    // The agent says more, which the find counts as it is said, and the reader stays where he is.
    let more = [Event::Said { text: answer(2), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 1 }];
    hear(cx, &terminal, &more);
    read_through(cx, &view);
    moment(cx, 300);
    frames(cx, handle, &view, 700.0);
    trace.push(format!("the agent said more: {}", state(cx, &terminal, &view)));
    assert_eq!(bar(cx, &view).0, said_before + 1, "the answer that came is counted:\n{}", trace.join("\n"));
    assert_eq!(reading(cx, &view), (place, follows), "and the Thread is read where it was read:\n{}", trace.join("\n"));
    assert_eq!(field(cx, &view), (words.to_string(), files.clone()), "the words and the file are in the field while the bar is open:\n{}", trace.join("\n"));
    // The bar is shut, and nothing of what was kept is gone.
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    moment(cx, 300);
    frames(cx, handle, &view, 700.0);
    assert!(cx.update(|cx| !view.read(cx).find.is_open()));
    assert_eq!(reading(cx, &view), (place, follows), "shutting the bar leaves the Thread where it was read");
    assert_eq!(field(cx, &view), (words.to_string(), files), "and the words and the file are in the field");
}
