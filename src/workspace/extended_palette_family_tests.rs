//! The extended palette for one family of looks (`extended_palette_dark` and `extended_palette_light`, b3499): a window in a dark look wears the table when the dark switch is on and
//! xterm's colours when it is off, whatever the light one says, and the other way round; a change of look from one family to the other takes the table up or puts it down with the
//! family; a window that opens later is dressed by the word of its own family from its first frame; and the palette's command turns the switch of the look that is in use.
//! The window is GPUI's test platform and the pane a stand-in, as in `extended_palette_tests`.
use super::*;
use crate::palette::{Command, Show};
use crate::theme::TermPalette;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::{cell::RefCell, rc::Rc};

const DARK_LOOK: &str = "nord";
const LIGHT_LOOK: &str = "solarized-light";

fn quiet_window(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "quiet", window, cx);
        ws.focus_current(window, cx);
        ws
    })
}

/// What the shell does when the file's words change: the window is put in the two switches, and drawn again.
fn set(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, dark: bool, light: bool) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_extended_palettes(dark, light, window, cx))).unwrap();
    cx.run_until_parked();
}

fn put_on(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: &'static str) -> TermPalette {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_scheme(schemes::find(id).expect("a look of the table"), window, cx))).unwrap();
    workspace.read_with(cx, |ws, _| ws.theme.term)
}

#[gpui_kit::test]
fn a_window_wears_the_table_only_when_the_switch_of_its_own_family_is_on(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = quiet_window(cx);
    // Dark on, light off.
    set(cx, handle, &workspace, true, false);
    assert!(put_on(cx, handle, &workspace, DARK_LOOK).extended.is_some(), "a dark look wears the table when the dark switch is on");
    assert!(put_on(cx, handle, &workspace, LIGHT_LOOK).extended.is_none(), "and a light look wears xterm's, as the light switch is off");
    // Light on, dark off: the other way round, in the same window.
    set(cx, handle, &workspace, false, true);
    assert!(put_on(cx, handle, &workspace, LIGHT_LOOK).extended.is_some(), "a light look wears the table when the light switch is on");
    assert!(put_on(cx, handle, &workspace, DARK_LOOK).extended.is_none(), "and a dark look wears xterm's");
    // Both on, both off.
    set(cx, handle, &workspace, true, true);
    assert!(put_on(cx, handle, &workspace, DARK_LOOK).extended.is_some() && put_on(cx, handle, &workspace, LIGHT_LOOK).extended.is_some());
    set(cx, handle, &workspace, false, false);
    assert!(put_on(cx, handle, &workspace, LIGHT_LOOK).extended.is_none() && put_on(cx, handle, &workspace, DARK_LOOK).extended.is_none());
}

#[gpui_kit::test]
fn the_switch_of_the_other_family_changes_nothing_for_the_look_that_is_worn(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = quiet_window(cx);
    // MENDED to the new fact: a window that nothing was said to wears the look's table, so this begins from both switches off, as the window began before the default was turned on.
    set(cx, handle, &workspace, false, false);
    let worn = put_on(cx, handle, &workspace, DARK_LOOK);
    assert!(worn.extended.is_none());
    let before = workspace.read_with(cx, |ws, _| ws.theme);
    set(cx, handle, &workspace, false, true);
    assert_eq!(workspace.read_with(cx, |ws, _| ws.theme), before, "turning the light switch on while a dark look is worn dresses the window as it was");
    set(cx, handle, &workspace, true, true);
    assert!(workspace.read_with(cx, |ws, _| ws.theme.term.extended.is_some()), "and the dark one dresses it");
}

#[gpui_kit::test]
fn a_window_that_opens_later_is_dressed_by_the_word_of_its_own_family_from_its_first_frame(cx: &mut TestAppContext) {
    let _ = cx;
    let (dark, light) = (schemes::find(DARK_LOOK).unwrap(), schemes::find(LIGHT_LOOK).unwrap());
    let look = Look::new(dark, false).with_extended_palettes(true, false);
    assert!(look.dress(dark).term.extended.is_some() && look.dress(light).term.extended.is_none());
    let look = Look::new(dark, false).with_extended_palettes(false, true);
    assert!(look.dress(dark).term.extended.is_none() && look.dress(light).term.extended.is_some());
    assert!(look.extended_in(Appearance::Light) && !look.extended_in(Appearance::Dark));
}

#[gpui_kit::test]
fn the_command_turns_the_switch_of_the_look_in_use_and_says_the_state_of_that_one(cx: &mut TestAppContext) {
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
    let row = |cx: &mut TestAppContext| workspace.read_with(cx, |ws, _| {
        let entry = ws.command_entry(Command::ToggleExtendedPalette, &[]);
        (entry.title, entry.show)
    });
    let press = |cx: &mut TestAppContext| {
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::ToggleExtendedPalette, window, cx))).unwrap();
        cx.run_until_parked();
    };
    // The dark switch is on and the light one is off: a dark look says Disable, a light look says Enable.
    set(cx, handle, &workspace, true, false);
    put_on(cx, handle, &workspace, DARK_LOOK);
    assert_eq!(row(cx), ("Disable extended palette".to_string(), Show::On));
    press(cx);
    assert_eq!(heard.borrow().last(), Some(&Pick::ExtendedPaletteDark(false)), "a dark look turns the dark switch off");
    put_on(cx, handle, &workspace, LIGHT_LOOK);
    assert_eq!(row(cx), ("Enable extended palette".to_string(), Show::Nothing));
    press(cx);
    assert_eq!(heard.borrow().last(), Some(&Pick::ExtendedPaletteLight(true)), "a light look turns the light switch on");
    assert_eq!(heard.borrow().len(), 2, "one word each, and nothing else");
}
