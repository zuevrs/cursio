//! The text of the files in the one search (b1620, his A994): the words typed after `%` are looked for in the files of the project once they have rested; the
//! lines come under the file that says them, the list says what it is doing while the files are read and when no file says the words, and the prefix is in
//! the help and has no chip. A window of GPUI's test platform holds the one search over a project that a test made; nothing real is run.

use crate::palette::{Go, Palette, Sources, TextIn};
use crate::testkit::scratch::Scratch;
use crate::theme::{Appearance, Theme};
use crate::workspace::popover_kit::{drawn, window};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A project of a Rust file that says `needle` on two lines, a note that says it on one, and a file that does not say it.
fn project(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/lib.rs"), "fn first() {}\nlet needle = 1;\nfn last() {}\nNeedle again\n").unwrap();
    std::fs::write(root.join("README.md"), "the needle is here\n").unwrap();
    std::fs::write(root.join("other.txt"), "nothing to see\n").unwrap();
    (scratch, root)
}

/// The one search over the project with `query` typed, before the words have rested.
fn open(cx: &mut TestAppContext, root: &Path, query: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Palette>) {
    let root = root.to_path_buf();
    let query = query.to_string();
    window(cx, move |window, cx| {
        let sources = Sources { root: Some(root.clone()), text_in: Some(TextIn { root, far: None }), ..Sources::default() };
        Palette::new(Go { entries: Vec::new(), sources, recent: Vec::new(), query, mono: "Menlo".into() }, Theme::new(Appearance::Dark), window, cx)
    })
}

/// The words have rested and the files were read.
fn rested(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
}

fn told(cx: &mut TestAppContext, view: &Entity<Palette>) -> String {
    view.read_with(cx, |palette, cx| palette.describe(cx))
}

#[gpui_kit::test]
fn the_lines_that_say_the_words_come_under_their_file_once_the_words_have_rested(cx: &mut TestAppContext) {
    let (_keep, root) = project("palette-text-rows");
    let (_guard, handle, view) = open(cx, &root, "%needle");
    // The files are not read for a word that has just been typed: the list says they are being looked through.
    let before = told(cx, &view);
    assert!(before.contains("narrowed: Text in files\n") && before.contains("nothing: Looking through the files\u{2026}\n"), "{before}");
    assert!(before.starts_with("palette: everything, query \"%needle\", 0 results\n"), "{before}");

    rested(cx);
    let after = told(cx, &view);
    assert!(after.starts_with("palette: everything, query \"%needle\", 5 results\n"), "{after}");
    // What a row says at its right is what the dump says of it: a file its folder and how many of its lines, a line its number.
    let rows = "  > README.md  [1 line]\n    the needle is here  [1]\n    lib.rs  [src, 2 lines]\n    let needle = 1;  [2]\n    Needle again  [4]\n";
    assert!(after.contains(rows), "a file, and the lines under it that say the words, in the order of the paths:\n{after}");
    assert!(!after.contains("other.txt") && !after.contains("== "), "a file that says nothing has no row, and a narrowed list is flat:\n{after}");
    assert!(!after.contains("nothing:"), "{after}");
    // The rows are named for scripts: the files and the lines each counted by themselves.
    let names = drawn(cx, handle, "palette-");
    for wanted in ["palette-text-0", "palette-text-1", "palette-line-0", "palette-line-1", "palette-line-2"] {
        assert!(names.iter().any(|name| name == wanted), "{wanted}: {names:?}");
    }
}

#[gpui_kit::test]
fn the_foot_of_a_found_line_says_that_return_opens_the_file(cx: &mut TestAppContext) {
    let (_keep, root) = project("palette-text-foot");
    let (_guard, handle, _view) = open(cx, &root, "%needle");
    rested(cx);
    let names = drawn(cx, handle, "palette-");
    for wanted in ["palette-foot-open-the-file", "palette-foot-copy", "palette-foot-close"] {
        assert!(names.iter().any(|name| name == wanted), "{wanted}: {names:?}");
    }
}

#[gpui_kit::test]
fn words_that_no_file_says_are_told_and_a_short_one_is_not_looked_for(cx: &mut TestAppContext) {
    let (_keep, root) = project("palette-text-none");
    {
        let (_guard, _handle, view) = open(cx, &root, "%zzzzzz");
        rested(cx);
        let said = told(cx, &view);
        assert!(said.contains("narrowed: Text in files\n") && said.contains("nothing: No file says these words\n"), "{said}");
        assert!(said.starts_with("palette: everything, query \"%zzzzzz\", 0 results\n"), "{said}");
    }
    {
        // One letter is what almost every line has: it is not looked for, and the list says what to type.
        let (_guard, _handle, view) = open(cx, &root, "%n");
        rested(cx);
        assert!(told(cx, &view).contains("nothing: Words of two letters or more are looked for in the files\n"), "{}", told(cx, &view));
    }
    {
        // The prefix alone names the search and asks for words.
        let (_guard, _handle, view) = open(cx, &root, "%");
        let said = told(cx, &view);
        assert!(said.contains("narrowed: Text in files\n") && said.contains("nothing: Type words to look for in the files of this project\n"), "{said}");
        assert!(said.contains("hint: Two letters or more"), "{said}");
    }
}

#[gpui_kit::test]
fn a_window_that_is_in_no_project_says_so_and_looks_in_no_files(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = window(cx, |window, cx| {
        let sources = Sources { no_files: "This tab is not in a folder".into(), ..Sources::default() };
        Palette::new(Go { entries: Vec::new(), sources, recent: Vec::new(), query: "%needle".to_string(), mono: "Menlo".into() }, Theme::new(Appearance::Dark), window, cx)
    });
    rested(cx);
    let said = told(cx, &view);
    assert!(said.contains("nothing: This tab is not in a folder\n") && said.contains("0 results"), "{said}");
}

#[gpui_kit::test]
fn typing_on_waits_for_the_words_to_rest_and_the_rows_are_of_the_words_that_stand(cx: &mut TestAppContext) {
    let (_keep, root) = project("palette-text-typing");
    let (_guard, handle, view) = open(cx, &root, "");
    let type_in = |cx: &mut TestAppContext, words: &str| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |palette, cx| palette.type_text(words, window, cx))).unwrap();
    };
    type_in(cx, "%need");
    rested(cx);
    assert!(told(cx, &view).contains("query \"%need\", 5 results"), "{}", told(cx, &view));
    // Another letter: the rows of the words before it are not shown for the words that stand now, and the files are read again when they have rested.
    type_in(cx, "le");
    let typed = told(cx, &view);
    assert!(typed.contains("query \"%needle\", 0 results") && typed.contains("Looking through the files"), "{typed}");
    rested(cx);
    assert!(told(cx, &view).contains("query \"%needle\", 5 results"), "{}", told(cx, &view));
    // Words that no file says: what was found for the others goes away with them.
    type_in(cx, "x");
    rested(cx);
    let gone = told(cx, &view);
    assert!(gone.contains("query \"%needlex\", 0 results") && gone.contains("nothing: No file says these words"), "{gone}");
}

#[gpui_kit::test]
fn the_prefix_of_the_text_is_in_the_help_and_has_no_chip_under_the_field(cx: &mut TestAppContext) {
    let (_keep, root) = project("palette-text-help");
    {
        let (_guard, handle, _view) = open(cx, &root, "");
        let names = drawn(cx, handle, "palette-");
        assert!(names.iter().any(|name| name == "palette-prefix-files"), "the other chips stay: {names:?}");
        assert!(!names.iter().any(|name| name == "palette-prefix-text"), "no chip: the narrowest card has no room for a seventh: {names:?}");
    }
    let (_guard, handle, view) = open(cx, &root, "?");
    let names = drawn(cx, handle, "palette-");
    assert!(names.iter().any(|name| name == "palette-prefix-text"), "the help lists it: {names:?}");
    assert!(told(cx, &view).contains("Text in files"), "{}", told(cx, &view));
}
