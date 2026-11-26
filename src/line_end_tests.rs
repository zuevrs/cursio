//! The line ends of the source: LF, everywhere in `src/`.
//!
//! An editor on a PC may write CR LF at the end of a line, and git on a PC may turn LF into CR LF when it checks a file out. Either way the file is then
//! a whole-file change for the next person who edits it on a Mac, and a file with both kinds (a line added by one tool to a file of another) cannot be
//! read as a diff at all. The compiler does not mind (it reads CR LF as LF), so nothing else would ever say. `.gitattributes` makes git keep and give back
//! LF for every `.rs` file; this walks `src/` and fails on the first file that has a CR LF in it, with how many lines and where.
//!
//! The table of pardons is empty and stays so: a file that must keep a CR LF in its text writes it as `\r\n`, which is no line end.
//!
//! The file that says it, `.gitattributes`, says one more thing that a test holds: the four lists of test modules are merged by union (the last test below).

use std::path::{Path, PathBuf};

/// The files of `src/` that may have CR LF line ends, as (path from the root of the package, why). None: a row would only say that a file is not mended yet.
const PARDONS: &[(&str, &str)] = &[];

/// Every `.rs` file under `dir`, in the order of their names.
fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            found.push(path);
        }
    }
}

/// The lines of `bytes` that end with CR LF, as line numbers (from 1).
fn crlf_lines(bytes: &[u8]) -> Vec<usize> {
    bytes.split(|byte| *byte == b'\n').enumerate().filter(|(_, line)| line.ends_with(b"\r")).map(|(at, _)| at + 1).collect()
}

#[test]
fn a_line_that_ends_in_cr_and_lf_is_found_with_its_number_and_a_bare_cr_or_a_lone_lf_is_not() {
    assert_eq!(crlf_lines(b"a\r\nb\nc\r\n"), [1, 3]);
    assert_eq!(crlf_lines(b"a\nb\n"), Vec::<usize>::new());
    assert_eq!(crlf_lines(b""), Vec::<usize>::new());
    assert_eq!(crlf_lines(b"a\r\n"), [1], "the last line's end is a line end too");
    assert_eq!(crlf_lines(b"a\rb\n"), Vec::<usize>::new(), "a CR in the middle of a line is no line end");
}

#[test]
fn no_file_of_the_source_has_a_line_that_ends_in_cr_and_lf() {
    let root = crate::testkit::tree::root().to_path_buf();
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    assert!(files.len() > 1000, "the walk of src/ found {} files: it is not looking where the source is", files.len());
    let mut faults = Vec::new();
    let mut pardoned = vec![false; PARDONS.len()];
    for path in &files {
        let name = path.strip_prefix(&root).unwrap_or(path).to_string_lossy().replace('\\', "/");
        let Ok(bytes) = std::fs::read(path) else { continue };
        let lines = crlf_lines(&bytes);
        if lines.is_empty() {
            continue;
        }
        match PARDONS.iter().position(|(pardon, _)| *pardon == name) {
            Some(row) => pardoned[row] = true,
            None => {
                let shown: Vec<String> = lines.iter().take(5).map(usize::to_string).collect();
                let more = if lines.len() > shown.len() { ", ..." } else { "" };
                faults.push(format!("{name}: {} of {} lines end in CR LF (line {}{more})", lines.len(), bytes.iter().filter(|byte| **byte == b'\n').count(), shown.join(", ")));
            }
        }
    }
    for (row, (name, why)) in PARDONS.iter().enumerate() {
        if !pardoned[row] {
            faults.push(format!("{name} is pardoned ({why}) and has no CR LF: take the row out"));
        }
    }
    assert!(
        faults.is_empty(),
        "a source file is written with LF line ends (`.gitattributes` says so for git; `git config core.autocrlf input` keeps an editor's CR LF out of a commit):\n{}",
        faults.join("\n")
    );
}

/// What git says of each attribute in `names`, as (path, attribute, value) in the order it was asked: `None`, after a line that says why, where git cannot say.
fn attributes_of(names: &[&str], attributes: &[&str]) -> Option<Vec<(String, String, String)>> {
    let Some(binary) = crate::disk::git() else {
        println!("SKIPPED: git is not here");
        return None;
    };
    let root = crate::testkit::tree::root().to_path_buf();
    let mut command = std::process::Command::new(binary);
    crate::testkit::git::hermetic(&mut command);
    let Ok(ran) = command.arg("-C").arg(&root).arg("check-attr").args(attributes).arg("--").args(names).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE").output() else {
        println!("SKIPPED: git could not be started in {}", root.display());
        return None;
    };
    if !ran.status.success() {
        println!("SKIPPED: git could not read the attributes of {}", root.display());
        return None;
    }
    let said = String::from_utf8_lossy(&ran.stdout).lines().filter_map(|line| {
        let (rest, value) = line.rsplit_once(": ")?;
        let (path, attribute) = rest.rsplit_once(": ")?;
        Some((path.to_string(), attribute.to_string(), value.to_string()))
    }).collect();
    Some(said)
}

/// b2733: the pages, the workflows, the templates and the recorded wires that tests read are given back with LF on a PC as on a Mac. A checkout on Windows with `core.autocrlf=true` (what
/// Git for Windows asks for first) made every text file that had no `eol` of its own CR LF, and 33 tests that read a page, a workflow, a plist, a wire or a skill's text failed on it, as they
/// do not on a Mac; `*.rs` alone had the rule. The launchers (`.cmd`) are batch files that `cmd.exe` reads line by line, so they keep what the system gives a text file, and the recorded
/// screens (`.raw`) are bytes that git never converts.
#[test]
fn the_pages_and_the_scripts_are_given_back_with_lf_as_the_source_is_and_the_recorded_screens_and_launchers_are_not() {
    let root = crate::testkit::tree::root().to_path_buf();
    let written = std::fs::read_to_string(root.join(".gitattributes")).expect(".gitattributes");
    let rules: Vec<&str> = written.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect();
    let place = |rule: &str| rules.iter().position(|line| *line == rule).unwrap_or_else(|| panic!(".gitattributes has no line `{rule}`: {rules:?}"));
    let general = place("* text=auto eol=lf");
    for exception in ["*.rs text eol=lf", "*.raw binary", "*.cmd !eol"] {
        assert!(general < place(exception), "`{exception}` comes before `* text=auto eol=lf` in .gitattributes, and a later line is the one that holds");
    }
    let names = ["README.md", "docs/GUIDE.md", ".github/workflows/windows.yml", "src/main.rs", "release/windows/cursio.cmd", "src/vendors/real_screens/codex-0.166.0_70x30.raw"];
    let Some(said) = attributes_of(&names, &["text", "eol"]) else { return };
    let value = |path: &str, attribute: &str| said.iter().find(|(name, asked, _)| name == path && asked == attribute).map(|(_, _, value)| value.as_str()).unwrap_or("(not said)");
    for page in ["README.md", "docs/GUIDE.md", ".github/workflows/windows.yml"] {
        assert_eq!((value(page, "text"), value(page, "eol")), ("auto", "lf"), "{page} is not given back with LF on a PC");
    }
    assert_eq!((value("src/main.rs", "text"), value("src/main.rs", "eol")), ("set", "lf"));
    assert_eq!(value("release/windows/cursio.cmd", "eol"), "unspecified", "a launcher of Windows keeps the line ends that the system gives a text file");
    assert_eq!(value("src/vendors/real_screens/codex-0.166.0_70x30.raw", "text"), "unset", "a recorded screen is bytes, and git never converts it");
}

/// The four lists of test modules: each is a file that holds a `mod` line for every file of tests beside it. Two changes that each add a line next to the other's make git stop with a conflict
/// that is no conflict (neither touched the other's line) and cost a merge by hand, at every second landing of a busy day. With `merge=union` git keeps both sides of such a hunk. A union is
/// wrong for a hunk that EDITS one line on both sides (both new lines stay), which the compiler finds as a module that is declared twice, so only these plain lists are named. The lines are in the
/// tracked `.gitattributes` and not in one checkout's `.git/info/attributes`, so that a clone and every other checkout of the repository have them too: this reads the file, and not what git
/// says, because git also reads that private file and would answer the same with the tracked line gone.
const LISTS_OF_TEST_MODULES: [&str; 4] =
    ["src/chat_ui/window_tests/mod.rs", "src/chat_ui/tests/mod.rs", "src/settings_ui/tests/mod.rs", "src/settings_ui/window_tests/mod.rs"];

#[test]
fn the_four_lists_of_test_modules_are_merged_by_union_in_the_tracked_gitattributes() {
    let root = crate::testkit::tree::root().to_path_buf();
    let written = std::fs::read_to_string(root.join(".gitattributes")).expect(".gitattributes");
    let rules: Vec<&str> = written.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect();
    let mut faults = Vec::new();
    for list in LISTS_OF_TEST_MODULES {
        if !rules.contains(&format!("{list} merge=union").as_str()) {
            faults.push(format!(".gitattributes has no line `{list} merge=union`"));
        }
        if !root.join(list).is_file() {
            faults.push(format!("{list} is not a file any more: the line has to follow the list to its new place"));
        }
    }
    assert!(
        faults.is_empty(),
        "two changes that each add a `mod` line to one of the lists of test modules conflict where they should not, unless .gitattributes says `merge=union` for the list:\n{}",
        faults.join("\n")
    );
}

/// b3198: the Russian words are ONE file that nearly every pack adds rows to at the same place, so two changes that each add a row there stopped at a conflict that is none (six i18n packs stood
/// still on it on 2026-11-22, and each landing after the first had to be merged by hand). With `merge=union` git keeps the rows of both sides; a row with the same English text on both sides stays
/// twice and the loader reads it as one. Like the four lists above, this reads the tracked `.gitattributes`, so that a clone has the line too, and then asks git, which finds a later line that
/// takes the rule away again (`i18n/ru.tsv -merge`, `*.tsv merge=text`).
#[test]
fn the_table_of_russian_words_is_merged_by_union_in_the_tracked_gitattributes() {
    let root = crate::testkit::tree::root().to_path_buf();
    let written = std::fs::read_to_string(root.join(".gitattributes")).expect(".gitattributes");
    let rules: Vec<&str> = written.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect();
    assert!(rules.contains(&"i18n/ru.tsv merge=union"), ".gitattributes has no line `i18n/ru.tsv merge=union`: two packs that each add a Russian row conflict where they should not");
    assert!(root.join("i18n/ru.tsv").is_file(), "i18n/ru.tsv is not a file any more: the line has to follow the table to its new place (and `src/i18n.rs` reads it there)");
    let Some(said) = attributes_of(&["i18n/ru.tsv"], &["merge"]) else { return };
    let merge = said.iter().find(|(name, asked, _)| name == "i18n/ru.tsv" && asked == "merge").map(|(_, _, value)| value.as_str()).unwrap_or("(not said)");
    assert_eq!(merge, "union", "git does not merge i18n/ru.tsv by union: a later line of .gitattributes takes the rule away");
}
