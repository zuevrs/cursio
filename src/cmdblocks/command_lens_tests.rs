//! Which command lines ask for the tree lens and the listing lens (`command_lens::lens_of`): the six programs with the words that make them print
//! a tree or a listing, and nothing else. The lens is told by the START of the command line, so each line that is not one of them is as much a
//! part of the pin as each that is.

use super::command_lens::lens_of;
use super::OutputLens::{Listing, Tree};

#[test]
fn the_four_programs_that_print_a_tree_ask_for_the_tree_lens() {
    for command in [
        "cargo tree",
        "cargo tree -i serde",
        "cargo tree --workspace --duplicates",
        "cargo +nightly tree",
        "cargo --locked tree -e features",
        "/Users/me/.cargo/bin/cargo tree",
        "RUSTFLAGS=-Dwarnings cargo tree",
        "FORCE_COLOR=1 NO_COLOR=1 npm why react",
        "npm why react",
        "npm why react@18",
        "pnpm why react",
        "pnpm -r why react",
        "pnpm --filter app why react",
        "pnpm -F app why react",
        "bun why react",
        "  cargo   tree  ",
    ] {
        assert_eq!(lens_of(command), Some(Tree), "{command}");
    }
}

#[test]
fn a_command_of_the_same_programs_that_prints_no_tree_asks_for_none() {
    for command in [
        "cargo",
        "cargo build",
        "cargo install tree",
        "cargo run -- tree",
        "cargo test why",
        "npm install why",
        "npm run why",
        "npm ls",
        "pnpm run why",
        "pnpm install",
        "bun run why",
        "bun install",
        "yarn why react",
        "echo cargo tree",
        "git tree",
        "tree",
        "tree -L 2",
        "treecargo tree",
        "cargotree",
        "cargo_tree",
    ] {
        assert_eq!(lens_of(command), None, "{command}");
    }
}

#[test]
fn the_three_programs_that_list_files_ask_for_the_listing_lens_when_they_are_asked_for_the_long_form_or_the_commas() {
    for command in [
        "ls -l",
        "ls -la",
        "ls -lah src",
        "ls -alh",
        "ls -ltr",
        "ls -m",
        "ls -lm",
        "ls -1 -l",
        "/bin/ls -l",
        "CLICOLOR=1 ls -l",
        "eza --git",
        "eza -l",
        "eza -l --git",
        "eza --long --git src",
        "eza -la",
        "lsd -l",
        "lsd -la",
        "lsd --long",
        "eza -l | head",
    ] {
        assert_eq!(lens_of(command), Some(Listing), "{command}");
    }
}

#[test]
fn a_listing_in_the_short_form_or_a_program_of_another_name_asks_for_no_lens() {
    for command in [
        "ls",
        "ls -a",
        "ls -1",
        "ls src",
        "ls --color=auto",
        "ls -",
        "ls --",
        "ls -- -l",
        "eza",
        "eza -a",
        "eza --icons",
        "lsd",
        "lsd -a",
        "exa -l",
        "lsof -l",
        "ll",
        "dir -l",
        "cat -l",
        "echo ls -l",
    ] {
        assert_eq!(lens_of(command), None, "{command}");
    }
}

#[test]
fn a_pipe_or_a_list_ends_what_the_program_was_asked() {
    // The flag after the pipe is `grep`'s, and `-l` of `ls` is what the block is.
    assert_eq!(lens_of("ls | grep -l x"), None);
    assert_eq!(lens_of("ls; cat -l"), None);
    assert_eq!(lens_of("ls && cat -l"), None);
    assert_eq!(lens_of("ls -l | grep x"), Some(Listing));
    assert_eq!(lens_of("ls -l|grep x"), Some(Listing));
    assert_eq!(lens_of("ls -l; echo done"), Some(Listing));
    assert_eq!(lens_of("ls -l 2>&1"), Some(Listing));
    assert_eq!(lens_of("ls -l > files.txt"), Some(Listing));
    assert_eq!(lens_of("cargo tree | grep serde"), Some(Tree));
    assert_eq!(lens_of("cargo tree > tree.txt"), Some(Tree));
    assert_eq!(lens_of("cargo tree>tree.txt"), Some(Tree));
    // A program that is not the first is not looked at: the block is what the whole line printed.
    assert_eq!(lens_of("cd src && ls -l"), None);
    assert_eq!(lens_of("echo hi; cargo tree"), None);
}

#[test]
fn a_command_line_that_is_nothing_like_a_command_asks_for_none_and_costs_nothing() {
    for command in ["", "   ", "\t", "A=1", "A=1 B=2", "=", "-l", "--git", "1=2 ls -l", "\u{0}", "ls\u{0}-l", "\u{1f600} -l"] {
        assert_eq!(lens_of(command), None, "{command:?}");
    }
    // A very long line is read as far as its first words, and a very long word is one word.
    let long = format!("cargo tree {}", "x ".repeat(100_000));
    assert_eq!(lens_of(&long), Some(Tree));
    let word = "l".repeat(1_000_000);
    assert_eq!(lens_of(&format!("ls -{word}")), Some(Listing));
    assert_eq!(lens_of(&format!("ls -{word}1")), None, "a digit among the letters is no flag of letters");
    assert_eq!(lens_of(&"é".repeat(10_000)), None);
}
