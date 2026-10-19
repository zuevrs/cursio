//! What is pointed at has one recipe. The window's hover is the text's own ink at 6 per cent of an alpha over whatever the thing stands
//! on (`design::wash`; over a tone, `design::hover`; over a fill that is no tone, `design::hover_over`), and what is pressed is the same at
//! 15 (`design::press`). It does not change the border of the thing and it does not pick a colour of its own. This test reads the sources
//! and counts, file by file, the lines that make a colour for a hover BY HAND: a line that names a hover (`hover`, `hovered`, `hover_bg`,
//! `group_hover`, `pointed`; any case) and mixes, tints or writes a colour in the same line (`mix(`, `.opacity(0.34)`, `hsla(`, `rgba(`,
//! `rgb(`, `white()`, `black()`, the card of a question's own `lit(`), or a line whose hover sets the border of the thing. A file may have as
//! many as `ALLOWED` says and no more, a file that is not in the table has none, and a number that is higher than the code needs is
//! lowered: the budget only goes down.
//!
//! The kinds a row of the table may name, in plain words in the row:
//! - tint: a thing that is tinted with a status colour at rest (the colour of what waits, of a warning, of the accent) and whose hover is
//!   that tint taken further: it has no bare fill for a wash to lie on;
//! - own ground: a card that steps its own ground (it is no tone of the ladder) and is washed with the recipe's own steps;
//! - ring: a thing that is no fill at all (a swatch of a colour), whose hover is its ring.
//!
//! It is a grep and cannot see everything: a colour that is made in one place and handed to a hover in another (`let c = mix(..)` then
//! `.hover(.. c)` on lines that name no hover) is counted where a hover is named, and not where it is made. Counts are of lines and
//! comments are not read. The files of the theme and of the design (where the recipe is), the gallery of the design, the other tables
//! like this one and the tests are not counted: they say what the hover is, not where it is drawn.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// (file, the most lines that make a hover colour by hand, the kind and the reason in plain words). Written when the hover became one
/// recipe (fix3_hover_tips); each commit after it only lowers a number.
const ALLOWED: &[(&str, usize, &str)] = &[
    (
        "src/chat_ui/ask_card.rs",
        7,
        "own ground: the card of a question steps its own ground (`lit`: a step of the text over the field's fill, which is no tone of the \
         ladder) for its rows, its quiet button and its chips, with the recipe's own steps; owed to a later slice, which gives the design a \
         wash over a fill that is given",
    ),
    ("src/chat_ui/cards.rs", 1, "tint: the confirm button of a revert is the colour of a warning at 22 per cent and its hover is 34"),
    (
        "src/chat_ui/render.rs",
        1,
        "tint: the button that jumps to the latest message is the accent, and its hover is the accent taken 14 per cent towards white",
    ),
    (
        "src/workspace/overview/timeline.rs",
        3,
        "tint: the chips of what waits for you (the count, the pill that asks, its button) are tinted with the colour of waiting and their \
         hover is that tint taken further",
    ),
    (
        "src/workspace/peek.rs",
        1,
        "tint: the send button of the diff view is the accent at 14 per cent when it can hand something on, and its hover is 26",
    ),
    ("src/workspace/rail_menus.rs", 1, "ring: a swatch of a colour in the menu of a mark has no fill to wash, and its hover is its ring"),
];

/// A file of the program that is read for hovers: not the theme or the design (they are the recipe), the gallery that shows it, the
/// other tables of this kind, nor anything that is a test (`tests.rs`, `window_tests.rs`, `testkit/`, `words_test.rs`).
fn counted(path: &str) -> bool {
    !(path == "src/theme.rs"
        || path.starts_with("src/theme/")
        || path == "src/design.rs"
        || path == "src/design/gallery.rs"
        || path == "src/hover_rules.rs"
        || path == "src/accent_rules.rs"
        || path == "src/dead_rules.rs"
        || path == "src/look_rules.rs"
        || path.contains("test"))
}

/// The part of a file that is the program: everything before its `mod tests` (the module of unit tests that sits at the foot of most
/// files; `#[cfg(test)]` on one function higher up does not end the program).
fn program_lines(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = text.lines().collect();
    // A module that is declared in another file (`mod tests;`) has no body here, and ends nothing.
    let end = lines
        .iter()
        .position(|line| line.starts_with("mod tests") && line.contains('{'))
        .map(|at| if at > 0 && lines[at - 1].starts_with("#[cfg(test)]") { at - 1 } else { at })
        .or_else(|| lines.windows(2).position(|pair| pair[0].starts_with("#[cfg(test)]") && pair[1].starts_with("mod ") && pair[1].contains('{')))
        .unwrap_or(lines.len());
    lines[..end].to_vec()
}

/// Where `word` is named in `code` as a call or a name of its own: not the tail of a longer name (`transparent_black()` is no `black()`).
fn names(code: &str, word: &str) -> bool {
    code.match_indices(word).any(|(at, _)| !code[..at].ends_with(|before: char| before.is_alphanumeric() || before == '_'))
}

/// Whether a line makes a colour: mixes two, writes one out, takes white or black, steps a ground (`lit`), or tints one with an alpha
/// (`.opacity(0.34)`). An opacity of nothing is the bare state of a wash that is not there yet, and the opacity of a style (`style.opacity(1.0)`:
/// a strip of buttons that comes into view when its row is pointed at) is no colour.
fn makes_a_colour(code: &str) -> bool {
    let tinted = code.match_indices(".opacity(").any(|(at, _)| {
        let before = &code[..at];
        let arg = code[at + ".opacity(".len()..].split(')').next().unwrap_or("").trim();
        let of_a_style = ["style", "s", "element", "this"].iter().any(|receiver| {
            before.ends_with(receiver) && !before[..before.len() - receiver.len()].ends_with(|c: char| c.is_alphanumeric() || c == '_')
        });
        !of_a_style && arg != "0.0" && arg != "0"
    });
    tinted || ["mix(", "hsla(", "rgba(", "rgb(", "white()", "black()", "lit("].iter().any(|word| names(code, word))
}

/// Whether the hover on a line sets the border of the thing: `hover(` and, after it on the same line, `border_color(`.
fn changes_a_border(code: &str) -> bool {
    code.match_indices("hover(").any(|(at, word)| code[at + word.len()..].contains("border_color("))
}

/// Whether a line of code makes a hover colour by hand, or changes the border of what is pointed at.
fn by_hand(line: &str) -> bool {
    let code = line.trim_start();
    if code.starts_with("//") || code.starts_with("use ") {
        return false;
    }
    let code = line.split("//").next().unwrap_or(line);
    let low = code.to_lowercase();
    if !low.contains("hover") && !low.contains("pointed") {
        return false;
    }
    makes_a_colour(code) || changes_a_border(code)
}

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// How many lines of each counted file make a hover colour by hand: file (as `src/...`) to count, the files with none left out.
fn counts() -> BTreeMap<String, usize> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    let mut found = BTreeMap::new();
    for file in files {
        let name = file.strip_prefix(root).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        if !counted(&name) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&file) else { continue };
        let lines = program_lines(&text).into_iter().filter(|line| by_hand(line)).count();
        if lines > 0 {
            found.insert(name, lines);
        }
    }
    found
}

#[test]
fn every_pressable_thing_takes_its_hover_from_one_function_and_a_place_that_picks_its_own_is_listed_with_a_reason() {
    let found = counts();
    let mut wrong = Vec::new();
    for (file, lines) in &found {
        match ALLOWED.iter().find(|(allowed, _, _)| allowed == file) {
            None => wrong.push(format!(
                "{file} makes a hover colour by hand on {lines} line(s) and is not in the table. Take it from the one recipe: `design::wash` for a thing that is bare at rest \
                 (`controls::hover_fill`), `design::hover(theme, tone)` for a thing with a fill of a tone, `design::hover_over(theme, fill)` for a fill that is given; the border of a \
                 thing does not change when it is pointed at. If it cannot be, add a row to ALLOWED in src/hover_rules.rs with the kind and the reason in a sentence."
            )),
            Some((_, most, reason)) if lines > most => wrong.push(format!(
                "{file} makes a hover colour by hand on {lines} lines, {most} are allowed ({reason}). Take the new one from the one recipe (`design::wash`, `design::hover`, \
                 `design::hover_over`), and leave the border alone; or raise the number in ALLOWED with the reason in plain words."
            )),
            Some((_, most, reason)) if lines < most => wrong.push(format!("{file} makes a hover colour by hand on {lines} line(s) and the table allows {most} ({reason}): lower the number to {lines}; the budget only goes down.")),
            Some(_) => {}
        }
    }
    for (file, most, reason) in ALLOWED {
        if !found.contains_key(*file) {
            wrong.push(format!("{file} is in the table for {most} line(s) ({reason}) and makes none by hand: take the row out; the budget only goes down."));
        }
    }
    assert!(wrong.is_empty(), "the hover is not one recipe, or the budget is higher than it needs to be:\n{}", wrong.join("\n"));
}

#[test]
fn every_row_of_the_table_has_a_kind_and_a_reason_in_words_and_each_file_is_there_once() {
    let mut seen = std::collections::BTreeSet::new();
    for (file, most, reason) in ALLOWED {
        assert!(*most > 0, "{file}: a row that allows no line is taken out of the table");
        assert!(["tint:", "own ground:", "ring:"].iter().any(|kind| reason.starts_with(kind)), "{file}: begin with the kind (tint, own ground, ring), then the reason");
        assert!(reason.split_whitespace().count() >= 8, "{file}: say the reason in plain words, not a label ({reason:?})");
        assert!(seen.insert(*file), "{file} is in the table twice");
        assert!(counted(file), "{file} is not counted, so a row for it means nothing");
    }
}

#[test]
fn the_grep_reads_a_hover_colour_made_by_hand_and_not_the_one_place_nor_a_style_that_is_no_colour() {
    // By hand: a colour that is mixed, tinted or written out where a hover is named, and a hover that sets the border.
    for line in [
        "        .hover(move |s| s.bg(theme.warn.opacity(0.34)))",
        "                .hover(mix(theme.waiting, gpui_kit::white(), 0.14))",
        "            let hover_bg = mix(raised, theme.waiting, 0.28);",
        "                hover: theme.waiting.opacity(0.26),",
        "                    .hover(move |style| style.bg(lit(theme, HOVER_STEP)))",
        "                .when(!chosen, |this| this.hover(|style| style.border_color(theme.text_faint)))",
        "        .hover(move |style| style.bg(theme.pill_hover).border_color(edge))",
        "        let pointed = hsla(0.1, 0.5, 0.5, 1.0);",
    ] {
        assert!(by_hand(line), "{line}");
    }
    // The one place, and what is no colour: not counted.
    for line in [
        "        .hover(|style| style.bg(theme.pill_hover))",
        "        .hover(move |style| style.bg(controls::hover_fill(&theme)))",
        "        .hover(design::hover(&theme, Tone::Raised))",
        "                    .hover_tone(&theme, Tone::Floating)",
        "        let hover = design::hover_over(&theme, fill);",
        "        .hover(move |style| style.bg(fills.hover))",
        "        let look = ButtonCustomVariant::new(cx).color(gpui_kit::transparent_black()).hover(theme.pill_hover).active(design::press(&theme));",
        "        let bare = theme.pill_hover.opacity(0.0);",
        "                    .group_hover(group.clone(), |style| style.opacity(1.0))",
        "        element.opacity(0.0).group_hover(group, |style| style.opacity(1.0))",
        "                .hover(|style| style.opacity(0.7))",
        "        .border_color(theme.card_border).cursor_pointer().hover(|style| style.bg(theme.pill_hover))",
        "        // the hover is mix(theme.text, ground, 0.06) here",
        "use crate::theme::{HOVER_STEP, PRESSED_STEP, mix};",
        "        .child(div().bg(mix(theme.chip, theme.text, 0.07)))",
    ] {
        assert!(!by_hand(line), "{line}");
    }
    // The program is what comes before the unit tests; a function that is only for tests above them is the program.
    let file = "fn draw() {\n    .hover(mix(a, b, 0.1));\n}\n#[cfg(test)]\nfn only_for_tests() {\n    .hover(mix(a, b, 0.1));\n}\nfn after() {\n    .hover(mix(a, b, 0.1));\n}\n#[cfg(test)]\nmod tests {\n    fn t() { .hover(mix(a, b, 0.1)); }\n}\n";
    assert_eq!(program_lines(file).iter().filter(|line| by_hand(line)).count(), 3);
    assert!(counted("src/chat_ui.rs") && counted("src/workspace/overview/timeline.rs"));
    for path in ["src/theme.rs", "src/theme/schemes.rs", "src/design.rs", "src/design/gallery.rs", "src/acp/tests.rs", "src/chat_ui/window_tests/menus_and_slash.rs", "src/words_test.rs", "src/hover_rules.rs"] {
        assert!(!counted(path), "{path}");
    }
}
