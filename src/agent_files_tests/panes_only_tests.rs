//! On Windows the line of a hook that an agent is given is written with two places as they are (this program and the file of the server's socket), and where a name in one of them has a
//! mark that a shell reads by its own rules (`&`, `%`, `$`: the name of a home can have any of them) the line is for panes only, and the hooks of an agent that is started outside one say
//! nothing (`hooks::silent_places`, which `cursio doctor` reads). `install` and `status` did not say it: they said `added` and `installed`. The places come from `CURSIO_HOME`, so each
//! case runs in a child (`run_child_with`) with a data folder of its own whose name is the case.

use super::states::{child_folder, run_child_with};

const SAYS: &str = "for panes only: a character of the path cannot be written in the line";

#[test]
fn a_name_that_a_shell_reads_is_told_to_the_person_who_is_told_that_the_hooks_are_in_and_a_name_that_it_does_not_is_not() {
    if let Some(folder) = child_folder() {
        let silent = std::env::var("CURSIO_PANES_ONLY").is_ok_and(|said| said == "yes");
        assert_eq!(!crate::hooks::silent_places().is_empty(), silent, "the places of this case: {:?}", crate::config::data_dir());
        let (lines, problem) = crate::install::change_for("install", "claude");
        assert_eq!(problem, None, "{lines:?}");
        assert!(lines[0].starts_with("added Cursio's hooks to "), "{lines:?}");
        assert_eq!(lines[0].ends_with(SAYS), silent, "the added line: {lines:?}");
        let (status, problem) = crate::install::change_for("status", "claude");
        assert_eq!(problem, None, "{status:?}");
        assert!(status[0].starts_with("installed in "), "{status:?}");
        assert_eq!(status[0].ends_with(SAYS), silent, "the status: {status:?}");
        // The second install finds the hooks there and says so, with the same word about them.
        let (again, _) = crate::install::change_for("install", "claude");
        assert!(again[0].contains("already has Cursio's hooks"), "{again:?}");
        assert_eq!(again[0].ends_with(SAYS), silent, "the second install: {again:?}");
        // A folder that the window names is given the same line, and says the same of it.
        let other = folder.join("other-claude");
        std::fs::create_dir_all(&other).unwrap();
        let (named, problem) = crate::install::change_in_folder("install", "claude", &other);
        assert_eq!(problem, None, "{named:?}");
        assert!(named[0].starts_with("added Cursio's hooks to "), "{named:?}");
        assert_eq!(named[0].ends_with(SAYS), silent, "the folder that was named: {named:?}");
        // Taking them out says nothing of the line that is gone.
        let (out, _) = crate::install::change_for("uninstall", "claude");
        assert!(out[0].starts_with("took Cursio's hooks out of ") && !out[0].contains(SAYS), "{out:?}");
        let _ = folder;
        return;
    }
    let base = std::env::temp_dir().join(format!("cursio-agent-files-panes-only-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    // The names in the row of the finding, and an apostrophe, which the line has written since b2466 and is no reason.
    for (at, (name, silent)) in [("R&D Team", "yes"), ("Fifty%Off", "yes"), ("Cash$Money", "yes"), ("Sean O'Brien", "no"), ("Plain Folder", "no")].into_iter().enumerate() {
        let folder = base.join(format!("case-{at}"));
        std::fs::create_dir_all(folder.join("home")).unwrap();
        let data = folder.join(name);
        std::fs::create_dir_all(&data).unwrap();
        run_child_with(
            "agent_files_tests::panes_only_tests::a_name_that_a_shell_reads_is_told_to_the_person_who_is_told_that_the_hooks_are_in_and_a_name_that_it_does_not_is_not",
            &folder,
            &folder.join("home"),
            &[("CURSIO_HOME", data.as_path()), ("CURSIO_PANES_ONLY", std::path::Path::new(silent))],
        );
    }
    let _ = std::fs::remove_dir_all(&base);
}
