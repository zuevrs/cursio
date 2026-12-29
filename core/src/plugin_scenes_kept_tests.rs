//! What the window keeps of a plugin's scenes between two looks (`kept`, b4916): the folder is read again when a file of it changed or the manifest did, and not otherwise. The window looks at every
//! change of the list of plugins, a chip of some plugin included, and a look read 512 pictures whole for it.

use super::kept::Kept;
use crate::plugin_host::discover_one;
use crate::plugin_host::run_files::Stamp;
use crate::plugin_proto::BACKGROUNDS_SINCE;
use crate::testkit::scratch::Scratch;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A picture that says 1 by 1 (the head that `read_layer` reads the size from); `tall` says 1 by 2 and weighs the same.
fn png(tall: bool) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, if tall { 2 } else { 1 }]);
    bytes
}

fn manifest_text(scene_name: &str, pictures: &[&str]) -> String {
    let mut text = format!(
        "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\ncapabilities = [\"places\"]\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n[[backgrounds]]\nid = \"dawn\"\nname = \"{scene_name}\"\n"
    );
    for picture in pictures {
        text.push_str(&format!("[[backgrounds.layers]]\npicture = '{picture}'\n"));
    }
    text
}

/// A plugin folder `demo` under a scratch folder, with `pictures` written and a manifest that names them.
fn plugin_with(name: &str, pictures: &[&str]) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let dir = scratch.create().join("demo");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plugin.toml"), manifest_text("Dawn", pictures)).unwrap();
    for picture in pictures {
        std::fs::write(dir.join(picture), png(false)).unwrap();
    }
    (scratch, dir)
}

/// A moment long after the files were written, so that they have been left alone for as long as a file must be before what was read of it is kept.
fn later() -> SystemTime {
    SystemTime::now() + Duration::from_secs(30)
}

fn pack(kept: &Kept, dir: &Path, now: SystemTime) -> super::Found {
    let plugin = discover_one("demo", dir);
    let manifest = plugin.manifest.as_ref().unwrap_or_else(|why| panic!("the manifest of the test plugin: {why}"));
    kept.pack(&plugin, manifest, now)
}

/// Whether this system gives a stamp that names a file, which is what a reading is kept by: a Unix does (the device and the inode), a Windows gives neither (`Stamp::names_a_file`),
/// so what was read of a plugin's folder is never kept there and the folder is read at every look.
fn stamps_name_a_file(dir: &Path) -> bool {
    Stamp::of(&std::fs::metadata(dir.join("a.png")).unwrap()).names_a_file()
}

#[test]
fn a_plugin_whose_files_were_left_alone_is_read_once_and_what_was_kept_is_given_again() {
    let (_scratch, dir) = plugin_with("kept-once", &["a.png", "b.png"]);
    let kept = Kept::new();
    let first = pack(&kept, &dir, later());
    assert_eq!(first.scenes.len(), 1, "{:?}", first.skipped);
    assert_eq!(first.scenes[0].layers.len(), 2);
    for _ in 0..5 {
        assert_eq!(pack(&kept, &dir, later()), first, "what was kept is what a reading makes");
    }
    // Where the system names its files by a stamp (a Unix) the folder is read once and the rest is given from what was kept; where it does not (a Windows) it is read at each of the six looks and none is kept.
    let keeps = stamps_name_a_file(&dir);
    assert_eq!(kept.reads(), if keeps { 1 } else { 6 }, "the folder was read again though no file of it was written (a system that names its files: {keeps})");
    assert_eq!(kept.plugins_kept(), usize::from(keeps));
}

#[test]
fn a_picture_that_is_written_again_is_read_again_even_where_its_size_is_what_it_was() {
    let (_scratch, dir) = plugin_with("kept-rewritten", &["a.png"]);
    let kept = Kept::new();
    assert_eq!(pack(&kept, &dir, later()).scenes[0].layers[0].pixels, 1);
    // Let the clock of the file system move on, and write the same number of bytes that say another size.
    std::thread::sleep(Duration::from_millis(40));
    std::fs::write(dir.join("a.png"), png(true)).unwrap();
    let again = pack(&kept, &dir, later());
    assert_eq!(again.scenes[0].layers[0].pixels, 2, "the new picture is what is read");
    assert_eq!(kept.reads(), 2);
}

#[test]
fn a_picture_that_was_written_in_the_last_two_seconds_is_never_kept() {
    // The file is as new as the test: a write that comes in the tick of the read could hide behind the stamp of that read.
    let (_scratch, dir) = plugin_with("kept-fresh", &["a.png"]);
    let kept = Kept::new();
    let now = SystemTime::now();
    pack(&kept, &dir, now);
    pack(&kept, &dir, now);
    assert_eq!(kept.reads(), 2, "a file that was just written is read at each look");
    assert_eq!(kept.plugins_kept(), 0, "and nothing of it is kept");
}

#[test]
fn a_manifest_that_was_edited_is_read_again_and_so_is_a_folder_whose_picture_went() {
    let (_scratch, dir) = plugin_with("kept-edits", &["a.png"]);
    let kept = Kept::new();
    assert_eq!(pack(&kept, &dir, later()).scenes[0].name, "Dawn");
    std::fs::write(dir.join("plugin.toml"), manifest_text("Dusk", &["a.png"])).unwrap();
    assert_eq!(pack(&kept, &dir, later()).scenes[0].name, "Dusk", "the manifest is another, and so is what was read from it");
    assert_eq!(kept.reads(), 2);

    std::fs::remove_file(dir.join("a.png")).unwrap();
    let gone = pack(&kept, &dir, later());
    assert!(gone.scenes.is_empty() && gone.skipped.len() == 1, "the scene whose picture is gone is left out, with its reason: {gone:?}");
    assert_eq!(kept.reads(), 3);
    assert_eq!(kept.plugins_kept(), 0, "a reading that was made of a folder that cannot be stamped is not kept");
}

#[test]
fn a_plugin_that_is_no_longer_among_those_that_give_scenes_leaves_nothing_kept() {
    let (_scratch, dir) = plugin_with("kept-letgo", &["a.png"]);
    let kept = Kept::new();
    pack(&kept, &dir, later());
    // A Unix keeps the reading; a Windows keeps none (see `stamps_name_a_file`), so there it has nothing to keep or to let go of, and the plugin that stays has none either.
    let keeps = usize::from(stamps_name_a_file(&dir));
    assert_eq!(kept.plugins_kept(), keeps);
    kept.keep_only(&["demo".to_string()]);
    assert_eq!(kept.plugins_kept(), keeps, "a plugin that still gives scenes keeps its reading");
    kept.keep_only(&[]);
    assert_eq!(kept.plugins_kept(), 0);
}
