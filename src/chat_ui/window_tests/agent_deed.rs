//! The agent that a call of one agent to another is for is named in the row of the call (`Started a worker` `Ada`), and the name is a button that asks the window for the agent's pane while the
//! pane is in the window (`ChatEvent::FamilyOpen`, the door that every other name of a helper is); where the pane is gone, or the call made none, it is the words alone. The window says which panes it
//! has (`ChatView::set_pane_source`), and a window that does not say has none. What the row says without a window is `tests/agent_deed_row.rs` and `chat_tools/deed_tests.rs`.

use super::report_row::{listen, press};
use super::*;
use crate::chat::How;

/// A call that began and ended, as the agent said it, with the lines that it printed.
fn call(id: &str, title: &str, args: &str, printed: &[&str]) -> Vec<Event> {
    vec![
        Event::ToolBegan { id: id.into(), title: title.into(), kind: "other".into(), parent: None, agent: None, args: Some(args.to_string()) },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: printed.iter().map(|line| Detail::Output((*line).into())).collect(), stopped: false },
    ]
}

/// Where a call sits among the items of the Thread.
fn place_of(terminal: &Entity<Terminal>, cx: &App, id: &str) -> usize {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items.iter().position(|item| matches!(item, Item::Tool(tool) if tool.id == id)).unwrap_or_else(|| panic!("{id} is an item of the Thread"))
}

#[gpui_kit::test]
fn the_name_of_the_agent_that_a_call_is_for_opens_its_pane_while_the_pane_is_there_and_is_words_when_it_is_gone(cx: &mut TestAppContext) {
    // The run that is opened below comes by a move that is read from the clock, and a press lands where a row was drawn in the frame before: the clock is the test's own, and the move is ended by hand.
    let _clock = crate::widgets::step_clock_in_test();
    // A start of Ada that printed its pane (2), a prompt to pane 2, a stop of pane 7 that is no longer in the window, and a start that printed no pane.
    let mut said = vec![Event::User { text: "start the helper".into(), queued: false, files: Vec::new() }];
    said.extend(call("start", "mcp__cursio__agent_start", "name: Ada, prompt: Fix the parser", &["2"]));
    said.extend(call("tell", "mcp__cursio__agent_prompt", "pane: 2, prompt: Run the tests", &[]));
    said.extend(call("stop", "mcp__cursio__agent_stop", "pane: 7", &[]));
    said.extend(call("lost", "mcp__cursio__agent_start", "name: Bob, prompt: Hello", &["could not start"]));
    said.push(Event::Said { text: "Done.".into(), fresh: true });
    said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let (opened, _listening) = listen(cx, &view);
    let name = |cx: &mut TestAppContext, id: &str| format!("chat-line-who-{}", cx.update(|cx| place_of(&terminal, cx, id)));
    let (start, tell, stop, lost) = (name(cx, "start"), name(cx, "tell"), name(cx, "stop"), name(cx, "lost"));
    cx.update_window(handle, |_, window, cx| {
        // The run of work is open, as a person has opened it.
        view.update(cx, |view, cx| {
            view.folds.insert(1, true);
            cx.notify();
        });
        let boxes = drawn_at(window, cx, 860.0);
        for name in [&start, &tell, &stop, &lost] {
            assert!(boxes.contains_key(name), "{name} is drawn: {:?}", boxes.keys().filter(|key| key.starts_with("chat-line-")).collect::<Vec<_>>());
        }
    })
    .unwrap();
    crate::widgets::advance_clock(Duration::from_secs(2));
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
    })
    .unwrap();
    // The window has not said how to ask which panes it has: every name is words, and a press on one is a press on its row.
    press(cx, handle, &start);
    assert!(opened.borrow().is_empty(), "no source of panes, no button: {:?}", opened.borrow());
    // The window has pane 2, and not pane 7.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.set_pane_source(std::rc::Rc::new(|_, pane| pane == 2));
            cx.notify();
        });
        window.render_frame(cx);
    })
    .unwrap();
    press(cx, handle, &start);
    assert_eq!(*opened.borrow(), [2], "the name of the agent that a start made asks for its pane");
    press(cx, handle, &tell);
    assert_eq!(*opened.borrow(), [2, 2], "so does the pane that a prompt was sent to");
    press(cx, handle, &stop);
    assert_eq!(*opened.borrow(), [2, 2], "a pane that is gone is asked for by nobody");
    press(cx, handle, &lost);
    assert_eq!(*opened.borrow(), [2, 2], "a start that made no pane has none to ask for");
}
