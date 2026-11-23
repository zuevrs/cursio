//! `shell_icons = "ink"` in the paint of a card (b3482; Rex Beta's `Use theme`, beside the `themed` that is his `Use theme accent`): the picture of a program on a pane that has no agent is drawn in the text colour of
//! the Terminal, read on the quiet tile as every colour of a mark is (`widgets::brand_ink`), where the colour shows; where the colour rule takes it away the tile is the muted one, a colour or a picture a person chose
//! stays, an agent's own mark stays, and the choice of the shell icons is the more particular of it and the tint of the tab icons (`tab_icon_tint`). What is read is a relation between the paint and the look's own
//! numbers, and never a number of a look.

use super::tab_tint_tests::{GREY, Untold, paint, tab_card};
use super::*;
use crate::config::{ShellIcons, TabIconTint};
use crate::theme::{Theme, contrast, schemes, to_hsla};
use crate::widgets::{Face, READS, Tint, brand_ink, quiet_tile};

#[test]
fn ink_paints_a_programs_picture_in_the_text_colour_of_the_terminal_and_leaves_what_was_chosen_and_the_agents_as_they_are() {
    let _back = Untold;
    let program = Face::Glyph(programs::CRATE);
    let chosen = Tint { rgb: TINTS[0].1, chosen: true };
    let claude = Face::Logo("cursio/logo-claude.svg");
    let agent = Tint { rgb: auto_rgb("Claude Code"), chosen: false };
    let mut moves = false;
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let quiet = quiet_tile(theme);
        let at = |icons: ShellIcons, tint: Tint, face: &Face, colour: bool| paint(theme, TabIconTint::Off, icons, tab_card(), face, tint, colour);
        let ink = at(ShellIcons::Ink, GREY, &program, true);
        let drawn = at(ShellIcons::Drawn, GREY, &program, true);
        assert_eq!(ink.on, brand_ink(to_hsla(theme.term.fg), quiet, theme.text), "{}: the text colour of the Terminal, read on the tile", scheme.name);
        assert!(contrast(ink.on, quiet) >= READS, "{}: the picture is seen on its tile", scheme.name);
        assert_eq!(ink.plate, drawn.plate, "{}: only the picture's colour moves", scheme.name);
        assert_eq!(ink, at(ShellIcons::Ink, GREY, &Face::Glyph(crate::assets::PROMPT), true), "{}: the prompt is a program's picture too", scheme.name);
        assert_eq!(at(ShellIcons::Ink, GREY, &program, false), at(ShellIcons::Themed, GREY, &program, false), "{}: where the colour is taken away it is the muted tile", scheme.name);
        assert_eq!(at(ShellIcons::Ink, chosen, &program, true), at(ShellIcons::Drawn, chosen, &program, true), "{}: a picture a person chose is the same", scheme.name);
        assert_eq!(at(ShellIcons::Ink, agent, &claude, true), at(ShellIcons::Drawn, agent, &claude, true), "{}: an agent's own mark is the same", scheme.name);
        moves |= ink.on != drawn.on;
    }
    assert!(moves, "somewhere the text of the Terminal is not what a program's picture was drawn in");
}

#[test]
fn ink_is_the_more_particular_and_wins_over_the_tint_for_a_programs_picture_as_themed_does() {
    let _back = Untold;
    let program = Face::Glyph(programs::CRATE);
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let alone = paint(theme, TabIconTint::Off, ShellIcons::Ink, tab_card(), &program, GREY, true);
        for source in [TabIconTint::Accent, TabIconTint::Terminal] {
            assert_eq!(paint(theme, source, ShellIcons::Ink, tab_card(), &program, GREY, true), alone, "{}: ink with the tint {source:?}", scheme.name);
        }
    }
}
