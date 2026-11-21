//! What `plugin new` does with an id that Cargo does not take for a crate. The id is the name of the crate (`name = "ID"` in `Cargo.toml`) and of the program that it makes
//! (`target/release/ID`), and the rule of an id (`[a-z0-9][a-z0-9-]{0,39}`) lets through two kinds of name that Cargo refuses: one that begins with a digit (`invalid character `2`
//! in package name: `2fa`, the name cannot start with a digit`) and one that is the name of a folder that Cargo keeps in `target/release` (`the binary target name `deps` is
//! forbidden, it conflicts with cargo's build directory names`: `build`, `deps`, `examples`, `incremental`). The plugin was made, and nothing could ever build it.

use super::*;
use crate::testkit::scratch::Scratch;

#[test]
fn an_id_that_begins_with_a_digit_is_refused_in_words_before_a_crate_is_made_that_cargo_would_not_build() {
    let root = Scratch::new("scaffold-digit-first");
    root.create();
    for id in ["2fa", "7zip", "3d-scenes", "0"] {
        let said = scaffold_plugin(&root, id, None).expect_err("an id that begins with a digit is no name of a crate");
        assert!(said.contains(&format!("`{id}`")) && said.contains("begins with a digit"), "{said}");
        assert!(!root.join(id).exists(), "{id}: nothing is made");
    }
}

#[test]
fn an_id_with_a_digit_anywhere_but_first_is_a_crate_like_any_other() {
    let root = Scratch::new("scaffold-digit-inside");
    root.create();
    for id in ["fa2", "a2b", "s3-sync", "p9"] {
        let dir = scaffold_plugin(&root, id, None).unwrap_or_else(|why| panic!("{id}: {why}"));
        assert!(dir.join("plugin.toml").is_file(), "{id}");
    }
}

#[test]
fn an_id_that_is_a_folder_of_cargo_in_target_is_refused_in_words_before_a_crate_is_made_that_cargo_would_not_parse() {
    let root = Scratch::new("scaffold-cargo-folder");
    root.create();
    for id in ["build", "deps", "examples", "incremental"] {
        let said = scaffold_plugin(&root, id, None).expect_err("the name of a folder of Cargo is no name for the program of a crate");
        assert!(said.contains(&format!("`{id}`")) && said.contains("Cargo"), "{said}");
        assert!(!root.join(id).exists(), "{id}: nothing is made");
    }
}

#[test]
fn an_id_that_only_holds_the_name_of_a_folder_of_cargo_is_a_crate_like_any_other() {
    let root = Scratch::new("scaffold-cargo-folder-inside");
    root.create();
    for id in ["builds", "build-tool", "my-deps", "examples2", "incremental-1"] {
        let dir = scaffold_plugin(&root, id, None).unwrap_or_else(|why| panic!("{id}: {why}"));
        assert!(dir.join("plugin.toml").is_file(), "{id}");
    }
}
