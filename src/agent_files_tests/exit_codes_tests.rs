//! The exit code of `cursio hooks install|uninstall|status` for a settings file that cannot be read, as the other commands have it
//! (`cli_contract_tests`: 0 when it did what was asked or said how things stand, 1 when something was wrong with what it works on, 2 for
//! words it does not know). The command finds the files from the home of the process, so the case runs in a child with a home of its own
//! (`run_child_with`); the words each verb says are looked at by the matrices, and here only the code and that the file is untouched.

use super::states::{child_folder, run_child_with};

fn code(verb: &str, args: &[&str]) -> i32 {
    crate::install::command(verb, &args.iter().map(|word| word.to_string()).collect::<Vec<_>>())
}

#[cfg_attr(windows, ignore = "the test sets HOME to its own folder, and Windows programs read USERPROFILE for the home, so the home is the person's own")]
#[test]
fn every_verb_exits_1_for_settings_it_cannot_read_and_0_when_it_can_say_how_they_stand() {
    if let Some(folder) = child_folder() {
        let settings = folder.join("home").join(".claude").join("settings.json");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();

        // a file that is fine and has nothing of Cursio's: every verb does what is asked, and says how things stand
        std::fs::write(&settings, "{}\n").unwrap();
        assert_eq!(code("status", &["claude"]), 0, "status of settings that are fine");
        assert_eq!(code("install", &["claude", "--dry-run"]), 0);
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), "{}\n", "a dry run changed the file");
        assert_eq!(code("install", &["claude"]), 0);
        assert_eq!(code("status", &["claude"]), 0);
        assert_eq!(code("install", &["claude"]), 0, "a second install");
        assert_eq!(code("uninstall", &["claude"]), 0);
        assert_eq!(code("uninstall", &["claude"]), 0, "a second uninstall");

        // a file that is not JSON: nothing is changed, and every verb says so with the code 1
        let broken = "{ // a comment is not JSON\n}\n";
        std::fs::write(&settings, broken).unwrap();
        for verb in ["status", "install", "uninstall"] {
            assert_eq!(code(verb, &["claude"]), 1, "{verb} of settings that are not JSON");
            assert_eq!(std::fs::read_to_string(&settings).unwrap(), broken, "{verb} changed settings that it could not read");
        }
        assert_eq!(code("install", &["claude", "--dry-run"]), 1, "a dry run of settings that are not JSON");
        assert_eq!(code("status", &[]), 1, "no agent named: the one that is here is the one that is wrong");

        // a folder where the file should be
        std::fs::remove_file(&settings).unwrap();
        std::fs::create_dir(&settings).unwrap();
        for verb in ["status", "install", "uninstall"] {
            assert_eq!(code(verb, &["claude"]), 1, "{verb} with a folder where the settings are");
        }
        assert!(settings.is_dir(), "the folder was replaced");
        std::fs::remove_dir(&settings).unwrap();

        // words that it does not know are the person's mistake, and code 2
        assert_eq!(code("install", &["claude", "--bogus"]), 2);
        assert_eq!(code("status", &["claude", "--no-trust"]), 2, "--no-trust is a word of install only");
        assert_eq!(code("uninstall", &["nobody"]), 2);
        assert!(!settings.exists(), "a word that was not understood made a file");
        return;
    }
    let folder = std::env::temp_dir().join(format!("cursio-agent-files-exit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("home")).unwrap();
    run_child_with("agent_files_tests::exit_codes_tests::every_verb_exits_1_for_settings_it_cannot_read_and_0_when_it_can_say_how_they_stand", &folder, &folder.join("home"), &[]);
    let _ = std::fs::remove_dir_all(&folder);
}
