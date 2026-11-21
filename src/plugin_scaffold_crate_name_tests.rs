//! What `plugin new` does with an id that Cargo does not take for the name of a crate. The id is that name (`name = "ID"` in `Cargo.toml`), and Cargo refuses a manifest whose
//! package name begins with a digit (`invalid character `2` in package name: `2fa`, the name cannot start with a digit`), which the rule of an id allows (`[a-z0-9][a-z0-9-]{0,39}`):
//! the plugin was made, and nothing could ever build it.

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
