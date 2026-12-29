//! The guard against `allow(dead_code)` growing back.
//!
//! An item that only tests call belongs behind `#[cfg(test)]`; an item that only one build shape calls belongs behind
//! `#[cfg(feature = "gui")]` or `#[cfg(target_os = "...")]`; an item that nothing calls is deleted. Every remaining
//! `allow(dead_code)` in workspace sources must have a `// dead-allow: <reason>` comment line directly above it in the source file
//! explaining why it stays, and the total count across workspace sources is capped at `DEAD_CODE_CAP`. The budget only goes down.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Total `allow(dead_code)` attributes allowed across workspace sources. The budget only goes down.
const DEAD_CODE_CAP: usize = 1;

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

fn dead_allow_reason(line: &str) -> Option<&str> {
    let (_, comment) = line.split_once("//")?;
    let rest = comment.trim().strip_prefix("dead-allow:")?.trim();
    Some(rest)
}

/// Scans one file's text, returning `(count_of_allows, errors_for_missing_or_stale_markers)`.
fn scan_file(rel: &str, text: &str) -> (usize, Vec<String>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut count = 0usize;
    let mut used_markers = BTreeSet::new();
    let mut errors = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if is_dead_allow(line) {
            count += 1;
            let marker = if dead_allow_reason(line).is_some_and(|why| why.split_whitespace().count() >= 3) {
                Some(idx)
            } else if idx > 0 && dead_allow_reason(lines[idx - 1]).is_some_and(|why| why.split_whitespace().count() >= 3) {
                Some(idx - 1)
            } else {
                None
            };
            if let Some(m) = marker {
                used_markers.insert(m);
            } else {
                errors.push(format!(
                    "{rel}:{}: `{}` has no `// dead-allow: <reason>` (at least 3 words) on or directly above it",
                    idx + 1,
                    line.trim()
                ));
            }
        }
    }
    for (idx, line) in lines.iter().enumerate() {
        if let Some(why) = dead_allow_reason(line) {
            if why.split_whitespace().count() < 3 {
                errors.push(format!(
                    "{rel}:{}: `// dead-allow:` needs a reason of at least 3 words ({why:?})",
                    idx + 1
                ));
            } else if !used_markers.contains(&idx) {
                errors.push(format!(
                    "{rel}:{}: stale `// dead-allow:` marker on a line with no `allow(dead_code)` on or below it",
                    idx + 1
                ));
            }
        }
    }
    (count, errors)
}

fn check_counts(counts: &BTreeMap<String, usize>, mut errors: Vec<String>) -> Vec<String> {
    let total: usize = counts.values().sum();
    if total > DEAD_CODE_CAP {
        // The file and its count, so that whoever is over the cap sees where the allows are without searching for them.
        let each: Vec<String> = counts.iter().map(|(file, count)| format!("{file}: {count}")).collect();
        errors.push(format!(
            "found {total} `allow(dead_code)` line(s) across workspace sources ({}), allowed at most {DEAD_CODE_CAP} — delete dead items or gate with `#[cfg(test)]` / `#[cfg(feature = \"gui\")]`",
            each.join(", ")
        ));
    }
    errors
}

#[test]
fn no_new_dead_code_allows() {
    let root = crate::testkit::tree::root();
    let mut files = Vec::new();
    let mut dirs = vec![root.join("src"), root.join("core").join("src")];
    if let Ok(crates) = std::fs::read_dir(root.join("crates")) {
        dirs.extend(crates.flatten().map(|member| member.path().join("src")));
    }
    dirs.sort();
    dirs.push(root.join("testkit").join("src"));
    for dir in dirs {
        if dir.is_dir() {
            walk(&dir, &mut files);
        }
    }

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
    let tmp = std::env::temp_dir().join(format!("cursio_dead_rules_test_{}.rs", std::process::id()));
    fs::write(&tmp, "#[allow(dead_code)]\nfn missing_reason() {}\n").expect("write temp file");
    let text = fs::read_to_string(&tmp).expect("read temp file");
    let (count, errors) = scan_file("src/tmp.rs", &text);
    assert_eq!(count, 1);
    assert_eq!(errors.len(), 1, "unmarked allow(dead_code) on temporary file must fail: {errors:?}");

    fs::write(&tmp, "// dead-allow: kept for headless builds\n#[allow(dead_code)]\nfn with_reason() {}\n").expect("write temp file");
    let text = fs::read_to_string(&tmp).expect("read temp file");
    let (count, errors) = scan_file("src/tmp.rs", &text);
    assert_eq!(count, 1);
    assert!(errors.is_empty(), "marked allow(dead_code) on temporary file must pass: {errors:?}");

    fs::write(&tmp, "// dead-allow: stale marker without dead_code attribute\nfn active_fn() {}\n").expect("write temp file");
    let text = fs::read_to_string(&tmp).expect("read temp file");
    let _ = fs::remove_file(&tmp);
    let (count, errors) = scan_file("src/tmp.rs", &text);
    assert_eq!(count, 0);
    assert!(
        errors.iter().any(|e| e.contains("stale `// dead-allow:` marker")),
        "stale `// dead-allow:` marker on temporary file must fail: {errors:?}"
    );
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

    let (count_ok, uncommented_ok) = scan_file("src/foo.rs", "// dead-allow: kept for headless server builds\n#[allow(dead_code)]\nfn kept() {}\n");
    assert_eq!(count_ok, 1);
    assert!(uncommented_ok.is_empty());

    let mut counts = BTreeMap::new();
    counts.insert("src/main.rs".to_string(), 1);
    counts.insert("core/src/tsp_cards.rs".to_string(), 1);
    counts.insert("src/settings_ui.rs".to_string(), 3);
    counts.insert("src/foo.rs".to_string(), 1);
    let errors = check_counts(&counts, Vec::new());
    assert!(errors.iter().any(|e| e.contains("allowed at most")), "{errors:?}");
    let message = errors.iter().find(|e| e.contains("allowed at most")).expect("a count over the cap is said");
    for each in ["src/main.rs: 1", "src/tsp_cards.rs: 1", "src/settings_ui.rs: 3", "src/foo.rs: 1"] {
        assert!(message.contains(each), "the message names the count of each file ({each}): {message}");
    }
}
