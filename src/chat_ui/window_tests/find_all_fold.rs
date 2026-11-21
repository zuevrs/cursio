//! The Find opens what holds the match it looks at (`build155_thread_holds_from_tern`, C2; Tern 0.9.11 counted a match in a collapsed result and
//! showed none). A call's card shows the first lines of what it printed and a way to `Show all 40 lines`; the Find reads all of them, and opened
//! the row for a match (`found_open`) but not that way, so a match that stood after the first lines was counted, the row was lit and the card
//! had no match in it. The card now opens to the whole while it is the match and its words are only there, and goes back when the Find goes on
//! or is shut. A match that the card shows at rest is not reason to open more.

use super::thought_line::{Drawn, a_second, at_rest, message};
use super::*;
use crate::acp::Detail;
use crate::chat::How;
use crate::widgets;

/// A read of a file, `lines` numbered lines of it, with `needle` in the one at `at`.
fn read_of(lines: usize, at: usize, needle: &str) -> Vec<Event> {
    let numbered: Vec<Detail> =
        (1..=lines).map(|n| Detail::Output(if n == at { format!("{n}\tlet x = {needle};") } else { format!("{n}\tline {n} of the file") })).collect();
    vec![
        message("read it"),
        Event::ToolBegan { id: "read".into(), title: "Read src/main.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "read".into(), title: "Read src/main.rs".into(), ok: true, details: numbered, stopped: false },
        Event::Said { text: "That is the file.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// The find asked for `words`, over the items of the Thread, and a second drawn after it: what each frame drew, the last one's boxes.
fn found(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, words: &str) -> Drawn {
    let items = terminal.read(cx).chat().unwrap().items.clone();
    view.update(cx, |view, cx| {
        view.find.open(&items);
        view.find.ask(&items, words);
        cx.notify();
    });
    a_second(window, cx);
    frames_of(window, cx)
}

#[gpui_kit::test]
fn find_opens_a_collapsed_result_that_holds_the_match(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // The tool is item 1. Line 30 of 40 is past what its card shows at rest (the first twelve lines).
    let (_guard, handle, terminal, view) = chat_window(cx, true, read_of(40, 30, "needle_word"));
    cx.update_window(handle, |_, window, cx| {
        let shut = at_rest(window, cx);
        assert!(shut.contains_key("chat-tool-1") && !shut.contains_key("chat-tool-body-1"), "the row is shut at rest: {:?}", shut.keys().collect::<Vec<_>>());

        let lit = found(window, cx, &terminal, &view, "needle_word");
        assert_eq!(view.read(cx).find.item(), Some(1), "the Find reads what the call printed, all of it");
        assert!(lit.contains_key("chat-tool-body-1"), "the row that holds the match is open: {:?}", lit.keys().collect::<Vec<_>>());
        assert!(lit.contains_key("chat-tool-less-1") && !lit.contains_key("chat-tool-all-1"), "and open to all of it, since line 30 is not in the first twelve: {:?}", lit.keys().collect::<Vec<_>>());

        view.update(cx, |view, cx| {
            view.find.close();
            cx.notify();
        });
        a_second(window, cx);
        let gone = frames_of(window, cx);
        assert!(!gone.contains_key("chat-tool-body-1") && !gone.contains_key("chat-tool-less-1"), "the Find shut, the row goes back: {:?}", gone.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_match_that_the_card_shows_at_rest_is_no_reason_to_open_all_of_it(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, read_of(40, 3, "needle_word"));
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let lit = found(window, cx, &terminal, &view, "needle_word");
        assert!(lit.contains_key("chat-tool-body-1"), "the row that holds the match is open: {:?}", lit.keys().collect::<Vec<_>>());
        assert!(lit.contains_key("chat-tool-all-1") && !lit.contains_key("chat-tool-less-1"), "the match is in the first lines, which are shown: the way to all of it is still the way: {:?}", lit.keys().collect::<Vec<_>>());
        // The title is read too: a match in what the row says is no deep one either.
        let titled = found(window, cx, &terminal, &view, "src/main.rs");
        assert!(titled.contains_key("chat-tool-all-1") && !titled.contains_key("chat-tool-less-1"), "{:?}", titled.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[test]
fn a_match_is_deep_when_only_the_lines_past_the_cut_say_it() {
    use crate::chat::{Item, Tool, ToolState};
    let call = |lines: Vec<&str>, whole: Vec<&str>| Item::Tool(Tool {
        id: "t".into(),
        title: "Read src/main.rs".into(),
        kind: "read".into(),
        state: ToolState::Done,
        details: lines.into_iter().map(|line| Detail::Output(line.to_string())).collect(),
        whole: whole.into_iter().map(|line| Detail::Output(line.to_string())).collect(),
        parent: None,
        agent: None,
        args: Some("path: src/main.rs".into()),
        purpose: None,
    });
    let items = [call(vec!["one", "two", "three", "four needle"], vec!["one", "two", "three", "four needle", "five", "six needle too"])];
    let Item::Tool(tool) = &items[0] else { unreachable!() };
    let mut find = super::super::find::Find::default();
    find.open(&items);
    find.ask(&items, "needle");
    assert_eq!(find.item(), Some(0));
    assert!(!find.is_deep(0, tool, 4), "line four is among the four shown");
    assert!(find.is_deep(0, tool, 3), "and not among the first three");
    // A word that only the whole print holds, and that the first lines of the details do not, is deep for any cut.
    find.ask(&items, "six needle");
    assert!(find.is_deep(0, tool, 4), "six needle too is only in what was printed past the details");
    // What the call is called and what it was given are shown at any cut.
    find.ask(&items, "main.rs");
    assert!(!find.is_deep(0, tool, 0), "the title says it");
    find.ask(&items, "path: src");
    assert!(!find.is_deep(0, tool, 0), "what it was given says it");
    // It is asked of the match that is looked at, and only of it.
    assert!(!find.is_deep(1, tool, 0));
    find.close();
    assert!(!find.is_deep(0, tool, 0), "a shut Find looks at nothing");
}
