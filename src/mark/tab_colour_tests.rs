//! When the icon of a tab shows its colour (`tab_icon_colour`, `build117` t3): the one rule the strip, the list of tabs and the overview ask, and what
//! an icon is made of where the colour is taken away (the quiet tile with the picture in the muted ink), for every look and every theme.

use super::*;
use crate::config::TabIconColour;
use crate::theme::{Theme, contrast, schemes};
use crate::vendors::MarkInk;
use crate::widgets::{painted, painted_in, quiet_tile};
use gpui_kit::Hsla;

const ALL: [TabIconColour; 4] = [TabIconColour::Always, TabIconColour::ActivePanes, TabIconColour::ActiveTabs, TabIconColour::Never];

/// Every theme the window can have: each scheme, and each with its glass.
fn themes() -> Vec<(String, Theme)> {
    let mut all = Vec::new();
    for scheme in schemes::all() {
        all.push((scheme.name.to_string(), Theme::from_scheme(scheme)));
        all.push((format!("{} (glass)", scheme.name), Theme::from_scheme(scheme).glassy()));
    }
    all
}

#[test]
fn the_rule_is_one_table_of_what_is_in_front_and_what_is_not() {
    use TabIconColour::*;
    // The rule, whether the tab is in front, whether the icon is the pane's that has the keyboard, and whether the colour shows.
    let table = [
        (Always, false, false, true),
        (Always, false, true, true),
        (Always, true, false, true),
        (Always, true, true, true),
        (ActiveTabs, false, false, false),
        (ActiveTabs, false, true, false),
        (ActiveTabs, true, false, true),
        (ActiveTabs, true, true, true),
        (ActivePanes, false, false, false),
        (ActivePanes, false, true, false),
        (ActivePanes, true, false, false),
        (ActivePanes, true, true, true),
        (Never, false, false, false),
        (Never, false, true, false),
        (Never, true, false, false),
        (Never, true, true, false),
    ];
    for (rule, tab, pane, shows) in table {
        assert_eq!(colour_shows(rule, tab, pane), shows, "{rule:?}, tab in front {tab}, pane with the keyboard {pane}");
    }
    assert_eq!(table.len(), ALL.len() * 4, "every rule is asked all four ways");
}

#[test]
fn what_active_panes_colours_is_a_part_of_what_active_tabs_colours_and_always_is_the_whole() {
    for (tab, pane) in [(false, false), (false, true), (true, false), (true, true)] {
        let shows = |rule| colour_shows(rule, tab, pane);
        assert!(shows(TabIconColour::Always), "always colours every icon");
        assert!(!shows(TabIconColour::Never), "never colours none");
        assert!(!shows(TabIconColour::ActivePanes) || shows(TabIconColour::ActiveTabs), "an icon coloured for its pane is coloured for its tab");
    }
}

#[test]
fn the_default_rule_colours_everything_so_that_a_window_that_says_nothing_is_drawn_as_it_always_was() {
    assert_eq!(TabIconColour::default(), TabIconColour::Always);
    for (tab, pane) in [(false, false), (false, true), (true, false), (true, true)] {
        assert!(colour_shows(TabIconColour::default(), tab, pane));
    }
}

#[test]
fn with_the_colour_asked_for_a_mark_is_painted_as_it_was_in_every_look_and_theme() {
    let inks = [MarkInk::Solid(0xD97757), MarkInk::Gradient(&[0x4285F4, 0xEA4335, 0xFBBC05]), MarkInk::Mono];
    for (name, theme) in themes() {
        for look in [AgentIcons::Plain, AgentIcons::Brand, AgentIcons::Colour] {
            for ink in inks {
                assert_eq!(painted_in(look, ink, theme, true), painted(look, ink, theme), "{name}: {look:?} {ink:?}");
            }
        }
    }
}

#[test]
fn without_the_colour_a_mark_that_has_one_is_the_quiet_tile_with_its_picture_in_the_muted_ink() {
    for (name, theme) in themes() {
        for look in [AgentIcons::Brand, AgentIcons::Colour] {
            for ink in [MarkInk::Solid(0xD97757), MarkInk::Solid(0x10A37F), MarkInk::Gradient(&[0x4285F4, 0xEA4335, 0xFBBC05])] {
                let grey = painted_in(look, ink, theme, false);
                assert_eq!(grey.plate, quiet_tile(theme), "{name}: {look:?} {ink:?}: the plate is the quiet one");
                assert_eq!(grey.on, theme.text_dim, "{name}: {look:?} {ink:?}: the picture is in the muted ink");
                assert!(!grey.shaded && grey.bands.is_none(), "{name}: {look:?} {ink:?}: no fill of the colour and no bands of it");
                assert_ne!(grey, painted(look, ink, theme), "{name}: {look:?} {ink:?}: it is not the coloured one");
            }
        }
    }
}

#[test]
fn a_look_with_no_colour_and_a_mark_with_none_have_nothing_to_take_away() {
    for (name, theme) in themes() {
        for ink in [MarkInk::Solid(0xD97757), MarkInk::Gradient(&[0x4285F4, 0xEA4335]), MarkInk::Mono] {
            assert_eq!(painted_in(AgentIcons::Plain, ink, theme, false), painted(AgentIcons::Plain, ink, theme), "{name}: plain is plain whatever is asked: {ink:?}");
        }
        for look in [AgentIcons::Brand, AgentIcons::Colour] {
            assert_eq!(painted_in(look, MarkInk::Mono, theme, false), painted(look, MarkInk::Mono, theme), "{name}: {look:?}: a mark with no colour of its own is left alone");
        }
    }
}

#[test]
fn the_muted_ink_is_seen_on_the_quiet_tile_in_every_theme() {
    for (name, theme) in themes() {
        let (tile, ink) = (quiet_tile(theme), Hsla { a: 1.0, ..theme.text_dim });
        assert!(contrast(ink, tile) >= crate::widgets::READS, "{name}: the grey picture is seen on its tile at {:.2} to 1", contrast(ink, tile));
    }
}
