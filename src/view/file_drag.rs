//! Files carried over a window by the system (`ExternalPaths`), and the pointer that the window is not told of.
//!
//! A window is told of a drag of files by the drag alone (`FileDropEvent`): no move of the pointer comes with it. A key pressed just before leaves
//! the window in keyboard mode (`Window::last_input_was_keyboard`), in which no element is hovered, and a drop is taken by the hovered element
//! only: files let go on a pane right after a key were let go on nothing. `wake_the_pointer` ends the keyboard mode as soon as files are over
//! the window, as a move of the pointer does: the pointer is what carries them.
use gpui_kit::{App, DragMoveEvent, ExternalPaths, MouseButton, MouseMoveEvent, PlatformInput, Window};

/// For the listener of `on_drag_move::<ExternalPaths>` of any element: it is called for every move of a drag of files, whichever element is under
/// it, so one element that has it serves the window. Where the window is in keyboard mode the pointer moves to where the files are, once.
pub(crate) fn wake_the_pointer(event: &DragMoveEvent<ExternalPaths>, window: &mut Window, cx: &mut App) {
    if !window.last_input_was_keyboard() {
        return;
    }
    let (position, modifiers) = (event.event.position, event.event.modifiers);
    // Not inside of the move that is being told of: it is on its way through the elements, and a move sent from in there finds none to take it.
    window.defer(cx, move |window, cx| {
        if window.last_input_was_keyboard() {
            window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: Some(MouseButton::Left), modifiers }), cx);
        }
    });
}
