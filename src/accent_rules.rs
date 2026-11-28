//! The accent has a budget. Calm rule 5 of the design: one accent, for what you can press and what is on (the
//! primary button, a link, the switch that is on). Where the keyboard is, is `Theme::focus`, the text's own colour at the alpha that
//! reads 3 : 1; state is told by words, motion and the status colours (`text_dim`, `ok`, `warn`, `done`, `design::selected`), never by
//! the accent. This test reads the sources and counts, file by file, the lines that name `.accent` (`theme.accent`,
//! `self.theme.accent`, `legible(theme.accent, ..)`, `look.accent`: any receiver). A file may have as many as `ALLOWED` says and no
//! more, a file that is not in the table has none, and a number that is higher than the code needs is lowered: the budget only goes down.
//!
//! The roles the table may name, each in plain words in its row:
//! - press: a thing you can press, or what is on (a link, a word button, the jump button, the count badge, `design::primary`);
//! - transient: a cue for the moment it is needed (the drop target of a tab, the inspector's overlay, a find hit, an edge under a drag);
//! - own-colour: a tone that something chose for itself (an agent's or a plugin's colour, a syntax hue, the picture of a look).
//! - owed: a state or an edge that is still told in the accent and that a later slice moves to a tone (`design::selected`, `text_dim`);
//!   these rows are the debt, and the table is shorter every time one is paid.
//!
//! It is a grep and cannot see everything: `let hue = theme.accent;` counts the line it is on, but a function that hands the colour on,
//! a field that holds it or a `Theme` that is passed whole counts no line where the accent is finally drawn. Counts are of lines, so a
//! line that names it twice counts once, and comments are not read. Keep the table honest with `rg -n '\.accent\b' src --glob '!theme*'`
//! once in a while, and read what it finds that this cannot. The files of the theme, of the design gallery, of the importer of other
//! terminals' looks and the tests are not counted: they say what the accent is, not where it is drawn.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The most lines across the program that may name `.accent`. Written after taking the accent off state words,
/// ticks, Working marks, progress and chips; each commit after it only lowers or keeps the cap (75 to 74 when the new welcome took the
/// picture of a look, the one `.accent` line of `welcome_ui.rs`, away; 74 to 75 when the owner chose Cursor's New line, 2026-10-20: the
/// word and its rule are the accent, for the one moment that something new is out of sight, `fix7_thread_look`; and 75 to 74 when the
/// Usage block became a foot with a card, whose chart of the days has today in the ink of the text, `build6_usage_block`; and 74 to 75 when
/// the owner chose way B of the branch card, 2026-10-24: his lane in the graph of the Branch view is the accent, his own commits blue and the
/// base's grey as in his picture, the one `.accent` line of `branch_block.rs`, `build17_branch_view`; and 75 to 76 when the bar of a program's
/// progress (`OSC 9;4`) was asked for in the accent for a program that goes on, `build69_terminal_feedback` f3, the one `.accent` line of
/// `progress_bar.rs`; and 76 to 77 when the card of the interface style that is in use got a ring in the look's accent, the one `.accent` line
/// of `settings_ui/style_cards.rs`, `build119` t3: the owner's form asked for "an accent ring on the style in use", as the picture of a look in the
/// list of looks has its own colour; and 77 to 75 when the card of a note in the diff view (`peek/kit.rs` `note_row`) became a neutral card whose
/// state is a dot and words, and lost its accent edge and tint, the two `owed` rows of that file, `b2081`; and 75 to 71 when the pill that jumps to the latest message became a quiet
/// round arrow with no fill, and only the count on its corner is the accent, which took four of the five `.accent` lines of `render.rs`, the owner's A959, P5).
const ACCENT_CAP: usize = 71;
const ACCENT_MARKER: &str = "// accent:";
const ROLES: &[&str] = &["press", "transient", "own-colour", "owed"];

/// A file of the program that is read for its accent lines: not the theme (it says what the accent is), the gallery, the importer of
/// other terminals' looks, nor anything that is a test (`tests.rs`, `window_tests.rs`, `testkit/`, `words_test.rs`).
fn counted(path: &str) -> bool {
    !(path == "src/theme.rs" || path.starts_with("src/theme/") || path == "src/design/gallery.rs" || path == "src/accent_rules.rs" || path == "src/dead_rules.rs" || path.contains("test") || path.rsplit('/').next().is_some_and(|name| name.starts_with("import")) || path.starts_with("src/import/"))
}

/// The part of a file that is the program: everything before its `mod tests` (the module of unit tests that sits at the foot of most
/// files; `#[cfg(test)]` on one function higher up does not end the program).
pub(crate) fn program_lines(text: &str) -> Vec<&str> {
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

/// Whether a line of code names the accent of some theme: `.accent` that does not go on as another word (`.accent_soft`).
fn names_the_accent(line: &str) -> bool {
    let code = line.trim_start();
    if code.starts_with("//") {
        return false;
    }
    line.match_indices(".accent").any(|(at, _)| !line[at + ".accent".len()..].starts_with(|next: char| next.is_alphanumeric() || next == '_'))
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

fn accent_marker_reason(line: &str) -> Option<&str> {
    let (_, after) = line.split_once(ACCENT_MARKER)?;
    Some(after.trim())
}

fn valid_accent_reason(why: &str) -> bool {
    ROLES.iter().any(|role| {
        why.strip_prefix(role)
            .is_some_and(|rest| rest.trim_start().starts_with(['—', '-', ':']) && rest.split_whitespace().count() >= 3)
    })
}

/// If `idx` (0-indexed in `lines`) has a valid `// accent: <role> — <reason>` on the line itself or on `idx - 1`, returns the
/// 0-indexed line of the marker.
fn pardoned_by_accent_marker(lines: &[&str], idx: usize) -> Option<usize> {
    if lines
        .get(idx)
        .and_then(|line| accent_marker_reason(line))
        .is_some_and(valid_accent_reason)
    {
        return Some(idx);
    }
    if idx > 0
        && lines
            .get(idx - 1)
            .and_then(|line| accent_marker_reason(line))
            .is_some_and(valid_accent_reason)
    {
        return Some(idx - 1);
    }
    None
}

fn check_file_lines(file: &str, lines: &[&str], wrong: &mut Vec<String>) -> usize {
    let mut count = 0usize;
    let mut used_markers = BTreeSet::new();
    for (idx, line) in lines.iter().enumerate() {
        if names_the_accent(line) {
            count += 1;
            match pardoned_by_accent_marker(lines, idx) {
                Some(marker_idx) => {
                    used_markers.insert(marker_idx);
                }
                None => {
                    let line_num = idx + 1;
                    wrong.push(format!(
                        "{file}:{line_num} names `.accent` without a valid `// accent: <role> — <reason>` marker (roles: press, transient, own-colour, owed)"
                    ));
                }
            }
        }
    }
    for (idx, line) in lines.iter().enumerate() {
        if let Some(why) = accent_marker_reason(line) {
            let line_num = idx + 1;
            if !valid_accent_reason(why) {
                wrong.push(format!(
                    "{file}:{line_num}: `// accent:` must start with a role (`press`, `transient`, `own-colour`, `owed`) and explain why in plain words ({why:?})"
                ));
            } else if !used_markers.contains(&idx) {
                wrong.push(format!("{file}:{line_num}: stale `// accent:` marker pardons no `.accent` line"));
            }
        }
    }
    count
}

#[test]
fn the_accent_is_for_what_you_can_press_and_its_budget_only_goes_down() {
    let root = crate::testkit::tree::root();
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    let mut wrong = Vec::new();
    let mut total = 0usize;
    for file in files {
        let name = file.strip_prefix(root).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        if !counted(&name) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&file) else { continue };
        let lines = program_lines(&text);
        total += check_file_lines(&name, &lines, &mut wrong);
    }
    if total > ACCENT_CAP {
        wrong.push(format!(
            "found {total} lines naming `.accent` across the program, which exceeds ACCENT_CAP ({ACCENT_CAP}); the budget only goes down"
        ));
    }
    assert!(wrong.is_empty(), "the accent is over its budget, or a marker is missing or stale:\n{}", wrong.join("\n"));
}

#[test]
fn every_row_of_the_table_has_a_role_in_words_and_each_file_is_there_once() {
    let mut wrong = Vec::new();
    let ok_lines = [
        "// accent: press — the word button that shows more of a code block",
        "    .text_color(legible(theme.accent, theme))",
    ];
    assert_eq!(check_file_lines("src/sample.rs", &ok_lines, &mut wrong), 1);
    assert!(wrong.is_empty(), "{wrong:?}");

    let unmarked = ["    .text_color(theme.accent)"];
    let mut wrong = Vec::new();
    check_file_lines("src/sample.rs", &unmarked, &mut wrong);
    assert_eq!(wrong.len(), 1);

    let stale = [
        "// accent: press — the word button that used to be here",
        "    .text_color(theme.text)",
    ];
    let mut wrong = Vec::new();
    check_file_lines("src/sample.rs", &stale, &mut wrong);
    assert_eq!(wrong.len(), 1);

    let tmp = std::env::temp_dir().join(format!("cursio_accent_rules_test_{}.rs", std::process::id()));
    fs::write(&tmp, "fn f() {\n    el.text_color(theme.accent);\n    // accent: press — stale marker left behind after removing accent\n    el.text_color(theme.text);\n}\n")
        .expect("write temp file");
    let text = fs::read_to_string(&tmp).expect("read temp file");
    let _ = fs::remove_file(&tmp);
    let mut wrong = Vec::new();
    check_file_lines("src/tmp.rs", &program_lines(&text), &mut wrong);
    assert_eq!(wrong.len(), 2, "both unmarked .accent and stale // accent: marker in temp file must fail: {wrong:?}");
}

#[test]
fn the_grep_reads_the_accent_as_a_word_and_not_in_a_comment_or_the_tests() {
    assert!(names_the_accent("        .text_color(theme.accent)"));
    assert!(names_the_accent("    let hue = self.theme.accent.opacity(0.5);"));
    assert!(names_the_accent("legible(theme.accent, theme)"));
    assert!(names_the_accent("look.accent,"));
    assert!(!names_the_accent("        // the accent is theme.accent here"));
    assert!(!names_the_accent("    /// `theme.accent`, drawn as a ring"));
    assert!(!names_the_accent("    theme.accent_soft"));
    assert!(!names_the_accent("    let accent = scheme.chrome;"));
    let file = "fn draw() {\n    theme.accent;\n}\n#[cfg(test)]\nfn only_for_tests() {\n    theme.accent;\n}\nfn after() {\n    theme.accent;\n}\n#[cfg(test)]\nmod tests {\n    fn t() { theme.accent; }\n}\n";
    assert_eq!(program_lines(file).iter().filter(|line| names_the_accent(line)).count(), 3, "the unit tests at the foot are not the program; a function that is only for tests above them is");
    assert!(counted("src/chat_ui.rs") && counted("src/workspace/card/ship_view.rs"));
    for path in ["src/theme.rs", "src/theme/schemes.rs", "src/design/gallery.rs", "src/import.rs", "src/import_ui.rs", "src/import/kitty.rs", "src/acp/tests.rs", "src/testkit/git.rs", "src/words_test.rs", "src/chat_ui/window_tests.rs"] {
        assert!(!counted(path), "{path}");
    }
}
