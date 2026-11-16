//! The two chips of the new tab's page and of the row over an empty Thread's field are controls now (`page_pickers`, `build321_new_tab_pickers_work`, the owner's A931d: they had a
//! hairline and a caret and no press at all): a press hands the window the foot of the chip it was made on (`ChatEvent::FolderMenu`, `ChatEvent::PlaceMenu`), Return and Space on a
//! chip that has the ring are the same press and choose no tile, and Tab comes to the chips before the tiles. The lists are the window's own (`workspace::page_pickers_tests`).

use super::edit_and_revert::{Boxes, click_named};
use super::menus_and_slash::slash_window;
use super::new_room::{bottom, drawn, room_window};
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use std::cell::RefCell;
use std::rc::Rc;

fn agent(name: &str, in_use: bool) -> AgentRow {
    AgentRow { id: name.to_lowercase().replace(' ', "-"), name: name.into(), word: String::new(), command: name.to_lowercase(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

/// Two agents that are here, the first the one that a new tab takes, and the Terminal after them.
fn the_list() -> AgentList {
    AgentList { rows: vec![agent("Claude Code", true), agent("Codex", false)], current: "Claude Code".into(), terminal: true, ..AgentList::default() }
}

fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()))
}

/// The Thread alone in its window, the page on, at this size.
fn page_window(cx: &mut TestAppContext, width: f32, height: f32) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Boxes) {
    let (guard, handle, _terminal, view) = slash_window(cx, Vec::new());
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |view, _| view.set_start_source(Rc::new(move |_: &gpui_kit::App| Some(the_list()))));
            let shown = view.update(cx, |view, cx| {
                let list = view.start_source().and_then(|source| source(cx));
                list.is_some_and(|list| view.set_page(&list, window, cx))
            });
            assert!(shown, "the Thread is the page");
            drawn(window, cx, width, height)
        })
        .unwrap();
    (guard, handle, view, boxes)
}

/// What `watch` keeps: a word for each thing the Thread asked of its owner, and the foot of the chip that it was asked at (nothing for a tile).
type Asked = Rc<RefCell<Vec<(String, i32, i32)>>>;

/// What the Thread asked of its owner while a test ran: `folder X Y` and `place X Y` for a press on a chip (X and Y are the foot of the chip, rounded), `pick ID` for a tile
/// and `done` for the page that is put away.
fn watch(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (Asked, impl Sized + use<>) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let kept = seen.clone();
    let round = |at: &gpui_kit::Point<gpui_kit::Pixels>| (f32::from(at.x).round() as i32, f32::from(at.y).round() as i32);
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::FolderMenu(at) => kept.borrow_mut().push(("folder".to_string(), round(at).0, round(at).1)),
            ChatEvent::PlaceMenu(at) => kept.borrow_mut().push(("place".to_string(), round(at).0, round(at).1)),
            ChatEvent::PagePick { id, .. } => kept.borrow_mut().push((format!("pick {id}"), 0, 0)),
            ChatEvent::PageDone => kept.borrow_mut().push(("done".to_string(), 0, 0)),
            _ => {}
        })
    });
    (seen, listening)
}

/// A key as a hand presses it: down and up, through the window's own dispatch (Enter and Space on a control that has the keyboard are a click when the key comes up).
fn tap(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        let keystroke = crate::testkit::keys::parse(keys).expect("a keystroke");
        window.dispatch_event(
            gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }),
            cx,
        );
        window.dispatch_event(gpui_kit::PlatformInput::KeyUp(gpui_kit::KeyUpEvent { keystroke }), cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

fn stop(cx: &mut TestAppContext, handle: AnyWindowHandle) -> String {
    cx.update_window(handle, |_, window, _| crate::controls::stop_here(window)).unwrap().unwrap_or_default()
}

/// The keyboard is in the Thread's field handle, and the frames are drawn: what a person has the moment a new tab opens.
fn has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
}

/// Each press that was told is the foot of the chip it was made on: its left edge, and a little under its bottom.
fn assert_under(told: &[(String, i32, i32)], names: [&str; 2], chips: [(f32, f32, f32, f32); 2]) {
    assert_eq!(told.iter().map(|(word, ..)| word.as_str()).collect::<Vec<_>>(), names, "{told:?}");
    for ((word, x, y), chip) in told.iter().zip(chips) {
        assert!((*x as f32 - chip.0).abs() <= 1.5, "{word}: at the left edge of its chip: {x} for {chip:?}");
        assert!(*y as f32 >= bottom(chip) - 0.5 && *y as f32 <= bottom(chip) + 6.0, "{word}: under its chip: {y} for {chip:?}");
    }
}

#[gpui_kit::test]
fn a_press_on_a_chip_of_the_page_hands_the_window_the_foot_of_that_chip_and_chooses_no_tile(cx: &mut TestAppContext) {
    let (_guard, handle, view, boxes) = page_window(cx, 900.0, 700.0);
    let (seen, _listening) = watch(&view, cx);
    let chips = [at(&boxes, "chat-new-folder"), at(&boxes, "chat-new-where")];
    for name in ["chat-new-folder", "chat-new-where"] {
        cx.update_window(handle, |_, window, cx| click_named(window, cx, name)).unwrap();
        cx.run_until_parked();
    }
    assert_under(&seen.borrow(), ["folder", "place"], chips);
}

#[gpui_kit::test]
fn tab_comes_to_the_chips_before_the_tiles_and_return_and_space_on_a_chip_are_the_press_and_choose_no_tile(cx: &mut TestAppContext) {
    let (_guard, handle, view, boxes) = page_window(cx, 900.0, 700.0);
    let (seen, _listening) = watch(&view, cx);
    let chips = [at(&boxes, "chat-new-folder"), at(&boxes, "chat-new-where")];
    has_the_keyboard(cx, handle, &view);
    for want in ["chat-new-folder", "chat-new-where"] {
        tap(cx, handle, "tab");
        assert_eq!(stop(cx, handle), want, "Tab comes to the chips first, in the order they stand in");
    }
    tap(cx, handle, "tab");
    assert!(stop(cx, handle).starts_with("chat-start-tile-"), "and then to the tiles: {}", stop(cx, handle));
    tap(cx, handle, "shift-tab");
    tap(cx, handle, "shift-tab");
    assert_eq!(stop(cx, handle), "chat-new-folder");
    tap(cx, handle, "enter");
    assert_eq!(seen.borrow().iter().map(|(word, ..)| word.as_str()).collect::<Vec<_>>(), ["folder"], "Return on a chip is a press on it and picks no tile: {:?}", seen.borrow());
    tap(cx, handle, "tab");
    assert_eq!(stop(cx, handle), "chat-new-where");
    tap(cx, handle, "space");
    assert_under(&seen.borrow(), ["folder", "place"], chips);
}

#[gpui_kit::test]
fn the_chips_of_the_row_over_the_field_of_an_empty_thread_hand_the_window_the_same_two_presses_by_pointer_and_by_key(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = room_window(cx, "/home/someone/projects/alpha", Vec::new());
    let boxes = cx.update_window(handle, |_, window, cx| drawn(window, cx, 900.0, 700.0)).unwrap();
    let (seen, _listening) = watch(&view, cx);
    let chips = [at(&boxes, "chat-new-folder"), at(&boxes, "chat-new-where")];
    for name in ["chat-new-folder", "chat-new-where"] {
        cx.update_window(handle, |_, window, cx| click_named(window, cx, name)).unwrap();
        cx.run_until_parked();
    }
    assert_under(&seen.borrow(), ["folder", "place"], chips);
    // By key: Tab walks the stops of the window until it comes to a chip; Return opens the folder's list, Space the place's.
    seen.borrow_mut().clear();
    has_the_keyboard(cx, handle, &view);
    for (name, key, word) in [("chat-new-folder", "enter", "folder"), ("chat-new-where", "space", "place")] {
        let mut stops = Vec::new();
        for _ in 0..12 {
            if stop(cx, handle) == name {
                break;
            }
            tap(cx, handle, "tab");
            stops.push(stop(cx, handle));
        }
        assert_eq!(stop(cx, handle), name, "Tab comes to {name}: {stops:?}");
        tap(cx, handle, key);
        assert_eq!(seen.borrow().last().map(|(told, ..)| told.as_str()), Some(word), "{key} on {name}: {:?}", seen.borrow());
    }
    assert_under(&seen.borrow(), ["folder", "place"], chips);
}
