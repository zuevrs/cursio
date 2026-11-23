//! Calling a computer of the list by another name (`Rename` under its line, once the line is pressed open): the box has the name it has, Return makes the pick that names both names, a name that another computer
//! has is refused under the box, and Escape leaves the name as it was.

use super::keyboard_page::hit;
use super::*;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

fn two() -> Config {
    Config { machines: vec![machine("box", "me@box.example"), machine("studio", "me@studio.local")], ..Config::default() }
}

fn type_name(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_field("rename", text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn in_the_box(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).computers.rename.read(cx).text().to_string())
}

fn note(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<String> {
    cx.update(|cx| view.read(cx).computers.rename_note.clone())
}

#[gpui_kit::test]
fn a_computer_is_renamed_from_its_open_line_and_the_pick_names_the_name_it_had_and_the_one_it_has(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &two());
    let (picks, _listening) = listen(cx, &view);
    assert!(!drawn(cx, handle).has("rename-machine-0"), "Rename is behind the press that opens the line, as the rest of what a computer can be asked is");
    click(cx, handle, "machine-row-0");
    let line = drawn(cx, handle);
    assert!(line.has("rename-machine-0") && !line.has("rename-machine-1"), "the line of the computer that is pressed open has Rename, and no other line has");
    assert!(!line.has("rename-name"), "the box is not there until Rename is pressed");
    click(cx, handle, "rename-machine-0");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("rename-name") && boxes.has("rename-save-0"), "the box and Save are under the line: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.at("rename-name").y >= boxes.at("rename-machine-0").bottom(), "the box is under the buttons of the line, not on them");
    assert_eq!(in_the_box(cx, &view), "box", "the box has the name the computer has, so that a change of it is a change of letters");
    type_name(cx, handle, &view, "build box");
    hit(cx, handle, "enter");
    assert_eq!(*picks.borrow(), [Pick::RenameMachine { from: "box".into(), to: "build box".into() }], "Return is the change, and it names both names");
    assert!(!drawn(cx, handle).has("rename-name"), "the box closes when the name is taken");
    assert_eq!(in_the_box(cx, &view), "", "and is empty for the next computer");
}

#[gpui_kit::test]
fn a_name_that_another_computer_has_is_told_under_the_box_and_nothing_is_picked(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &two());
    let (picks, _listening) = listen(cx, &view);
    click(cx, handle, "machine-row-0");
    click(cx, handle, "rename-machine-0");
    type_name(cx, handle, &view, "Studio");
    hit(cx, handle, "enter");
    assert!(picks.borrow().is_empty(), "two computers do not share a name, in whatever letters: {:?}", picks.borrow());
    let said_why = note(cx, &view).expect("the box says why");
    assert_eq!(said_why, "There is one with that name already", "the sentence of the form that adds a computer");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("rename-name") && boxes.has("rename-note-0"), "the box stays open with the sentence under it");
    assert!(boxes.at("rename-note-0").y >= boxes.at("rename-name").bottom(), "the sentence is under the box: {:?} {:?}", boxes.at("rename-name"), boxes.at("rename-note-0"));
    type_name(cx, handle, &view, "tower");
    hit(cx, handle, "enter");
    assert_eq!(*picks.borrow(), [Pick::RenameMachine { from: "box".into(), to: "tower".into() }], "a name that is free is taken the next time, and the sentence goes with the box");
    assert_eq!(note(cx, &view), None);
}

#[gpui_kit::test]
fn escape_and_an_unchanged_name_leave_the_computer_as_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &two());
    let (picks, _listening) = listen(cx, &view);
    click(cx, handle, "machine-row-1");
    click(cx, handle, "rename-machine-1");
    type_name(cx, handle, &view, "something else");
    hit(cx, handle, "escape");
    assert!(!drawn(cx, handle).has("rename-name"), "Escape closes the box");
    assert!(picks.borrow().is_empty(), "and changes nothing");
    click(cx, handle, "rename-machine-1");
    assert_eq!(in_the_box(cx, &view), "studio", "the box that is opened again has the name the computer has, and not what was typed before");
    hit(cx, handle, "enter");
    assert!(picks.borrow().is_empty(), "Return on the name it has is no change");
    assert!(!drawn(cx, handle).has("rename-name"), "and the box closes");
    click(cx, handle, "rename-machine-1");
    click(cx, handle, "rename-machine-1");
    assert!(!drawn(cx, handle).has("rename-name"), "Rename pressed again closes the box");
}
