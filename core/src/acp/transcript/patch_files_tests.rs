//! What a Thread says of the files that a call changes where its agent tells no change of its own: a patch that is handed to `apply_patch` (as a tool of its own or in a here-document of a command), and a file that is written whole
//! (the path and the text it was given, with a line of words as its result). The files that such a patch adds and deletes are looked at when the call is first told (`Tool::look_before_patch`), for the patch says no lines of a file
//! that it takes away and does not say whether one that it adds was there.

use super::*;
use serde_json::{Value, json};

/// A transcript of a Thread that works in `folder`, after the turn of the person has begun.
fn live(folder: &std::path::Path) -> Transcript {
    let mut transcript = Transcript { folder: folder.to_path_buf(), ..Transcript::default() };
    transcript.began_turn();
    transcript
}

/// A call at work that hands `apply_patch` `input`, as its agent first says it.
fn begins(id: &str, kind: &str, title: &str, input: Value) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": id, "title": title, "kind": kind, "status": "in_progress", "rawInput": input})
}

fn ends(id: &str, status: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": status})
}

/// The files that the draws say a call made: the call and the path.
fn made_of(draws: &[Draw]) -> Vec<(String, String)> {
    draws.iter().filter_map(|draw| if let Draw::Made { id, path } = draw { Some((id.clone(), path.clone())) } else { None }).collect()
}

/// The details that the end of the call is told with.
fn end_of(transcript: &mut Transcript, update: Value) -> Vec<Detail> {
    let ended: Vec<Draw> = transcript.update(&update).into_iter().filter(|draw| matches!(draw, Draw::Ended { .. })).collect();
    let [Draw::Ended { details, .. }] = &ended[..] else { panic!("one end: {ended:?}") };
    details.clone()
}

/// The files that a change names, the lines put in and the lines taken out, in the order they are told.
fn change_of(details: &[Detail]) -> (Vec<&str>, Vec<&str>, Vec<&str>) {
    let pick = |wanted: fn(&Detail) -> Option<&str>| details.iter().filter_map(wanted).collect::<Vec<&str>>();
    (
        pick(|detail| if let Detail::File(path) = detail { Some(path.as_str()) } else { None }),
        pick(|detail| if let Detail::Added(line) = detail { Some(line.as_str()) } else { None }),
        pick(|detail| if let Detail::Removed(line) = detail { Some(line.as_str()) } else { None }),
    )
}

const DELETES: &str = "*** Begin Patch\n*** Delete File: old.txt\n*** End Patch";

#[test]
fn a_file_that_a_patch_adds_is_told_as_made_when_it_is_not_there_at_the_first_telling() {
    let dir = crate::testkit::scratch::fresh("patch-adds");
    std::fs::write(dir.join("there.txt"), "was there\n").unwrap();
    let patch = "*** Begin Patch\n*** Add File: new.txt\n+one\n*** Add File: there.txt\n+x\n*** End Patch";
    let first = live(&dir).update(&begins("p1", "edit", "apply_patch", json!({"input": patch})));
    // The patch names its files as the agent writes them, which is the name of their rows: a file that was there is overwritten, and is not told as made.
    assert_eq!(made_of(&first), [("p1".to_string(), "new.txt".to_string())]);
    // A command that hands the patch to the tool in a here-document makes the same files, from where the command is run.
    let command = format!("apply_patch <<'PATCH'\n{patch}\nPATCH");
    let by_command = live(&dir).update(&begins("p2", "execute", "apply_patch", json!({"command": command, "cwd": dir.to_string_lossy()})));
    assert_eq!(made_of(&by_command), [("p2".to_string(), "new.txt".to_string())]);
    // Told again from its past, no file is told as made: they are all there by then. And a call that was first told when it had ended has nothing to be told by.
    let mut told_again = Transcript { folder: dir.clone(), ..Transcript::default() };
    assert!(made_of(&told_again.update(&begins("p3", "edit", "apply_patch", json!({"input": patch})))).is_empty());
    let mut late = begins("p4", "edit", "apply_patch", json!({"input": patch}));
    late["status"] = json!("completed");
    assert!(made_of(&live(&dir).update(&late)).is_empty());
}

#[test]
fn a_file_that_a_patch_deletes_is_told_as_the_lines_that_were_taken_out() {
    let dir = crate::testkit::scratch::fresh("patch-deletes");
    std::fs::write(dir.join("old.txt"), "alpha\nbeta\ngamma\n").unwrap();
    let mut transcript = live(&dir);
    transcript.update(&begins("d1", "edit", "apply_patch", json!({"input": DELETES})));
    // The agent takes the file away between the two tellings; its lines are what the disk had when the call was first told.
    std::fs::remove_file(dir.join("old.txt")).unwrap();
    let details = end_of(&mut transcript, ends("d1", "completed"));
    assert_eq!(change_of(&details), (vec!["old.txt"], Vec::new(), vec!["alpha", "beta", "gamma"]), "{details:?}");
}

#[test]
fn a_file_that_a_patch_would_delete_is_told_by_no_lines_where_it_could_not_be_read_or_was_not_taken_away() {
    let dir = crate::testkit::scratch::fresh("patch-deletes-not-told");
    std::fs::write(dir.join("old.txt"), "alpha\n").unwrap();
    // A call that failed took nothing away.
    let mut failed = live(&dir);
    failed.update(&begins("f1", "edit", "apply_patch", json!({"input": DELETES})));
    let details = end_of(&mut failed, ends("f1", "failed"));
    assert_eq!(change_of(&details), (Vec::new(), Vec::new(), Vec::new()), "{details:?}");
    // A session that is told again from its past is not looked at: the disk says what the file is now.
    let mut told_again = Transcript { folder: dir.clone(), ..Transcript::default() };
    told_again.update(&begins("t1", "edit", "apply_patch", json!({"input": DELETES})));
    let details = end_of(&mut told_again, ends("t1", "completed"));
    assert_eq!(change_of(&details), (Vec::new(), Vec::new(), Vec::new()), "{details:?}");
    // A file that keeps secrets is not read to be told, nor is one that is not a file of the project.
    std::fs::write(dir.join(".env"), "KEY=1\n").unwrap();
    let mut secret = live(&dir);
    secret.update(&begins("s1", "edit", "apply_patch", json!({"input": DELETES.replace("old.txt", ".env")})));
    let details = end_of(&mut secret, ends("s1", "completed"));
    assert_eq!(change_of(&details), (Vec::new(), Vec::new(), Vec::new()), "{details:?}");
}

#[test]
fn a_patch_that_a_command_hands_to_apply_patch_in_a_here_document_is_told_as_the_files_it_changes() {
    let dir = crate::testkit::scratch::fresh("patch-heredoc");
    // The shape that Codex gives when its model has no tool for the patch: two patches in one command, which make a file and change it.
    let command = "apply_patch <<'PATCH'\n*** Begin Patch\n*** Add File: notes.txt\n+ok\n*** End Patch\nPATCH\napply_patch <<'PATCH'\n*** Begin Patch\n*** Update File: notes.txt\n@@\n-ok\n+done\n*** End Patch\nPATCH";
    let mut transcript = live(&dir);
    transcript.update(&begins("c1", "execute", command, json!({"command": command, "cwd": dir.to_string_lossy()})));
    let details = end_of(&mut transcript, ends("c1", "completed"));
    assert_eq!(change_of(&details), (vec!["notes.txt", "notes.txt"], vec!["ok", "done"], vec!["ok"]), "{details:?}");
}

#[test]
fn a_command_that_only_has_the_words_of_a_patch_is_no_patch() {
    let patch = "*** Begin Patch\n*** Add File: x.txt\n+one\n*** End Patch";
    let patches = |command: &str| dialect::heredoc_patches(command);
    assert_eq!(patches(&format!("apply_patch <<'PATCH'\n{patch}\nPATCH")), [patch], "the patch is the lines between the two");
    assert_eq!(patches(&format!("cd /tmp/work && /usr/local/bin/apply_patch <<EOF\n{patch}\nEOF\necho done")), [patch], "after a command, by the path of the tool");
    assert_eq!(patches(&format!("apply_patch <<-EOF\n{patch}\n\t\tEOF")), [patch], "<<- lets tabs stand before the word that closes it");
    // The words of the tool among the arguments of another command, in the text that another command is given, and a here-string hand nothing to the tool.
    assert!(patches(&format!("grep apply_patch <<'EOF'\n{patch}\nEOF")).is_empty());
    assert!(patches(&format!("cat > p.sh <<'EOF'\napply_patch <<'PATCH'\n{patch}\nPATCH\nEOF")).is_empty());
    assert!(patches(&format!("apply_patch <<< '{patch}'")).is_empty());
    // A document that is never closed is not run; a command that has no document has no patch.
    assert!(patches(&format!("apply_patch <<'PATCH'\n{patch}")).is_empty());
    assert!(patches("apply_patch --help").is_empty());
}

/// A write of a whole file as dsh and OpenCode say it: the path and the text are what the call was given, and its result is a line of words.
fn writes(id: &str, kind: &str, title: &str, path: &str, text: &str) -> Value {
    begins(id, kind, title, json!({"file_path": path, "content": text}))
}

fn done(id: &str, words: &str) -> Value {
    json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": words}}]})
}

#[test]
fn a_file_written_whole_by_an_agent_that_tells_no_change_is_told_by_the_text_it_was_handed() {
    let dir = crate::testkit::scratch::fresh("write-told");
    let new = dir.join("new.txt").to_string_lossy().into_owned();
    // A kind that the agent leaves as `other` is read by the name that the call has: `write` is a write.
    let mut transcript = live(&dir);
    transcript.update(&writes("w1", "other", "write", &new, "one\ntwo\nthree\n"));
    let details = end_of(&mut transcript, done("w1", "Created file"));
    assert_eq!(change_of(&details), (vec![new.as_str()], vec!["one", "two", "three"], Vec::new()), "{details:?}");
    // Over a file that was there, it is the lines that differ: the file is read when the call is first told.
    std::fs::write(dir.join("kept.txt"), "one\ntwo\nthree\n").unwrap();
    let kept = dir.join("kept.txt").to_string_lossy().into_owned();
    let mut over = live(&dir);
    over.update(&writes("w2", "edit", "write", &kept, "one\nTWO\nthree\n"));
    let details = end_of(&mut over, done("w2", "Wrote file"));
    assert_eq!(change_of(&details), (vec![kept.as_str()], vec!["TWO"], vec!["two"]), "{details:?}");
}

#[test]
fn a_whole_write_that_has_its_own_diff_a_failed_one_and_one_too_long_are_told_as_they_were() {
    let dir = crate::testkit::scratch::fresh("write-told-not");
    let path = dir.join("a.txt").to_string_lossy().into_owned();
    // The agent's own diff is the change; the text that the call was given is not told over it.
    let mut own = live(&dir);
    own.update(&writes("o1", "edit", "write", &path, "one\ntwo\n"));
    let mut told = ends("o1", "completed");
    told["content"] = json!([{"type": "diff", "path": path, "oldText": null, "newText": "agent says\n"}]);
    let details = end_of(&mut own, told);
    assert_eq!(change_of(&details), (vec![path.as_str()], vec!["agent says"], Vec::new()), "{details:?}");
    // A write that failed made no change.
    let mut failed = live(&dir);
    failed.update(&writes("f1", "edit", "write", &path, "one\ntwo\n"));
    let mut broke = ends("f1", "failed");
    broke["content"] = json!([{"type": "content", "content": {"type": "text", "text": "permission denied"}}]);
    let details = end_of(&mut failed, broke);
    assert_eq!(change_of(&details).1, Vec::<&str>::new(), "{details:?}");
    // A text past the bound is told by its first lines, and by the words that count the lines that are left out (it was a row with no lines at all before).
    let long = "x\n".repeat(MOST_WRITTEN / 2 + 1);
    let mut big = live(&dir);
    big.update(&writes("b1", "edit", "write", &path, &long));
    let details = end_of(&mut big, done("b1", "Created file"));
    let (files, added, _) = change_of(&details);
    assert_eq!(files, vec![path.as_str()], "the row names the file");
    assert!(!added.is_empty() && added.iter().all(|line| *line == "x"), "a text over the bound is told by its first lines: {} lines", added.len());
    assert!(details.iter().any(|detail| matches!(detail, Detail::Cut { added: 1, removed: 0, files: 0 })), "and words count the line that is left out: {:?}", details.last());
}
