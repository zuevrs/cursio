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

/// The three ways that a turn's diffs are put back, each given the hunks of the turn: a line added to the README, and a file written whole with the lines of `text` (`made` says whether the
/// call told that it made it). What it does for the way.
fn put_back(way: &str, dir: &std::path::Path, made: bool, text: &str) -> Result<std::path::PathBuf, String> {
    let readme = hunks_from_details(Some("README.md"), &[Detail::Same("# Title".into()), Detail::Added("The line that the agent added.".into())]);
    let written: Vec<Detail> = text.lines().map(|line| Detail::Added(line.into())).collect();
    let mut file = hunks_from_details(Some("docs/made_by_agent.txt"), &written);
    file[0].made = made;
    match way {
        "turn" => {
            let turn: Vec<(Option<String>, ToolHunk)> = readme.into_iter().chain(file).map(|hunk| (None, hunk)).collect();
            revert_turn_hunks_marking(dir, &turn).map(|(_, put)| if put[1] { dir.join("docs").join("made_by_agent.txt") } else { std::path::PathBuf::new() })
        }
        "nonconflicting" => {
            let turn: Vec<(Option<String>, ToolHunk)> = readme.into_iter().chain(file).map(|hunk| (None, hunk)).collect();
            revert_nonconflicting_turn_hunks(dir, &turn);
            Ok(std::path::PathBuf::new())
        }
        _ => revert_hunk(dir, None, &file[0]),
    }
}

/// A folder as the turn left it: the README with its line, and the file that was written whole.
fn left_by_the_turn(name: &str, made_text: &str) -> std::path::PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("made-file-{name}"));
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(dir.join("README.md"), "# Title\nThe line that the agent added.\n").unwrap();
    std::fs::write(dir.join("docs").join("made_by_agent.txt"), made_text).unwrap();
    dir
}

/// A file that the call told it made (`ToolHunk::made`) was not there before the turn: `Undo All` (the whole turn, and what does not conflict) takes it away, which is the way back that the
/// person has. One hunk that is rejected on its own leaves it as it is, whole, and says why: a hunk that is taken back may be accepted again, and a file that is gone cannot be.
#[test]
fn a_file_that_the_call_made_is_taken_away_when_its_diffs_are_put_back() {
    let made_text = "made by the agent\nin its turn\n";
    for (way, name) in [("the whole turn", "turn"), ("what does not conflict", "nonconflicting"), ("one hunk", "one")] {
        let dir = left_by_the_turn(&format!("away-{name}"), made_text);
        let done = put_back(name, &dir, true, made_text);
        let after = found(&dir.join("docs").join("made_by_agent.txt"));
        if name == "one" {
            assert_eq!(after.as_deref(), Some(made_text), "{way}: a hunk that is rejected on its own leaves the file as it is, and not emptied");
            assert!(done.is_err_and(|words| words.contains("was made in this turn")), "{way}: and the person is told why");
            continue;
        }
        assert_eq!(after, None, "{way}: a file that the turn made was not there before, and is not there after: {done:?}");
        if name == "turn" {
            assert!(done.is_ok_and(|taken| !taken.as_os_str().is_empty()), "{way}: and the hunk of it is told as put back, for the window marks it so");
        }
        assert_eq!(found(&dir.join("README.md")).as_deref(), Some("# Title\n"), "{way}: the line that the agent added to a file that was there is taken out");
    }
}

#[test]
fn a_file_that_is_not_known_to_be_made_is_left_as_it_is_and_the_words_say_why() {
    let made_text = "written whole by the agent\nover what was there\n";
    for (way, name) in [("the whole turn", "turn"), ("what does not conflict", "nonconflicting"), ("one hunk", "one")] {
        let dir = left_by_the_turn(&format!("left-{name}"), made_text);
        let done = put_back(name, &dir, false, made_text);
        assert_eq!(found(&dir.join("docs").join("made_by_agent.txt")).as_deref(), Some(made_text), "{way}: an overwrite says no old text, as a new file does: what it was is not known, and what the agent wrote stays");
        if name == "one" {
            assert_eq!(done, Err(left_words("docs/made_by_agent.txt")), "{way}: and the person is told that it is left, and why");
        }
    }
    let words = left_words("docs/made_by_agent.txt");
    assert!(words.contains("docs/made_by_agent.txt") && words.contains("written whole") && !words.contains("was made"), "the words do not say that a file that may have been there was made: {words}");
}
