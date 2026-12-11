//! A selection over several rows of the Thread: what holds it and what loses it. A measure, run alone, says where it goes: a drag between two answers that are in sight, then what becomes of the
//! selection while the answer at the end is still being said (its blocks come one after the other at the pace of the clocks, and past twelve of them the answer is cut into a row for each), with the
//! list held for the selection and without, and when the list is moved away from the rows at its ends. The test after it is what the Thread does about the first.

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

/// Whether the kit's selection is held, how many bytes of words it has, and how many the bar of the Thread has.
fn held(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> (bool, String) {
    let (any, bytes) = cx
        .update_window(handle, |_, window, cx| {
            let text = gpui_kit::base::TextSelection::selected_text(window, cx);
            (gpui_kit::base::TextSelection::has_selection(window, cx), text.len())
        })
        .expect("the window is open");
    let bar = cx.update(|cx| view.read(cx).picked.as_ref().map(|picked| picked.text.len()));
    (any, format!("held={any} bytes={bytes} bar={bar:?}"))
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

struct Case {
    name: &'static str,
    /// How far from the end the list is taken before the drag (0: it follows the end).
    away: f32,
    /// The answers of the drag, counted from the last that is wholly in sight (1 is the last).
    anchor_back: usize,
    cursor_back: usize,
    /// What each chunk says, and how many come.
    chunk: &'static str,
    chunks: usize,
    /// How far the list is taken up (down where it is less than nothing) when they are all in.
    scroll_after: f32,
    /// Whether the list is held where it stands for the selection (`selection_holds_the_list`); not, it goes on following its end as it did before the hold.
    hold: bool,
}

#[gpui_kit::test]
#[ignore = "a measure of where a selection over rows is lost; run it alone: cargo test --release --features offscreen where_a_selection_over_rows_is_lost -- --ignored --nocapture"]
fn where_a_selection_over_rows_is_lost(cx: &mut TestAppContext) {
    const LINE: &str = "A line of the streamed answer, which goes on a little.\n\n";
    let mut cases = vec![
        Case { name: "at the end, no hold: from the answer before the last to the last, blocks said", away: 0.0, anchor_back: 2, cursor_back: 1, chunk: LINE, chunks: 200, scroll_after: 0.0, hold: false },
        Case { name: "at the end, held: from the answer before the last to the last, blocks said", away: 0.0, anchor_back: 2, cursor_back: 1, chunk: LINE, chunks: 200, scroll_after: 0.0, hold: true },
        Case { name: "at the end, no hold: inside the last answer, blocks said", away: 0.0, anchor_back: 1, cursor_back: 1, chunk: LINE, chunks: 200, scroll_after: 0.0, hold: false },
        Case { name: "at the end, held: inside the last answer, blocks said", away: 0.0, anchor_back: 1, cursor_back: 1, chunk: LINE, chunks: 200, scroll_after: 0.0, hold: true },
        Case { name: "at the end, held: inside the last answer, words said", away: 0.0, anchor_back: 1, cursor_back: 1, chunk: "word ", chunks: 200, scroll_after: 0.0, hold: true },
        Case { name: "taken up by 60: two answers above the last, blocks said below", away: 60.0, anchor_back: 3, cursor_back: 2, chunk: LINE, chunks: 200, scroll_after: 0.0, hold: true },
    ];
    for after in [200.0, 350.0, 450.0, 520.0, 2700.0, -50.0, -100.0, -150.0, -200.0, -300.0] {
        let name = if after > 0.0 { "taken up by 400: two settled answers, then the list moved up" } else { "taken up by 400: two settled answers, then the list moved down" };
        cases.push(Case { name, away: 400.0, anchor_back: 3, cursor_back: 2, chunk: "", chunks: 0, scroll_after: after, hold: true });
    }
    for case in cases {
        let (_guard, handle, terminal, view) = chat_window(cx, true, turns(40));
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(900.0)));
            window.bounds_changed(cx);
        })
        .expect("the window is open");
        frames(cx, handle, &view, 4);
        if case.away > 0.0 {
            cx.update(|cx| view.read(cx).list.read(cx).scroll_by(-case.away));
            frames(cx, handle, &view, 3);
        }
        let in_sight = answers_in_sight(cx, &view);
        if in_sight.len() < 3 {
            eprintln!("MEASURE selection over rows | {} | only {} answers in sight: {in_sight:?}", case.name, in_sight.len());
            continue;
        }
        let at = |back: usize| in_sight[in_sight.len() - back];
        let (anchor, cursor) = (at(case.anchor_back), at(case.cursor_back));
        let (from, to) = (gpui_kit::point(px(120.0), px(anchor.1 + 14.0)), gpui_kit::point(px(300.0), px(cursor.2 - 14.0)));
        cx.update_window(handle, |_, window, cx| window.drag(from, to, cx)).expect("the window is open");
        if !case.hold {
            // The drag has told the Thread that the list is held for its selection, before a frame is drawn: the Thread is told that it is not, and the list goes on as it did.
            view.update(cx, |view, _| view.selection_holds = false);
        }
        frames(cx, handle, &view, 2);
        let mut line = format!("MEASURE selection over rows | {} | from item {} to item {} | after the drag: {} {}", case.name, anchor.0, cursor.0, held(cx, handle, &view).1, look(cx, &view, anchor.0, cursor.0));
        let mut lost_at = None;
        for number in 1..=case.chunks {
            say(cx, handle, &terminal, &view, case.chunk);
            let (any, words) = held(cx, handle, &view);
            if !any && lost_at.is_none() {
                lost_at = Some(number);
            }
            if [1, 5, 25, 100, 200].contains(&number) {
                line += &format!(" | after {number} chunks: {words} {}", look(cx, &view, anchor.0, cursor.0));
            }
        }
        if case.chunks > 0 {
            line += &format!(" | lost at chunk {lost_at:?}");
        }
        if case.scroll_after != 0.0 {
            cx.update(|cx| view.read(cx).list.read(cx).scroll_by(-case.scroll_after));
            frames(cx, handle, &view, 3);
            let way = if case.scroll_after > 0.0 { format!("taken up by {}", case.scroll_after) } else { format!("taken down by {}", -case.scroll_after) };
            line += &format!(" | {way}: {} {}", held(cx, handle, &view).1, look(cx, &view, anchor.0, cursor.0));
        }
        eprintln!("{line}");
    }
}

/// A selection taken over the answers while the answer at the end goes on being written (two hundred chunks, each a block, at the pace of the clocks): the words stay selected and the list stands where it is, so
/// the rows that have the ends of the selection stay in sight. Where the list did follow its end, the end went up out of their sight in ten or fourteen chunks and took the selection (`where_a_selection_over_rows_is_lost`
/// says it with the hold and without it). A selection that is let go gives the list back: it is held no more.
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
