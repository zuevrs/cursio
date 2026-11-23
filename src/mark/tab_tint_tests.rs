//! The colour of the picture on a tab's card, from the setting that chooses it (b3324 `tab_icon_tint`, Rex Beta's tint source for the mark of a tab). A tab icon that shows its colour (`tab_icon_colour`) is, with the
//! tint `accent`, the picture in the look's accent and, with `terminal`, in the text colour of the Terminal, each read on the quiet tile as every colour of a mark is (`widgets::brand_ink`); `off` is what a tab icon
//! always was. The colour rule still says WHEN: where it takes the colour away the tile is the muted one whatever the tint says, and a colour or a picture a person chose stays. A card that is no tab's (the head of a
//! pane) is not tinted, and the choice of the shell icons that gives a program's picture a colour of its own (`themed`) is the more particular of the two. What is read is a relation between the paint and the look's own
//! numbers, and never a number of a look.

use super::*;
use crate::config::{ShellIcons, TabIconTint};
use crate::theme::{Theme, contrast, schemes, to_hsla};
use crate::widgets::{Face, Painted, Place, READS, Tint, brand_ink, card_painted, quiet_tile};

/// Puts both settings back to what a window that has not been told anything has, whatever happens in the test.
pub(super) struct Untold;

impl Drop for Untold {
    fn drop(&mut self) {
        set_tab_icon_tint(TabIconTint::Off);
        set_shell_icons(ShellIcons::Drawn);
    }
}

pub(super) const GREY: Tint = Tint { rgb: crate::workspace::SHELL_GREY, chosen: false };

/// The card of a tab in its strip, in front: a card of a stack, which is what every tab icon is.
pub(super) fn tab_card() -> Place {
    stack::front(stack::STRIP)
}

/// The head of a pane: one tile that is no card of a stack.
fn head() -> Place {
    Place::square(24.0, 6.0)
}

pub(super) fn paint(theme: Theme, tint: TabIconTint, shell: ShellIcons, place: Place, face: &Face, tile_tint: Tint, colour: bool) -> Painted {
    set_tab_icon_tint(tint);
    set_shell_icons(shell);
    card_painted(place, tile_tint, face, colour, theme)
}

#[test]
fn a_window_that_has_been_told_nothing_tints_nothing_and_a_test_thread_has_its_own_setting() {
    assert_eq!(tab_icon_tint(), TabIconTint::Off);
    set_tab_icon_tint(TabIconTint::Terminal);
    assert_eq!(tab_icon_tint(), TabIconTint::Terminal);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            assert_eq!(tab_icon_tint(), TabIconTint::Off, "another thread has not been told");
            set_tab_icon_tint(TabIconTint::Accent);
            assert_eq!(tab_icon_tint(), TabIconTint::Accent);
        });
    });
    assert_eq!(tab_icon_tint(), TabIconTint::Terminal, "and what it sets is not read here");
    set_tab_icon_tint(TabIconTint::Off);
}

#[test]
fn the_accent_and_the_terminal_paint_the_picture_of_every_tab_icon_in_their_colour_read_on_the_tile() {
    let _back = Untold;
    let faces = [
        (Face::Logo("cursio/logo-claude.svg"), Tint { rgb: auto_rgb("Claude Code"), chosen: false }),
        (Face::Glyph(programs::CRATE), GREY),
        (Face::Glyph(crate::assets::PROMPT), GREY),
        (Face::Initials("AI".into()), Tint { rgb: auto_rgb("Aider"), chosen: false }),
    ];
    let (mut accent_moves, mut terminal_moves, mut they_differ) = (false, false, false);
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let quiet = quiet_tile(theme);
        for (face, tint) in &faces {
            let at = |source: TabIconTint| paint(theme, source, ShellIcons::Drawn, tab_card(), face, *tint, true);
            let (off, accent, terminal) = (at(TabIconTint::Off), at(TabIconTint::Accent), at(TabIconTint::Terminal));
            assert_eq!(accent.on, brand_ink(theme.accent, quiet, theme.text), "{}: accent is the look's accent, read on the tile", scheme.name);
            assert_eq!(terminal.on, brand_ink(to_hsla(theme.term.fg), quiet, theme.text), "{}: terminal is the text colour of the Terminal, read on the tile", scheme.name);
            assert!(contrast(accent.on, quiet) >= READS && contrast(terminal.on, quiet) >= READS, "{}: the picture is seen on its tile", scheme.name);
            assert_eq!(accent.bands, None, "{}: one colour, never the bands of an original", scheme.name);
            assert_eq!(terminal.bands, None, "{}", scheme.name);
            accent_moves |= accent.on != off.on;
            terminal_moves |= terminal.on != off.on;
            they_differ |= accent.on != terminal.on;
        }
    }
    assert!(accent_moves && terminal_moves, "somewhere the tint changes what a tab icon is drawn in");
    assert!(they_differ, "and somewhere the two sources are two colours");
}

#[test]
fn off_is_what_a_tab_icon_always_was_and_the_head_of_a_pane_is_no_tab_icon() {
    let _back = Untold;
    let face = Face::Logo("cursio/logo-claude.svg");
    let tint = Tint { rgb: auto_rgb("Claude Code"), chosen: false };
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        for place in [tab_card(), Place { depth: 1, ..tab_card() }, head()] {
            let off = paint(theme, TabIconTint::Off, ShellIcons::Drawn, place, &face, tint, true);
            for source in [TabIconTint::Accent, TabIconTint::Terminal] {
                let tinted = paint(theme, source, ShellIcons::Drawn, place, &face, tint, true);
                if place.in_stack {
                    assert_eq!(tinted.plate, off.plate, "{}: only the picture is tinted, the card is the look's own", scheme.name);
                } else {
                    assert_eq!(tinted, off, "{}: the head of a pane is no tab icon, and it is as it was with {source:?}", scheme.name);
                }
            }
        }
    }
}

#[test]
fn where_the_colour_rule_takes_the_colour_away_the_tile_is_the_muted_one_whatever_the_tint_and_what_was_chosen_stays() {
    let _back = Untold;
    let face = Face::Logo("cursio/logo-claude.svg");
    let agent = Tint { rgb: auto_rgb("Claude Code"), chosen: false };
    let chosen = Tint { rgb: TINTS[0].1, chosen: true };
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let at = |source: TabIconTint, tint: Tint, colour: bool| paint(theme, source, ShellIcons::Drawn, tab_card(), &face, tint, colour);
        let muted = at(TabIconTint::Accent, agent, false);
        assert_eq!(muted.on, theme.text_dim, "{}: the muted ink of the look, as `tab_icon_colour = never` leaves a mark", scheme.name);
        assert_eq!(muted, at(TabIconTint::Terminal, agent, false), "{}: the tint has nothing to say where the colour is taken away", scheme.name);
        for source in [TabIconTint::Accent, TabIconTint::Terminal] {
            assert_eq!(at(source, chosen, true), at(TabIconTint::Off, chosen, true), "{}: a colour a person chose is the same with {source:?}", scheme.name);
        }
    }
}

#[test]
fn the_choice_of_shell_icons_is_the_more_particular_and_wins_over_the_tint_for_a_programs_picture() {
    let _back = Untold;
    let program = Face::Glyph(programs::CRATE);
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let alone = paint(theme, TabIconTint::Off, ShellIcons::Themed, tab_card(), &program, GREY, true);
        for source in [TabIconTint::Accent, TabIconTint::Terminal] {
            assert_eq!(paint(theme, source, ShellIcons::Themed, tab_card(), &program, GREY, true), alone, "{}: themed with the tint {source:?}", scheme.name);
        }
        // `drawn` and `plain` say nothing of colour: the tint colours the program's picture then, as it does every other.
        for icons in [ShellIcons::Drawn, ShellIcons::Plain] {
            let tinted = paint(theme, TabIconTint::Terminal, icons, tab_card(), &program, GREY, true);
            assert_eq!(tinted.on, brand_ink(to_hsla(theme.term.fg), quiet_tile(theme), theme.text), "{}: {icons:?}", scheme.name);
        }
    }
}
