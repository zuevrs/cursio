//! The ten lines of the palette for copy mode (`Command::CopyModeEnter` and the nine after it, b4267) in a window of GPUI's test platform: they are listed while a Terminal pane has the keyboard and
//! over no other pane, each reaches the mode of the pane in front, and none has a key of its own. That each does what its key does is pinned on a screen with no window, in `copy_mode::tests`.

use super::chrome_window_tests::{a_thread, hear, scene};
use super::float_window_tests::{open, run};
use super::*;
use crate::copy_mode::{Kind, Note, Way};
use gpui_kit::TestAppContext;

const TEN: [Command; 10] = [
    Command::CopyModeEnter,
    Command::CopyModeExit,
    Command::CopyModeMove,
    Command::CopyModeSearch,
    Command::CopyModeFind,
    Command::CopyModeRepeatFind,
    Command::CopyModeSelect,
    Command::CopyModeSwapEnds,
    Command::CopyModeCount,
    Command::CopyModeCopy,
];

/// Which of the ten the palette lists now.
fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<Command> {
    cx.update(|cx| {
        let entries = view.read(cx).palette_entries(cx);
        TEN.into_iter().filter(|command| entries.iter().any(|entry| entry.choice == Choice::Command(*command))).collect()
    })
}

fn ask(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<Workspace>, command: Command) {
    run(cx, handle, view, |ws, window, cx| ws.run_command(command, window, cx));
}

/// What the mode of the pane says, or none when the pane is not in the mode.
fn mode_of(cx: &mut TestAppContext, view: &Entity<Workspace>, id: PaneId) -> Option<crate::copy_mode::Status> {
    cx.update(|cx| {
        let pane = &view.read(cx).panes[&id];
        let terminal = pane.terminal.read(cx);
        let term = terminal.term.lock();
        pane.view.read(cx).copy_mode.as_ref().map(|state| state.status(&term))
    })
}

#[test]
fn there_are_ten_lines_each_a_line_of_the_mode_with_a_sentence_and_no_key_of_its_own() {
    let lines: Vec<_> = TEN.iter().map(|command| command.copy_mode_line().expect("a line of the mode")).collect();
    for (at, line) in lines.iter().enumerate() {
        assert!(!lines[..at].contains(line), "{line:?} stands for two commands");
    }
    for command in TEN {
        assert_eq!(Command::ALL.iter().filter(|each| **each == command).count(), 1, "{command:?} is listed once in the table");
        assert!(command.title().starts_with("Copy mode: "), "{command:?} is {}", command.title());
        assert!(command.detail().is_some_and(|sentence| !sentence.is_empty()), "{command:?} has its sentence");
        assert_eq!(command.key_id(), None, "{command:?} has no row of the table of keys written for it");
        assert_eq!(command.shortcut(), None, "{command:?} has no key of its own");
        assert!(command.bind_id().is_some(), "{command:?} has the row that every line of the palette has, to be given a key");
    }
    assert_eq!(Command::CopyMode.copy_mode_line(), None, "the one line that goes both ways is not one of the ten");
}

#[gpui_kit::test]
fn the_ten_lines_are_listed_while_a_terminal_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, &[&[7781, 7782], &[7783]]);
    assert_eq!(listed(cx, &view), TEN.to_vec(), "a Terminal is in front");
}

#[gpui_kit::test]
fn none_of_the_ten_lines_is_listed_over_a_thread_and_one_that_is_run_there_says_why_it_cannot(cx: &mut TestAppContext) {
    let (_guard, handle, view) = scene(cx, 1000.0, &[7784, 7785], None, None);
    hear(cx, handle, &view, 7785, &a_thread(7785, "Done."));
    run(cx, handle, &view, |ws, window, cx| ws.focus_pane(7785, window, cx));
    assert!(cx.update(|cx| view.read(cx).panes[&7785].shows_chat()), "pane 7785 shows a Thread");
    assert_eq!(listed(cx, &view), Vec::<Command>::new(), "a Thread has no screen to go over");
    assert!(
        cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| entry.choice == Choice::Command(Command::CopyMode))),
        "the one line that goes both ways stays, and says why it cannot"
    );
    ask(cx, handle, &view, Command::CopyModeSelect);
    let said = cx.update(|cx| view.read(cx).panes[&7785].note.as_ref().map(|note| note.text.clone()));
    assert_eq!(said.as_deref(), Some("Copy mode is for a terminal"), "a line that is run there says so, as the one line does");
}

#[gpui_kit::test]
fn each_line_reaches_the_mode_of_the_pane_in_front_and_one_that_needs_the_mode_takes_the_pane_into_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[7791, 7792]]);
    assert!(mode_of(cx, &view, 7791).is_none(), "the pane is not in the mode");
    // A line that ends the mode has nothing to end, and says nothing.
    ask(cx, handle, &view, Command::CopyModeExit);
    assert!(mode_of(cx, &view, 7791).is_none());
    assert!(cx.update(|cx| view.read(cx).panes[&7791].note.is_none()), "and the window has nothing to say about it");
    // One that selects takes the pane into the mode and begins the selection, as the key does there.
    ask(cx, handle, &view, Command::CopyModeSelect);
    assert_eq!(mode_of(cx, &view, 7791).map(|status| status.selecting), Some(Some(Kind::Char)), "the pane is in the mode and selects by character");
    assert!(mode_of(cx, &view, 7792).is_none(), "the other pane of the tab is not touched");
    // The line that enters leaves a mode that is on as it is, the selection too.
    ask(cx, handle, &view, Command::CopyModeEnter);
    assert_eq!(mode_of(cx, &view, 7791).map(|status| status.selecting), Some(Some(Kind::Char)));
    // The line that searches opens the line that a search is typed in; the one that finds waits for its letter instead.
    ask(cx, handle, &view, Command::CopyModeSearch);
    assert_eq!(mode_of(cx, &view, 7791).and_then(|status| status.typing), Some((Way::Forward, String::new())));
    ask(cx, handle, &view, Command::CopyModeFind);
    let status = mode_of(cx, &view, 7791).expect("the mode");
    assert_eq!((status.typing, status.finding), (None, Some((Way::Forward, false))), "the last line given is the one that waits");
    // Select again lets the selection go; a copy with nothing selected says so and the mode goes on.
    ask(cx, handle, &view, Command::CopyModeSelect);
    ask(cx, handle, &view, Command::CopyModeCopy);
    let status = mode_of(cx, &view, 7791).expect("the mode goes on");
    assert_eq!((status.selecting, status.note), (None, Some(Note::NothingSelected)));
    // And the line that ends the mode ends it.
    ask(cx, handle, &view, Command::CopyModeExit);
    assert!(mode_of(cx, &view, 7791).is_none(), "the mode is over");
}
