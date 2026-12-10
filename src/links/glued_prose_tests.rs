//! A path that the words of a language written with no spaces stand against (`paths::written_around_without_prose`): a terminal shows an inline code of a Chinese, Japanese or
//! Korean answer with no backticks and no blanks, `请看src/main.rs文件`, and the run of path characters took the words along, so the file was never found. The words are taken off the ends
//! of the run, and only for what the disk does not have as it stands: a folder named in such a script is a file there first.

use super::paths::{self, Written};
use super::*;
use crate::lines::testing::{feed, terminal};
use crate::testkit::scratch::Scratch;
use alacritty_terminal::index::{Column, Line};

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

/// The path of the run round the character that `needle` begins, read plainly and read with the words of the script taken off its ends, each as the path and the line it names.
fn both(text: &str, needle: &str) -> (Option<String>, Option<String>) {
    let at = text.find(needle).map(|byte| text[..byte].chars().count()).expect("the needle is in the text");
    let line = chars(text);
    let place = |written: Option<Written>| written.map(|written| written.line.map_or(written.path.clone(), |number| format!("{}:{number}", written.path)));
    (place(paths::written_around(&line, at)), place(paths::written_around_without_prose(&line, at)))
}

fn at(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

#[test]
fn the_words_of_a_language_written_with_no_spaces_are_taken_off_the_ends_of_the_path_they_stand_against() {
    let some = |words: &str| Some(words.to_string());
    // (what the screen shows, a character of the path, the path as the run reads it, and the path with the words off)
    for (said, on, plain, trimmed) in [
        ("请看src/main.rs文件", "main", some("请看src/main.rs文件"), some("src/main.rs")),
        ("ソースsrc/a.rs参照", "a.rs", some("ソースsrc/a.rs参照"), some("src/a.rs")),
        ("확인src/b.rs파일", "b.rs", some("확인src/b.rs파일"), some("src/b.rs")),
        ("文件在/Users/me/p/a.rs里。", "Users", some("文件在/Users/me/p/a.rs里"), some("/Users/me/p/a.rs")),
        ("见README.md。", "README", some("见README.md"), some("README.md")),
        // The line after the path was never one while the words stood against it.
        ("修改了src/lib.rs:12行", "lib", None, some("src/lib.rs:12")),
        ("读Makefile:9行", "Makefile", None, some("Makefile:9")),
        // A path with no such words at its ends reads the same both ways, and so does a folder named in the script.
        ("src/main.rs", "main", some("src/main.rs"), some("src/main.rs")),
        ("项目/src/main.rs", "main", some("项目/src/main.rs"), some("/src/main.rs")),
    ] {
        assert_eq!(both(said, on), (plain, trimmed), "{said}");
    }
    // The character asked about is one of the words: there is no path under it.
    assert_eq!(both("请看src/main.rs文件", "看").1, None);
    assert_eq!(both("请看src/main.rs文件", "文").1, None);
}

#[test]
fn every_path_of_a_line_is_given_both_ways_and_the_words_of_the_script_never_come_before_the_path() {
    let found = |text: &str| paths::all_written(&chars(text)).into_iter().map(|written| written.path).collect::<Vec<_>>();
    assert_eq!(found("请看src/main.rs文件，再看a.rs"), ["请看src/main.rs文件", "src/main.rs", "再看a.rs", "a.rs"]);
    // Where nothing stands against the path there is one, as there was.
    assert_eq!(found("see src/main.rs and a.rs"), ["src/main.rs", "a.rs"]);
}

fn project(name: &str) -> Scratch {
    let scratch = Scratch::new(name);
    let root = scratch.create();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("项目/src")).unwrap();
    std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(root.join("项目/src/lib.rs"), "x\n").unwrap();
    scratch
}

#[test]
fn a_path_with_the_words_of_the_script_against_it_is_a_link_to_its_file_over_the_cells_of_the_path_alone() {
    let scratch = project("glued-prose-screen");
    let root = crate::os_fs::canonical(scratch.path()).unwrap();
    let mut term = terminal(60, 4);
    // A letter of these scripts is two cells wide: the path begins at the cell 4 and ends at the cell 14.
    feed(&mut term, "请看src/main.rs文件\r\n");
    let link = file_at(&term, at(0, 9), &root).expect("on the path");
    let file = link.file.clone().expect("a file");
    assert_eq!((file.path.as_path(), file.line, file.column), (root.join("src/main.rs").as_path(), None, None));
    assert_eq!((link.span.start, link.span.end), (at(0, 4), at(0, 14)), "the words are not under the link");
    for column in [4, 7, 14] {
        assert_eq!(file_at(&term, at(0, column), &root).as_ref(), Some(&link), "column {column}");
    }
    for column in [0, 1, 2, 3, 15, 16, 17, 18, 30] {
        assert!(file_at(&term, at(0, column), &root).is_none(), "column {column}");
    }
    // The line that follows it is a place in the file, and the words after the number are not part of it.
    let mut term = terminal(60, 4);
    feed(&mut term, "修改了src/main.rs:12行\r\n");
    let link = file_at(&term, at(0, 10), &root).expect("on the path");
    assert_eq!(link.file.as_ref().map(|file| (file.path.clone(), file.line)), Some((root.join("src/main.rs"), Some(12))));
    // A path that is there as it stands is the file that it names: the folder is called 项目 and its first letters are not words.
    let mut term = terminal(60, 4);
    feed(&mut term, "项目/src/lib.rs\r\n");
    let link = file_at(&term, at(0, 9), &root).expect("on the path");
    assert_eq!(link.file.as_ref().map(|file| file.path.clone()), Some(root.join("项目/src/lib.rs")));
    assert_eq!((link.span.start, link.span.end), (at(0, 0), at(0, 14)));
}

#[test]
fn quick_look_of_a_screen_names_the_file_that_a_line_of_words_and_a_path_holds_once() {
    let scratch = project("glued-prose-quicklook");
    let root = crate::os_fs::canonical(scratch.path()).unwrap();
    let lines = [chars("请看src/main.rs文件，再看src/main.rs"), chars("项目/src/lib.rs")];
    assert_eq!(crate::quicklook::found_in(&lines, Some(&root), Some(&root)), crate::quicklook::Seen::Files(vec![root.join("src/main.rs"), root.join("项目/src/lib.rs")]));
}
