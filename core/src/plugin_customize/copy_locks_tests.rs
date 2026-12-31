//! Windows sharing modes let the test hold a note or a file in a new copy until cleanup finishes.
use super::super::support::{Kind, home, plugin, snapshot};
use super::{Session, change, copy, record, undo_copy};
use std::fs;
use std::os::windows::fs::OpenOptionsExt as _;

#[test]
fn a_locked_note_rolls_back_the_new_copy_and_the_same_change_can_be_retried() {
    let home = home("customize-lock-note");
    let places = &home.places;
    let original = plugin(&places.plugins_dir, "demo", Kind::Scenes, &[("dawn", "img/dawn.png")]);
    let before = snapshot(&original);
    let earlier = Session { copy: "demo-copy".to_string(), from: "demo".to_string(), background: "off".to_string(), made: 1 };
    record::save(&places.data_dir, &earlier).expect("a note from an earlier copy");
    let note = record::folder(&places.data_dir).join("demo-copy.json");
    let held = fs::OpenOptions::new().read(true).share_mode(0).open(note).expect("hold the note");

    change(places, &original, "demo", "Demo", "dawn").expect_err("the note cannot be replaced");
    assert!(!places.plugins_dir.join("demo-copy").exists());
    drop(held);
    assert_eq!(snapshot(&original), before);
    assert_eq!(record::load(&places.data_dir, "demo-copy"), Some(earlier));

    let started = change(places, &original, "demo", "Demo", "dawn").expect("the same change now works");
    assert_eq!(started.id, "demo-copy");
    assert_eq!(record::load(&places.data_dir, &started.id).unwrap().background, "dawn");
}

#[test]
fn a_persistent_lock_reports_the_remaining_copy_alongside_the_save_error() {
    let home = home("customize-lock-take-away");
    let original = plugin(&home.places.plugins_dir, "demo", Kind::Luau("-- code\n"), &[("dawn", "img/dawn.png")]);
    let before = snapshot(&original);
    let copied = copy::make(&original, "demo", &home.places).expect("a copy");
    let file = copied.dir.join("init.luau");
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(&file).expect("allow reads but deny deletion");

    let why = undo_copy(&copied, "save failed".into());
    assert!(why.contains("save failed") && why.contains(&copied.id), "{why}");
    assert!(file.is_file());
    drop(held);
    assert_eq!(undo_copy(&copied, "save failed".into()), "save failed");
    assert!(!copied.dir.exists());
    assert_eq!(undo_copy(&copied, "save failed".into()), "save failed", "already gone");
    assert_eq!(snapshot(&original), before);
}

#[test]
fn a_brief_lock_clears_during_the_same_cleanup() {
    let home = home("customize-lock-brief");
    let original = plugin(&home.places.plugins_dir, "demo", Kind::Scenes, &[("dawn", "img/dawn.png")]);
    let copied = copy::make(&original, "demo", &home.places).expect("a copy");
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(copied.dir.join("plugin.toml")).expect("hold the manifest");
    let scanner = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(50));
        drop(held);
    });
    let why = undo_copy(&copied, "save failed".into());
    scanner.join().unwrap();
    assert_eq!(why, "save failed");
    assert!(!copied.dir.exists());
}
