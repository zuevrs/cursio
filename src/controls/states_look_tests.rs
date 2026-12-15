//! The places that have nothing to show, are reading, or failed: ONE shape and ONE set of words.
//!
//! The shape is `StateBlock` (a mark, one plain sentence, the reason in quiet words under it, at most two buttons) and the Thread's own
//! card in `chat_states`, which follows it. The words are one set of rules that this file keeps for every block of the window, by
//! reading the sources: a title is one sentence with no full stop, a failure says what did not happen (`did not load`, never `Could
//! not`), a reading says what it reads and ends in the ellipsis. A new state that is written against them fails here, with its line.

use super::*;
use std::path::{Path, PathBuf};

#[test]
fn what_a_program_said_is_shown_as_it_was_said() {
    // No mark of the text is a mark: every punctuation is escaped, so `*`, `_`, `#`, `[`, `<` and `&` come out as they went in.
    assert_eq!(as_said("*bold* _it_ #1 [a](b) <c> &d"), "\\*bold\\* \\_it\\_ \\#1 \\[a\\]\\(b\\) \\<c\\> \\&d");
    // A line that ends is a hard break, and the empty ends of the text are not lines.
    assert_eq!(as_said("\nfirst: x\n  at second (a.js:1)\n"), "first\\: x\\\n\u{a0}\u{a0}at second \\(a\\.js\\:1\\)");
    assert_eq!(as_said(""), "");
    // Letters that are more than a byte are kept as they are.
    assert_eq!(as_said("caf\u{e9} \u{4e2d}"), "caf\u{e9} \u{4e2d}");
    // The words of a Windows line end are not left with a carriage return.
    assert_eq!(as_said("a\r\nb"), "a\\\nb");
}

/// What a source puts as the words of a state, found in its text: the kind of block, the line, and the words as written.
#[derive(Debug)]
struct Said {
    file: String,
    line: usize,
    kind: Kind,
    text: String,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Kind {
    /// The sentence of a block that is empty.
    Empty,
    /// The sentence of a block that is reading.
    Loading,
    /// The sentence of a block that failed.
    Failed,
    /// The line under a sentence.
    Hint,
}

/// The string literal that starts `rest` (after an optional `format!(` or the language layer's `tr!(` and `tr_f!(`, and spaces), as written:
/// a state whose words are asked for through the language layer is still a state with words, and the lint must read them.
fn literal(rest: &str) -> Option<String> {
    let rest = rest.trim_start();
    let rest = ["format!(", "tr!(", "tr_f!("].iter().find_map(|open| rest.strip_prefix(open)).map(str::trim_start).unwrap_or(rest);
    let body = rest.strip_prefix('"')?;
    let mut escaped = false;
    for (ix, ch) in body.char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(body[..ix].to_string());
        }
    }
    None
}

/// The words of every block of the sources that are written as a literal: `state_block(PHASE, ROOM, "..."`, the local `block(PHASE,
/// "..."` of a panel, `StateBlock::failed(ROOM, "..."` and `.hint("...")`. What an inline test module says is left out, and so is a
/// file that is a test.
fn said_in_the_sources() -> Vec<Said> {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }
    let root = crate::testkit::tree::root().to_path_buf();
    let mut files = Vec::new();
    walk(&root.join("src"), &mut files);
    files.sort();
    let mut found = Vec::new();
    for path in files {
        let name = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().into_owned();
        let file = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        if name.contains("/tests/") || name.contains("/window_tests/") || file == "tests.rs" || file.ends_with("_tests.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let (mut in_tests, mut armed) = (false, false);
        for (ix, line) in text.lines().enumerate() {
            if in_tests {
                in_tests = line != "}";
                continue;
            }
            if line.trim() == "#[cfg(test)]" {
                armed = true;
                continue;
            }
            if std::mem::take(&mut armed) && line.starts_with("mod ") && line.trim_end().ends_with('{') {
                in_tests = true;
                continue;
            }
            if line.trim_start().starts_with("//") {
                continue;
            }
            let mut push = |kind: Kind, rest: &str| {
                if let Some(text) = literal(rest) {
                    found.push(Said { file: name.clone(), line: ix + 1, kind, text });
                }
            };
            let phase_of = |phase: &str| {
                if phase.contains("Loading") {
                    Some(Kind::Loading)
                } else if phase.contains("Empty") {
                    Some(Kind::Empty)
                } else {
                    None
                }
            };
            // `state_block(PHASE, ROOM, TITLE`.
            for (at, _) in line.match_indices("state_block(") {
                let mut parts = line[at + "state_block(".len()..].splitn(3, ',');
                if let (Some(phase), Some(_room), Some(title)) = (parts.next().and_then(phase_of), parts.next(), parts.next()) {
                    push(phase, title);
                }
            }
            // The local `block(PHASE, TITLE` of a panel, which has no room between them.
            for (at, _) in line.match_indices("block(Phase::") {
                if line[..at].ends_with(|ch: char| ch.is_alphanumeric() || ch == '_') {
                    continue;
                }
                let mut parts = line[at + "block(".len()..].splitn(2, ',');
                if let (Some(phase), Some(title)) = (parts.next().and_then(phase_of), parts.next()) {
                    push(phase, title);
                }
            }
            for (at, _) in line.match_indices("StateBlock::failed(") {
                let args = &line[at + "StateBlock::failed(".len()..];
                if let Some((_, title)) = args.split_once(',') {
                    push(Kind::Failed, title);
                }
            }
            for (at, _) in line.match_indices(".hint(") {
                push(Kind::Hint, &line[at + ".hint(".len()..]);
            }
        }
    }
    found
}

/// Whether `text` has two sentences: a full stop that is followed by a space and a capital, but not the stop of an `e.g.`, a number or a
/// file name.
fn two_sentences(text: &str) -> bool {
    let letters: Vec<char> = text.chars().collect();
    letters.windows(3).enumerate().any(|(at, window)| {
        window[0] == '.' && window[1] == ' ' && window[2].is_uppercase() && at > 0 && letters[at - 1].is_lowercase()
    })
}

/// What is wrong with the words of these states, one line each, with the place of each.
fn faults_in(said: &[Said]) -> Vec<String> {
    let mut faults = Vec::new();
    for said in said {
        let Said { file, line, kind, text } = said;
        let at = format!("{file}:{line}");
        let first = text.split_whitespace().next().unwrap_or("");
        // Every sentence and every line under one ends with no full stop: a title is not a paragraph.
        if text.ends_with('.') && !text.ends_with("...") || text.ends_with('!') {
            faults.push(format!("{at}: {text:?} ends with a full stop"));
        }
        if text.contains("...") {
            faults.push(format!("{at}: {text:?} has three dots, and the ellipsis is one letter (\\u{{2026}})"));
        }
        if *kind != Kind::Hint && two_sentences(text) {
            faults.push(format!("{at}: {text:?} is two sentences: the second goes under it, as a hint"));
        }
        if *kind == Kind::Loading && !((text.ends_with("\\u{2026}") || text.ends_with('\u{2026}')) && text.split_whitespace().count() >= 2) {
            faults.push(format!("{at}: {text:?} is a reading that does not say what it reads, or has no ellipsis"));
        }
        if *kind == Kind::Failed && ["Could", "Cannot", "Can't", "Couldn't", "Unable", "Failed", "Error"].contains(&first) {
            faults.push(format!("{at}: {text:?} is a failure that says `{first}`: say what did not happen (`did not load`, `did not open`)"));
        }
        if *kind != Kind::Hint && text.chars().next().is_some_and(char::is_lowercase) {
            faults.push(format!("{at}: {text:?} does not start with a capital"));
        }
    }
    faults
}

#[test]
fn the_words_of_every_state_follow_the_same_rules() {
    let mut said = said_in_the_sources();
    // The table of the empty places (`empty_steps`) is no call that the lint can read from the text: its sentences are fed in, and so is what its chips say when they are rested on.
    for pair in crate::empty_steps::PAIRS {
        said.push(Said { file: "src/empty_steps.rs".into(), line: 0, kind: Kind::Empty, text: pair.says.into() });
        if let Some(tip) = pair.step.and_then(|step| step.tip) {
            said.push(Said { file: "src/empty_steps.rs".into(), line: 0, kind: Kind::Hint, text: tip.into() });
        }
    }
    // The lint reads something: a change of how the sources are written that makes it find nothing is a fault of the lint.
    let count = |kind: Kind| said.iter().filter(|said| said.kind == kind).count();
    assert!(count(Kind::Empty) >= 5 && count(Kind::Loading) >= 4 && count(Kind::Failed) >= 3 && count(Kind::Hint) >= 6, "{said:#?}");
    let faults = faults_in(&said);
    assert!(faults.is_empty(), "{} words of states break the rules:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn the_words_of_a_state_are_read_through_the_language_layer_as_they_are_through_a_bare_literal() {
    // Asking for the words through `tr!` or `tr_f!` does not hide them from the lint: the slices that put the window behind the
    // language layer wrapped five of these and the lint found too few states to be a lint at all (`i18n_settings_a`, 2026-11-21).
    assert_eq!(literal(" \"Nothing here\", &theme)"), Some("Nothing here".to_string()));
    assert_eq!(literal(" tr!(\"Nothing here\"), &theme)"), Some("Nothing here".to_string()));
    assert_eq!(literal("tr_f!( \"{n} found\", n = n)"), Some("{n} found".to_string()));
    assert_eq!(literal("format!(\"{}\", x)"), Some("{}".to_string()));
    // A line that asks for its words by a name, not by a literal, has no words to read.
    assert_eq!(literal(" tr!(title), &theme)"), None);
}

#[test]
fn each_rule_of_the_words_catches_what_it_is_for_and_lets_the_words_of_the_window_pass() {
    let said = |kind, text: &str| Said { file: "x.rs".into(), line: 1, kind, text: text.into() };
    // The words that were in the window before this was written: each is one fault at least.
    for (kind, old) in [
        (Kind::Empty, "Changes, commits and pull requests need git. Undo works without it."),
        (Kind::Empty, "Nothing runs on its own yet."),
        (Kind::Empty, "No commit yet."),
        (Kind::Loading, "Looking"),
        (Kind::Loading, "Waiting for {name}"),
        (Kind::Loading, "Looking for more..."),
        (Kind::Failed, "Could not read the files"),
        (Kind::Failed, "Cannot reach the computer"),
        (Kind::Failed, "Failed to start"),
        (Kind::Empty, "no files here"),
        (Kind::Hint, "Try another word, or look through the pages at the left."),
    ] {
        assert!(!faults_in(&[said(kind, old)]).is_empty(), "{old:?} is not caught");
    }
    // The words that are in it now pass, and so does a hint of two sentences.
    for (kind, now) in [
        (Kind::Empty, "Not in a git repository"),
        (Kind::Empty, "No automations yet"),
        (Kind::Loading, "Reading sessions\\u{2026}"),
        (Kind::Loading, "Waiting for {name}\\u{2026}"),
        (Kind::Failed, "The files did not load"),
        (Kind::Failed, "{name} stopped"),
        (Kind::Hint, "Undo works without it. Start one to review and commit what changes here"),
    ] {
        assert!(faults_in(&[said(kind, now)]).is_empty(), "{now:?}: {:?}", faults_in(&[said(kind, now)]));
    }
}

#[cfg(feature = "offscreen")]
mod laid_out {
    use super::super::*;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AppContext as _, Context, Render, TestAppContext, WindowOptions};
    use std::collections::BTreeMap;

    /// A panel 260 points wide, the width of a dock, with a failure in it whose reason is a long line of what a program said.
    struct Dock;

    const SAID: &str = "ssh: connect to host devbox.internal.example port 22: Connection refused (the host did not answer in 25 s)";

    impl Render for Dock {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let theme = Theme::new(crate::theme::Appearance::Dark);
            let block = StateBlock::failed(Room::Panel, "The files did not load", Why::said(SAID, "Menlo"), Way::retry("state-look-retry", |_, _, _| {}), &theme)
                .named("state-look");
            div().w(px(260.0)).h(px(300.0)).flex().flex_col().child(block)
        }
    }

    fn drawn(cx: &mut TestAppContext) -> (gpui_kit::AnyWindowHandle, BTreeMap<String, [f32; 4]>) {
        let _guard = crate::probe::lock_window();
        let (handle, _view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Dock)).expect("a window")
        });
        for _ in 0..8 {
            crate::probe::forget_named("state-look");
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
            let seen: BTreeMap<String, [f32; 4]> = crate::probe::all()
                .lines()
                .filter_map(|line| {
                    let (name, rest) = line.split_once(": ")?;
                    let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                    (name.starts_with("state-look") && at.len() == 4).then(|| (name.to_string(), [at[0], at[1], at[2], at[3]]))
                })
                .collect();
            if ["state-look-title", "state-look-why", "state-look-retry"].iter().all(|name| seen.contains_key(*name)) {
                crate::probe::forget_named("state-look");
                return (handle, seen);
            }
        }
        crate::probe::forget_named("state-look");
        panic!("the block was not drawn");
    }

    #[gpui_kit::test]
    fn a_reason_in_a_dock_is_shown_whole_and_the_button_stays_under_it(cx: &mut TestAppContext) {
        let (_, at) = drawn(cx);
        let (title, why, button) = (at["state-look-title"], at["state-look-why"], at["state-look-retry"]);
        // The words of the program wrap in the room of the dock: a line of 105 letters of 11 points does not go on one line of 200.
        assert!(why[3] >= 30.0, "the reason is more than one line, shown whole and not cut with dots: {why:?}");
        assert!(why[0] + why[2] <= 260.0 + 1.0, "and it stays inside the dock: {why:?}");
        assert!(why[1] >= title[1] + title[3] - 1.0, "under the sentence: {title:?} {why:?}");
        assert!(button[1] >= why[1] + why[3] - 1.0, "and the button is under all of it: {why:?} {button:?}");
    }

    /// What a computer or a program said is the one thing of a failure that a person copies: a drag along it selects it, as it
    /// was said (the marks of markdown in it are not marks).
    #[gpui_kit::test]
    fn what_a_program_said_in_a_failure_is_selected_by_a_drag_as_it_was_said(cx: &mut TestAppContext) {
        let (handle, at) = drawn(cx);
        let why = at["state-look-why"];
        cx.update_window(handle, |_, window, cx| {
            window.drag(
                gpui_kit::point(gpui_kit::px(why[0] + 1.0), gpui_kit::px(why[1] + 3.0)),
                gpui_kit::point(gpui_kit::px(why[0] + why[2] - 2.0), gpui_kit::px(why[1] + why[3] - 3.0)),
                cx,
            );
            assert!(gpui_kit::base::TextSelection::has_selection(window, cx), "a drag along the reason selects it");
            let taken = gpui_kit::base::TextSelection::selected_text(window, cx);
            assert!(taken.contains("port 22: Connection refused") && taken.contains("(the host did not answer in 25 s)"), "{taken:?}");
        })
        .expect("the window is open");
    }
}
