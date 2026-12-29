//! A conversation that stands still while its Thread is out of sight says so on the tab of the Thread, and a press on the mark takes the person back to it (`workspace/tab_call.rs`): to the tab and
//! the pane, with the conversation as paused as it was and the microphone as shut, until the person asks in the strip for it to go on. The engine is the real one with stand-ins for the microphone,
//! the voice and the clock; the tabs are drawn and pressed through the window's own input path. The marks of each list, the folded chips, a pane that is moved and a float that is put away are held,
//! with a stand-in for the conversation, in `workspace/tab_call_tests.rs`.

use super::*;
use crate::config::TabsLayout;
use gpui_kit::test::TestWindowExt as _;

/// The prefix of the names that a mark has in the list of tabs of this layout.
fn prefix_of(layout: TabsLayout) -> &'static str {
    match layout {
        TabsLayout::Vertical => "side-call-",
        _ => "tab-call-",
    }
}

/// The tabs along the top, or in the list at the side.
fn lay_out(s: &Scene, cx: &mut TestAppContext, layout: TabsLayout) {
    ask(cx, &s.o, move |shell, _, cx| shell.local().update(cx, |workspace, cx| workspace.tabs_in_for_test(layout, cx)));
}

/// The names of the marks that a frame draws, of those that start with `prefix`.
fn marks(s: &Scene, cx: &mut TestAppContext, prefix: &str) -> Vec<String> {
    for _ in 0..4 {
        s.o.handle
            .update(cx, |_, window, cx| {
                window.render_frame(cx);
                crate::probe::forget_named(prefix);
                window.render_frame(cx);
            })
            .expect("the window is open");
        let names: Vec<String> =
            crate::probe::all().lines().filter_map(|line| line.split_once(": ").map(|(name, _)| name.to_string())).filter(|name| name.starts_with(prefix)).collect();
        if !names.is_empty() {
            return names;
        }
    }
    Vec::new()
}

/// A press on the middle of the control of this name, down and up, through the window's own input path.
fn press_on(s: &Scene, cx: &mut TestAppContext, name: &str) {
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn:\n{}", crate::probe::all()));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    s.o.handle
        .update(cx, |_, window, cx| {
            use gpui_kit::InputEvent as _;
            window.dispatch_event(
                gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
                cx,
            );
            window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    cx.run_until_parked();
}

fn in_front(s: &Scene, cx: &mut TestAppContext, pane: PaneId) -> bool {
    s.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).voice_pane_in_front(pane))
}

/// The person pauses before leaving, so the tab keeps its return mark.
fn left_behind(cx: &mut TestAppContext, who: &str, layout: TabsLayout) -> Scene {
    let s = scene(cx, who, true);
    s.thread(cx, OTHER);
    lay_out(&s, cx, layout);
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    let id = s.mic.borrow().last();
    // A tab switch alone now keeps a live call on the floating controls.
    s.press(cx, 1100, CallPanelEvent::Pause);
    s.go_to(cx, OTHER);
    s.at(cx, 1200);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Person), "it stands still while its Thread is not in front");
    assert!(s.mic.borrow().cancelled.contains(&id), "and lets go of the microphone");
    s
}

fn left_and_back(cx: &mut TestAppContext, layout: TabsLayout) {
    let prefix = prefix_of(layout);
    let s = left_behind(cx, "Codex", layout);
    let named = marks(&s, cx, prefix);
    assert_eq!(named.len(), 1, "one tab says it: {named:?}");
    press_on(&s, cx, &named[0]);
    assert!(in_front(&s, cx, PANE), "the tab, the pane and the Thread of the conversation are in front");
    assert_eq!(s.seat_is(cx), Some(PANE));
    assert!(s.strip_in(cx, PANE).is_some(), "the strip of the conversation is where the person is");
    s.at(cx, 1400);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Person), "coming back is no asking to listen: it does not go on by itself");
    assert_eq!(s.mic.borrow().opened.len(), 1, "the microphone was not opened again");
    assert!(marks(&s, cx, prefix).is_empty(), "the Thread is in sight, and the strip is what says it waits");
    // What goes on is the person's, in the strip.
    s.press(cx, 1500, CallPanelEvent::Resume);
    s.at(cx, 1700);
    assert_eq!(s.phase(cx), Phase::Listening, "they asked for it");
    assert_eq!(s.mic.borrow().opened.len(), 2);
}

#[gpui_kit::test]
fn the_tab_of_a_thread_that_was_left_says_its_conversation_waits_and_a_press_on_the_mark_goes_back_with_the_microphone_shut_along_the_strip(cx: &mut TestAppContext) {
    left_and_back(cx, TabsLayout::Horizontal);
}

#[gpui_kit::test]
fn the_row_of_a_thread_that_was_left_says_its_conversation_waits_and_a_press_on_the_mark_goes_back_with_the_microphone_shut_in_the_list(cx: &mut TestAppContext) {
    left_and_back(cx, TabsLayout::Vertical);
}

fn paused_by_the_person(cx: &mut TestAppContext, layout: TabsLayout) {
    let prefix = prefix_of(layout);
    let s = scene(cx, "Claude Code", true);
    s.thread(cx, OTHER);
    lay_out(&s, cx, layout);
    s.begin(cx, false);
    s.press(cx, 400, CallPanelEvent::Pause);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Person));
    assert!(marks(&s, cx, prefix).is_empty(), "its strip is in front and says it");
    s.go_to(cx, OTHER);
    s.at(cx, 800);
    assert_eq!(marks(&s, cx, prefix).len(), 1, "the strip cannot be seen, so the tab says it");
    s.go_to(cx, PANE);
    s.at(cx, 1200);
    assert!(marks(&s, cx, prefix).is_empty());
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Person), "it is as the person left it");
}

#[gpui_kit::test]
fn a_conversation_that_the_person_paused_marks_its_tab_only_while_its_thread_is_out_of_sight_along_the_strip(cx: &mut TestAppContext) {
    paused_by_the_person(cx, TabsLayout::Horizontal);
}

#[gpui_kit::test]
fn a_conversation_that_the_person_paused_marks_its_row_only_while_its_thread_is_out_of_sight_in_the_list(cx: &mut TestAppContext) {
    paused_by_the_person(cx, TabsLayout::Vertical);
}

#[gpui_kit::test]
fn a_conversation_that_is_over_leaves_no_mark(cx: &mut TestAppContext) {
    let s = left_behind(cx, "Claude Code", TabsLayout::Horizontal);
    assert_eq!(marks(&s, cx, "tab-call-").len(), 1);
    s.press(cx, 1500, CallPanelEvent::End);
    s.at(cx, 1600);
    assert!(marks(&s, cx, "tab-call-").is_empty(), "a conversation that was ended waits for nobody");
}

#[gpui_kit::test]
fn a_thread_that_is_closed_ends_the_conversation_and_its_mark_goes_with_it(cx: &mut TestAppContext) {
    let s = left_behind(cx, "Codex", TabsLayout::Vertical);
    assert_eq!(marks(&s, cx, "side-call-").len(), 1);
    ask(cx, &s.o, |shell, window, cx| shell.local().update(cx, |workspace, cx| workspace.close_pane_of_test(PANE, window, cx)));
    s.at(cx, 1400);
    assert!(matches!(s.phase(cx), Phase::Ended(End::ThreadClosed)), "{:?}", s.phase(cx));
    assert!(marks(&s, cx, "side-call-").is_empty(), "nothing says that a conversation waits in a Thread that is gone");
    assert_eq!(s.mic.borrow().opened.len(), 1, "and the microphone stayed as it was");
}

fn replaced_agent(cx: &mut TestAppContext, layout: TabsLayout) {
    let prefix = prefix_of(layout);
    let s = scene(cx, "Claude Code", true);
    s.thread(cx, OTHER);
    lay_out(&s, cx, layout);
    s.begin(cx, false);
    // The pane keeps its number and holds another agent now: what the conversation began with is not there, as when the account it ran on is another.
    s.agent_says(cx, PANE, vec![Event::Reset, hello("Codex", 5000 + s.number)]);
    s.at(cx, 600);
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Target)), "it stands still: {:?}", s.phase(cx));
    s.go_to(cx, OTHER);
    s.at(cx, 800);
    let named = marks(&s, cx, prefix);
    assert_eq!(named.len(), 1, "the tab says it waits: {named:?}");
    press_on(&s, cx, &named[0]);
    assert!(in_front(&s, cx, PANE), "the Thread is where the person is, so that they can see why and end it");
    s.press(cx, 1500, CallPanelEvent::Resume);
    s.at(cx, 1700);
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Target)), "going back did not make it the conversation of the new agent: {:?}", s.phase(cx));
    assert!(s.mic.borrow().opened.is_empty(), "the microphone was never opened");
    assert_eq!(s.seat_is(cx), Some(PANE));
}

#[gpui_kit::test]
fn a_thread_whose_agent_was_replaced_is_gone_back_to_and_the_conversation_stays_paused_and_shut_along_the_strip(cx: &mut TestAppContext) {
    replaced_agent(cx, TabsLayout::Horizontal);
}

#[gpui_kit::test]
fn a_thread_whose_agent_was_replaced_is_gone_back_to_and_the_conversation_stays_paused_and_shut_in_the_list(cx: &mut TestAppContext) {
    replaced_agent(cx, TabsLayout::Vertical);
}
