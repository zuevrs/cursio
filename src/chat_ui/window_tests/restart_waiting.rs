//! A Thread that is started again from an earlier message keeps the messages that waited in its queue (sent while the agent was busy, or held back after a turn that failed).
//!
//! The list is cut in the window before the restart is asked, and the cut takes the rows of the queue with it, so the window that replaces the pane cannot read them in the list any
//! more: the Thread reads them before the cut and tells them with the restart (`ChatEvent::RestartFrom`). What is tested here is that telling, and how the Thread that takes the pane's
//! place puts them back in its field (`take_back_waiting`). The whole window, with the panes and the agents that are started, is `workspace/restart_waiting_tests.rs`.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// What one `RestartFrom` told: the rows that are kept, what is said again, and what waited.
type Told = (usize, Option<(String, Vec<String>)>, Vec<(String, Vec<String>)>);

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// A message that waits for its turn, with its files.
fn waits(text: &str, files: &[&str]) -> Event {
    Event::User { text: text.into(), queued: true, files: files.iter().map(|file| file.to_string()).collect() }
}

/// What the two messages that wait are, as a restart tells them.
fn the_two() -> Vec<(String, Vec<String>)> {
    vec![("run them again".to_string(), Vec::new()), ("and read the notes".to_string(), vec!["/w/notes.md".to_string()])]
}

/// Two turns, the second of which ended in a failure, and two messages sent behind it that the agent holds back: the second has a file.
fn failed_second() -> Vec<Event> {
    vec![
        user("first"),
        Event::Said { text: "one".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        user("second"),
        Event::Started,
        Event::Done { how: How::Failed, words: "rate_limit_error: 5-hour limit reached".into(), secs: 1 },
        waits("run them again", &[]),
        waits("and read the notes", &["/w/notes.md"]),
    ]
}

/// What each `RestartFrom` of the Thread told, from now on.
fn restarts_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<Told>>> {
    let told: Rc<RefCell<Vec<Told>>> = Default::default();
    let kept = told.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::RestartFrom { keep, say, waiting } = event {
                kept.borrow_mut().push((*keep, say.clone(), waiting.clone()));
            }
        })
        .detach();
    });
    told
}

/// The row of the message of the person that says `words`.
fn row_of(terminal: &Entity<Terminal>, words: &str, cx: &App) -> usize {
    terminal
        .read(cx)
        .chat()
        .and_then(|log| log.items.iter().position(|item| matches!(item, Item::User { text, queued: false, .. } if text == words)))
        .expect("the message is a row")
}

/// How many messages wait in the list of the Thread.
fn waiting_rows(terminal: &Entity<Terminal>, cx: &App) -> usize {
    terminal.read(cx).chat().map_or(0, |log| log.items.iter().filter(|item| matches!(item, Item::User { queued: true, .. })).count())
}

#[gpui_kit::test]
fn the_arrow_tells_what_waited_in_the_order_it_was_sent_and_the_cut_takes_the_rows(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, failed_second());
    let restarts = restarts_of(cx, &view);
    let second = cx.update(|cx| row_of(&terminal, "second", cx));
    assert_eq!(cx.update(|cx| waiting_rows(&terminal, cx)), 2, "two messages wait behind the turn that failed");
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        view.update(cx, |view, cx| view.revert_to_here(second, false, window, cx));
    })
    .unwrap();
    let expected: Vec<Told> = vec![(second, None, the_two())];
    assert_eq!(*restarts.borrow(), expected, "the restart tells the messages that waited, in the order they were sent, with their files");
    // This is why it tells them: the cut took their rows, and a window that read the list after it would find none.
    assert_eq!(cx.update(|cx| waiting_rows(&terminal, cx)), 0, "the list is cut before the restart is asked");
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "second", "the arrow put the message in the field, which is not what waited");
}

#[gpui_kit::test]
fn an_edit_tells_what_waited_as_well_and_leaves_the_field_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, failed_second());
    let restarts = restarts_of(cx, &view);
    let second = cx.update(|cx| row_of(&terminal, "second", cx));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("half a thought", window, cx)));
        view.update(cx, |view, cx| view.edit_send(second, "second, again".into(), vec!["/w/a.rs".into()], window, cx));
    })
    .unwrap();
    let expected: Vec<Told> = vec![(second, Some(("second, again".to_string(), vec!["/w/a.rs".to_string()])), the_two())];
    assert_eq!(*restarts.borrow(), expected, "the edit's words are said again, and what waited is told beside them");
    assert_eq!(cx.update(|cx| waiting_rows(&terminal, cx)), 0);
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "half a thought", "what was written in the field is not touched by the edit");
}

#[gpui_kit::test]
fn an_arrow_while_the_agent_is_at_work_tells_nothing_waited_and_cuts_nothing(cx: &mut TestAppContext) {
    // The agent is at work on the first message, and two more wait behind it: the window answers that the agent is at work, and the queue stays where it is.
    let said = vec![user("first"), Event::Started, Event::Said { text: "working".into(), fresh: true }, waits("run them again", &[]), waits("and read the notes", &["/w/notes.md"])];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let restarts = restarts_of(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        view.update(cx, |view, cx| view.revert_to_here(0, false, window, cx));
    })
    .unwrap();
    let expected: Vec<Told> = vec![(0, None, Vec::new())];
    assert_eq!(*restarts.borrow(), expected, "nothing was cut, so nothing is told as taken");
    assert_eq!(cx.update(|cx| waiting_rows(&terminal, cx)), 2, "the messages still wait in the list");
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "", "and the field is as it was");
}

#[gpui_kit::test]
fn what_comes_back_keeps_its_words_its_order_and_its_files_and_the_caret_stays_after_what_was_written(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::dir("restart-waiting-back");
    let (own, shared, late) = (dir.join("own.md"), dir.join("shared.md"), dir.join("sp\u{e4}\u{165}-\u{65e5}\u{672c}.md"));
    for path in [&own, &shared, &late] {
        std::fs::write(path, "x").unwrap();
    }
    let text = |path: &std::path::Path| path.to_string_lossy().into_owned();
    // The field holds half a thought and a file, and one of the files of the messages that come back is that file.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("half a thought", window, cx));
            view.attach(&[own.clone(), shared.clone()], cx);
        });
    })
    .unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).attached()), [text(&own), text(&shared)]);
    // The first message has an indent on its first line, and some Unicode (a letter with its mark apart, a picture, a script of its own); the second is only spaces and is no message; the third is two
    // messages that were combined into one (`QueueJoin`: their words with an empty line between them) and has the files of both, and the one of them that the field has is not attached again.
    let waiting = vec![
        ("  fn na\u{ef}ve() {}\n  // \u{e7}a va \u{1f642} \u{2014} \u{65e5}\u{672c}\u{8a9e} e\u{301}".to_string(), vec![text(&shared)]),
        ("   ".to_string(), Vec::new()),
        ("then the second\n\nand the third".to_string(), vec![text(&late), text(&shared)]),
    ];
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_back_waiting(&waiting, window, cx))).unwrap();
    let expected = "  fn na\u{ef}ve() {}\n  // \u{e7}a va \u{1f642} \u{2014} \u{65e5}\u{672c}\u{8a9e} e\u{301}\n\nthen the second\n\nand the third\n\nhalf a thought";
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.draft(cx), expected, "they stand in front, a paragraph for each, the indent of the first line kept, and what was written stays as it was");
        assert_eq!(view.composer.read(cx).cursor(), expected.len(), "the caret is at the end of what is written, as it was");
        assert_eq!(view.attached(), [text(&own), text(&shared), text(&late)], "the files of the field first, then those of the messages in the order they were sent, each once");
    });
}

#[gpui_kit::test]
fn what_comes_back_to_an_empty_field_leaves_no_blank_lines_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let waiting = vec![("run them again".to_string(), Vec::new()), ("and read the notes".to_string(), Vec::new())];
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_back_waiting(&waiting, window, cx))).unwrap();
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.draft(cx), "run them again\n\nand read the notes", "a field with nothing in it is given the messages and nothing else");
        assert_eq!(view.composer.read(cx).cursor(), "run them again\n\nand read the notes".len());
    });
}
