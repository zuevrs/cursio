//! The colours 16 to 255 of a terminal made from the scheme (`extended_palette`, build118 t3), as the theme and the bytes of a program meet them. With
//! the setting off every scheme gives xterm's cube and greys (so nothing moved for the sixteen old looks, nor for the nine that came with this
//! setting); with it on each gives the table of its own colours; colours 0 to 15 and the named ones, a program's 24-bit colours and what a program
//! sets itself (OSC 4) are never the table's; and what is drawn under a selection and a cursor is the scheme's own.
use super::*;
use crate::session::GridSize;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

struct Quiet;
impl EventListener for Quiet {}

/// A terminal `cols` wide that has been given `bytes`, as a program would give them.
fn terminal(cols: usize, bytes: &str) -> Term<Quiet> {
    let mut term = Term::new(Config::default(), &GridSize { cols, rows: 4 }, Quiet);
    Processor::<StdSyncHandler>::new().advance(&mut term, bytes.as_bytes());
    term
}

/// The background of each cell of the first row, as a pane resolves it for `palette`.
fn backgrounds(palette: &TermPalette, term: &Term<Quiet>, cols: usize) -> Vec<Rgb> {
    (0..cols).map(|col| palette.resolve(term.grid()[Line(0)][Column(col)].bg, term.colors())).collect()
}

/// xterm's colour `n` (16 to 255), written out again here so that this file does not read what the code under test says: the six levels
/// 0, 95, 135, 175, 215 and 255 of the cube, and the greys 8 to 238 in steps of ten.
fn xterm(n: usize) -> Rgb {
    if n < 232 {
        let level = |k: usize| [0u8, 95, 135, 175, 215, 255][k];
        let i = n - 16;
        Rgb { r: level(i / 36), g: level(i / 6 % 6), b: level(i % 6) }
    } else {
        let v = (8 + 10 * (n - 232)) as u8;
        Rgb { r: v, g: v, b: v }
    }
}

fn lightness(colour: Rgb) -> f32 {
    luminance(to_hsla(colour))
}

#[test]
fn xterms_own_colours_are_what_a_palette_gives_until_the_setting_is_on() {
    // The anchors that every terminal agrees on, said as numbers and not worked out.
    let term = Theme::new(Appearance::Dark).term;
    for (n, want) in [
        (16, (0, 0, 0)),
        (21, (0, 0, 255)),
        (46, (0, 255, 0)),
        (196, (255, 0, 0)),
        (231, (255, 255, 255)),
        (232, (8, 8, 8)),
        (244, (128, 128, 128)),
        (255, (238, 238, 238)),
    ] {
        assert_eq!(term.indexed(n), Rgb { r: want.0, g: want.1, b: want.2 }, "colour {n}");
    }
    assert_eq!(term.extended, None, "a theme that nobody dressed for the setting has no table");
}

#[test]
fn with_the_setting_off_every_scheme_gives_the_cube_and_the_greys_of_xterm() {
    for scheme in schemes::all() {
        let term = Theme::from_scheme(scheme).term;
        assert_eq!(term.extended, None, "{}", scheme.id);
        for n in 16..256 {
            assert_eq!(term.indexed(n), xterm(n), "{}: colour {n} is xterm's while the setting is off", scheme.id);
        }
    }
}

#[test]
fn with_it_on_every_scheme_has_a_table_of_its_own_colours_and_nothing_else_moves() {
    for scheme in schemes::all() {
        let off = Theme::from_scheme(scheme).term;
        let on = off.with_extended();
        let table = on.extended.unwrap_or_else(|| panic!("{} has a table", scheme.id));
        for n in 16..256 {
            assert_eq!(on.indexed(n), table[n - 16], "{}: colour {n} is the table's", scheme.id);
        }
        // The corners of the cube are the scheme's own colours: the ground, the text and the six hues, in the places that xterm has black, white
        // and its six.
        for (n, want, what) in [
            (16, off.bg, "ground"),
            (231, off.fg, "text"),
            (196, off.ansi[1], "red"),
            (46, off.ansi[2], "green"),
            (226, off.ansi[3], "yellow"),
            (21, off.ansi[4], "blue"),
            (201, off.ansi[5], "magenta"),
            (51, off.ansi[6], "cyan"),
        ] {
            assert_eq!(on.indexed(n), want, "{}: the {what} corner is colour {n}", scheme.id);
        }
        // Colours 0 to 15 and the named ones are the scheme's own, and so is everything that is not a colour of the table: the cursor, its
        // outline and the selection are drawn from fields that the table does not touch.
        for n in (0..16).chain(256..269) {
            assert_eq!(on.indexed(n), off.indexed(n), "{}: colour {n}", scheme.id);
        }
        assert_eq!(TermPalette { extended: None, ..on }, off, "{}: only the table is new", scheme.id);
        assert_eq!(on.hollow_cursor(), off.hollow_cursor(), "{}", scheme.id);
        assert_ne!(on, off, "{}: a theme that is dressed for the setting is not the one that is not, so a window knows to draw again", scheme.id);
    }
}

#[test]
fn a_light_look_begins_its_cube_light_and_a_dark_one_begins_it_dark_and_the_greys_go_the_same_way() {
    for scheme in schemes::all() {
        let on = Theme::from_scheme(scheme).term.with_extended();
        let (first, last) = (lightness(on.indexed(16)), lightness(on.indexed(231)));
        let greys: Vec<f32> = (232..256).map(|n| lightness(on.indexed(n))).collect();
        match scheme.family {
            Appearance::Light => {
                assert!(first > last, "{}: colour 16 is the paper and 231 the ink ({first:.3}, {last:.3})", scheme.id);
                assert!(greys.windows(2).all(|pair| pair[1] <= pair[0] + 1e-4), "{}: the greys get darker: {greys:?}", scheme.id);
            }
            Appearance::Dark => {
                assert!(first < last, "{}: colour 16 is the ground and 231 the text ({first:.3}, {last:.3})", scheme.id);
                assert!(greys.windows(2).all(|pair| pair[1] + 1e-4 >= pair[0]), "{}: the greys get lighter: {greys:?}", scheme.id);
            }
        }
    }
}

#[test]
fn a_program_that_prints_every_colour_and_a_24_bit_ramp_has_the_ramp_exactly_and_the_chart_by_the_setting() {
    let chart: String = (0..256).map(|n| format!("\x1b[48;5;{n}m ")).collect();
    let ramp: String = (0..64u32).map(|i| format!("\x1b[48;2;{};{};{}m ", i * 4, 255 - i * 4, (i * 8) % 256)).collect();
    let (charted, ramped) = (terminal(256, &chart), terminal(64, &ramp));
    for scheme in schemes::all() {
        let off = Theme::from_scheme(scheme).term;
        let on = off.with_extended();
        let (xterms, mades) = (backgrounds(&off, &charted, 256), backgrounds(&on, &charted, 256));
        for n in 0..16 {
            assert_eq!((xterms[n], mades[n]), (off.ansi[n], off.ansi[n]), "{}: colour {n} of the chart is the scheme's in both", scheme.id);
        }
        for n in 16..256 {
            assert_eq!(xterms[n], xterm(n), "{}: colour {n} with the setting off", scheme.id);
            assert_eq!(mades[n], on.extended.unwrap()[n - 16], "{}: colour {n} with it on", scheme.id);
        }
        for (what, palette) in [("off", off), ("on", on)] {
            let cells = backgrounds(&palette, &ramped, 64);
            for (i, cell) in cells.iter().enumerate() {
                let i = i as u32;
                assert_eq!(*cell, Rgb { r: (i * 4) as u8, g: (255 - i * 4) as u8, b: ((i * 8) % 256) as u8 }, "{}: step {i} of the ramp, setting {what}", scheme.id);
            }
        }
    }
}

#[test]
fn a_colour_that_a_program_sets_itself_wins_over_the_table_as_it_wins_over_xterms() {
    let term = terminal(4, "\x1b]4;100;rgb:ff/00/80\x07\x1b[48;5;100m \x1b[48;5;101m ");
    for scheme in schemes::all() {
        let off = Theme::from_scheme(scheme).term;
        let on = off.with_extended();
        for (what, palette) in [("off", off), ("on", on)] {
            let cells = backgrounds(&palette, &term, 2);
            assert_eq!(cells[0], Rgb { r: 0xff, g: 0x00, b: 0x80 }, "{}: the colour the program set, setting {what}", scheme.id);
            assert_eq!(cells[1], palette.indexed(101), "{}: its neighbour is the palette's, setting {what}", scheme.id);
        }
    }
}

#[test]
fn two_hues_that_are_the_same_and_a_mid_grey_ground_still_make_a_table_that_holds() {
    let base = Theme::new(Appearance::Dark).term;
    // Red and green the same: both corners are that colour and the cube between them is made without a hole.
    let mut ansi = base.ansi;
    ansi[2] = ansi[1];
    let twin = TermPalette { ansi, ..base }.with_extended();
    let table = twin.extended.expect("there is room for one more table");
    assert_eq!((twin.indexed(196), twin.indexed(46)), (ansi[1], ansi[1]));
    assert_eq!(table.len(), 240);
    // A ground and a text a hair apart, both mid grey: the greys between are in order, and not outside the two by more than a byte's rounding.
    let grey = |v: u8| Rgb { r: v, g: v, b: v };
    let flat = TermPalette { bg: grey(0x80), fg: grey(0x8a), ..base }.with_extended();
    let greys: Vec<f32> = (232..256).map(|n| lightness(flat.indexed(n))).collect();
    assert!(greys.windows(2).all(|pair| pair[1] + 0.004 >= pair[0]), "{greys:?}");
    // A ground and a text that are one colour: the ramp between them is that colour all the way, and the cube begins and ends in it.
    let same = TermPalette { bg: grey(0x80), fg: grey(0x80), ..base }.with_extended();
    assert!((232..256).all(|n| same.indexed(n) == grey(0x80)), "{:?}", same.indexed(240));
    assert_eq!((same.indexed(16), same.indexed(231)), (grey(0x80), grey(0x80)));
}

#[test]
fn the_table_is_made_when_the_theme_is_and_a_second_theme_of_the_same_scheme_shares_it() {
    let scheme = schemes::find("nord").expect("nord is a look");
    let (one, two) = (Theme::from_scheme(scheme).term.with_extended(), Theme::from_scheme(scheme).term.with_extended());
    assert!(std::ptr::eq(one.extended.unwrap(), two.extended.unwrap()), "the same colours are one table in the whole run");
    // Taking a colour is an index into it: nothing is worked out in a frame.
    assert_eq!(one.indexed(100), one.extended.unwrap()[84]);
}
