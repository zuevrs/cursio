//! The card that says what a switch of agent ends (b2080) as a window draws it, and what its two buttons tell the window. The rule of what is asked and when it goes is in
//! `leaving.rs`; the switch itself, and the cases where it is not asked at all, are `workspace/leaving_switch_window_tests.rs`. No agent runs: the Thread is told what a
//! program would tell it, and the window is a Thread alone.

use super::*;
use crate::chat::Event;
use crate::running::{Left, StopState};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

type Seen = BTreeMap<String, (f32, f32, f32, f32)>;

fn program(pid: i32, name: &str, folder: Option<&str>, since: u64) -> Left {
    Left { pid, name: name.into(), folder: folder.map(str::to_string), since, tail: Vec::new(), stop: StopState::Running }
}

/// A Thread that has had a turn, and that its agent left `left` running after.
fn after_a_turn(left: Vec<Left>) -> Vec<Event> {
    vec![
        Event::User { text: "start the server".into(), queued: false, files: Vec::new() },
        Event::Said { text: "It is running.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
        Event::Running { items: left },
    ]
}

fn dev_server() -> Vec<Left> {
    vec![program(4101, "npm run dev", Some("/work/web"), 0), program(4102, "tsc --watch", None, 0)]
}

fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
}

/// The window asks the Thread before it goes on with Beta, as `Workspace::pick_agent_with` does.
fn asks(cx: &mut TestAppContext, view: &Entity<ChatView>, model: Option<&str>, from_tabs: bool) -> bool {
    cx.update(|cx| view.update(cx, |view, cx| view.ask_before_leaving("Beta", "beta", model, from_tabs, cx)))
}

fn redrawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        drawn_boxes(window, cx)
    })
    .expect("the window is open")
}

/// What the Thread told the window about a switch, as short words, in the order it told.
fn watch_leaves(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (Rc<RefCell<Vec<String>>>, impl Sized + use<>) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let kept = told.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::SwitchAnyway { id, model, from_tabs } = event {
                kept.borrow_mut().push(format!("{id} model={model:?} tabs={from_tabs}"));
            }
        })
    });
    (told, listening)
}

/// A switch that would end programs asks first: ONE card stands over the field in the place of the tray, names the programs (the folder and how long each has been
/// there beside it) and has `Keep Claude` and `Switch anyway`. It is the same at 860 points and at 360, with its buttons inside it.
#[gpui_kit::test]
fn a_switch_that_ends_programs_asks_first_with_one_card_in_the_place_of_the_tray(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, after_a_turn(dev_server()));
    let before = redrawn(cx, handle, &view);
    assert!(before.contains_key("chat-tray") && !before.contains_key("chat-leaving"), "the tray lists them, and no card: {:?}", before.keys().collect::<Vec<_>>());

    assert!(asks(cx, &view, None, false), "programs are left, so the card stands and the switch waits");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        for width in [860.0_f32, 360.0] {
            window.resize(gpui_kit::size(px(width), px(900.0)));
            window.bounds_changed(cx);
            let boxes = frames_of(window, cx);
            let names: Vec<&String> = boxes.keys().filter(|name| name.starts_with("chat-leaving") || name.starts_with("chat-tray")).collect();
            let (card, title, keep, go) = (boxes["chat-leaving"], boxes["chat-leaving-title"], boxes["chat-leaving-keep"], boxes["chat-leaving-switch"]);
            assert!(!boxes.contains_key("chat-tray"), "{width}: the card stands where the tray stood: {names:?}");
            assert!(boxes.contains_key("chat-leaving-program-0") && boxes.contains_key("chat-leaving-program-1"), "{width}: each program has a line: {names:?}");
            assert!(!boxes.contains_key("chat-leaving-program-2") && !boxes.contains_key("chat-leaving-more"), "{width}: two programs, two lines: {names:?}");
            assert!(card.0 >= -0.5 && card.0 + card.2 <= width + 0.5, "{width}: the card is inside the pane: {card:?}");
            for button in [keep, go] {
                assert!(button.0 >= card.0 - 0.5 && button.0 + button.2 <= card.0 + card.2 + 0.5, "{width}: the buttons are inside the card: {card:?} {button:?}");
                assert!(button.1 >= card.1 - 0.5 && button.1 + button.3 <= card.1 + card.3 + 0.5, "{width}: and not under or over it: {card:?} {button:?}");
            }
            assert!(keep.0 + keep.2 <= go.0 + 0.5, "{width}: `Keep` is before `Switch anyway`: {keep:?} {go:?}");
            assert!(title.1 >= card.1 - 0.5 && title.3 <= 64.0, "{width}: the title is at the top of the card, in a line or two: {card:?} {title:?}");
            if width > 800.0 {
                assert!(title.0 + title.2 <= keep.0 + 0.5, "{width}: wide, the words are at the left and the buttons at the right: {title:?} {keep:?}");
            }
        }
    })
    .unwrap();
}

/// Where nothing is left running there is no card and nothing is asked.
#[gpui_kit::test]
fn a_switch_with_nothing_left_running_is_not_asked(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, after_a_turn(Vec::new()));
    assert!(!asks(cx, &view, None, false), "nothing is left: the switch goes");
    let boxes = redrawn(cx, handle, &view);
    assert!(!boxes.keys().any(|name| name.starts_with("chat-leaving")), "{:?}", boxes.keys().collect::<Vec<_>>());
}

/// Four programs are three lines and `and 1 more`; the tray's own five are the card's too.
#[gpui_kit::test]
fn the_card_names_three_programs_and_says_how_many_more(cx: &mut TestAppContext) {
    let many: Vec<Left> = (0..4).map(|n| program(4200 + n, &format!("job {n}"), None, 10 + n as u64)).collect();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, after_a_turn(many));
    assert!(asks(cx, &view, None, false));
    let boxes = redrawn(cx, handle, &view);
    for n in 0..3 {
        assert!(boxes.contains_key(&format!("chat-leaving-program-{n}")), "line {n}: {:?}", boxes.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.contains_key("chat-leaving-program-3") && boxes.contains_key("chat-leaving-more"), "the fourth is `and 1 more`: {:?}", boxes.keys().collect::<Vec<_>>());
}

/// `Keep Claude` puts the card away and the tray comes back; the Thread forgets nothing it was not told, and asks again for the next switch.
#[gpui_kit::test]
fn keep_puts_the_card_away_and_the_tray_back_and_the_next_switch_asks_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, after_a_turn(dev_server()));
    let (told, _listening) = watch_leaves(&view, cx);
    assert!(asks(cx, &view, None, false));
    assert!(redrawn(cx, handle, &view).contains_key("chat-leaving"));

    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-leaving-keep")).unwrap();
    let after = redrawn(cx, handle, &view);
    assert!(!after.keys().any(|name| name.starts_with("chat-leaving")), "the card is gone: {:?}", after.keys().collect::<Vec<_>>());
    assert!(after.contains_key("chat-tray"), "and the tray is back");
    assert!(told.borrow().is_empty(), "nothing was told to the window: {:?}", told.borrow());
    assert!(asks(cx, &view, None, false), "the next switch is asked as the first was");
}

/// `Switch anyway` tells the window the switch that was asked for, exactly as it was asked, and lets that one switch by when it comes back through the door; the one
/// after it is asked again, and so is one of another agent.
#[gpui_kit::test]
fn switch_anyway_tells_the_window_the_switch_it_asked_for_and_lets_that_one_by(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, after_a_turn(dev_server()));
    let (told, _listening) = watch_leaves(&view, cx);
    assert!(asks(cx, &view, Some("gpt-6.1-mini"), true));
    redrawn(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-leaving-switch")).unwrap();
    assert_eq!(told.borrow().as_slice(), ["beta model=Some(\"gpt-6.1-mini\") tabs=true"], "the same switch, with its model and its door");
    assert!(!redrawn(cx, handle, &view).keys().any(|name| name.starts_with("chat-leaving")), "the card is not drawn while the switch is on its way");

    assert!(!asks(cx, &view, Some("gpt-6.1-mini"), true), "the switch that was allowed comes back and goes by");
    assert!(asks(cx, &view, Some("gpt-6.1-mini"), true), "and the leave was for that one: the next is asked");

    // A leave is for the very switch that was asked: another way of asking, or another agent, is asked.
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-leaving-switch")).unwrap();
    assert!(asks(cx, &view, None, false), "the same agent through another door is asked");
    assert_eq!(told.borrow().len(), 2);
}

/// The window says it has answered the press, whatever came of it: the leave does not stay for a later switch.
#[gpui_kit::test]
fn a_leave_that_came_to_nothing_does_not_stay_for_a_later_switch(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, after_a_turn(dev_server()));
    let (_told, _listening) = watch_leaves(&view, cx);
    assert!(asks(cx, &view, None, false));
    redrawn(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-leaving-switch")).unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.leaving_answered(cx)));
    assert!(asks(cx, &view, None, false), "the press was answered with a refusal: a later switch is asked");
}

/// The card has no ground when nothing is left running, when a turn runs and when a question of the agent's has the place over the field; it comes back when the ground does
/// and the switch is asked again.
#[gpui_kit::test]
fn the_card_goes_when_nothing_is_left_or_a_turn_runs(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, after_a_turn(dev_server()));
    assert!(asks(cx, &view, None, false));
    assert!(redrawn(cx, handle, &view).contains_key("chat-leaving"));

    hear(cx, &terminal, &view, vec![Event::Running { items: Vec::new() }]);
    assert!(!redrawn(cx, handle, &view).keys().any(|name| name.starts_with("chat-leaving")), "the programs ended by themselves: nothing to ask about");
    assert!(!asks(cx, &view, None, false), "and a switch is not asked");

    hear(cx, &terminal, &view, vec![Event::Running { items: dev_server() }]);
    assert!(asks(cx, &view, None, false));
    assert!(redrawn(cx, handle, &view).contains_key("chat-leaving"));
    hear(cx, &terminal, &view, vec![Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: None, secs: 1 }]);
    assert!(!redrawn(cx, handle, &view).keys().any(|name| name.starts_with("chat-leaving")), "a turn at work: the switch is refused by the window, and the card is not left standing");
}
