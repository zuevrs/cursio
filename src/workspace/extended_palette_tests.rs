//! The colours 16 to 255 of a window (`extended_palette`, build118 t3): a window that is put in the setting wears the table of its look in every pane and
//! says so to a script (`describe`), one that is taken out wears xterm's again, a change of look keeps the setting and makes the table of the new look,
//! a window that opens later is dressed in it from its first frame, and the palette's command asks the shell to write the key and changes nothing itself.
//! The window is GPUI's test platform and the pane a stand-in, as in the other window tests of the workspace.
use super::*;
use crate::palette::{Command, Show};
use crate::theme::TermPalette;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use alacritty_terminal::vte::ansi::Rgb;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::{cell::RefCell, rc::Rc};

fn quiet_window(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "quiet", window, cx);
        ws.focus_current(window, cx);
        ws
    })
}

/// What the shell does when the file's word changes: the window is put in the setting, and drawn again. Mended to the NEW fact (b3499): the word is one for each family of looks,
/// and this puts both in it, as the one key `extended_palette` does (the words of one family alone are the tests of `extended_palette_family_tests`).
fn set(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, on: bool) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_extended_palettes(on, on, window, cx))).unwrap();
    cx.run_until_parked();
}

fn term_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> TermPalette {
    workspace.read_with(cx, |ws, _| ws.theme.term)
}

fn told(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    workspace.read_with(cx, |ws, cx| ws.describe(cx))
}

#[gpui_kit::test]
fn the_window_wears_the_table_when_the_setting_is_on_and_xterms_colours_when_it_is_off(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = quiet_window(cx);
    // MENDED to the new fact: a window that nothing was said to wears the look's table (the setting is on until the file says off); xterm's colours are what a word of off gives.
    assert!(term_of(cx, &workspace).extended.is_some(), "it is on until it is told off");
    assert!(told(cx, &workspace).contains("\n256 colours: made from the look\n"), "{}", told(cx, &workspace));
    set(cx, handle, &workspace, false);
    assert_eq!(term_of(cx, &workspace).extended, None, "told off, the window wears xterm's");
    assert!(told(cx, &workspace).contains("\n256 colours: xterm's own\n"), "{}", told(cx, &workspace));
    assert_eq!(term_of(cx, &workspace).indexed(16), Rgb { r: 0, g: 0, b: 0 }, "colour 16 is black, as in xterm");

    set(cx, handle, &workspace, true);
    let on = term_of(cx, &workspace);
    assert!(on.extended.is_some(), "the window is dressed in the table");
    assert_eq!(on.indexed(16), on.bg, "colour 16 is the look's own ground");
    assert_eq!(on.indexed(231), on.fg, "and colour 231 its text");
    assert!(told(cx, &workspace).contains("\n256 colours: made from the look\n"), "{}", told(cx, &workspace));

    set(cx, handle, &workspace, false);
    assert_eq!(term_of(cx, &workspace).extended, None, "taken out, the window wears xterm's again");
    assert!(told(cx, &workspace).contains("\n256 colours: xterm's own\n"));
}

#[gpui_kit::test]
fn asking_twice_is_asking_once_and_only_the_table_moves(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = quiet_window(cx);
    set(cx, handle, &workspace, false);
    let before = term_of(cx, &workspace);
    set(cx, handle, &workspace, true);
    set(cx, handle, &workspace, true);
    let on = term_of(cx, &workspace);
    assert_ne!(before, on);
    assert!(on.extended.is_some());
    assert_eq!(TermPalette { extended: None, ..on }, before, "only the table moved");
}

#[gpui_kit::test]
fn a_change_of_look_keeps_the_setting_and_makes_the_table_of_the_new_look(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = quiet_window(cx);
    set(cx, handle, &workspace, true);
    let put_on = |cx: &mut TestAppContext, id: &'static str| {
        handle
            .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_scheme(schemes::find(id).expect("a look of the table"), window, cx)))
            .unwrap();
        term_of(cx, &workspace)
    };
    let (nord, solarized) = (put_on(cx, "nord"), put_on(cx, "solarized-light"));
    assert!(nord.extended.is_some() && solarized.extended.is_some(), "the setting stands across a change of look");
    assert!(!std::ptr::eq(nord.extended.unwrap(), solarized.extended.unwrap()), "each look has the table of its own colours");
    assert_eq!(solarized.indexed(16), solarized.bg, "and the light one begins at its paper");
    assert_eq!(put_on(cx, "nord").extended.map(|table| table as *const _), nord.extended.map(|table| table as *const _), "going back to a look is its table again, not a new one");
}

#[gpui_kit::test]
fn a_window_that_opens_later_is_dressed_in_the_setting_from_its_first_frame(cx: &mut TestAppContext) {
    let _ = cx;
    let scheme = schemes::find("nord").expect("nord is a look");
    let plain = Look::new(scheme, false).dress(scheme);
    let dressed = Look::new(scheme, false).with_extended_palettes(true, true).dress(scheme);
    assert_eq!(plain.term.extended, None);
    assert!(dressed.term.extended.is_some());
    assert_eq!(
        Theme { term: TermPalette { extended: None, ..dressed.term }, ..dressed },
        plain,
        "nothing of the chrome moved: the setting is the colours of the terminal's cube and greys and no more"
    );
}

#[gpui_kit::test]
fn the_command_asks_the_shell_to_write_the_key_and_says_the_state_it_goes_to(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = quiet_window(cx);
    let heard = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let ears = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                ears.borrow_mut().push(pick.clone());
            }
        })
    });
    let row = |cx: &mut TestAppContext, workspace: &Entity<Workspace>| {
        workspace.read_with(cx, |ws, _| {
            let entry = ws.command_entry(Command::ToggleExtendedPalette, &[]);
            (entry.title, entry.show)
        })
    };
    // MENDED to the new fact: a window that nothing was said to has the table on, so the line first offers to disable it and the first press turns it off.
    assert_eq!(row(cx, &workspace), ("Disable extended palette".to_string(), Show::On));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ToggleExtendedPalette, window, cx))).unwrap();
    cx.run_until_parked();
    // Mended to the NEW fact (b3499): the command turns the switch of the family of the look in use, and this window wears Cursio's dark one.
    assert_eq!(*heard.borrow(), [Pick::ExtendedPaletteDark(false)], "the command asks the shell to write the key, it draws nothing itself");
    assert!(term_of(cx, &workspace).extended.is_some(), "until the file says it");
    set(cx, handle, &workspace, false);
    assert_eq!(row(cx, &workspace), ("Enable extended palette".to_string(), Show::Nothing));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ToggleExtendedPalette, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().last(), Some(&Pick::ExtendedPaletteDark(true)));
}
