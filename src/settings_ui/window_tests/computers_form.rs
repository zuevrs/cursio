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
    // The name is open, as it is when a person has begun to name the computer: the old place of the sentence was under its box.
    connect(cx, handle, &view, "me@bad host", "xbox");
    let page = drawn(cx, handle);
    assert!(said(cx, &view).contains("machine note: That address is not valid"), "the refusal is the address's");
    let (host, note, open, name) = (page.at("machine-host"), page.at("machine-host-note"), page.at("machine-name-open"), page.at("machine-name"));
    assert!(note.y >= host.bottom() && note.y - host.bottom() < 12.0, "the sentence is right under the address box: {host:?} {note:?}");
    assert!(note.bottom() <= open.y && open.bottom() <= name.y, "and over Name it and the name box, which it is not about: {note:?} {open:?} {name:?}");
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
    assert!(page.at("machine-host-note").h > 0.0 && page.at("machine-host-note").bottom() <= page.at("machine-name-open").y, "the row under the address stays, and is empty");
}

/// Return in the name box that is open and empty (b903): the name is the one thing that the form does not need (it is made from where ssh goes),
/// so the box is passed over, as it is when a name stands in it, and nothing says that a name is needed.
#[gpui_kit::test]
fn return_in_the_empty_name_box_goes_on_to_the_address_and_asks_for_no_name(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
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
