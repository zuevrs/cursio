//! Where a Thread was read comes back after a RESTART of the window, from the file that the window before it left (`reading_file`), and not only after a trip to the agent's own screen
//! (`reading_place`, which keeps it in the memory of one window). The window that ends is let go of with the place that it knew; the next one is told the record of the session and goes
//! to the message, or to the call, that stood at the top of the list.
//!
//! Each test is two windows over the same session: the first is read, and what it files is the only thing that it hands on (no place is kept in memory for the second).

use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::reading_file;
use crate::chat_ui::reading_place::Reading;

/// `count` turns as the window lives them: a message of the person, a short answer and the end of the turn (a row of the window's own).
fn lived(count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        said.push(Event::Said { text: format!("Answer {n}: what was found in the files, in a few words."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// `count` turns that say the same words each time, as the window lives them.
fn repeated(count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for _ in 0..count {
        said.push(Event::User { text: "continue".to_string(), queued: false, files: Vec::new() });
        said.push(Event::Said { text: "Done. Nothing else changed.".to_string(), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// `count` turns of three calls each and an answer: the calls of a turn are one line of work that is shut once the turn is over.
fn with_calls(count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        for k in 0..3 {
            let (id, title) = (format!("call-{n}-{k}"), format!("Read file {n}-{k}"));
            said.push(Event::ToolBegan { id: id.clone(), title: title.clone(), kind: "read".into(), parent: None, agent: None, args: None });
            said.push(Event::ToolEnded { id, title, ok: true, details: Vec::new(), stopped: false });
        }
        said.push(Event::Said { text: format!("Answer {n}: what was found in the files, in a few words."), fresh: true });
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    said
}

/// The same events as the record of the session tells them: no end of a turn.
fn told_again(events: Vec<Event>) -> Vec<Event> {
    events.into_iter().filter(|event| !matches!(event, Event::Done { .. })).collect()
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

fn size_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32, height: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
}

/// A turn of the wheel over the list: `up` points towards the start of the Thread.
fn wheel_up(cx: &mut TestAppContext, handle: AnyWindowHandle, up: f32) {
    let list = cx.update_window(handle, |_, window, cx| frames_of(window, cx)).unwrap()["chat-transcript"];
    cx.update_window(handle, |_, window, cx| {
        let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(list.0 + list.2 / 2.0), px(list.1 + list.3 / 2.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
    })
    .unwrap();
    settle(cx, handle);
}

fn reading(view: &Entity<ChatView>, cx: &mut TestAppContext) -> Reading {
    cx.update(|cx| view.read(cx).reading(cx))
}

/// The window is asked once for the place of its Thread, as it is at the first change of the conversation after it is open.
fn ask(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>) {
    cx.update(|cx| terminal.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
}

/// The pause after the list was still is over: the window files where its Thread is read.
fn file_place(view: &Entity<ChatView>, cx: &mut TestAppContext) {
    cx.update(|cx| view.update(cx, |view, cx| view.keep_place_now(cx)));
}

fn files_in(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir).unwrap().flatten().filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json")).count()
}

/// The wheel is turned in small steps until the top of the list is at an item in the middle of the Thread, which no row can be skipped over: the item and what the log says of it.
fn read_in_the_middle(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, terminal: &Entity<Terminal>, from: usize, to: usize) -> (usize, String) {
    for _ in 0..60 {
        wheel_up(cx, handle, 60.0);
        if let Reading::At(item) = reading(view, cx)
            && item <= to
        {
            let said = cx.update(|cx| terminal.read(cx).chat().expect("a conversation").describe()[item].clone());
            assert!(item >= from, "the reader went past the middle of the Thread: item {item} ({said})");
            return (item, said);
        }
    }
    panic!("the reader never came to the middle of the Thread");
}

#[gpui_kit::test]
fn the_message_that_was_read_is_gone_back_to_by_the_next_window_from_the_file_the_first_one_left(cx: &mut TestAppContext) {
    let dir = reading_file::use_test_dir("reading_restart_message");
    let (guard, handle, terminal, view) = chat_window(cx, true, lived(12));
    size_to(cx, handle, 1280.0, 560.0);
    ask(cx, handle, &terminal);
    let (at, was) = read_in_the_middle(cx, handle, &view, &terminal, 6, 12);
    file_place(&view, cx);
    assert_eq!(files_in(dir.path()), 1, "the place of the Thread is in a file of its own");
    drop(guard);

    // The next window is told the record, which has no end of a turn: its item `at` is another message than the one that was read. Nothing but the file says where the reader was.
    let (_guard, handle, terminal, view) = chat_window(cx, true, told_again(lived(12)));
    size_to(cx, handle, 1280.0, 560.0);
    ask(cx, handle, &terminal);
    let Reading::At(now) = reading(&view, cx) else { panic!("the Thread began at its end though its place was filed") };
    let said = cx.update(|cx| terminal.read(cx).chat().expect("a conversation").describe()[now].clone());
    assert_eq!(said, was, "the Thread came back at item {now} (`{said}`) and the reader was at item {at} (`{was}`)");
    // The file is what it was: the place is its own and nothing was written over it.
    assert_eq!(files_in(dir.path()), 1);
}

#[gpui_kit::test]
fn a_turn_that_says_what_the_others_say_is_the_turn_that_the_next_window_goes_back_to(cx: &mut TestAppContext) {
    let dir = reading_file::use_test_dir("reading_restart_repeated");
    let (guard, handle, terminal, view) = chat_window(cx, true, repeated(12));
    size_to(cx, handle, 1280.0, 560.0);
    ask(cx, handle, &terminal);
    let (at, _) = read_in_the_middle(cx, handle, &view, &terminal, 6, 12);
    file_place(&view, cx);
    assert_eq!(files_in(dir.path()), 1);
    drop(guard);

    // Three more turns were said before the next window, with the same words: only the turn tells which message was read.
    let mut told = repeated(12);
    told.extend(repeated(3));
    let (_guard, handle, terminal, view) = chat_window(cx, true, told_again(told));
    size_to(cx, handle, 1280.0, 560.0);
    ask(cx, handle, &terminal);
    let Reading::At(now) = reading(&view, cx) else { panic!("the Thread began at its end though its place was filed") };
    // The list that was left has three items for each turn (the message, the answer, the end of the turn) and the record has two.
    assert_eq!(now / 2, at / 3, "the Thread came back at item {now}, turn {} of the record, and the reader was at item {at}, turn {}", now / 2, at / 3);
}

#[gpui_kit::test]
fn a_thread_read_to_its_end_files_nothing_and_a_place_that_was_filed_goes_when_the_reader_comes_back_to_the_end(cx: &mut TestAppContext) {
    let dir = reading_file::use_test_dir("reading_restart_end");
    let (guard, handle, terminal, view) = chat_window(cx, true, lived(12));
    size_to(cx, handle, 1280.0, 560.0);
    ask(cx, handle, &terminal);
    assert_eq!(reading(&view, cx), Reading::End, "a Thread begins at its end");
    file_place(&view, cx);
    assert_eq!(files_in(dir.path()), 0, "at its end a Thread has nothing to file");

    read_in_the_middle(cx, handle, &view, &terminal, 6, 12);
    file_place(&view, cx);
    assert_eq!(files_in(dir.path()), 1);
    // The reader goes down to the end again: what was filed is not where the Thread is any more.
    for _ in 0..8 {
        wheel_up(cx, handle, -3000.0);
    }
    assert_eq!(reading(&view, cx), Reading::End);
    file_place(&view, cx);
    assert_eq!(files_in(dir.path()), 0, "read to its end again, the place is taken away");
    drop(guard);

    // So the next window begins at the end, as a Thread does.
    let (_guard, handle, terminal, view) = chat_window(cx, true, told_again(lived(12)));
    size_to(cx, handle, 1280.0, 560.0);
    ask(cx, handle, &terminal);
    assert_eq!(reading(&view, cx), Reading::End);
}

#[gpui_kit::test]
fn a_place_that_the_conversation_does_not_have_is_dropped_with_its_file_and_the_thread_stays_at_its_end(cx: &mut TestAppContext) {
    let dir = reading_file::use_test_dir("reading_restart_vanished");
    let (guard, handle, terminal, view) = chat_window(cx, true, lived(12));
    size_to(cx, handle, 1280.0, 560.0);
    ask(cx, handle, &terminal);
    read_in_the_middle(cx, handle, &view, &terminal, 6, 12);
    file_place(&view, cx);
    assert_eq!(files_in(dir.path()), 1);
    drop(guard);

    // The session that comes back says other words altogether (it was cleared and begun again): nothing of what was read is in it.
    let other: Vec<Event> = (0..12)
        .flat_map(|n| {
            [
                Event::User { text: format!("another question {n}"), queued: false, files: Vec::new() },
                Event::Said { text: format!("another answer {n}, in a few words of its own."), fresh: true },
            ]
        })
        .collect();
    let (_guard, handle, terminal, view) = chat_window(cx, true, other);
    size_to(cx, handle, 1280.0, 560.0);
    ask(cx, handle, &terminal);
    assert_eq!(reading(&view, cx), Reading::End, "no message to go to: the Thread stays at its end");
    assert_eq!(files_in(dir.path()), 0, "and the place that is not in the conversation is not kept");
}

#[gpui_kit::test]
fn the_place_of_another_project_is_not_the_place_of_this_one_though_the_session_is_the_same(cx: &mut TestAppContext) {
    let dir = reading_file::use_test_dir("reading_restart_projects");
    let (guard, handle, terminal, view) = chat_window(cx, true, lived(12));
    size_to(cx, handle, 1280.0, 560.0);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some("/work/one".into())));
    ask(cx, handle, &terminal);
    read_in_the_middle(cx, handle, &view, &terminal, 6, 12);
    file_place(&view, cx);
    assert_eq!(files_in(dir.path()), 1);
    drop(guard);

    // The same session, told again in another project: the place of the first is not read for it, and is not touched.
    let (guard, handle, terminal, view) = chat_window(cx, true, told_again(lived(12)));
    size_to(cx, handle, 1280.0, 560.0);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some("/work/two".into())));
    ask(cx, handle, &terminal);
    assert_eq!(reading(&view, cx), Reading::End, "another project has no place for this session yet");
    assert_eq!(files_in(dir.path()), 1, "the first project's place is where it was");
    drop(guard);

    // Back in the first project it is found.
    let (_guard, handle, terminal, view) = chat_window(cx, true, told_again(lived(12)));
    size_to(cx, handle, 1280.0, 560.0);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some("/work/one".into())));
    ask(cx, handle, &terminal);
    assert!(matches!(reading(&view, cx), Reading::At(_)), "the first project's place is its own");
}

#[gpui_kit::test]
fn a_place_in_a_run_of_work_that_is_shut_brings_the_list_to_the_line_of_the_run_and_opens_nothing(cx: &mut TestAppContext) {
    let _dir = reading_file::use_test_dir("reading_restart_run");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, with_calls(8));
    size_to(cx, handle, 1280.0, 560.0);
    // The first turn that is a run: its line, and the call inside it that is the second of its three.
    let (line, inside, shut) = cx.update(|cx| {
        let view = view.read(cx);
        let line = view.slots.iter().position(|slot| matches!(slot.shown, Shown::Run(_))).expect("a turn of three calls is one line of work");
        assert_eq!(view.slots[line + 1].shown, Shown::Inside(line));
        (line, line + 2, view.slots[line].shut)
    });
    assert!(shut, "the run of a turn that is over is shut");
    cx.update(|cx| view.update(cx, |view, cx| view.stand_at(inside, cx)));
    settle(cx, handle);
    cx.update(|cx| {
        let view = view.read(cx);
        assert!(!view.fold_open(line, shut), "the run stays as it was left: shut");
        // The line of the run is at the top, or the message of the person before it is the last of its row that is still in view.
        assert!(matches!(view.reading(cx), Reading::At(item) if item == line || item + 1 == line), "the list stands at the line of the run: {:?}", view.reading(cx));
    });
}
