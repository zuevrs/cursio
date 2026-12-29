//! An undo that cannot take the look or its own record away says so and does not end as done. It said that a look was taken away that was still there, and a record that stayed made
//! the undo ready to run again.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

#[cfg(unix)]
fn night() -> Imported {
    let mut imported = Imported::new(Source::Terminal);
    imported.palette_name = Some("Night".into());
    imported.set_colours(Colours { fg: Some([0xd8, 0xde, 0xe9]), bg: Some([0x10, 0x12, 0x18]), ..Colours::default() });
    imported.finish()
}

#[cfg(unix)]
fn shut(folder: &Path, mode: u32) {
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_look_and_a_record_that_stay_are_told_and_the_undo_does_not_end_as_done() {
    // A shut folder stops nothing for a user that may do anything.
    // SAFETY: a plain call of the C library.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let dir = kit::folder("import-undo-stuck");
    let (config, data) = (dir.join("config.toml"), dir.join("data"));
    let applied = apply_in(&config, &data, &night(), 1_791_900_000).unwrap();
    let look = applied.scheme_file.expect("the look is a file");
    let (looks, record) = (look.parent().unwrap().to_path_buf(), undo_file(&data));
    // What is in the two folders can be read and cannot be taken away.
    shut(&looks, 0o555);
    shut(&data, 0o555);
    let told = undo_in(&data, 1_791_900_100);
    shut(&looks, 0o755);
    shut(&data, 0o755);

    let said = told.expect_err("a look and a record that stay are not an undo that is done");
    assert!(said.contains(&format!("The look {} could not be taken away: ", crate::install::shown(&look))), "{said}");
    assert!(said.contains("What was kept for the undo is still there ("), "{said}");
    assert!(said.contains("was made by the import, and is taken away."), "what was done is told with what was not: {said}");
    assert!(!config.exists(), "the settings file that the import made is gone");
    assert!(look.exists() && record.exists(), "the look and the record are where they were");
    let _ = std::fs::remove_dir_all(&dir);
}
