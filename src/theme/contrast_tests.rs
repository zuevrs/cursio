//! `scheme_contrast`: every pair of colours that the window draws one on the other, in every one of the sixteen schemes, held to the
//! least that the pair is read at. Words are read at 4.5 to 1 (WCAG 1.4.3, AA); what is only seen and has to be found (a dot, a glyph, the
//! block of a cursor) at 3 to 1 (WCAG 1.4.11). The other tests of this folder hold a family of pairs each (the ink of `ink_surfaces`, the
//! pairs of `chrome_pairs`, the focus ring, the picked row, a switch that is off); this one is the table of the screens, so that a pair that
//! the app draws and no family knows (a word on the chip of a state, the plus of an added line, the dot on the quiet tile of a mark, the
//! block of the cursor, a link, a line of code) is held as well, and a NEW scheme that falls under a floor is told which pair it is.
//!
//! Each recipe is the one of the file that draws it (named in the pair): a surface or an ink that the app works out in its own module
//! (`chat_ui`, which a test of this folder cannot call) is written again here from the same lines, and the pair says where. When one of
//! those changes, the pair is mended here with it.
//!
//! Run it with `-- --nocapture` for the table that `contrast.md` of the run `fix14_themes_contrast` is made of.

use super::*;
use crate::design::{self, Tone};
use crate::highlight::{Palette, palette_on};

/// What words are read at (WCAG 1.4.3 AA, the size of the text does not lower it in this window: the small print is the most of it).
const WORDS: f32 = 4.5;
/// How much of the colour of a change a diff's line has over the block's surface (`chat_ui::code_blocks::DIFF_TINT`, written again: a test of this folder cannot reach the Thread's private names).
const DIFF_TINT: f32 = 0.12;

/// What is only seen, and has to be found: a dot, a glyph, a mark, the block of a cursor (WCAG 1.4.11).
const MARK: f32 = 3.0;
/// What a hint or a comment that programs write in bright black may recede to (the owner's floor of `what_programs_write_quietly_can_still_be_seen`).
const HINT: f32 = 2.0;
/// What the terminal's text may read at on a match that the find bar lights: the 3 to 1 of text in a selection (`legible`, the test of `element.rs`). A low-contrast
/// scheme (Solarized's text is 4.7 to 1 on its own ground) cannot have a match that is seen and words on it at 4.5, so the floor is the selection's.
const FOUND: f32 = 3.0;
/// The shape of a selection against the pane it lies on (`SELECTION_LEAST`, the one number of `legible`).
const SELECTION: f32 = SELECTION_LEAST;

/// One pair that the window draws: `ink` on `ground`, read at least `floor` to 1.
struct Pair {
    group: &'static str,
    what: String,
    ink: Hsla,
    ground: Hsla,
    floor: f32,
}

impl Pair {
    /// How far apart the two read, with the ink laid over the ground first when it lets some of it through.
    fn got(&self) -> f32 {
        contrast(over(self.ink, self.ground), self.ground)
    }
}

/// The fills that a state word can be laid on besides the grounds of `drawn`, each as one solid colour and as the file that draws it has it: the chip of a run in the
/// Automations card (`rail_ui/runs.rs`: the picked step of the well), the quiet button at rest, pointed at and held down (`design::quiet`: the chips of a pane's head), the
/// two chips of the Board that wear a tint of a state (`workspace/overview.rs`), the pill of the picked tab at its top and at its foot (`design::picked_look` over the
/// ground, where the second line of a vertical tab stands), the sidebar's row that is pointed at, and every tone of the ladder and the card with a row on it that is
/// pointed at, picked and held down (`design::hover|selected|pressed`). The chip token on the pane is `a chip` of the grounds and is not said again.
fn lit_fills(theme: &Theme) -> Vec<(String, Hsla)> {
    let solid = |colour: Hsla| Hsla { a: 1.0, ..colour };
    let raised = solid(design::fill(theme, Tone::Raised));
    let ground = solid(design::fill(theme, Tone::Ground));
    let (quiet, pill) = (design::quiet(theme), design::picked_look(theme));
    let mut fills = vec![
        ("the chip of a run".to_string(), design::selected(theme, Tone::Sunken)),
        ("a quiet button at rest".to_string(), quiet.fill),
        ("a quiet button pointed at".to_string(), quiet.hover),
        ("a quiet button held down".to_string(), quiet.pressed),
        ("the Board's chip of an agent that asks".to_string(), mix(raised, theme.waiting, 0.2)),
        ("the Board's chip of an agent that failed".to_string(), mix(raised, theme.danger, 0.16)),
        ("the pill of the picked tab, at its top".to_string(), over(pill.top, ground)),
        ("the pill of the picked tab, at its foot".to_string(), over(pill.bottom, ground)),
        ("a row of the sidebar that is pointed at".to_string(), design::hover_over(theme, theme.sidebar)),
    ];
    for tone in Tone::ALL {
        for (state, fill) in [("pointed at", design::hover(theme, tone)), ("picked", design::selected(theme, tone)), ("pressed", design::pressed(theme, tone))] {
            fills.push((format!("a {tone:?} row that is {state}"), fill));
        }
    }
    fills
}

/// The table of one scheme, as the window draws it (flat: the glass only moves the text and has its own tests).
fn drawn(scheme: &Scheme) -> Vec<Pair> {
    let theme = Theme::from_scheme(scheme);
    let dark = theme.appearance == Appearance::Dark;
    let solid = |colour: Hsla| Hsla { a: 1.0, ..colour };
    let pane = to_hsla(theme.term.bg);
    let raised = solid(design::fill(&theme, Tone::Raised));
    // `chat_ui::code_blocks::block_ground` and `well_ground`: ONE surface for every block of the Thread (the body of code, a table, a command, the rows of a file, a diff), which is the fill of the
    // card of a turn's end (`thread_card::Seat::Turn`): a fiftieth of the text over the pane in a dark scheme, the paper in a light one. It was a twentieth over the pane for a block of code and the
    // `Sunken` tone for a well, and this pins the NEW fact.
    let well = if dark { mix(pane, theme.text, 0.02) } else { raised };
    // `chat_ui::user_box::ground`: the paper lit one `HOVER_STEP` towards the text in a dark scheme, the paper itself in a light one.
    let user_box = mix(raised, theme.text, if dark { HOVER_STEP } else { 0.0 });
    let block = well;
    // `chat_ui::code_blocks::legible`: the ink where it is read on the pane, and the text where it is not.
    let legible = |ink: Hsla| if contrast(over(ink, pane), pane) >= WORDS { ink } else { theme.text };
    let mut pairs = Vec::new();
    let mut add = |group: &'static str, what: String, ink: Hsla, ground: Hsla, floor: f32| pairs.push(Pair { group, what, ink, ground, floor });

    // The words of the window on each ground they are set on (`widgets`, `chat_ui`, `workspace`: the pane, a card, the sheet, the sidebar,
    // a chip, the field, a well, the user's box), and the colours of a state as words on them.
    let grounds = [
        ("the pane", pane),
        ("a card", over(theme.card, pane)),
        ("the sheet", theme.overlay),
        ("the sidebar", theme.sidebar),
        ("a chip", over(theme.chip, pane)),
        ("the field", theme.field_ground()),
        ("a well", well),
        ("the user's box", user_box),
    ];
    for (name, ground) in grounds {
        add("words", format!("text on {name}"), theme.text, ground, WORDS);
        add("words", format!("text_dim on {name}"), theme.text_dim, ground, WORDS);
        add("words", format!("text_faint on {name}"), theme.text_faint, ground, FAINT_LEAST);
        for (what, ink) in [("danger", theme.danger), ("warn", theme.warn), ("ok", theme.ok)] {
            add("state words", format!("{what} words on {name}"), ink, ground, WORDS);
        }
    }
    // The same three words on every fill that a row, a chip or a button is LIT with (`lit_fills`), which the grounds above are not: in Cursio Light they read 3.4 to just
    // under 4.5 there until `build19_light_contrast` (the chip of a run 3.8, the second line of the picked tab 3.6, a row held down on a well 3.4), 45 of 75 pairs. They are
    // held in the light schemes only, which is what the owner asked for. The dark ones are short on a few of the same fills, only where a row is held down or picked
    // (Cursio Dark's `danger` on 7, two to six fills of five derived schemes, 3.7 to 4.5 to 1): `design13_light_contrast` put it to him and recommends to leave them, so
    // a row for them here is his word to be had first.
    if !dark {
        for (name, fill) in lit_fills(&theme) {
            for (what, ink) in [("danger", theme.danger), ("warn", theme.warn), ("ok", theme.ok)] {
                add("state words", format!("{what} words on {name}"), ink, fill, WORDS);
            }
        }
    }
    // A Project's colour (`Theme::project`, `build100_g3`, t3) is a mark: on the grounds of the chip, the list and the menu that picks it, and on every fill that a
    // row, a chip or a button is LIT with where it stands (not on the Board's chips or the chip of a run, which it is never drawn on). 4.5 to 1, the floor of
    // words, in every scheme: it is worked out from the same surfaces in `Theme::inked`, so a scheme that falls under it is told which colour on which fill.
    for (ix, ink) in theme.project.iter().enumerate() {
        for (name, ground) in grounds {
            add("project colours", format!("{} on {name}", PROJECT_NAMES[ix]), *ink, ground, WORDS);
        }
        for (name, fill) in lit_fills(&theme).into_iter().filter(|(name, _)| !name.starts_with("the Board") && !name.starts_with("the chip of a run")) {
            add("project colours", format!("{} on {name}", PROJECT_NAMES[ix]), *ink, fill, WORDS);
        }
    }
    // The accent as words, drawn as it is (the lines of `accent_rules` that say `// accent: press` for a word: the port link of a tab, `Make branch`, the link
    // to a pull request, `Open` of a browser line, the label of the way on): on the pane, a card, the sheet and the sidebar. The Thread's own links go through
    // `chat_ui::code_blocks::legible`, which gives the text where the accent is not read on the pane, and are not here.
    for (name, ground) in [grounds[0], grounds[1], grounds[2], grounds[3]] {
        add("accent", format!("the accent as words (a link) on {name}"), theme.accent, ground, WORDS);
    }
    add("accent", "what is written on a fill of the accent".into(), theme.on_fill, theme.accent, WORDS);
    add("accent", "what is written on the picked row".into(), theme.on_pick, theme.pick, WORDS);
    // The text on a row that is lit, picked or pressed, on every tone that a row stands on (`design::hover|selected|pressed`).
    for tone in Tone::ALL {
        for (state, fill) in [("pointed at", design::hover(&theme, tone)), ("picked", design::selected(&theme, tone)), ("pressed", design::pressed(&theme, tone))] {
            add("picked", format!("text on a {tone:?} row that is {state}"), theme.text, fill, WORDS);
            add("picked", format!("text_dim on a {tone:?} row that is {state}"), theme.text_dim, fill, WORDS);
        }
    }

    // How an agent stands, as the dot at the corner of its mark (`widgets::status_dot`, `rail_ui::tone`): over the rail's pill (the sheet's
    // tone) and over the quiet tile of the mark (`widgets::quiet_tile`), a quarter of it outside the tile; also on the pane and the sidebar
    // where the same dots stand in the tabs and the Sessions rows.
    let tile = crate::widgets::quiet_tile(theme);
    for (name, ground) in [("the rail's pill", theme.overlay), ("the quiet tile of a mark", tile), ("the pane", pane), ("the sidebar", theme.sidebar)] {
        for (what, ink) in [
            ("asking", theme.waiting),
            ("done", theme.done),
            ("failed", theme.failed_mark()),
            ("at work (a ring that turns)", theme.text_dim),
            ("at work (a dot that stands still)", theme.text),
            ("idle", theme.text_faint),
        ] {
            add("rail", format!("the dot of an agent that is {what} on {name}"), ink, ground, MARK);
        }
    }
    add("rail", "the glyph of a mark on its quiet tile".into(), theme.text, tile, WORDS);

    // The chips that say how something stands, on their tints (`workspace/overview.rs` stand).
    add("chips", "warn words on the Board's chip of an agent that asks".into(), theme.warn, mix(raised, theme.waiting, 0.2), WORDS);
    add("chips", "danger words on the Board's chip of an agent that failed".into(), theme.danger, mix(raised, theme.danger, 0.16), WORDS);
    add("chips", "accent words on the Board's chip of an agent at work".into(), theme.accent, mix(raised, theme.accent, 0.16), WORDS);
    // The words of a blocked task in the tray of to-dos (`chat_ui/rich/todo_tray.rs`), which stand on the pane and not on a chip, kept to the harder case: the
    // warning's words (the text where it is not read on the pane) on the user's box with a little of the red in it.
    for amount in [0.14, 0.16] {
        add("chips", format!("the words of a blocked task on its chip ({amount})"), legible(theme.warn), mix(user_box, theme.danger, amount), WORDS);
    }
    add("chips", "text on a well that was refused".into(), theme.text, design::refused(&theme), WORDS);
    add("chips", "text on a field that was refused".into(), theme.text, theme.form_fill_refused(), WORDS);

    // A diff: the line's own words in the text's colour and its sign in the colour of the change, on the fill of the change.
    // `chat_ui/rows.rs` (the tool row), `chat_ui/ask_card.rs` (the ask card) and `chat_ui/code_blocks.rs` (a diff in a block of code), all of them `DIFF_TINT` (12 per cent) of the colour over the
    // block's one surface (they were 16, 18 and 12), `workspace/peek.rs` (the Changes panel, `Theme::line_wash` of the colour over the pane: 7.8 per cent at rest and 15.6 under the pointer in a dark look, 9.7 and 19.4 in a light one).
    // The fill is made of `diff_tint` (the Light look pack: the mark's own colour in a dark look, and in a light one the same hue at a middle tone), as the places that draw it make it.
    let (rest, under) = theme.line_wash();
    let changes = [
        ("a tool row", theme.diff_fill(well, true, DIFF_TINT), theme.diff_fill(well, false, DIFF_TINT)),
        ("an ask card", theme.diff_fill(well, true, DIFF_TINT), theme.diff_fill(well, false, DIFF_TINT)),
        ("the Changes panel", over(theme.diff_tint(true).opacity(rest), pane), over(theme.diff_tint(false).opacity(rest), pane)),
        ("the Changes panel, pointed at", over(theme.diff_tint(true).opacity(under), pane), over(theme.diff_tint(false).opacity(under), pane)),
    ];
    for (name, added, removed) in changes {
        add("diff", format!("text on an added line of {name}"), theme.text, added, WORDS);
        add("diff", format!("the plus of an added line of {name}"), theme.ok, added, MARK);
        add("diff", format!("text on a removed line of {name}"), theme.text, removed, WORDS);
        add("diff", format!("the minus of a removed line of {name}"), theme.danger, removed, MARK);
    }

    // The code of a block (`highlight::palette_on`, on the block's ground): every kind of it.
    let palette = palette_on(&theme, block);
    for kind in Palette::KINDS {
        let floor = if format!("{kind:?}") == "Comment" { MARK } else { WORDS };
        add("code", format!("{kind:?} in a block of code"), palette.color(kind), block, floor);
    }
    // The command of a card that opens from a row that says the agent's words (`chat_ui/rich.rs` `shell_card`, his A1038a): the same palette fitted to the ground that the card is
    // filled with, which is the well's (`chat_ui::code_blocks::well_ground`; the one surface of every block since the Thread's surfaces were made one, so the same as the block's).
    let in_card = palette_on(&theme, well);
    for kind in Palette::KINDS {
        let floor = if format!("{kind:?}") == "Comment" { MARK } else { WORDS };
        add("code", format!("{kind:?} in the command of a card"), in_card.color(kind), well, floor);
    }

    // The terminal (`element.rs`): its hues, the quiet bright black, the block of the cursor with the letter under it, the selection, a found match.
    for at in [1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14] {
        add("terminal", format!("ANSI {at} on the pane"), to_hsla(theme.term.ansi[at]), pane, MARK);
    }
    add("terminal", "ANSI 8 (bright black: hints and comments) on the pane".into(), to_hsla(theme.term.ansi[8]), pane, HINT);
    add("terminal", "the block of the cursor on the pane (and so the letter under it)".into(), to_hsla(theme.term.cursor), pane, MARK);
    add("terminal", "the letter under the block of the cursor".into(), to_hsla(theme.term.cursor_text), to_hsla(theme.term.cursor), MARK);
    add("terminal", "the selection on the pane".into(), over(theme.term.selection, pane), pane, SELECTION);
    add("terminal", "text in the selection".into(), to_hsla(theme.term.fg), over(theme.term.selection, pane), MARK);
    for (name, ground) in [("the pane", pane), ("the user's box", user_box), ("a well", well)] {
        add("terminal", format!("the Thread's text in a selection on {name}"), theme.text, over(theme.term.selection, ground), MARK);
    }
    add("terminal", "text on a match of the search".into(), to_hsla(theme.term.fg), over(theme.find_match, pane), FOUND);
    add("terminal", "text on the match that the search is on".into(), to_hsla(theme.term.fg), over(theme.find_current, pane), FOUND);
    pairs
}

/// Every pair of every scheme that is under its floor, as `(scheme id, group, what, got, floor)`.
pub(super) fn misses_of(schemes: &[Scheme]) -> Vec<(&'static str, &'static str, String, f32, f32)> {
    let mut out = Vec::new();
    for scheme in schemes {
        for pair in drawn(scheme) {
            let got = pair.got();
            if got + 1e-4 < pair.floor {
                out.push((scheme.id, pair.group, pair.what, got, pair.floor));
            }
        }
    }
    out
}

/// Pairs that are under their floor on one of Cursio's own two looks, which are written by hand and which every golden picture is made in: not mended by the
/// table, the owner's to decide. Each is `(scheme id, the pair, what it reads today)`; the number is a floor under the reading, so that a pair that gets worse
/// is a failure too, and a pair that is mended is a row to delete (the test says so). A derived scheme has no row here.
/// It is EMPTY since `fix23_cursio_contrast`: the 17 pairs that `fix14_themes_contrast` parked here (one of Cursio Dark, 16 of Cursio Light) were mended in the
/// tokens, lightness only, on the owner's word of 2026-10-22. A row put back is a decision to be asked of him again, and
/// `only_the_two_looks_of_cursio_are_left_to_the_owner` still keeps a derived scheme out of the list.
const OWNER_DECIDES: &[(&str, &str, f32)] = &[
];

/// Pairs of the derived schemes that are under their floor and not yet mended: `(scheme id, the pair)`. Each mend deletes its rows, and a row whose pair reads
/// its floor already is a failure ("delete the row"), so the list only gets shorter and a mend that is undone is told. It was the whole of the table's
/// failures on r52 (`080f58c2`) for the derived schemes; an empty list is the end of it.
const NOT_YET: &[(&str, &str)] = &[
];

#[test]
fn scheme_contrast() {
    let mut misses = String::new();
    let mut table = String::from("| scheme | pairs | misses | worst pair | reads |\n|---|---|---|---|---|\n");
    for scheme in schemes::all() {
        let pairs = drawn(scheme);
        let mut missed = 0;
        let mut worst = (f32::MAX, String::new());
        for pair in &pairs {
            let got = pair.got();
            let margin = got / pair.floor;
            if margin < worst.0 {
                worst = (margin, format!("{} / {} ({:.2}, least {})", pair.group, pair.what, got, pair.floor));
            }
            if got + 1e-4 >= pair.floor {
                continue;
            }
            missed += 1;
            if let Some((_, _, least)) = OWNER_DECIDES.iter().find(|(id, what, _)| *id == scheme.id && *what == pair.what) {
                assert!(got + 0.015 >= *least, "{}: {} reads {got:.2}, it was {least:.2} when the owner was told", scheme.name, pair.what);
                continue;
            }
            if NOT_YET.contains(&(scheme.id, pair.what.as_str())) {
                continue;
            }
            misses.push_str(&format!("    ({:?}, {:?}), // {:<12} {got:5.2} (least {})\n", scheme.id, pair.what, pair.group, pair.floor));
        }
        table.push_str(&format!("| {} | {} | {} | {} | {:.2} of its floor |\n", scheme.name, pairs.len(), missed, worst.1, worst.0));
    }
    println!("{table}");
    // A row that no longer names a pair under its floor is a mend that is done: its row goes.
    let mut stale = String::new();
    for (id, what) in NOT_YET {
        let scheme = schemes::find(id).unwrap_or_else(|| panic!("NOT_YET names a scheme that is not there: {id}"));
        match drawn(scheme).iter().find(|pair| pair.what == *what) {
            None => stale.push_str(&format!("    {id}: no pair is called {what:?}\n")),
            Some(pair) if pair.got() + 1e-4 >= pair.floor => stale.push_str(&format!("    {id}: {what:?} reads {:.2} now: delete its row\n", pair.got())),
            Some(_) => {}
        }
    }
    for (id, what, _) in OWNER_DECIDES {
        let scheme = schemes::find(id).unwrap_or_else(|| panic!("OWNER_DECIDES names a scheme that is not there: {id}"));
        match drawn(scheme).iter().find(|pair| pair.what == *what) {
            None => stale.push_str(&format!("    {id}: no pair is called {what:?}\n")),
            Some(pair) if pair.got() + 1e-4 >= pair.floor => stale.push_str(&format!("    {id}: {what:?} reads {:.2} now: delete its row\n", pair.got())),
            Some(_) => {}
        }
    }
    assert!(stale.is_empty(), "rows of the two lists that are no longer true:\n{stale}");
    assert!(misses.is_empty(), "pairs under their floor, as rows (scheme, pair):\n{misses}");
}

#[test]
fn only_the_two_looks_of_cursio_are_left_to_the_owner() {
    assert!(OWNER_DECIDES.iter().all(|(id, _, _)| matches!(*id, "dark" | "light")), "a derived scheme is mended, not parked");
}

#[test]
fn a_scheme_that_falls_under_a_floor_is_told_which_pair() {
    // Nord with an accent that is its own background, and a cursor that is its own background: the two pairs that cannot be read are named.
    let nord = *schemes::find("nord").expect("nord");
    let mut bad = nord;
    bad.chrome = Chrome::Derived { accent: nord.term.bg };
    bad.term.cursor = nord.term.bg;
    bad.id = "nord-with-no-accent";
    let missed = misses_of(&[bad]);
    let names: Vec<&str> = missed.iter().map(|(_, _, what, _, _)| what.as_str()).collect();
    assert!(names.iter().any(|what| what.contains("the accent as words (a link) on the pane")), "{names:?}");
    assert!(names.iter().any(|what| what.contains("the block of the cursor on the pane")), "{names:?}");
    // And Nord as it is has none of them.
    assert!(misses_of(&[nord]).iter().all(|(_, _, what, _, _)| !what.contains("the accent as words")), "Nord's accent is read");
}

#[test]
fn the_table_has_a_pair_of_each_kind_in_every_scheme() {
    for scheme in schemes::all() {
        let pairs = drawn(scheme);
        for group in ["words", "state words", "accent", "picked", "rail", "chips", "diff", "code", "terminal", "project colours"] {
            assert!(pairs.iter().any(|pair| pair.group == group), "{}: no pair of {group}", scheme.name);
        }
        assert!(pairs.len() > 150, "{}: only {} pairs", scheme.name, pairs.len());
    }
}

/// Cursio Light's picked row and its primary button are the accent itself, the one blue, as `pick_of` has it for a scheme whose accent white is read on: the deeper
/// accent that the words of a chip need (`fix23_cursio_contrast`) is then the picked row's too, and no second blue is left that nobody mended.
#[test]
fn the_picked_row_of_cursio_light_is_its_accent_and_the_rule_of_the_other_schemes_agrees() {
    let light = Theme::from_scheme(schemes::find("light").expect("light"));
    let hex = |colour: Hsla| {
        let c = colour.to_rgb();
        [c.r, c.g, c.b].map(|part| (part * 255.0).round() as u8)
    };
    assert_eq!(hex(light.pick), hex(light.accent), "the fill of a picked row is the accent's own blue");
    assert_eq!(hex(pick_of(light.accent, false)), hex(light.pick), "`pick_of` gives the accent itself where white is read on it");
}
