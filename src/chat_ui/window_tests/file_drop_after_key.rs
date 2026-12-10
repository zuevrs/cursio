//! A file let go on the field of a Thread right after a key was typed in the window is taken, as one let go after the pointer moved is. The system tells a window of files
//! carried over it by the drag alone, never by a move of the pointer, and a key leaves the window in keyboard mode, where no element is hovered; a drop is taken by the hovered
//! element only. A person types a message and brings a file after it, so the Thread must wake the pointer as the pane of a terminal does (`file_drag`).

use super::*;
use gpui_kit::{FileDropEvent, KeyDownEvent, Keystroke, PlatformInput};

/// A key goes down in the window as the system hands it over, and the frame after it is drawn.
fn key_goes_down(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &'static str) {
    let event = KeyDownEvent { keystroke: Keystroke::parse(key).expect("a keystroke"), is_held: false, prefer_character_input: false };
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(PlatformInput::KeyDown(event), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A file is carried over the middle of `name` and let go: it enters, is still over it, is let go; the frame is drawn between the three, as the window's loop does.
fn let_go_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, path: PathBuf) {
    let paths = ExternalPaths(vec![path].into());
    let (x, y) = cx.update_window(handle, |_, _, _| crate::probe::centre(name)).expect("the window is open").unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(px(x), px(y));
    for event in [FileDropEvent::Entered { position, paths }, FileDropEvent::Pending { position }, FileDropEvent::Submit { position }] {
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(PlatformInput::FileDrop(event), cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }
}

fn attached(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    view.read_with(cx, |view, _| view.files.iter().map(|file| file.path.clone()).collect())
}

#[gpui_kit::test]
fn a_file_let_go_on_the_field_right_after_a_key_is_taken(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let file = a_file("after-a-key.txt");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
    })
    .unwrap();
    key_goes_down(cx, handle, "backspace");
    assert!(cx.update_window(handle, |_, window, _| window.last_input_was_keyboard()).unwrap(), "the last thing that came to the window was a key");
    let_go_on(cx, handle, "chat-field", file.clone());
    assert_eq!(attached(cx, &view), [file.to_string_lossy().into_owned()], "the file let go on the field is taken");
}

#[gpui_kit::test]
fn a_second_file_let_go_after_typing_between_is_taken_too(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (first, second) = (a_file("first-after-a-key.txt"), a_file("second-after-a-key.txt"));
    key_goes_down(cx, handle, "backspace");
    let_go_on(cx, handle, "chat-field", first.clone());
    // The chip of the first file changed the field's box; a key is typed again and the next file is let go on the field where it stands now.
    key_goes_down(cx, handle, "backspace");
    let_go_on(cx, handle, "chat-field", second.clone());
    assert_eq!(attached(cx, &view), [first.to_string_lossy().into_owned(), second.to_string_lossy().into_owned()], "both files are taken, in the order they came");
}
