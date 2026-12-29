//! What a clone that did not end made is taken away whole: the files that git writes read-only (the packs of its objects, which a Windows will not
//! remove while they are read-only) go with the rest, and so does the folder above that the clone made.

use super::*;
use crate::testkit::scratch::Scratch;

#[test]
fn a_clone_that_is_taken_away_takes_its_read_only_files_with_it() {
    let scratch = Scratch::new("unmake");
    let made = scratch.join("made");
    let dest = made.join("repo");
    let pack = dest.join(".git/objects/pack");
    std::fs::create_dir_all(&pack).unwrap();
    for name in ["pack-1.pack", "pack-1.idx"] {
        let file = pack.join(name);
        std::fs::write(&file, "x").unwrap();
        let mut permissions = std::fs::metadata(&file).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&file, permissions).unwrap();
    }
    assert_eq!(unmake(&dest, &made), None, "nothing is left that could not be taken away");
    assert!(!made.exists(), "the folder of the clone and the one above it that the clone made are gone");
}
