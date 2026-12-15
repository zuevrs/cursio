//! The model roles that the settings sheet puts into omp's `config.yml` by lines (`update_yaml_model_roles`): a config whose line ends are all the Windows way has them
//! still afterwards, and one whose roles are not a block of lines (so that a line added under `modelRoles:` would make a file that omp cannot read) is left as it is, and says why.

use crate::acp::omp_rpc::OmpModelConfig;
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("omp-config-shapes-{name}"))
}

#[test]
fn a_config_with_windows_line_ends_has_them_still_after_a_role_is_written() {
    let dir = folder("crlf");
    let path = dir.join("config.yml");
    std::fs::write(&path, "theme: dark\r\nmodelRoles:\r\n  default: a/b\r\nnotes: mine\r\n").unwrap();
    OmpModelConfig::set_role_in_dir(&dir, "smol", "x/y").unwrap();
    let text = String::from_utf8(std::fs::read(&path).unwrap()).unwrap();
    assert!(text.contains("smol: x/y") && text.contains("notes: mine"), "{text:?}");
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count(), "a line end that is not the Windows way was written: {text:?}");
}

#[test]
fn a_config_whose_roles_are_not_a_block_of_lines_is_left_as_it_is() {
    for (name, own) in [
        ("json-root", "{\n  \"theme\": \"dark\",\n  \"modelRoles\": {\"default\": \"a/b\"}\n}\n"),
        ("flow-root", "{theme: dark, modelRoles: {default: a/b}}\n"),
        ("null-roles", "theme: dark\nmodelRoles: null\n"),
        ("list-roles", "theme: dark\nmodelRoles: []\n"),
        ("flow-roles-over-lines", "theme: dark\nmodelRoles: {\n  default: a/b,\n}\n"),
    ] {
        let dir = folder(name);
        let path = dir.join("config.yml");
        std::fs::write(&path, own).unwrap();
        let error = OmpModelConfig::set_role_in_dir(&dir, "smol", "x/y").unwrap_err();
        assert!(error.to_string().contains("config.yml"), "{name}: the words say which file: {error}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), own, "{name}: lines were added to a config that they would make unreadable");
    }
}

#[test]
fn the_roles_of_a_config_that_has_them_as_a_block_or_as_one_line_are_still_written() {
    for (name, own) in [
        ("block", "theme: dark\nmodelRoles:\n  default: a/b\n"),
        ("one-line", "theme: dark\nmodelRoles: {default: a/b}\n"),
        ("empty-map", "theme: dark\nmodelRoles: {}\n"),
        ("header-comment", "theme: dark\nmodelRoles: # the roles\n  default: a/b\n"),
        ("none", "theme: dark\n"),
    ] {
        let dir = folder(name);
        let path = dir.join("config.yml");
        std::fs::write(&path, own).unwrap();
        OmpModelConfig::set_role_in_dir(&dir, "smol", "x/y").unwrap_or_else(|error| panic!("{name}: {error}"));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("smol: x/y") && text.starts_with("theme: dark\n"), "{name}: {text}");
    }
}
