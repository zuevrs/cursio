//! A path that is not UTF-8 in the `--json` of `cursio library` (b4886): `show skill NAME --json` told the skill's folder and `install --json` the files it wrote through `json!`, which unwraps what
//! `serde` refuses, and `serde` refuses such a path, so a folder that another program of the person's had named in some other coding stopped the command with a panic.

use super::*;

#[cfg(unix)]
fn not_utf8() -> std::path::PathBuf {
    use std::os::unix::ffi::OsStrExt;
    std::path::PathBuf::from(std::ffi::OsStr::from_bytes(b"/home/person/skills/caf\xe9-pdf"))
}

#[cfg(unix)]
#[test]
fn a_path_that_is_not_utf8_is_a_word_of_json_with_the_mark_for_what_could_not_be_read() {
    let path = not_utf8();
    assert!(serde_json::to_value(&path).is_err(), "this is what made `json!` panic");
    assert_eq!(path_json(&path), Value::String("/home/person/skills/caf\u{FFFD}-pdf".to_string()));
    let said = json!({ "folder": path_json(&path), "files": paths_json(&[path.clone(), "/plain/file".into()]) }).to_string();
    assert!(said.contains("caf\\ufffd-pdf") || said.contains("caf\u{FFFD}-pdf"), "{said}");
    assert!(said.contains("/plain/file"));
}

#[test]
fn a_path_that_is_utf8_is_told_as_it_is() {
    let path = std::path::Path::new("/home/person/skills/pdf");
    assert_eq!(path_json(path), json!("/home/person/skills/pdf"));
    assert_eq!(paths_json(&[path.to_path_buf()]), vec![json!("/home/person/skills/pdf")]);
    assert!(paths_json(&[]).is_empty());
}
