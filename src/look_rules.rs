//! The look has ladders, and this test reads the sources for what stands off them, as `accent_rules` does for the accent.
//!
//! Icons come in THREE sizes (`controls::ICON_SMALL` 12 beside words, `controls::ICON` 16 for a row, a field and a button,
//! `controls::ICON_LARGE` 20 alone over its words and in the rail), and every picture is the one family in the one stroke of 1.75 on a
//! grid of 24 (`assets.rs`, `ICON_STROKE`), so its line weighs 0.88, 1.17 or 1.46 points and nothing else. A size is written as one of those three
//! names (or the number it stands for), or as `controls::in_tile(..)`, which takes a tile to one of them; any other number, or a
//! size that is worked out (`ICON + 2.0`), fails here. A picture that really needs a size of its own goes in `ICON_EXCEPTIONS` with the
//! reason, and a row there that nothing uses any more fails too: the table only gets shorter.
//!
//! Like `accent_rules` it is a grep. It reads the calls of `glyph(path, SIZE, colour)`, of `widgets::spinner(SIZE, ..)` and the
//! `.size(px(SIZE))` that follows a `svg().path(..)`; a size that a function is handed (`fn tile(size: f32)`) is read where it is
//! given, not where it is passed on. Comments and the unit tests of a file (wherever they stand in it) are not read.
//!
//! The same reading holds the other two ladders. A list's row is the height `scale::ROWS` tells (32 points for a line, 36 for two,
//! 4 less in Compact), and no list works one out for itself. A corner is `design::R_SMALL` (6), `R_CONTROL` (10), `R_PANEL` (14) or a
//! pill (`rounded_full()`), the writing field's own `design::R_FIELD` (20) and a popup's `design::R_POPUP` (16) where the call names it so: every `.rounded(px(..))` is worked out
//! from the names and numbers it is written with (a `const` is read where it is defined, a `let` before the call in its own function) and fails
//! when it is worth another number.
//!
//! The fourth is the edge of a card. A card of the calm way (`design::card`) has the frame's 7 per cent ring and what its tone casts, so a
//! file of a card that is in `CARD_FILES` may not draw a `border_1` or a shadow of its own: a new one fails, and a row that says more than
//! its file has fails too. `CARDS_OWED` names the cards that the next slices turn.
//!
//! The fifth is the colour of a state said in words. `waiting` and `done` are the colours of a dot (seen at 3 to 1); words are read at 4.5 to 1
//! and say the same with `warn` and `ok`. A file may give `text_color` (and the few calls that set words' ink) the colour of a dot only as many
//! times as `DOT_INK_AS_TEXT` says and with the reason, and a row that says more than its file has fails too.
//!
//! The sixth is what a pill may hold (`capsule_tests.rs`). A pill says a state or a count; a choice, a label that is a control and a badge that names
//! a kind are rectangles of the ladder. Every place that still draws a capsule is in a table with its kind and its reason, and a new one fails there.
//!
//! The seventh is what may move (`motion_tests.rs`, A829). The window tells an agent's work by ONE thing that moves, so every spinner, loader, shimmer and breathing
//! dot of the program is in a table with its file, its count and the place of the window it stands for, and a new one fails there until it has a row and a reason.
//!
//! The eighth is the three greys of the words (`ink_ladder_tests.rs`, b2898, the owner's A1023). In every look that ships, Classic and the Glass, the quiet words and the faintest stand apart from the text and from each other
//! by the aim of `theme::ink_ladder_tests`; a look that does not has a row with how near it stands and why, and the table only gets shorter.

#[path = "look_rules/capsule_tests.rs"]
mod capsule_tests;
#[path = "look_rules/baseline_tests.rs"]
mod baseline_tests;
#[path = "look_rules/motion_tests.rs"]
mod motion_tests;
#[path = "look_rules/frame_tests.rs"]
mod frame_tests;
// It reads `design`, which is the window's.
#[cfg(feature = "gui")]
#[path = "look_rules/one_rounding_tests.rs"]
mod one_rounding_tests;
// The three greys of the words in every look that ships (b2898): it reads the colours of the looks, which are the window's.
#[cfg(feature = "gui")]
#[path = "look_rules/ink_ladder_tests.rs"]
mod ink_ladder_tests;

const ICON_ALLOW_CAP: usize = 5;
const STOP_ALLOW_CAP: usize = 5;
const CORNER_ALLOW_CAP: usize = 0;
const LOOK_ALLOW_MARKER: &str = "// look-allow:";

/// The three sizes of a picture as they may be written: the names, and the numbers they stand for.
const SIZES: &[&str] = &["ICON_SMALL", "ICON", "ICON_LARGE", "12.0", "16.0", "20.0"];

/// Every row of the table of `scale` that a list in the window asks for. Every list's row height is told once, in `scale::ROWS`; a list that
/// writes a number of its own is a sixth height in the window.
const ROW_ASKS: &[&str] = &[
    "Row::Session",
    "Row::Change",
    "Row::File",
    "Row::Tab",
    "Row::Two",
    "Row::Agent",
    "Row::Palette",
];

/// A file of the program that is read: not this one, not the tests (`tests.rs`, `window_tests.rs`, `testkit/`, `words_test.rs`).
fn counted(path: &str) -> bool {
    !(path == "src/look_rules.rs" || path == "src/accent_rules.rs" || path == "src/dead_rules.rs" || path.contains("test"))
}

/// The part of a file that is the program: what is left when each item that begins with `#[cfg(test)]` at the left edge is taken out,
/// a module of tests (it ends at the first `}` that stands alone at the left edge) or a function that is for tests only. Some files
/// have their tests in the middle and program after them, so this does not stop at the first `mod tests`.
fn program(text: &str) -> String {
    program_with(text, false)
}

/// `program`, and with `numbered` the lines that are taken out are left empty, so that a line of what is left has the number it has in the file.
fn program_with(text: &str, numbered: bool) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let opens = |line: &str| line.matches('{').count() > line.matches('}').count();
    let (mut kept, mut at) = (Vec::new(), 0);
    while at < lines.len() {
        if !lines[at].starts_with("#[cfg(test)]") {
            kept.push(lines[at]);
            at += 1;
            continue;
        }
        // The attribute, the others that follow it, and the line the item begins on.
        let from = at;
        at += 1;
        while at < lines.len() && lines[at].starts_with("#[") {
            at += 1;
        }
        let begins = lines.get(at).copied().unwrap_or("");
        at += 1;
        if opens(begins) {
            while at < lines.len() && lines[at] != "}" {
                at += 1;
            }
            at += 1;
        }
        if numbered {
            kept.extend(std::iter::repeat_n("", at.min(lines.len()) - from));
        }
    }
    kept.join("\n")
}

/// The program text of each counted file, with the file's name as `src/...`.
pub(crate) fn programs() -> Vec<(String, String)> {
    programs_with(false)
}

/// `programs`, and with `numbered` each line of a file's program is at the line number it has in the file (`program_with`).
fn programs_with(numbered: bool) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (name, text) in crate::testkit::sources::by_path() {
        if counted(name) {
            found.push((name.to_string(), program_with(text, numbered)));
        }
    }
    found
}

/// The text of argument `n` (from 0) of the call whose `(` stands at `open`: brackets and strings are skipped, so a size that is an `if`
/// or a call is one argument.
fn argument(text: &str, open: usize, n: usize) -> Option<String> {
    let bytes = text.as_bytes();
    let (mut depth, mut index, mut start, mut at, mut in_string) = (0usize, 0usize, open + 1, open, false);
    while at < bytes.len() {
        let byte = bytes[at];
        if in_string {
            if byte == b'\\' {
                at += 1;
            } else if byte == b'"' {
                in_string = false;
            }
        } else {
            match byte {
                b'"' => in_string = true,
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        return (index == n).then(|| text[start..at].trim().to_string());
                    }
                }
                b',' if depth == 1 => {
                    if index == n {
                        return Some(text[start..at].trim().to_string());
                    }
                    index += 1;
                    start = at + 1;
                }
                _ => {}
            }
        }
        at += 1;
    }
    None
}

/// Whether the call at `at` is written in code: not a method (`.glyph(`), not the end of a longer name, not a definition (`fn glyph(`),
/// and not on a line of comment.
fn is_a_call(text: &str, at: usize) -> bool {
    let before = &text[..at];
    if before.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') || (before.trim_end().ends_with("fn") && before.ends_with(' ')) {
        return false;
    }
    let line = before.rsplit('\n').next().unwrap_or("");
    !line.trim_start().starts_with("//")
}

/// The line number of a place in a text, from 1.
fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// The size as it is written, without `crate::`, `controls::` or spaces: `crate::controls::ICON_SMALL` is `ICON_SMALL`.
fn plain(size: &str) -> String {
    size.replace("crate::", "").replace("controls::", "").split_whitespace().collect()
}

/// Every place a picture's size is written: (line, the call, the size as it is written).
fn sizes_of_pictures(text: &str) -> Vec<(usize, &'static str, String)> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices("glyph(") {
        if is_a_call(text, at) && let Some(size) = argument(text, at + "glyph".len(), 1) {
            found.push((line_of(text, at), "glyph", size));
        }
    }
    for (at, _) in text.match_indices("spinner(") {
        if is_a_call(text, at) && let Some(size) = argument(text, at + "spinner".len(), 0) {
            found.push((line_of(text, at), "spinner", size));
        }
    }
    for (at, _) in text.match_indices("svg()") {
        if !is_a_call(text, at) {
            continue;
        }
        // The chain `svg().path(..).size(px(..))`: the size is the first `.size(px(` before the chain ends (a `;` or the next `svg()`).
        let chain_end = text[at + 5..].find(';').map_or(text.len(), |end| at + 5 + end);
        let chain = &text[at..chain_end.min(at + 400)];
        if let Some(size_at) = chain[5..].find(".size(px(") {
            let open = at + 5 + size_at + ".size(px".len();
            if !chain[5..5 + size_at].contains("svg()") {
                // The one function that draws a picture for the others (`glyph`, `spinner`, `ring`) is handed its size: a bare name is
                // read at the calls of that function.
                let handed = |size: &str| size.chars().all(|c| c.is_ascii_lowercase() || c == '_');
                if let Some(size) = argument(text, open, 0).filter(|size| !handed(size)) {
                    found.push((line_of(text, at), "svg", size));
                }
            }
        }
    }
    found
}

fn look_allow_reason(line: &str) -> Option<&str> {
    let (_, after) = line.split_once(LOOK_ALLOW_MARKER)?;
    Some(after.trim())
}

/// If `line_num` (1-indexed) has a valid `// look-allow: <reason>` on the line itself or on the line immediately above, returns the
/// 1-indexed line number of the marker.
fn pardoned_by_look_allow(lines: &[&str], line_num: usize) -> Option<usize> {
    let idx = line_num.checked_sub(1)?;
    if lines.get(idx).and_then(|line| look_allow_reason(line)).is_some_and(|why| why.split_whitespace().count() >= 5) {
        return Some(line_num);
    }
    if idx > 0
        && lines
            .get(idx - 1)
            .and_then(|line| look_allow_reason(line))
            .is_some_and(|why| why.split_whitespace().count() >= 5)
    {
        return Some(line_num - 1);
    }
    None
}

#[test]
fn a_picture_is_one_of_three_sizes_and_the_table_of_exceptions_only_gets_shorter() {
    let mut off = Vec::new();
    let mut allowed = 0usize;
    let mut seen = 0usize;
    for (file, text) in programs() {
        let lines: Vec<&str> = text.lines().collect();
        for (line, call, size) in sizes_of_pictures(&text) {
            seen += 1;
            let size = plain(&size);
            if SIZES.contains(&size.as_str()) || size.starts_with("in_tile(") {
                continue;
            }
            if pardoned_by_look_allow(&lines, line).is_some() {
                allowed += 1;
            } else {
                off.push(format!("{file}:{line}: {call} of size `{size}`"));
            }
        }
    }
    assert!(seen > 190, "the grep reads about 200 pictures and found {seen}: it has stopped finding them");
    assert!(
        off.is_empty(),
        "a picture is 12 (ICON_SMALL, beside words), 16 (ICON, a row, a field, a button) or 20 (ICON_LARGE, alone over its words, the rail); write one of those names, or `controls::in_tile(tile)` for a \
         picture in a tile, or add `// look-allow: <reason>` on or above the line:\n{}",
        off.join("\n")
    );
    assert!(
        allowed <= ICON_ALLOW_CAP,
        "found {allowed} `// look-allow:` picture-size exceptions, which exceeds ICON_ALLOW_CAP ({ICON_ALLOW_CAP})"
    );
}

/// Which 1-indexed lines of a program name this picture (`assets::STOP` and not `assets::STOP_X`, `assets::SQUARE` and not `assets::SQUARE_PEN`).
fn line_numbers_naming(text: &str, picture: &str) -> Vec<usize> {
    let names = |line: &str| {
        line.match_indices(picture).any(|(at, _)| !line[at + picture.len()..].starts_with(|next: char| next.is_alphanumeric() || next == '_'))
            && !line.trim_start().starts_with("//")
    };
    text.lines()
        .enumerate()
        .filter_map(|(idx, line)| names(line).then_some(idx + 1))
        .collect()
}

/// How many lines of a program name this picture (`assets::STOP` and not `assets::STOP_X`, `assets::SQUARE` and not `assets::SQUARE_PEN`).
fn lines_naming(text: &str, picture: &str) -> usize {
    line_numbers_naming(text, picture).len()
}

#[test]
fn the_stop_is_drawn_by_the_one_square_and_no_place_draws_an_outline_or_a_square_of_its_own() {
    let mut wrong = Vec::new();
    let mut allowed = 0usize;
    for (file, text) in programs() {
        let lines: Vec<&str> = text.lines().collect();
        for picture in ["assets::STOP", "assets::SQUARE"] {
            for line in line_numbers_naming(&text, picture) {
                if pardoned_by_look_allow(&lines, line).is_some() {
                    allowed += 1;
                } else {
                    wrong.push(format!("{file}:{line}: names `{picture}` without `// look-allow: <reason>`"));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "something is stopped by the one square of 10 points in a button of 24 (`controls::stop_mark`); do not draw another. If this is a plugin's picture, put \
         `// look-allow: <reason>` on or above the line:\n{}",
        wrong.join("\n")
    );
    assert!(
        allowed <= STOP_ALLOW_CAP,
        "found {allowed} `// look-allow:` stop-picture exceptions, which exceeds STOP_ALLOW_CAP ({STOP_ALLOW_CAP})"
    );
}

#[test]
fn every_list_asks_the_table_of_scale_for_its_row_and_none_works_one_out_for_itself() {
    let all = programs();
    for row in ROW_ASKS {
        assert!(
            all.iter().any(|(_, text)| text.contains(row)),
            "no file asks `scale` for {row}: a list's row height is told once, in scale::ROWS"
        );
    }
    for (file, text) in &all {
        assert!(!text.contains("by_density("), "{file} works out a height of the density for itself: put it in scale::ROWS");
    }
}

#[test]
fn the_grep_for_the_stop_reads_the_name_and_not_a_longer_one_or_a_comment() {
    let text = "let a = assets::STOP;\n// assets::STOP\nlet b = assets::STOP_SIGN;\nlet c = (assets::SQUARE, 1);\nlet d = assets::SQUARE_PEN;\n/// `assets::SQUARE`\n";
    assert_eq!((lines_naming(text, "assets::STOP"), lines_naming(text, "assets::SQUARE")), (1, 1));
}

#[test]
fn every_exception_of_the_icon_table_has_a_reason_in_words_and_is_there_once() {
    let all = programs();
    let reading = Reading::of(&all);
    let mut bad = Vec::new();
    for (file, text) in &all {
        let lines: Vec<&str> = text.lines().collect();
        let mut used_markers = std::collections::BTreeSet::new();
        for (line, _, size) in sizes_of_pictures(text) {
            let size = plain(&size);
            if !SIZES.contains(&size.as_str())
                && !size.starts_with("in_tile(")
                && let Some(m) = pardoned_by_look_allow(&lines, line)
            {
                used_markers.insert(m);
            }
        }
        for picture in ["assets::STOP", "assets::SQUARE"] {
            for line in line_numbers_naming(text, picture) {
                if let Some(m) = pardoned_by_look_allow(&lines, line) {
                    used_markers.insert(m);
                }
            }
        }
        for (at, radius) in corners_of(text) {
            if let Some(values) = worth(&radius, file, at, &reading, 0)
                && !on_the_ladder(&values, &radius)
                && let Some(m) = pardoned_by_look_allow(&lines, line_of(text, at))
            {
                used_markers.insert(m);
            }
        }
        for (idx, line) in lines.iter().enumerate() {
            if let Some(why) = look_allow_reason(line) {
                let line_num = idx + 1;
                if why.split_whitespace().count() < 5 {
                    bad.push(format!("{file}:{line_num}: `// look-allow:` needs a reason of at least 5 words ({why:?})"));
                } else if !used_markers.contains(&line_num) {
                    bad.push(format!("{file}:{line_num}: stale `// look-allow:` marker pardons no off-ladder icon size, stop mark, or corner"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "invalid or stale `// look-allow:` markers:\n{}", bad.join("\n"));
    let sample = [
        "// look-allow: passed through from the caller's chosen icon size",
        "let p = glyph(icon, self.size, c);",
        "// look-allow: short reason",
        "let q = glyph(icon, other_size, c);",
    ];
    assert_eq!(pardoned_by_look_allow(&sample, 2), Some(1));
    assert_eq!(pardoned_by_look_allow(&sample, 4), None);
}

#[test]
fn the_grep_reads_a_size_as_the_second_argument_of_a_picture_and_not_in_a_comment_or_a_definition() {
    let text = "
fn glyph(path: &'static str, size: f32, color: Hsla) -> Svg { svg().path(path).size(px(size)).flex_none() }
// glyph(assets::A, 9.0, c)
/// `glyph(assets::A, 9.0, c)`
fn row() {
    let a = glyph(assets::A, 14.0, c);
    let b = crate::workspace::glyph(if remote { assets::B } else { assets::C }, controls::ICON + 2.0, theme.text);
    let c = pane.glyph(assets::D, 7.0, c);
    let d = widgets::spinner(10.0, ink, \"id\");
    let e = svg().path(assets::E).size(px(13.0)).flex_none();
    let f = svg().path(assets::F).flex_none().text_color(c); let g = other().size(px(5.0));
    let h = glyph(
        assets::G,
        crate::controls::ICON_SMALL,
        theme.text_dim,
    );
}
";
    let read: Vec<(&str, String)> = sizes_of_pictures(text).into_iter().map(|(_, call, size)| (call, plain(&size))).collect();
    assert_eq!(
        read,
        vec![
            ("glyph", "14.0".to_string()),
            ("glyph", "ICON+2.0".to_string()),
            ("glyph", "ICON_SMALL".to_string()),
            ("spinner", "10.0".to_string()),
            ("svg", "13.0".to_string()),
        ],
        "a definition, a comment and a method are not pictures; a size is read through an `if` and over lines"
    );
    assert_eq!(argument("glyph(a, (b, c), d)", 5, 1).as_deref(), Some("(b, c)"));
    assert_eq!(argument("glyph(a, \"x, y\", d)", 5, 1).as_deref(), Some("\"x, y\""));
    assert_eq!(argument("glyph(a)", 5, 1), None);
}

#[test]
fn the_unit_tests_of_a_file_are_not_its_program_wherever_they_stand() {
    let file = "fn draw() { glyph(a, 14.0, c); }\n#[cfg(test)]\nfn only_for_tests() { glyph(a, 9.0, c); }\nfn after() { glyph(a, 13.0, c); }\n\
                #[cfg(test)]\nmod tests {\n    fn t() { glyph(a, 7.0, c); }\n}\nfn later() {\n    glyph(a, 11.0, c);\n}\n\
                #[cfg(test)]\n#[allow(dead_code)]\nfn long_for_tests() {\n    glyph(a, 5.0, c);\n}\nfn last() { glyph(a, 15.0, c); }\n";
    let sizes: Vec<String> = sizes_of_pictures(&program(file)).into_iter().map(|(_, _, size)| size).collect();
    assert_eq!(sizes, ["14.0", "13.0", "11.0", "15.0"], "a module of tests is taken out where it stands, and what comes after it is read");
    assert!(counted("src/chat_ui.rs") && counted("src/workspace/card/ship_view.rs"));
    for path in ["src/look_rules.rs", "src/acp/tests.rs", "src/testkit/git.rs", "src/words_test.rs", "src/chat_ui/window_tests.rs"] {
        assert!(!counted(path), "{path}");
    }
}

/// The corners a shape may have, in points: `design::R_SMALL`, `R_CONTROL` and `R_PANEL`, and none (a square corner on purpose: a body
/// that sits in a card which cuts it). The fourth is a pill (`rounded_full()`, or a radius of `PILL` and more, which is what
/// `design::R_FULL` is).
const CORNERS: &[f32] = &[0.0, 6.0, 10.0, 14.0];
const PILL: f32 = 99.0;
/// The one corner outside the ladder, the writing field's own (`design::R_FIELD`: a capsule at the field's one row of 40, where a panel's 14 read 0.19 of the height). It is known as that
/// number only where the call names it by its own name, so a bare 20 anywhere else is still off the ladder, and the table of exceptions did not grow. `chat_ui::tests::field_corner`
/// pins it to the design's number.
pub(crate) const FIELD_CORNER: f32 = 20.0;
/// The other corner outside the ladder, the Thread's own for the box of what the user said (`chat_ui::USER_RADIUS`, his A1044a-b: Cursor rounds the surface of its conversation at
/// 12, its `--cursor-radius-xl`, and the Thread follows it where it is the conversation; every card keeps the 10 of `design::R_CONTROL`). It is known as that number only where the
/// call names it by its own name, as the field's is, so a bare 12 anywhere else is still off the ladder and the table of exceptions did not grow.
/// `chat_ui::tests::zone_s12_numbers` pins it to the Thread's number.
pub(crate) const USER_CORNER: f32 = 12.0;
/// The corner of a popup (`design::R_POPUP`, his A1065a-b: Rex Beta's popovers round at 16). It is known as that number only where the call names it by its own name, as the field's is,
/// or hands it on as the corner of a step (`step.radius` in `Surface::elevated`, where `Elevation::popup` brings it), so a bare 16 anywhere else is still off the ladder and the table of
/// exceptions did not grow.
pub(crate) const POPUP_CORNER: f32 = 16.0;
/// The third corner outside the ladder, a Sessions row's (`workspace::card::calm::ROW_RADIUS`, b3719: Cursor's list rounds its rows at 8). It is known as that number only where the call names it by
/// its own name, as the two above are, so a bare 8 anywhere else is still off the ladder. Added because the new corner of the row broke the old pin of the look, which had none between 6 and 10.
const ROW_CORNER: f32 = 8.0;

/// Whether every value of a corner is a corner there may be: a rung of the ladder, a pill, or the field's own where the call says `R_FIELD`, or the box of a message where it says
/// `USER_RADIUS`, or a Sessions row's where it says `ROW_RADIUS`.
fn on_the_ladder(values: &[f32], radius: &str) -> bool {
    values.iter().all(|value| {
        CORNERS.contains(value)
            || *value >= PILL
            || (*value == FIELD_CORNER && radius.contains("R_FIELD"))
            || (*value == USER_CORNER && radius.contains("USER_RADIUS"))
            || (*value == POPUP_CORNER && (radius.contains("R_POPUP") || radius.contains("step.radius")))
            || (*value == ROW_CORNER && radius.contains("ROW_RADIUS"))
    })
}

/// Every corner a program asks for: (where the call is, the radius as it is written). `.rounded(..)` and the one-sided
/// `.rounded_t|b|l|r(..)`; `.rounded_full()` is a pill and has no number to read.
fn corners_of(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices(".rounded") {
        let mut next = text[at + ".rounded".len()..].chars();
        let open = match (next.next(), next.next(), next.next()) {
            (Some('('), ..) => at + ".rounded".len(),
            (Some('_'), Some('t' | 'b' | 'l' | 'r'), Some('(')) => at + ".rounded_t".len(),
            _ => continue,
        };
        if text[..at].rsplit('\n').next().unwrap_or("").trim_start().starts_with("//") {
            continue;
        }
        if let Some(radius) = argument(text, open, 0) {
            found.push((at, radius));
        }
    }
    found
}

/// The place of the bracket that closes the one at `open`.
fn closing(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (at, byte) in text.bytes().enumerate().skip(open) {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether one pair of brackets, the one at `open`, is round the whole of the text: `(a)` is, `(a) + (b)` is not.
fn wraps(text: &str, open: usize) -> bool {
    closing(text, open) == Some(text.len() - 1)
}

/// The place of the last `+ - * /` of `ops` that stands outside every bracket and has something before it to work on (so a minus sign
/// is not one).
fn operator(text: &str, ops: &[u8]) -> Option<usize> {
    let (mut depth, mut found) = (0i32, None);
    for (at, &byte) in text.as_bytes().iter().enumerate() {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            _ if depth == 0 && ops.contains(&byte) => {
                let before = text[..at].trim_end();
                if !before.is_empty() && !before.ends_with(['+', '-', '*', '/', '(']) {
                    found = Some(at);
                }
            }
            _ => {}
        }
    }
    found
}

/// The place of the `;` that ends the statement which begins at `from`, outside every bracket.
fn statement_end(text: &str, from: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (at, byte) in text.bytes().enumerate().skip(from) {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b';' if depth == 0 => return Some(at),
            _ => {}
        }
    }
    None
}

/// Where the function that the end of `before` stands in begins: the last line that starts one, at the left edge or inside an `impl`.
fn function_start(before: &str) -> usize {
    let mut start = 0;
    let mut offset = 0;
    for line in before.split_inclusive('\n') {
        let bare = line.trim_start();
        let indent = line.len() - bare.len();
        let bare = bare.strip_prefix("pub").map_or(bare, |rest| rest.trim_start_matches(|c: char| c != ' ').trim_start());
        if indent <= 4 && (bare.starts_with("fn ") || bare.starts_with("const fn ") || bare.starts_with("async fn ")) {
            start = offset;
        }
        offset += line.len();
    }
    start
}

/// The program that a radius is read in, with every `const NAME: ... = value;` of it found ONCE. `worth` asks for a const by name many times for each
/// file, and it used to read every line of every file again at each ask: that was the whole cost of the corner lints (about 290 s each at the gate).
struct Reading<'a> {
    files: &'a [(String, String)],
    /// Each const name with where it is defined, in the order of the files and of the lines: the path and the text after the colon.
    consts: std::collections::HashMap<&'a str, Vec<(&'a str, &'a str)>>,
}

impl<'a> Reading<'a> {
    fn of(files: &'a [(String, String)]) -> Reading<'a> {
        let mut consts: std::collections::HashMap<&str, Vec<(&str, &str)>> = std::collections::HashMap::new();
        for (path, text) in files {
            for line in text.lines() {
                let bare = line.trim_start();
                let bare = if bare.starts_with("pub") { bare.split_once(' ').map_or(bare, |(_, rest)| rest) } else { bare };
                let Some(named) = bare.strip_prefix("const ") else { continue };
                let length = named.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(named.len());
                let Some(rest) = named[length..].strip_prefix(':') else { continue };
                consts.entry(&named[..length]).or_default().push((path.as_str(), rest));
            }
        }
        Reading { files, consts }
    }
}

/// What the `let` of a name says, from the function the call stands in: the value of the nearest `let name = ..;` before the call.
fn let_value(name: &str, file: &str, at: usize, all: &Reading, depth: usize) -> Option<Vec<f32>> {
    let text = &all.files.iter().find(|(path, _)| path == file)?.1;
    let before = &text[..at.min(text.len())];
    let start = function_start(before);
    let body = &before[start..];
    for pattern in [format!("let {name}"), format!("let mut {name}")] {
        let mut from = body.len();
        while let Some(place) = body[..from].rfind(&pattern) {
            let after = &body[place + pattern.len()..];
            if after.starts_with([' ', ':', '=']) {
                let equals = after.find('=')?;
                let value = &after[equals + 1..];
                let end = statement_end(value, 0)?;
                return worth(&value[..end], file, start + place, all, depth + 1);
            }
            from = place;
        }
    }
    None
}

/// What a radius is worth in points, as the numbers and names it is written with give it: a number, a `const` (read where it is
/// defined), a `let` before the call, sums, differences, products and halves of those; an `if` is worth both of its branches. `None`
/// for a name that is handed in (a parameter, a closure's own): that one is read where it is given.
fn worth(expr: &str, file: &str, at: usize, all: &Reading, depth: usize) -> Option<Vec<f32>> {
    if depth > 8 {
        return None;
    }
    let cleaned = expr.replace(" as f32", "").replace(" as f64", "").replace(" as usize", "");
    // A path that starts at the crate's root names the same thing as the one that starts at its module: `crate::design::inner_radius(..)` is read as `design::inner_radius(..)`.
    let e = cleaned.trim();
    let e = e.strip_prefix("crate::").unwrap_or(e);
    for open in ["gpui_kit::px(", "px(", "("] {
        if e.starts_with(open) && wraps(e, open.len() - 1) {
            return worth(&e[open.len()..e.len() - 1], file, at, all, depth + 1);
        }
    }
    // `tile_corner(size)` (`widgets.rs`) is the one rule for the corner of an agent's mark: a small rung or a control's, by its size.
    // These are the two numbers of that function; they are written here and not read from `design` because this file is also built
    // without the window.
    if e.ends_with(')') && e.strip_prefix("widgets::").unwrap_or(e).starts_with("tile_corner(") {
        return Some(vec![6.0, 10.0]);
    }
    // The corner of a `Place` (`widgets.rs`, `build147`: the box of a card of a tab's mark) is given where the place is made, `tile_corner` of the card's height by
    // `mark::stack` and by `Place::square` of every caller: the same two rungs.
    if e == "place.radius" {
        return Some(vec![6.0, 10.0]);
    }
    // The corner of a plate is half its height, which is what a pill is (`design::capsule_corner`), and the corner of what stands in a padded frame is a rung of the ladder
    // (`design::inner_radius`): each is read as what it comes to, as the two above are, and `look_rules/one_rounding_tests.rs` holds the numbers.
    if e.starts_with("capsule_corner(") || e.starts_with("design::capsule_corner(") {
        return Some(vec![999.0]);
    }
    if e.starts_with("inner_radius(") || e.starts_with("design::inner_radius(") {
        return Some(vec![6.0, 10.0, 14.0]);
    }
    // The corner of a step of what floats (`design::Elevation`, drawn by `Surface::elevated`) is handed in from the step: `POP`'s is a control's, `CARD`'s and `SHEET`'s are a
    // panel's, `small` takes the small rung and `popup` the popup's 16. `design/elevation_tests.rs` holds every step to one of those, so the grep reads it as the four and leaves no
    // corner handed.
    if e == "step.radius" {
        return Some(vec![6.0, 10.0, 14.0, 16.0]);
    }
    if let Some(rest) = e.strip_prefix("if ") {
        let open = rest.find('{')?;
        let close = closing(rest, open)?;
        let tail = rest[close + 1..].trim_start().strip_prefix("else")?.trim_start();
        let other = if tail.starts_with('{') && wraps(tail, 0) { &tail[1..tail.len() - 1] } else { tail };
        let mut both = worth(&rest[open + 1..close], file, at, all, depth + 1)?;
        both.extend(worth(other, file, at, all, depth + 1)?);
        return Some(both);
    }
    for ops in [&b"+-"[..], &b"*/"[..]] {
        if let Some(place) = operator(e, ops) {
            let left = worth(&e[..place], file, at, all, depth + 1)?;
            let right = worth(&e[place + 1..], file, at, all, depth + 1)?;
            let op = e.as_bytes()[place];
            let apply = |l: f32, r: f32| match op {
                b'+' => l + r,
                b'-' => l - r,
                b'*' => l * r,
                _ => l / r,
            };
            return Some(left.iter().flat_map(|&l| right.iter().map(move |&r| apply(l, r))).collect());
        }
    }
    if let Ok(number) = e.parse::<f32>() {
        return Some(vec![number]);
    }
    let mut parts = e.rsplit("::");
    let (name, module) = (parts.next()?, parts.next());
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    if name.starts_with(|c: char| c.is_lowercase() || c == '_') {
        return let_value(name, file, at, all, depth);
    }
    // A const: where the module it is named through keeps it, else in this file, else in the files above it (a submodule reads
    // them through `use super::*`), else the one place that has it.
    let mut places: Vec<(&str, &str)> = Vec::new();
    for (path, rest) in all.consts.get(name).into_iter().flatten() {
        if let (Some(equals), Some(end)) = (rest.find('='), rest.find(';')) {
            places.push((path, &rest[equals + 1..end]));
        }
    }
    let stem = |path: &str| path.rsplit('/').next().unwrap_or("").trim_end_matches(".rs").to_string();
    let mut chosen: Vec<(&str, &str)> = module.map(|m| places.iter().filter(|(path, _)| stem(path) == m).copied().collect()).unwrap_or_default();
    let mut above = file.to_string();
    while chosen.is_empty() && !above.is_empty() {
        chosen = places.iter().filter(|(path, _)| *path == above).copied().collect();
        // `src/workspace/card/calm.rs` reads `src/workspace/card.rs`, then `src/workspace.rs`, and stops there
        above = match above.rsplit_once('/') {
            Some((dir, _)) if dir != "src" => format!("{dir}.rs"),
            _ => String::new(),
        };
    }
    if chosen.is_empty() {
        chosen = places;
    }
    let mut distinct = std::collections::BTreeMap::new();
    for (path, value) in &chosen {
        distinct.entry(value.trim().to_string()).or_insert(*path);
    }
    let mut values = distinct.into_iter();
    let (Some((value, path)), None) = (values.next(), values.next()) else { return None };
    worth(&value, path, 0, all, depth + 1)
}

#[test]
fn a_corner_is_6_10_14_or_a_pill_and_the_table_of_exceptions_only_gets_shorter() {
    let all = programs();
    let reading = Reading::of(&all);
    let (mut off, mut handed, mut seen, mut allowed) = (Vec::new(), Vec::new(), 0usize, 0usize);
    for (file, text) in &all {
        let lines: Vec<&str> = text.lines().collect();
        for (at, radius) in corners_of(text) {
            seen += 1;
            let line = line_of(text, at);
            let Some(values) = worth(&radius, file, at, &reading, 0) else {
                handed.push(format!("{file}:{line}: {radius}"));
                continue;
            };
            if on_the_ladder(&values, &radius) {
                continue;
            }
            if pardoned_by_look_allow(&lines, line).is_some() {
                allowed += 1;
            } else {
                off.push(format!("{file}:{line}: `.rounded({radius})` is {values:?} points"));
            }
        }
    }
    let mut wrong = Vec::new();
    if seen < 250 {
        wrong.push(format!("the grep reads about 330 corners and found {seen}: it has stopped finding them"));
    }
    if handed.len() > 12 {
        wrong.push(format!(
            "the grep could not work out {} corners (a radius handed to a function is read where it is given, but not many are handed):\n{}",
            handed.len(),
            handed.join("\n")
        ));
    }
    if !off.is_empty() {
        wrong.push(format!(
            "a corner is 6 (design::R_SMALL: a chip, a key, a tile, what sits inside a card or a menu), 10 (R_CONTROL: a button, a field, a card, a menu), 14 \
             (R_PANEL: a panel, a tray, a sheet), the writing field's own 20 (`design::R_FIELD`, named as that), a popup's 16 (`design::R_POPUP`, named as that) or a pill (`rounded_full()`: a bar, a dot, anything under 8 points \
             on its smaller side); a corner inside a box is the box's corner minus the padding, taken down to the ladder. Write one of those, or add `// look-allow: <reason>` \
             on or above the line:\n{}",
            off.join("\n")
        ));
    }
    if allowed > CORNER_ALLOW_CAP {
        wrong.push(format!(
            "found {allowed} `// look-allow:` corner exceptions, which exceeds CORNER_ALLOW_CAP ({CORNER_ALLOW_CAP})"
        ));
    }
    assert!(wrong.is_empty(), "{}\n(handed: {})", wrong.join("\n\n"), handed.len());
}

#[test]
fn every_exception_of_the_corner_table_has_a_reason_in_words_and_is_there_once() {
    let lines = [
        "// look-allow: this corner has a reason that is told here in words",
        ".rounded(px(r))",
        ".rounded(px(4.0))",
    ];
    assert_eq!(pardoned_by_look_allow(&lines, 2), Some(1));
    assert_eq!(pardoned_by_look_allow(&lines, 3), None);

    let tmp = std::env::temp_dir().join(format!("cursio_look_allow_test_{}.rs", std::process::id()));
    std::fs::write(
        &tmp,
        "fn f() {\n    glyph(icon, 13.0, c);\n    glyph(assets::STOP, ICON, c);\n    el.rounded(px(4.0));\n    // look-allow: stale marker with five words here\n    glyph(icon, ICON, c);\n}\n",
    )
    .expect("write temp file");
    let text = std::fs::read_to_string(&tmp).expect("read temp file");
    let _ = std::fs::remove_file(&tmp);
    let file_lines: Vec<&str> = text.lines().collect();
    let mut used = std::collections::BTreeSet::new();
    let mut unmarked = 0usize;
    for (line, _, size) in sizes_of_pictures(&text) {
        let size = plain(&size);
        if !SIZES.contains(&size.as_str()) && !size.starts_with("in_tile(") {
            if let Some(m) = pardoned_by_look_allow(&file_lines, line) {
                used.insert(m);
            } else {
                unmarked += 1;
            }
        }
    }
    for picture in ["assets::STOP", "assets::SQUARE"] {
        for line in line_numbers_naming(&text, picture) {
            if let Some(m) = pardoned_by_look_allow(&file_lines, line) {
                used.insert(m);
            } else {
                unmarked += 1;
            }
        }
    }
    let single = vec![("src/tmp.rs".to_string(), text.clone())];
    let single = Reading::of(&single);
    for (at, radius) in corners_of(&text) {
        if let Some(values) = worth(&radius, "src/tmp.rs", at, &single, 0)
            && !on_the_ladder(&values, &radius)
        {
            if let Some(m) = pardoned_by_look_allow(&file_lines, line_of(&text, at)) {
                used.insert(m);
            } else {
                unmarked += 1;
            }
        }
    }
    let stale_count = file_lines
        .iter()
        .enumerate()
        .filter(|(idx, line)| look_allow_reason(line).is_some() && !used.contains(&(idx + 1)))
        .count();
    assert_eq!(unmarked, 3, "unmarked off-ladder size, stop mark, and corner on temporary file must fail");
    assert_eq!(stale_count, 1, "stale look-allow marker on temporary file must fail");
}

#[test]
fn the_grep_for_corners_works_out_a_radius_through_names_sums_ifs_and_lets_and_leaves_a_handed_one() {
    let file = |name: &str, text: &str| (name.to_string(), text.to_string());
    let all = vec![
        file("src/design.rs", "pub const R_SMALL: f32 = 6.0;\npub const R_PANEL: f32 = 14.0;\n"),
        file("src/controls.rs", "pub const RADIUS: f32 = crate::design::R_SMALL;\n"),
        file("src/widgets.rs", "pub const RADIUS: f32 = 10.0;\n"),
        file("src/chat.rs", "const HALF: f32 = 24.0 / 2.0;\n"),
        file(
            "src/chat/part.rs",
            "fn other() {\n    let radius = 3.0;\n}\n\nfn f(radius: f32) {\n    let r = if big { design::R_PANEL } else { 4.0 };\n    el.rounded(px(r));\n    el.rounded(px(radius));\n}\n",
        ),
    ];
    let part = &all[4].1;
    let at = part.find(".rounded(px(r))").unwrap();
    let reading = Reading::of(&all);
    let in_part = |expr: &str, at: usize| worth(expr, "src/chat/part.rs", at, &reading, 0);
    assert_eq!(in_part("px(design::R_SMALL)", 0), Some(vec![6.0]));
    assert_eq!(in_part("px(R_PANEL - 4.0)", 0), Some(vec![10.0]), "a difference");
    assert_eq!(in_part("px(R_SMALL as f32 * 2.0)", 0), Some(vec![12.0]), "a product and a cast");
    assert_eq!(in_part("px(controls::RADIUS)", 0), Some(vec![6.0]), "the module it is named through keeps it, and it is a name of another const");
    assert_eq!(in_part("px(widgets::RADIUS - 1.0)", 0), Some(vec![9.0]), "and a module of the same name in another file is not the one asked");
    assert_eq!(in_part("px((R_PANEL - R_SMALL) / 2.0)", 0), Some(vec![4.0]), "brackets");
    assert_eq!(in_part("px(HALF)", 0), Some(vec![12.0]), "a const of the file above this one");
    assert_eq!(in_part("px(r)", at), Some(vec![14.0, 4.0]), "an `if` is worth both its branches, and a `let` is read from its function");
    let handed = part.find(".rounded(px(radius))").unwrap();
    assert_eq!(in_part("px(radius)", handed), None, "a parameter is handed in, and the `let radius` of another function is not its value");
    assert_eq!(in_part("px(SOMETHING_UNKNOWN)", 0), None);
    assert_eq!(in_part("px(widgets::tile_corner(size))", 0), Some(vec![6.0, 10.0]), "the mark's rule is worth its two rungs");
    assert_eq!(in_part("px(tile_corner(size))", 0), Some(vec![6.0, 10.0]), "named from inside widgets.rs");
    assert_eq!(
        in_part("px(crate::design::inner_radius(crate::design::capsule_corner(crate::design::rhythm::PLATE), crate::design::rhythm::PLATE_ROOM))", 0),
        Some(vec![6.0, 10.0, 14.0]),
        "a path from the crate's root is the module's name (the caption's pill button takes its corner so)"
    );
    assert_eq!(in_part("px(crate::widgets::tile_corner(TILE))", 0), Some(vec![6.0, 10.0]), "and so is the mark's rule");
    // Mended to the new fact: a step can take the popup's corner (`Elevation::popup`, `b3307`), so what `Surface::elevated` hands on is one of the three rungs or the popup's.
    assert_eq!(in_part("px(step.radius)", 0), Some(vec![6.0, 10.0, 14.0, 16.0]), "the corner of a step of what floats (`Surface::elevated`) is one of the three rungs or the popup's");
    assert_eq!(in_part("px(not_tile_corner(size))", 0), None, "and only that one function");
    let text = "a.rounded(px(4.0)).rounded_full().rounded_t(px(R))\n// .rounded(px(3.0))\n.rounded_lg()\n.rounded(\n    px(6.0),\n)";
    let read: Vec<String> = corners_of(text).into_iter().map(|(_, radius)| radius).collect();
    assert_eq!(read, ["px(4.0)", "px(R)", "px(6.0)"], "the pill, a comment and a name that goes on are not corners");
}

#[test]
fn the_fields_own_corner_is_known_only_by_the_name_it_goes_by_and_the_ladder_is_what_it_was() {
    assert!(on_the_ladder(&[6.0, 10.0, 14.0, 0.0, 999.0], "px(r)"), "the rungs, the square corner and the pill are as they were");
    assert!(on_the_ladder(&[FIELD_CORNER], "px(design::R_FIELD)"), "the field's corner named as itself");
    assert!(on_the_ladder(&[FIELD_CORNER], "px(R_FIELD)"));
    // Mended to the new fact (the field's corner is 20, a capsule at the one row of 40, and was 18): the numbers of the lines below are the one that is the field's now and the one that was.
    assert!(!on_the_ladder(&[FIELD_CORNER], "px(20.0)"), "a bare 20 is off the ladder, wherever it stands");
    assert!(!on_the_ladder(&[FIELD_CORNER], "px(radius)"), "and so is a 20 that goes by another name");
    assert!(!on_the_ladder(&[14.0, 18.0], "px(design::R_FIELD)"), "the name does not pardon a number that is not the field's (18 was, until the one row was a capsule)");
    assert!(!on_the_ladder(&[12.0], "px(R_FIELD - 8.0)"), "nor a sum that only has the name in it");
    assert!(!CORNERS.contains(&FIELD_CORNER), "the ladder itself did not grow a fifth rung");
}

#[test]
fn the_corner_of_the_box_of_a_message_is_known_only_by_the_name_it_goes_by_and_the_ladder_is_what_it_was() {
    assert!(on_the_ladder(&[USER_CORNER], "px(USER_RADIUS)"), "the corner of the box of a message named as itself");
    assert!(on_the_ladder(&[USER_CORNER], "px(super::USER_RADIUS)"));
    assert!(!on_the_ladder(&[USER_CORNER], "px(12.0)"), "a bare 12 is off the ladder, wherever it stands");
    assert!(!on_the_ladder(&[USER_CORNER], "px(radius)"), "and so is a 12 that goes by another name");
    assert!(!on_the_ladder(&[USER_CORNER], "px(R_FIELD)"), "the field's name does not pardon it");
    assert!(!on_the_ladder(&[FIELD_CORNER], "px(USER_RADIUS)"), "nor does the box's name pardon the field's 20");
    assert!(!on_the_ladder(&[11.0], "px(USER_RADIUS - 1.0)"), "the name does not pardon a number that is not the box's");
    assert!(!CORNERS.contains(&USER_CORNER) && USER_CORNER != FIELD_CORNER, "the ladder itself did not grow a fifth rung");
}

#[test]
fn the_corner_of_a_popup_is_known_only_by_the_name_it_goes_by_and_the_ladder_is_what_it_was() {
    // `design` is a module of the window, so a build without the window has no number to hold this one to.
    #[cfg(feature = "gui")]
    assert_eq!(POPUP_CORNER, crate::design::R_POPUP, "the lint and the design say the same number");
    assert!(on_the_ladder(&[POPUP_CORNER], "px(design::R_POPUP)"), "the corner of a popup named as itself");
    assert!(on_the_ladder(&[POPUP_CORNER], "px(R_POPUP)"));
    assert!(on_the_ladder(&[POPUP_CORNER], "px(step.radius)"), "or handed on from a step, which `elevated` does for every step");
    assert!(!on_the_ladder(&[POPUP_CORNER], "px(16.0)"), "a bare 16 is off the ladder, wherever it stands");
    assert!(!on_the_ladder(&[POPUP_CORNER], "px(radius)"), "and so is a 16 that goes by another name");
    assert!(!on_the_ladder(&[POPUP_CORNER], "px(R_FIELD)"), "the field's name does not pardon it");
    assert!(!on_the_ladder(&[FIELD_CORNER], "px(R_POPUP)"), "nor does the popup's name pardon the field's 20");
    assert!(!on_the_ladder(&[15.0], "px(R_POPUP - 1.0)"), "the name does not pardon a number that is not the popup's");
    assert!(!CORNERS.contains(&POPUP_CORNER) && POPUP_CORNER != FIELD_CORNER && POPUP_CORNER != USER_CORNER, "the ladder itself did not grow a rung");
}

// ---- the cards ----------------------------------------------------------------------------------------------------------------------

/// The files of the cards that are of the calm way (`design::card`), and what each still draws by hand: how many borders (`.border_1()`,
/// `.border_t_1()` ...) and how many shadows (`.shadow(..)`, a `BoxShadow { .. }` made on the spot) it keeps, and why. The edge of a card is
/// the frame's: the 7 per cent ring, which takes no room, and what the card's tone casts. A border takes a point of the padding and is a
/// second way to draw the edge, a shadow written by hand is a third, and a card that has either does not look like the cards beside it (the
/// hover card of a tab had both). A new one in these files fails here, and so does a row that says more than its file has, so the table
/// only gets shorter. A file that builds a card with `design::card::frame` must be in it (the test finds those), so that no card is left
/// out by being forgotten.
const CARD_FILES: &[(&str, usize, usize, &str)] = &[
    ("src/design/card.rs", 0, 0, "the frame says the edge once, through `Surface::edge`, and the parts that follow it draw nothing round themselves"),
    ("src/workspace/tab_facts.rs", 1, 0, "the miniature of the tab's screen is a picture and keeps the one border that frames it, which is not the card's edge"),
    // His A1089a: the card of the Sessions that hangs from the clock of the strip is the frame's alone and draws no border and no shadow beside it.
    ("src/workspace/sessions_door.rs", 0, 0, "the card of the Sessions is the frame's alone: its rows and its search field are the list's own, and nothing round them is drawn here"),
    (
        "src/chat_ui/omp_sheets/view.rs",
        6,
        0,
        "the card's edge is the frame's alone; the six borders are the hairlines between the list, the preview and the foot, and the box of a row's small tag and of its role chip, none of them an edge",
    ),
    (
        "src/workspace/tasks/sheet.rs",
        0,
        0,
        // MENDED to the new fact (design27 n5): the New task card went, and with it the prompt well's `bordered(false)` and the keyboard's ring on its buttons.
        "the question of an Archive Task is the frame's alone and draws no border and no shadow beside it: the one border and the one shadow of the New task card went with the card",
    ),
    (
        "src/chat_ui/ask_card.rs",
        0,
        4,
        // build168 s9: the card says its tight shadow of step 2 before its one ring (`frame`: `.shadow(design::CARD.shadow.of(..))`), and the count reads the field's name as a second one.
        "two of the four shadows are the ring of the keyboard, said last on purpose so that it takes the place of the edge while a key is on the card; the other two are one call, the card's own tight shadow of step 2, said once in `frame`",
    ),
    (
        "src/chat_ui/rich.rs",
        3,
        0,
        "the plan strip draws no border or shadow of its own; the three borders are the dot of a pending step and the two quiet buttons of a helper's row",
    ),
    // MENDED to the new fact (r205: build161 item 3 made it 4 -> 5, the fifth being the 1 px inset ring of the open tile (`open_ring`); build166 s3 took the four `cast` ones away: 5 -> 1, and the ring is the one left).
    // MENDED to the new fact (build275, the one plate): 1 -> 2. The pill and the card are one plate that is drawn as a path, so no frame of the anatomy can cast for it: the
    // plate casts what its tone casts (`design::shadow(theme, Tone::Floating)`, the same call as the frame's) from a box of its own size that runs on past the edge of the screen.
    (
        "src/rail_ui.rs",
        0,
        2,
        "the plate (the pill and the card in one) and the tip take what their tone casts (the tight `SHADOW_POP`, under one per cent at the window's margin of 10 points) and no shadow of their own design: the plate asks for it once, from the box under its path, which runs on past the edge of the screen so that nothing is cast along it, because no frame can cast for a path; the other shadow is the 1 px ring of the open tile",
    ),
    (
        "src/rail_ui/runs.rs",
        0,
        0,
        "the Automations card stands in the frame of the rail's card, which casts and rings it, and its rows, its buttons and its words draw no border and no shadow of their own",
    ),
    ("src/workspace/panes.rs", 0, 0, "the Processes and Services cards are made by `hud_card` from the frame and the head of the anatomy, and nothing here draws an edge"),
    ("src/workspace/proc_card.rs", 0, 0, "the rows, the words and the question of the Processes card sit in the frame that `hud_card` makes, and draw no edge of their own"),
    ("src/chat_ui/family_bar.rs", 0, 0, "the family card is of the corner and the ring of its own ground, its words are the library's ghost button, and no line stands in it"),
    ("src/workspace/overview/trays.rs", 0, 0, "the cards of the Board have the ring and the tone of their lane, the open part has no line across it, and its quiet acts keep the faint box of the picture he chose"),
    ("src/workspace/card/branch_block.rs", 1, 0, "the one border is the two point ring of the verdict's wait mark, a round thing and not the card's edge, which is the frame's alone"),
    ("src/workspace/sidebar_activity.rs", 0, 0, "the card of what the agents do, under the eye of the strip, is the frame and the head of the anatomy over the panes with the rows of the list at the side, and nothing is drawn round or beside it"),
    ("src/workspace/update_notice.rs", 0, 0, "the card and the list are the frame, the head and the foot of the anatomy with the buttons of the library, and nothing is drawn round or beside them"),
    ("src/workspace/notices_list.rs", 0, 0, "the list of notices is the frame, the head and the rows of the anatomy over the panes with the buttons of the library, and nothing is drawn round or beside it"),
    ("src/workspace/whats_new.rs", 0, 0, "the card that says Cursio was updated is the update card's frame, head, one fact of notes and foot of the anatomy with the buttons of the library, and nothing is drawn round or beside it"),
    (
        "src/chat_ui/side/card.rs",
        1,
        0,
        "the card of a side is the frame, the head and the sub of the anatomy over its pane; the one border is the field's `bordered(false)`, counted by its name and meaning none, and no shadow is drawn beside the frame's",
    ),
    ("src/chat_ui/btw_panel/card.rs", 1, 0, "the panel of a side question is the frame, the head and the sub of the anatomy over its pane; the one border is the field's `bordered(false)`, counted by its name and meaning none, and no shadow is drawn beside the frame's"),
    ("src/workspace/key_run.rs", 0, 0, "the question of the first run of a key's program is the frame, the head and the foot of the anatomy with the buttons of the library, and nothing is drawn round or beside it"),
    ("src/workspace/close_ask.rs", 0, 0, "the question that closing a tab or a pane with a busy agent asks is the frame, the head, the rows and the foot of the anatomy with the buttons of the library, and nothing is drawn round or beside it"),
    ("src/chat_ui/reviewer/card.rs", 0, 0, "the card of a review is the frame, the head and the foot of the anatomy with the buttons of the library, and nothing is drawn round or beside it"),
    ("src/workspace/moved_keys.rs", 0, 0, "the question that a default key moved is the frame, the head and the foot of the anatomy with the buttons of the library, and nothing is drawn round or beside it"),
];

/// The files of the cards that are still to be turned to the calm way, and the slice of the order that does each. When it has, the file's
/// row moves into `CARD_FILES` with what the file draws by hand then. They are looked for here, so that a file that moves takes its row
/// with it.
const CARDS_OWED: &[(&str, &str)] = &[];

/// What a program draws round a box by hand: (its borders, its shadows). A call that gives a box a line round it or at one side
/// (`.border_1()`, `.border_t_1()`) is a border, and a call that gives it a shadow (`.shadow(..)`, `.shadow_md()`) or a `BoxShadow { .. }`
/// made on the spot is a shadow. What draws nothing alone is not counted (`.border_color(..)`, `.border_dashed()`, `.shadow_none()`), and
/// neither are the words of a comment.
fn drawn_by_hand(text: &str) -> (usize, usize) {
    const DRAWS_NOTHING: &[&str] = &["border_color", "border_dashed", "shadow_none"];
    let (mut borders, mut shadows) = (0, 0);
    for line in text.lines() {
        // A comment ends what the line says (a `//` after a `:` is the address in a string, and the line goes on).
        let code = line.match_indices("//").find(|(at, _)| !line[..*at].ends_with(':')).map_or(line, |(at, _)| &line[..at]);
        for (at, _) in code.match_indices('.') {
            let name: String = code[at + 1..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if DRAWS_NOTHING.contains(&name.as_str()) {
                continue;
            }
            if name.starts_with("border") {
                borders += 1;
            } else if name.starts_with("shadow") {
                shadows += 1;
            }
        }
        shadows += code.matches("BoxShadow {").count();
    }
    (borders, shadows)
}

/// What is wrong with a card file that the table lets keep `borders` and `shadows`, as one line each.
fn card_file_faults(path: &str, text: &str, borders: usize, shadows: usize) -> Vec<String> {
    let (found_borders, found_shadows) = drawn_by_hand(text);
    let mut faults = Vec::new();
    for (what, found, kept) in [("border", found_borders, borders), ("shadow", found_shadows, shadows)] {
        if found > kept {
            faults.push(format!(
                "{path}: {what}s drawn by hand: {found}, and the table says {kept}: the edge of a card is the ring of `design::card::frame` and what its tone casts, and nothing is written beside it"
            ));
        }
        if found < kept {
            faults.push(format!("{path}: the table says {kept} {what}s and the file has {found}: lower its row"));
        }
    }
    faults
}

#[test]
fn a_card_of_the_calm_way_has_the_edge_of_its_frame_and_no_border_and_no_shadow_written_by_hand_and_a_file_that_builds_one_is_in_the_table() {
    let all = programs();
    let mut wrong = Vec::new();
    for &(path, borders, shadows, why) in CARD_FILES {
        if why.split_whitespace().count() < 8 {
            wrong.push(format!("{path}: a row of the table of cards says why in words"));
        }
        match all.iter().find(|(file, _)| file == path) {
            Some((_, text)) => wrong.extend(card_file_faults(path, text, borders, shadows)),
            None => wrong.push(format!("{path}: a file of the table of cards is not there, and a file that moved takes its row with it")),
        }
    }
    for (path, text) in &all {
        let builds = ["anatomy::frame(", "design::card::frame(", "anatomy::sheet_frame(", "design::card::sheet_frame("].iter().any(|call| text.contains(call));
        if builds && !CARD_FILES.iter().any(|(listed, ..)| listed == path) {
            wrong.push(format!("{path}: builds a card with `design::card::frame` (or `sheet_frame`) and is not in `CARD_FILES`: add its row, with what it still draws by hand"));
        }
    }
    for &(path, slice) in CARDS_OWED {
        if !all.iter().any(|(file, _)| file == path) {
            wrong.push(format!("{path}: the card that {slice} turns is not there: a file that moved takes its row with it"));
        }
        if CARD_FILES.iter().any(|(listed, ..)| *listed == path) {
            wrong.push(format!("{path}: is turned and is still in `CARDS_OWED`: take it out"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_files_of_the_ask_card_the_plan_strip_the_rails_card_and_the_processes_card_are_in_the_table_and_none_is_owed() {
    // The slice `build12_cards_threads` turned these five (the plan strip is in `rich.rs`, which also holds the dot of a pending step and two
    // quiet buttons that are not cards) and `build12_cards_leftovers` the sixth, the Automations card of the rail (`runs.rs`): a merge that
    // drops a row would let a border or a shadow back in with nothing to say so.
    for file in ["src/chat_ui/ask_card.rs", "src/chat_ui/rich.rs", "src/rail_ui.rs", "src/rail_ui/runs.rs", "src/workspace/panes.rs", "src/workspace/proc_card.rs"] {
        assert!(CARD_FILES.iter().any(|(path, ..)| *path == file), "{file} is turned and is not in `CARD_FILES`");
        assert!(!CARDS_OWED.iter().any(|(path, _)| *path == file), "{file} is turned and is still in `CARDS_OWED`");
    }
}

#[test]
fn a_new_border_or_a_shadow_written_by_hand_in_a_card_file_is_counted_and_fails_and_the_words_of_a_comment_are_not() {
    let clean = "fn card() {\n    frame(&theme, tone).p(px(PAD)).border_color(line).shadow_none();\n    // .border_1() and .shadow(shadow) are said here in words\n    let url = \"http://localhost\"; // `.shadow(x)` too\n}\n";
    assert_eq!(drawn_by_hand(clean), (0, 0), "a colour that is not drawn, a shadow taken away, comments and an address say nothing");
    assert!(card_file_faults("src/card.rs", clean, 0, 0).is_empty());

    let border = format!("{clean}fn more() {{ div().border_1().border_color(line); }}\n");
    assert_eq!(drawn_by_hand(&border), (1, 0));
    let faults = card_file_faults("src/card.rs", &border, 0, 0);
    assert_eq!(faults.len(), 1, "a new border is one fault: {faults:?}");
    assert!(faults[0].contains("borders drawn by hand: 1, and the table says 0"), "{faults:?}");
    assert!(card_file_faults("src/card.rs", &border, 1, 0).is_empty(), "and a table that keeps it for a reason lets it stay");

    for hand in [".shadow(soft_shadow(black, 18.0))", ".shadow_md()", ".border_t_1()", "BoxShadow { blur_radius: px(3.0), ..Default::default() }"] {
        let text = format!("{clean}fn more() {{ div(){hand}; }}\n");
        assert_eq!(card_file_faults("src/card.rs", &text, 0, 0).len(), 1, "{hand} is a second way to draw the edge");
    }

    // A row that says more than the file has is as wrong: the table only gets shorter.
    let faults = card_file_faults("src/card.rs", clean, 1, 2);
    assert_eq!(faults.len(), 2, "{faults:?}");
    assert!(faults.iter().all(|fault| fault.contains("lower its row")), "{faults:?}");
}

// ---- the words of a state -----------------------------------------------------------------------------------------------------------

/// The colours that a program writes for a DOT. `Theme::waiting` and `Theme::done` are made for a dot, a ring, a fill or an icon, which are seen at
/// 3 to 1 on what they lie on; the words that say the same state are read at 4.5 to 1 and have `warn` and `ok` (in Cursio Light a state word in the
/// dots' colours read 3.4 to 3.8 on the pane: `fix26_words_warn_ok`). Two helpers give a dot's colour too: `rail_ui::tone(look, theme)`, whose twin for
/// words is `rail_ui::word_tone`, and `Status::colour`, the dot of a tab.
const DOT_COLOURS: &[&str] = &["theme.waiting", "theme.done", "rail_ui::tone(", "status.colour("];

/// The calls that give a colour to WORDS: the call as it is written, and which of its arguments (from 0) is the colour. `text_color` is the one that
/// every line of words goes through; the others are the helpers of the cards that take the ink of a line and hand it on, so that the colour is read
/// where it is given. A colour that goes to any other function, or that a field keeps, is out of the grep's reach.
const INK_TAKERS: &[(&str, usize)] = &[(".text_color(", 0), ("::sub(", 0), ("meta_words(", 1)];

/// Where a program still gives words the colour of a dot, and why: (file, how many places, why). A row that is a mark names it (an icon is an `svg()`
/// that is given its colour through `text_color`); a row that begins `OWED` is a state still said in words in the colour of its dot, and the slice that
/// mends its file takes the row away (none is owed now: `fix30_words_warn_ok_rest` mended the chip of a run and the second line of a vertical tab, the
/// last two). A file that is not here has none, and a row that says more than its file has fails: the table only gets shorter.
const DOT_INK_AS_TEXT: &[(&str, usize, &str)] = &[
    (
        "src/palette.rs",
        1,
        "the picture of an urgent row is a mark in the colour of what waits, and an `svg()` is given its colour through `text_color`; the words of the row are in the text's own ink",
    ),
];

/// The words of `expr` that are not in `legible(..)`, `readable_ink(..)` or `readable_on(..)`, which make a dot's colour fit for words.
fn without_the_mended(expr: &str) -> String {
    let mut text = expr.to_string();
    for mended in ["legible(", "readable_ink(", "readable_on("] {
        while let Some(at) = text.find(mended) {
            let end = closing(&text, at + mended.len() - 1).unwrap_or(text.len() - 1);
            text.replace_range(at..=end, "");
        }
    }
    text
}

/// Whether `expr` writes the colour of a dot: one of `DOT_COLOURS` (not the start of a longer name), or the rail's `tone(..)` by its bare name.
fn names_a_dot(expr: &str) -> bool {
    let text = without_the_mended(expr);
    let named = |token: &str| {
        text.match_indices(token).any(|(at, _)| !token.ends_with(|c: char| c.is_alphanumeric()) || !text[at + token.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    };
    DOT_COLOURS.iter().any(|token| named(token))
        || text.match_indices("tone(").any(|(at, _)| !text[..at].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | ':')))
}

/// The names of the locals that an expression reads: the words that do not come after a `.` or a `:` (a field, a method, a path), are not called and
/// are not a keyword.
fn local_names(expr: &str) -> Vec<String> {
    const KEYWORDS: &[&str] = &["if", "else", "match", "self", "true", "false", "as", "in", "let", "crate", "super", "mut"];
    let (mut found, bytes, mut at) = (Vec::<String>::new(), expr.as_bytes(), 0);
    while at < bytes.len() {
        if !(bytes[at].is_ascii_alphabetic() || bytes[at] == b'_') {
            at += 1;
            continue;
        }
        let start = at;
        while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
            at += 1;
        }
        let word = &expr[start..at];
        let after_a_path = matches!(expr[..start].trim_end().chars().last(), Some('.' | ':'));
        if word.starts_with(|c: char| c.is_ascii_lowercase() || c == '_') && !after_a_path && !expr[at..].starts_with('(') && !KEYWORDS.contains(&word) && !found.iter().any(|name| name == word) {
            found.push(word.to_string());
        }
    }
    found
}

/// The value of the nearest `let name = ..;` in `body`, which is the function up to the call that reads the name.
fn let_text(body: &str, name: &str) -> Option<String> {
    for pattern in [format!("let {name}"), format!("let mut {name}")] {
        let mut from = body.len();
        while let Some(place) = body[..from].rfind(&pattern) {
            let after = &body[place + pattern.len()..];
            if after.starts_with([' ', ':', '=']) && let Some(equals) = after.find('=') {
                let value = &after[equals + 1..];
                return Some(value[..statement_end(value, 0)?].trim().to_string());
            }
            from = place;
        }
    }
    None
}

/// What makes the colour of a call at `at` the colour of a dot: the colour as it is written when it is one, or `name = value` for a name in it that a
/// `let` of the same function made of one.
fn dot_behind(colour: &str, text: &str, at: usize) -> Option<String> {
    if names_a_dot(colour) {
        return Some(colour.to_string());
    }
    let before = &text[..at.min(text.len())];
    let body = &before[function_start(before)..];
    local_names(colour).into_iter().find_map(|name| {
        let value = let_text(body, &name).filter(|value| names_a_dot(value))?;
        Some(format!("{name} = {}", value.split_whitespace().collect::<Vec<_>>().join(" ")))
    })
}

/// Every place where a program gives words the colour of a dot: (the line, what gives it).
fn dots_given_to_words(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for &(call, which) in INK_TAKERS {
        for (at, _) in text.match_indices(call) {
            let in_code = if call.starts_with(['.', ':']) { !text[..at].rsplit('\n').next().unwrap_or("").trim_start().starts_with("//") } else { is_a_call(text, at) };
            let Some(colour) = argument(text, at + call.len() - 1, which).filter(|_| in_code) else { continue };
            if let Some(dot) = dot_behind(&colour, text, at) {
                found.push((line_of(text, at), dot));
            }
        }
    }
    found.sort();
    found
}

/// What is wrong with a file that the table lets keep `kept` dots in words, as one line each: every place it has when it has more, or the row to
/// lower when it has fewer.
fn dot_ink_faults(path: &str, text: &str, kept: usize) -> Vec<String> {
    let found = dots_given_to_words(text);
    let mut faults = Vec::new();
    if found.len() > kept {
        for (line, said) in &found {
            faults.push(format!(
                "{path}: line {line} gives words the colour of a dot ({said}): `waiting` and `done` are made for a dot, a ring or a fill (seen at 3 to 1) and words are read at 4.5 to 1, so take `theme.warn` where it was `waiting`, `theme.ok` where it was `done`, or `rail_ui::word_tone(look, &theme)`; a mark that goes through `text_color` (an icon) is a row of `DOT_INK_AS_TEXT` with its reason (the table says {kept}, the file has {})",
                found.len()
            ));
        }
    }
    if found.len() < kept {
        faults.push(format!("{path}: the table says {kept} dots in words and the file has {}: lower its row", found.len()));
    }
    faults
}

#[test]
fn words_are_not_in_the_colour_of_a_dot_and_the_table_of_those_that_are_only_gets_shorter() {
    let all = programs_with(true);
    let mut wrong = Vec::new();
    for (at, &(path, kept, why)) in DOT_INK_AS_TEXT.iter().enumerate() {
        if why.split_whitespace().count() < 8 {
            wrong.push(format!("{path}: a row of `DOT_INK_AS_TEXT` says why in words"));
        }
        if DOT_INK_AS_TEXT[..at].iter().any(|(listed, ..)| *listed == path) {
            wrong.push(format!("{path}: is in `DOT_INK_AS_TEXT` twice: one row says how many"));
        }
        match all.iter().find(|(file, _)| file == path) {
            Some((_, text)) => wrong.extend(dot_ink_faults(path, text, kept)),
            None => wrong.push(format!("{path}: a file of `DOT_INK_AS_TEXT` is not there, and a file that moved takes its row with it")),
        }
    }
    for (path, text) in &all {
        if !DOT_INK_AS_TEXT.iter().any(|(listed, ..)| listed == path) {
            wrong.extend(dot_ink_faults(path, text, 0));
        }
    }
    // The grep reads the program: `text_color` is called in a thousand places, and a grep that reads none of them says nothing.
    let read: usize = all.iter().map(|(_, text)| text.matches(".text_color(").count()).sum();
    assert!(read > 500, "the grep read {read} calls of `text_color` and it is not reading the program");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_grep_for_dots_in_words_reads_a_colour_a_let_and_a_call_that_takes_ink_and_leaves_marks_and_what_is_made_readable() {
    let text = "fn direct() {\n    div().text_color(theme.waiting);\n    div().text_color(if urgent { theme.done } else { theme.text_dim });\n}\n\
fn through_a_let(look: Look) {\n    let tone = tone(look, &theme);\n    let ink = match mood { Mood::Good => theme.done, _ => theme.text };\n    div().text_color(tone);\n    div().text_color(ink.opacity(0.5));\n}\n\
fn through_a_taker() {\n    let colour = match look { Look::Waiting => theme.waiting, _ => theme.text_faint };\n    calm::meta_words(state, colour);\n    anatomy::sub(colour);\n}\n";
    let read: Vec<(usize, String)> = dots_given_to_words(text);
    let lines: Vec<usize> = read.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [2, 3, 8, 9, 13, 14], "the lines that give words a dot's colour: {read:?}");
    assert!(read[2].1.starts_with("tone = tone(look"), "a name is said with what made it: {read:?}");

    let fine = "fn marks() {\n    div().bg(theme.waiting).border_color(theme.done);\n    widgets::dot(theme.waiting, 5.0);\n    glyph(ALERT, ICON, theme.done);\n}\n\
fn words() {\n    let tone = word_tone(look, &theme);\n    let ink = match mood { Mood::Good => theme.ok, Mood::Warn => theme.warn, _ => theme.text };\n    let words = if waits { theme.warn } else { colour };\n    let colour = match look { Look::Waiting => theme.waiting, _ => theme.text_faint };\n    div().text_color(tone).text_color(ink).text_color(theme.warn);\n    div().text_color(legible(theme.waiting, theme)).text_color(readable_ink(theme, theme.done));\n    calm::meta_words(state, words);\n    // div().text_color(theme.waiting) is said here in words\n}\n\
fn handed(ink: Hsla) { div().text_color(ink); }\n\
fn not_a_dot_of_the_theme() { div().text_color(theme.waiting_for_you).text_color(self.done); }\n";
    assert!(dots_given_to_words(fine).is_empty(), "a dot, a ring, a fill or an icon is a mark, `warn` and `ok` and what is made readable are words, a name that is handed in is read where it is given, and a comment says nothing: {:?}", dots_given_to_words(fine));

    // A row that says more than the file has is as wrong: the table only gets shorter. And the message names the file, the line and what to use.
    assert!(dot_ink_faults("src/a.rs", fine, 0).is_empty());
    let faults = dot_ink_faults("src/a.rs", text, 6);
    assert!(faults.is_empty(), "{faults:?}");
    let faults = dot_ink_faults("src/a.rs", text, 0);
    assert_eq!(faults.len(), 6, "one fault for each place: {faults:?}");
    assert!(faults[0].starts_with("src/a.rs: line 2 gives words the colour of a dot (theme.waiting)"), "{faults:?}");
    assert!(faults[0].contains("theme.warn") && faults[0].contains("theme.ok") && faults[0].contains("word_tone"), "it says what to use: {faults:?}");
    let faults = dot_ink_faults("src/a.rs", fine, 1);
    assert!(faults.len() == 1 && faults[0].contains("lower its row"), "{faults:?}");

    // The line that a fault names is the line of the file, also when a module of tests stands above it.
    let tested = "fn a() { div().text_color(theme.waiting); }\n#[cfg(test)]\nmod tests {\n    fn t() {}\n}\nfn b() { div().text_color(theme.done); }\n";
    let numbered = program_with(tested, true);
    assert_eq!(numbered.lines().count(), tested.lines().count(), "a line that is taken out is left empty");
    let lines: Vec<usize> = dots_given_to_words(&numbered).iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [1, 6], "the second is on the sixth line of the file and not on the second of the program: {numbered:?}");
}
