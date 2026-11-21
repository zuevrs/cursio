//! The path of a file written in a program's output (`paths.rs`, `build100_g3` t6): where a path is told from the words round it, what it names on the
//! disk, and the link that `file_at` makes of it over the cells of a screen. The hostile ones are here too: a run that is far too long, an emoji or a
//! flag glued to a path, a number that does not fit a line, a path that climbs out of the project, a link that leads out, an address that ends in a
//! file's name, a folder and a file that is gone.

use super::paths::{self, Written};
use super::*;
use crate::lines::testing::{feed, terminal};
use crate::testkit::scratch::Scratch;
use alacritty_terminal::index::{Column, Line};

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

/// The path written round the character that `needle` begins, as the words and the place it names.
fn found(text: &str, needle: &str) -> Option<(String, Option<u32>, Option<u32>)> {
    let at = text.find(needle).map(|byte| text[..byte].chars().count()).expect("the needle is in the text");
    let line = chars(text);
    paths::written_around(&line, at).map(|written| (written.path, written.line, written.column))
}

fn is(path: &str, line: Option<u32>, column: Option<u32>) -> Option<(String, Option<u32>, Option<u32>)> {
    Some((path.to_string(), line, column))
}

#[test]
fn a_path_is_told_from_the_words_round_it_with_its_line_and_its_column() {
    assert_eq!(found("error in src/main.rs:12:5: oops", "main"), is("src/main.rs", Some(12), Some(5)));
    assert_eq!(found("  --> src/lib.rs:7:9", "lib"), is("src/lib.rs", Some(7), Some(9)));
    assert_eq!(found("    at run (src/app.js:10:5)", "app"), is("src/app.js", Some(10), Some(5)));
    assert_eq!(found("see ./a/b.rs and ../c.rs:3", "b.rs"), is("./a/b.rs", None, None));
    assert_eq!(found("see ./a/b.rs and ../c.rs:3", "c.rs"), is("../c.rs", Some(3), None));
    assert_eq!(found("at /home/me/p/x.py:3:9", "x.py"), is("/home/me/p/x.py", Some(3), Some(9)));
    assert_eq!(found("Makefile:9: *** missing separator", "Makefile"), is("Makefile", Some(9), None));
    assert_eq!(found("open README.md.", "README"), is("README.md", None, None), "the full stop of the sentence is not the path's");
    assert_eq!(found("Cargo.toml: not found", "Cargo"), is("Cargo.toml", None, None), "nor is the colon after it");
    assert_eq!(found("a.rs, b.rs", "b.rs"), is("b.rs", None, None), "a comma ends a path");
    assert_eq!(found("node_modules/@types/node/index.d.ts:1", "types"), is("node_modules/@types/node/index.d.ts", Some(1), None));
    assert_eq!(found("--config=etc/app.toml", "app"), is("etc/app.toml", None, None), "an option's own words are not the path's");
    assert_eq!(found("src/a.rs:0", "a.rs"), is("src/a.rs", Some(0), None), "line 0 is read, and the viewer ignores it");
}

#[test]
fn the_character_asked_about_has_to_be_on_the_path_and_the_whole_path_is_covered() {
    let text = chars("go to src/main.rs:12:5, then back");
    let written = paths::written_around(&text, 8).expect("inside");
    assert_eq!(
        written,
        Written { range: 6..22, path: "src/main.rs".to_string(), line: Some(12), column: Some(5) },
        "the :12:5 is under the underline too: {:?}",
        text[written.range.clone()].iter().collect::<String>()
    );
    for outside in [0, 2, 5, 22, 23, 28, 99] {
        assert!(paths::written_around(&text, outside).is_none(), "{outside} is not on the path");
    }
    assert!(paths::written_around(&[], 0).is_none());
}

#[test]
fn what_is_not_a_path_is_left_alone() {
    let none = |text: &str, needle: &str| assert_eq!(found(text, needle), None, "{text}");
    none("nothing here", "here");
    none("at 12:30 today", "12");
    none("https://example.com/a/page.html", "page");
    none("see mailto:me@example.com now", "example");
    none("std::vec::Vec", "vec");
    none("a lone / slash", "/");
    none("dots ... and ..", "..");
    none("src/", "src");
    none("version 1", "version");
}

#[test]
fn a_number_that_does_not_fit_a_line_is_a_part_of_the_name_and_a_line_is_not_taken_from_a_word() {
    // Eight digits are not a line, and the run, with its colon, is no file's name: nothing is offered. Seven are a line.
    assert_eq!(found("src/a.rs:12345678", "a.rs"), None);
    assert_eq!(found("src/a.rs:1234567", "a.rs"), is("src/a.rs", Some(1234567), None));
    assert_eq!(found("src/a.rs:x", "a.rs"), None);
    assert_eq!(found("src/a.rs:12:x", "a.rs"), None);
    assert_eq!(found("src/a.rs:12:5:7", "a.rs"), None, "a third number is not a place either");
}

#[test]
fn the_scan_reaches_as_far_as_a_path_can_and_not_a_character_further() {
    // A word of a million characters is not scanned for a path: the pointer on it finds nothing, at once.
    let long = format!("{}.rs", "a".repeat(paths::LONGEST * 4));
    assert!(paths::written_around(&chars(&long), 10).is_none());
    assert!(paths::written_around(&chars(&long), long.len() - 3).is_none());
    assert!(paths::written_around(&chars(&"/".repeat(100_000)), 50_000).is_none());
    // A path that is long but could be one (LONGEST each way from the middle) is read.
    let name = format!("{}/x.rs", "d".repeat(500));
    assert!(paths::written_around(&chars(&name), 250).is_some());
    // And a line of many short words is as cheap as one: only the run under the pointer is looked at.
    let many = "a.rs ".repeat(200_000);
    assert_eq!(paths::written_around(&chars(&many), 500_000).map(|written| written.path).as_deref(), Some("a.rs"));
}

#[test]
fn an_emoji_a_flag_or_a_letter_of_another_script_next_to_a_path_is_taken_whole_and_never_cut() {
    assert_eq!(found("\u{1f4c1}src/a.rs", "a.rs"), is("src/a.rs", None, None), "an emoji ends the path");
    assert_eq!(found("src/a.rs\u{1f1f7}\u{1f1fa}", "a.rs"), is("src/a.rs", None, None), "and so does a flag");
    assert_eq!(found("src/a.rs\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} done", "a.rs"), is("src/a.rs", None, None), "and a family of them");
    assert_eq!(found("see папка/файл.txt:4", "файл"), is("папка/файл.txt", Some(4), None), "a folder may be called anything");
    assert_eq!(found("see \u{645}\u{644}\u{641}/\u{627}.rs:2", ".rs"), is("\u{645}\u{644}\u{641}/\u{627}.rs", Some(2), None), "a right-to-left name is one path");
    assert_eq!(found("日本語/ファイル.rs:1", "ファイル"), is("日本語/ファイル.rs", Some(1), None));
    // The range is in characters of the text, so that it goes back to the cells whatever stands before it.
    let text = chars("\u{1f4c1} \u{65e5}\u{672c}.rs");
    let written = paths::written_around(&text, 4).expect("a path");
    assert_eq!(text[written.range.clone()].iter().collect::<String>(), "\u{65e5}\u{672c}.rs");
}

fn project(name: &str) -> Scratch {
    let scratch = Scratch::new(name);
    let root = scratch.create();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join("src/deep")).unwrap();
    std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(root.join("src/deep/inner.rs"), "x\n").unwrap();
    std::fs::write(root.join("Makefile"), "all:\n").unwrap();
    scratch
}

#[test]
fn a_path_is_looked_for_in_the_panes_folder_and_then_in_the_project_and_nowhere_else() {
    let scratch = project("paths-resolve");
    let root = crate::os_fs::canonical(scratch.path()).unwrap();
    let (src, deep) = (root.join("src"), root.join("src/deep"));
    let at = |written: &str, folder: &Path| paths::resolve(written, Some(folder), paths::project_of(folder).as_deref());

    assert_eq!(at("main.rs", &src), Some(src.join("main.rs")), "relative to the folder the program ran in");
    assert_eq!(at("src/main.rs", &src), Some(src.join("main.rs")), "and, failing that, to the project");
    assert_eq!(at("./main.rs", &src), Some(src.join("main.rs")));
    assert_eq!(at("../main.rs", &deep), Some(src.join("main.rs")), "a path that climbs, within the project");
    assert_eq!(at("inner.rs", &deep), Some(deep.join("inner.rs")));
    assert_eq!(at("Makefile", &deep), Some(root.join("Makefile")), "a file of the project's top, from a folder inside it");
    assert_eq!(at(&root.join("src/main.rs").display().to_string(), &deep), Some(src.join("main.rs")), "an absolute path inside the project is itself");
    // What is not there, or not a file.
    assert_eq!(at("nope.rs", &src), None);
    assert_eq!(at("deep", &src), None, "a folder is not opened as a file");
    assert_eq!(at("", &src), None);
    assert_eq!(at("src\0main.rs", &src), None);
    // What leaves the project.
    assert_eq!(at("../../../../../../../../etc/hosts", &deep), None);
    assert_eq!(at("/etc/hosts", &deep), None, "an absolute path that is not in the project");
    assert_eq!(at("~/main.rs", &src), None, "a ~ is not made a home folder");
    let outside = Scratch::new("paths-outside");
    std::fs::write(outside.create().join("secret.txt"), "x\n").unwrap();
    assert_eq!(at(&outside.path().join("secret.txt").display().to_string(), &src), None);
    // A link in the project that leads out is not followed out. (A link to a file asks Windows for a right that a person has not got by default; the folder that
    // leads out is `odd_names_tests`'s.)
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.path().join("secret.txt"), root.join("src/led-out.txt")).unwrap();
        assert_eq!(at("led-out.txt", &src), None, "by its words it is in the project, and it is not");
        // A link that leads to a file of the project is a file of it.
        std::os::unix::fs::symlink(root.join("src/main.rs"), root.join("src/again.rs")).unwrap();
        assert_eq!(at("again.rs", &src), Some(src.join("again.rs")));
    }
    // No project: only the folder itself, and nothing above it.
    let bare = Scratch::new("paths-bare");
    std::fs::write(bare.create().join("a.txt"), "x\n").unwrap();
    let bare_root = crate::os_fs::canonical(bare.path()).unwrap();
    assert_eq!(paths::resolve("a.txt", Some(&bare_root), None), Some(bare_root.join("a.txt")));
    assert_eq!(paths::resolve("../a.txt", Some(&bare_root), None), None);
    assert_eq!(paths::resolve("a.txt", None, None), None, "with no folder there is nowhere to look");
}

#[test]
fn the_project_is_the_nearest_folder_with_a_git_in_it_and_a_folder_in_none_has_no_project() {
    let scratch = project("paths-project");
    let root = crate::os_fs::canonical(scratch.path()).unwrap();
    assert_eq!(paths::project_of(&root.join("src/deep")), Some(root.clone()));
    assert_eq!(paths::project_of(&root), Some(root.clone()));
    // A worktree's `.git` is a file.
    let worktree = Scratch::new("paths-worktree");
    std::fs::write(worktree.create().join(".git"), "gitdir: /elsewhere\n").unwrap();
    let wt = crate::os_fs::canonical(worktree.path()).unwrap();
    assert_eq!(paths::project_of(&wt), Some(wt.clone()));
}

#[test]
fn a_program_that_is_the_way_to_another_computer_is_known_by_its_name() {
    for name in ["ssh", "/usr/bin/ssh", "mosh", "mosh-client", "et", "telnet", "sshpass", "autossh"] {
        assert!(paths::is_a_way_to_another_computer(name), "{name}");
    }
    for name in ["zsh", "cargo", "vim", "ssh-keygen", "sshd", "less", ""] {
        assert!(!paths::is_a_way_to_another_computer(name), "{name}");
    }
}

fn at(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

#[test]
fn a_path_on_the_screen_is_a_link_to_its_file_over_the_cells_of_the_path_and_its_line() {
    let scratch = project("paths-screen");
    let root = crate::os_fs::canonical(scratch.path()).unwrap();
    let mut term = terminal(60, 4);
    feed(&mut term, "error in src/main.rs:12:5 here\r\nand nope/missing.rs:3 there\r\n");
    let link = file_at(&term, at(0, 14), &root).expect("on the path");
    let file = link.file.clone().expect("a file");
    assert_eq!((file.path.as_path(), file.line, file.column), (root.join("src/main.rs").as_path(), Some(12), Some(5)));
    assert_eq!(link.uri, format!("{}:12", root.join("src").join("main.rs").display()), "where it goes is told before it is followed");
    assert_eq!((link.span.start, link.span.end), (at(0, 9), at(0, 24)), "the path and its :12:5 are the cells of the link");
    // Under any cell of it, and under none beside it.
    for column in [9, 15, 24] {
        assert_eq!(file_at(&term, at(0, column), &root).as_ref(), Some(&link), "column {column}");
    }
    for column in [0, 7, 8, 25, 26, 40] {
        assert!(file_at(&term, at(0, column), &root).is_none(), "column {column}");
    }
    // A path to a file that is not there is not a link: it is what the program wrote and no more.
    assert!(file_at(&term, at(1, 8), &root).is_none());
    // An address and a link the program marked are `link_at`'s, never `file_at`'s.
    let mut term = terminal(60, 3);
    feed(&mut term, "see https://example.com/src/main.rs:12 there\r\n");
    assert!(file_at(&term, at(0, 30), &root).is_none(), "an address that ends in a file's name is an address");
    assert_eq!(link_at(&term, at(0, 30)).map(|link| link.uri), Some("https://example.com/src/main.rs:12".to_string()));
    assert!(link_at(&term, at(0, 30)).is_some_and(|link| link.file.is_none()));
}

#[test]
fn a_path_that_wrapped_is_one_link_from_either_row_and_a_screen_with_nothing_on_it_has_none() {
    let scratch = project("paths-wrap");
    let root = crate::os_fs::canonical(scratch.path()).unwrap();
    let mut term = terminal(8, 4);
    feed(&mut term, "src/deep/inner.rs:2\r\n");
    let first = file_at(&term, at(0, 3), &root).expect("on the first row");
    let second = file_at(&term, at(1, 3), &root).expect("on the second");
    assert_eq!(first, second);
    assert_eq!(first.file.as_ref().map(|file| (file.path.clone(), file.line)), Some((root.join("src/deep/inner.rs"), Some(2))));
    assert_eq!(first.span.start, at(0, 0));
    // Not on the third row, which has nothing, and not outside the screen.
    assert!(file_at(&term, at(3, 0), &root).is_none());
    assert!(file_at(&term, at(9, 0), &root).is_none());
    assert!(file_at(&term, at(0, 99), &root).is_none());
}

#[test]
fn a_line_of_a_million_characters_is_read_once_and_has_no_path_in_it() {
    let scratch = project("paths-long");
    let root = crate::os_fs::canonical(scratch.path()).unwrap();
    let mut term = terminal(200, 10);
    feed(&mut term, &format!("{}\r\n", "x".repeat(50_000)));
    let began = std::time::Instant::now();
    assert!(file_at(&term, at(2, 5), &root).is_none());
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(2)), "{:?}", began.elapsed());
}
