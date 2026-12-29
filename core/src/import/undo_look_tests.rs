//! Taking an import back decides whether the config was changed since on the text that it replaces (b4550): the look and the write are one step, under the turn that `install::rewrite` holds
//! on the folder. A look that was made before the undo read what to put back could be older than the file, and a change that came in between would be written over without a word.

// Used by the test below only, which needs a pipe that is a file in a folder (a Unix has them): in a build for Windows nothing would use it.
#[cfg(unix)]
use super::*;

/// The undo of an import whose config was changed by somebody else AFTER the undo had looked at it and BEFORE it wrote: what was kept to put back is a pipe, so that the test is exactly
/// between the two. Opening the pipe for writing waits for the undo to open it for reading, which it does once it has looked at the config; the test then changes the config and
/// lets the undo have its text.
#[cfg(unix)]
#[test]
fn a_config_that_changed_while_the_undo_was_reading_what_to_put_back_is_kept_in_a_copy_and_told() {
    use std::io::Write as _;
    const IMPORTED: &str = "font_size = 15\n";
    const BEFORE: &str = "font_size = 13\n";
    const LATER: &str = "font_size = 15\ntheme = \"mine\"\n";
    let root = crate::testkit::scratch::Scratch::new("undo-late");
    root.create();
    let (config, data, pipe) = (root.join("config.toml"), root.join("data"), root.join("older-config"));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(&config, IMPORTED).unwrap();
    let named = std::ffi::CString::new(pipe.to_str().unwrap()).unwrap();
    // SAFETY: a valid, nul-terminated path; mkfifo makes a file and touches nothing else.
    assert_eq!(unsafe { libc::mkfifo(named.as_ptr(), 0o600) }, 0, "a pipe for the test");
    let record = serde_json::json!({ "config": config, "backup": pipe, "scheme_file": null, "after": crate::sha256::hex(IMPORTED.as_bytes()) });
    std::fs::write(data.join("import-undo.json"), record.to_string()).unwrap();

    let (changing, handing) = (config.clone(), pipe.clone());
    let person = std::thread::spawn(move || {
        let mut writing = std::fs::OpenOptions::new().write(true).open(&handing).unwrap();
        std::fs::write(&changing, LATER).unwrap();
        writing.write_all(BEFORE.as_bytes()).unwrap();
    });
    let said = undo_in(&data, 1_791_900_100).unwrap();
    person.join().unwrap();

    assert_eq!(std::fs::read_to_string(&config).unwrap(), BEFORE, "the config is as it was before the import: {said}");
    let copies: Vec<PathBuf> = std::fs::read_dir(&*root)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("config.toml.cursio-backup-")))
        .collect();
    let [copy] = &copies[..] else { panic!("one copy of the config as it was changed, with its time in the name: {copies:?}") };
    assert_eq!(std::fs::read_to_string(copy).unwrap(), LATER, "what came in between is kept whole");
}
