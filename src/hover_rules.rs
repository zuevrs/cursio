//! What is pointed at has one recipe. The window's hover is the text's own ink at 6 per cent of an alpha over whatever the thing stands
//! on (`design::wash`; over a tone, `design::hover`; over a fill that is no tone, `design::hover_over`), and what is pressed is the same at
//! 15 (`design::press`). It does not change the border of the thing and it does not pick a colour of its own, except in a form: the pocket of a field is the one thing whose
//! border moves under the pointer (the lit border of the form, `Surface::lit_on_hover` and `lit_border_on_hover` of the design, which are said in the design and not by hand
//! where the field is drawn). Where motion is wanted the fill of a
//! row, a choice or a popover's row comes up over the pointer's arrival and goes down over its leaving (`Surface::eased_hover_tone`, `controls::fade_hover`),
//! and it ends on the very colour that the recipe gives, so the recipe is what it was and only the time it takes is new; where motion is not wanted it IS
//! the plain `hover_tone`. This test reads the sources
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
//!
//! The second half of the file reads the TIME of the hover and not its colour (`AT_ONCE`): a fill that is written `.hover(|style| style.bg(..))` is laid in the frame that the pointer
//! comes, and jumps, while the window's other washes ease (`controls::fade_fill` and its siblings, `controls/hover_fade.rs`; where motion is not wanted they give the plain style back, so a
//! picture of a scripted run is what it was). A line of the program that still lays one at once is counted, file by file, and the file's row says why that place is not eased. A new
//! chip or row takes the recipe and brings no row; a row only goes down.

use crate::accent_rules::program_lines;
use std::collections::BTreeMap;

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
    (
        "src/chat_ui/model_menu/tabs_view.rs",
        1,
        "tint: a tab that is not the lit one shows its mark at 55 per cent and the pointer brings it to full, which no tone of the ladder says; the wash under it is the recipe's own",
    ),
    // MENDED to the new fact (the owner's A959, P5): the way to the latest message is a quiet round arrow whose hover is the ink's wash, so `render.rs` makes no hover colour by hand.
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

/// How many lines of each counted file make a hover colour by hand: file (as `src/...`) to count, the files with none left out.
fn counts() -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    for (name, text) in crate::testkit::sources::rust_files() {
        if !counted(name) {
            continue;
        }
        let lines = program_lines(text).into_iter().filter(|line| by_hand(line)).count();
        if lines > 0 {
            found.insert(name.clone(), lines);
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
    assert!(counted("src/chat_ui.rs") && counted("src/workspace/peek.rs"));
    for path in ["src/theme.rs", "src/theme/schemes.rs", "src/design.rs", "src/design/gallery.rs", "src/acp/tests.rs", "src/chat_ui/window_tests/menus_and_slash.rs", "src/words_test.rs", "src/hover_rules.rs"] {
        assert!(!counted(path), "{path}");
    }
}

/// (file, the most lines that lay a fill under the pointer at once, and why that place is not eased). Written when the last of about ninety such lines was moved onto
/// `controls::fade_fill` and its siblings; each commit after it only lowers a number, and a place that is new takes the recipe and has no row.
const AT_ONCE: &[(&str, usize, &str)] = &[
    (
        "src/chat_ui/foot_chips.rs",
        1,
        "the pills of the Thread's foot lay their fill at once, as Cursor's do (a pill has no transition on its background: its `transition-property` is `color` alone), and squeeze under a press",
    ),
    (
        "src/chat_ui/rows.rs",
        1,
        "the card of a message that can be edited is filled by the pointer, and the end of a cut message is a gradient that must be the colour of the card at every moment (`user_box::fade_lit`); no cover piece \
         for it exists yet",
    ),
    (
        "src/chat_ui/model_menu.rs",
        1,
        "a row of the model list is lit by the list's own pointer (`on_hover` moves the row that the keys are on), so its fill is the row's own and is there at once",
    ),
    (
        "src/chat_ui/model_menu/tabs_view.rs",
        1,
        "a row of the model list is lit by the list's own pointer (`on_hover` moves the row that the keys are on), so its fill is the row's own and is there at once",
    ),
    (
        "src/find_kit.rs",
        1,
        "the switch of the find bar that is on has a fill of its own; an eased one laid over it would come to a third colour, so only the switch that is off eases",
    ),
    (
        "src/chat_ui/math_draw.rs",
        1,
        "the pill of a formula that is lit has a fill of its own; an eased one laid over it would come to a third colour, so only the pill that is not lit eases",
    ),
    (
        "src/chat_ui/view_chips.rs",
        1,
        "a chip that the keys hold is lit more than a pointed chip is, so no step goes from its fill to the pointed one; it keeps the plain hover and the others ease",
    ),
];

/// A file whose lines are read for a fill laid at once: not the recipe (`controls`, `design`, the theme: they say what the hover is, and write the plain style inside the helpers), the
/// lint that holds the fixtures, nor a test.
fn read_for_a_fill_laid_at_once(path: &str) -> bool {
    !(path == "src/controls.rs"
        || path.starts_with("src/controls/")
        || path == "src/design.rs"
        || path.starts_with("src/design/")
        || path == "src/theme.rs"
        || path.starts_with("src/theme/")
        || path == "src/hover_rules.rs"
        || path.contains("test"))
}

/// What is between the bracket that `open` follows and the one that closes it.
fn inside_the_bracket(code: &str, open: usize) -> &str {
    let mut depth = 1usize;
    for (at, letter) in code[open..].char_indices() {
        match letter {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &code[open..open + at];
                }
            }
            _ => {}
        }
    }
    &code[open..]
}

/// Whether a line lays a fill under the pointer by hand, at once: a `.hover(` whose argument is a closure (`|style|`, `move |row|`) that goes on to `.bg(`. A line that calls one of the recipe's
/// helpers (`fade_`) writes the plain style inside it, which is the same text, and is not counted; neither is the hover of the words' colour or of an opacity, which is no fill.
fn lays_a_fill_at_once(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or(line);
    if code.contains("fade_") {
        return false;
    }
    code.match_indices(".hover(").any(|(at, word)| {
        let argument = inside_the_bracket(code, at + word.len()).trim_start();
        let argument = argument.strip_prefix("move").map_or(argument, str::trim_start);
        argument.starts_with('|') && argument.contains(".bg(")
    })
}

#[test]
fn a_fill_under_the_pointer_eases_in_and_a_place_that_lays_it_at_once_is_listed_with_a_reason() {
    let mut found = BTreeMap::new();
    for (name, text) in crate::testkit::sources::rust_files() {
        if !read_for_a_fill_laid_at_once(name) {
            continue;
        }
        let lines = program_lines(text).into_iter().filter(|line| lays_a_fill_at_once(line)).count();
        if lines > 0 {
            found.insert(name.clone(), lines);
        }
    }
    let mut wrong = Vec::new();
    for (file, lines) in &found {
        match AT_ONCE.iter().find(|(listed, _, _)| listed == file) {
            None => wrong.push(format!(
                "{file} lays a fill under the pointer at once on {lines} line(s) (`.hover(|style| style.bg(..))`) and is not in the table. Take it through the window's recipe: \
                 `controls::fade_fill(el, fill)` for a thing that is bare at rest or has a solid fill, `fade_fill_with_press` where it also has an `active` fill, `fade_fill_inked` where the words change colour, \
                 `fade_fill_over(el, own, lit)` where its own fill is see-through, `fade_hover_with` for anything else; say it after `shaped` and before the children are added. If it cannot ease, add a \
                 row to AT_ONCE in src/hover_rules.rs with the reason in a sentence."
            )),
            Some((_, most, reason)) if lines > most => wrong.push(format!(
                "{file} lays a fill at once on {lines} lines, {most} are allowed ({reason}). Take the new one through `controls::fade_fill` and its siblings, or raise the number in AT_ONCE with the reason in plain words."
            )),
            Some((_, most, reason)) if lines < most => wrong.push(format!("{file} lays a fill at once on {lines} line(s) and the table allows {most} ({reason}): lower the number to {lines}; the budget only goes down.")),
            Some(_) => {}
        }
    }
    for (file, most, reason) in AT_ONCE {
        if !found.contains_key(*file) {
            wrong.push(format!("{file} is in AT_ONCE for {most} line(s) ({reason}) and lays none at once: take the row out; the budget only goes down."));
        }
    }
    assert!(wrong.is_empty(), "a fill under the pointer jumps where the window's others ease:\n{}", wrong.join("\n"));
}

#[test]
fn every_row_of_the_table_of_fills_laid_at_once_has_a_reason_in_words_and_each_file_is_there_once() {
    let mut seen = std::collections::BTreeSet::new();
    for (file, most, reason) in AT_ONCE {
        assert!(*most > 0, "{file}: a row that allows no line is taken out of the table");
        assert!(reason.split_whitespace().count() >= 12, "{file}: say the reason in plain words, not a label ({reason:?})");
        assert!(seen.insert(*file), "{file} is in the table twice");
        assert!(read_for_a_fill_laid_at_once(file), "{file} is not read, so a row for it means nothing");
    }
}

#[test]
fn the_scan_for_a_fill_laid_at_once_reads_the_hover_of_a_closure_and_not_the_recipe_nor_a_colour_of_words() {
    for line in [
        "        .hover(|style| style.bg(theme.pill_hover))",
        "                .hover(move |style| style.bg(design::hover(&theme, Tone::Ground)))",
        "                    .when(!picked, |row| row.hover(|style| style.bg(hovered)))",
        "                .hover(move |this| this.bg(wash).opacity(1.0))",
        "        .hover(move |style| style.bg(wash).text_color(pointed))",
        "            .hover(move |row| row.bg(design::hover(&theme, Tone::Floating)))",
        "        button.text_color(ink).hover(|style| style.text_color(lit)).hover(|style| style.bg(fill))",
    ] {
        assert!(lays_a_fill_at_once(line), "{line}");
    }
    for line in [
        "        .map(|chip| crate::controls::fade_fill(chip, quiet.hover))",
        "    crate::controls::fade_hover_with_press(button, lit, move |button| button.hover(move |style| style.bg(lit)))",
        "        .hover(|style| style.text_color(ink)).active(|style| style.bg(press))",
        "        .hover(|style| style.opacity(0.7))",
        "        .hover(fills.hover).bg(fills.fill)",
        "        .group_hover(group, |style| style.bg(fill))",
        "        .on_hover(cx.listener(|this, hovered: &bool, _, cx| this.bg(hovered)))",
        "        .hover_tone(&theme, Tone::Raised)",
        "        // .hover(|style| style.bg(fill))",
    ] {
        assert!(!lays_a_fill_at_once(line), "{line}");
    }
    assert!(read_for_a_fill_laid_at_once("src/chat_ui/rows.rs") && read_for_a_fill_laid_at_once("src/workspace/peek/rows.rs"));
    for path in ["src/controls.rs", "src/controls/hover_fade.rs", "src/design.rs", "src/design/gallery.rs", "src/theme.rs", "src/hover_rules.rs", "src/acp/tests.rs", "src/chat_ui/window_tests/menus_and_slash.rs"] {
        assert!(!read_for_a_fill_laid_at_once(path), "{path}");
    }
}
