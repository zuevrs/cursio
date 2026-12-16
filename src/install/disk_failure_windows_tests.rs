//! The engine that changes a person's OWN files (an agent's `settings.json`, its hooks, the `config.toml` of Cursio) against what only a
//! Windows does to them: the read-only mark of a file (the Windows of `chmod 444`; `read_only_tests` are for a Unix), an agent's folder that
//! is a file, and a `config.toml` that an editor of Windows saved with a mark and CRLF line ends. The ask of each is the one of
//! `disk_failure_tests`: what the person has is whole afterwards (bytes compared), nothing is left beside it, and the line that tells the
//! person says what happened in words. Every file is in a folder of the test's own.

use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{Change, save_in};

const DARK: &str = "{\"theme\": \"dark\"}\n";
const LIGHT: &str = "{\"theme\": \"light\"}\n";

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// The read-only mark of a Windows file, on or off.
fn mark_read_only(path: &Path, on: bool) {
    let mut permissions = std::fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(on);
    std::fs::set_permissions(path, permissions).unwrap();
}

#[test]
fn a_settings_file_with_the_read_only_mark_is_refused_and_nothing_is_made_and_the_same_file_unmarked_is_changed() {
    for (name, keep) in [("each", Backup::Each), ("first", Backup::First)] {
        let dir = kit::folder(&format!("install-win-read-only-{name}"));
        let path = dir.join("settings.json");
        std::fs::write(&path, DARK).unwrap();
        mark_read_only(&path, true);
        let said = rewrite_with(&path, |_| Ok(Some(LIGHT.to_string())), keep).expect_err("a file that is marked read-only was written over");
        assert_eq!(said, format!("{} is read only, so nothing was changed; make it writable, then try again", path.display()), "{name}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DARK, "{name}: the file was changed");
        assert!(std::fs::metadata(&path).unwrap().permissions().readonly(), "{name}: the mark was taken off");
        assert_eq!(names_in(&dir), ["settings.json"], "{name}: a copy or a staging file was made beside it");
        // The person takes the mark off and says it again: the change is made, with the file as it was kept beside it.
        mark_read_only(&path, false);
        let wrote = rewrite_with(&path, |before| {
            assert_eq!(before, Some(DARK), "{name}");
            Ok(Some(LIGHT.to_string()))
        }, keep)
        .unwrap();
        let Wrote::Changed { backup: Some(backup) } = wrote else { panic!("{name}: not changed with a copy: {wrote:?}") };
        assert_eq!(std::fs::read_to_string(&path).unwrap(), LIGHT, "{name}");
        assert_eq!(std::fs::read_to_string(backup).unwrap(), DARK, "{name}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A file that another program holds as a scanner or an editor does: others may read it, and none may write it, put another file over it or take it away.
fn hold_for_reading(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    const FILE_SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path).unwrap()
}

#[test]
fn a_settings_file_that_another_program_holds_is_refused_in_words_and_nothing_is_left_beside_it() {
    for (name, keep) in [("each", Backup::Each), ("first", Backup::First)] {
        let dir = kit::folder(&format!("install-win-held-{name}"));
        let path = dir.join("settings.json");
        std::fs::write(&path, DARK).unwrap();
        let held = hold_for_reading(&path);
        let said = rewrite_with(&path, |_| Ok(Some(LIGHT.to_string())), keep).expect_err("a file that another program holds was written over");
        assert!(said.starts_with(&format!("cannot write {}: another program holds it", path.display())) && said.ends_with("; nothing was changed"), "{name}: {said}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DARK, "{name}: the file was changed");
        // The copy of the file as it was is made before the new file takes its place, and that step is the one that was refused: no copy is left of a change that was not made.
        assert_eq!(names_in(&dir), ["settings.json"], "{name}: a copy or a staging file was left beside it");
        // The program lets go, the person says it again: the change is made, with the file as it was kept beside it.
        drop(held);
        let wrote = rewrite_with(&path, |_| Ok(Some(LIGHT.to_string())), keep).unwrap();
        let Wrote::Changed { backup: Some(backup) } = wrote else { panic!("{name}: not changed with a copy: {wrote:?}") };
        assert_eq!(std::fs::read_to_string(&path).unwrap(), LIGHT, "{name}");
        assert_eq!(std::fs::read_to_string(backup).unwrap(), DARK, "{name}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_new_settings_file_that_another_program_holds_when_the_rename_gives_up_is_taken_away_once_the_program_lets_go() {
    let dir = kit::folder("install-win-held-new-file");
    let path = dir.join("settings.json");
    std::fs::write(&path, DARK).unwrap();
    let mut held = None;
    // The copy of the file is made and the new file is on the disk: a program that looks at what was just made (a virus scanner does) holds the new file, and it cannot be put in place.
    let said = rewrite_pausing(&path, |_| Ok(Some(LIGHT.to_string())), Backup::First, &mut || {
        held = Some(kit::hold_a_piece(&dir, |name| name.ends_with(".part")));
    })
    .expect_err("a new file that another program holds took the old one's place");
    assert!(said.ends_with("; nothing was changed"), "{said}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), DARK, "the file was changed");
    let pieces = || names_in(&dir).into_iter().filter(|name| name.ends_with(".part")).count();
    assert_eq!(names_in(&dir).len(), 2, "the file and the new file that is held are all that is beside each other: the copy of a change that was not made is gone: {:?}", names_in(&dir));
    assert_eq!(pieces(), 1, "the new file is held, so it is still there");
    drop(held);
    // The next write of this process, of whichever file, asks for it again, and the program has let go.
    let mut later = 0;
    while pieces() > 0 && later < 100 {
        crate::atomic_file::write(&dir.join("other.json"), b"{}\n", crate::atomic_file::Mode::Usual).unwrap();
        later += 1;
        if pieces() > 0 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    assert_eq!(names_in(&dir), ["other.json", "settings.json"], "the new file that was held is taken away once the program lets go ({later} writes later)");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), DARK);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hooks_installed_into_a_settings_file_with_the_read_only_mark_say_so_and_change_nothing() {
    let dir = kit::folder("install-win-hooks-read-only");
    let path = dir.join("settings.json");
    std::fs::write(&path, "{}\n").unwrap();
    mark_read_only(&path, true);
    let (lines, problem) = change_in_folder("install", "claude", &dir);
    let problem = problem.unwrap_or_else(|| panic!("a file that is marked read-only was written over: {lines:?}"));
    assert!(problem.contains("is read only, so nothing was changed; make it writable, then try again"), "{problem}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}\n");
    assert_eq!(names_in(&dir), ["settings.json"], "a copy or a staging file was made beside it");
    mark_read_only(&path, false);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_agents_folder_that_is_a_file_is_told_as_that_and_nothing_is_made() {
    let dir = kit::folder("install-win-folder-is-a-file");
    let afile = dir.join("agent-folder");
    std::fs::write(&afile, "this is a file").unwrap();
    let inside = afile.join("settings.json");
    let said = rewrite(&inside, |_| Ok(Some("{}\n".to_string()))).unwrap_err();
    assert_eq!(said, format!("cannot read {}: part of the path is not a folder", inside.display()));
    assert_eq!(std::fs::read_to_string(&afile).unwrap(), "this is a file");
    assert_eq!(names_in(&dir), ["agent-folder"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_config_saved_with_a_mark_and_crlf_line_ends_is_changed_with_its_line_ends_and_the_copy_is_the_file_as_it_was() {
    let dir = kit::folder("install-win-config-mark");
    let path = dir.join("config.toml");
    let mine = "# mine\r\ntheme = \"dark\"\r\n\r\n# my font\r\nfont_size = 14\r\n";
    let mut bytes = b"\xEF\xBB\xBF".to_vec();
    bytes.extend(mine.as_bytes());
    std::fs::write(&path, &bytes).unwrap();
    let wrote = save_in(&path, &[Change::AddProgram("my-agent".to_string())]).expect("a config with a mark and CRLF is not refused");
    assert!(matches!(wrote, Wrote::Changed { backup: Some(_) }), "{wrote:?}");
    let now = std::fs::read(&path).unwrap();
    // The mark is taken off, as for a settings file of JSON (`windows_text_tests`: no parser of an agent takes it); the lines are theirs.
    assert_eq!(now, format!("{mine}agent_programs = [\"my-agent\"]\r\n").into_bytes());
    // Mended to the new fact (75a3d8213, a day before this test was written): the copy beside it is the file as it was, byte for byte. The mark is the person's, and it stays in the
    // copy though it is taken off the new file (`rewrite_with`: "a Windows editor's, which `os_fs::read_text` takes off, is the person's and stays in the copy").
    assert_eq!(std::fs::read(backup_path(&path)).unwrap(), bytes, "the copy is the file as it was, with its mark");
    let _ = std::fs::remove_dir_all(&dir);
}
