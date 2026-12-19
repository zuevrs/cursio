//! A write that is refused AFTER the copy beside the file was made again. `rewrite` keeps the file as it was beside it, and makes that copy before the new file takes its place, so that the file is never
//! changed without one. Until then the copy of an earlier change is the last whole copy that the person has of what the file held before that change, and the step that follows the copy can be refused:
//! a program holds the file on Windows and the rename is denied, or the agent saved its own settings in the moment between. The file is then as it was, the copy that this write made is the copy of a change
//! that was not made, and the earlier copy has to be back over it: a try that is refused changes nothing beside the file, however many times it is said again, and the one that goes through after them is the
//! change, once. Every file is made up, in a folder of the test's own; the folder of the turns is the one of the test process.

use super::*;
use crate::atomic_file::kit;
use crate::testkit::scratch::names_in;

const DARK: &str = "{\"theme\": \"dark\"}\n";
const LIGHT: &str = "{\"theme\": \"light\"}\n";
/// What the copy of an earlier change holds: the file as it was before that change.
const OLDER: &str = "{\"theme\": \"older\"}\n";
/// The names that are beside each other when nothing is left over: the file and its copy.
const BOTH: [&str; 2] = ["settings.json", "settings.json.cursio-backup"];

/// The change that every try asks for.
fn light(_: Option<&str>) -> Result<Option<String>, String> {
    Ok(Some(LIGHT.to_string()))
}

/// What the agent saves in its `round`th save: never the same text twice, so each is a file that moved.
fn saved(round: usize) -> String {
    format!("{{\"theme\": \"dark\", \"saved\": {round}}}\n")
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// A folder of the test's own with the file in it and, beside it, the copy that an earlier change made.
fn stand(name: &str) -> (PathBuf, PathBuf) {
    let dir = kit::folder(name);
    let file = dir.join("settings.json");
    std::fs::write(&file, DARK).unwrap();
    std::fs::write(backup_path(&file), OLDER).unwrap();
    (dir, file)
}

#[test]
fn a_file_that_the_agent_saves_after_the_copy_is_made_keeps_the_earlier_copy_and_the_try_said_again_is_the_change_once() {
    let (dir, file) = stand("refused-agent-saved");
    // Two tries that find the file moved after their copy was made. What the agent saved is not written over, and the earlier copy is what it was after each.
    for round in 1..=2 {
        let said = rewrite_pausing(&file, light, Backup::Each, &mut || std::fs::write(&file, saved(round)).unwrap())
            .expect_err("a change made from the file as it was before the agent saved it was written");
        assert!(said.contains("was changed by something else"), "round {round}: {said}");
        assert_eq!(text(&file), saved(round), "round {round}: what the agent saved is not what is in the file");
        assert_eq!(text(&backup_path(&file)), OLDER, "round {round}: the copy of the earlier change went with a try that was refused");
        assert_eq!(names_in(&dir), BOTH, "round {round}: something is left beside the file");
    }
    // The try said again goes through once, and its copy is the file as it was.
    let wrote = rewrite(&file, light).unwrap();
    assert!(matches!(wrote, Wrote::Changed { backup: Some(_) }), "{wrote:?}");
    assert_eq!(text(&file), LIGHT);
    assert_eq!(text(&backup_path(&file)), saved(2));
    // The undo is that copy put back, and the copy is then the change that was taken back.
    let was = text(&backup_path(&file));
    rewrite(&file, |_| Ok(Some(was))).unwrap();
    assert_eq!(text(&file), saved(2));
    assert_eq!(text(&backup_path(&file)), LIGHT);
    assert_eq!(names_in(&dir), BOTH);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_copy_that_another_writer_made_in_the_meantime_is_not_put_back_over() {
    let (dir, file) = stand("refused-other-copy");
    // A writer that went on with no turn (`hold`) made its own copy after this one's, and is the one whose copy stands.
    let theirs = "{\"theme\": \"the copy of the other writer\"}\n";
    let said = rewrite_pausing(&file, light, Backup::Each, &mut || {
        std::fs::write(&file, saved(1)).unwrap();
        std::fs::write(backup_path(&file), theirs).unwrap();
    })
    .expect_err("the file moved");
    assert!(said.contains("was changed by something else"), "{said}");
    assert_eq!(text(&backup_path(&file)), theirs, "the earlier copy was put over the copy of the other writer");
    assert_eq!(text(&file), saved(1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_try_that_is_refused_after_its_copy_is_made_leaves_no_copy_where_there_was_none() {
    let dir = kit::folder("refused-no-earlier-copy");
    let file = dir.join("settings.json");
    std::fs::write(&file, DARK).unwrap();
    rewrite_pausing(&file, light, Backup::Each, &mut || std::fs::write(&file, saved(1)).unwrap()).expect_err("the file moved");
    assert_eq!(names_in(&dir), ["settings.json"], "the copy of a change that was not made is left beside the file");
    assert_eq!(text(&file), saved(1));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The names that are beside each other when the older copy of a change that was refused twice stays under its second name: the file, its copy and that copy.
const KEPT: [&str; 3] = ["settings.json", "settings.json.cursio-backup", "settings.json.cursio-backup.previous"];

#[test]
fn an_earlier_copy_that_cannot_be_put_back_stays_whole_under_a_second_name_and_the_refusal_says_where() {
    let (dir, file) = stand("refused-put-back-refused");
    let kept = dir.join("settings.json.cursio-backup.previous");
    // The agent saves after the copy is made, and the next rename of a write on this thread (the one that puts the earlier copy back) is refused by the system.
    let said = rewrite_pausing(&file, light, Backup::Each, &mut || {
        std::fs::write(&file, saved(1)).unwrap();
        kit::fail_next_rename(libc::EXDEV);
    })
    .expect_err("the file moved");
    assert!(said.contains("was changed by something else"), "{said}");
    assert_eq!(text(&file), saved(1), "what the agent saved is not what is in the file");
    // Where even the put-back is refused (it is the next rename of a write on this thread, so the refusal is its own) the copy beside the file is the one that this write made, and it is whole: the file as it was.
    assert_eq!(text(&backup_path(&file)), DARK, "the copy that this write made is not whole, or is not what stays when the put-back is refused");
    // The earlier copy was the last whole copy that the person had of what the file held before: it is on the disk under a second name, whole, and the refusal says so (a Mac names the folder by its other name, so the name of the file is what is looked for).
    assert_eq!(text(&kept), OLDER, "the last whole copy that the person had is not where the words say");
    assert!(said.contains("settings.json.cursio-backup.previous") && said.contains("could not be put back"), "the words do not say where the older copy is: {said}");
    assert_eq!(names_in(&dir), KEPT, "a piece of the put-back is left beside the file, or the older copy is not");
    // The try said again, after what the agent saved: it goes through once, the copy beside the file is the file as the agent saved it, and the older copy that was kept is not written over or taken away by it.
    let wrote = rewrite(&file, light).unwrap();
    assert!(matches!(wrote, Wrote::Changed { backup: Some(_) }), "{wrote:?}");
    assert_eq!(text(&file), LIGHT);
    assert_eq!(text(&backup_path(&file)), saved(1));
    assert_eq!(text(&kept), OLDER, "the older copy that the refusal told of was written over, or taken away");
    assert_eq!(names_in(&dir), KEPT);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_replacement_and_a_put_back_that_are_both_refused_keep_the_file_and_both_copies_and_the_try_said_again_goes_through() {
    let (dir, file) = stand("refused-replacement-and-put-back");
    let kept = dir.join("settings.json.cursio-backup.previous");
    // The new file is gone when the rename asks for it, so that the replacement is refused with the file as it was; and the next rename of a write on this thread, which is the put-back of the earlier copy, is refused too.
    let said = rewrite_pausing(&file, light, Backup::Each, &mut || {
        for piece in names_in(&dir).into_iter().filter(|name| name.ends_with(".part")) {
            std::fs::remove_file(dir.join(piece)).unwrap();
        }
        kit::fail_next_rename(libc::EXDEV);
    })
    .expect_err("the replacement was refused");
    assert!(said.contains("nothing was changed"), "{said}");
    assert!(said.contains("settings.json.cursio-backup.previous") && said.contains("could not be put back"), "the words do not say where the older copy is: {said}");
    assert_eq!(text(&file), DARK, "what the person has in the file is as it was");
    assert_eq!(text(&backup_path(&file)), DARK, "the copy beside the file is whole: the file as it is");
    assert_eq!(text(&kept), OLDER, "the last whole copy that the person had is not where the words say");
    assert_eq!(names_in(&dir), KEPT, "a piece of the put-back or the new file is left beside the file");
    // The try said again: the older copy is put back first, the change is made once, and nothing is left beside the file.
    let wrote = rewrite(&file, light).unwrap();
    assert!(matches!(wrote, Wrote::Changed { backup: Some(_) }), "{wrote:?}");
    assert_eq!(text(&file), LIGHT);
    assert_eq!(text(&backup_path(&file)), DARK);
    assert_eq!(names_in(&dir), BOTH);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file that another program holds as a scanner or an editor does: others may read it, and none may write it, put another file over it or take it away.
#[cfg(windows)]
fn hold_for_reading(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    const FILE_SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path).unwrap()
}

/// The rename that Windows denies, for real: the copy is made, the rename is denied after the wait for the program to let go, and the earlier copy has to be the one that is beside the file after each try.
#[cfg(windows)]
#[test]
fn a_settings_file_that_another_program_holds_keeps_the_earlier_copy_through_every_try_that_is_refused() {
    let (dir, file) = stand("refused-held-earlier-copy");
    let held = hold_for_reading(&file);
    for round in 1..=2 {
        let said = rewrite(&file, light).expect_err("a file that another program holds was written over");
        assert!(said.contains("another program holds it") && said.ends_with("; nothing was changed"), "round {round}: {said}");
        assert_eq!(text(&file), DARK, "round {round}: the file was changed");
        assert_eq!(text(&backup_path(&file)), OLDER, "round {round}: the copy of the earlier change went with a try that was refused");
        assert_eq!(names_in(&dir), BOTH, "round {round}: something is left beside the file");
    }
    // The program lets go, and the try said again is the change: its copy is the file as it was, and the undo is that copy put back.
    drop(held);
    let wrote = rewrite(&file, light).unwrap();
    assert!(matches!(wrote, Wrote::Changed { backup: Some(_) }), "{wrote:?}");
    assert_eq!(text(&file), LIGHT);
    assert_eq!(text(&backup_path(&file)), DARK);
    let was = text(&backup_path(&file));
    rewrite(&file, |_| Ok(Some(was))).unwrap();
    assert_eq!(text(&file), DARK);
    assert_eq!(text(&backup_path(&file)), LIGHT);
    assert_eq!(names_in(&dir), BOTH);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The undo of an import is a `rewrite` of the config over the first copy that the import's own change made beside it (`rewrite_keeping_first`): a config that a program holds is refused after that copy
/// was made again, and the first copy, which is the config as it was before Cursio first changed it, must still be that after the refusal.
#[cfg(windows)]
#[test]
fn an_undo_of_an_import_that_a_program_holds_off_leaves_the_first_copy_of_the_config_as_it_was_and_the_undo_said_again_goes_through() {
    use crate::import::{Colours, Imported, Source, apply_in, undo_in};
    const T0: u64 = 1_791_900_000;
    let dir = kit::folder("refused-import-undo");
    let (config, data) = (dir.join("config.toml"), dir.join("data"));
    let mine = "# my own settings\ntheme = \"light\"\n\n[font]\nsize = 11\n";
    std::fs::write(&config, mine).unwrap();
    let mut imported = Imported::new(Source::Terminal);
    imported.palette_name = Some("Night".into());
    imported.set_colours(Colours { fg: Some([0xd8, 0xde, 0xe9]), bg: Some([0x10, 0x12, 0x18]), ..Colours::default() });
    apply_in(&config, &data, &imported.finish(), T0).expect("the import goes through");
    let imported_config = std::fs::read(&config).unwrap();
    assert_ne!(imported_config, mine.as_bytes(), "the import changed the config");
    let first = backup_path(&config);
    assert_eq!(std::fs::read(&first).unwrap(), mine.as_bytes(), "the first copy is the config as it was");

    let held = hold_for_reading(&config);
    let said = undo_in(&data, T0 + 100).expect_err("a config that a program holds is not put back");
    drop(held);
    assert!(said.contains("another program holds it"), "{said}");
    assert_eq!(std::fs::read(&config).unwrap(), imported_config, "the config is as the import left it: {said}");
    assert_eq!(std::fs::read(&first).unwrap(), mine.as_bytes(), "a refused undo took the config as it was out of the first copy: {said}");

    let said = undo_in(&data, T0 + 200).expect("the undo said again goes through");
    assert!(said.contains("is as it was"), "{said}");
    assert_eq!(std::fs::read(&config).unwrap(), mine.as_bytes());
    let _ = std::fs::remove_dir_all(&dir);
}
