//! What putting a turn's diffs back does with a file that the turn MADE (b1903, the Windows laptop). Where the turn has no checkpoint (the Thread said `Undo off`), `Undo All`
//! goes to the diffs of the turn and writes the files back by them: a file that the agent wrote whole is nothing but added lines, so taking them out left it as an empty file,
//! which is neither what it was (there was none) nor what the agent wrote. A file that the turn made is put back as it was or left alone, and never emptied.

use super::*;

/// What is at `path`: nothing, or the text of the file.
fn found(path: &std::path::Path) -> Option<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => panic!("{}: {error}", path.display()),
    }
}

#[test]
fn a_file_that_the_turn_made_is_never_left_empty_when_its_diffs_are_put_back() {
    let made_text = "made by the agent\nin its turn\n";
    for (way, name) in [("the whole turn", "turn"), ("what does not conflict", "nonconflicting"), ("one hunk", "one")] {
        let dir = crate::testkit::scratch::fresh(&format!("made-file-{name}"));
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        std::fs::write(dir.join("README.md"), "# Title\nThe line that the agent added.\n").unwrap();
        std::fs::write(dir.join("docs").join("made_by_agent.txt"), made_text).unwrap();
        // The diffs of the turn, as its Thread has them: a line added to the README, and a file written whole.
        let readme = hunks_from_details(Some("README.md"), &[Detail::Same("# Title".into()), Detail::Added("The line that the agent added.".into())]);
        let made = hunks_from_details(Some("docs/made_by_agent.txt"), &[Detail::Added("made by the agent".into()), Detail::Added("in its turn".into())]);
        assert_eq!((readme.len(), made.len()), (1, 1), "{way}: one hunk for each file");
        match name {
            "turn" => {
                let turn: Vec<(Option<String>, ToolHunk)> = readme.into_iter().chain(made).map(|hunk| (None, hunk)).collect();
                revert_turn_hunks(&dir, &turn).unwrap();
            }
            "nonconflicting" => {
                let turn: Vec<(Option<String>, ToolHunk)> = readme.into_iter().chain(made).map(|hunk| (None, hunk)).collect();
                revert_nonconflicting_turn_hunks(&dir, &turn);
            }
            _ => {
                // A refusal is an answer too: the person is told, and the file is not touched.
                let _ = revert_hunk(&dir, None, &made[0]);
            }
        }
        if name != "one" {
            assert_eq!(found(&dir.join("README.md")).as_deref(), Some("# Title\n"), "{way}: the line that the agent added to a file that was there is taken out");
        }
        let after = found(&dir.join("docs").join("made_by_agent.txt"));
        assert!(
            after.is_none() || after.as_deref() == Some(made_text),
            "{way}: a file that the agent made is put back as it was (gone) or left alone, and not emptied: {after:?}"
        );
    }
}
