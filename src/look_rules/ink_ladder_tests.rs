//! The three greys of the words in every look that ships (b2898, `pack_ink_ladder_like_cursor_1119`; the owner's A1023: Cursor has three inks in its Thread, and the Glass of his window had about one).
//!
//! `text`, `text_dim` and `text_faint` of a look are three steps only if the quiet inks stand apart from the text and from each other. Read as the screen has them over the pane (Classic: the card on the terminal's ground;
//! the Glass of a Mac and of a Mac with macOS 26: over a typical desktop, `TYPICAL_DESKTOP`; the glass of Windows has the Mac's table for the words, and Cursio Dark on it is read in `theme::ink_ladder_tests`), the
//! quiet words are at most `DIM_AIM.1` of the text's number and the faintest at most `FAINT_AIM.1`, and the two stand at least half of the aim's own gap apart. The edges are written ONCE, in
//! `theme::ink_ladder_tests`, with the reason for the numbers.
//!
//! Most looks of the catalogue do not stand there: their own text is a muted colour (the quiet inks are the text at an alpha and must read 4.6 and 4.5 on the sidebar and on a pressed control, and a dark look of muted
//! text has a short way between the text and that floor), or they are light looks (their dark text must read on a pressed fill and on the sidebar over a grey desktop, which are mid greys). Each look that does not has a
//! row below: how far it stands (the most of its quiet words and of its faintest, as a ratio of its text, over every wear) and why. The table is NOT a licence: a look that gets nearer to the text than its row says fails,
//! and a row that is looser than the look needs fails too (the number is mended down, or the row goes where the look reaches the aim): the table only gets shorter, as `DOT_INK_AS_TEXT` does.

use crate::glass_style::{Platform, Strength};
use crate::theme::ink_ladder_tests::{DIM_AIM, FAINT_AIM, level};
use crate::theme::{Appearance, Scheme, Theme, over, schemes, to_hsla, typical_desktop};
use gpui_kit::Hsla;

/// A hair for the rounding of the rows to hundredths.
const SLACK: f32 = 0.005;

/// How much a row may be looser than its look before it is "more than the look needs".
const LOOSE: f32 = 0.03;

/// The wears that are read, each with the pane its words are read over.
fn wears(scheme: &Scheme) -> [(&'static str, Theme, Hsla); 3] {
    let plain = Theme::from_scheme(scheme);
    let on_the_desktop = |theme: Theme| theme.pane_over(theme.held_desktop(typical_desktop()));
    let mac = plain.glassy_on(Platform::Mac, Strength::Calm);
    let tinted = plain.glassy_on(Platform::MacTinted, Strength::Calm);
    [("Classic", plain, over(plain.card, to_hsla(plain.term.bg))), ("the Glass of a Mac", mac, on_the_desktop(mac)), ("the Glass of macOS 26", tinted, on_the_desktop(tinted))]
}

/// What a look's quiet inks stand at over its text in each wear, as a ratio of the text's number: the wear, the quiet words and the faintest.
fn ratios(scheme: &Scheme) -> Vec<(&'static str, f32, f32)> {
    let dark = scheme.family == Appearance::Dark;
    wears(scheme)
        .into_iter()
        .map(|(wear, theme, pane)| {
            let text = level(theme.text, pane, dark);
            (wear, level(theme.text_dim, pane, dark) / text, level(theme.text_faint, pane, dark) / text)
        })
        .collect()
}

/// Why a look stands nearer to its text than the aim: the reason, in words, of each kind of row. The surface that binds the quiet inks of Cursio Dark on the glass of a Mac over a typical desktop is
/// measured in `theme::ink_ladder_tests` (a panel's fill pressed by a quiet button); the other looks are held by the same kind of surface and read the same floors over their own text.
const MUTED_TEXT: &str = "a dark look whose own text is dimmer than Cursio Dark's: the floors its quiet inks must reach (4.6 and 4.5 to 1 on a panel's fill pressed by a quiet button and on the sidebar) are nearly the same in every dark look, so over a dimmer text they are a higher share of it";
const LIGHT_LOOK: &str = "a light look: the quiet inks must read 4.6 and 4.5 to 1 on the pressed fill of a quiet button and, on the glass, on the sidebar over a grey desktop, which are mid greys, and the dark text of a light look has only a short way to them";
const GLASS_ONLY: &str = "a dark look that stands inside the aim in Classic and on the glass of macOS 26 and a little over it on the glass of a Mac: its text is a shade dimmer than Cursio Dark's, and a panel's fill pressed by a quiet button over a typical desktop holds the quiet inks at their floors";

/// Every look that does not stand inside the aim: its name, the most that its quiet words and its faintest stand at (over every wear), and why.
const EXCEPTIONS: &[(&str, f32, f32, &str)] = &[
    ("Solarized Dark", 0.87, 0.74, MUTED_TEXT), // Classic 0.85 and 0.73; the Glass of a Mac 0.87 and 0.74; the Glass of macOS 26 0.82 and 0.70
    ("Gruvbox Dark", 0.86, 0.75, MUTED_TEXT), // Classic 0.83 and 0.72; the Glass of a Mac 0.85 and 0.74; the Glass of macOS 26 0.83 and 0.71
    ("Nord", 0.90, 0.77, MUTED_TEXT), // Classic 0.86 and 0.74; the Glass of a Mac 0.89 and 0.76; the Glass of macOS 26 0.89 and 0.76
    ("Dracula", 0.84, 0.73, MUTED_TEXT), // Classic 0.80 and 0.70; the Glass of a Mac 0.84 and 0.72; the Glass of macOS 26 0.82 and 0.71
    ("Tokyo Night", 0.87, 0.74, MUTED_TEXT), // Classic 0.79 and 0.68; the Glass of a Mac 0.87 and 0.74; the Glass of macOS 26 0.80 and 0.69
    ("Catppuccin Mocha", 0.88, 0.75, MUTED_TEXT), // Classic 0.81 and 0.71; the Glass of a Mac 0.87 and 0.74; the Glass of macOS 26 0.80 and 0.69
    ("One Dark", 0.86, 0.75, MUTED_TEXT), // Classic 0.85 and 0.74; the Glass of a Mac 0.85 and 0.74; the Glass of macOS 26 0.84 and 0.72
    ("Rose Pine", 0.80, 0.68, GLASS_ONLY), // Classic 0.75 and 0.64; the Glass of a Mac 0.79 and 0.67; the Glass of macOS 26 0.76 and 0.66
    ("Everforest Dark", 0.90, 0.77, MUTED_TEXT), // Classic 0.86 and 0.74; the Glass of a Mac 0.89 and 0.76; the Glass of macOS 26 0.89 and 0.76
    ("Kanagawa", 0.84, 0.73, MUTED_TEXT), // Classic 0.79 and 0.69; the Glass of a Mac 0.84 and 0.72; the Glass of macOS 26 0.81 and 0.69
    ("Ayu Mirage", 0.85, 0.74, MUTED_TEXT), // Classic 0.83 and 0.71; the Glass of a Mac 0.85 and 0.73; the Glass of macOS 26 0.82 and 0.71
    ("Monokai", 0.82, 0.71, MUTED_TEXT), // Classic 0.78 and 0.68; the Glass of a Mac 0.82 and 0.71; the Glass of macOS 26 0.81 and 0.69
    ("Slate", 0.86, 0.75, MUTED_TEXT), // Classic 0.84 and 0.72; the Glass of a Mac 0.86 and 0.75; the Glass of macOS 26 0.85 and 0.74
    ("Cursio Light", 0.89, 0.80, LIGHT_LOOK), // Classic 0.75 and 0.65; the Glass of a Mac 0.88 and 0.79; the Glass of macOS 26 0.88 and 0.79
    ("Solarized Light", 0.94, 0.85, LIGHT_LOOK), // Classic 0.87 and 0.77; the Glass of a Mac 0.94 and 0.85; the Glass of macOS 26 0.94 and 0.85
    ("Gruvbox Light", 0.94, 0.85, LIGHT_LOOK), // Classic 0.85 and 0.76; the Glass of a Mac 0.93 and 0.84; the Glass of macOS 26 0.93 and 0.84
    ("Catppuccin Latte", 0.93, 0.84, LIGHT_LOOK), // Classic 0.87 and 0.78; the Glass of a Mac 0.93 and 0.84; the Glass of macOS 26 0.93 and 0.84
    ("One Light", 0.92, 0.84, LIGHT_LOOK), // Classic 0.82 and 0.73; the Glass of a Mac 0.92 and 0.83; the Glass of macOS 26 0.92 and 0.83
    ("Rose Pine Dawn", 0.93, 0.84, LIGHT_LOOK), // Classic 0.87 and 0.77; the Glass of a Mac 0.93 and 0.84; the Glass of macOS 26 0.93 and 0.84
    ("Tokyo Night Day", 0.94, 0.84, LIGHT_LOOK), // Classic 0.85 and 0.76; the Glass of a Mac 0.93 and 0.84; the Glass of macOS 26 0.93 and 0.84
    ("Everforest Light", 0.93, 0.84, LIGHT_LOOK), // Classic 0.87 and 0.77; the Glass of a Mac 0.93 and 0.84; the Glass of macOS 26 0.93 and 0.84
    ("Kanagawa Lotus", 0.94, 0.85, LIGHT_LOOK), // Classic 0.87 and 0.78; the Glass of a Mac 0.93 and 0.84; the Glass of macOS 26 0.93 and 0.84
    ("Ayu Light", 0.94, 0.85, LIGHT_LOOK), // Classic 0.86 and 0.77; the Glass of a Mac 0.94 and 0.84; the Glass of macOS 26 0.94 and 0.84
    // The eight looks of Cursio's own (b3359): five dark ones, whose text is a shade dimmer than Cursio Dark's, and three light ones.
    ("Ember", 0.80, 0.68, GLASS_ONLY), // Classic 0.75 and 0.64; the Glass of a Mac 0.79 and 0.67; the Glass of macOS 26 0.76 and 0.65
    ("Moss", 0.80, 0.68, GLASS_ONLY), // Classic 0.75 and 0.64; the Glass of a Mac 0.80 and 0.68; the Glass of macOS 26 0.76 and 0.66
    ("Graphite", 0.80, 0.68, GLASS_ONLY), // Classic 0.75 and 0.64; the Glass of a Mac 0.79 and 0.67; the Glass of macOS 26 0.77 and 0.66
    ("Amethyst", 0.80, 0.68, GLASS_ONLY), // Classic 0.75 and 0.64; the Glass of a Mac 0.79 and 0.67; the Glass of macOS 26 0.77 and 0.66
    ("Rosewood", 0.80, 0.68, GLASS_ONLY), // Classic 0.75 and 0.64; the Glass of a Mac 0.79 and 0.67; the Glass of macOS 26 0.77 and 0.66
    ("Lagoon", 0.94, 0.84, LIGHT_LOOK), // Classic 0.81 and 0.72; the Glass of a Mac 0.93 and 0.83; the Glass of macOS 26 0.93 and 0.83
    ("Wisteria", 0.92, 0.83, LIGHT_LOOK), // Classic 0.81 and 0.72; the Glass of a Mac 0.91 and 0.83; the Glass of macOS 26 0.91 and 0.83
    ("Pebble", 0.94, 0.84, LIGHT_LOOK), // Classic 0.81 and 0.72; the Glass of a Mac 0.94 and 0.84; the Glass of macOS 26 0.94 and 0.84
];

#[test]
fn every_look_that_ships_has_three_greys_of_words_or_a_row_that_says_how_near_and_why() {
    let gap_least = (DIM_AIM.0 - FAINT_AIM.0 + DIM_AIM.1 - FAINT_AIM.1) / 4.0;
    let mut wrong = Vec::new();
    let mut paste = Vec::new();
    let mut standing = Vec::new();
    for scheme in schemes::all() {
        let seen = ratios(scheme);
        let name = scheme.name;
        for (wear, dim, faint) in &seen {
            if dim - faint < gap_least {
                wrong.push(format!("{name}, {wear}: the quiet words ({dim:.2}) and the faintest ({faint:.2}) are under {gap_least:.2} apart: they are one grey"));
            }
        }
        let worst = seen.iter().fold((0.0_f32, 0.0_f32), |worst, (_, dim, faint)| (worst.0.max(*dim), worst.1.max(*faint)));
        let inside = worst.0 <= DIM_AIM.1 + SLACK && worst.1 <= FAINT_AIM.1 + SLACK;
        let row = EXCEPTIONS.iter().find(|(listed, ..)| *listed == name);
        match (inside, row) {
            (true, None) => standing.push(name),
            (true, Some(_)) => wrong.push(format!("{name}: stands inside the aim in every wear ({:.2} and {:.2}): take its row out", worst.0, worst.1)),
            (false, None) => {
                let wears: Vec<String> = seen.iter().map(|(wear, dim, faint)| format!("{wear} {dim:.2} and {faint:.2}")).collect();
                paste.push(format!("    (\"{name}\", {:.2}, {:.2}, REASON), // {}", (worst.0 * 100.0).ceil() / 100.0, (worst.1 * 100.0).ceil() / 100.0, wears.join("; ")));
            }
            (false, Some(&(_, dim, faint, _))) => {
                for (what, got, said) in [("quiet words", worst.0, dim), ("faintest", worst.1, faint)] {
                    if got > said + SLACK {
                        wrong.push(format!("{name}: its {what} stand at {got:.2} of the text and its row says {said:.2}: the look got nearer to the text than it was"));
                    } else if said - got > LOOSE {
                        wrong.push(format!("{name}: its {what} stand at {got:.2} of the text and its row says {said:.2}: mend the row down to {:.2}", (got * 100.0).ceil() / 100.0));
                    }
                }
            }
        }
    }
    assert!(standing.contains(&"Cursio Dark"), "Cursio Dark is the look that the aim is written for: {standing:?}");
    for (at, (name, _, _, why)) in EXCEPTIONS.iter().enumerate() {
        if why.split_whitespace().count() < 8 {
            wrong.push(format!("{name}: its row says why in words, eight of them at the least"));
        }
        if EXCEPTIONS[..at].iter().any(|(listed, ..)| listed == name) {
            wrong.push(format!("{name}: is in `EXCEPTIONS` twice: one row says how near"));
        }
        if !schemes::all().iter().any(|scheme| scheme.name == *name) {
            wrong.push(format!("{name}: a row for a look that is not shipped; a look that was renamed takes its row with it"));
        }
    }
    let rows = if paste.is_empty() { String::new() } else { format!("\nrows that are missing (the reason is one of MUTED_TEXT, LIGHT_LOOK, GLASS_ONLY):\n{}", paste.join("\n")) };
    assert!(wrong.is_empty() && paste.is_empty(), "the three greys of the words, in every look (the aim is {DIM_AIM:?} and {FAINT_AIM:?} of the text):\n{}{rows}", wrong.join("\n"));
}
