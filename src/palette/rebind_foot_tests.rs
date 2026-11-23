//! `⌘↵` on the row of a command whose key can be changed (Rex Beta's palette says it in its foot, `⌘↵ Change Keybinding`): the pick goes to the recorder of that
//! command's key, as a pick of `Change keybinding...` does; the foot says so; and a command that has no key to change keeps `⌘↵` as it was.

use super::*;
use crate::theme::Appearance;
use gpui_kit::TestAppContext;
use std::{cell::RefCell, rc::Rc};

/// A palette of the one row `entry`, pressed once (`alternate` is `⌘↵`): the choices that it asked the window to run, and what its foot said before.
fn pressed(cx: &mut TestAppContext, entry: Entry, alternate: bool) -> (Vec<Choice>, Vec<(&'static str, &'static str)>) {
    let (handle, palette) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| Palette::chat_agents(vec![entry], "none".to_string(), Theme::new(Appearance::Dark), window, cx))
        })
        .expect("a window")
    });
    let heard = Rc::new(RefCell::new(Vec::new()));
    let ears = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&palette, move |_, event: &PaletteEvent, _| {
            if let PaletteEvent::Run { choice, .. } = event {
                ears.borrow_mut().push(choice.clone());
            }
        })
    });
    let foot = cx.update(|cx| palette.read(cx).footer_keys());
    handle.update(cx, |_, window, cx| palette.update(cx, |palette, cx| palette.run(0, alternate, false, window, cx))).expect("the window is open");
    let choices = heard.borrow().clone();
    (choices, foot)
}

#[gpui_kit::test]
fn command_return_on_a_command_with_a_key_to_change_asks_for_the_recorder_of_that_key(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (with_command, _) = pressed(cx, Entry::command(Command::NextTab), true);
    assert_eq!(with_command, [Choice::Rebind(Command::NextTab)], "the key of `Next tab` is what is changed: the same pick as the list `Change keybinding...` makes");
    let (plain, _) = pressed(cx, Entry::command(Command::NextTab), false);
    assert_eq!(plain, [Choice::Command(Command::NextTab)], "Return alone still runs the command");
}

#[gpui_kit::test]
fn the_foot_of_such_a_row_says_what_command_return_does(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (_, foot) = pressed(cx, Entry::command(Command::NextTab), false);
    assert_eq!(foot.first(), Some(&("\u{21b5}", "run")), "Return is said first, and it runs");
    assert!(foot.contains(&(command_key::split(), "change key")), "the key that the row takes for a change of its key is said: {foot:?}");
}

#[gpui_kit::test]
fn a_command_with_no_key_to_change_is_run_by_command_return_as_before_and_its_foot_says_nothing_of_a_key(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    // Mended to the new fact (b3549): `Release notes`, which stood here, has a row of its own now (every command that the palette lists has one, `keymap/commands.rs`). `Zoom` is a
    // line of the Mac's menu bar that the palette lists only where a window has no menu bar, so on a Mac it has no row on the Keyboard page.
    assert!(Command::ZoomWindow.bind_id().is_none());
    let (heard, foot) = pressed(cx, Entry::command(Command::ZoomWindow), true);
    assert_eq!(heard, [Choice::Command(Command::ZoomWindow)]);
    assert!(foot.iter().all(|(_, does)| *does != "change key"), "{foot:?}");
}
