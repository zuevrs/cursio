//! What an import of another terminal's look writes beside the person's config: the look (a file of its own) and the record that the undo
//! reads. Both are Cursio's own files and are replaced by a later import of the same look, so a write that the disk cuts must leave the
//! one that was there whole, and the error says so in words. The config itself is the person's own and is written by `install`, whose
//! tests hold it. The limit is the child's (`kit::run_child`).

use super::*;
use crate::atomic_file::kit;
use crate::testkit::scratch::names_in;

fn palette(bg: [u8; 3]) -> Imported {
    let mut imported = Imported::new(Source::Terminal);
    imported.palette_name = Some("Night".into());
    imported.set_colours(Colours { fg: Some([0xd8, 0xde, 0xe9]), bg: Some(bg), ..Colours::default() });
    imported.finish()
}

#[test]
fn an_import_leaves_the_look_and_the_record_of_the_undo_whole_and_no_piece_beside_them() {
    let dir = kit::folder("import-whole");
    let (config, data) = (dir.join("config.toml"), dir.join("data"));
    let applied = apply_in(&config, &data, &palette([0x10, 0x12, 0x18]), 1_791_900_000).unwrap();
    let scheme = applied.scheme_file.expect("the look is a file");
    assert!(SchemeFile::parse(applied.scheme_id.as_deref().unwrap(), &std::fs::read_to_string(&scheme).unwrap()).is_ok(), "the look reads back whole");
    assert!(serde_json::from_slice::<serde_json::Value>(&std::fs::read(undo_file(&data)).unwrap()).is_ok(), "so does the record of the undo");
    assert_eq!(names_in(&data), ["import-undo.json"]);
    assert_eq!(names_in(scheme.parent().unwrap()).len(), 1, "one look and no piece beside it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_look_that_a_size_limit_cuts_leaves_the_look_that_was_there_whole_and_says_so_in_words() {
    if let Some(dir) = kit::child_folder() {
        let (config, data) = (dir.join("config.toml"), dir.join("data"));
        let first = apply_in(&config, &data, &palette([0x10, 0x12, 0x18]), 1_791_900_000).unwrap();
        let scheme = first.scheme_file.expect("the look is a file");
        let old = std::fs::read(&scheme).unwrap();
        // The config is taken away so that the next import has none to copy first, and the look is the first thing that it writes.
        std::fs::remove_file(&config).unwrap();
        std::fs::remove_dir_all(&data).unwrap();
        assert!(old.len() > 200, "the look is bigger than the limit: {} bytes", old.len());
        kit::limit_files_to(200);

        // The same look with other colours is the same file, brought up to date: what the disk cuts is that file.
        let error = apply_in(&config, &data, &palette([0xf5, 0xf0, 0xe6]), 1_791_900_100).expect_err("the limit cuts the write");
        assert_eq!(error, format!("cannot write {}: file too large", scheme.display()));
        assert!(std::fs::read(&scheme).unwrap() == old, "the look that was there is whole");
        assert!(SchemeFile::parse(first.scheme_id.as_deref().unwrap(), &String::from_utf8(old).unwrap()).is_ok());
        assert_eq!(names_in(scheme.parent().unwrap()).len(), 1, "no piece is left beside it");
        assert!(!config.exists() && !data.exists(), "nothing else was written after the failure");
        return;
    }
    let dir = kit::folder("import-fsize");
    kit::run_child_to_pass("import::disk_failure_tests::a_look_that_a_size_limit_cuts_leaves_the_look_that_was_there_whole_and_says_so_in_words", &dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_of_the_look_or_of_the_undo_that_is_a_file_is_told_as_that_and_nothing_is_written_or_changed() {
    let dir = kit::folder("import-folder-is-a-file");
    let (config, data) = (dir.join("config.toml"), dir.join("data"));
    // The folder for the looks (beside the config) is a file.
    let schemes = schemes_dir_of(&config);
    std::fs::write(&schemes, "a file where the looks go").unwrap();
    let error = apply_in(&config, &data, &palette([0x10, 0x12, 0x18]), 1_791_900_000).unwrap_err();
    assert_eq!(error, format!("cannot make {}: part of the path is not a folder", schemes.display()));
    assert!(!config.exists() && std::fs::read_to_string(&schemes).unwrap() == "a file where the looks go", "nothing was written or changed");
    // The folder of the undo is made before the look is looked at, and taken away again with the rest: a failed import leaves no folder that it made.
    assert_eq!(names_in(&dir), ["schemes"], "nothing is left beside the file that is in the way");
    std::fs::remove_file(&schemes).unwrap();

    // The folder for the undo is a file: the place of the record is found out before anything is written, so the import changes nothing and the person is told what failed.
    std::fs::write(&data, "a file where the undo goes").unwrap();
    let error = apply_in(&config, &data, &palette([0x10, 0x12, 0x18]), 1_791_900_000).unwrap_err();
    assert_eq!(error, format!("cannot make {}: part of the path is not a folder", data.display()));
    assert_eq!(std::fs::read_to_string(&data).unwrap(), "a file where the undo goes");
    assert_eq!(names_in(&dir), ["data"], "no config, no copy and no look is made when the record cannot be kept");
    let _ = std::fs::remove_dir_all(&dir);
}
