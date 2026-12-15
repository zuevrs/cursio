//! The window over a paragraph that is longer than a row (b476, fix151; where the cut falls is in `tests/long_paragraph_rows.rs`). One
//! paragraph of three million bytes was ONE row of the list, so a frame laid out and painted all of it (about 97 ms at opt-level 0, 270 ms for a
//! line of 4 MB) where the same bytes in paragraphs cost 3 to 17 ms, because only the rows in sight are drawn. Here a selection that goes over
//! the place where a paragraph is cut copies all of the line (what the kit puts between two views that it copies from is a line end, and nothing
//! of the line is lost with it), and the cost of a frame is asked on the thread's CPU clock as the same bytes cost in paragraphs.
//!
//! THAT COST TEST IS NOT RED ON THE BASE, and says so: the window of a unit test has a stand-in text system that shapes nothing and has no
//! glyphs, so what makes a frame over a row of megabytes slow (every glyph of the row set and painted) is not in it, and a frame over one line
//! of a million bytes costs 4 ms on the base against 18 ms over the same bytes in paragraphs. It stays as a guard that a cut never makes a frame
//! dearer than the paragraphs are. The red is the structure (`tests/long_paragraph_rows.rs`: one row of a million bytes, where a row is at most a
//! piece) and the real frames, which only the scripted app has (`thread_long_line_gui.sh`: `frametimes` over the real text system).

use super::*;
use crate::testkit::mutate::thread_cpu_time;
use std::time::Duration;

/// A paragraph of words, `n` bytes or a little more, with no line end in it.
fn one_line(n: usize) -> String {
    let mut out = String::with_capacity(n + 16);
    let mut at = 0;
    while out.len() < n {
        out.push_str(&format!("word{} ", at % 997));
        at += 1;
    }
    out.pop();
    out
}

/// What a conversation says when the person asked for one thing and the agent answered with `text`.
fn said(text: String) -> Vec<Event> {
    vec![
        Event::User { text: "say it".into(), queued: false, files: Vec::new() },
        Event::Said { text, fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The window is told a conversation of its own again, from the first word: the `terminal` hears it and the `view` takes it.
fn tells(terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: Vec<Event>, cx: &mut TestAppContext) {
    let mut again = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) }];
    again.extend(events);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&again, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
}

/// The least of a few frames, on the thread's CPU clock: the first of them lays out what the others find ready.
fn least_frame(handle: AnyWindowHandle, cx: &mut TestAppContext) -> Duration {
    cx.update_window(handle, |_, window, cx| {
        let _ = frames_of(window, cx);
        (0..5)
            .map(|_| {
                let began = thread_cpu_time();
                window.render_frame(cx);
                thread_cpu_time().saturating_sub(began)
            })
            .min()
            .expect("a frame")
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_frame_over_one_paragraph_of_a_million_bytes_costs_what_a_frame_over_the_same_bytes_in_paragraphs_costs(cx: &mut TestAppContext) {
    let line = one_line(1_000_000);
    let paragraphs = line.replace(" word1", "\n\nword1");
    assert!(paragraphs.contains("\n\n") && !line.contains('\n'));
    let (_guard, handle, terminal, view) = chat_window(cx, true, said(paragraphs));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    let in_paragraphs = least_frame(handle, cx);
    tells(&terminal, &view, said(line.clone()), cx);
    let in_one = least_frame(handle, cx);
    tells(&terminal, &view, said(one_line(3_000_000)), cx);
    let in_one_of_three = least_frame(handle, cx);
    eprintln!("b476: a frame over 1 MB in paragraphs {in_paragraphs:?}, over 1 MB in one line {in_one:?}, over 3 MB in one line {in_one_of_three:?}");
    // Under twice and a half what the paragraphs cost, and three milliseconds for what is not asked of the machine twice alike: a frame
    // that draws all of the line costs ten times the paragraphs (and a loaded machine moves the two together, which is why they are asked
    // in the same window, one after the other, on the thread's own clock).
    //
    // The line of a million bytes is no longer asked against the paragraphs. The answer comes whole into view now (a wall of words is not let in by steps), where it came in by a prefix that
    // the frames here never got past, and the paragraphs cost a fifth of what they did (a draw no longer reads all of the answer for each row), so a frame over the line costs what the pieces
    // of it that are in view cost: the window of a unit test has no glyphs, a piece of 16 KiB has no height in it, and dozens of them are in view where a real window has two. What is asked of
    // the line is that it does not grow with its length: three times the bytes cost under twice the frame.
    assert!(in_one_of_three <= in_one * 2 + Duration::from_millis(3), "a frame over one line of three million bytes took {in_one_of_three:?}, and over a million bytes {in_one:?}");
    assert!(in_one_of_three <= in_paragraphs * 5 / 2 + Duration::from_millis(3), "a frame over one line of three million bytes took {in_one_of_three:?}, and over a million bytes in paragraphs {in_paragraphs:?}");
}

/// A window of 2,000 by 2,600 points, with the answer in it as the whole Thread.
fn tall_window(cx: &mut TestAppContext, text: String) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, said(text));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(2000.0), px(2600.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
    })
    .unwrap();
    (guard, handle, view)
}

/// A paragraph of numbered words, `n` bytes or a little more, with no line end in it: `w0 w1 w2 ...`, each number once, so that what a selection
/// copied of it says by its numbers whether a word was lost or said twice.
fn numbered_line(n: usize) -> String {
    let mut out = String::with_capacity(n + 16);
    let mut at = 0;
    while out.len() < n {
        out.push_str(&format!("w{at} "));
        at += 1;
    }
    out.pop();
    out
}

/// Frames, each followed by what the window put off for later (the list's own scroll handler does, and so does the release of a drag).
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// A turn of the wheel over a point of the window: `up` points towards the start of what is under it.
fn wheel_at(window: &mut Window, cx: &mut App, at: (f32, f32), up: f32) {
    window.dispatch_event(
        gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(at.0), px(at.1)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(up))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        }),
        cx,
    );
}

#[gpui_kit::test]
fn a_selection_over_the_place_where_a_line_is_cut_copies_all_of_the_line(cx: &mut TestAppContext) {
    // A piece and a little over: the answer is two rows, the second a short one, and the end of the list is where it ends, so that the cut stands in
    // sight below the last words of the first (the list of the window is about a thousand points tall, whatever the window is).
    let line = numbered_line(crate::chat_ui::code_blocks::MOST_PIECE + 1_200);
    let words = line.split_whitespace().count();
    let after_cut = line[crate::chat_ui::piece_cut::piece_end(&line, crate::chat_ui::code_blocks::MOST_PIECE)..].split_whitespace().count();
    assert!(after_cut > 0 && after_cut < words, "the line is cut once, with words on both sides ({after_cut} of {words} after the cut)");
    let (_guard, handle, view) = tall_window(cx, line.clone());
    cx.update(|cx| view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx))));
    settle(cx, handle);
    // Where the list, the answer and its rows stand now: the box of the list, the box of the answer's row that is named last, and the top of the
    // first row and the bottom of the last that were drawn (a row that is partly out of sight reaches beyond the list).
    let geometry = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            let boxes = frames_of(window, cx);
            let (top, bottom) = view.read(cx).spans.borrow().span_of(1).expect("the rows of the answer were drawn");
            (boxes["chat-transcript"], boxes.get("chat-said-1").copied().expect("the answer is drawn"), top, bottom)
        })
        .unwrap()
    };
    let (mut list, mut answer, mut top, mut bottom) = geometry(cx);
    if top >= list.1 - 1.0 {
        // The list is at its end and the last row stands at the top of it, the first out of sight: a turn of the wheel towards the start brings the
        // last lines of the first row in above the second, with the cut between them.
        cx.update_window(handle, |_, window, cx| wheel_at(window, cx, (list.0 + list.2 / 2.0, list.1 + list.3 / 2.0), 150.0)).unwrap();
        settle(cx, handle);
        (list, answer, top, bottom) = geometry(cx);
    }
    // From the top of the list, in the last lines of the first row, to the right of the last line: the end of the line, which is the end of the
    // last row. The message that began the answer is out of sight above, so its card sticks over the top of the list and takes a press that lands on
    // it (a press on it goes to the message): the drag begins just under the card.
    let card_foot = cx.update_window(handle, |_, window, cx| frames_of(window, cx).get("chat-sticky-prompt").map(|card| card.1 + card.3)).unwrap();
    let from = gpui_kit::point(px(answer.0 + 2.0), px(card_foot.map_or(list.1, |foot| foot.max(list.1)) + 10.0));
    let to = gpui_kit::point(px(answer.0 + answer.2 - 2.0), px(bottom.min(list.1 + list.3) - 6.0));
    let seen = format!("the list {list:?}, the answer {answer:?}, its rows from {top} to {bottom}");
    cx.update_window(handle, |_, window, cx| window.drag(from, to, cx)).unwrap();
    // The release is judged in the next turn of the window; what the bar over the selection holds is what Copy puts on the clipboard.
    settle(cx, handle);
    let copied = cx
        .update_window(handle, |_, window, cx| {
            let _ = frames_of(window, cx);
            view.read(cx).picked.as_ref().map(|picked| picked.text.clone())
        })
        .unwrap()
        .unwrap_or_else(|| panic!("the drag over the answer brings the bar, and the bar holds what was selected: {from:?} to {to:?}, {seen}"));
    // The kit puts a line end where it joins what it copies from two views, and the whitespace at the cut may be it: what matters is the words,
    // which are a run of the numbers, one after the other with none missing and none twice, ending with the last word of the line, and with
    // more of them than the second row has: the selection went over the cut.
    let numbers: Vec<usize> = copied.split_whitespace().map(|word| word.trim_start_matches('w').parse().unwrap_or(usize::MAX)).collect();
    let first = numbers.first().copied().unwrap_or(usize::MAX);
    let said = format!(
        "{from:?} to {to:?}: copied {} words ({:?} to {:?}) of {words}, {after_cut} of them after the cut; {seen}",
        numbers.len(),
        numbers.first(),
        numbers.last()
    );
    assert!(numbers.iter().enumerate().all(|(at, number)| *number == first.wrapping_add(at)), "the words that were copied are not one run of the numbers, {said}");
    assert_eq!(numbers.last().copied(), Some(words - 1), "the copy does not reach the last word of the line, {said}");
    assert!(numbers.len() > after_cut, "the selection did not go over the cut, {said}");
}
