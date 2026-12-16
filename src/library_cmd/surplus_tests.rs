//! A word that a library verb does not take is refused before anything is done. `remove server alpha beta` took `alpha` away, ended with 0 and said nothing of `beta`, which stayed in
//! the library and in every agent. Each test has a home of its own.

use super::*;
use std::path::PathBuf;

fn fixture(name: &str) -> (PathBuf, Folders, Library) {
    let home = std::env::temp_dir().join(format!("cursio-library-surplus-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    for folder in [".claude", ".codex", ".cursor"] {
        std::fs::create_dir_all(home.join(folder)).unwrap();
    }
    let home = crate::os_fs::canonical(&home).unwrap();
    (home.clone(), Folders::under(&home), Library::at(home.join("lib")))
}

fn run(library: &Library, folders: &Folders, line: &str) -> (i32, String, String) {
    let mut said = Said::default();
    let code = run_with(library, folders, &crate::library::split_words(line).unwrap(), &mut said);
    (code, said.out, said.err)
}

#[test]
fn a_second_name_after_remove_is_refused_and_nothing_is_taken_away() {
    let (_home, folders, library) = fixture("remove");
    for line in ["add server alpha -- npx -y alpha", "add server beta -- npx -y beta"] {
        let (code, out, err) = run(&library, &folders, line);
        assert_eq!((code, err.as_str()), (0, ""), "{line}: {out}");
    }

    let (code, out, err) = run(&library, &folders, "remove server alpha beta");
    assert_eq!(code, 2, "{out}{err}");
    assert_eq!(out, "", "a refused command writes nothing to the answer");
    assert!(err.contains("`beta` is not wanted after `remove server alpha`"), "{err}");
    assert!(library.server("alpha").is_ok() && library.server("beta").is_ok(), "the refused command took a server away");

    // One name at a time still works.
    let (code, _, err) = run(&library, &folders, "remove server alpha");
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(library.server("alpha").is_err() && library.server("beta").is_ok());
}

#[test]
fn the_word_a_verb_did_not_take_is_named_with_what_came_before_it() {
    let said = |line: &str| surplus(&crate::library::split_words(line).unwrap());
    assert_eq!(said("list skill extra").as_deref(), Some("`extra` is not wanted after `list skill` (cursio library --help)"));
    assert!(said("show prompt fix more").is_some_and(|why| why.starts_with("`more` is not wanted after `show prompt fix`")));
    assert!(said("add prompt fix text").is_some_and(|why| why.starts_with("`text` is not wanted after `add prompt fix`")));
    // `install` and `uninstall` take several names and `import` reads its own words; the rest take what they were given.
    for line in ["install skill a b c", "uninstall server a b", "import --agent claude", "list", "list skill", "show server docs", "add server docs", "remove skill a"] {
        assert_eq!(said(line), None, "{line}");
    }
}

#[test]
fn a_surplus_word_ends_the_command_with_2_before_it_reads_anything() {
    let (_home, folders, library) = fixture("show");
    let (code, out, err) = run(&library, &folders, "show prompt fix more");
    assert_eq!((code, out.as_str()), (2, ""));
    assert!(err.starts_with("cursio library: `more` is not wanted after `show prompt fix`"), "{err}");
}
