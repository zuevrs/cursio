//! A selection over several rows of the Thread: what holds it. A drag between two answers that are in sight, then the answer at the end is still being said (its blocks come one after the other
//! at the pace of the clocks, and past twelve of them the answer is cut into a row for each): the words stay selected and the list stands where it is. When the words are let go the list that followed
//! its end when they were selected is at its end again, and one that did not follow stays.

use super::*;

/// `count` short turns, each with an answer of two paragraphs; the last of them is still being answered (the caller adds to its answer with `say`).
fn turns(count: usize) -> Vec<Event> {
    let mut said = Vec::new();
    for n in 0..count {
        said.push(Event::User { text: format!("message {n}"), queued: false, files: Vec::new() });
        said.push(Event::Started);
        said.push(Event::Said {
            text: format!("Answer {n}\n\nA short paragraph of the answer, which goes on a little.\n\nAnd a second one, so that the answer is more than a line."),
            fresh: true,
        });
        if n + 1 < count {
            said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
        }
    }
    said
}

/// The answers that are drawn whole inside the list, as (item, top, bottom) in the window's points, in the order of the Thread.
fn answers_in_sight(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(usize, f32, f32)> {
    let rows = cx.update(|cx| view.read(cx).spans.borrow().rows().to_vec());
    cx.update(|cx| {
        let log = view.read(cx).terminal.read(cx).chat().expect("a Thread");
        rows.into_iter().filter(|row| row.1 >= 40.0 && row.2 <= 760.0 && matches!(log.items.get(row.0), Some(Item::Said(..)))).collect()
    })
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, count: usize) {
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..count {
            view.update(cx, |view, cx| view.sync(cx));
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
}

/// One more chunk of the last answer, said and given a quarter of a second: the answer that is written is paced by the clocks (`moment`), and the words of a chunk come into view only as they pass.
fn say(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Said { text: text.into(), fresh: false }], cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .expect("the window is open");
    super::follow_idle::moment(cx, 250);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// Whether the list follows its end, how far its end is below the box, and whether each of the two answers that the drag began and ended in still has a row in sight.
fn look(cx: &mut TestAppContext, view: &Entity<ChatView>, anchor: usize, cursor: usize) -> String {
    cx.update(|cx| {
        let list = view.read(cx).list.read(cx);
        let rows = view.read(cx).spans.borrow().rows().to_vec();
        let sees = |item: usize| rows.iter().any(|row| row.0 == item);
        format!("following={} below={:.0} anchor in sight={} cursor in sight={}", list.is_following_tail(), list.below(), sees(anchor), sees(cursor))
    })
}

/// A selection taken over the answers while the answer at the end goes on being written (two hundred chunks, each a block, at the pace of the clocks): the words stay selected and the list stands where it is, so
/// the rows that have the ends of the selection stay in sight. Where the list followed its end, the end went up out of their sight in ten or fourteen chunks and took the selection. A selection that is let go gives
/// the list back: it is held no more.
#[gpui_kit::test]
fn a_selection_over_answers_holds_the_list_off_the_end_while_the_last_answer_is_written_in_two_hundred_chunks(cx: &mut TestAppContext) {
    const LINE: &str = "A line of the streamed answer, which goes on a little.\n\n";
    for (away, anchor_back, cursor_back) in [(0.0_f32, 2_usize, 1_usize), (60.0, 3, 2)] {
        let (_guard, handle, terminal, view) = chat_window(cx, true, turns(40));
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(900.0)));
            window.bounds_changed(cx);
        })
        .expect("the window is open");
        frames(cx, handle, &view, 4);
        if away > 0.0 {
            cx.update(|cx| view.read(cx).list.read(cx).scroll_by(-away));
            frames(cx, handle, &view, 3);
        }
        let in_sight = answers_in_sight(cx, &view);
        assert!(in_sight.len() >= 3, "three answers are in sight (list taken up by {away}): {in_sight:?}");
        let (anchor, cursor) = (in_sight[in_sight.len() - anchor_back], in_sight[in_sight.len() - cursor_back]);
        let (from, to) = (gpui_kit::point(px(120.0), px(anchor.1 + 14.0)), gpui_kit::point(px(300.0), px(cursor.2 - 14.0)));
        cx.update_window(handle, |_, window, cx| window.drag(from, to, cx)).expect("the window is open");
        frames(cx, handle, &view, 2);
        let taken = |cx: &mut TestAppContext| {
            cx.update_window(handle, |_, window, cx| (gpui_kit::base::TextSelection::has_selection(window, cx), gpui_kit::base::TextSelection::selected_text(window, cx)))
                .expect("the window is open")
        };
        let picked = taken(cx);
        assert!(picked.0 && !picked.1.is_empty(), "the drag took words (list taken up by {away})");
        for number in 1..=200 {
            say(cx, handle, &terminal, &view, LINE);
            assert_eq!(taken(cx), picked, "the selection is the same after {number} chunks (list taken up by {away}): {}", look(cx, &view, anchor.0, cursor.0));
        }
        let sight = look(cx, &view, anchor.0, cursor.0);
        assert!(sight.contains("anchor in sight=true") && sight.contains("cursor in sight=true"), "both answers are still in sight (list taken up by {away}): {sight}");
        assert!(view.read_with(cx, |view, _| view.selection_holds), "the list is held for the selection (list taken up by {away})");
        cx.update_window(handle, |_, window, cx| gpui_kit::base::TextSelection::clear(window, cx)).expect("the window is open");
        frames(cx, handle, &view, 2);
        assert!(!view.read_with(cx, |view, _| view.selection_holds), "nothing is selected, and the list is held no more (list taken up by {away})");
    }
}

/// Whether the list follows its end, and how far its end is below the box.
fn standing(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (bool, f32) {
    cx.update(|cx| {
        let list = view.read(cx).list.read(cx);
        (list.is_following_tail(), list.below())
    })
}

/// Words that are let go give the list back: where it followed its end when they were selected, it is at its end again and follows it (the reader stood at the end of an answer that was being written, and
/// has not left it); where a reader had taken it up before the drag, it stays where it stands. The words are let go by a clear (Escape, a copy) or by a click on the text, which is a press: the list takes
/// its end when the button is up.
#[gpui_kit::test]
fn words_that_are_let_go_give_the_list_back_to_its_end_if_it_followed_it_when_they_were_selected(cx: &mut TestAppContext) {
    const LINE: &str = "A line of the streamed answer, which goes on a little.\n\n";
    // How far the list is taken up before the drag, the answers that the drag begins and ends in (counted from the last in sight), how the words are let go, and whether the list is at its end after.
    for (away, anchor_back, cursor_back, by_click, back) in
        [(0.0_f32, 2_usize, 1_usize, false, true), (0.0, 2, 1, true, true), (60.0, 3, 2, false, false), (60.0, 3, 2, true, false)]
    {
        let (_guard, handle, terminal, view) = chat_window(cx, true, turns(40));
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(900.0)));
            window.bounds_changed(cx);
        })
        .expect("the window is open");
        frames(cx, handle, &view, 4);
        if away > 0.0 {
            cx.update(|cx| view.read(cx).list.read(cx).scroll_by(-away));
            frames(cx, handle, &view, 3);
        }
        let in_sight = answers_in_sight(cx, &view);
        assert!(in_sight.len() >= 3, "three answers are in sight (list taken up by {away}): {in_sight:?}");
        let (anchor, cursor) = (in_sight[in_sight.len() - anchor_back], in_sight[in_sight.len() - cursor_back]);
        let (from, to) = (gpui_kit::point(px(120.0), px(anchor.1 + 14.0)), gpui_kit::point(px(300.0), px(cursor.2 - 14.0)));
        cx.update_window(handle, |_, window, cx| window.drag(from, to, cx)).expect("the window is open");
        frames(cx, handle, &view, 2);
        for _ in 0..20 {
            say(cx, handle, &terminal, &view, LINE);
        }
        assert!(view.read_with(cx, |view, _| view.selection_holds), "the list is held for the words (list taken up by {away}, click {by_click})");
        let (follows, held_at) = standing(cx, &view);
        assert!(!follows && held_at > 0.5, "the held list stands while the answer is written (list taken up by {away}): {}", look(cx, &view, anchor.0, cursor.0));

        if by_click {
            cx.update_window(handle, |_, window, cx| window.drag(from, from, cx)).expect("the window is open");
        } else {
            cx.update_window(handle, |_, window, cx| gpui_kit::base::TextSelection::clear(window, cx)).expect("the window is open");
        }
        frames(cx, handle, &view, 2);
        assert!(!view.read_with(cx, |view, _| view.selection_holds), "the words are let go (list taken up by {away}, click {by_click})");
        let (follows, below) = standing(cx, &view);
        if back {
            // A list that follows its end stands on it: how far it is below the box is judged against where the held list stood, as the padding of the Thread is not this test's to know.
            assert!(follows && below + 1.0 < held_at, "the list is at its end and follows it (taken up by {away}, click {by_click}): follows {follows}, {below} points below, was {held_at}");
        } else {
            assert!(!follows && (below - held_at).abs() <= 1.0, "the list stands where it did (taken up by {away}, click {by_click}): follows {follows}, {below} points below, was {held_at}");
        }
    }
}
