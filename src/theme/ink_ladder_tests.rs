//! The three greys of the words, in numbers (`pack_ink_ladder_like_cursor_1119`, b2898, the owner's A1023 and A1024): `text`, `text_dim` and `text_faint` (and `chrome_rest`, the picture of a button of the frame at rest),
//! each as the ONE colour that the screen shows over the pane (`pane_over`), and each over `text` as a ratio, in Cursio Dark and Cursio Light, in Classic, in Classic on Mica and in the Glass of a Mac, of a Mac
//! with macOS 26 and of Windows. The ratio is what a person sees as a step: a grey at 0.95 of the answer's own is the answer's colour, a grey at 0.7 is another ink. The number of an ink is where it stands on the scale
//! of its look, sRGB's own number of its grey (what the red channel of a grey is, which is how the owner's screenshot was read), counted from black in a dark look and from white in a light one.
//!
//! The table of the Glass says WHICH surface binds each floor, that is, on which of the surfaces that the hold reads (`glass_surfaces` over the worst desktop, and the pill of the picked tab over both) the ink reads
//! least, which is where the code stopped moving it. It was written first, to say what the Glass was (the «before»: the quiet words at 0.92 to 1.01 and 0.82 to 0.89 of the main words' number, Classic at 0.68 and
//! 0.59, because the floors were the lightest surface over a white desktop), and it prints the «after» of the owner's W1 (the quiet words are read on a typical desktop, `TYPICAL_DESKTOP`) as well as the cost on a
//! worse one. The aim of the ladder (`DIM_AIM`, `FAINT_AIM`) is written ONCE, here, and pinned for Cursio Dark on the three tables of a platform.

use super::*;
use crate::glass_style::{self, Platform, Strength};

/// A grey desktop of this level (0 to 255).
pub(crate) fn grey(level: u8) -> Hsla {
    to_hsla(Rgb { r: level, g: level, b: level })
}

/// `then`, with the answer "this is a window of Windows" for as long as it runs, where the build can give it: the pane of a dark look in a window of Windows is painted with nothing (`card_on_ground`), and the
/// guard is one thread's. The headless build has no such guard and reads the Mac's composition, so a row of Windows is not made there (`worn`).
fn as_windows<T>(on: bool, then: impl FnOnce() -> T) -> T {
    #[cfg(feature = "offscreen")]
    let _windows = on.then(crate::caption::pretend_windows);
    #[cfg(not(feature = "offscreen"))]
    let _ = on;
    then()
}

/// Where an ink stands on the scale of its look, as a person sees it laid over `pane`: sRGB's own number of its grey, counted from black in a dark look and from white in a light one, so that a bigger number is
/// always a louder ink.
pub(crate) fn level(ink: Hsla, pane: Hsla, dark: bool) -> f32 {
    let rgb = over(ink, pane).to_rgb();
    let luma = 255.0 * (0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b);
    if dark { luma } else { 255.0 - luma }
}

/// One look as a window wears it.
struct Worn {
    name: String,
    dark: bool,
    /// Whether it is a window of Windows, which composes the pane of a dark look another way.
    windows: bool,
    theme: Theme,
}

/// One scheme in the five ways a window wears a look (the fifth is not made by the headless build).
fn worn_of(scheme: &Scheme) -> Vec<Worn> {
    let plain = Theme::from_scheme(scheme);
    let dark = scheme.family == Appearance::Dark;
    let mut all = Vec::new();
    let mut add = |what: &str, windows: bool, theme: Theme| all.push(Worn { name: format!("{} {what}", plain.scheme), dark, windows, theme });
    add("Classic", false, plain);
    add("Classic on Mica", false, plain.on(Backdrop::Mica));
    add("Glass, Mac", false, plain.glassy_on(Platform::Mac, Strength::Calm));
    add("Glass, macOS 26", false, plain.glassy_on(Platform::MacTinted, Strength::Calm));
    #[cfg(feature = "offscreen")]
    add("Glass, Windows", true, as_windows(true, || plain.glassy_on(Platform::Windows, Strength::Calm)));
    all
}

/// Cursio Dark and Cursio Light, each in the ways a window wears a look.
fn worn() -> Vec<Worn> {
    [Appearance::Dark, Appearance::Light].into_iter().flat_map(|appearance| worn_of(schemes::default_for(appearance))).collect()
}

impl Worn {
    /// The pane as the screen has it: on the Glass over a desktop of this grey (`None`: the worst desktop that the hold reads, white behind a dark look and black behind a light one), on Mica over the grey that the
    /// system makes, and in Classic on the terminal's own ground.
    fn pane(&self, desktop: Option<u8>) -> Hsla {
        as_windows(self.windows, || {
            if self.theme.glass {
                let worst = if self.dark { white() } else { black() };
                self.theme.pane_over(self.theme.held_desktop(desktop.map_or(worst, grey)))
            } else if self.theme.backdrop == Backdrop::Mica {
                over(self.theme.card, grey(glass_style::mica_typical(self.dark)))
            } else {
                over(self.theme.card, to_hsla(self.theme.term.bg))
            }
        })
    }
}

/// The names of the surfaces of `glass_surfaces`, in its order.
fn surface_names() -> Vec<String> {
    let mut names: Vec<String> = [
        "the pane",
        "the sidebar",
        "a panel",
        "a well in the pane",
        "a well in a panel",
        "the chosen choice in the pane's well",
        "the chosen choice in a panel's well",
    ]
    .map(String::from)
    .to_vec();
    for under in ["the pane", "a panel"] {
        for fill in ["a panel's fill", "a well's fill"] {
            for step in ["pointed at", "picked", "pressed", "pressed by a quiet button"] {
                names.push(format!("{fill} {step} on {under}"));
            }
        }
    }
    names
}

/// Every surface that a word of the Glass stands on over these desktops (bare ones, each read through `held_desktop`), each with its name, and with the pill of the picked tab after them where `pills` says so.
fn surfaces_over(worn: &Worn, desktops: &[(String, Hsla)], pills: bool) -> Vec<(String, Hsla)> {
    let names = surface_names();
    let mut all = Vec::new();
    for (label, desktop) in desktops {
        let surfaces = worn.theme.glass_surfaces(worn.theme.held_desktop(*desktop));
        assert_eq!(surfaces.len(), names.len(), "the names are the surfaces of `glass_surfaces`, in its order");
        all.extend(names.iter().zip(surfaces).map(|(name, surface)| (format!("{name} over {label}"), surface)));
        if pills {
            all.push((format!("the picked tab's pill over {label}"), worn.theme.picked_pill_over(*desktop)));
        }
    }
    all
}

/// The surfaces the Glass holds its words to as the code stands: the ones over the worst desktop, and the pill of the picked tab over both.
fn held_today(worn: &Worn) -> Vec<(String, Hsla)> {
    let worst = if worn.dark { white() } else { black() };
    let mut all = surfaces_over(worn, &[("the worst desktop".to_string(), worst)], false);
    for (label, desktop) in [("a white desktop", white()), ("a black desktop", black())] {
        all.push((format!("the picked tab's pill over {label}"), worn.theme.picked_pill_over(desktop)));
    }
    all
}

/// The grounds of a button of the frame, over both worst desktops, with their names.
fn grounds_today(worn: &Worn) -> Vec<(String, Hsla)> {
    let names = ["the bar", "the window's ground", "the card", "the sidebar", "a panel"];
    let mut all = Vec::new();
    for (label, desktop) in [("a white desktop", white()), ("a black desktop", black())] {
        let grounds = worn.theme.glass_grounds_over(&[desktop]);
        all.extend(names.iter().zip(grounds).map(|(name, ground)| (format!("{name} over {label}"), ground)));
    }
    all
}

/// Where an ink reads least among these surfaces: the name of the surface and how it reads there.
fn bound_by(ink: Hsla, on: &[(String, Hsla)]) -> (String, f32) {
    on.iter().map(|(name, surface)| (name.clone(), contrast(over(ink, *surface), *surface))).min_by(|a, b| a.1.total_cmp(&b.1)).expect("a surface")
}

/// The four inks of a theme as the screen shows them over `pane`: where each stands, as a ratio of `text`, and how each reads on the pane (WCAG).
struct Ladder {
    pane: f32,
    ink: [f32; 4],
    ratio: [f32; 4],
    reads: [f32; 4],
}

fn ladder(inks: [Hsla; 4], pane: Hsla, dark: bool) -> Ladder {
    let ink = inks.map(|ink| level(ink, pane, dark));
    Ladder { pane: level(pane, pane, dark), ink, ratio: ink.map(|level| level / ink[0]), reads: inks.map(|ink| contrast(over(ink, pane), pane)) }
}

fn inks_of(theme: &Theme) -> [Hsla; 4] {
    [theme.text, theme.text_dim, theme.text_faint, theme.chrome_rest]
}

fn row(look: &str, desktop: &str, ladder: &Ladder) -> String {
    format!(
        "| {look} | {desktop} | {:.0} | {:.0} | {:.0} | {:.0} | {:.0} | {:.2} | {:.2} | {:.2} | {:.1} | {:.1} | {:.1} | {:.1} |",
        ladder.pane, ladder.ink[0], ladder.ink[1], ladder.ink[2], ladder.ink[3], ladder.ratio[1], ladder.ratio[2], ladder.ratio[3], ladder.reads[0], ladder.reads[1], ladder.reads[2], ladder.reads[3]
    )
}

const HEAD: &str = "| look | desktop | pane | text | dim | faint | rest | dim/text | faint/text | rest/text | text reads | dim reads | faint reads | rest reads |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|";

/// The aim of the ladder on the Glass (the owner's A1023 and A1024; b2898): over the pane of Cursio Dark on a typical desktop the quiet words stand at 0.70 of the main words' number, give or take 0.06, and the faintest
/// at 0.60, give or take 0.06. Cursor's own, as the owner's screenshot reads them (the red channel of the top two per cent): 160 to 166 and 127 to 146 against an answer at 219, that is 0.73 to 0.76 and 0.58 to 0.67.
/// The edges are written ONCE, here: the pin of every look (`look_rules::ink_ladder_tests`) and the test of the Files chip read them.
pub(crate) const DIM_AIM: (f32, f32) = (0.64, 0.76);
pub(crate) const FAINT_AIM: (f32, f32) = (0.54, 0.66);

/// What a surface of the Glass binds an ink to, over a typical desktop: the pane and the rest, with the pill of the picked tab (`surfaces_over` names them).
fn calm_today(worn: &Worn) -> Vec<(String, Hsla)> {
    surfaces_over(worn, &[("a typical desktop".to_string(), typical_desktop())], true)
}

/// The table of the inks as the code stands: over the worst desktop that the hold reads, over a typical grey one (`TYPICAL_DESKTOP`) and over the mean of the light pictures that macOS ships (137), with the surface that
/// binds each floor in the Glass, over the worst desktop and over a typical one. It is the «before» of the pack in the commit that wrote it and the «after» since the quiet words are read on a typical desktop.
#[test]
fn the_table_of_the_three_greys_in_every_look_over_the_pane_as_the_screen_has_it() {
    let looks = worn();
    let mut table = vec![HEAD.to_string()];
    let mut binds = vec!["| look | text (7 on the pane, 4.6 on every surface) | dim (worst: 3.0) | faint (worst: 3.0) | rest (3.0 on the grounds) |\n|---|---|---|---|---|".to_string()];
    let mut calm = vec!["| look | dim (4.6) | faint (4.5) |\n|---|---|---|".to_string()];
    for worn in &looks {
        let typical = TYPICAL_DESKTOP.to_string();
        let desktops: Vec<(&str, Option<u8>)> =
            if worn.theme.glass { vec![("the worst", None), (typical.as_str(), Some(TYPICAL_DESKTOP)), ("137", Some(137))] } else { vec![("-", None)] };
        for (name, desktop) in desktops {
            let pane = worn.pane(desktop);
            let seen = ladder(inks_of(&worn.theme), pane, worn.dark);
            table.push(row(&worn.name, name, &seen));
            // The faint ink is never louder than the quiet one, in any look, over any pane.
            assert!(seen.ink[1] > seen.ink[2], "{}: dim {:.0}, faint {:.0}: two steps, in this order", worn.name, seen.ink[1], seen.ink[2]);
        }
        if worn.theme.glass {
            let held = as_windows(worn.windows, || held_today(worn));
            let grounds = as_windows(worn.windows, || grounds_today(worn));
            let (text, dim, faint) = (bound_by(worn.theme.text, &held[..surface_names().len()]), bound_by(worn.theme.text_dim, &held), bound_by(worn.theme.text_faint, &held));
            let rest = bound_by(worn.theme.chrome_rest, &grounds);
            let cell = |(name, read): (String, f32)| format!("{name}: {read:.2}");
            binds.push(format!("| {} | {} | {} | {} | {} |", worn.name, cell(text), cell(dim), cell(faint), cell(rest)));
            let typical = as_windows(worn.windows, || calm_today(worn));
            calm.push(format!("| {} | {} | {} |", worn.name, cell(bound_by(worn.theme.text_dim, &typical)), cell(bound_by(worn.theme.text_faint, &typical))));
        }
    }
    println!("\n{}\n\n{}\n\n{}\n", table.join("\n"), binds.join("\n"), calm.join("\n"));
}

/// THE AIM, pinned (b2898, the owner's A1024, W1): the Glass of Cursio Dark has three greys of words on the three tables of a platform (a Mac, a Mac with macOS 26 and, where the build can say it, Windows), over the pane as
/// the screen has it on a typical desktop: the quiet words within `DIM_AIM` of the main words' number and the faintest within `FAINT_AIM`. And the cost that he accepted is a number here: over the worst desktop, a white one,
/// the quiet words and the faintest still read a mark's 3 to 1 on the pane (`QUIET_WORST_LEAST`); a look that read less would be a ring that cannot be seen.
#[test]
fn the_glass_of_cursio_dark_has_three_greys_of_words_over_a_typical_desktop_on_every_table_of_a_platform() {
    let mut walked = 0;
    for worn in worn().into_iter().filter(|worn| worn.theme.glass && worn.dark) {
        let typical = ladder(inks_of(&worn.theme), worn.pane(Some(TYPICAL_DESKTOP)), worn.dark);
        let name = &worn.name;
        assert!((DIM_AIM.0..=DIM_AIM.1).contains(&typical.ratio[1]), "{name}: the quiet words stand at {:.2} of the main words over a typical desktop, the aim is {DIM_AIM:?}", typical.ratio[1]);
        assert!((FAINT_AIM.0..=FAINT_AIM.1).contains(&typical.ratio[2]), "{name}: the faintest words stand at {:.2} of the main words over a typical desktop, the aim is {FAINT_AIM:?}", typical.ratio[2]);
        let worst = ladder(inks_of(&worn.theme), worn.pane(None), worn.dark);
        assert!(worst.reads[1] >= QUIET_WORST_LEAST - 0.01, "{name}: the quiet words read {:.2} to 1 on the pane over the worst desktop", worst.reads[1]);
        assert!(worst.reads[2] >= QUIET_WORST_LEAST - 0.01, "{name}: the faintest words read {:.2} to 1 on the pane over the worst desktop", worst.reads[2]);
        walked += 1;
    }
    assert!(walked >= 2, "the tables of a Mac and of macOS 26 at least: {walked}");
}
