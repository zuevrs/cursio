//! Which rows of the Sessions list are in one group when the way is a folder or a project and the agents wrote the folder in other words (the audit
//! `night_text_folding_and_unicode_search`): on Windows `C:\Work\App`, `c:/work/app`, `C:\WORK\APP\` and `\\?\C:\Work\App` are one folder, and on a Unix two spellings of a name are two names.

use super::*;
use std::time::Duration;

fn row_in(at: usize, place: Where) -> Row {
    let updated = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000 - at as u64));
    Row { at, updated, agent: "Codex".to_string(), phase: Phase::Earlier, place, mine: None }
}

fn ran_in(at: usize, cwd: &str) -> Row {
    row_in(at, folder_of(Path::new(cwd)))
}

fn project_at(at: usize, root: &str) -> Row {
    row_in(at, Where { project: root.to_string(), project_name: projects::name_of(Path::new(root)), ..Where::default() })
}

/// The rows of each group that a way makes of `rows`, in the order of the groups.
fn grouped(by: GroupBy, rows: &[Row]) -> Vec<Vec<usize>> {
    let refs: Vec<&Row> = rows.iter().collect();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    auto_sections(by, &refs, now, 0).into_iter().map(|(section, _)| section.rows).collect()
}

#[cfg(windows)]
#[test]
fn the_sessions_of_one_folder_are_one_group_in_whatever_words_an_agent_wrote_it() {
    let rows = [
        ran_in(0, r"C:\Work\App"),
        ran_in(1, "c:/work/app"),
        ran_in(2, r"\\?\C:\Work\App"),
        ran_in(3, r"C:\WORK\APP\"),
        ran_in(4, r"C:\Work\Other"),
        ran_in(5, "C:\\\u{420}\u{430}\u{431}\u{43e}\u{442}\u{430}"),
        ran_in(6, "c:/\u{420}\u{410}\u{411}\u{41e}\u{422}\u{410}"),
    ];
    assert_eq!(grouped(GroupBy::Folder, &rows), vec![vec![0, 1, 2, 3], vec![4], vec![5, 6]]);
}

#[cfg(windows)]
#[test]
fn the_sessions_of_one_project_are_one_group_in_whatever_words_the_root_was_written() {
    let rows = [project_at(0, r"C:\Work\App"), project_at(1, "c:/work/app"), project_at(2, r"\\?\C:\Work\App"), project_at(3, r"C:\Work\Other")];
    assert_eq!(grouped(GroupBy::Project, &rows), vec![vec![0, 1, 2], vec![3]]);
}

/// A folder that an agent wrote as a Unix path (a session of a WSL distribution or of another computer, on Windows too) is told apart by its case, as it always was: only a path with a drive or a share is read as Windows reads it.
#[test]
fn two_spellings_of_a_unix_path_are_two_groups_and_one_spelling_is_one_on_every_system() {
    let rows = [ran_in(0, "/work/App"), ran_in(1, "/work/app"), ran_in(2, "/work/App")];
    assert_eq!(grouped(GroupBy::Folder, &rows), vec![vec![0, 2], vec![1]]);
    let roots = [project_at(0, "/work/App"), project_at(1, "/work/app"), project_at(2, "/work/App")];
    assert_eq!(grouped(GroupBy::Project, &roots), vec![vec![0, 2], vec![1]]);
}

/// Ten thousand sessions in five hundred folders are put in their groups within a few seconds of the processor (the way that reads a folder as Windows reads it makes its key once for each row, not once for each pair).
#[test]
fn ten_thousand_sessions_are_put_in_groups_within_the_bound() {
    use crate::testkit::text_folding_pairs as pairs;
    let rows: Vec<Row> = (0..10_000).map(|at| ran_in(at, &format!(r"C:\Work\Project{}\App", at % 500))).collect();
    pairs::within("session groups", 10, || {
        assert_eq!(grouped(GroupBy::Folder, &rows).len(), 500);
    });
}
