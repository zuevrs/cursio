//! The one lookup of a NAME that an agent or a person wrote (`by_name`), and the guard that a call of `by_key` is not handed a Thread's `who`
//! (`fix137`, item i5).
//!
//! `by_key` takes a card's own words (its key, its program, its display name, its chip label, an alias) and nothing more: `omp 18.13.3` is no
//! key. What a Thread calls its agent is the `--name` of the line that began it or, with none, what the agent says in `initialize`, and that
//! carries a version (`omp 18.13.3`, `Claude Agent 0.99.0`). A lookup of that with `by_key` found no card, so omp's note about a model that has
//! no thinking levels never showed for a Thread begun without a `--name`. `by_name` is the ONE lookup for a name.

use super::*;

#[test]
fn a_name_with_a_version_or_a_suffix_finds_the_card_of_its_agent() {
    let wanted = [
        ("omp 18.13.3", Some(VendorId::Omp)),
        ("omp", Some(VendorId::Omp)),
        ("Claude Agent 0.99.0", Some(VendorId::Claude)),
        ("Claude Code", Some(VendorId::Claude)),
        ("Claude Code (ACP)", Some(VendorId::Claude)),
        ("Codex 0.43.0", Some(VendorId::Codex)),
        ("codex-acp", Some(VendorId::Codex)),
        ("Cursor Agent", Some(VendorId::Cursor)),
        ("OpenCode 1.2.3", Some(VendorId::OpenCode)),
        ("  Gemini CLI 0.9  ", Some(VendorId::Gemini)),
        ("pi", Some(VendorId::Pi)),
        ("", None),
        ("   ", None),
        ("A custom agent", None),
        ("Stand-in", None),
        ("Fake turn agent 1.2", None),
    ];
    for (name, want) in wanted {
        assert_eq!(by_name(name), want, "{name:?}");
    }
}

#[test]
fn every_card_is_found_by_each_of_the_names_it_is_called_by_and_by_those_names_with_a_version_after_them() {
    for &id in all() {
        let spec = id.spec();
        for name in [spec.key, spec.display_name, spec.chip_label, spec.tui_binary] {
            assert_eq!(by_name(name), Some(id), "{} by {name:?}", spec.key);
            assert_eq!(by_name(&name.to_ascii_uppercase()), Some(id), "{} by {:?}", spec.key, name.to_ascii_uppercase());
            assert_eq!(by_name(&format!("{name} 1.2.3")), Some(id), "{} by {name:?} and a version", spec.key);
        }
    }
}

#[test]
fn a_name_that_is_a_key_is_found_whole_before_it_is_cut_into_words() {
    // `by_key` is asked of the whole name first, so a name that is itself a card's word never goes by its first word alone.
    for &id in all() {
        let spec = id.spec();
        assert_eq!(by_name(spec.display_name), by_key(spec.display_name), "{}", spec.key);
    }
}

#[test]
fn the_old_lookup_found_nothing_for_a_name_that_carries_a_version_and_that_is_what_by_name_is_for() {
    for name in ["omp 18.13.3", "Claude Agent 0.99.0", "Codex 0.43.0"] {
        assert_eq!(by_key(name), None, "{name}: `by_key` takes a card's own word and that is none");
        assert!(by_name(name).is_some(), "{name}");
    }
}

// ---- the guard

/// The words that stand for a name an agent or a person wrote: a Thread's `who`, what a line `said`, a `title`. A card's own key is none of
/// these, and `by_key(who)` is the call that found nothing.
const NAMES: [&str; 3] = ["who", "said", "title"];

/// The lines of one file's text that call `by_key` with one of the `NAMES` in its argument (a longer name that ends in `by_key`, as
/// `sort_by_key`, is not a call of it, and a line of a comment is none).
fn calls_given_a_name(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (at, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        let mut from = 0;
        while let Some(place) = line[from..].find("by_key(") {
            let start = from + place;
            from = start + "by_key(".len();
            if line[..start].chars().next_back().is_some_and(|before| before.is_alphanumeric() || before == '_') {
                continue;
            }
            let mut depth = 1;
            let mut end = line.len();
            for (offset, c) in line[from..].char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            end = from + offset;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let argument = &line[from..end];
            // A field that is called `key` holds a card's own word whatever the thing that holds it is called (`said.key` of a line that an agent said).
            if argument.trim().ends_with(".key") {
                continue;
            }
            if argument.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|word| NAMES.contains(&word)) {
                found.push((at + 1, line.trim().to_string()));
            }
        }
    }
    found
}

#[test]
fn the_scan_for_a_call_given_a_name_sees_one_and_leaves_the_others() {
    let text = "\
let a = by_key(&chat.who);
let b = crate::vendors::by_key(&self.terminal.read(cx).chat()?.who)?;
let c = vendors::by_key(said).map(|vendor| vendor.spec().chip_label);
let d = by_key(title.trim());
let ok = by_name(who);
let sorted = rows.sort_by_key(|row| row.who.clone());
let key = by_key(spec.key);
// by_key(who) in a comment
let word = by_key(&lower).or_else(|| by_key(first_word));
let told = said.iter().filter_map(|said| crate::vendors::by_key(said.key));
";
    let lines: Vec<usize> = calls_given_a_name(text).iter().map(|found| found.0).collect();
    assert_eq!(lines, [1, 2, 3, 4], "a field called `key` is a card's word and is no name, whatever it is a field of");
}

/// A file of the program that is not a test: a test may call `by_key` with a name on purpose, to show what it does not find.
fn is_program(path: &str) -> bool {
    !(path.contains("tests.rs") || path.contains("/tests/") || path.contains("/window_tests/") || path.contains("_tests/"))
}

#[test]
fn no_call_of_by_key_in_the_program_is_given_a_threads_name() {
    let src = crate::testkit::tree::root().join("src");
    let mut files = Vec::new();
    crate::testkit::rs_files::walk(&src, &mut files);
    let core = crate::testkit::tree::root().join("core/src");
    crate::testkit::rs_files::walk(&core, &mut files);
    assert!(files.len() > 500, "the walk of src finds the program's files; it found {}", files.len());
    let mut wrong = Vec::new();
    for file in files {
        let path = file.to_string_lossy().replace('\\', "/");
        if !path.ends_with(".rs") || !is_program(&path) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        for (line, code) in calls_given_a_name(&text) {
            wrong.push(format!("{}:{line}: {code}", path.rsplit("/src/").next().unwrap_or(&path)));
        }
    }
    assert!(
        wrong.is_empty(),
        "`by_key` takes a card's own word; what an agent or a Thread calls itself carries a version and is looked up with `by_name`:\n{}",
        wrong.join("\n")
    );
}
