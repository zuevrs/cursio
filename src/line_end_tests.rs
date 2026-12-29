//! The line ends of the source: LF, everywhere in `src/`.
//!
//! An editor on a PC may write CR LF at the end of a line, and git on a PC may turn LF into CR LF when it checks a file out. Either way the file is then
//! a whole-file change for the next person who edits it on a Mac, and a file with both kinds (a line added by one tool to a file of another) cannot be
//! read as a diff at all. The compiler does not mind (it reads CR LF as LF), so nothing else would ever say. `.gitattributes` makes git keep and give back
//! LF for every `.rs` file; this walks `src/` and fails on the first file that has a CR LF in it, with how many lines and where.
//!
//! The table of pardons is empty and stays so: a file that must keep a CR LF in its text writes it as `\r\n`, which is no line end.
//!
//! The file that says it, `.gitattributes`, says one more thing that tests hold: the lists of modules that a change adds a line to are merged by union, and a new entry of such a list never has its attribute on a line of its own (the last tests below).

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
    sources(&root.join("core/src"), &mut files);
    sources(&root.join("src"), &mut files);
    sources(&root.join("testkit/src"), &mut files);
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
    let names = ["README.md", "docs/GUIDE.md", ".github/workflows/windows.yml", "src/main.rs", "release/windows/cursio.cmd", "core/src/vendors/real_screens/codex-0.166.0_70x30.raw"];
    let Some(said) = attributes_of(&names, &["text", "eol"]) else { return };
    let value = |path: &str, attribute: &str| said.iter().find(|(name, asked, _)| name == path && asked == attribute).map(|(_, _, value)| value.as_str()).unwrap_or("(not said)");
    for page in ["README.md", "docs/GUIDE.md", ".github/workflows/windows.yml"] {
        assert_eq!((value(page, "text"), value(page, "eol")), ("auto", "lf"), "{page} is not given back with LF on a PC");
    }
    assert_eq!((value("src/main.rs", "text"), value("src/main.rs", "eol")), ("set", "lf"));
    assert_eq!(value("release/windows/cursio.cmd", "eol"), "unspecified", "a launcher of Windows keeps the line ends that the system gives a text file");
    assert_eq!(value("core/src/vendors/real_screens/codex-0.166.0_70x30.raw", "text"), "unset", "a recorded screen is bytes, and git never converts it");
}

/// The lists of modules that a change adds a line to: the lists of test modules (each is a file that holds a `mod` line for every file of tests beside it) and the list that the window's own module reads
/// the modules added to it from (`src/workspace/more_mods.in`, which `include!` reads at the top of `src/workspace.rs`). Two changes that each add a line next to the other's make git stop with a
/// conflict that is no conflict (neither touched the other's line) and cost a merge by hand, at every second landing of a busy day. With `merge=union` git keeps both sides of such a hunk. A union is
/// wrong for a hunk that EDITS one line on both sides (both new lines stay), which the compiler finds as a module that is declared twice, so only these plain lists are named. The lines are in the
/// tracked `.gitattributes` and not in one checkout's `.git/info/attributes`, so that a clone and every other checkout of the repository have them too: this reads the file, and not what git
/// says, because git also reads that private file and would answer the same with the tracked line gone; the last check asks git as well, for a later line that takes the rule away again.
const LISTS_OF_MODULES: [&str; 6] = [
    "src/chat_ui/window_tests/mod.rs",
    "src/chat_ui/tests/mod.rs",
    "src/settings_ui/tests/mod.rs",
    "src/settings_ui/window_tests/mod.rs",
    "core/src/acp/tests/mod.rs",
    "src/workspace/more_mods.in",
];

#[test]
fn the_lists_of_modules_that_changes_extend_are_merged_by_union_in_the_tracked_gitattributes() {
    let root = crate::testkit::tree::root().to_path_buf();
    let written = std::fs::read_to_string(root.join(".gitattributes")).expect(".gitattributes");
    let rules: Vec<&str> = written.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect();
    let mut faults = Vec::new();
    for list in LISTS_OF_MODULES {
        if !rules.contains(&format!("{list} merge=union").as_str()) {
            faults.push(format!(".gitattributes has no line `{list} merge=union`"));
        }
        if !root.join(list).is_file() {
            faults.push(format!("{list} is not a file any more: the line has to follow the list to its new place"));
        }
    }
    assert!(
        faults.is_empty(),
        "two changes that each add a `mod` line to one of the lists of modules conflict where they should not, unless .gitattributes says `merge=union` for the list:\n{}",
        faults.join("\n")
    );
    let Some(said) = attributes_of(&LISTS_OF_MODULES, &["merge"]) else { return };
    for list in LISTS_OF_MODULES {
        let merge = said.iter().find(|(name, asked, _)| name == list && asked == "merge").map(|(_, _, value)| value.as_str()).unwrap_or("(not said)");
        assert_eq!(merge, "union", "git does not merge {list} by union: a later line of .gitattributes takes the rule away");
    }
}

/// The places in `text` where an attribute stands on a line of its own and the next line that is not a comment is a `mod NAME;`: (the number of the attribute's line, from 1, the attribute, the module).
/// A union keeps a line that stands on both sides of a hunk ONCE, so two changes that each add `#[cfg(unix)]` over a `mod` of their own end with the attribute over one module only (the other
/// is compiled where it must not be, and git says nothing). With the attribute on the line of the `mod` there is nothing to lose.
fn attributes_over_a_mod(text: &str) -> Vec<(usize, String, String)> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if !(line.starts_with("#[") && line.ends_with(']')) {
            continue;
        }
        let next = lines[at + 1..].iter().find(|line| !line.is_empty() && !line.starts_with("//"));
        if let Some(module) = next.and_then(|next| next.strip_prefix("mod ")).and_then(|rest| rest.strip_suffix(';')) {
            found.push((at + 1, line.to_string(), module.trim().to_string()));
        }
    }
    found
}

/// The modules of the united lists whose attribute stands on a line of its own over the `mod`, as it did before the lists were united: (list, module). They stay as they are (nobody edits an entry that
/// two changes do not both add), and no row is added: a new entry is a plain `mod name;` or has its attribute on the SAME line. A row goes out when its module is gone or its attribute has moved up.
const ATTRIBUTE_ALONE: &[(&str, &str)] = &[
    ("src/chat_ui/window_tests/mod.rs", "ctrl_c_stops_on_windows"),
    ("src/chat_ui/window_tests/mod.rs", "scale_thread_view"),
    ("src/chat_ui/window_tests/mod.rs", "attach_window"),
    ("src/chat_ui/window_tests/mod.rs", "visual_html_live"),
    ("src/settings_ui/tests/mod.rs", "earlier_links"),
    ("src/settings_ui/window_tests/mod.rs", "agents_outdated_card"),
    ("core/src/acp/tests/mod.rs", "warm"),
    ("core/src/acp/tests/mod.rs", "drive"),
    ("core/src/acp/tests/mod.rs", "warm_fails"),
    ("core/src/acp/tests/mod.rs", "npx_first_start"),
    ("core/src/acp/tests/mod.rs", "kept_images_order"),
    ("core/src/acp/tests/mod.rs", "adapter_group"),
    ("core/src/acp/tests/mod.rs", "agent_commands"),
    ("core/src/acp/tests/mod.rs", "hostile_third_scribe"),
    ("core/src/acp/tests/mod.rs", "adapter_job"),
    ("core/src/acp/tests/mod.rs", "gemini_grok_standins"),
    ("core/src/acp/tests/mod.rs", "warm_look"),
];

/// The faults of one united list: an attribute that stands alone over a `mod` that no row of `pardons` names. `seen` marks the rows that were found.
fn alone_faults(list: &str, text: &str, pardons: &[(&str, &str)], seen: &mut [bool]) -> Vec<String> {
    let mut faults = Vec::new();
    for (at, attribute, module) in attributes_over_a_mod(text) {
        match pardons.iter().position(|(file, name)| *file == list && *name == module) {
            Some(row) => seen[row] = true,
            None => faults.push(format!("{list}:{at}: `{attribute}` stands on a line of its own over `mod {module};`: write `{attribute} mod {module};` on ONE line")),
        }
    }
    faults
}

#[test]
fn an_attribute_on_a_line_of_its_own_over_a_mod_is_found_and_a_one_line_entry_is_not() {
    let lines = "mod a;\n#[cfg(unix)]\nmod b;\n#[cfg(unix)] mod c;\n#[path = \"x.rs\"]\n// said above the module\n\nmod d;\n#[cfg(windows)]\nmod e {\n}\nmod f;\n";
    let found: Vec<(usize, String, String)> = vec![(2, "#[cfg(unix)]".into(), "b".into()), (5, "#[path = \"x.rs\"]".into(), "d".into())];
    assert_eq!(attributes_over_a_mod(lines), found, "a comment or a blank line between the two does not hide it");
    assert!(attributes_over_a_mod("#[cfg(unix)] mod c;\n    #[cfg(windows)] mod d;\nmod e;\n").is_empty());
    assert!(attributes_over_a_mod("").is_empty());
    assert!(attributes_over_a_mod("#[cfg(unix)]").is_empty(), "an attribute with nothing after it is not over a module");
}

#[test]
fn a_pair_that_the_table_does_not_name_is_a_fault_and_a_named_one_is_not() {
    let pardons = [("a/mod.rs", "old_one"), ("a/mod.rs", "gone_one")];
    let mut seen = vec![false; pardons.len()];
    let text = "mod plain;\n#[cfg(unix)]\nmod old_one;\n#[cfg(unix)]\nmod new_one;\n#[cfg(unix)] mod fine;\n";
    let faults = alone_faults("a/mod.rs", text, &pardons, &mut seen);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].starts_with("a/mod.rs:4: `#[cfg(unix)]` stands on a line of its own over `mod new_one;`"), "{}", faults[0]);
    assert_eq!(seen, [true, false], "the row of a module that was found is marked, the other is left for the table's own check");
    let mut other = vec![false; pardons.len()];
    assert_eq!(alone_faults("b/mod.rs", "#[cfg(unix)]\nmod old_one;\n", &pardons, &mut other).len(), 1, "a row names a module of ITS list");
}

#[test]
fn an_attribute_over_a_mod_of_a_united_list_is_one_of_those_that_stood_there_before() {
    let root = crate::testkit::tree::root().to_path_buf();
    let mut faults = Vec::new();
    let mut seen = vec![false; ATTRIBUTE_ALONE.len()];
    for list in LISTS_OF_MODULES {
        match std::fs::read_to_string(root.join(list)) {
            Ok(text) => faults.extend(alone_faults(list, &text, ATTRIBUTE_ALONE, &mut seen)),
            Err(why) => faults.push(format!("{list}: cannot be read ({why})")),
        }
    }
    for (row, (list, module)) in ATTRIBUTE_ALONE.iter().enumerate() {
        if !seen[row] {
            faults.push(format!("{list} has no `mod {module};` with an attribute on a line of its own any more: take the row out of ATTRIBUTE_ALONE"));
        }
    }
    assert!(
        faults.is_empty(),
        "a list that git merges by union loses an attribute that stands alone on a line that two changes both add (the line is kept once, for one of the two modules):\n{}",
        faults.join("\n")
    );
}

#[test]
fn the_window_reads_the_modules_that_are_added_to_it_from_the_united_list() {
    let root = crate::testkit::tree::root().to_path_buf();
    let window = std::fs::read_to_string(root.join("src/workspace.rs")).expect("src/workspace.rs");
    let at = window.lines().position(|line| line.trim() == "include!(\"workspace/more_mods.in\");");
    assert!(at.is_some(), "src/workspace.rs does not read `workspace/more_mods.in`: a module added to that list would never be compiled");
    let first_mod = window.lines().position(|line| line.starts_with("mod ")).expect("src/workspace.rs declares modules");
    assert!(at.is_some_and(|at| at < first_mod), "the `include!` comes after the long list of `mod` lines: it is at the top, where the modules that are added later meet it first");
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
