//! The look has ladders, and this test reads the sources for what stands off them, as `accent_rules` does for the accent.
//!
//! Icons come in THREE sizes (`controls::ICON_SMALL` 12 beside words, `controls::ICON` 16 for a row, a field and a button,
//! `controls::ICON_LARGE` 20 alone over its words and in the rail), and every picture is the one family in the one stroke of two on a
//! grid of 24 (`assets.rs`), so its line weighs 1.0, 1.33 or 1.67 points and nothing else. A size is written as one of those three
//! names (or the number it stands for), or as `controls::in_tile(..)`, which takes a tile to one of them; any other number, or a
//! size that is worked out (`ICON + 2.0`), fails here. A picture that really needs a size of its own goes in `ICON_EXCEPTIONS` with the
//! reason, and a row there that nothing uses any more fails too: the table only gets shorter.
//!
//! Like `accent_rules` it is a grep. It reads the calls of `glyph(path, SIZE, colour)`, of `widgets::spinner(SIZE, ..)` and the
//! `.size(px(SIZE))` that follows a `svg().path(..)`; a size that a function is handed (`fn tile(size: f32)`) is read where it is
//! given, not where it is passed on. Comments and the unit tests of a file (wherever they stand in it) are not read.

use std::fs;
use std::path::{Path, PathBuf};

/// (file, the size as it is written with the paths of `crate::` and `controls::` taken off, why it is not one of the three). A size
/// that is handed to a function is checked at the callers; these are the places where a size is passed through by name.
const ICON_EXCEPTIONS: &[(&str, &str, &str)] = &[
    ("src/controls.rs", "self.size", "the picture of an icon button is the size the caller gave `IconButton::size`, which is one of the three"),
    ("src/controls.rs", "size", "the state block and its spinner take `ICON_LARGE` for a page and `ICON` for a card, both set in one place above"),
    ("src/workspace/overview/timeline.rs", "size", "the pill's helper takes the one `GLYPH`, which is `ICON_SMALL`"),
];

/// The three sizes of a picture as they may be written: the names, and the numbers they stand for.
const SIZES: &[&str] = &["ICON_SMALL", "ICON", "ICON_LARGE", "12.0", "16.0", "20.0"];

/// (file, the picture, how many lines of the program name it, why). The stop is ONE filled square (`controls::stop_mark` and
/// `controls::stop_button`, in `controls.rs`) wherever something is stopped; the outline `assets::STOP` is only the picture a plugin
/// gets when it names `stop`, and no place of the window draws it.
const STOP_PLACES: &[(&str, &str, usize, &str)] = &[
    ("src/controls.rs", "assets::SQUARE", 2, "the two functions that make the stop square: the mark and the button"),
    ("src/chat_ui.rs", "assets::SQUARE", 1, "the footer of a turn that was stopped says which mark it is for, and `stop_mark` draws it"),
    ("src/tsp_view.rs", "assets::STOP", 1, "the picture a plugin gets when its surface names the icon `stop`"),
    ("src/workspace/plugins.rs", "assets::STOP", 1, "the picture a plugin gets when its manifest names the icon `stop`"),
    ("src/workspace/plugins.rs", "assets::SQUARE", 1, "the picture a plugin gets when its manifest names the icon `square`"),
];

/// (file, the row of the table of `scale` that its list asks for). Every list's row height is told once, in `scale::ROWS`; a list that
/// writes a number of its own is a sixth height in the window.
const ROW_ASKS: &[(&str, &str)] = &[
    ("src/workspace/card/calm.rs", "Row::Session"),
    ("src/workspace/card/calm.rs", "Row::Change"),
    ("src/files_list.rs", "Row::File"),
    ("src/workspace/sidebar.rs", "Row::Tab"),
    ("src/workspace/sidebar.rs", "Row::Two"),
    ("src/palette.rs", "Row::Palette"),
];

/// A file of the program that is read: not this one, not the tests (`tests.rs`, `window_tests.rs`, `testkit/`, `words_test.rs`).
fn counted(path: &str) -> bool {
    !(path == "src/look_rules.rs" || path == "src/accent_rules.rs" || path.contains("test"))
}

/// The part of a file that is the program: what is left when each item that begins with `#[cfg(test)]` at the left edge is taken out,
/// a module of tests (it ends at the first `}` that stands alone at the left edge) or a function that is for tests only. Some files
/// have their tests in the middle and program after them, so this does not stop at the first `mod tests`.
fn program(text: &str) -> String {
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
    }
    kept.join("\n")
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

/// The program text of each counted file, with the file's name as `src/...`.
fn programs() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    let mut found = Vec::new();
    for file in files {
        let name = file.strip_prefix(root).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        if !counted(&name) {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&file) {
            found.push((name, program(&text)));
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
        if is_a_call(text, at) {
            if let Some(size) = argument(text, at + "glyph".len(), 1) {
                found.push((line_of(text, at), "glyph", size));
            }
        }
    }
    for (at, _) in text.match_indices("spinner(") {
        if is_a_call(text, at) {
            if let Some(size) = argument(text, at + "spinner".len(), 0) {
                found.push((line_of(text, at), "spinner", size));
            }
        }
    }
    for (at, _) in text.match_indices("svg()") {
        if !is_a_call(text, at) {
            continue;
        }
        // The chain `svg().path(..).size(px(..))`: the size is the first `.size(px(` before the chain ends (a `;` or the next `svg()`).
        let chain_end = text[at + 5..].find(|c: char| c == ';').map_or(text.len(), |end| at + 5 + end);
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

#[test]
fn a_picture_is_one_of_three_sizes_and_the_table_of_exceptions_only_gets_shorter() {
    let mut off = Vec::new();
    let mut used = vec![false; ICON_EXCEPTIONS.len()];
    let mut seen = 0usize;
    for (file, text) in programs() {
        for (line, call, size) in sizes_of_pictures(&text) {
            seen += 1;
            let size = plain(&size);
            if SIZES.contains(&size.as_str()) || size.starts_with("in_tile(") {
                continue;
            }
            match ICON_EXCEPTIONS.iter().position(|(allowed, written, _)| *allowed == file && *written == size) {
                Some(row) => used[row] = true,
                None => off.push(format!("{file}:{line}: {call} of size `{size}`")),
            }
        }
    }
    assert!(seen > 200, "the grep reads about 280 pictures and found {seen}: it has stopped finding them");
    assert!(
        off.is_empty(),
        "a picture is 12 (ICON_SMALL, beside words), 16 (ICON, a row, a field, a button) or 20 (ICON_LARGE, alone over its words, the rail); write one of those names, or `controls::in_tile(tile)` for a \
         picture in a tile, or add the place to ICON_EXCEPTIONS in src/look_rules.rs with the reason:\n{}",
        off.join("\n")
    );
    for (row, used) in used.iter().enumerate() {
        let (file, size, _) = ICON_EXCEPTIONS[row];
        assert!(used, "{file} is in ICON_EXCEPTIONS for the size `{size}` and nothing writes it any more: take the row out");
    }
}

/// How many lines of a program name this picture (`assets::STOP` and not `assets::STOP_X`, `assets::SQUARE` and not `assets::SQUARE_PEN`).
fn lines_naming(text: &str, picture: &str) -> usize {
    let names = |line: &str| {
        line.match_indices(picture).any(|(at, _)| !line[at + picture.len()..].starts_with(|next: char| next.is_alphanumeric() || next == '_'))
            && !line.trim_start().starts_with("//")
    };
    text.lines().filter(|line| names(line)).count()
}

#[test]
fn the_stop_is_drawn_by_the_one_square_and_no_place_draws_an_outline_or_a_square_of_its_own() {
    let mut wrong = Vec::new();
    for (file, text) in programs() {
        for picture in ["assets::STOP", "assets::SQUARE"] {
            let found = lines_naming(&text, picture);
            let allowed = STOP_PLACES.iter().find(|(allowed, named, ..)| *allowed == file && *named == picture).map_or(0, |(_, _, count, _)| *count);
            if found != allowed {
                wrong.push(format!("{file} names `{picture}` on {found} line(s) and the table allows {allowed}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "something is stopped by the one square of 10 points in a button of 24 (`controls::stop_button`, or `controls::stop_mark` where there is no button); do not draw another. If this is a plugin's picture, put the \
         place in STOP_PLACES in src/look_rules.rs:\n{}",
        wrong.join("\n")
    );
}

#[test]
fn every_list_asks_the_table_of_scale_for_its_row_and_none_works_one_out_for_itself() {
    let all = programs();
    let program = |file: &str| all.iter().find(|(name, _)| name == file).map(|(_, text)| text.as_str()).unwrap_or_else(|| panic!("{file} is not read"));
    for (file, row) in ROW_ASKS {
        assert!(program(file).contains(row), "{file} does not ask `scale` for {row}: a list's row height is told once, in scale::ROWS");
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
    let mut seen = std::collections::BTreeSet::new();
    for (file, size, why) in ICON_EXCEPTIONS {
        assert!(why.split_whitespace().count() >= 5, "{file} `{size}`: say why in plain words ({why:?})");
        assert!(seen.insert((*file, *size)), "{file} `{size}` is in the table twice");
        assert!(counted(file), "{file} is not read, so a row for it means nothing");
    }
    let mut seen = std::collections::BTreeSet::new();
    for (file, picture, count, why) in STOP_PLACES {
        assert!(*count > 0 && why.split_whitespace().count() >= 5, "{file} `{picture}`: a row names a count and says why in plain words ({why:?})");
        assert!(seen.insert((*file, *picture)), "{file} `{picture}` is in STOP_PLACES twice");
        assert!(counted(file), "{file} is not read, so a row for it means nothing");
    }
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
