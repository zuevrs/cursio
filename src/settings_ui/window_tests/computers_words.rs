//! The sentences under the address box of the Computers page (`build134_rex_small_words`, the address-field rows of Rex's 40 small things):
//! each is one line in its row at the width of a small window, since the row is one line tall (`NOTE_HEIGHT`) and a longer sentence would
//! wrap over what is under it; and the one that names the computer that has an address says it under the address box.

use super::welcome_settings::narrow;
use super::*;
use crate::settings_ui::computers::{ADDRESS_MISSING, ADDRESS_NOT_VALID, address_taken};

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// How wide `text` is on one line at `size` in the window's own font, in points: what the row that holds it is measured against.
fn width_of(cx: &mut TestAppContext, handle: AnyWindowHandle, text: &str, size: f32) -> f32 {
    cx.update_window(handle, |_, window, _| {
        let run = window.text_style().to_run(text.len());
        f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width) / crate::scale::factor()
    })
    .expect("the window is open")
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
fn every_sentence_under_the_address_box_is_one_line_at_640(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    // The rows of the form are there once the button that adds a computer has been pressed.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.machine_form_open(window, cx))).expect("the window is open");
    let boxes = narrow(cx, handle, 640.0, 900.0);
    let note = boxes.at("machine-host-note");
    let room = note.w - 2.0 * controls::MD;
    // The name in the sentence that names a computer, at its widest: the broadest Latin letters, a wide letter and a family of emoji,
    // each as long as a name can be (it is cut for the sentence), and one of ordinary length.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let names = ["m".repeat(40), "W".repeat(40), "\u{4e2d}".repeat(40), family.repeat(10), "devbox".to_string()];
    let mut sentences = vec![ADDRESS_MISSING.to_string(), ADDRESS_NOT_VALID.to_string()];
    sentences.extend(names.iter().map(|name| address_taken(name)));
    for said in sentences {
        let wide = width_of(cx, handle, &said, 12.0);
        assert!(wide <= room, "{said:?} is {wide} points wide and the row under the address box has {room} at 640");
    }
    assert!(note.h >= 16.0, "the row is one line of 12 points tall: {note:?}");
}

#[gpui_kit::test]
fn an_address_that_was_added_is_told_under_the_address_with_the_name_of_its_computer(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("devbox", "me@devbox")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    connect(cx, handle, &view, "me@devbox", "");
    let page = drawn(cx, handle);
    assert!(said(cx, &view).contains("machine note: Already added as devbox"), "{}", said(cx, &view));
    let (host, note) = (page.at("machine-host"), page.at("machine-host-note"));
    assert!(note.y >= host.bottom() && note.y - host.bottom() < 12.0, "the sentence is right under the address box: {host:?} {note:?}");
    assert!(!page.has("machine-name") && !page.has("machine-name-note"), "the name is not what is wrong, so its box stays shut");
}

#[gpui_kit::test]
fn a_wrong_address_says_the_forms_under_the_address_box(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    connect(cx, handle, &view, "me@bad host", "");
    let told = said(cx, &view);
    assert!(told.contains("machine note: That address is not valid: use user@host or an ssh config name"), "{told}");
}
