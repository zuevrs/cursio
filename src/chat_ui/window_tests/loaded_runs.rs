//! A session that was loaded in a window (`session/load`) is told whole and has no end for any of its turns: the runs of work in it are
//! lines that are shut, as the runs of turns that ended are, and a press on a line opens it. A turn lived after it goes on as it did: open
//! while it goes on, a line when it ends. The logic is in `tests/loaded_runs.rs`.

use super::*;

fn began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn ended(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn asked(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// `count` calls of one kind, begun and ended, with ids from `first` on.
fn calls(first: usize, count: usize, kind: &str) -> Vec<Event> {
    (first..first + count)
        .flat_map(|id| {
            let (id, title) = (format!("t{id}"), format!("Run step {id}"));
            [began(&id, &title, kind), ended(&id, &title)]
        })
        .collect()
}

/// The Thread of the owner's picture (2026-10-22): his question; a sentence of the agent's; three pages and eighteen commands; its answer.
/// Twenty-four items, and no end for the turn: the first of the work is the sentence (item 1), the tools are 2 to 22 and the answer is 23.
fn his_thread() -> Vec<Event> {
    let mut told = vec![asked("how can it be used in agentic development?"), said("I have enough: it has a client and a bridge. I will check the prices.")];
    told.extend(calls(0, 3, "fetch"));
    told.extend(calls(3, 18, "execute"));
    told.push(said("Understood. Here is the picture of where it fits in the agent's cycle."));
    told
}

/// What the program tells at the end of a going back: how many things it told, and that it was a session that it had.
fn resumed(told: usize) -> Event {
    Event::Resumed { loaded: true, told: told as u64 }
}

fn tall(window: &mut Window, cx: &mut App) {
    window.resize(gpui_kit::size(px(860.0), px(1400.0)));
    window.bounds_changed(cx);
}

/// The frames of a move that has gone its way (the move of a fold begins in the first frame that draws it).
fn settle(window: &mut Window, cx: &mut App) -> std::collections::BTreeMap<String, (f32, f32, f32, f32)> {
    window.render_frame(cx);
    crate::widgets::advance_clock(std::time::Duration::from_millis(400));
    let _ = frames_of(window, cx);
    frames_of(window, cx)
}

fn keys(boxes: &std::collections::BTreeMap<String, (f32, f32, f32, f32)>) -> Vec<&String> {
    boxes.keys().collect()
}

#[gpui_kit::test]
fn the_runs_of_a_session_that_was_loaded_are_a_line_that_says_what_was_done_and_a_press_opens_it(cx: &mut TestAppContext) {
    let mut told = his_thread();
    told.push(resumed(24));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        tall(window, cx);
        let shut = frames_of(window, cx);
        assert!(shut.contains_key("chat-fold-1"), "the work is one line: {:?}", keys(&shut));
        // Mended to the new fact (b2488, Cursor's words): the fetches are one of the things that were looked at, `3 fetches`.
        assert_eq!(view.read(cx).runs_describe(cx), vec!["run 1: Explored 3 fetches, ran 18 commands".to_string()]);
        assert!(!view.read(cx).fold_open(1, true), "and the line is shut, its chevron points right");
        for ix in 2..=22 {
            assert!(!shut.contains_key(&format!("chat-line-object-{ix}")), "the call {ix} is in the line: {:?}", keys(&shut));
        }
        assert!(!shut.contains_key("chat-said-1"), "the sentence of the agent's is in the line with the work around it");
        assert!(shut.contains_key("chat-said-23"), "the answer stays: {:?}", keys(&shut));
        // A press opens it, to the sentence and to every call.
        click_on(window, cx, "chat-fold-1");
        let open = settle(window, cx);
        assert!(view.read(cx).fold_open(1, true));
        assert!(open.contains_key("chat-said-1") && open.contains_key("chat-line-object-2") && open.contains_key("chat-line-object-22"), "a press opens it: {:?}", keys(&open));
        // And a second press shuts it again.
        click_on(window, cx, "chat-fold-1");
        let again = settle(window, cx);
        assert!(!again.contains_key("chat-line-object-2") && again.contains_key("chat-fold-1"), "{:?}", keys(&again));
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_the_session_has_not_yet_told_of_how_it_went_leaves_its_runs_as_they_were_and_the_end_of_it_shuts_them(cx: &mut TestAppContext) {
    // The program is up (`ready`) and has told what was said, and not yet that it was a session that was gone back to: nothing says that
    // the turn is over (it may be a turn that goes on), so the runs stay open; the word that comes shuts them in the one pass.
    let told = his_thread();
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        tall(window, cx);
        let before = frames_of(window, cx);
        assert!(!before.contains_key("chat-fold-1") && before.contains_key("chat-line-object-2"), "as it was: {:?}", keys(&before));
        terminal.update(cx, |terminal, cx| terminal.hears(&[resumed(24)], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let after = settle(window, cx);
        assert!(after.contains_key("chat-fold-1") && !after.contains_key("chat-line-object-2"), "shut once it is told: {:?}", keys(&after));
        // Mended to the new fact (b2488, Cursor's words): the fetches are one of the things that were looked at, `3 fetches`.
        assert_eq!(view.read(cx).runs_describe(cx), vec!["run 1: Explored 3 fetches, ran 18 commands".to_string()]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_session_that_is_still_loading_has_its_runs_shut_in_the_first_frame_that_shows_it(cx: &mut TestAppContext) {
    // While it loads the list is not shown (`States`), and nothing is set. The first frame after it is the end of the going back.
    let mut told = vec![Event::Hello { who: "dsh".into(), cwd: "/w".into(), ready: false, session: Some("old".into()) }];
    told.extend(his_thread());
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        tall(window, cx);
        let loading = frames_of(window, cx);
        assert!(!loading.contains_key("chat-line-object-2") && !loading.contains_key("chat-fold-1"), "the list is not shown while it loads: {:?}", keys(&loading));
        let up = Event::Hello { who: "dsh".into(), cwd: "/w".into(), ready: true, session: Some("old".into()) };
        terminal.update(cx, |terminal, cx| terminal.hears(&[up, resumed(24)], cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        let first = boxes_drawn();
        assert!(first.contains_key("chat-fold-1") && !first.contains_key("chat-line-object-2"), "the first frame that shows it has the line: {:?}", keys(&first));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_turn_lived_after_a_loaded_session_is_open_while_it_goes_on_and_a_line_when_it_ends(cx: &mut TestAppContext) {
    let mut told = his_thread();
    told.push(resumed(24));
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        tall(window, cx);
        let _ = frames_of(window, cx);
        // His next message and the agent at work: five calls, and a sentence after them.
        let mut live = vec![asked("and the prices?"), Event::Started];
        live.extend(calls(21, 5, "execute"));
        live.push(said("Reading the last of them."));
        terminal.update(cx, |terminal, cx| terminal.hears(&live, cx));
        view.update(cx, |view, cx| view.sync(cx));
        let going = settle(window, cx);
        // Items 24 to 30 are the new turn: his message, the five calls (25 to 29: the run is the line over item 25) and the sentence.
        assert!(going.contains_key("chat-fold-1") && !going.contains_key("chat-line-object-2"), "what was loaded stays a line: {:?}", keys(&going));
        assert!(going.contains_key("chat-fold-25") && going.contains_key("chat-line-object-26") && going.contains_key("chat-line-object-29"), "the turn that goes on is open: {:?}", keys(&going));
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 9 }], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let over = settle(window, cx);
        assert!(over.contains_key("chat-fold-1") && over.contains_key("chat-fold-25") && !over.contains_key("chat-line-object-26"), "its end shuts it, and the loaded line stays: {:?}", keys(&over));
        let runs = view.read(cx).runs_describe(cx);
        // Mended to the new fact (b2488, Cursor's words): the fetches are one of the things that were looked at, `3 fetches`.
        assert_eq!(runs.first().map(String::as_str), Some("run 1: Explored 3 fetches, ran 18 commands"), "{runs:?}");
        // Mended to the new fact (b2499): the line says what the turn did, and how long it took is the title of the stamp under its answer.
        assert!(runs.iter().any(|run| run.starts_with("run 25: Ran 5 commands")), "the turn that was lived says what it did: {runs:?}");
        assert!(!runs.iter().any(|run| run.contains("Worked for")), "and no line says the time of the turn: {runs:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_match_of_find_inside_a_loaded_run_opens_the_line_that_holds_it(cx: &mut TestAppContext) {
    let mut told = his_thread();
    told.push(resumed(24));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        tall(window, cx);
        let shut = frames_of(window, cx);
        assert!(shut.contains_key("chat-fold-1") && !shut.contains_key("chat-line-object-11"), "{:?}", keys(&shut));
        // "Run step 9" is the call with the id `t9`: item 5 + (9 - 3) of the work, 11.
        view.update(cx, |view, cx| view.find_update(true, cx, |find, items| {
            find.open(items);
            find.ask(items, "Run step 9");
        }));
        let found = settle(window, cx);
        assert!(view.read(cx).fold_open(1, true), "the line is open now");
        assert!(found.contains_key("chat-line-object-11"), "and the call that was found has its row in sight: {:?}", keys(&found));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_long_session_that_was_loaded_is_built_from_its_last_turns_with_every_run_that_is_built_a_line(cx: &mut TestAppContext) {
    // Sixty turns of seven items (and twelve things told): more than the first screen's worth (`chat_msgs::FIRST`), so only the last of
    // them have rows at first.
    let mut told = Vec::new();
    let mut id = 0;
    for turn in 0..60 {
        told.push(asked(&format!("task {turn}")));
        told.extend(calls(id, 5, "execute"));
        id += 5;
        told.push(said(&format!("answer {turn}")));
    }
    let count = told.len();
    assert_eq!(count, 60 * 12, "each of the five calls is told as begun and as ended");
    told.push(resumed(count));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        let boxes = settle(window, cx);
        let from = view.read(cx).from;
        assert!(from > 0, "only the last turns have rows at first: {from}");
        let lines = boxes.keys().filter(|name| name.starts_with("chat-fold-")).count();
        let tools = boxes.keys().filter(|name| name.starts_with("chat-line-object-")).count();
        assert!(lines > 0 && tools == 0, "every run that has rows is a line: {lines} lines, {tools} calls");
        let runs = view.read(cx).runs_describe(cx);
        assert_eq!(runs.len(), 60, "a line for each of the turns, built or not");
        assert!(view.read(cx).slots.iter().filter(|slot| matches!(slot.shown, Shown::Run(_))).all(|slot| slot.shut));
    })
    .unwrap();
}
