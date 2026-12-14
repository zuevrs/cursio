//! The form that adds a computer says what is wrong next to the box it is about (P3-18 of the third audit): "That address is not valid"
//! stood under the name's box, two lines from the address it complained of, and read as a complaint about the name just typed.

use super::*;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

fn connect(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, host: &str, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.machine_host.update(cx, |field, cx| field.clear(window, cx));
            view.machine_name.update(cx, |field, cx| field.clear(window, cx));
            view.type_machine(true, host, window, cx);
            if !name.is_empty() {
                view.type_machine(false, name, window, cx);
            }
            view.add_machine(window, cx);
        })
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_wrong_address_is_told_under_the_address_and_not_under_the_name(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    // The name is open, as it is when a person has begun to name the computer: the old place of the sentence was under its box. (Typing opens the form.)
    connect(cx, handle, &view, "me@bad host", "xbox");
    let page = drawn(cx, handle);
    assert!(said(cx, &view).contains("machine note: That address is not valid"), "the refusal is the address's");
    let (host, note, name) = (page.at("machine-host"), page.at("machine-host-note"), page.at("machine-name"));
    assert!(note.y >= host.bottom() && note.y - host.bottom() < 12.0, "the sentence is right under the address box: {host:?} {note:?}");
    assert!(note.bottom() <= name.y, "and over the name box, which it is not about: {note:?} {name:?}");
    assert!(!page.has("machine-name-note"), "the name has nothing to say");
}

#[gpui_kit::test]
fn a_name_that_is_taken_is_told_under_the_name(cx: &mut TestAppContext) {
    // Another address that makes the same name: the one address typed twice is the address's refusal now (`computers_words.rs`).
    let config = Config { machines: vec![machine("studio", "me@studio.lan")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    connect(cx, handle, &view, "me@studio", "");
    let page = drawn(cx, handle);
    assert!(said(cx, &view).contains("machine note: There is one with that name already"));
    let (name, note) = (page.at("machine-name"), page.at("machine-name-note"));
    assert!(note.y >= name.bottom() && note.y - name.bottom() < 12.0, "the sentence is right under the name box that is open: {name:?} {note:?}");
    assert!(page.at("machine-host-note").h > 0.0 && page.at("machine-host-note").bottom() <= name.y, "the row under the address stays, and is empty");
}

/// A name that was made from the address and is taken stands in the name box, selected and with the keyboard: the line under the box says "that name", and an empty box named nothing the
/// person could see or change. Return in that box ends the form, as it does in the address's: the same name is asked again, and refused again, in the box that has the keyboard still.
#[gpui_kit::test]
fn a_made_name_that_is_taken_is_put_in_the_name_box_and_return_there_asks_to_add(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("studio", "me@studio.lan")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    connect(cx, handle, &view, "me@studio", "");
    drawn(cx, handle);
    assert_eq!(cx.update(|cx| view.read(cx).machine_name.read(cx).text().to_string()), "studio", "the name that was made is the one in the box");
    let in_the_name = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| view.read(cx).machine_name.read(cx).focus.is_focused(window)).expect("the window is open");
    assert!(in_the_name(cx), "and the keyboard is in the box, to change it");
    // The sentence is put away, so that what shows it again is the form's own answer to the key.
    cx.update(|cx| view.update(cx, |view, cx| {
        view.machine_note = None;
        cx.notify();
    }));
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    assert!(said(cx, &view).contains("machine note: There is one with that name already"), "Return in the name box asked to add: {}", said(cx, &view));
    assert!(in_the_name(cx), "and the keyboard did not leave the box that was refused");
}

/// The made name is selected, so that what the person types takes its place and nothing has to be cleared first.
#[gpui_kit::test]
fn a_made_name_that_is_taken_is_selected_so_that_typing_replaces_it(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("studio", "me@studio.lan")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    connect(cx, handle, &view, "me@studio", "");
    drawn(cx, handle);
    let name_box = cx.update(|cx| view.read(cx).machine_name.clone());
    cx.update_window(handle, |_, window, cx| name_box.update(cx, |field, cx| field.type_text("lab", window, cx))).expect("the window is open");
    assert_eq!(cx.update(|cx| name_box.read(cx).text().to_string()), "lab", "the made name was replaced, not added to");
}

/// A name that was typed and is taken is left as it was typed: only a name that was made is put in the box.
#[gpui_kit::test]
fn a_name_that_was_typed_and_is_taken_is_not_replaced(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("studio", "me@studio.lan")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    connect(cx, handle, &view, "me@elsewhere", "Studio");
    drawn(cx, handle);
    assert!(said(cx, &view).contains("machine note: There is one with that name already"), "{}", said(cx, &view));
    assert_eq!(cx.update(|cx| view.read(cx).machine_name.read(cx).text().to_string()), "Studio");
}

/// Tab in the address goes to the name box only where there is one to go to: the form has no name box until one is asked for.
#[gpui_kit::test]
fn tab_in_the_address_does_not_go_to_a_name_box_that_is_not_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.machine_form_open(window, cx))).expect("the window is open");
    drawn(cx, handle);
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("tab").expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
    let in_the_name = cx.update_window(handle, |_, window, cx| view.read(cx).machine_name.read(cx).focus.is_focused(window)).expect("the window is open");
    assert!(!in_the_name, "the keyboard is not in a box that is not drawn");
}

/// Return in the name box that is open and empty (b903): the name is the one thing that the form does not need (it is made from where ssh goes),
/// so the box is passed over, as it is when a name stands in it, and nothing says that a name is needed. MENDED to the new fact: that is so where the address is not typed yet; where it is,
/// Return in the name box ends the form (`a_made_name_that_is_taken_is_put_in_the_name_box_and_return_there_asks_to_add`).
#[gpui_kit::test]
fn return_in_the_empty_name_box_goes_on_to_the_address_and_asks_for_no_name(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.computers.adding = true;
            view.computers.name_open = true;
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).machine_name.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
    assert!(!said(cx, &view).contains("machine note"), "no name is needed, so none is asked for: {}", said(cx, &view));
    let at_the_address = cx.update_window(handle, |_, window, cx| view.read(cx).machine_host.read(cx).focus.is_focused(window)).expect("the window is open");
    assert!(at_the_address, "Return goes to the address, as it does from a name that was typed");
}
