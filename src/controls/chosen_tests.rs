//! The choice that is chosen is told from the ones that are not, in every look (fix433, his words of 2026-11-16: «на некоторых темах, например на черной - вообще не понятно
//! что выбрано в меню. все сливается»). A row of choices is a track (`Tone::Well`) with the chosen choice raised in it (`chosen_fill`, `design::chosen`). On the Glass both
//! are see-through fills of a few per cent over whatever they stand on, and on a dark look the raised tone is only a step lighter than the sunken one, so the chosen
//! choice was the colour of its track and the one-point line over its top edge was all that was left to say which. Nothing read the two colours against each other: the
//! pins of the Glass read the words on them (`the_quiet_button_and_the_chosen_choice_read_their_words...`) and the rim round the track, never the fill of one against the other.
//!
//! This file reads them. For each scheme of the catalogue, as it is (Classic) and on the Glass (the Mac's, and the glass of macOS 26 that the system tints itself), over a
//! black, a mid grey and a white desktop, it works out the colour the track SHOWS (the well over what it stands on: the Settings card, a pane, a panel beside the panes) and
//! the colour the chosen choice SHOWS (its fill over the track), reading both fills from the elements that paint them (`segmented`, `chosen_fill`, `picture_track`,
//! `picture_choice`), so that a change of what the code paints is what the table sees. The rows of the Settings are drawn by the component library (`TabBar::segmented`), which
//! fills the chosen choice with its own `background`; they are read from the library's colours as `apply_component_theme` paints them, with what `chosen_lift` lays over the
//! chosen tab, and next to them (`Kind::Was`) the same cells as the library alone drew them. A row of the table is one scheme, one style and one desktop with the ratio on each
//! surface; the rule is that the chosen fill reads `FLOOR` against its track, the words on it 4.5 to 1, and the words of the choices that are not chosen on the track 4.5 to 1.
//! The same rule is asked of the other places that tell "this one": the row of a menu or a list that the keys are on, the page that is open in the Settings, and the ring of the
//! colour that is picked.
//!
//! `CURSIO_CHOSEN_TABLE=/path/table.md` (and `CURSIO_CHOSEN_LIBRARY_TABLE` for the rows of the library) `cargo test ... chosen_tests` writes the whole table, so that a change of a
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
    /// A row of the Settings, which the component library draws (`TabBar::segmented`): Density, Pane style and every other row of choices of the pages, with `chosen_lift` over
    /// its chosen tab.
    Library,
    /// The same cells as the library alone drew them (its `background` for the chosen tab): what the Settings showed before the lift. It is read, never asked.
    Was,
    /// The row of a menu or of a list that the keys are on and the pointer was last on (`select`, the palette).
    MenuRow,
    /// The page that is open in the list of the Settings window (`picked_page_fill`), on the card of the list: the window's panel, which the Glass lets the desktop show through. The chip
    /// of a page in a narrow window is a `Chip` and is not read here.
    Page,
    /// The ring round the colour that is picked (`mark-tint-*`, `project-colour-*`, `tab-menu-color-*`) on the menu it is in.
    Swatch,
}

impl Kind {
    const ALL: [Kind; 7] = [Kind::Segment, Kind::Picture, Kind::Library, Kind::Was, Kind::MenuRow, Kind::Page, Kind::Swatch];

    fn name(self) -> &'static str {
        match self {
            Kind::Segment => "segment",
            Kind::Picture => "picture",
            Kind::Library => "settings row",
            Kind::Was => "settings row, library alone",
            Kind::MenuRow => "menu row",
            Kind::Page => "page",
            Kind::Swatch => "swatch ring",
        }
    }

    /// What the ratio of this kind has to be: nothing of what is only read.
    fn least(self) -> f32 {
        match self {
            Kind::Swatch => RING,
            Kind::Was => 0.0,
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
            && matches!(self.kind, Kind::Segment | Kind::Picture | Kind::Library)
            && self.worst() >= LIGHT_GLASS_TODAY - SLACK;
        let dark_page = !self.light && self.style == "Glass macOS 26" && self.kind == Kind::Page && self.worst() >= DARK_TINTED_PAGE_TODAY - SLACK;
        (light_track || dark_page) && self.worst() < self.kind.least() - SLACK
    }

    fn red(&self) -> bool {
        let short = self.worst() < self.kind.least() - SLACK && !self.kept();
        short || self.words_on < WORDS - SLACK || self.words_off < WORDS - SLACK
    }

    fn verdict(&self) -> &'static str {
        match (self.kind, self.red(), self.kept()) {
            (Kind::Was, _, _) if self.words_on < WORDS - SLACK || self.words_off < WORDS - SLACK => "RED",
            (Kind::Was, _, _) => {
                if self.worst() < FLOOR - SLACK { "was red" } else { "was ok" }
            }
            (_, true, _) => "RED",
            (_, _, true) => "KEPT",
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

/// The rows of the Settings, from the library's own colours (`apply_component_theme` paints them): the chosen tab is filled with its `background` and, in a dark look, the lift
/// of `chosen_lift_colour` is laid over it; the track is its `tab_bar_segmented`. For each cell the row of what the library alone drew (`Kind::Was`) comes first.
#[cfg(feature = "offscreen")]
fn library_rows(cx: &mut gpui_kit::App) -> Vec<Row> {
    let mut rows = Vec::new();
    for scheme in schemes::all() {
        let light = scheme.family == Appearance::Light;
        for (style, theme) in looks(Theme::from_scheme(scheme)) {
            crate::theme::apply_component_theme(&theme, cx);
            let (background, track, words_on, words_off) = {
                let colors = &gpui_kit::component::Theme::global(cx).colors;
                (colors.background, colors.tab_bar_segmented, colors.tab_active_foreground, colors.tab_foreground)
            };
            // The sheet of the Settings is solid, whatever the window is: the one surface a row of it stands on is the card of its group, on every desktop alike.
            let under: Vec<_> = surfaces(&theme, hsla(0.0, 0.0, 0.5, 1.0)).into_iter().filter(|(name, _)| *name == "card").collect();
            for (kind, lift) in [(Kind::Was, None), (Kind::Library, chosen_lift_colour(&theme))] {
                let (mut on, mut off) = (f32::MAX, f32::MAX);
                let ratios = under
                    .iter()
                    .map(|(name, under)| {
                        let track = over(track, *under);
                        let chosen = lift.map_or(background, |lift| over(lift, background));
                        on = on.min(contrast(over(words_on, chosen), chosen));
                        off = off.min(contrast(over(words_off, track), track));
                        (*name, contrast(chosen, track))
                    })
                    .collect();
                rows.push(Row { kind, scheme: scheme.name, style, desktop: "-", light, ratios, words_on: on, words_off: off });
            }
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
                of.iter().filter(|row| row.red() || (row.kind == Kind::Was && row.worst() < FLOOR - SLACK)).count(),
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

// The kit's test application is in its test support, which the offscreen build brings in: the window-only build has none.
#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn the_rows_of_the_settings_read_their_chosen_tab_against_the_track_with_the_lift_laid_over_it_in_every_scheme(cx: &mut gpui_kit::TestAppContext) {
    let rows = cx.update(|cx| {
        gpui_kit::init(cx);
        library_rows(cx)
    });
    if let Some(path) = std::env::var_os("CURSIO_CHOSEN_LIBRARY_TABLE") {
        std::fs::write(path, table(&rows)).expect("the table is written where it was asked");
    }
    // Two rows (what the library drew and what is drawn now) for each scheme in each of the three looks.
    assert_eq!(rows.len(), schemes::all().len() * 2 * 3, "rows read: {}", rows.len());
    let red = red(&rows);
    assert!(red.is_empty(), "{} of {} rows read under their number:\n{}", red.len(), rows.len(), red.iter().take(60).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn a_look_of_the_light_family_is_what_it_was_the_chosen_choice_is_the_panel_tone_itself_and_the_library_row_has_no_lift() {
    for scheme in schemes::all().iter().filter(|scheme| scheme.family == Appearance::Light) {
        for (style, theme) in looks(Theme::from_scheme(scheme)).into_iter().take(2) {
            for (kind, _, chosen) in painted(&theme, false) {
                assert_eq!(chosen, design::fill(&theme, Tone::Panel), "{} {style} {}: the chosen choice is the panel tone, as it was", scheme.name, kind.name());
            }
            assert_eq!(painted(&theme, true), painted(&theme, false), "{} {style}: what the table calls `was` is what a light look paints", scheme.name);
            assert_eq!(design::chosen(&theme), design::fill(&theme, Tone::Panel), "{} {style}: the chosen fill of a light look is the panel tone", scheme.name);
            assert!(chosen_lift_colour(&theme).is_none(), "{} {style}: a light look lays nothing over the chosen tab of the library", scheme.name);
            assert!(chosen_lift(&theme, 1, Some(1)).is_none(), "{} {style}: and no element", scheme.name);
        }
    }
}

#[test]
fn the_chosen_fill_of_a_dark_look_is_the_panel_tone_taken_by_the_step_of_the_open_tab_and_the_lift_of_the_library_row_is_the_same_colour() {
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
            // The library's chosen tab is the raised tone; the lift laid over it is the colour that the step of the open tab gives a choice of ours on a solid ground. The sheet of the Settings is
            // solid, so the lift keeps `PRESSED_STEP` also where `design::chosen` takes `CHOSEN_STEP_TINTED` (fix454).
            let lifted = over(chosen_lift_colour(&theme).expect("a dark look has a lift"), Hsla { a: 1.0, ..design::fill(&theme, Tone::Raised) });
            let ours = Hsla { a: 1.0, ..design::pressed(&theme, Tone::Panel) };
            let (a, b) = (lifted.to_rgb(), ours.to_rgb());
            assert!((a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs() < 1e-4, "{} {style}: the lifted tab {a:?} is the chosen fill {b:?}", scheme.name);
            assert!(chosen_lift(&theme, 2, Some(2)).is_some() && chosen_lift(&theme, 1, Some(2)).is_none() && chosen_lift(&theme, 0, None).is_none());
        }
    }
}

/// Every file that has a row of the library (`.segmented()`) says what its chosen tab is lifted with (`chosen_lift`): a new row that does not is a row that
/// reads as one fill on a dark look.
#[test]
fn every_file_that_draws_a_row_of_the_library_lays_the_lift_over_its_chosen_tab() {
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
    let mut rows = 0;
    for path in files {
        // This file names both words in its strings.
        if path.ends_with("controls/chosen_tests.rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("a source file is read");
        let bars = source.matches("TabBar::new(").count();
        let segmented = source.matches(".segmented()").count();
        if bars == 0 || segmented == 0 {
            continue;
        }
        rows += segmented;
        let lifts = source.matches("controls::chosen_lift(").count();
        assert!(lifts >= 1, "{}: {segmented} row(s) of the library with no `controls::chosen_lift(` over the chosen tab", path.display());
    }
    assert!(rows >= 7, "the rows of the Settings are found by their text: {rows}");
}
