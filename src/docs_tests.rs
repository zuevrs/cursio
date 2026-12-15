//! The documents (`README.md` and `docs/`) say what the command line has: every verb of `cursio --help` is in them, and every
//! `cursio VERB` they show in code is a verb of it. A verb added without a word in the documents, or a document that
//! teaches a verb that is gone, fails here. The documents are read from the repository at the time of the test.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod title_phrase_tests;
mod product_hunt_kit_tests;
mod claims_tests;
mod licence_tests;
mod own_licence_tests;
mod update_mark_tests;
mod update_by_hand_tests;
mod update_in_window_tests;
mod windows_pill_tests;
mod install_line_tests;
mod windows_page_tests;
mod budget_page_tests;
mod teaching_page_tests;
mod pc_page_tests;
mod windows_versions_tests;
mod remote_page_tests;
mod leftover_claims_tests;
mod shortcuts_page_tests;
mod notices_licences_tests;
mod reference_left_out_keys_tests;
mod settings_names_tests;

/// The verbs of the usage text: the word right after `cursio ` on the lines that begin a usage (flags such as `--list` are not
/// verbs, and neither is the first line, where `cursio` is followed by a gap and what it does).
fn verbs() -> BTreeSet<String> {
    crate::help()
        .lines()
        .filter_map(|line| line.strip_prefix("       cursio ").or_else(|| line.strip_prefix("usage: cursio ")))
        .filter(|rest| rest.starts_with(|ch: char| ch.is_ascii_lowercase()))
        .filter_map(|rest| rest.split_whitespace().next())
        .map(str::to_string)
        .collect()
}

fn root() -> PathBuf {
    crate::testkit::tree::root().to_path_buf()
}

/// The README and every file of `docs/`, with their paths.
fn documents() -> Vec<(PathBuf, String)> {
    let mut paths = vec![root().join("README.md")];
    if let Ok(entries) = std::fs::read_dir(root().join("docs")) {
        let mut found: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|ext| ext == "md")).collect();
        found.sort();
        paths.extend(found);
    }
    paths.into_iter().map(|path| { let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())); (path, text) }).collect()
}

/// What a document shows as code: the lines inside fences, and what is between backticks on the other lines.
fn code_of(text: &str) -> Vec<String> {
    let mut code = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if fenced {
            code.push(line.to_string());
        } else {
            code.extend(line.split('`').skip(1).step_by(2).map(str::to_string));
        }
    }
    code
}

/// The words that follow `cursio ` in a piece of code, where the word is a verb in the way of writing (lowercase letters and dashes).
fn after_cursio(code: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut rest = code;
    while let Some(at) = rest.find("cursio ") {
        let before_ok = rest[..at].chars().next_back().is_none_or(|ch| !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '/' || ch == '.'));
        rest = &rest[at + "cursio ".len()..];
        if !before_ok {
            continue;
        }
        let word: String = rest.chars().take_while(|ch| ch.is_ascii_lowercase() || *ch == '-').collect();
        if word.len() > 1 && !word.starts_with('-') {
            words.push(word);
        }
    }
    words
}

#[test]
fn every_verb_of_the_usage_is_in_the_documents() {
    let verbs = verbs();
    assert!(verbs.len() > 20, "the usage text has its verbs: {verbs:?}");
    let shown: BTreeSet<String> = documents().iter().flat_map(|(_, text)| code_of(text)).flat_map(|code| after_cursio(&code)).collect();
    let missing: Vec<&String> = verbs.iter().filter(|verb| !shown.contains(*verb)).collect();
    assert!(missing.is_empty(), "verbs of `cursio --help` that no document shows as `cursio VERB`: {missing:?}");
}

#[test]
fn every_verb_the_documents_show_is_in_the_usage() {
    let verbs = verbs();
    for (path, text) in documents() {
        for code in code_of(&text) {
            for word in after_cursio(&code) {
                assert!(verbs.contains(&word), "{} shows `cursio {word}`, which is not a verb of `cursio --help` (in: {code})", path.display());
            }
        }
    }
}

#[test]
fn the_pictures_the_documents_show_are_there_and_small() {
    for (path, text) in documents() {
        for (at, _) in text.match_indices("](") {
            let link: String = text[at + 2..].chars().take_while(|ch| *ch != ')').collect();
            if link.starts_with("http") || link.starts_with('#') || !link.starts_with("docs/img/") && !link.starts_with("img/") {
                continue;
            }
            let file = if link.starts_with("img/") { root().join("docs").join(&link) } else { root().join(&link) };
            let size = std::fs::metadata(&file).unwrap_or_else(|error| panic!("{} shows {link}, which is not there ({error})", path.display())).len();
            assert!(size < 400 * 1024, "{link} is {size} bytes: pictures are under 400 KB");
        }
    }
}

/// The text of the section that begins with the line `## HEADING`: from the line after it to the line before the next `## ` (or to the end).
fn section<'a>(text: &'a str, heading: &str) -> &'a str {
    let marker = format!("\n## {heading}\n");
    let from = text.find(&marker).unwrap_or_else(|| panic!("no section `## {heading}`")) + marker.len();
    let rest = &text[from..];
    &rest[..rest.find("\n## ").unwrap_or(rest.len())]
}

/// The guide's section `A Thread` is where a person reads what a Thread can do, and it said neither what `Ask on the side` is (a question asked
/// in a fork of the Thread's session, which adds nothing to the Thread) nor that a Thread goes on with another agent in its own pane under a quiet
/// `Continued with ...` divider. Both are in the app, in the changelog and in rows of the reference, and the landing page may say only what the
/// guide says (`fix278`, b1029).
#[test]
fn the_thread_section_of_the_guide_says_what_ask_on_the_side_is_and_that_a_thread_goes_on_with_another_agent() {
    let (_, guide) = documents().into_iter().find(|(path, _)| path.ends_with("docs/GUIDE.md")).expect("docs/GUIDE.md is one of the documents");
    let thread = section(&guide, "A Thread");
    let missing: Vec<&str> = ["Ask on the side", "Continued with"].into_iter().filter(|words| !thread.contains(*words)).collect();
    assert!(missing.is_empty(), "the section `A Thread` of docs/GUIDE.md lacks the words {missing:?}");
}

/// The guide's section `The window` is where a person reads what a new tab opens and what a split opens: a page of tiles where they choose what runs, and beside a Thread the same
/// page with that Thread's agent ringed (`design32_new_tab_start_page`), and the reference says the same of the `new_tab` key and of the two keys of a split.
#[test]
fn the_window_section_of_the_guide_says_that_a_new_tab_and_a_split_of_a_thread_open_the_page_of_tiles() {
    let (_, guide) = documents().into_iter().find(|(path, _)| path.ends_with("docs/GUIDE.md")).expect("docs/GUIDE.md is one of the documents");
    let window = section(&guide, "The window");
    let missing: Vec<&str> = ["a new tab is a page of tiles", "beside a Thread the new pane is the same page", "beside a Terminal the new pane is a Terminal"]
        .into_iter()
        .filter(|words| !window.contains(*words))
        .collect();
    assert!(missing.is_empty(), "the section `The window` of docs/GUIDE.md lacks the words {missing:?}");
    let (_, reference) = documents().into_iter().find(|(path, _)| path.ends_with("docs/REFERENCE.md")).expect("docs/REFERENCE.md is one of the documents");
    let lacking: Vec<&str> = ["| Split right (beside a Thread, the page of tiles) |", "| Split down (beside a Thread, the page of tiles) |", "the new pane of a split of a Thread is the same page"]
        .into_iter()
        .filter(|words| !reference.contains(*words))
        .collect();
    assert!(lacking.is_empty(), "docs/REFERENCE.md lacks the words {lacking:?}");
}

#[test]
fn the_links_between_the_documents_lead_to_files() {
    for (path, text) in documents() {
        for (at, _) in text.match_indices("](") {
            let link: String = text[at + 2..].chars().take_while(|ch| *ch != ')').collect();
            let target = link.split('#').next().unwrap_or("");
            if target.is_empty() || target.starts_with("http") {
                continue;
            }
            let base = path.parent().unwrap_or(Path::new("."));
            assert!(base.join(target).exists(), "{} links to {link}, which is not there", path.display());
        }
    }
}

/// The page of the agents has a section on hooks, and its heading names every agent whose card has hooks and no other: a card that is added with hooks is named there, and one with none is not.
/// Devin keeps its hooks in a file that Cursio does not make, so its bullet says where the file is and that Devin makes it itself.
#[test]
fn the_section_of_the_agents_page_on_hooks_names_every_agent_whose_card_has_hooks_and_says_where_devin_keeps_its_own() {
    let (_, page) = documents().into_iter().find(|(path, _)| path.ends_with("docs/agents.md")).expect("docs/agents.md is one of the documents");
    let page = page.replace("\r\n", "\n");
    let heading = page.lines().find_map(|line| line.strip_prefix("## Hooks: ")).expect("the section of docs/agents.md on hooks").trim();
    let named: Vec<&str> = heading.split(", ").collect();
    for vendor in crate::testkit::vendors::all() {
        let spec = vendor.spec();
        let has = spec.hooks.is_some();
        assert_eq!(named.contains(&spec.display_name), has, "{}: its card {} hooks, and the heading of the section on hooks says {named:?}", spec.display_name, if has { "has" } else { "has no" });
    }
    let hooks = section(&page, &format!("Hooks: {heading}"));
    let devin = hooks.lines().find(|line| line.starts_with("- Devin ")).expect("a bullet of the section on hooks that says where Devin keeps its hooks");
    for said in ["`config.json`", "first time it runs"] {
        assert!(devin.contains(said), "the bullet of Devin does not say {said}: {devin}");
    }
}
