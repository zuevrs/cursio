//! The chip over the field of an empty Thread that says where its work runs (`isolation`, `design27_new_task_as_a_chip`): where it is drawn and where it
//! is not, what its menu has and what a press of a row asks of the window.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::{click_named, Boxes};
use super::menus_and_slash::slash_window;
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use std::cell::RefCell;
use std::rc::Rc;

pub(super) fn drawn(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

fn hello(cwd: &str) -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: cwd.into(), ready: true, session: Some("s1".into()) }
}

fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()))
}

/// What the window would say of a folder that can make a worktree, with the branch chosen as `worktree` says.
pub(super) fn a_project(worktree: bool) -> Isolation {
    Isolation {
        project: "alpha".into(),
        worktree,
        bases: vec!["main".into(), "feature/room".into()],
        base: 0,
        existing: false,
        branches: Vec::new(),
        branch: 0,
        making: None,
        kept_in: Some("~/Projects/alpha-worktrees".into()),
        fixed: false,
        says_copy: false,
    }
}

/// What `thread_with` gives back: the window and its handle, the Thread's terminal and view, and the place that holds what the window would say of the folder.
pub(super) type Room = (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Rc<RefCell<Option<Isolation>>>);

/// An empty Thread that is up in a folder of this Mac, and what the window would say of the folder.
pub(super) fn thread_with(cx: &mut TestAppContext, isolation: Option<Isolation>) -> Room {
    let (guard, handle, terminal, view) = slash_window(cx, vec![hello("/w")]);
    let said = Rc::new(RefCell::new(isolation));
    let source = said.clone();
    view.update(cx, |view, _| view.set_isolation_source(Rc::new(move |_| source.borrow().clone())));
    (guard, handle, terminal, view, said)
}

/// Every choice that the Thread asks of the window, in order.
pub(super) fn listen(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (Rc<RefCell<Vec<IsolationChoice>>>, impl Sized + use<>) {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let kept = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::Isolation(choice) = event {
                kept.borrow_mut().push(choice.clone());
            }
        })
    });
    (heard, listening)
}

#[gpui_kit::test]
fn the_chip_stands_in_the_row_between_the_folder_and_the_place_and_says_how_wide_its_words_are(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view, said) = thread_with(cx, Some(a_project(false)));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 700.0);
        let (folder, chip, place, agent) = (at(&boxes, "chat-new-folder"), at(&boxes, "chat-isolation"), at(&boxes, "chat-new-where"), at(&boxes, "chat-new-agent"));
        assert!(folder.0 + folder.2 <= chip.0 + 0.5 && chip.0 + chip.2 <= place.0 + 0.5 && place.0 + place.2 <= agent.0 + 0.5, "folder, chip, place, agent: {folder:?} {chip:?} {place:?} {agent:?}");
        assert!((chip.1 - folder.1).abs() <= 1.5 && chip.3 >= crate::controls::HIT - 0.5, "on the line of the row, and a target of 24 points: {chip:?} {folder:?}");
        let this_folder = chip.2;
        // `New worktree` is the longer of the two sayings, so the chip is wider when it is chosen (by a letter's width and a little more).
        *said.borrow_mut() = Some(a_project(true));
        let wider = at(&drawn(window, cx, 900.0, 700.0), "chat-isolation").2;
        assert!(wider > this_folder + 3.0, "the chip says what is chosen: {this_folder} points for This folder, {wider} for New worktree");
    })
    .unwrap();
}

#[gpui_kit::test]
fn there_is_no_chip_where_the_window_says_there_is_no_choice_and_none_on_another_computer(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, said) = thread_with(cx, None);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 700.0);
        assert!(!boxes.contains_key("chat-isolation"), "a folder that is no repository has no chip");
        assert!(boxes.contains_key("chat-new-folder"), "and the row is as it was");
        // The window says a folder can; a Thread on another computer is still given none, whatever the window says: that computer has its own folders.
        *said.borrow_mut() = Some(a_project(false));
        assert!(drawn(window, cx, 900.0, 700.0).contains_key("chat-isolation"), "a repository has it");
        view.update(cx, |view, cx| {
            view.local = false;
            view.set_machine(Some("studio-in-the-attic".to_string()), cx);
        });
        assert!(!drawn(window, cx, 900.0, 700.0).contains_key("chat-isolation"), "a Computer's Thread has none");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chip_goes_with_the_first_message_and_while_a_message_is_held_for_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _said) = thread_with(cx, Some(a_project(false)));
    cx.update_window(handle, |_, window, cx| {
        assert!(drawn(window, cx, 900.0, 700.0).contains_key("chat-isolation"));
        // A message that waits for the agent to be up is the Thread's first: what the work runs in is chosen.
        view.update(cx, |view, cx| {
            view.hold("fix the build".into(), Vec::new());
            cx.notify();
        });
        assert!(!drawn(window, cx, 900.0, 700.0).contains_key("chat-isolation"), "no chip while a message is held");
        view.update(cx, |view, cx| {
            view.give_up_held();
            cx.notify();
        });
        assert!(drawn(window, cx, 900.0, 700.0).contains_key("chat-isolation"), "and it comes back with the message gone");
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started], cx));
        assert!(!drawn(window, cx, 900.0, 700.0).contains_key("chat-isolation"), "no chip once the Thread has said anything");
    })
    .unwrap();
}

#[gpui_kit::test]
fn in_a_small_pane_the_chip_stands_only_where_a_worktree_is_chosen_and_stays_in_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view, said) = thread_with(cx, Some(a_project(false)));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 240.0, 600.0);
        assert!(!boxes.contains_key("chat-isolation"), "a Small pane keeps the row to what matters until a worktree is chosen");
        *said.borrow_mut() = Some(a_project(true));
        let boxes = drawn(window, cx, 240.0, 600.0);
        let chip = at(&boxes, "chat-isolation");
        assert!(chip.0 >= -0.5 && chip.0 + chip.2 <= 240.0 + 0.5, "the chip does not hang out of the pane: {chip:?}");
        assert!(boxes.contains_key("chat-new-agent"), "and the agent of the row is still there");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_menu_has_the_two_ways_and_the_branches_to_start_from_and_a_press_asks_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, said) = thread_with(cx, Some(a_project(false)));
    let (heard, _listening) = listen(&view, cx);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 700.0);
        click_named(window, cx, "chat-isolation");
    })
    .unwrap();
    cx.run_until_parked();
    // The room asked the window to look at the folder when it was first drawn (`the_room_asks_the_window_to_look_once...`): what is asked below is a press.
    heard.borrow_mut().retain(|choice| *choice != IsolationChoice::Look);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 700.0);
        assert!(boxes.contains_key("chat-isolation-folder") && boxes.contains_key("chat-isolation-worktree"), "the two ways are rows");
        assert!(!boxes.contains_key("chat-isolation-from"), "no branches to start from while the work stays in the folder");
        click_named(window, cx, "chat-isolation-worktree");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().as_slice(), [IsolationChoice::Worktree], "a press on the row asks the window for it");
    // With a worktree chosen the menu lists the branches under the two rows, the first checked, and a press on one asks for it.
    *said.borrow_mut() = Some(a_project(true));
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 700.0);
        click_named(window, cx, "chat-isolation");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 700.0);
        assert!(boxes.contains_key("chat-isolation-from"), "the list of branches has its label");
        assert!(boxes.contains_key("chat-isolation-base-main") && boxes.contains_key("chat-isolation-base-feature-room"), "a row for each branch: {:?}", boxes.keys().filter(|name| name.starts_with("chat-isolation")).collect::<Vec<_>>());
        click_named(window, cx, "chat-isolation-base-feature-room");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().last(), Some(&IsolationChoice::Base(1)));
}

#[gpui_kit::test]
fn the_chip_is_a_stop_of_the_tab_key_after_the_folder_of_the_row(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _said) = thread_with(cx, Some(a_project(false)));
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 700.0);
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        let mut seen = Vec::new();
        for _ in 0..40 {
            window.press("tab", cx);
            window.render_frame(cx);
            let name = crate::controls::stop_here(window).unwrap_or_else(|| "field".to_string());
            if seen.contains(&name) {
                break;
            }
            seen.push(name);
        }
        assert!(seen.iter().any(|name| name == "chat-isolation"), "Tab reaches the chip: {seen:?}");
    })
    .unwrap();
}

pub(super) fn making(words: &str, stopping: bool) -> Isolation {
    Isolation { making: Some(IsolationMaking { words: words.into(), stopping }), ..a_project(true) }
}

#[gpui_kit::test]
fn the_room_asks_the_window_to_look_once(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _said) = thread_with(cx, None);
    let (heard, _listening) = listen(&view, cx);
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            let _ = drawn(window, cx, 900.0, 700.0);
        }
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().as_slice(), [IsolationChoice::Look], "the room is on screen: the window is asked to look at the folder, once, however many frames");
}

/// A Thread that was restored with its history is not in its room: it asks for nothing, so that no git runs for it. (A window is held by one guard at a
/// time, so this is a test of its own: a second Thread made in the first one's test would wait for the guard that the first holds.)
#[gpui_kit::test]
fn a_thread_that_has_begun_never_asks_the_window_to_look(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _said) = thread_with(cx, None);
    terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "fix the build".into(), queued: false, files: Vec::new() }, Event::Started], cx));
    let (heard, _listening) = listen(&view, cx);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 700.0);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(heard.borrow().is_empty(), "a Thread with its history asks for nothing: {:?}", heard.borrow());
}

#[gpui_kit::test]
fn while_the_worktree_is_made_the_line_under_the_field_says_so_and_cancel_and_escape_ask_the_window_to_stop(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, said) = thread_with(cx, Some(making(ISOLATION_MAKING, false)));
    let (heard, _listening) = listen(&view, cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 700.0);
        let (line, field) = (at(&boxes, "chat-isolation-making"), at(&boxes, "chat-field"));
        assert!(line.1 >= field.1 + field.3 - 0.5, "the line hangs under the field: {line:?} {field:?}");
        assert!(boxes.contains_key("chat-isolation-cancel"), "with a Cancel");
        assert!(!boxes.keys().any(|name| name.starts_with("chat-state-starter")), "no starter stands under it either: {:?}", boxes.keys().collect::<Vec<_>>());
        click_named(window, cx, "chat-isolation-cancel");
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().iter().filter(|choice| **choice == IsolationChoice::Cancel).count(), 1, "Cancel asks the window to stop");
    // Escape in the field asks the same, and once Cancel was asked the button is gone and Escape asks for nothing more.
    heard.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().iter().filter(|choice| **choice == IsolationChoice::Cancel).count(), 1, "Escape is a Cancel");
    *said.borrow_mut() = Some(making(STOPPING_GIT, true));
    heard.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 700.0);
        assert!(boxes.contains_key("chat-isolation-making") && !boxes.contains_key("chat-isolation-cancel"), "the words say what is waited for and the button is gone");
        window.press("escape", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(heard.borrow().iter().all(|choice| *choice != IsolationChoice::Cancel), "a Cancel that was asked is not asked again: {:?}", heard.borrow());
}

/// The new tab's page (`start_page`) is not the room: while the Thread is the page it draws no row, so no chip, and asks nobody to look at its folder; when the lit tile takes
/// the page away the room is behind it, with the chip, and the window is asked once.
#[gpui_kit::test]
fn the_new_tabs_page_has_no_chip_and_asks_for_no_look_and_the_room_behind_it_has_both(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _said) = thread_with(cx, Some(a_project(false)));
    let (heard, _listening) = listen(&view, cx);
    let row = |name: &str, in_use: bool| AgentRow {
        id: name.to_lowercase().replace(' ', "-"),
        name: name.into(),
        word: String::new(),
        command: name.to_lowercase(),
        note: String::new(),
        lacks: String::new(),
        in_use,
        open: 0,
    };
    let list = AgentList { rows: vec![row("Claude Code", true), row("Codex", false)], current: "Claude Code".into(), terminal: true, ..AgentList::default() };
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, _| view.set_start_source(Rc::new(move |_: &App| Some(list.clone()))));
        let page = view.update(cx, |view, cx| {
            let list = view.start_source().and_then(|source| source(cx));
            list.is_some_and(|list| view.set_page(&list, window, cx))
        });
        assert!(page, "the Thread is the page");
        for _ in 0..3 {
            let boxes = drawn(window, cx, 900.0, 700.0);
            assert!(boxes.contains_key("chat-start-page") && boxes.contains_key("chat-start-tile-claude-code"), "the page is drawn");
            assert!(!boxes.contains_key("chat-isolation") && !boxes.contains_key("chat-field"), "no chip and no field on the page: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        }
    })
    .unwrap();
    cx.run_until_parked();
    assert!(heard.borrow().is_empty(), "the page asks for no look at the folder: {:?}", heard.borrow());
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-start-tile-claude-code")).unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 700.0);
        assert!(!boxes.contains_key("chat-start-page"), "the lit tile took the page away");
        assert!(boxes.contains_key("chat-isolation"), "and the room behind it has the chip: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        let _ = drawn(window, cx, 900.0, 700.0);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().as_slice(), [IsolationChoice::Look], "the room is on screen now: the window is asked to look at the folder, once");
}
