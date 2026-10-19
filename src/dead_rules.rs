//! The guard against `allow(dead_code)` growing back.
//!
//! An item that only tests call belongs behind `#[cfg(test)]`; an item that only one build shape calls belongs behind
//! `#[cfg(feature = "gui")]` or `#[cfg(target_os = "...")]`; an item that nothing calls is deleted. Every remaining
//! `allow(dead_code)` in `src/` must appear in `ALLOWED` with its count and reason, and must have a `//` comment line
//! directly above it in the source file explaining why it stays. The budget only goes down.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// `(file, allowed_count, reason)`. The budget only goes down.
const ALLOWED: &[(&str, usize, &str)] = &[
    ("src/main.rs", 1, "headless build omits the window modules, so shared items look unused without gui"),
    ("src/tsp_cards.rs", 1, "TSP is in progress, its pieces are wired as it grows"),
    ("src/settings_ui.rs", 3, "the words and ids of rows are read by the test that keeps the search table equal to the page"),
];

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

/// Whether `line` is a Rust attribute (`#[...]` or `#![...]`) that enables `allow(dead_code)`.
fn is_dead_allow(line: &str) -> bool {
    let code = line.split("//").next().unwrap_or(line).trim();
    (code.starts_with("#[") || code.starts_with("#!["))
        && code.ends_with(']')
        && code.contains("allow(")
        && code.contains("dead_code")
}

/// Scans one file's text, returning `(count_of_allows, errors_for_missing_reason_comments)`.
fn scan_file(rel: &str, text: &str) -> (usize, Vec<String>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut count = 0usize;
    let mut uncommented = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if is_dead_allow(line) {
            count += 1;
            let has_comment_above = idx > 0 && {
                let prev = lines[idx - 1].trim();
                prev.starts_with("//") && prev.len() > 2
            };
            if !has_comment_above {
                uncommented.push(format!(
                    "{rel}:{}: `{}` has no `//` reason comment on the line directly above it",
                    idx + 1,
                    line.trim()
                ));
            }
        }
    }
    (count, uncommented)
}

fn check_counts(counts: &BTreeMap<String, usize>, mut errors: Vec<String>) -> Vec<String> {
    let allowed: BTreeMap<&str, (usize, &str)> = ALLOWED.iter().map(|&(f, n, why)| (f, (n, why))).collect();
    for (file, &got) in counts {
        match allowed.get(file.as_str()) {
            None => errors.push(format!(
                "{file}: has {got} `allow(dead_code)` line(s), allowed 0 — delete dead items or gate with `#[cfg(test)]` / `#[cfg(feature = \"gui\")]`"
            )),
            Some(&(max, why)) if got > max => errors.push(format!(
                "{file}: has {got} `allow(dead_code)` line(s), allowed {max} ({why})"
            )),
            Some(&(max, _)) if got < max => errors.push(format!(
                "{file}: has {got} `allow(dead_code)` line(s), lower ALLOWED from {max} to {got}"
            )),
            Some(_) => {}
        }
    }
    for &(file, max, _) in ALLOWED {
        let got = counts.get(file).copied().unwrap_or(0);
        if got == 0 && max > 0 {
            errors.push(format!("{file}: has 0 `allow(dead_code)` lines, remove it from ALLOWED"));
        }
    }
    errors
}

#[test]
fn no_new_dead_code_allows() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    walk(&root.join("src"), &mut files);

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut errors: Vec<String> = Vec::new();

    for path in files {
        let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if rel == "src/dead_rules.rs" {
            continue;
        }
        let text = fs::read_to_string(&path).expect("read source file");
        let (count, uncommented) = scan_file(&rel, &text);
        errors.extend(uncommented);
        if count > 0 {
            counts.insert(rel, count);
        }
    }

    let errors = check_counts(&counts, errors);
    assert!(errors.is_empty(), "dead_code budget violations:\n  {}", errors.join("\n  "));
}

#[test]
fn every_row_of_the_table_has_a_reason_in_words_and_each_file_is_there_once() {
    let mut seen = BTreeSet::new();
    for &(file, most, why) in ALLOWED {
        assert!(most > 0, "{file}: a row that allows no line is taken out of the table");
        assert!(why.split_whitespace().count() >= 3, "{file}: say the reason in plain words ({why:?})");
        assert!(seen.insert(file), "{file} is in ALLOWED twice");
    }
}

#[test]
fn adding_an_allow_dead_code_or_dropping_its_reason_fails_the_guard() {
    assert!(is_dead_allow("#[allow(dead_code)]"));
    assert!(is_dead_allow("#![allow(dead_code)]"));
    assert!(is_dead_allow("#![cfg_attr(not(feature = \"gui\"), allow(dead_code))]"));
    assert!(is_dead_allow("    #[cfg_attr(not(test), allow(dead_code))] // trailing comment"));
    assert!(!is_dead_allow("// #[allow(dead_code)]"));
    assert!(!is_dead_allow("r#\"#[allow(dead_code)]"));
    assert!(!is_dead_allow("#[cfg(test)]\\n#[allow(dead_code)]\\nfn f() {}\";"));

    let (count, uncommented) = scan_file("src/foo.rs", "#[allow(dead_code)]\nfn dead() {}\n");
    assert_eq!(count, 1);
    assert_eq!(uncommented.len(), 1, "missing comment line above allow(dead_code) must fail");

    let (count_ok, uncommented_ok) = scan_file("src/foo.rs", "// Kept: reason.\n#[allow(dead_code)]\nfn kept() {}\n");
    assert_eq!(count_ok, 1);
    assert!(uncommented_ok.is_empty());

    let mut counts = BTreeMap::new();
    counts.insert("src/main.rs".to_string(), 1);
    counts.insert("src/tsp_cards.rs".to_string(), 1);
    counts.insert("src/foo.rs".to_string(), 1);
    let errors = check_counts(&counts, Vec::new());
    assert!(errors.iter().any(|e| e.contains("src/foo.rs") && e.contains("allowed 0")), "{errors:?}");
}
