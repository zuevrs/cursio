//! A settings file that someone made read only (`chmod 444`, or the read-only mark of a Windows file, maybe to keep the agent from
//! changing it) is not replaced by `cursio hooks install` and the others: the rename would take its place and the mode with it, with a
//! copy kept beside it and nobody asked. It is refused before anything is made, and the person is told what to do first. Every file is
//! in a folder of the test's own.

use super::*;
use crate::os_fs::PermissionsExt as _;

const DARK: &str = "{\"theme\": \"dark\"}\n";
const LIGHT: &str = "{\"theme\": \"light\"}\n";
/// What a file that was made writable again has for a mode: `chmod 644` on a Unix; a Windows file has no mode but its read-only mark,
/// and without the mark it says 0666 (`os_fs::PermissionsExt`).
const WRITABLE: u32 = if cfg!(windows) { 0o666 } else { 0o644 };

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-read-only-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make(path: &Path, text: &str, mode: u32) {
    std::fs::write(path, text).unwrap();
    crate::os_fs::set_mode(path, mode).unwrap();
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

fn entries(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_read_only_settings_file_is_refused_and_nothing_is_made() {
    for (name, keep) in [("each", Backup::Each), ("first", Backup::First)] {
        let dir = folder(&format!("refused-{name}"));
        let path = dir.join("settings.json");
        make(&path, DARK, 0o444);
        let said = rewrite_with(&path, |_| Ok(Some(LIGHT.to_string())), keep).expect_err("a read only file was written over");
        assert_eq!(said, format!("{} is read only, so nothing was changed; make it writable, then try again", path.display()), "{name}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DARK, "{name}: the file was changed");
        assert_eq!(mode(&path), 0o444, "{name}: the mode was changed");
        assert_eq!(entries(&dir), ["settings.json"], "{name}: a copy or a staging file was made beside it");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn the_same_file_made_writable_is_changed_as_before_with_its_copy_kept() {
    let dir = folder("writable");
    let path = dir.join("settings.json");
    make(&path, DARK, 0o444);
    assert!(rewrite(&path, |_| Ok(Some(LIGHT.to_string()))).is_err());
    crate::os_fs::set_mode(&path, 0o644).unwrap();
    let wrote = rewrite(&path, |before| {
        assert_eq!(before, Some(DARK));
        Ok(Some(LIGHT.to_string()))
    })
    .unwrap();
    let Wrote::Changed { backup: Some(backup) } = wrote else { panic!("not changed with a copy: {wrote:?}") };
    assert_eq!(std::fs::read_to_string(&path).unwrap(), LIGHT);
    assert_eq!(std::fs::read_to_string(backup).unwrap(), DARK);
    assert_eq!(mode(&path), WRITABLE);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_read_only_file_that_has_nothing_to_change_is_not_refused() {
    let dir = folder("nothing");
    let path = dir.join("settings.json");
    make(&path, DARK, 0o444);
    assert_eq!(rewrite(&path, |_| Ok(None)), Ok(Wrote::Nothing));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), DARK);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hooks_install_into_a_read_only_settings_file_says_so_and_changes_nothing() {
    let dir = folder("hooks");
    let path = dir.join("settings.json");
    make(&path, "{}\n", 0o444);
    let (lines, problem) = change_in_folder("install", "claude", &dir);
    let problem = problem.unwrap_or_else(|| panic!("a read only settings file was written over: {lines:?}"));
    assert!(problem.contains("is read only, so nothing was changed; make it writable, then try again"), "{problem}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}\n");
    assert_eq!(entries(&dir), ["settings.json"], "a copy or a staging file was made beside it");
    let _ = std::fs::remove_dir_all(&dir);
}
