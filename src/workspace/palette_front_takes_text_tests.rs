//! The name of a file (`⌘↵` on its row in the search) or a line of the history that is picked in the search goes on the line of the pane in front, where that is a Thread or a Terminal. Where the window has no
//! tab, or the pane in front is the Browser (which has no field and no screen), the press has nowhere to go and says so (`Reason::NoPaneToTakeIt`) where it used to do nothing, or to type into a shell that
//! nobody sees. Enter on the row of a file opens the file instead (`card::preview::found_file_tests`), which needs no pane to take text.
//! The Browser's own pane is the same question (`pane.browser`), which only a window with a page can ask.

use crate::palette::Choice;
use crate::reasons::{Reason, Spot};
use gpui_kit::TestAppContext;

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;

#[gpui_kit::test]
fn a_file_or_a_history_line_picked_in_a_window_with_no_tab_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| quiet_workspace(window, cx));
    assert!(!view.read_with(cx, |ws, _| ws.front_takes_text()), "a window with no tab has no pane to take text");
    // Mended to the new fact: Enter on the row of a file opens the file now, so what has nowhere to go is its name, which the other key of the row (`⌘↵`, `alternate`) takes to the prompt.
    let file = Choice::File(std::path::PathBuf::from("/tmp/a.rs"));
    for (what, choice, alternate) in [("the name of a file", file, true), ("a history line", Choice::History("ls".to_string()), false)] {
        let _ = handle.update(cx, |_, window, cx| {
            view.update(cx, |ws, cx| {
                ws.notices.dismiss();
                ws.run_choice(choice, alternate, false, window, cx);
            })
        });
        let said = view.read_with(cx, |ws, _| ws.notice_text_for_test());
        assert_eq!(said.as_deref(), Some(Reason::NoPaneToTakeIt.at(Spot::Notice)), "{what} that nothing takes says why");
    }
    assert!(view.read_with(cx, |ws, _| ws.preview_path().is_none()), "the key that takes the name opens no file");
}

#[gpui_kit::test]
fn a_tab_with_a_terminal_in_front_takes_text(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "shell", window, cx);
        ws.active = 0;
        ws
    });
    assert!(view.read_with(cx, |ws, _| ws.front_takes_text()), "a Terminal takes the name of a file on its line");
}
