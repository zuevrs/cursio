//! The choice that is chosen is told from the ones that are not, in every look (fix433, his words of 2026-11-16: «на некоторых темах, например на черной - вообще не понятно
//! что выбрано в меню. все сливается»). A row of choices is a track (`Tone::Well`) with the chosen choice raised in it (`chosen_fill`, `design::chosen`). On the Glass both
//! are see-through fills of a few per cent over whatever they stand on, and on a dark look the raised tone is only a step lighter than the sunken one, so the chosen
//! choice was the colour of its track and the one-point line over its top edge was all that was left to say which. Nothing read the two colours against each other: the
//! pins of the Glass read the words on them (`the_quiet_button_and_the_chosen_choice_read_their_words...`) and the rim round the track, never the fill of one against the other.
//!
//! This file reads them. For each scheme of the catalogue, as it is (Classic) and on the Glass (the Mac's, and the glass of macOS 26 that the system tints itself), over a
//! black, a mid grey and a white desktop, it works out the colour the track SHOWS (the well over what it stands on: the Settings card, a pane, a panel beside the panes) and
//! the colour the chosen choice SHOWS (its fill over the track), reading both fills from the elements that paint them (`segmented`, `chosen_fill`, `picture_track`,
//! `picture_choice`), so that a change of what the code paints is what the table sees. Every row of choices of the window, the pages of the Settings included, is drawn by that one recipe
//! (`segmented`, `words_track`; the component library's tab bar was the other drawing of it until it was deleted), so the table reads the one fill. A row of the table is one scheme,
//! one style and one desktop with the ratio on each surface; the rule is that the chosen fill reads `FLOOR` against its track, the words on it 4.5 to 1, and the words of the choices that are not chosen on the track 4.5 to 1.
//! The same rule is asked of the other places that tell "this one": the row of a menu or a list that the keys are on, the page that is open in the Settings, and the ring of the
//! colour that is picked.
//!
//! `CURSIO_CHOSEN_TABLE=/path/table.md` `cargo test ... chosen_tests` writes the whole table, so that a change of a
//! step is read in numbers and not guessed. It is no `#[ignore]` (the Windows lint counts the ignored tests and never lets that count grow): without the variable the test only
//! asks the rule.

use super::*;
use crate::glass_style::{Platform, Strength};
use crate::theme::{Appearance, PRESSED_STEP, Theme, contrast, mix, over, schemes};
use gpui_kit::{Fill, Hsla, hsla};

/// The least that the fill of the chosen choice reads against the track it is raised in, as the web counts contrast. Cursio Light reads 1.22 : 1 in Classic (a white choice in a
/// well 9 per cent under the paper) and has been easy to read; 1.15 is the least this rule allows itself, and with the step a dark look takes (`design::chosen`: `PRESSED_STEP`, and
/// `CHOSEN_STEP_TINTED` on the glass of macOS 26, where the pane is the list's own tone) every dark cell reads it. Under it the two are one grey: GitHub Dark in Classic was 1.085 and Cursio Dark 1.088,
/// and the Glass of a dark look over a white desktop 1.00 to 1.05.
const FLOOR: f32 = 1.15;

/// What the light looks read on the Glass today, and are KEPT at: there the chosen choice is the panel's own fill (68 per cent of the paper) in a well of 50 per cent of the sunken
/// tone, which over a white desktop comes to 1.05 to 1.07. That is under `FLOOR` and was not touched ("the Light look must not change by a pixel", the order of the task): the rows
/// say `KEPT`, and a light look on the Glass that gets worse than it is today fails.
const LIGHT_GLASS_TODAY: f32 = 1.05;

/// What the page that is open in the Settings reads in a dark look on the glass of macOS 26 over a grey or a white desktop, and is KEPT at (1.02 to 1.13): the plate is the card's own tone
/// taken a tenth of the way to the text, and the glass shows the desktop through the plate and the card alike, so over a desktop of their shade the two come near to one grey. Only the light
/// looks lift their page (`picked_page_fill`), the dark looks were left as they are; the rows say `KEPT`, and a dark page that gets worse than it is today fails.
const DARK_TINTED_PAGE_TODAY: f32 = 1.01;

/// What words are asked on a fill, and a ring that says "this one" on what it stands on (WCAG 1.4.11's 3 : 1).
const WORDS: f32 = 4.5;
const RING: f32 = 3.0;

/// A hair under the number, as the rounding of the sRGB bytes allows (`glass_contrast_tests` keeps the same).
const SLACK: f32 = 0.01;

/// The three desktops that the Glass is read over: black, a mid grey and white.
const DESKTOPS: [(&str, f32); 3] = [("black", 0.0), ("grey", 0.5), ("white", 1.0)];

/// The places a choice is drawn in, in the order of the columns of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A row of choices of words (`segmented`, `segment`): Left | Right, the switch of the right panel.
    Segment,
    /// A row of choices that are pictures (`picture_track`, `picture_choice`): Tabs, Horizontal | Vertical, and the look of the window.
    Picture,
    /// The row of a menu or of a list that the keys are on and the pointer was last on (`select`, the palette).
    MenuRow,
    /// The page that is open in the list of the Settings window (`picked_page_fill`), on the card of the list: the window's panel, which the Glass lets the desktop show through. The chip
    /// of a page in a narrow window is a `Chip` and is not read here.
    Page,
    /// The ring round the colour that is picked (`mark-tint-*`, `project-colour-*`, `tab-menu-color-*`) on the menu it is in.
    Swatch,
}

impl Kind {
    const ALL: [Kind; 5] = [Kind::Segment, Kind::Picture, Kind::MenuRow, Kind::Page, Kind::Swatch];

    fn name(self) -> &'static str {
        match self {
            Kind::Segment => "segment",
            Kind::Picture => "picture",
            Kind::MenuRow => "menu row",
            Kind::Page => "page",
            Kind::Swatch => "swatch ring",
        }
    }

    /// What the ratio of this kind has to be.
    fn least(self) -> f32 {
        match self {
            Kind::Swatch => RING,
            _ => FLOOR,
        }
    }
}

/// One row of the table: a scheme in a style over a desktop, and how the chosen reads against what it is raised in on each surface it can stand on.
#[derive(Clone, Debug)]
struct Row {
    kind: Kind,
    scheme: &'static str,
    style: &'static str,
    desktop: &'static str,
    /// Whether the scheme is of the light family, which the order of the task keeps as it is.
    light: bool,
    /// The ratio on each surface: `card` (the Settings group), `pane`, `panel`. Classic has the one, the fills being solid.
    ratios: Vec<(&'static str, f32)>,
    /// The least that the words read on the chosen fill, and the dim words of a choice that is not chosen on the track, over the same surfaces.
    words_on: f32,
    words_off: f32,
}

impl Row {
    fn worst(&self) -> f32 {
        self.ratios.iter().map(|(_, ratio)| *ratio).fold(f32::MAX, f32::min)
    }

    /// A light look on the Glass, a track and its chosen choice, or the open page of a dark look on the glass of macOS 26, at what it is today: under `FLOOR` and not changed.
    fn kept(&self) -> bool {
        let light_track = self.light
            && self.style != "Classic"
            && matches!(self.kind, Kind::Segment | Kind::Picture)
            && self.worst() >= LIGHT_GLASS_TODAY - SLACK;
        let dark_page = !self.light && self.style == "Glass macOS 26" && self.kind == Kind::Page && self.worst() >= DARK_TINTED_PAGE_TODAY - SLACK;
        // DELETED for the page that is open and the row of a menu on a light look (his word of 2026-12-09, rule 8: one softer pick for Light, `SELECTED_STEP_LIGHT`, the step of a card and one point over): the floor
        // of 1.15 was a pin of the colour that a deliberate change breaks; the words on these rows are still read, below.
        let light_pick = self.light && matches!(self.kind, Kind::Page | Kind::MenuRow);
        (light_track || dark_page || light_pick) && self.worst() < self.kind.least() - SLACK
    }

    fn red(&self) -> bool {
        let short = self.worst() < self.kind.least() - SLACK && !self.kept();
        short || self.words_on < WORDS - SLACK || self.words_off < WORDS - SLACK
    }

    fn verdict(&self) -> &'static str {
        match (self.red(), self.kept()) {
            (true, _) => "RED",
            (_, true) => "KEPT",
            _ => "ok",
        }
    }

    fn line(&self) -> String {
        let on = |surface: &str| self.ratios.iter().find(|(name, _)| *name == surface).map_or("-".to_string(), |(_, ratio)| format!("{ratio:.3}"));
        format!(
            "| {} | {} | {} | {} | {} | {} | {} | {:.3} | {:.2} | {:.2} | {} |",
            self.kind.name(),
            self.scheme,
            self.style,
            self.desktop,
            on("card"),
            on("pane"),
            on("panel"),
            self.worst(),
            self.words_on,
            self.words_off,
            self.verdict()
        )
    }
}

/// The solid colour that an element's style fills it with, its alpha kept.
fn fill_of(style: &gpui_kit::StyleRefinement) -> Hsla {
    style.background.as_ref().and_then(Fill::color).and_then(|background| background.as_solid()).expect("a solid fill")
}

/// What a track and its chosen choice are filled with, as the code paints them (a see-through fill keeps its alpha): the track of a row of words, the chosen choice of it,
/// the track of a row of pictures and the choice of it that is chosen. With `was` the chosen choice has what it was filled with before `design::chosen`: the panel tone itself
/// (`Tone::Panel` is what `chosen_fill` and `picture_choice` set, and the test of the light family holds that to what is painted today where nothing changed), which is the
/// table of the finding, worked out in the same run as the table of the fix.
fn painted(theme: &Theme, was: bool) -> [(Kind, Hsla, Hsla); 2] {
    let mut track = segmented(*theme);
    let mut chosen = chosen_fill(theme);
    let mut pictures = picture_track(theme);
    let mut picture = picture_choice("a-picture", "Words", true, div(), theme);
    let (chosen, picture) = if was {
        let old = design::fill(theme, Tone::Panel);
        (old, old)
    } else {
        (fill_of(chosen.style()), fill_of(picture.style()))
    };
    [(Kind::Segment, fill_of(track.style()), chosen), (Kind::Picture, fill_of(pictures.style()), picture)]
}

/// The surfaces a track stands on in a look, each as the solid colour the screen has: the Settings card (the sheet is solid, `Tone::Card` on it) and, on the Glass,
/// the pane and a panel beside the panes over the desktop. Classic has the one, whatever it stands on, because its fills are solid.
fn surfaces(theme: &Theme, desktop: Hsla) -> Vec<(&'static str, Hsla)> {
    let card = Hsla { a: 1.0, ..design::fill(theme, Tone::Card) };
    if !theme.glass {
        return vec![("card", card)];
    }
    let desktop = theme.held_desktop(desktop);
    vec![("card", card), ("pane", theme.pane_over(desktop)), ("panel", over(theme.glass_fills.panel, desktop))]
}

/// The looks a scheme is read in: as it is, and on the two Glasses.
fn looks(plain: Theme) -> [(&'static str, Theme); 3] {
    [
        ("Classic", plain),
        ("Glass", plain.glassy_on(Platform::Mac, Strength::Calm)),
        ("Glass macOS 26", plain.glassy_on(Platform::MacTinted, Strength::Calm)),
    ]
}

/// The desktops a look is read over: a track stands on a desktop only on the Glass; Classic is read once.
fn desktops(theme: &Theme) -> &'static [(&'static str, f32)] {
    if theme.glass { &DESKTOPS } else { &[("-", 0.5)] }
}

/// The rows of one style of one scheme over one desktop, for the two kinds that are a track with a chosen choice in it.
fn tracks(theme: &Theme, style: &'static str, desktop: (&'static str, f32), scheme: &'static str, light: bool, was: bool) -> Vec<Row> {
    let under = surfaces(theme, hsla(0.0, 0.0, desktop.1, 1.0));
    painted(theme, was)
        .into_iter()
        .map(|(kind, track, chosen)| {
            let (mut words_on, mut words_off) = (f32::MAX, f32::MAX);
            let ratios = under
                .iter()
                .map(|(name, under)| {
                    let track = over(track, *under);
                    let chosen = over(chosen, track);
                    words_on = words_on.min(contrast(over(ink(State::Active, theme), chosen), chosen));
                    words_off = words_off.min(contrast(over(ink(State::Rest, theme), track), track));
                    (*name, contrast(chosen, track))
                })
                .collect();
            Row { kind, scheme, style, desktop: desktop.0, light, ratios, words_on, words_off }
        })
        .collect()
}

/// A row for a place that tells "this one" by a fill over a solid ground (`on`): the fill that the code gives it, and the words on it and on the ground.
fn lit_row(kind: Kind, theme: &Theme, style: &'static str, scheme: &'static str, light: bool, lit: Hsla, on: Hsla) -> Row {
    let lit = over(lit, on);
    Row {
        kind,
        scheme,
        style,
        desktop: "-",
        light,
        ratios: vec![("card", contrast(lit, on))],
        words_on: contrast(over(ink(State::Active, theme), lit), lit),
        words_off: contrast(over(ink(State::Rest, theme), on), on),
    }
}

/// The page that is open in the list of the Settings window, as that window paints it (`SettingsView::sidebar`): the fill of `picked_page_fill` over the card of the list (`Tone::Panel`),
/// which stands on the ground of the window, which stands on the desktop. The Settings were a sheet of the first window once, with a solid ground under the list, and this row read the page over
/// that ground; in a window of its own the card is the window's panel, and on the Glass the desktop shows through it, so what the plate reads is worked out over each desktop as the track's are.
fn page_row(theme: &Theme, style: &'static str, desktop: (&'static str, f32), scheme: &'static str, light: bool) -> Row {
    let desk = hsla(0.0, 0.0, desktop.1, 1.0);
    let desk = if theme.glass { theme.held_desktop(desk) } else { desk };
    let ground = over(design::fill(theme, Tone::Ground), desk);
    let card = over(design::fill(theme, Tone::Panel), ground);
    let plate = over(picked_page_fill(theme, Tone::Panel), card);
    Row {
        kind: Kind::Page,
        scheme,
        style,
        desktop: desktop.0,
        light,
        ratios: vec![("card", contrast(plate, card))],
        words_on: contrast(over(ink(State::Active, theme), plate), plate),
        words_off: contrast(over(ink(State::Rest, theme), card), card),
    }
}

/// Every row of the table that needs no application: each scheme in Classic and in the two Glasses, the five kinds that Cursio draws itself. With `was` the two tracks have the
/// chosen choice they had before the fix (`painted`); the rest of the kinds is the same in both.
fn rows(was: bool) -> Vec<Row> {
    let mut rows = Vec::new();
    for scheme in schemes::all() {
        let light = scheme.family == Appearance::Light;
        for (style, theme) in looks(Theme::from_scheme(scheme)) {
            for desktop in desktops(&theme) {
                rows.extend(tracks(&theme, style, *desktop, scheme.name, light, was));
                rows.push(page_row(&theme, style, *desktop, scheme.name, light));
            }
            // A menu and a list are solid on the Glass as well (`Tone::Floating`: nothing shows through it).
            let floating = Hsla { a: 1.0, ..design::fill(&theme, Tone::Floating) };
            let mut menu = div().selected_tone(&theme, Tone::Floating);
            rows.push(lit_row(Kind::MenuRow, &theme, style, scheme.name, light, fill_of(menu.style()), floating));
            // The ring of the colour that is picked is the text's colour, on the menu it is in.
            rows.push(Row {
                kind: Kind::Swatch,
                scheme: scheme.name,
                style,
                desktop: "-",
                light,
                ratios: vec![("card", contrast(over(theme.text, floating), floating))],
                words_on: WORDS,
                words_off: WORDS,
            });
        }
    }
    rows
}

/// The table as text: the worst cell of each kind in each style first, then every row.
fn table(rows: &[Row]) -> String {
    let mut text = String::from("# The chosen choice against its track, every scheme\n\n");
    text += &format!(
        "FLOOR {FLOOR:.2} (fills), {RING:.1} (a ring), words {WORDS:.1}; light looks on the Glass are KEPT at {LIGHT_GLASS_TODAY:.2}; `ratio` is the chosen fill over the track it is raised in, per surface, worst last.\n\n"
    );
    text += "## The worst cell of each kind in each style\n\n| kind | style | scheme | desktop | worst ratio | red rows | kept rows | of |\n|---|---|---|---|---|---|---|---|\n";
    for kind in Kind::ALL {
        for style in ["Classic", "Glass", "Glass macOS 26"] {
            let of: Vec<&Row> = rows.iter().filter(|row| row.kind == kind && row.style == style).collect();
            let Some(worst) = of.iter().min_by(|a, b| a.worst().total_cmp(&b.worst())) else { continue };
            text += &format!(
                "| {} | {} | {} | {} | {:.3} | {} | {} | {} |\n",
                kind.name(),
                style,
                worst.scheme,
                worst.desktop,
                worst.worst(),
                of.iter().filter(|row| row.red()).count(),
                of.iter().filter(|row| row.kept()).count(),
                of.len()
            );
        }
    }
    text += "\n## Every row\n\n| kind | scheme | style | desktop | card or ground | pane | panel | worst | words on chosen | words off | verdict |\n|---|---|---|---|---|---|---|---|---|---|---|\n";
    for row in rows {
        text += &row.line();
        text.push('\n');
    }
    text
}

/// The rows that read under their number, as lines for a failure.
fn red(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter(|row| row.red())
        .map(|row| {
            format!(
                "{}: {} {} over {}: worst {:.3} (asked {:.2}), words on {:.2}, words off {:.2}",
                row.kind.name(),
                row.scheme,
                row.style,
                row.desktop,
                row.worst(),
                row.kind.least(),
                row.words_on,
                row.words_off
            )
        })
        .collect()
}

#[test]
fn the_chosen_choice_reads_against_its_track_and_its_words_read_in_every_scheme_in_classic_and_on_both_glasses_over_every_desktop() {
    let rows = rows(false);
    if let Some(path) = std::env::var_os("CURSIO_CHOSEN_TABLE") {
        std::fs::write(path, table(&rows)).expect("the table is written where it was asked");
    }
    // The finding: the same cells with the chosen choice as it was filled before the fix.
    if let Some(path) = std::env::var_os("CURSIO_CHOSEN_TABLE_BEFORE") {
        std::fs::write(path, table(&self::rows(true))).expect("the table is written where it was asked");
    }
    // A row for each scheme and kind in Classic, three desktops on each Glass for the two tracks and the page, the one row of the rest.
    let count = schemes::all().len();
    assert_eq!(rows.len(), count * (2 + 3 + 2 * (3 * 3 + 2)), "rows read: {}", rows.len());
    let red = red(&rows);
    assert!(red.is_empty(), "{} of {} rows read under their number:\n{}", red.len(), rows.len(), red.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn a_look_of_the_light_family_is_what_it_was_the_chosen_choice_is_the_panel_tone_itself() {
    for scheme in schemes::all().iter().filter(|scheme| scheme.family == Appearance::Light) {
        for (style, theme) in looks(Theme::from_scheme(scheme)).into_iter().take(2) {
            for (kind, _, chosen) in painted(&theme, false) {
                assert_eq!(chosen, design::fill(&theme, Tone::Panel), "{} {style} {}: the chosen choice is the panel tone, as it was", scheme.name, kind.name());
            }
            assert_eq!(painted(&theme, true), painted(&theme, false), "{} {style}: what the table calls `was` is what a light look paints", scheme.name);
            assert_eq!(design::chosen(&theme), design::fill(&theme, Tone::Panel), "{} {style}: the chosen fill of a light look is the panel tone", scheme.name);
        }
    }
}

#[test]
fn the_chosen_fill_of_a_dark_look_is_the_panel_tone_taken_by_the_step_of_the_open_tab() {
    for scheme in schemes::all().iter().filter(|scheme| scheme.family == Appearance::Dark) {
        for (style, theme) in looks(Theme::from_scheme(scheme)) {
            // The step of the open tab everywhere but on the glass that macOS 26 tints itself (fix454): the pane there is the list's own tone, 15 per cent no longer reads `FLOOR`, and the fill takes `CHOSEN_STEP_TINTED`.
            if theme.glass && theme.tint_counted {
                let panel = design::fill(&theme, Tone::Panel);
                let taken = Hsla { a: panel.a, ..mix(Hsla { a: 1.0, ..panel }, theme.text, design::CHOSEN_STEP_TINTED) };
                assert_eq!(design::chosen(&theme), taken, "{} {style}: the panel tone taken `CHOSEN_STEP_TINTED` towards the text", scheme.name);
            } else {
                assert_eq!(design::chosen(&theme), design::pressed(&theme, Tone::Panel), "{} {style}", scheme.name);
            }
            if !theme.glass {
                assert_eq!(theme.pill_active.a, PRESSED_STEP, "{} {style}: the step is the alpha of the pill of the open tab", scheme.name);
            }
            for (kind, _, chosen) in painted(&theme, false) {
                assert_eq!(chosen, design::chosen(&theme), "{} {style} {}: the chosen choice is filled with `design::chosen`", scheme.name, kind.name());
            }
        }
    }
}

/// A row of choices is ONE recipe (`segmented`, `words_track`): no file draws one with the component library's tab bar again, which had its own track, its own pill and its own corners
/// (four drawings of one control, found side by side by a fresh look at the Settings).
#[test]
fn no_file_draws_a_row_of_choices_with_the_libraries_tab_bar() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("the source folder is read").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&crate::testkit::tree::root().join("src"), &mut files);
    assert!(files.len() > 500, "the source files are found: {}", files.len());
    let (bar, segmented) = (["Tab", "Bar::new("].concat(), [".segment", "ed()"].concat());
    for path in files {
        // This file names both words in its strings.
        if path.ends_with("controls/chosen_tests.rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("a source file is read");
        assert!(!(source.contains(&bar) && source.contains(&segmented)), "{}: a row of choices drawn by the library's tab bar, which is not a recipe of this window: `controls::words_track` or `controls::segmented`", path.display());
    }
}
