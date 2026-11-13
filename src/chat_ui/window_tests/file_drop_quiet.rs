//! A file that is held over the field of a Thread moves no box (the field lifts its ground and nothing else, `ask_card::dropping`), a drag that goes out again leaves
//! nothing behind, and a file that is let go is taken and is a chip in the row at the top of the field's card, as it was. The colour is pinned in
//! `tests/file_drop_quiet.rs`. The chip rises only where motion is wanted, which is never in a test (`motion::tray_moves`), so here it stands at its place at once.

use super::*;
use gpui_kit::{FileDropEvent, PlatformInput};

/// A drag of Finder's over the middle of `name`, as far as `how` says: it comes in and moves on (`Held`), goes out again (`Away`), or lets go (`Dropped`).
#[derive(Clone, Copy, PartialEq)]
enum How {
    Held,
    Away,
    Dropped,
}

fn drag_over(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, paths: Vec<PathBuf>, how: How) {
    cx.update_window(handle, |_, window, cx| {
        let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
        let position = gpui_kit::point(px(x), px(y));
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Entered { position, paths: ExternalPaths(paths.into()) }), cx);
        window.render_frame(cx);
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Pending { position }), cx);
        window.render_frame(cx);
        match how {
            How::Held => {}
            How::Away => {
                window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Exited), cx);
            }
            How::Dropped => {
                window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Submit { position }), cx);
            }
        };
        window.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_file_held_over_the_field_moves_no_box_and_one_let_go_is_taken_as_a_chip_in_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let file = a_file("held.txt");
    let before = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap();
    let field = *before.get("chat-field").unwrap_or_else(|| panic!("the field is drawn: {:?}", before.keys().collect::<Vec<_>>()));
    // Held over the field: its box is where it was, to the point, and no chip is there yet.
    drag_over(cx, handle, "chat-field", vec![file.clone()], How::Held);
    let held = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(held.get("chat-field"), Some(&field), "the field does not move or grow for a file that is held over it");
    assert!(view.read_with(cx, |view, _| view.files.is_empty()), "holding it takes nothing");
    assert!(names_with(&held, "chat-file-").is_empty(), "and no chip: {:?}", names_with(&held, "chat-file-"));
    // It goes out again: still nothing taken, the field where it was.
    drag_over(cx, handle, "chat-field", vec![file.clone()], How::Away);
    let away = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(away.get("chat-field"), Some(&field), "a drag that went out leaves the field as it was");
    assert!(view.read_with(cx, |view, _| view.files.is_empty()), "going out takes nothing");
    // Let go over the field: the file is taken and its chip stands in the row at the top of the field's card, whole and at its place (nothing rises in a test).
    drag_over(cx, handle, "chat-field", vec![file.clone()], How::Dropped);
    // The field takes the chip's row by an ease of its own (about 200 ms of the clock): let it come to its place before the boxes are read, as every test of a dock does.
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    let taken = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(view.read_with(cx, |view, _| view.files.iter().map(|file| file.path.clone()).collect::<Vec<_>>()), [file.to_string_lossy().into_owned()]);
    let chip = *taken.get("chat-file-0").unwrap_or_else(|| panic!("the chip of the file is drawn: {:?}", names_with(&taken, "chat-")));
    let field_now = taken["chat-field"];
    assert!(chip.1 >= field_now.1 - 0.5 && chip.1 + chip.3 <= field_now.1 + field_now.3 + 0.5, "the chip is in the field's card: chip {chip:?}, field {field_now:?}");
    assert!(chip.0 >= field_now.0 - 0.5 && chip.0 + chip.2 <= field_now.0 + field_now.2 + 0.5, "and within its width: chip {chip:?}, field {field_now:?}");
}
