//! Undo All and a file that the agent MADE (b2161, his word: Undo All takes it away, on every system, as it does on the Mac). A Thread goes back by the two checkpoints of the turn
//! (`read`, then `undo`): the file is new in the end one, so the undo deletes it, and the line under the turn counts it among the files put back. The diffs of the turn are the way
//! back only where the turn has no checkpoint (`chat_ui::view_hunks::revert_turn_changes`): there a file that they would leave empty is left as it is, for they do not say
//! whether it was made (`chat_tools::made_file_tests`).

use super::*;

/// A new repository in `dir` that puts a file back with the line ends it was written with.
fn init(dir: &Path) {
    for args in [&["init", "-q"][..], &["config", "core.autocrlf", "false"][..]] {
        assert!(std::process::Command::new("git").args(args).current_dir(dir).status().unwrap().success(), "git {args:?}");
    }
}

#[test]
fn undo_all_takes_away_the_files_the_agent_made_and_puts_back_the_one_it_changed() {
    let dir = crate::testkit::scratch::fresh("undo-all-made");
    init(&dir);
    std::fs::write(dir.join("changed.txt"), "before\n").unwrap();
    let scope = "chat-b2161";
    let start = crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap().expect("the start of the turn is kept");
    // What the agent did: changed a file, wrote one whole, and wrote one in a folder that it made along with it.
    std::fs::write(dir.join("changed.txt"), "after\n").unwrap();
    std::fs::write(dir.join("made.txt"), "the agent wrote this\n").unwrap();
    std::fs::create_dir_all(dir.join("made folder")).unwrap();
    std::fs::write(dir.join("made folder").join("deeper.txt"), "and this\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

    let turn = Turn { root: dir.clone(), scope: scope.into(), n: start.turn.expect("a turn number") };
    let reading = read(&turn).unwrap();
    assert_eq!(reading.put_back, ["changed.txt"], "{reading:?}");
    assert_eq!(reading.delete, ["made folder/deeper.txt", "made.txt"], "what the question before the undo says it takes away: the files that the agent made");
    assert_eq!(reading.would_write(false), 3);

    let report = undo(&turn.root, &reading.start, &reading.end, &[]).unwrap();
    assert_eq!(report.deleted, ["made folder/deeper.txt", "made.txt"], "{report:?}");
    assert!(!dir.join("made.txt").exists(), "the file that the agent made is gone, and not left empty");
    assert!(!dir.join("made folder").exists(), "and so is the folder that it made, which is empty now");
    assert_eq!(std::fs::read_to_string(dir.join("changed.txt")).unwrap(), "before\n", "the file that it changed is as it was");
    assert_eq!(restored_words(&report), "3 files restored", "the line under the turn counts the files that were taken away with the ones that were put back");

    let _ = std::fs::remove_dir_all(&dir);
}
