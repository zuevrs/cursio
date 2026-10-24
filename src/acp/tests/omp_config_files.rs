//! omp's own `config.yml`, as the model roles are written into it from the settings sheet: a file that cannot be read is not replaced by
//! one that says only the role, the file keeps its mode, and a link to it (a dotfiles repository) is written where it points.

use crate::acp::omp_rpc::OmpModelConfig;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-omp-config-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn a_config_that_cannot_be_read_is_not_replaced_by_one_that_says_only_the_role() {
    let dir = folder("unreadable");
    let path = dir.join("config.yml");
    // A Latin-1 letter in a comment: not UTF-8, and still the person's whole config.
    let own: &[u8] = b"# caf\xe9 note\ntheme: dark\nmodelRoles:\n  default: a/b\n";
    std::fs::write(&path, own).unwrap();
    let error = OmpModelConfig::set_role_in_dir(&dir, "smol", "x/y").unwrap_err();
    assert!(error.to_string().contains("config.yml"), "the words say which file: {error}");
    assert_eq!(std::fs::read(&path).unwrap(), own, "the role was written over the whole config");
    let _ = OmpModelConfig::apply_preset_in_dir(&dir, "fast");
    assert_eq!(std::fs::read(&path).unwrap(), own, "and so was a preset");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_config_that_is_not_there_is_made_and_the_rest_of_one_that_is_stays() {
    let dir = folder("made");
    let path = dir.join("config.yml");
    OmpModelConfig::set_role_in_dir(&dir, "smol", "x/y").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "modelRoles:\n  smol: x/y\n");
    std::fs::write(&path, "# mine\ntheme: dark\nmodelRoles:\n  default: a/b\nnotes: |\n  two\n  lines\n").unwrap();
    OmpModelConfig::set_role_in_dir(&dir, "smol", "x/y").unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# mine\ntheme: dark\n") && text.contains("default: a/b") && text.contains("smol: x/y"), "{text}");
    assert!(text.ends_with("notes: |\n  two\n  lines\n"), "{text}");
    // b32: the first change of a config that was there keeps it as it was (`config.yml.cursio-backup`), so the copy is the one other
    // file beside it; this pin said `["config.yml"]` before. No staging file is left either way.
    let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["config.yml", "config.yml.cursio-backup"], "nothing is left beside it but its copy");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_config_keeps_its_mode_when_a_role_is_written() {
    let dir = folder("mode");
    let path = dir.join("config.yml");
    std::fs::write(&path, "token: s3cret\nmodelRoles:\n  default: a/b\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    OmpModelConfig::set_role_in_dir(&dir, "smol", "x/y").unwrap();
    assert_eq!(mode_of(&path), 0o600, "a config with a token in it was made readable by others");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
    OmpModelConfig::set_role_in_dir(&dir, "slow", "x/z").unwrap();
    assert_eq!(mode_of(&path), 0o640);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_link_to_the_config_stays_a_link_and_the_file_it_points_at_is_written() {
    let dir = folder("link");
    let real = dir.join("dotfiles/omp.yml");
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    std::fs::write(&real, "token: s3cret\nmodelRoles:\n  default: a/b\n").unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o640)).unwrap();
    let link = dir.join("config.yml");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    OmpModelConfig::set_role_in_dir(&dir, "smol", "x/y").unwrap();
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(), "the link was replaced by a file");
    let text = std::fs::read_to_string(&real).unwrap();
    assert!(text.contains("smol: x/y") && text.contains("token: s3cret"), "{text}");
    assert_eq!(mode_of(&real), 0o640);
    let _ = std::fs::remove_dir_all(&dir);
}
