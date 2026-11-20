//! The Glass held to the numbers that words, marks and lines are asked (`build119`, t5). A surface the desktop shows through has no fixed colour, so
//! every pair is read over the two worst desktops there could be, a white one and a black one: for each of the schemes of the catalogue, at both
//! strengths of the glass, on every surface of `Theme::glass_surfaces` (the pane, the sidebar, a panel, a well sunk into the pane and into a
//! panel, the chosen choice raised in a track, and each of those pointed at, picked and pressed), the words read 4.5 to 1 (7 to 1 on the pane),
//! the words that say how an agent stands (`warn`, `ok`, `danger`) 4.5 to 1, the dots (`waiting`, `done`) and the ring of the keyboard and the
//! line round a control 3 to 1. The number of pairs that were read is a number of this file (`PAIRS_PER_SCHEME`) and is said in the report, so a
//! surface or a colour that is dropped from the loop is seen as a change of a number and not as a test that still passes.
//!
//! Mended to the new fact (b2898, the owner's A1024, W1): the QUIET words (`text_dim`, `text_faint`) are read on a typical desktop (`TYPICAL_DESKTOP`) at their own floors (4.6 and 4.5 to 1) and over the two worst
//! desktops only at a mark's 3 to 1 (`QUIET_WORST_LEAST`); every other colour is asked what it was asked.
//!
//! Increase contrast is read as the two functions that it changes (`design::edge_step`, `line_step`): the line round a control is never fainter
//! than the firm edge, so the system's switch has nothing to add to it, and the hairline of a panel is firmer than it was.

use super::*;
use crate::design;
use crate::glass_style::{Alphas, Platform, Strength};

/// The colours that a surface of the Glass is read with over a WORST desktop, each with the least it must read: the words, the quiet and the quieter words (a mark's 3 to 1 there, `QUIET_WORST_LEAST`), the three
/// words of a state, the two dots of one, the ring of the keyboard and the line round a control.
fn asked(glass: &Theme, pane: bool) -> [(&'static str, Hsla, f32); 10] {
    [
        ("text", glass.text, if pane { 7.0 } else { 4.5 }),
        ("dim words", glass.text_dim, QUIET_WORST_LEAST),
        ("faint words", glass.text_faint, QUIET_WORST_LEAST),
        ("warn words", glass.warn, 4.5),
        ("ok words", glass.ok, 4.5),
        ("danger words", glass.danger, 4.5),
        ("waiting dot", glass.waiting, 3.0),
        ("done dot", glass.done, 3.0),
        ("keyboard ring", glass.focus, FOCUS_LEAST),
        ("rim of a control", glass.glass_fills.rim, RIM_LEAST),
    ]
}

/// What one surface asks of one colour: a hair under the number, as the rounding of the sRGB bytes allows.
const SLACK: f32 = 0.01;

/// How many pairs are read for one scheme: two strengths; over each of two worst desktops the surfaces of `glass_surfaces` and the ten colours of `asked` on each, and over a typical desktop the same surfaces and the two
/// quiet words (`quiet_over_a_typical_desktop`).
/// The surfaces are the pane, the sidebar, a panel, a well on the pane, a well on a panel, the chosen choice in either track, and the four steps
/// of a panel and of a well on the pane and on the panel (hover, picked, pressed and the quiet button's own press).
const SURFACES: usize = 7 + 2 * 2 * 4;
const PAIRS_PER_SCHEME: usize = 2 * (2 * SURFACES * 10 + SURFACES * 2);

/// Reads every pair of one glass, a colour on a surface of `glass_surfaces`, over the two worst desktops as the hold reads them (`Theme::held_desktop`: a dark look's under the tint that the system lays
/// over the blur, where the glass has `tint_counted`), and puts a line in `under` for each that reads under its number. `name` is the look and the strength, for the lines. Returns how many pairs it read.
fn read_the_pairs(glass: &Theme, name: &str, under: &mut Vec<String>) -> usize {
    let mut pairs = 0;
    for (desktop_name, desktop) in [("white", white()), ("black", black())] {
        let surfaces = glass.glass_surfaces(glass.held_desktop(desktop));
        assert_eq!(surfaces.len(), SURFACES, "{name}: the surfaces that are read");
        // The end of the family's own, which no colour of words can pass: where the pane is so see-through that even it reads less than the 7
        // the pane is asked, 7 is asked as far as it can be had (Gruvbox Dark at the clear strength over a white desktop: white reads 6.77) and
        // never less than the 4.5 of every other word.
        let end = if glass.appearance == Appearance::Dark { white() } else { black() };
        for (n, surface) in surfaces.into_iter().enumerate() {
            for (what, colour, least) in asked(glass, n == 0) {
                let least = if what == "text" && n == 0 { least.min(contrast(end, surface)).max(4.5) } else { least };
                let read = contrast(over(colour, surface), surface);
                if read < least - SLACK {
                    under.push(format!("{name}: {what} on surface {n} over {desktop_name} reads {read:.2} to 1, under the {least}"));
                }
                pairs += 1;
            }
        }
    }
    // The quiet words are read at their own floors over a typical desktop, on every surface of the glass as the hold reads it there.
    for (n, surface) in glass.glass_surfaces(glass.held_desktop(typical_desktop())).into_iter().enumerate() {
        for (what, colour, least) in [("dim words", glass.text_dim, DIM_LEAST), ("faint words", glass.text_faint, FAINT_LEAST)] {
            let read = contrast(over(colour, surface), surface);
            if read < least - SLACK {
                under.push(format!("{name}: {what} on surface {n} over a typical desktop reads {read:.2} to 1, under the {least}"));
            }
            pairs += 1;
        }
    }
    pairs
}

#[test]
fn words_marks_rings_and_rims_read_on_every_surface_of_the_glass_over_both_desktops_at_both_strengths_in_every_scheme() {
    let mut pairs = 0;
    let mut schemes_walked = 0;
    let mut under = Vec::new();
    for scheme in schemes::all() {
        schemes_walked += 1;
        let plain = Theme::from_scheme(scheme);
        for strength in [Strength::Calm, Strength::Clear] {
            // The glass of a Mac that has no tint of the system's over its blur (before macOS 26, and every test and picture): the bare desktops are what is read.
            let glass = plain.glassy_with(strength);
            pairs += read_the_pairs(&glass, &format!("{} ({strength:?})", scheme.name), &mut under);
        }
    }
    // No pair of either glass reads under its number. The calm glass is the one that ships; the clear one is drawn into pictures and ships nowhere, and it is held to the very same numbers. It used to be
    // counted instead (16 pairs: the sidebar and a panel of Nord and of Everforest Dark over a white desktop, where even white words read 4.49 to 1, and no colour of words mends that). The number that
    // mends it is the sidebar's: a whole step under the calm one takes it to 60, where twelve dark looks read under (102 pairs), so the clear sidebar of a dark look is `glass_style::CLEAR_SIDE_DARK`,
    // 67, the point where Nord and Everforest Dark read again (at 66 they do not). The rule is not loosened and nothing is counted: a pair that reads under its number is a failure.
    assert!(under.is_empty(), "{} of {pairs} pairs read under their number:\n{}", under.len(), under.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    // A pair is a colour and a surface over one desktop at one strength of one scheme; the report says this number.
    assert_eq!(pairs, schemes_walked * PAIRS_PER_SCHEME, "pairs read: {pairs}");
}

/// The same hold on the glass that the system tints itself (build298, his A865; `Platform::MacTinted`, the `NSGlassEffectView` of macOS 26): the tint is laid over the blur, so a dark look's words are read on
/// the desktop UNDER it and the dark pane and sidebar are the clearer pair of that glass. A light look is read on the bare desktops, as it always was. No pair reads under its number. Only the calm glass is held
/// here: the clear one is drawn into the pictures of the offscreen build, which is never this platform, and it ships nowhere (at a sidebar a step under the calm one, seven dark looks read under their number on it, which
/// no run can show), so its number on this glass is the table's plain step and is not claimed. The number of pairs is the old side's for one strength.
#[test]
fn words_marks_rings_and_rims_read_on_every_surface_of_the_tinted_glass_over_both_desktops_at_the_calm_strength_in_every_scheme() {
    let (mut pairs, mut schemes_walked, mut under) = (0, 0, Vec::new());
    for scheme in schemes::all() {
        schemes_walked += 1;
        let glass = Theme::from_scheme(scheme).glassy_on(Platform::MacTinted, Strength::Calm);
        pairs += read_the_pairs(&glass, &format!("{} (Calm)", scheme.name), &mut under);
    }
    assert!(under.is_empty(), "{} of {pairs} pairs read under their number:\n{}", under.len(), under.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    assert_eq!(pairs, schemes_walked * PAIRS_PER_SCHEME / 2, "pairs read: {pairs}");
}

/// The one test that says what build298 is for. A dark look on the glass that the system tints is a pane of 62 and a sidebar of 47 (`GLASS_DARK_TINTED`, `SIDE_DARK_TINTED`: 35 per cent of the desktop in the
/// chrome and 25 in a pane, as Rex's window shows), and every pair of every dark look reads there when the hold counts the tint. The hold that does not count it still fails the pair that fix414 asked for (a sidebar of 62
/// and a pane of 74): in the lightest looks, Nord and Everforest Dark, even white words read 4.0 to 1 on the sidebar over a white desktop, and no colour of words mends that, only the tint does.
#[test]
fn counting_the_tint_lets_the_dark_glass_be_as_clear_as_rexs_and_a_hold_that_ignores_it_still_fails_the_pair_that_fix414_asked_for() {
    let tinted = Strength::Calm.alphas_on(Platform::MacTinted, true);
    assert_eq!((tinted.pane, tinted.side), (0.62, 0.47), "the pair of a dark look on the glass that the system tints");
    let asked_by_fix414 = Alphas { pane: 0.74, side: 0.62, ..Strength::Calm.alphas_on(Platform::Mac, true) };
    let (mut counted, mut ignored) = (Vec::new(), Vec::new());
    for scheme in schemes::all().iter().filter(|scheme| scheme.family == Appearance::Dark) {
        let plain = Theme::from_scheme(scheme);
        read_the_pairs(&plain.glassy_held(tinted, true), scheme.name, &mut counted);
        read_the_pairs(&plain.glassy_held(asked_by_fix414, false), scheme.name, &mut ignored);
    }
    assert!(counted.is_empty(), "with the tint counted, a pane of 62 and a sidebar of 47 leave {} pairs under their number:\n{}", counted.len(), counted.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    for name in ["Nord", "Everforest Dark"] {
        assert!(ignored.iter().any(|line| line.starts_with(&format!("{name}: ")) && line.contains("on surface 1 ")), "without the tint, a sidebar of 62 still fails {name}:\n{}", ignored.join("\n"));
    }
}

#[test]
fn the_quiet_button_and_the_chosen_choice_read_their_words_in_every_state_on_the_pane_and_on_a_panel_over_both_desktops() {
    let mut pairs = 0;
    for scheme in schemes::all() {
        let glass = Theme::from_scheme(scheme).glassy_with(Strength::Calm);
        let quiet = design::quiet(&glass);
        // Over a typical desktop too (b2898): the words of a choice that is not chosen are the quiet ones, which are read there at their own floor and over the worst two at a mark's 3 to 1.
        for (desktop_name, desktop) in [("white", white()), ("black", black()), ("a typical desktop", typical_desktop())] {
            // The pane as the screen has it, its card on the window's ground (`fix412`; it was the card over the bare desktop).
            let pane = glass.pane_over(desktop);
            let panel = over(glass.glass_fills.panel, desktop);
            for (under_name, under) in [("the pane", pane), ("a panel", panel)] {
                for (state, fill) in [("rest", quiet.fill), ("pointed at", quiet.hover), ("pressed", quiet.pressed)] {
                    let surface = over(fill, under);
                    let read = contrast(over(quiet.ink, surface), surface);
                    assert!(read >= 4.5 - SLACK, "{}: the quiet button's words, {state}, on {under_name} over {desktop_name}, read {read:.2} to 1", scheme.name);
                    pairs += 1;
                }
                // The choice that is chosen is a panel raised in a well, a step lighter on a dark look (`design::chosen`, fix433: it was the plain panel, the colour of its
                // well); its words are the text.
                let well = over(glass.glass_fills.well, under);
                let chosen = over(design::chosen(&glass), well);
                let read = contrast(over(glass.text, chosen), chosen);
                assert!(read >= 4.5 - SLACK, "{}: the chosen choice on {under_name} over {desktop_name} reads {read:.2} to 1", scheme.name);
                // The ones that are not chosen are the dim words on the well.
                let read = contrast(over(glass.text_dim, well), well);
                let least = if desktop == typical_desktop() { 4.5 } else { QUIET_WORST_LEAST };
                assert!(read >= least - SLACK, "{}: a choice that is not chosen on {under_name} over {desktop_name} reads {read:.2} to 1, under the {least}", scheme.name);
                pairs += 2;
            }
        }
    }
    assert_eq!(pairs, schemes::all().len() * 3 * 2 * (3 + 2), "pairs read: {pairs}");
}

#[test]
fn an_off_switch_on_the_glass_reads_3_to_1_on_the_pane_and_on_a_panel_over_both_desktops_in_every_scheme() {
    let mut pairs = 0;
    for scheme in schemes::all() {
        let glass = Theme::from_scheme(scheme).glassy_with(Strength::Calm);
        let track = glass.off_track();
        for (desktop_name, desktop) in [("white", white()), ("black", black())] {
            for (under_name, under) in [("the pane", over(glass.card, desktop)), ("a panel", over(glass.glass_fills.panel, desktop))] {
                let read = contrast(track, under);
                assert!(read >= OFF_TRACK_LEAST - SLACK, "{}: an off switch on {under_name} over {desktop_name} reads {read:.2} to 1", scheme.name);
                pairs += 1;
            }
        }
    }
    assert_eq!(pairs, schemes::all().len() * 4, "pairs read: {pairs}");
}

/// The track of an off switch and the ink of a button of the frame at rest are held on the tinted glass as the words are: over the two worst desktops UNDER the tint that the system lays
/// (`Theme::held_desktop`), which is what their grounds are on that glass (build298). Every dark look: the track on the pane and on a panel, the ink on each ground of `chrome_grounds`. Without that
/// reading the ink of the frame's buttons would be asked to read on a sidebar of 47 over a bare white desktop, which no ink can, and the track would be pushed far from the well for a desktop that is never shown.
#[test]
fn an_off_switch_and_a_button_of_the_frame_read_on_the_tinted_glass_over_both_desktops_under_its_tint_in_every_dark_look() {
    let mut pairs = 0;
    for scheme in schemes::all().iter().filter(|scheme| scheme.family == Appearance::Dark) {
        let glass = Theme::from_scheme(scheme).glassy_on(Platform::MacTinted, Strength::Calm);
        assert!(glass.tint_counted, "{}: the glass of macOS 26 counts its tint", scheme.name);
        let track = glass.off_track();
        for desktop in [white(), black()] {
            let desktop = glass.held_desktop(desktop);
            for (under_name, under) in [("the pane", over(glass.card, desktop)), ("a panel", over(glass.glass_fills.panel, desktop))] {
                let read = contrast(track, under);
                assert!(read >= OFF_TRACK_LEAST - SLACK, "{}: an off switch on {under_name} reads {read:.2} to 1", scheme.name);
                pairs += 1;
            }
        }
        for ground in glass.chrome_grounds() {
            let read = contrast(over(glass.chrome_rest, ground), ground);
            assert!(read >= CHROME_REST_LEAST - SLACK, "{}: a button of the frame at rest reads {read:.2} to 1 on {ground:?}", scheme.name);
            pairs += 1;
        }
    }
    assert!(pairs > 0, "no dark look was read");
}

/// The track of an off switch on the pane that the screen draws, in a dark look on the glass that the system tints itself (fix453, his A937a: build323 made that pane the list's own tone, `card_on_ground` paints nothing
/// there). `off_track` held the track to 3 to 1 on the card over the desktop and on a panel, and that pane is neither: it is the ground alone, a good deal lighter than the card was over the same desktop, so the
/// track read 2.11 to 2.45 to 1 on it (`the_table_of_the_pane_for_the_report`, `track new`). Over both desktops as the hold reads them (`held_desktop`), in every dark look.
#[test]
fn an_off_switch_reads_3_to_1_on_the_one_tone_pane_of_the_tinted_glass_over_both_desktops_in_every_dark_look() {
    let mut pairs = 0;
    for scheme in schemes::all().iter().filter(|scheme| scheme.family == Appearance::Dark) {
        let glass = Theme::from_scheme(scheme).glassy_on(Platform::MacTinted, Strength::Calm);
        assert!(glass.tint_counted, "{}: the glass of macOS 26 counts its tint", scheme.name);
        let track = glass.off_track();
        for (desktop_name, desktop) in [("white", white()), ("black", black())] {
            let read = contrast(track, glass.pane_over(glass.held_desktop(desktop)));
            assert!(read >= OFF_TRACK_LEAST - SLACK, "{}: an off switch on the pane the screen draws, over {desktop_name} under the tint, reads {read:.2} to 1", scheme.name);
            pairs += 1;
        }
    }
    assert!(pairs >= 2 * 10, "the dark looks of the catalogue were read: {pairs}");
}

#[test]
fn increase_contrast_has_nothing_to_add_to_the_line_round_a_control_and_makes_the_hairline_of_a_panel_firmer() {
    // The two numbers that the system's switch changes.
    assert!(design::edge_step(true) > design::edge_step(false), "the firm edge is firmer");
    assert!(design::line_step(true) > design::line_step(false), "the firm divider is firmer");
    for scheme in schemes::all() {
        for strength in [Strength::Calm, Strength::Clear] {
            let glass = Theme::from_scheme(scheme).glassy_with(strength);
            let name = format!("{} ({strength:?})", scheme.name);
            assert!(
                glass.glass_fills.rim.a >= design::edge_step(true) - 1e-6,
                "{name}: the rim of a control ({}) is never fainter than the firm edge ({})",
                glass.glass_fills.rim.a,
                design::edge_step(true)
            );
            // The hairline of a panel is the text mixed into the panel's own colour, a step of it: the firm step is the plain one made more of.
            let panel = Hsla { a: 1.0, ..glass.glass_fills.panel };
            let plain = mix(panel, Hsla { a: 1.0, ..glass.text }, design::edge_step(false));
            let firm_edge = mix(panel, Hsla { a: 1.0, ..glass.text }, design::edge_step(true));
            assert!(contrast(firm_edge, panel) >= contrast(plain, panel), "{name}: the firm hairline reads at least as well as the plain one");
        }
    }
}

#[test]
fn a_look_with_a_mid_grey_ground_and_a_transparent_selection_has_a_glass_that_reads_on_its_pane_and_is_made_of_numbers() {
    // A look that nobody ships and a person might write: a ground that is neither dark nor light, whose selection colour is no colour at all. No one
    // colour of words reads 4.5 to 1 on a mid grey over BOTH a white and a black desktop, and none reads 4.5 to 1 on every one of the 23 surfaces of
    // one: the glass then moves the words to whichever end reads on the pane, which is the surface that a person reads, and the test asks that of
    // it (and that every fill, line and word of it is a number: nothing of the glass is NaN or out of range).
    let base = schemes::default_for(Appearance::Dark);
    for (family, bg, fg) in [(Appearance::Dark, 0x808080, 0xffffff), (Appearance::Light, 0x808080, 0x000000), (Appearance::Dark, 0x777788, 0xeeeeee), (Appearance::Light, 0x999988, 0x111111)] {
        let mut scheme = *base;
        scheme.family = family;
        let rgb_of = |hex: u32| alacritty_terminal::vte::ansi::Rgb { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8 };
        scheme.term.bg = rgb_of(bg);
        scheme.term.fg = rgb_of(fg);
        scheme.term.selection = Hsla { a: 0.0, ..scheme.term.selection };
        scheme.chrome = Chrome::Derived { accent: rgb_of(0x808080) };
        for strength in [Strength::Calm, Strength::Clear] {
            let glass = Theme::from_scheme(&scheme).glassy_with(strength);
            let worst = if family == Appearance::Dark { white() } else { black() };
            let pane = glass.glass_surfaces(worst)[0];
            let read = contrast(over(glass.text, pane), pane);
            assert!(read >= 4.5, "{family:?} {bg:06x} ({strength:?}): the words on the pane over the worst desktop read {read:.2} to 1");
            for (what, colour, _) in asked(&glass, true) {
                assert!([colour.h, colour.s, colour.l, colour.a].iter().all(|part| part.is_finite()), "{family:?} {bg:06x}: {what} is not a colour: {colour:?}");
            }
            for fill in [glass.glass_fills.side, glass.glass_fills.panel, glass.glass_fills.well, glass.glass_fills.rim, glass.glass_fills.top] {
                assert!([fill.h, fill.s, fill.l].iter().all(|part| part.is_finite()) && (0.0..=1.0).contains(&fill.a), "{family:?} {bg:06x}: {fill:?}");
            }
        }
    }
}
