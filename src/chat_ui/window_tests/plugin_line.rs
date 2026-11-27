//! The line that a plugin puts under the field of a Thread (`composer.line`, b2607), in a window of GPUI's test context through the real frame loop: it stands in the strip under the card once
//! something has been said in the Thread and never in the empty one, a press on a line that has a command asks the window to run it and sends nothing, a line with no command is only said,
//! and the lines are in the order they were given and go when they are taken away. What a window makes of a plugin's data is `workspace::plugin_lines_menu_tests`; here the Thread is TOLD the
//! lines by hand, as the window tells it. No agent runs and no plugin does.

use super::composer_row_window::click;
use super::message_time::{Boxes, at, boxes, pass, said, size_to, tell, user};
use super::*;
use crate::chat::{Event, How};
use crate::chat_ui::PluginLine;
use std::cell::RefCell;
use std::rc::Rc;

fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

fn line(plugin: &str, words: &str, command: Option<&str>) -> PluginLine {
    PluginLine {
        plugin: plugin.into(),
        plugin_name: plugin.to_uppercase(),
        words: words.into(),
        tip: words.into(),
        icon: None,
        look: crate::rail::Look::Idle,
        command: command.map(str::to_string),
    }
}

/// A Thread in a window 860 wide whose view is past its first moments and in which nothing has been said yet.
fn empty_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, vec![hello()]);
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    (guard, handle, terminal, view)
}

/// The same Thread once one turn was lived in it: the person asked, the agent worked, and the turn ended.
fn after_a_turn(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = empty_thread(cx);
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), Event::Started]);
    pass(cx, handle, &view, 1_000);
    tell(cx, handle, &terminal, &view, vec![said("It is fixed."), done()]);
    pass(cx, handle, &view, 1_000);
    (guard, handle, terminal, view)
}

fn lines_given(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, lines: Vec<PluginLine>) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_plugin_lines(lines, cx)));
    pass(cx, handle, view, 100);
}

fn drawn_lines(found: &Boxes) -> Vec<String> {
    found.keys().filter(|name| name.starts_with("chat-plugin-line-")).cloned().collect()
}

/// What the Thread tells the window of a press on a plugin's button or line: the plugin and its command.
fn listening(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<RefCell<Vec<(String, String)>>> {
    let heard = Rc::new(RefCell::new(Vec::<(String, String)>::new()));
    let listening = heard.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PluginAction { plugin, action } = event {
                listening.borrow_mut().push((plugin.clone(), action.clone()));
            }
        })
        .detach()
    });
    heard
}

#[gpui_kit::test]
fn a_line_stands_under_the_card_of_a_thread_that_has_had_something_said_in_it_and_never_in_the_empty_one(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = empty_thread(cx);
    lines_given(cx, handle, &view, vec![line("demo", "3 ahead", None)]);
    let found = boxes(cx, handle);
    assert_eq!(drawn_lines(&found), Vec::<String>::new(), "the field stands alone in the empty Thread: {:?}", found.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    tell(cx, handle, &terminal, &view, vec![user("fix the build"), Event::Started]);
    pass(cx, handle, &view, 1_000);
    tell(cx, handle, &terminal, &view, vec![said("It is fixed."), done()]);
    pass(cx, handle, &view, 1_000);
    let found = boxes(cx, handle);
    let (line, field) = (at(&found, "chat-plugin-line-demo"), at(&found, "chat-field"));
    assert!(line.1 >= field.1 + field.3, "under the card, not in it: {line:?} under {field:?}");
    assert!(line.2 > 20.0 && line.3 > 10.0, "it has a box: {line:?}");
    let pane = at(&found, "chat-footer-bar");
    assert!(line.0 >= pane.0 - 0.5 && line.0 + line.2 <= pane.0 + pane.2 + 0.5, "and it is in the strip: {line:?} in {pane:?}");
}

#[gpui_kit::test]
fn a_press_on_a_line_with_a_command_asks_the_window_to_run_it_and_sends_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = after_a_turn(cx);
    let heard = listening(cx, &view);
    lines_given(cx, handle, &view, vec![line("demo", "3 ahead", Some("sync"))]);
    let before = cx.update(|cx| terminal.read(cx).chat().unwrap().items.len());
    // What the person has said in this Thread so far (the turn that `after_a_turn` lived): a press on the line adds nothing to it.
    let said_before = cx.update(|cx| view.read(cx).recall.said.clone());
    assert!(!said_before.is_empty(), "the turn that was lived is what has been said");
    click(cx, handle, "chat-plugin-line-demo");
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), [("demo".to_string(), "sync".to_string())], "the press is told to the window, which runs the plugin's command for the pane");
    cx.update(|cx| {
        let chat = view.read(cx);
        assert_eq!(chat.draft(cx), "", "nothing in the field");
        assert_eq!(chat.recall.said, said_before, "nothing was sent");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), before, "and the conversation is as it was");
    });
}

#[gpui_kit::test]
fn a_line_with_no_command_is_only_said_and_a_press_on_it_asks_nothing(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = after_a_turn(cx);
    let heard = listening(cx, &view);
    lines_given(cx, handle, &view, vec![line("demo", "all quiet", None)]);
    assert_eq!(drawn_lines(&boxes(cx, handle)), ["chat-plugin-line-demo"], "it is drawn");
    click(cx, handle, "chat-plugin-line-demo");
    cx.run_until_parked();
    assert!(heard.borrow().is_empty(), "words that run nothing: {:?}", heard.borrow());
}

#[gpui_kit::test]
fn the_lines_of_plugins_stand_in_the_order_they_were_given_and_one_taken_away_leaves_no_box(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = after_a_turn(cx);
    lines_given(cx, handle, &view, vec![line("one", "first", None), line("two", "second", Some("go"))]);
    let found = boxes(cx, handle);
    let (one, two) = (at(&found, "chat-plugin-line-one"), at(&found, "chat-plugin-line-two"));
    assert!(one.0 + one.2 <= two.0 + 0.5, "side by side, in the order of the plugins: {one:?} {two:?}");
    assert!((one.1 - two.1).abs() < 0.5, "on one line: {one:?} {two:?}");
    // The first plugin takes its line away: the second stays, and the first has no box for a script to find.
    lines_given(cx, handle, &view, vec![line("two", "second", Some("go"))]);
    assert_eq!(drawn_lines(&boxes(cx, handle)), ["chat-plugin-line-two"]);
    // Words that changed are the new words in the same place.
    let before = at(&boxes(cx, handle), "chat-plugin-line-two");
    lines_given(cx, handle, &view, vec![line("two", "second, longer than before", Some("go"))]);
    let after = at(&boxes(cx, handle), "chat-plugin-line-two");
    assert!(after.2 > before.2 && (after.0 - before.0).abs() < 0.5 && (after.1 - before.1).abs() < 0.5, "{before:?} then {after:?}");
    lines_given(cx, handle, &view, Vec::new());
    let found = boxes(cx, handle);
    assert_eq!(drawn_lines(&found), Vec::<String>::new(), "none left");
    assert!(!found.contains_key("chat-footer-bar"), "and the strip itself is not left behind with nothing in it");
}

#[gpui_kit::test]
fn a_line_longer_than_the_strip_is_cut_inside_it_in_a_wide_pane_and_in_a_narrow_one(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = after_a_turn(cx);
    let words = "a line that goes on and on and on and on and on and on and on and on and on and on and on and on and on";
    lines_given(cx, handle, &view, vec![line("demo", words, Some("go")), line("other", words, None)]);
    for width in [860.0f32, 520.0, 360.0, 300.0] {
        size_to(cx, handle, width, 760.0);
        pass(cx, handle, &view, 300);
        let found = boxes(cx, handle);
        let strip = at(&found, "chat-footer-bar");
        for name in drawn_lines(&found) {
            let line = at(&found, &name);
            assert!(line.0 >= strip.0 - 0.5 && line.0 + line.2 <= strip.0 + strip.2 + 0.5, "{width}: {name} {line:?} is cut inside the strip {strip:?}");
        }
        assert!(found.contains_key("chat-plugin-line-demo"), "{width}: the first plugin's line is there: {:?}", drawn_lines(&found));
    }
}
