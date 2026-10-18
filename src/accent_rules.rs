//! The accent has a budget. Calm rule 5 (`.par/ref/design_calm.md`): one accent, for what you can press and what is on (the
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

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// (file, the most lines that name `.accent`, the role in plain words). Written at the commit that took the accent off state words,
/// ticks, Working marks, progress and chips; each commit after it only lowers a number.
const ALLOWED: &[(&str, usize, &str)] = &[
    // The twelve lines of what was `src/chat_ui.rs` (the split of 2026-10-18): where each went, with its role.
    ("src/chat_ui/code_blocks.rs", 1, "press: the word button that shows more of a code block"),
    ("src/chat_ui/cursor.rs", 2, "press: the Open word of a browser line and the edge round its chip"),
    ("src/chat_ui/family_bar.rs", 2, "press: the Open and Send word buttons of a family's bar"),
    ("src/chat_ui/feed_bar.rs", 1, "press: the Open word button of a row of the feed"),
    (
        "src/chat_ui/render.rs",
        6,
        "press: the jump-to-latest button (fill, hover, pressed, edge); transient: the edge a file dragged over \
         the field makes",
    ),
    (
        "src/chat_ui/rich.rs",
        5,
        "press: the word buttons and links of the plan and of a tool (a link to a place, go to the plan), the \
         Steer button of a sub-agent and its hover edge; owed: the tint behind the tool that a sub-agent runs \
         now (B6)",
    ),
    (
        "src/chat_ui/rows.rs",
        3,
        "press: the word button that shows all the lines of a tool; transient: the hit that find is on and the \
         edge of the other hits",
    ),
    ("src/chat_ui/view_find.rs", 1, "transient: the find bar's edge while it is open"),
    ("src/chat_ui/view_strips.rs", 1, "press: the word button of a thread that resumes a goal"),
    (
        "src/chat_ui/visual.rs",
        3,
        "own-colour: the stroke and the frame of a picture the agent drew are mixed from the look's accent; \
         press: the word button under a picture",
    ),
    ("src/design.rs", 1, "press: the fill of the primary button in a look that is not Cursio's own (design::primary)"),
    ("src/element.rs", 1, "press: the colour of a link in the terminal's text"),
    ("src/highlight/colors.rs", 1, "own-colour: the keyword colour of the syntax colouring is the look's accent"),
    ("src/palette.rs", 1, "own-colour: the swatch of a look in the list of looks shows that look's own accent"),
    ("src/quick_entry_ui.rs", 1, "transient: the fill of the voice button while it listens"),
    ("src/rail_ui.rs", 2, "press: the number badge of the notch; transient: the dot of a question or a plan that asks for you"),
    (
        "src/region_ui.rs",
        2,
        "owed: the tile of the screen-permission card is tinted and its icon drawn in the accent, which is \
         decoration and not a press (B6)",
    ),
    ("src/settings_ui/plugins_page.rs", 1, "owed: the edge of the plugin card that is open (B6)"),
    ("src/settings_ui/presets.rs", 2, "own-colour: the prompt and the accent bar in the picture of a preset"),
    ("src/settings_ui/teach_page.rs", 1, "press: the fill of a switch that is on"),
    ("src/tsp_view.rs", 1, "own-colour: a plugin that names the colour accent, info, link or primary gets the look's accent"),
    ("src/welcome_ui.rs", 1, "own-colour: a line in the picture of a look is drawn in that look's accent"),
    ("src/workspace/bar.rs", 2, "transient: the edge of the tab a pane is carried over; owed: the edge of the active card (B6)"),
    (
        "src/workspace/browser_view.rs",
        8,
        "transient: what the browser pane draws over the page for the moment (the click ripple, the box under \
         the pointer, the box being drawn, the label on it) and the voice chip while it listens",
    ),
    ("src/workspace/card.rs", 1, "owed: today's bar in the chart of the week is the accent, which tells a state (B6)"),
    ("src/workspace/card/preview.rs", 1, "press: a toggle word that is on"),
    (
        "src/workspace/card/ship_view.rs",
        4,
        "press: the fill of a switch that is on, the word that makes a branch with the plus before it, the \
         link to the pull request",
    ),
    ("src/workspace/move_pane.rs", 3, "transient: the target a pane is dragged over (tint and edge)"),
    (
        "src/workspace/overview.rs",
        3,
        "own-colour: the miniature of a tab draws the person's lines in the accent; owed: the chip that says \
         how an agent stands (B6)",
    ),
    ("src/workspace/overview/trays.rs", 2, "transient: the dot of an agent that asks for you, in a tray"),
    ("src/workspace/pane_view.rs", 2, "transient: the edge and tint of the drop zone over a pane"),
    ("src/workspace/panes.rs", 1, "press: the label of the button that is the way on"),
    (
        "src/workspace/peek.rs",
        6,
        "press: the tinted button palette of the diff view (fill, text, hover, pressed); owed: the tint of a \
         head band and of a comment pill (B6)",
    ),
    (
        "src/workspace/peek/kit.rs",
        5,
        "owed: the band of a comment in the diff view and the box a comment is written in have an accent edge \
         and tint (B6)",
    ),
    ("src/workspace/rail_menus.rs", 1, "owed: the edge of the chosen row of a rail menu (B6)"),
    ("src/workspace/schedules_view.rs", 1, "press: the number badge over the schedules button when the news is good"),
    ("src/workspace/sidebar.rs", 1, "press: the dot on the eye button that says there is news"),
    ("src/workspace/tab_facts.rs", 1, "press: the port link of a tab, which opens it in the browser"),
];

/// A file of the program that is read for its accent lines: not the theme (it says what the accent is), the gallery, the importer of
/// other terminals' looks, nor anything that is a test (`tests.rs`, `window_tests.rs`, `testkit/`, `words_test.rs`).
fn counted(path: &str) -> bool {
    !(path == "src/theme.rs" || path.starts_with("src/theme/") || path == "src/design/gallery.rs" || path == "src/accent_rules.rs" || path.contains("test") || path.rsplit('/').next().is_some_and(|name| name.starts_with("import")) || path.starts_with("src/import/"))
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

/// How many lines of each counted file name the accent: file (as `src/...`) to count, the files that name it none left out.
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
        let lines = program_lines(&text).into_iter().filter(|line| names_the_accent(line)).count();
        if lines > 0 {
            found.insert(name, lines);
        }
    }
    found
}

#[test]
fn the_accent_is_for_what_you_can_press_and_its_budget_only_goes_down() {
    let found = counts();
    let mut wrong = Vec::new();
    for (file, lines) in &found {
        match ALLOWED.iter().find(|(allowed, _, _)| allowed == file) {
            None => wrong.push(format!(
                "{file} names the accent on {lines} line(s) and is not in the table. Is it a thing you can press (a button, a link, the badge, a switch that is on)? Then add \
                 its role to ALLOWED in src/accent_rules.rs, with a sentence. If it is a state, a count, a label or a mark, use `text_dim`, `ok`, `warn`, `done` or `design::selected`; where the keyboard is, is `theme.focus`."
            )),
            Some((_, most, role)) if lines > most => wrong.push(format!(
                "{file} names the accent on {lines} lines, {most} are allowed ({role}). Is the new one a thing you can press (a button, a link, the badge, a switch that is on)? Then raise the \
                 number in ALLOWED with the role in plain words. If it is a state, a count, a label or a mark, use `text_dim`, `ok`, `warn`, `done` or `design::selected`; where the keyboard is, is `theme.focus`."
            )),
            Some((_, most, role)) if lines < most => wrong.push(format!("{file} names the accent on {lines} line(s) and the table allows {most} ({role}): lower the number to {lines}; the budget only goes down.")),
            Some(_) => {}
        }
    }
    for (file, most, role) in ALLOWED {
        if !found.contains_key(*file) {
            wrong.push(format!("{file} is in the table for {most} line(s) ({role}) and names the accent on none: lower the number to 0 and take the row out; the budget only goes down."));
        }
    }
    assert!(wrong.is_empty(), "the accent is over its budget, or the budget is higher than it needs to be:\n{}", wrong.join("\n"));
}

#[test]
fn every_row_of_the_table_has_a_role_in_words_and_each_file_is_there_once() {
    let mut seen = std::collections::BTreeSet::new();
    for (file, most, role) in ALLOWED {
        assert!(*most > 0, "{file}: a row that allows no line is taken out of the table");
        assert!(role.split_whitespace().count() >= 3, "{file}: say the role in plain words, not a label ({role:?})");
        assert!(seen.insert(*file), "{file} is in the table twice");
        assert!(counted(file), "{file} is not counted, so a row for it means nothing");
    }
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
