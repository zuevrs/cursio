//! The tint of the Glass and what happens to the Glass when the look changes (`build119`, t4): a scheme or a mode that is put on while the window
//! is Glass keeps the glass and has the new look's fills and tint in the same frame, in each of the schemes of the catalogue; Classic keeps none
//! through the same changes; and a look that is read from a file cannot be transparent, so nothing of a file can make the glass unreadable.

use super::*;
#[cfg(unix)]
use crate::config::InterfaceStyle;
use crate::glass_style::{GLASS_DARK, PANEL_DARK, tint_alpha};
#[cfg(unix)]
use crate::glass_style::{GLASS_LIGHT, PANEL_LIGHT, SIDE_DARK, SIDE_LIGHT};
use crate::theme::schemes;
#[cfg(unix)]
use crate::workspace::door_tests::quiet_workspace;
#[cfg(unix)]
use crate::workspace::popover_kit::window;
#[cfg(unix)]
use gpui_kit::TestAppContext;

#[cfg(unix)]
fn put_on(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, id: &str) {
    let scheme = schemes::find(id).expect("a scheme of the catalogue");
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_scheme(scheme, window, cx))).unwrap();
}

#[cfg(unix)]
fn wear(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, style: InterfaceStyle) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_interface_style(style, window, cx))).unwrap();
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_scheme_or_a_mode_put_on_while_the_glass_is_on_keeps_the_glass_and_has_the_new_looks_fills_and_tint_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    wear(cx, handle, &workspace, InterfaceStyle::Glass);
    let theme = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).theme);
    assert!(theme(cx).glass);
    // Every scheme of the catalogue in turn, dark and light as they come, and each one is read at once (no frame is drawn between the change
    // and the reading): the glass is still on, the fills are the new mode's, and the tint is the new mode's and the new scheme's.
    let mut modes = Vec::new();
    for scheme in schemes::all() {
        put_on(cx, handle, &workspace, scheme.id);
        let worn = theme(cx);
        let dark = scheme.family == Appearance::Dark;
        assert_eq!(worn.scheme, scheme.id, "{}", scheme.name);
        assert!(worn.glass, "{}: the glass stays on through a change of scheme", scheme.name);
        let (pane, side, panel) = if dark { (GLASS_DARK, SIDE_DARK, PANEL_DARK) } else { (GLASS_LIGHT, SIDE_LIGHT, PANEL_LIGHT) };
        assert!((worn.card.a - pane).abs() < 1e-6, "{}: the pane keeps {pane} of itself, has {}", scheme.name, worn.card.a);
        assert!((worn.glass_fills.side.a - side).abs() < 1e-6, "{}: the sidebar", scheme.name);
        assert!((worn.glass_fills.panel.a - panel).abs() < 1e-6, "{}: the panels", scheme.name);
        assert_eq!(worn.tint[3], tint_alpha(dark), "{}: the tint of the glass is the table's for the mode", scheme.name);
                assert!(worn.glass_fills.top.a > 0.0, "{}: the lighter top edge is made for the new look", scheme.name);
        modes.push(dark);
    }
    assert!(modes.contains(&true) && modes.contains(&false), "the catalogue has both modes, and the walk went through both");
    // A flip from a dark scheme to a light one and back, with nothing between: the same, both ways.
    for id in ["dark", "light", "dark", "light"] {
        put_on(cx, handle, &workspace, id);
        let worn = theme(cx);
        assert!(worn.glass && worn.scheme == id, "{id}");
        assert_eq!(worn.tint[3], tint_alpha(id == "dark"), "{id}");
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn classic_keeps_no_glass_through_the_same_changes_and_a_style_put_on_after_one_is_the_looks_own(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let theme = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).theme);
    // MENDED to the new fact: a window that nothing was said to wears the look's table of colours 16 to 255, which is no part of the scheme as it always was; this walk is about the glass, so it begins in xterm's.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_extended_palettes(false, false, window, cx))).unwrap();
    for id in ["dark", "light", "nord", "dark"] {
        put_on(cx, handle, &workspace, id);
        let worn = theme(cx);
        assert!(!worn.glass && worn.glass_fills == crate::theme::GlassFills::none(), "{id}: Classic has none of the glass");
        assert_eq!(worn, Theme::from_scheme(schemes::find(id).unwrap()), "{id}: Classic is the scheme as it always was");
    }
    // The glass put on over a look that was put on before it is that look's glass, and Classic after it is that look again.
    put_on(cx, handle, &workspace, "nord");
    let classic = theme(cx);
    wear(cx, handle, &workspace, InterfaceStyle::Glass);
    let glass = theme(cx);
    assert_eq!(glass, Theme::from_scheme(schemes::find("nord").unwrap()).glassy(), "Nord with the glass on it");
    wear(cx, handle, &workspace, InterfaceStyle::Classic);
    assert_eq!(theme(cx), classic, "and Nord again");
}

fn scheme_text(background: &str) -> String {
    let ansi = (0..16u32).map(|n| format!("\"#{:02x}{:02x}80\"", n * 16, 255 - n * 16)).collect::<Vec<_>>().join(", ");
    format!("name = \"Hostile\"\nfamily = \"dark\"\nbackground = \"{background}\"\nforeground = \"#ffffff\"\nansi = [{ansi}]\n")
}

#[test]
fn a_look_that_is_read_from_a_file_cannot_be_transparent_so_nothing_in_a_file_can_make_the_glass_unreadable() {
    // A colour of a file is red, green and blue: an eight-digit colour with an alpha is refused, and so is a file that says one.
    assert!(crate::import::colour("#102030").is_some());
    assert!(crate::import::colour("#10203000").is_none(), "a colour with an alpha of nothing");
    assert!(crate::import::colour("#102030ff").is_none(), "and one with an alpha of all");
    assert!(crate::import::colour("rgba:10/20/30/00").is_none());
    assert!(crate::import::SchemeFile::parse("imported-hostile", &scheme_text("#102030")).is_ok());
    assert!(crate::import::SchemeFile::parse("imported-hostile", &scheme_text("#10203000")).is_err(), "a file whose background is transparent is no look");
    // And the look that is read is a colour of its own: the glass is made from it as from any other (the glass of a mid grey is in
    // `glass_contrast_tests`).
    let file = crate::import::SchemeFile::parse("imported-hostile", &scheme_text("#102030")).unwrap();
    assert_eq!(file.bg, [0x10, 0x20, 0x30]);
    let mut scheme = *schemes::default_for(Appearance::Dark);
    scheme.term.bg = alacritty_terminal::vte::ansi::Rgb { r: file.bg[0], g: file.bg[1], b: file.bg[2] };
    let theme = Theme::from_scheme(&scheme);
    let glass = theme.glassy();
    assert_eq!((glass.card.a, glass.glass_fills.panel.a), (GLASS_DARK, PANEL_DARK), "its glass lets the desktop through as the glass of any dark look does");
    assert_eq!(glass.tint[3], tint_alpha(true), "and has the tint of the one table");
}
