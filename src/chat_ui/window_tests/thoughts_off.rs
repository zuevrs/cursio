//! The switch `Show thinking` in a Thread's window: the rows of the agent's thoughts go and come back while the Thread is open, with no gap
//! left where they were, and the list keeps the place of the row that is being read. The rows' logic is in `tests/thoughts_off.rs`.

use super::*;

fn began(id: &str, title: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: "read".into(), parent: None, agent: None, args: None }
}

fn ended(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false }
}

fn thought(text: &str) -> Event {
    Event::Thought { text: text.into() }
}

/// A turn that goes on: his message (item 0), then a thought (1), a call (2), a thought (3), two calls (4, 5), a thought (6), words (7), and
/// a thought that is still being written (8), the last of the list.
fn three_thoughts_and_one_that_streams() -> Vec<Event> {
    vec![
        Event::User { text: "fix the parser".into(), queued: false, files: Vec::new() },
        Event::Started,
        thought("**Reading the parser**\n\nI should read how a line is taken."),
        began("t1", "Read src/parser.rs"),
        ended("t1", "Read src/parser.rs"),
        thought("**Looking for the loop**\n\nIt must be where the blank line is looked for."),
        began("t2", "Read src/lexer.rs"),
        ended("t2", "Read src/lexer.rs"),
        began("t3", "Read src/line.rs"),
        ended("t3", "Read src/line.rs"),
        thought("**Checking the edge**\n\nA file that ends with no newline."),
        Event::Said { text: "It stops at the first blank line.".into(), fresh: true },
        thought("**Planning the fix**\n\nThe loop should go on past a blank line."),
    ]
}

/// A turn of `steps` steps that is long enough for the list to scroll: his message (item 0), then for each step a thought (1, 3, 5 ...) and a
/// call (2, 4, 6 ...), and, when `writing`, a thought that is still being written at the end.
fn a_long_turn(steps: usize, writing: bool) -> Vec<Event> {
    let mut told = vec![Event::User { text: "fix the parser".into(), queued: false, files: Vec::new() }, Event::Started];
    for step in 1..=steps {
        told.push(thought(&format!("**Step {step}**\n\nWhat the agent thinks at step {step}.")));
        told.push(began(&format!("t{step}"), &format!("Read src/file_{step}.rs")));
        told.push(ended(&format!("t{step}"), &format!("Read src/file_{step}.rs")));
    }
    if writing {
        told.push(thought("**Planning the fix**\n\nStill being written."));
    }
    told
}

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

/// The window drawn until it settles, then the boxes of what is named in it.
fn settled(window: &mut Window, cx: &mut App) -> Boxes {
    for _ in 0..3 {
        window.render_frame(cx);
        widgets::advance_clock(widgets::Tempo::LEAVE.time);
    }
    frames_of(window, cx)
}

fn thought_names(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.starts_with("chat-thought")).collect()
}

fn set_thoughts(view: &Entity<ChatView>, shown: bool, cx: &mut App) {
    view.update(cx, |view, cx| view.set_thoughts_shown(shown, cx));
}

#[gpui_kit::test]
fn the_rows_of_the_thoughts_go_with_no_gap_where_they_were_and_come_back_as_they_were(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_thoughts_and_one_that_streams());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(1000.0)));
        window.bounds_changed(cx);
        let before = settled(window, cx);
        for ix in [1, 3, 6, 8] {
            assert!(before.contains_key(&format!("chat-thought-{ix}")), "the thought {ix} has its row: {:?}", before.keys().collect::<Vec<_>>());
        }
        // Two calls that nothing stands between are one row apart: the step of the list, which is what the others are to be when a thought stood
        // between them.
        let step = before["chat-tool-5"].1 - before["chat-tool-4"].1;
        assert!(step > 20.0 && step < 60.0, "a row and its room: {step}");

        set_thoughts(&view, false, cx);
        let off = settled(window, cx);
        assert!(thought_names(&off).is_empty(), "no row of a thought is drawn: {:?}", thought_names(&off));
        // The line of the run of work is named by its first item: a thought before, the first call after.
        assert!(before.contains_key("chat-fold-1") && off.contains_key("chat-fold-2") && !off.contains_key("chat-fold-1"), "the run begins with the call now: {:?}", off.keys().collect::<Vec<_>>());
        // The head of the agent over the turn is named by the row it stands over, as the line of the run is: a thought before, the first call after.
        // The words of a thought's row are a box of their own (`chat-thinking-label-N`, which says where the line has no picture before them) and go with the row.
        // MENDED to the new facts of b2032 and b2033: where a thought has its row the row says the work and the live line keeps quiet, so the line is there only when the
        // row is gone (`say_it_once.rs`), and the words of a run at work are named by the run's first item as its line is.
        assert!(!before.contains_key("chat-live-line") && off.contains_key("chat-live-line"), "the line says `thinking` only where the thought has no row: {:?}", off.keys().filter(|name| name.starts_with("chat-live")).collect::<Vec<_>>());
        let rest = |boxes: &Boxes| {
            boxes
                .keys()
                .filter(|name| !name.starts_with("chat-thought") && !name.starts_with("chat-thinking-label-") && !name.starts_with("chat-fold-") && !name.starts_with("chat-head-"))
                // MENDED to the new facts (b2487 and b2488): the line of the run names its action and its chevron by the run's first item too, as it names its words.
                .filter(|name| !name.starts_with("chat-live-") && !name.starts_with("chat-runwords-") && !name.starts_with("chat-runverb-") && !name.starts_with("chat-runchevron-"))
                // MENDED to the new fact (b4863): the copy line of an answer is under it only where no row of work follows it, and the thought that is still being written after the answer is
                // that row while the thoughts have rows; with them gone nothing follows the answer and its line is there (asserted below).
                .filter(|name| !name.starts_with("chat-copy-") && !name.starts_with("msg-copy-") && !name.starts_with("msg-strip-"))
                .cloned()
                .collect::<Vec<String>>()
        };
        assert!(!before.contains_key("chat-copy-7") && off.contains_key("chat-copy-7"), "the answer has its copy line where nothing follows it, and has none while a thought that is being written follows it");
        assert_eq!(rest(&off), rest(&before), "everything else is still drawn: the words of the work, the answer and what is at the end of the list");
        let heads = |boxes: &Boxes| boxes.keys().filter(|name| name.starts_with("chat-head-")).cloned().collect::<Vec<String>>();
        // One agent said all of this turn, so no head stands over it (fix176, t3: a head tells the agents of a Thread apart). Where the head of a second
        // agent stands over the thought that begins its turn, and over the call when the thoughts go, is pinned in `thread_authors_three`.
        assert_eq!((heads(&before), heads(&off)), (Vec::<String>::new(), Vec::<String>::new()), "one agent said all of it: no head over its turn");
        assert!(((off["chat-tool-4"].1 - off["chat-tool-2"].1) - step).abs() <= 0.5, "the calls that a thought was between are neighbours: {:?} {:?}", off["chat-tool-2"], off["chat-tool-4"]);
        assert!(((off["chat-tool-5"].1 - off["chat-tool-4"].1) - step).abs() <= 0.5, "and the two that were never apart are as they were");
        assert!(off["chat-said-7"].1 > off["chat-tool-5"].1 + 20.0, "the words are under the last call");
        assert!(off["chat-said-7"].1 < before["chat-said-7"].1, "they came up, by the rows that the thoughts took");
        // Nothing is taken out of the session: the thoughts are in its items.
        let thoughts = terminal.read(cx).chat().unwrap().items.iter().filter(|item| matches!(item, Item::Thought(_))).count();
        assert_eq!(thoughts, 4, "the session keeps what the agent thought");

        set_thoughts(&view, true, cx);
        let again = settled(window, cx);
        assert_eq!(again.keys().collect::<Vec<_>>(), before.keys().collect::<Vec<_>>(), "the rows are all there again");
        for (name, was) in &before {
            let now = again[name];
            assert!((now.0 - was.0).abs() <= 0.5 && (now.1 - was.1).abs() <= 0.5 && (now.2 - was.2).abs() <= 0.5 && (now.3 - was.3).abs() <= 0.5, "{name} is where it was: {now:?} against {was:?}");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thought_that_streams_while_the_thoughts_have_no_rows_makes_none_and_is_found_in_the_session_when_they_have(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_thoughts_and_one_that_streams());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(1000.0)));
        window.bounds_changed(cx);
        set_thoughts(&view, false, cx);
        let off = settled(window, cx);
        assert!(thought_names(&off).is_empty());
        // More of the thought at the end comes, and a new one begins after a call.
        terminal.update(cx, |terminal, cx| {
            terminal.hears(
                &[thought(" It is in the loop."), began("t4", "Read src/other.rs"), ended("t4", "Read src/other.rs"), thought("**One more**\n\nWhile it is being written.")],
                cx,
            );
        });
        view.update(cx, |view, cx| view.sync(cx));
        let streamed = settled(window, cx);
        assert!(thought_names(&streamed).is_empty(), "a thought that is written has no row: {:?}", thought_names(&streamed));
        assert!(streamed.contains_key("chat-tool-9"), "the call that came is a row: {:?}", streamed.keys().collect::<Vec<_>>());
        set_thoughts(&view, true, cx);
        let on = settled(window, cx);
        for ix in [1, 3, 6, 8, 10] {
            assert!(on.contains_key(&format!("chat-thought-{ix}")), "the thought {ix} is shown again, whole: {:?}", on.keys().collect::<Vec<_>>());
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_row_that_is_being_read_stays_where_it_is_when_the_thoughts_above_it_go_and_come(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_long_turn(32, true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(420.0)));
        window.bounds_changed(cx);
        settled(window, cx);
        let list = view.read(cx).list.clone();
        list.update(cx, |list, cx| list.scroll_to_item(32, cx));
        let reading = settled(window, cx);
        assert!(view.read(cx).list.read(cx).is_scrolled_up(), "the reader is away from the end");
        let at = reading.get("chat-tool-32").copied().unwrap_or_else(|| panic!("the call that is read is drawn: {:?}", reading.keys().collect::<Vec<_>>()));
        assert!(at.1 < 120.0, "and it is near the top of the window: {at:?}");

        set_thoughts(&view, false, cx);
        let off = settled(window, cx);
        assert!(thought_names(&off).is_empty(), "{:?}", thought_names(&off));
        let now = off.get("chat-tool-32").copied().unwrap_or_else(|| panic!("it is still drawn: {:?}", off.keys().collect::<Vec<_>>()));
        assert!((now.1 - at.1).abs() <= 1.0, "the row that is read has not moved: {at:?} then {now:?}");
        assert!(view.read(cx).list.read(cx).is_scrolled_up(), "the reader is still where they were, and not at the end");

        set_thoughts(&view, true, cx);
        let on = settled(window, cx);
        let back = on.get("chat-tool-32").copied().unwrap_or_else(|| panic!("it is drawn again: {:?}", on.keys().collect::<Vec<_>>()));
        assert!((back.1 - at.1).abs() <= 1.0, "and it is where it was when the thoughts are back: {at:?} then {back:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_reader_at_the_end_is_at_the_end_with_the_thoughts_gone_and_with_them_back(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_long_turn(24, false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(420.0)));
        window.bounds_changed(cx);
        settled(window, cx);
        let list = view.read(cx).list.clone();
        list.update(cx, |list, cx| list.scroll_to_end(cx));
        settled(window, cx);
        assert!(view.read(cx).list.read(cx).is_following_tail(), "the list follows its end");
        // (Where the last call stands at the end is the room that the end of a turn that goes on has, which is not what the switch changes.)
        for shown in [false, true, false, true] {
            set_thoughts(&view, shown, cx);
            let now = settled(window, cx);
            assert!(view.read(cx).list.read(cx).is_following_tail(), "thoughts shown {shown}: the list still follows its end");
            assert!(!now.is_empty(), "the window is drawn");
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thought_that_is_written_at_the_end_leaves_the_list_following_its_end_when_it_has_no_row_and_has_one_when_it_has(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_long_turn(24, true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(420.0)));
        window.bounds_changed(cx);
        settled(window, cx);
        let list = view.read(cx).list.clone();
        list.update(cx, |list, cx| list.scroll_to_end(cx));
        let end = settled(window, cx);
        assert!(view.read(cx).list.read(cx).is_following_tail(), "the list follows its end");
        assert!(end.contains_key("chat-thought-49"), "the thought that is written is the last row: {:?}", end.keys().collect::<Vec<_>>());
        set_thoughts(&view, false, cx);
        let off = settled(window, cx);
        assert!(view.read(cx).list.read(cx).is_following_tail(), "the end of the list is now the last call, and the list follows it");
        assert!(thought_names(&off).is_empty(), "{:?}", thought_names(&off));
        set_thoughts(&view, true, cx);
        let on = settled(window, cx);
        assert!(view.read(cx).list.read(cx).is_following_tail(), "and it follows the end again when the thought is a row again");
        assert!(on.contains_key("chat-thought-49"), "{:?}", on.keys().collect::<Vec<_>>());
    })
    .unwrap();
}
