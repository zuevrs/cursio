//! What `plugin new` leaves where a file of the crate cannot be written: nothing. A folder with a `plugin.toml` in it and no crate is a plugin that the list shows and that
//! cannot be built, and the id of it was refused as one that exists, so a person who tried again was told so and had to take the folder away by hand.

use super::*;
use crate::testkit::scratch::Scratch;

#[test]
fn a_crate_that_stops_half_way_is_taken_away_with_what_was_written_and_its_id_can_be_made_again() {
    let root = Scratch::new("scaffold-stopped");
    root.create();
    let dir = root.join("demo");
    fs::create_dir_all(&dir).unwrap();
    // The third file has no folder to be written in, on any system: the two before it are written, and then the writing stops.
    let files = [
        ("plugin.toml", render_plugin_toml("demo", "A plugin")),
        ("Cargo.toml", render_cargo_toml("demo")),
        ("missing/lib.rs", "fn main() {}\n".to_string()),
    ];
    let said = write_crate(&dir, &files).expect_err("a file that has no folder to be written in is not written");
    assert!(said.contains("failed to write") && said.contains("lib.rs"), "{said}");
    let left: Vec<_> = fs::read_dir(&dir).map(|entries| entries.flatten().map(|entry| entry.file_name()).collect()).unwrap_or_default();
    assert!(!dir.exists(), "nothing of a crate that stopped half way is left, and {left:?} is");
    let made = scaffold_plugin(&root, "demo", None).expect("the id is not held by what was left");
    assert!(made.join("plugin.toml").is_file() && made.join("src").join("main.rs").is_file());
}
