//! The starter that `cursio plugin new` writes says `mod cursio_plugin;` over a copy of the SDK, and the SDK file holds its own
//! `#![allow(dead_code)]` for the whole file (a plugin uses a part of what it offers). The starter said the same again on the line of the
//! `mod` (`fix139`, i8 e, b407), which added nothing and was one more thing for a person who reads the first lines of their own plugin to
//! wonder about. These tests keep the one that does the work.

use super::*;

/// How many lines of a text are an attribute that allows dead code, whether it stands over an item (`#[...]`) or in a file (`#![...]`).
fn allows_of_dead_code(text: &str) -> usize {
    text.lines()
        .filter(|line| {
            let line = line.trim_start();
            (line.starts_with("#[") || line.starts_with("#![")) && line.contains("allow(dead_code)")
        })
        .count()
}

#[test]
fn the_starter_does_not_say_again_what_the_sdk_file_says_for_itself() {
    let sdk = stamped_sdk_rs();
    assert_eq!(allows_of_dead_code(&sdk), 1, "the SDK file keeps ONE allow of its own, which covers all of the file; the starter relies on it");
    assert!(sdk.lines().any(|line| line.trim() == "#![allow(dead_code)]"), "it is the one that covers the whole file, written inside it");
    let main = render_main_rs("demo");
    assert_eq!(allows_of_dead_code(&main), 0, "the starter has no allow of its own over the SDK's `mod`:\n{main}");
    assert!(main.starts_with("mod cursio_plugin;\n"), "{main}");
}

#[test]
fn the_check_counts_an_allow_over_an_item_and_one_inside_a_file() {
    assert_eq!(allows_of_dead_code("#[allow(dead_code)]\nmod x;"), 1);
    assert_eq!(allows_of_dead_code("#![allow(dead_code)]\nuse a;"), 1);
    assert_eq!(allows_of_dead_code("    #[allow(dead_code)]\n#![allow(dead_code)]"), 2);
    assert_eq!(allows_of_dead_code("// #[allow(dead_code)] in a comment\nlet s = \"allow(dead_code)\";"), 0);
}
