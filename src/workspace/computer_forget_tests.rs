//! `Remove NAME` in the palette of the window (b5107, Rex Beta's `client.host.remove`): one line for each computer of the file's list, found by typing and never listed at rest, one question before it
//! goes, and then what the `Remove` of the computer's menu does (`Workspace::forget_computer`): the entry of the file is asked to go and an open connection ends. The window is GPUI's test platform; the
//! panes are stand-ins. Nothing here pins a word of the window: the rows are found by what is typed and the questions are read as the script reads them.

use super::computer_forget::FORGET_COMPUTER;
use super::door_tests::quiet_workspace;
use super::palette_scene_tests::{Opened, list_is_open, open, palette_says, press, type_words};
use super::popover_kit::window;
use super::*;
use crate::config_edit::Pick;
use crate::machines::{Chip, MachinesEvent, Status};
use crate::palette::Choice;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

const TWO: &str = "[[machine]]\nname = \"studio\"\nhost = \"me@studio\"\n[[machine]]\nname = \"box\"\nhost = \"me@box\"\n";

/// What the pane in front says for a moment (`say_here`): the one pane of the scene of `open` is 1.
fn pane_says(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    cx.update(|cx| o.view.read(cx).panes[&1].note.as_ref().map(|note| note.text.clone()))
}

fn titles_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| workspace.read(cx).palette_entries(cx)).into_iter().filter(|entry| matches!(entry.choice, Choice::ForgetComputer(_))).map(|entry| entry.title).collect()
}

#[gpui_kit::test]
fn each_computer_of_the_list_has_a_remove_line_in_the_order_settings_keeps_and_none_for_this_mac(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config = Config::parse(TWO).unwrap();
        ws
    });
    assert_eq!(titles_of(cx, &workspace), ["Remove studio", "Remove box"], "the computers of the file, open or not; This Mac is no computer of the list");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.machine_order = vec!["box".to_string(), "studio".to_string()]));
    assert_eq!(titles_of(cx, &workspace), ["Remove box", "Remove studio"], "in the order that the page keeps");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.config.machines.clear()));
    assert!(titles_of(cx, &workspace).is_empty(), "a file with no computer has no line");
}

#[gpui_kit::test]
fn the_line_is_found_by_typing_and_is_not_among_the_rows_at_rest(cx: &mut TestAppContext) {
    let o = open(cx, TWO);
    press(cx, &o, "cmd-p");
    assert!(!palette_says(cx, &o).contains("Remove studio"), "the palette at rest lists what a person goes to, and not the lines that take a computer away");
    type_words(cx, &o, "remove studio");
    let said = palette_says(cx, &o);
    assert!(said.contains("> Remove studio"), "the line of the computer that was named is the one that is lit: {said}");
    assert!(!said.contains("Remove box"), "{said}");
}

#[gpui_kit::test]
fn a_pick_asks_once_and_return_takes_the_computer_off_the_list(cx: &mut TestAppContext) {
    let o = open(cx, TWO);
    press(cx, &o, "cmd-p");
    type_words(cx, &o, "remove studio");
    press(cx, &o, "enter");
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: question") && said.contains("studio"), "one question first, that names the computer: {said}");
    assert!(o.heard.borrow().is_empty(), "nothing goes before the answer: {:?}", o.heard.borrow());
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::ForgetMachine("studio".to_string())], "the pick that the button of the Computers page makes");
    assert!(!list_is_open(cx, &o), "the question is gone");
    assert!(pane_says(cx, &o).is_some_and(|said| said.contains("studio")), "the pane in front says what it did, as it does for the menu's Remove");
}

#[gpui_kit::test]
fn escape_at_the_question_leaves_the_computer_where_it_is(cx: &mut TestAppContext) {
    let o = open(cx, TWO);
    press(cx, &o, "cmd-p");
    type_words(cx, &o, "remove box");
    press(cx, &o, "enter");
    assert!(palette_says(cx, &o).starts_with("palette: question"));
    press(cx, &o, "escape");
    // Mended to the new fact: a page that was opened from the list goes back to the list on Esc (`PaletteEvent::Back`), and a second Esc leaves the search.
    assert!(palette_says(cx, &o).starts_with("palette: everything"), "Esc goes back to the list that opened it: {}", palette_says(cx, &o));
    assert!(o.heard.borrow().is_empty(), "and nothing is written: {:?}", o.heard.borrow());
    press(cx, &o, "escape");
    assert!(!list_is_open(cx, &o), "a second Esc leaves");
}

#[gpui_kit::test]
fn a_computer_that_went_while_the_question_stood_is_not_removed_twice(cx: &mut TestAppContext) {
    let o = open(cx, TWO);
    press(cx, &o, "cmd-p");
    type_words(cx, &o, "remove studio");
    press(cx, &o, "enter");
    // The page of Settings has a button for it too: the file lost the computer between the question and the answer.
    cx.update(|cx| o.view.update(cx, |ws, _| ws.config.machines.retain(|spec| spec.name != "studio")));
    press(cx, &o, "enter");
    assert!(o.heard.borrow().is_empty(), "the list is looked at again, and a name that is not there is not asked to go: {:?}", o.heard.borrow());
}

/// What a removal asked for, in order, of the file and of the shared `Machines`.
fn listen(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (Rc<RefCell<Vec<String>>>, [gpui_kit::Subscription; 2]) {
    let asked: Rc<RefCell<Vec<String>>> = Rc::default();
    let machines = cx.update(|cx| view.read(cx).machines.clone());
    let (from_machines, from_window) = (asked.clone(), asked.clone());
    let subs = cx.update(|cx| {
        [
            cx.subscribe(&machines, move |_, event: &MachinesEvent, _| {
                if let MachinesEvent::Closed(ix) = event {
                    from_machines.borrow_mut().push(format!("closed {ix}"));
                }
            }),
            cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
                if let WorkspaceEvent::Setting(Pick::ForgetMachine(name)) = event {
                    from_window.borrow_mut().push(format!("forget {name}"));
                }
            }),
        ]
    });
    (asked, subs)
}

#[gpui_kit::test]
fn an_answer_for_a_computer_that_is_open_writes_the_file_first_and_then_ends_the_connection_as_the_menu_does(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config = Config::parse(TWO).unwrap();
        ws.machines.update(cx, |machines, _| {
            for name in ["box", "studio"] {
                machines.chips.push(Chip { name: name.into(), host: Some(format!("me@{name}").into()), status: Status::Ready, attention: 0 });
            }
        });
        ws
    });
    let (asked, _subs) = listen(cx, &workspace);
    // The answer of the question, as the palette hands it on; the chip of `studio` is the second of the open ones, after This Mac (the chips here start with the two pushed).
    let said = cx.update(|cx| workspace.update(cx, |ws, cx| ws.computer_asks_answered(FORGET_COMPUTER, "studio", cx)));
    assert!(said, "the answer was this file's");
    let at = cx.update(|cx| workspace.read(cx).machines.read(cx).chips.iter().position(|chip| chip.name.as_ref() == "studio")).expect("the chip is there");
    assert_eq!(*asked.borrow(), ["forget studio".to_string(), format!("closed {at}")], "the file first, and then the connection ends: this window may be the computer's own");
    assert!(!cx.update(|cx| workspace.update(cx, |ws, cx| ws.computer_asks_answered("another-question", "studio", cx))), "an answer that is another file's is left to it");
}

#[gpui_kit::test]
fn an_answer_for_a_computer_that_is_not_open_only_writes_the_file(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config = Config::parse(TWO).unwrap();
        ws
    });
    let (asked, _subs) = listen(cx, &workspace);
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.computer_asks_answered(FORGET_COMPUTER, "box", cx)));
    assert_eq!(*asked.borrow(), ["forget box".to_string()], "no connection to end");
}
