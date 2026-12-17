//! What the bar over a Manager's field does with the ask of a helper (`b180`, `build26_family_bar_buttons`): the offers of the ask are buttons
//! of the bar, the same as the Board's card of that ask has them, and a press is the Board's press (`Workspace::board_choose`), for a Thread
//! and for an agent in a Terminal alike. A pane that asks in words keeps its well. Real windows of GPUI's test platform: the Manager's Thread in
//! front, and its helpers in tabs behind it, each a Thread whose stand-in program tells what an agent tells when it asks leave to run a command,
//! or an agent in a Terminal whose screen shows what Claude Code draws (no program starts).
//!
//! The test that came first (the commit before the buttons) pinned the fault: a `yes` typed in the well under the row of a helper's permission
//! reached the window as `FamilyAnswer(pane, "yes")`, which types the words into the helper's program; the helper's Thread told its agent
//! nothing and its ask stayed open (a plain line in `cursio acp` is a message for the next turn, `Engine::said`). The bar has no well for that
//! ask now, so that test is mended to the new fact in `the_bar_gives_a_thread_that_asks_leave_its_offers_as_buttons_and_no_well_for_a_yes`.

use super::super::ask::{OPTION_MOST, ask_in_column};
use super::super::says::Asked;
use super::*;
use crate::chat::{AskKind, Detail, Event, Input};
use crate::chat_ui::{ChatEvent, ChatView};
use crate::wire::AgentState;
use crate::workspace::overview::answer_tests::told;
use crate::workspace::overview::trays::names_tests::{attach_seen_tab, pane_info, quiet_workspace, status_of};
use crate::workspace::popover_kit;
use crate::workspace::rail_agents::take_interrupted_bytes;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What Claude Code draws when it asks leave to run a command: Cursio reads the three offers off the screen (`menu::find`).
const DIALOG: &str = "\r\n Bash command\r\n\r\n   cargo test --release\r\n   Run the unit tests\r\n\r\n Do you want to proceed?\r\n \u{276f} 1. Yes\r\n   2. Yes, and don't ask again for cargo commands\r\n   3. No, and tell Claude what to do differently (esc)\r\n";
const OFFERS: [&str; 3] = ["Yes", "Yes, and don't ask again for cargo commands", "No, and tell Claude what to do differently (esc)"];

/// How a helper of the Manager stands in the window of a test.
#[derive(Clone, Copy)]
enum Helper {
    /// A Thread that asks leave to run `cargo test`, with the offers `Allow once`, `Allow always` and `Reject`.
    Thread,
    /// A Thread whose permission has an offer that says nothing of what it does (`Take a look first`) between two that do.
    ThreadWithAMaybe,
    /// An agent in a Terminal that asks, with the dialog of Claude Code on its screen.
    Terminal,
    /// An agent in a Terminal that says it waits, with no dialog on its screen: a question that needs words.
    Silent,
}

/// What the agent of a Thread tells when it asks leave to run a command and offers `offers`.
fn asks_with(offers: &[&str]) -> Vec<Event> {
    vec![
        Event::ToolBegan { id: "call-1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "cargo test".into(),
            details: vec![Detail::Output("$ cargo test --release".into())],
            offers: offers.iter().map(|offer| offer.to_string()).collect(),
            shape: crate::chat::Shape::default(),
        },
    ]
}

/// Writes `text` on the screen of the pane, as the program in it would.
fn draw(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, text: &str) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            let mut term = terminal.term.lock();
            Processor::<StdSyncHandler>::new().advance(&mut *term, text.as_bytes());
        })
    });
}

/// A window with the Manager's Thread in tab 0, in front, and a tab behind it for each of `helpers`, in the panes after the Manager's. Each
/// helper says it waits; a Thread has asked, and a Terminal agent's screen shows its dialog. What a Thread has written is kept by the whole
/// test process under its pane, so each test has panes of its own (`manager`).
fn window_with(cx: &mut TestAppContext, manager: PaneId, helpers: &[Helper]) -> Opened {
    let count = helpers.len() as PaneId;
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let lead = pane_info(manager, "claude", Some(status_of(AgentState::Working, "Working", "lead the family", manager as u64)));
        attach_seen_tab(&mut ws, &lead, Some("manager"), window, cx);
        ws.session.set_manager(manager, true);
        for at in 0..count {
            let pane = manager + 1 + at;
            let waits = pane_info(pane, "claude", Some(status_of(AgentState::Waiting, "Needs approval: Run cargo test", "Run the tests", pane as u64)));
            attach_seen_tab(&mut ws, &waits, Some(&format!("helper {at}")), window, cx);
            ws.session.set_parent_pane(pane, manager);
        }
        ws.active = 0;
        ws
    });
    let thread = |cx: &mut TestAppContext, pane: PaneId, offers: &[&str]| {
        let terminal = cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| {
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&told(pane), cx);
                if !offers.is_empty() {
                    terminal.hears(&asks_with(offers), cx);
                }
                cx.notify();
            })
        });
        cx.run_until_parked();
    };
    thread(cx, manager, &[]);
    for (at, helper) in helpers.iter().enumerate() {
        let pane = manager + 1 + at as PaneId;
        match helper {
            Helper::Thread => thread(cx, pane, &["Allow once", "Allow always", "Reject"]),
            Helper::ThreadWithAMaybe => thread(cx, pane, &["Allow once", "Take a look first", "Reject"]),
            Helper::Terminal => draw(cx, &opened.2, pane, DIALOG),
            Helper::Silent => {}
        }
    }
    ChatView::forget_told();
    // The bar of the helpers is the card of the chip `Agents` over the Manager's field (build125): a person opens it, and so does a test that looks into it, unless
    // the helper that asks has opened it already (fix177 t1: a press on the chip would shut it).
    popover_kit::open_chip(cx, opened.1, "chat-foot-chip-agents", "chat-family-card");
    opened
}

/// What the Manager's Thread said to the window of what was pressed in its bar: the words typed for a pane, and the offers pressed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Heard {
    typed: Vec<(u32, String)>,
    pressed: Vec<(u32, crate::family::Press)>,
}

/// Listens to the Manager's Thread for what its bar asks of the window.
fn listen_to_the_bar(cx: &mut TestAppContext, (_, _, workspace): &Opened, manager: PaneId) -> Rc<RefCell<Heard>> {
    let heard: Rc<RefCell<Heard>> = Rc::default();
    let log = heard.clone();
    let chat = cx.update(|cx| workspace.read(cx).panes[&manager].chat.clone().expect("the Manager's pane shows its Thread"));
    cx.update(|cx| {
        cx.subscribe(&chat, move |_, event: &ChatEvent, _| match event {
            ChatEvent::FamilyAnswer(pane, words) => log.borrow_mut().typed.push((*pane, words.clone())),
            ChatEvent::FamilyChoose(pane, press) => log.borrow_mut().pressed.push((*pane, press.clone())),
            _ => {}
        })
        .detach()
    });
    heard
}

/// The answers that the workspace said to the shell: the pane, the offer and the words it was drawn with.
type Said = Rc<RefCell<Vec<(PaneId, usize, String)>>>;

/// What the workspace said to the shell: the answers that a press of an offer of a Terminal agent's dialog made.
fn listen_to_the_shell(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Said, gpui_kit::Subscription) {
    let said = Rc::new(RefCell::new(Vec::new()));
    let log = said.clone();
    let subscription = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::BoardAnswer { pane, option, label } = event {
                log.borrow_mut().push((*pane, *option, label.clone()));
            }
        })
    });
    (said, subscription)
}

/// The buttons of the offers that the bar drew for `pane`, by the place of the offer.
fn buttons_of(cx: &mut TestAppContext, (_, handle, _): &Opened, pane: PaneId) -> Vec<(usize, [f32; 4])> {
    let prefix = format!("chat-family-choose-{pane}-");
    popover_kit::spots(cx, *handle, &prefix).into_iter().filter_map(|(name, at)| Some((name.strip_prefix(&prefix)?.parse().ok()?, at))).collect()
}

/// The controls of the bar that a script knows for `pane`, besides its buttons: the well and the button that sends what is written in it.
fn well_of(cx: &mut TestAppContext, (_, handle, _): &Opened, pane: PaneId) -> (bool, bool) {
    let spots = popover_kit::spots(cx, *handle, "chat-family-");
    (spots.contains_key(&format!("chat-family-field-{pane}")), spots.contains_key(&format!("chat-family-answer-{pane}")))
}

/// A click on the button of offer `at` of `pane`, as the mouse makes it.
fn press_in_the_bar(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, at: usize) {
    popover_kit::click(cx, opened.1, "chat-family-choose-", &format!("chat-family-choose-{pane}-{at}"));
}

#[gpui_kit::test]
fn the_bar_gives_a_thread_that_asks_leave_its_offers_as_buttons_and_no_well_for_a_yes(cx: &mut TestAppContext) {
    let manager = 1200;
    let opened = window_with(cx, manager, &[Helper::Thread]);
    let helper = manager + 1;
    let drawn = buttons_of(cx, &opened, helper);
    assert_eq!(drawn.iter().map(|(at, _)| *at).collect::<Vec<_>>(), [0, 1, 2], "one button for each offer of the ask");
    // They stand in the agent's order, side by side while they fit: each begins where the one before it ended.
    assert!(drawn.windows(2).all(|pair| pair[0].1[0] + pair[0].1[2] <= pair[1].1[0] + 0.5 && (pair[0].1[1] - pair[1].1[1]).abs() < 0.5), "{drawn:?}");
    assert_eq!(well_of(cx, &opened, helper), (false, false), "an ask that has offers has no place to write a yes in, and no Send");
}

/// One button of the bar, pressed: the Thread tells its agent the answer its own button tells (`sent`, the offer it names), once and nothing
/// else, with no word typed for the pane and the person kept where they were. The same three offers and the same answers as the Board's
/// (`trays_decide_tests`): Allow once is the offer 0, Allow always is the plain allow that keeps the allowance for the tool (the stand-in's
/// offers have no kind of their own for it), Reject is the offer 2.
fn the_thread_is_told(cx: &mut TestAppContext, manager: PaneId, at: usize, sent: usize, label: &str) {
    let opened = window_with(cx, manager, &[Helper::Thread]);
    let heard = listen_to_the_bar(cx, &opened, manager);
    press_in_the_bar(cx, &opened, manager + 1, at);
    assert_eq!(ChatView::said_so(), [Input::Answer { ask: 1, choice: Some(sent) }], "the Thread answered as its own button `{label}` does");
    let heard = heard.borrow();
    assert_eq!(heard.typed, [], "no word was typed for the pane");
    assert_eq!(heard.pressed.len(), 1, "one press: {:?}", heard.pressed);
    let press = &heard.pressed[0].1;
    assert_eq!((heard.pressed[0].0, press.option, press.label.as_str(), press.thread), (manager + 1, at, label, true));
    assert_eq!(opened.2.read_with(cx, |ws, _| ws.active), 0, "the press does not take the person to the helper's tab: it is no Open");
}

#[gpui_kit::test]
fn allow_once_pressed_in_the_bar_is_what_the_threads_own_allow_tells_its_agent(cx: &mut TestAppContext) {
    the_thread_is_told(cx, 1220, 0, 0, "Allow once");
}

#[gpui_kit::test]
fn always_allow_pressed_in_the_bar_is_what_the_threads_own_always_tells_its_agent(cx: &mut TestAppContext) {
    the_thread_is_told(cx, 1230, 1, 0, "Allow always");
}

#[gpui_kit::test]
fn reject_pressed_in_the_bar_is_what_the_threads_own_reject_tells_its_agent(cx: &mut TestAppContext) {
    the_thread_is_told(cx, 1240, 2, 2, "Reject");
}

#[gpui_kit::test]
fn a_press_in_the_bar_for_a_terminal_agents_dialog_is_one_event_for_the_shell_as_the_boards_is(cx: &mut TestAppContext) {
    let manager = 1260;
    let opened = window_with(cx, manager, &[Helper::Terminal]);
    let helper = manager + 1;
    let (said, _listening) = listen_to_the_shell(cx, &opened.2);
    let drawn = buttons_of(cx, &opened, helper);
    assert_eq!(drawn.iter().map(|(at, _)| *at).collect::<Vec<_>>(), [0, 1, 2], "one button for each offer of the dialog on the agent's screen");
    assert_eq!(well_of(cx, &opened, helper), (false, false));
    let heard = listen_to_the_bar(cx, &opened, manager);
    let _ = take_interrupted_bytes();
    press_in_the_bar(cx, &opened, helper, 1);
    assert_eq!(&*said.borrow(), &[(helper, 1, OFFERS[1].to_string())], "the same event that the card's press makes: the pane, the offer and the words it was drawn with");
    assert!(take_interrupted_bytes().is_empty(), "the workspace types nothing itself: the shell holds the answer and types it");
    assert!(ChatView::said_so().is_empty(), "and no Thread was told anything");
    assert_eq!(heard.borrow().typed, [], "no word was typed for the pane");
    assert_eq!(opened.2.read_with(cx, |ws, _| ws.active), 0, "the press does not take the person to the helper's tab");
}

#[gpui_kit::test]
fn an_offer_that_a_thread_cannot_take_from_the_bar_opens_its_tab_as_the_boards_does(cx: &mut TestAppContext) {
    // The Board's last arm (`board_choose`): an offer that says nothing of what it does cannot be pressed for a permission, and the press goes
    // to the tab. A press that did not go through it would tell nobody anything and leave the person where they were.
    let manager = 1280;
    let opened = window_with(cx, manager, &[Helper::ThreadWithAMaybe]);
    let helper = manager + 1;
    assert_eq!(buttons_of(cx, &opened, helper).len(), 3);
    press_in_the_bar(cx, &opened, helper, 1);
    assert_eq!(opened.2.read_with(cx, |ws, _| ws.active), 1, "the press took the person to the helper's tab");
    assert!(ChatView::said_so().is_empty(), "and nothing was told to its agent");
}

#[gpui_kit::test]
fn a_pane_that_asks_in_words_keeps_its_well_and_what_is_written_in_it_is_typed_as_it_was(cx: &mut TestAppContext) {
    let manager = 1300;
    let opened = window_with(cx, manager, &[Helper::Silent]);
    let helper = manager + 1;
    assert!(buttons_of(cx, &opened, helper).is_empty(), "no offers, no buttons");
    assert_eq!(well_of(cx, &opened, helper), (true, true), "the place to write the answer and the Send that sends it");
    let heard = listen_to_the_bar(cx, &opened, manager);
    popover_kit::click(cx, opened.1, "chat-family-", &format!("chat-family-field-{helper}"));
    opened
        .1
        .update(cx, |_, window, cx| {
            window.input("use the blue one", cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    popover_kit::click(cx, opened.1, "chat-family-", &format!("chat-family-answer-{helper}"));
    assert_eq!(heard.borrow().typed, [(helper, "use the blue one".to_string())], "the words go to the window for the pane's keyboard");
    assert_eq!(heard.borrow().pressed, [], "and nothing was pressed");
}

#[gpui_kit::test]
fn the_bar_has_the_offers_that_the_card_of_the_same_ask_has_in_the_agents_order(cx: &mut TestAppContext) {
    let manager = 1320;
    let opened = window_with(cx, manager, &[Helper::Thread, Helper::Terminal, Helper::Silent, Helper::ThreadWithAMaybe]);
    opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let bar = ws.chat_family(manager, cx);
        assert_eq!(bar.kids.len(), 4, "the Manager started four helpers");
        let mut with_offers = 0;
        for kin in &bar.kids {
            // What the card of the same pane has to press: nothing for an ask that only says that it waits (the card keeps its `Open`).
            let card = ws.card_ask_of(kin.pane, &agents, cx).filter(Asked::decides).map(|asked| (asked.options, asked.thread));
            let bar = kin.offers.as_ref().map(|offers| (offers.options().to_vec(), offers.press(0).is_some_and(|press| press.thread)));
            assert_eq!(bar, card, "{}: the same offers, in the same order, with the same cost of a yes and the same kind of ask", kin.name);
            with_offers += usize::from(bar.is_some());
        }
        assert_eq!(with_offers, 3, "the Thread, the Terminal agent with a dialog and the Thread with a maybe: the silent agent has none");
    });
}

#[test]
fn the_bars_rules_for_its_buttons_are_the_boards_rules_for_the_card() {
    assert_eq!(crate::family::OFFER_LETTERS, OPTION_MOST, "an offer is cut to as many letters in the bar as on the card");
    // The rule of the column: more than two offers and one with a long word. The Board decides it for `Asked`, the bar for `Offers`.
    for labels in [
        vec!["Allow once", "Always allow", "Reject"],
        vec!["Yes", "Yes, and don't ask again for cargo commands", "No"],
        vec!["Yes, and don't ask again for cargo commands", "No"],
        vec!["abcdefghijklmn", "a", "b"],
        vec!["abcdefghijklmno", "a", "b"],
        vec!["Один", "Два", "Очень длинное слово"],
        vec!["Yes"],
    ] {
        let options = crate::waiting::choices(&labels);
        let asked = Asked { body: Vec::new(), options: options.clone(), thread: true, number: Some(1) };
        let offers = crate::family::Offers::new(options, true).expect("offers");
        assert_eq!(offers.in_column(), ask_in_column(&asked), "{labels:?}");
    }
}
