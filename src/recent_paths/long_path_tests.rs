//! A path that a line names in the long form of Windows (`\\?\C:\Users\me\x.md`: how Windows spells a path of more than 259 letters, and how tools print the folder of one) is a path
//! of the list of recent paths: the `?` of its mark is no pattern. It was read as one, so a path named so was never offered, and a `?` in the name itself is still a pattern.

use super::*;

fn run(line: &str) -> Run {
    Run { at: 1, folder: r"C:\work".to_string(), line: line.to_string(), exit: Some(0) }
}

/// What the list holds for a command `line` when the paths `there` are on the disk.
fn found(line: &str, there: &[&str]) -> Vec<String> {
    let there: HashSet<PathBuf> = there.iter().map(PathBuf::from).collect();
    let runs = [run(line)];
    recent(&Sources { panes: &[], runs: &runs, home: None }, &|path| there.contains(path)).iter().map(|path| path.display().to_string()).collect()
}

#[test]
fn a_path_in_the_long_form_of_windows_is_found_with_quotes_and_without_and_a_question_mark_in_its_name_is_still_a_pattern() {
    // Both are of a disk of this computer: a share in this form (`\\?\UNC\server\share\a.txt`) is not asked about, and is not offered (`far_paths_tests`).
    let (disk, other) = (r"\\?\C:\Users\me\My Docs\notes.md", r"\\?\D:\a.txt");
    let all = [disk, other, r"\\?\C:\Users\me\n?tes.md", r"C:\work"];
    assert_eq!(found(&format!(r#"notepad "{disk}" {other}"#), &all), [disk, other, r"C:\work"], "the `?` of the mark is no pattern");
    assert_eq!(found(r"notepad \\?\C:\Users\me\n?tes.md", &all), [r"C:\work"], "a `?` in a name is one");
}
