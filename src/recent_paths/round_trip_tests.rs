//! What is typed into a pane for a path, and what the list reads back from the line once it has been run. Nothing is run here: the line is made as each shell of this system is typed into (`os_shell::Typed`), put
//! in the record of a run as it is, and read by `recent`, on a disk that has the one path that was typed for and no other, so that a word that is read as another place, or as none, is told apart from one that is read right.

use super::*;
use crate::os_shell::{Typed, form_of};
use crate::testkit::whole;

/// The shells whose lines this system reads right: on a Unix those of the family of `sh`; on Windows, where a backslash is a letter of a path and not a quote, PowerShell (7 and 5.1) and `cmd`.
fn forms() -> Vec<(&'static str, &'static dyn Typed)> {
    let shells: &[&str] = if cfg!(windows) { &["pwsh", "powershell.exe", "cmd"] } else { &["zsh", "/bin/bash"] };
    shells.iter().map(|shell| (*shell, form_of(Path::new(shell)))).collect()
}

/// Names that a disk of Windows and of a Unix can have, the ordinary ones first and then those that a shell reads in its own way: a blank, an apostrophe of either kind, a sign that the shell expands, a sign of a pattern, a
/// sign of a second command, a letter that is not ASCII.
const NAMES: &[&str] = &[
    "plain.md",
    "My Docs.md",
    "two  spaces.md",
    " leading space.md",
    "it's.md",
    "O'Brien's 'notes'.md",
    "''.md",
    "John\u{2019}s Report.docx",
    "\u{2018}quoted\u{2019}.md",
    "low\u{201a}high\u{201b}.md",
    "\u{2019}\u{2019}.md",
    "posts.$postId.tsx",
    "$Recycle.Bin",
    "a$b.md",
    "${x}.md",
    "$(x).md",
    "back`tick.md",
    "(paren) [bracket] {brace}.md",
    "semi;colon & amp.md",
    "100%.md",
    "50% off!.md",
    "a^b,c=d.md",
    "@at #hash ~tilde.md",
    "-dash.md",
    "caf\u{e9}.md",
    "\u{65e5}\u{672c}\u{8a9e}.md",
    "emoji \u{1f4c1}.md",
];

/// Names that only a Unix can have.
const UNIX_NAMES: &[&str] = &["a*b.md", "a?b.md", "a|b.md", "a<b>.md", "say \"hi\".md", "back\\slash.md", "colon:name.md", "trailing space "];

fn names() -> Vec<&'static str> {
    let mut all = NAMES.to_vec();
    if cfg!(unix) {
        all.extend_from_slice(UNIX_NAMES);
    }
    all
}

/// The lines that a path is put in: after a program, among the words of two commands, and after the sign of an option.
const SHAPES: [&str; 3] = ["vim {}", "git add -- {} && git commit", "tool --out={}"];

/// Whether the list is to read back what `shell` is typed for `name`. `cmd` has no quote but `"`, between which a POSIX shell and PowerShell expand a `$` and a backtick, and a line does not say which shell ran it:
/// such a word is left out, as a place that those two did not name is not listed, so the names that have one are not tried for `cmd`.
fn read_for(shell: &str, name: &str) -> bool {
    shell != "cmd" || !name.contains(['$', '`'])
}

/// What the list says of a line that was run in a folder that is not on the disk, when the disk has `there` and nothing else.
fn read_back(line: &str, there: &Path) -> Vec<PathBuf> {
    let runs = [Run { at: 1, folder: whole("/elsewhere"), line: line.to_string(), exit: Some(0) }];
    recent(&Sources { panes: &[], runs: &runs, home: None }, &|path| path == there)
}

fn folder() -> PathBuf {
    PathBuf::from(whole("/w/dir with space"))
}

#[test]
fn what_each_shell_is_typed_for_a_name_is_read_by_the_words_of_the_list_as_that_one_word() {
    let mut wrong = Vec::new();
    for (shell, form) in forms() {
        for name in names() {
            let path = folder().join(name);
            let said = path.to_string_lossy();
            let Some(text) = form.quote(&said) else {
                wrong.push(format!("{shell}: {name:?} has no spelling"));
                continue;
            };
            let words = words_as(&format!("vim {text}"), !cfg!(windows));
            if words != ["vim", &*said] {
                wrong.push(format!("{shell}: {text} is read as the words {words:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of the spellings are not read back:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn what_each_shell_is_typed_for_a_name_is_read_back_by_the_list_as_that_path_in_every_line_that_it_stands_in() {
    let mut wrong = Vec::new();
    for (shell, form) in forms() {
        for name in names() {
            let path = folder().join(name);
            let Some(text) = form.quote(&path.to_string_lossy()) else { continue };
            if !read_for(shell, name) {
                continue;
            }
            for shape in SHAPES {
                let line = shape.replace("{}", &text);
                let found = read_back(&line, &path);
                if found != [path.clone()] {
                    wrong.push(format!("{shell}: {line} is read as {found:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} lines are not read back:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_line_that_goes_into_a_folder_is_read_back_as_that_folder_and_as_no_other_place() {
    let mut wrong = Vec::new();
    for (shell, form) in forms() {
        for name in names() {
            let path = folder().join(name);
            let Some(text) = form.quote(&path.to_string_lossy()) else { continue };
            if !read_for(shell, name) {
                continue;
            }
            let line = form.enter(&text);
            let found = read_back(&line, &path);
            if found != [path.clone()] {
                wrong.push(format!("{shell}: {line} is read as {found:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} lines are not read back:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn an_ordinary_path_is_typed_as_it_is_and_one_with_a_blank_or_an_apostrophe_is_held_by_quotes_as_one_word() {
    let folder = PathBuf::from(whole("/w/dir"));
    for (shell, form) in forms() {
        let plain = folder.join("plain.md");
        assert_eq!(form.quote(&plain.to_string_lossy()).as_deref(), Some(&*plain.to_string_lossy()), "{shell}: a plain path is typed as it is");
        for name in ["My Docs.md", "it's.md"] {
            let path = folder.join(name);
            let said = path.to_string_lossy();
            let typed = form.quote(&said).unwrap();
            assert_ne!(typed, said, "{shell}: {name:?} is held by quotes");
            assert_eq!(words_as(&typed, !cfg!(windows)), [&*said], "{shell}: {name:?} is one word");
        }
    }
}

/// Names that have a backslash or an apostrophe at an end or twice, where the quoting of a POSIX shell takes the most care.
const AWKWARD_NAMES: &[&str] = &["a\\", "\\", "a\\'b", "x\\\\y", "tail\\ ", "'", "\\'", "'\\"];

#[test]
fn what_a_posix_shell_is_typed_for_a_name_is_read_by_the_reading_of_a_unix_shell_as_that_word_on_whatever_system_the_test_runs() {
    // Both the quoting of a shell (`form_of`) and the reading of a line are pure, so Windows does here what a Mac does: the path is written as a Unix writes it, and the line is read as a Unix shell reads it.
    let posix = form_of(Path::new("zsh"));
    let mut wrong = Vec::new();
    for name in NAMES.iter().chain(UNIX_NAMES).chain(AWKWARD_NAMES) {
        let text = format!("/w/dir with space/{name}");
        let Some(quoted) = posix.quote(&text) else {
            wrong.push(format!("{name:?} has no spelling"));
            continue;
        };
        let want_option = format!("--out={text}");
        for (line, at, want) in [
            (format!("vim {quoted}"), 1, &text),
            (format!("git add -- {quoted} && git commit"), 3, &text),
            (format!("tool --out={quoted}"), 1, &want_option),
            (posix.enter(&quoted), 1, &text),
        ] {
            let words = words_marked(&line, true);
            match words.get(at) {
                None => wrong.push(format!("{line}: has no word {at}")),
                Some(word) if word.text != *want => wrong.push(format!("{line}: the word is {:?}, and not {want:?}", word.text)),
                Some(word) if word.text.contains(word.marks) => wrong.push(format!("{line}: the word is held by quotes and still has the marks {:?} in it", word.marks)),
                Some(_) => {}
            }
        }
    }
    assert!(wrong.is_empty(), "{} lines are not read back:\n{}", wrong.len(), wrong.join("\n"));
}
