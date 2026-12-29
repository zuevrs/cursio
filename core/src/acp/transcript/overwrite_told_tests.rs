//! A file that an agent writes whole over the one that was there. The diff of such a write says no old text (Claude Code's `Write` does not read the file first, and says its diff with the end of the call), so it
//! was told as every line of the file put in and none taken out: a change of two lines in a long file was `+300` on the row and on the card at the end of the turn. The file is read once, when the call first names it
//! and before it ends, and what it held is the old text of the diff. A file that cannot be read for that, and a session that is told again from its past, are told as the agent told them.

use super::*;
use serde_json::{Value, json};

/// How Claude Code's adapter first says a `Write`: the call is at work, named in `_meta`, with the file in its input and no content yet (the text is still being made).
fn begins(path: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": "w1", "title": "Write", "kind": "edit", "status": "in_progress",
        "rawInput": {"file_path": path}, "_meta": {"claudeCode": {"toolName": "Write"}},
    })
}

/// How it ends: the diff comes with the end, and says no old text.
fn ends(path: &str, new: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "w1", "status": "completed",
        "content": [{"type": "diff", "path": path, "oldText": null, "newText": new}],
    })
}

/// A transcript of a Thread that works in `folder`, after the turn of the person has begun.
fn live(folder: &std::path::Path) -> Transcript {
    let mut transcript = Transcript { folder: folder.to_path_buf(), ..Transcript::default() };
    transcript.began_turn();
    transcript
}

/// The details that the end of the call is told with.
fn end_of(transcript: &mut Transcript, update: Value) -> Vec<Detail> {
    let ended: Vec<Draw> = transcript.update(&update).into_iter().filter(|draw| matches!(draw, Draw::Ended { .. })).collect();
    let [Draw::Ended { details, .. }] = &ended[..] else { panic!("one end: {ended:?}") };
    details.clone()
}

/// The lines told as put in and as taken out, in the order they are told.
fn lines_of(details: &[Detail]) -> (Vec<&str>, Vec<&str>) {
    let added = details.iter().filter_map(|detail| if let Detail::Added(line) = detail { Some(line.as_str()) } else { None }).collect();
    let removed = details.iter().filter_map(|detail| if let Detail::Removed(line) = detail { Some(line.as_str()) } else { None }).collect();
    (added, removed)
}

/// A write of `new` over the file `name` below `dir`, which held `old` when the call was first told: what the end of the call says of it, with the agent writing the file between the two tellings.
fn overwrite(dir: &std::path::Path, name: &str, old: &[u8], new: &str) -> Vec<Detail> {
    let file = dir.join(name);
    std::fs::write(&file, old).unwrap();
    let path = file.to_string_lossy().into_owned();
    let mut transcript = live(dir);
    transcript.update(&begins(&path));
    std::fs::write(&file, new).unwrap();
    end_of(&mut transcript, ends(&path, new))
}

#[test]
fn a_file_written_whole_over_the_one_that_was_there_is_told_as_the_lines_that_differ() {
    let dir = crate::testkit::scratch::fresh("overwrite-told");
    let details = overwrite(&dir, "lib.rs", b"one\ntwo\nthree\nfour\nfive\n", "one\n2\nthree\nfour\nfive\nsix\n");
    assert_eq!(lines_of(&details), (vec!["2", "six"], vec!["two"]), "{details:?}");
}

/// The files that the draws say a call made: the call and the path.
fn made_of(draws: &[Draw]) -> Vec<(String, String)> {
    draws.iter().filter_map(|draw| if let Draw::Made { id, path } = draw { Some((id.clone(), path.clone())) } else { None }).collect()
}

#[test]
fn a_file_that_is_not_there_when_a_whole_write_is_first_named_is_made_by_it_and_told_so_once() {
    let dir = crate::testkit::scratch::fresh("overwrite-made");
    let path = dir.join("new.rs").to_string_lossy().into_owned();
    let mut transcript = live(&dir);
    assert_eq!(made_of(&transcript.update(&begins(&path))), [("w1".to_string(), path.clone())], "the file is not there before the call writes it");
    std::fs::write(dir.join("new.rs"), "a\nb\n").unwrap();
    // The diff comes with the end of the call, when the file is there: the file is not told as made again, and all of its lines are put in.
    let draws = transcript.update(&ends(&path, "a\nb\n"));
    assert!(made_of(&draws).is_empty(), "told once");
    let ended: Vec<&Draw> = draws.iter().filter(|draw| matches!(draw, Draw::Ended { .. })).collect();
    let [Draw::Ended { details, .. }] = &ended[..] else { panic!("one end: {draws:?}") };
    assert_eq!(lines_of(details), (vec!["a", "b"], Vec::new()), "{details:?}");
}

#[test]
fn a_file_that_is_there_is_not_told_as_made_and_nor_is_one_that_an_edit_names() {
    let dir = crate::testkit::scratch::fresh("overwrite-not-made");
    std::fs::write(dir.join("there.rs"), "one\n").unwrap();
    let there = dir.join("there.rs").to_string_lossy().into_owned();
    assert!(made_of(&live(&dir).update(&begins(&there))).is_empty(), "a file that is there is overwritten");
    let missing = dir.join("missing.rs").to_string_lossy().into_owned();
    let mut edit = begins(&missing);
    edit["_meta"] = json!({"claudeCode": {"toolName": "Edit"}});
    assert!(made_of(&live(&dir).update(&edit)).is_empty(), "an edit makes no file");
    // A session that is told again from its past tells no file as made: the files are all there by then.
    let mut told_again = Transcript { folder: dir.clone(), ..Transcript::default() };
    assert!(made_of(&told_again.update(&begins(&missing))).is_empty(), "told again from the past");
}

#[test]
fn a_file_that_held_the_new_text_when_it_was_looked_at_is_told_as_the_agent_told_it() {
    // The agent wrote it before the call was first told: what the disk says then is not what the file was.
    let dir = crate::testkit::scratch::fresh("overwrite-written-already");
    let details = overwrite(&dir, "lib.rs", b"one\ntwo\n", "one\ntwo\n");
    assert_eq!(lines_of(&details), (vec!["one", "two"], Vec::new()), "{details:?}");
}

#[test]
fn a_call_first_told_when_it_ends_is_told_as_the_agent_told_it() {
    let dir = crate::testkit::scratch::fresh("overwrite-told-at-the-end");
    let file = dir.join("lib.rs");
    std::fs::write(&file, "one\ntwo\nthree\n").unwrap();
    let path = file.to_string_lossy().into_owned();
    let mut transcript = live(&dir);
    let mut end = ends(&path, "one\n2\nthree\n");
    end["kind"] = json!("edit");
    end["_meta"] = json!({"claudeCode": {"toolName": "Write"}});
    end["rawInput"] = json!({"file_path": path});
    let details = end_of(&mut transcript, end);
    assert_eq!(lines_of(&details), (vec!["one", "2", "three"], Vec::new()), "the file was written already and is not asked: {details:?}");
}

#[test]
fn a_session_told_again_from_its_past_does_not_read_the_disk_for_what_its_files_were() {
    // No turn of ours has begun: what comes is history, and the file is what later calls made it, not what it was when this one began.
    let dir = crate::testkit::scratch::fresh("overwrite-told-again");
    let file = dir.join("lib.rs");
    std::fs::write(&file, "one\ntwo\nthree\n").unwrap();
    let path = file.to_string_lossy().into_owned();
    let mut transcript = Transcript { folder: dir, ..Transcript::default() };
    transcript.update(&begins(&path));
    let details = end_of(&mut transcript, ends(&path, "one\n2\n"));
    assert_eq!(lines_of(&details), (vec!["one", "2"], Vec::new()), "{details:?}");
}

#[test]
fn a_file_below_no_folder_of_the_thread_is_not_read() {
    let (dir, other) = (crate::testkit::scratch::fresh("overwrite-folder"), crate::testkit::scratch::fresh("overwrite-elsewhere"));
    let file = other.join("lib.rs");
    std::fs::write(&file, "one\ntwo\n").unwrap();
    let path = file.to_string_lossy().into_owned();
    let mut transcript = live(&dir);
    transcript.update(&begins(&path));
    std::fs::write(&file, "one\n2\n").unwrap();
    let details = end_of(&mut transcript, ends(&path, "one\n2\n"));
    assert_eq!(lines_of(&details), (vec!["one", "2"], Vec::new()), "{details:?}");
    // A Thread that has no folder reads nothing either.
    let mut alone = Transcript::default();
    alone.began_turn();
    alone.update(&begins(&path));
    let details = end_of(&mut alone, ends(&path, "one\n2\n"));
    assert_eq!(lines_of(&details), (vec!["one", "2"], Vec::new()), "{details:?}");
}

#[test]
fn a_file_that_keeps_secrets_is_not_read_and_nor_is_one_that_is_not_text_or_is_too_large() {
    let dir = crate::testkit::scratch::fresh("overwrite-unread");
    let told = |name: &str, old: &[u8]| {
        let details = overwrite(&dir, name, old, "fresh\n");
        let (added, removed) = lines_of(&details);
        (added.iter().map(|line| line.to_string()).collect::<Vec<String>>(), removed.len())
    };
    assert_eq!(told(".env", b"KEY=1\nOTHER=2\n"), (vec!["fresh".to_string()], 0), "a dotenv file");
    assert_eq!(told("api_token.txt", b"abc\n"), (vec!["fresh".to_string()], 0), "a name that says it is a token");
    assert_eq!(told("data.bin", &[0u8, 1, 2, 3, 10, 0, 10]), (vec!["fresh".to_string()], 0), "a file with a zero byte");
    let large = "x\n".repeat(200_000);
    assert!(large.len() as u64 > MOST_BEFORE);
    assert_eq!(told("large.txt", large.as_bytes()), (vec!["fresh".to_string()], 0), "a file past what is read");
}

#[test]
fn a_call_that_does_not_write_the_file_whole_is_not_given_the_old_text() {
    // An edit says a piece of the file for its new text: a diff of that against the whole file would say that the rest of it was taken out.
    let dir = crate::testkit::scratch::fresh("overwrite-edit-not-write");
    let file = dir.join("lib.rs");
    std::fs::write(&file, "one\ntwo\nthree\n").unwrap();
    let path = file.to_string_lossy().into_owned();
    let mut transcript = live(&dir);
    let mut begin = begins(&path);
    begin["_meta"] = json!({"claudeCode": {"toolName": "Edit"}});
    transcript.update(&begin);
    let details = end_of(&mut transcript, ends(&path, "2\n"));
    assert_eq!(lines_of(&details), (vec!["2"], Vec::new()), "{details:?}");
}

#[cfg(unix)]
#[test]
fn a_link_is_not_followed_to_read_what_the_file_it_names_held() {
    let dir = crate::testkit::scratch::fresh("overwrite-link");
    std::fs::write(dir.join("target.rs"), "one\ntwo\n").unwrap();
    let link = dir.join("link.rs");
    std::os::unix::fs::symlink(dir.join("target.rs"), &link).unwrap();
    let path = link.to_string_lossy().into_owned();
    let mut transcript = live(&dir);
    transcript.update(&begins(&path));
    let details = end_of(&mut transcript, ends(&path, "one\n2\n"));
    assert_eq!(lines_of(&details), (vec!["one", "2"], Vec::new()), "{details:?}");
}

/// How Grok says a write: a call named by its title that already holds the file and the whole text, then an update that tells the diff before the file is written (its old text is empty, as it is for a file that
/// Grok makes), then the end with the same diff.
fn grok_frames(path: &str, new: &str) -> [Value; 3] {
    let diff = json!([{"type": "diff", "path": path, "oldText": "", "newText": new}]);
    [
        json!({
            "sessionUpdate": "tool_call", "toolCallId": "g1", "title": "write", "rawInput": {"content": new, "file_path": path},
            "_meta": {"x.ai/tool": {"version": 1, "name": "write", "kind": "write", "namespace": "grok_build", "label": "Write", "read_only": false}},
        }),
        json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "g1", "kind": "edit", "title": format!("Write `{path}`"), "content": diff,
            "locations": [{"path": path}], "rawInput": {"variant": "Write", "file_path": path, "content": new},
        }),
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "g1", "status": "completed", "content": diff}),
    ]
}

#[test]
fn a_file_that_grok_writes_over_the_one_that_was_there_is_told_as_the_lines_that_differ() {
    let dir = crate::testkit::scratch::fresh("overwrite-grok");
    let file = dir.join("lib.rs");
    std::fs::write(&file, "one\ntwo\nthree\nfour\nfive\n").unwrap();
    let path = file.to_string_lossy().into_owned();
    let [call, diff, done] = grok_frames(&path, "one\n2\nthree\nfour\nfive\nsix\n");
    let mut transcript = live(&dir);
    assert!(made_of(&transcript.update(&call)).is_empty(), "the file is there");
    transcript.update(&diff);
    std::fs::write(&file, "one\n2\nthree\nfour\nfive\nsix\n").unwrap();
    let details = end_of(&mut transcript, done);
    assert_eq!(lines_of(&details), (vec!["2", "six"], vec!["two"]), "{details:?}");
}

#[test]
fn a_file_that_grok_makes_is_told_as_made_once_and_all_of_its_lines_as_put_in() {
    let dir = crate::testkit::scratch::fresh("overwrite-grok-made");
    let file = dir.join("hello.py");
    let path = file.to_string_lossy().into_owned();
    let [call, diff, done] = grok_frames(&path, "print(\"hello\")\n");
    let mut transcript = live(&dir);
    assert_eq!(made_of(&transcript.update(&call)), [("g1".to_string(), path.clone())], "the file is not there when the call begins");
    assert!(made_of(&transcript.update(&diff)).is_empty(), "told once");
    std::fs::write(&file, "print(\"hello\")\n").unwrap();
    let details = end_of(&mut transcript, done);
    assert_eq!(lines_of(&details), (vec!["print(\"hello\")"], Vec::new()), "{details:?}");
}

/// How Gemini CLI says a file that it makes: the diff comes with the first frame, before the file is written, and its old text is empty.
fn gemini_create(path: &str) -> Value {
    json!({
        "sessionUpdate": "tool_call", "toolCallId": "m1", "status": "pending", "title": "Writing to hello.txt", "kind": "edit",
        "content": [{"type": "diff", "path": path, "oldText": "", "newText": "hi\n", "_meta": {"kind": "add"}}],
        "locations": [{"path": path}],
    })
}

#[test]
fn a_diff_with_an_empty_old_text_of_a_file_that_is_not_there_makes_it_and_one_of_a_file_that_is_there_does_not() {
    let dir = crate::testkit::scratch::fresh("overwrite-gemini");
    let missing = dir.join("hello.txt").to_string_lossy().into_owned();
    assert_eq!(made_of(&live(&dir).update(&gemini_create(&missing))), [("m1".to_string(), missing.clone())]);
    std::fs::write(dir.join("there.txt"), "old\n").unwrap();
    let there = dir.join("there.txt").to_string_lossy().into_owned();
    assert!(made_of(&live(&dir).update(&gemini_create(&there))).is_empty(), "a file that is there is not made");
}

/// How Antigravity asks to write a file: the call carries its diff with no old text at all, and names the file in its places and in an input whose keys begin with capitals.
fn antigravity_frames(path: &str, new: &str) -> [Value; 2] {
    let frame = |update: &str, status: &str| {
        json!({
            "sessionUpdate": update, "toolCallId": "a1", "name": "write_file", "title": "File lib.rs",
            "kind": "edit", "status": status, "locations": [{"path": path}], "rawInput": {"Content": new, "Path": path},
            "content": [{"type": "diff", "path": path, "newText": new}],
        })
    };
    [frame("tool_call", "pending"), frame("tool_call_update", "completed")]
}

#[test]
fn a_file_that_antigravity_writes_over_the_one_that_was_there_is_told_as_the_lines_that_differ() {
    let dir = crate::testkit::scratch::fresh("overwrite-antigravity");
    let file = dir.join("lib.rs");
    std::fs::write(&file, "one\ntwo\nthree\nfour\nfive\n").unwrap();
    let path = file.to_string_lossy().into_owned();
    let [asked, done] = antigravity_frames(&path, "one\n2\nthree\nfour\nfive\nsix\n");
    let mut transcript = live(&dir);
    assert!(made_of(&transcript.update(&asked)).is_empty(), "the file is there");
    std::fs::write(&file, "one\n2\nthree\nfour\nfive\nsix\n").unwrap();
    let details = end_of(&mut transcript, done);
    assert_eq!(lines_of(&details), (vec!["2", "six"], vec!["two"]), "{details:?}");
}

#[test]
fn a_file_that_antigravity_makes_is_told_as_made_once_and_all_of_its_lines_as_put_in() {
    let dir = crate::testkit::scratch::fresh("overwrite-antigravity-made");
    let file = dir.join("hello.txt");
    let path = file.to_string_lossy().into_owned();
    let [asked, done] = antigravity_frames(&path, "hi\n");
    let mut transcript = live(&dir);
    assert_eq!(made_of(&transcript.update(&asked)), [("a1".to_string(), path.clone())], "the file is not there when the call asks");
    std::fs::write(&file, "hi\n").unwrap();
    let draws = transcript.update(&done);
    assert!(made_of(&draws).is_empty(), "told once");
    let ended: Vec<&Draw> = draws.iter().filter(|draw| matches!(draw, Draw::Ended { .. })).collect();
    let [Draw::Ended { details, .. }] = &ended[..] else { panic!("one end: {draws:?}") };
    assert_eq!(lines_of(details), (vec!["hi"], Vec::new()), "{details:?}");
}

#[test]
fn a_call_is_a_whole_write_by_what_it_was_handed_unless_that_is_a_piece_to_find_or_a_patch() {
    let writes = |kind: &str, input: Value| Tool { kind: kind.to_string(), input: Some(input), ..Tool::default() }.writes_whole();
    assert!(writes("edit", json!({"file_path": "a.rs", "content": "x\n"})));
    assert!(writes("edit", json!({"Path": "a.rs", "Content": "x\n"})), "keys that begin with capitals");
    assert!(writes("edit", json!({"path": "a.rs", "file_text": "x\n"})));
    assert!(!writes("edit", json!({"file_path": "a.rs", "old_string": "x", "new_string": "y"})), "a piece to find");
    assert!(!writes("edit", json!({"path": "a.rs", "content": "x\n", "old_str": "y"})), "a piece to find beside a text");
    assert!(!writes("edit", json!({"path": "a.rs", "patch": "*** Begin Patch"})), "a patch");
    assert!(!writes("edit", json!({"path": "a.rs", "content": "x\n", "edits": []})), "a list of edits");
    assert!(!writes("edit", json!({"path": "a.rs"})), "a call that names no text");
    assert!(!writes("execute", json!({"content": "x\n"})), "a call that is no edit");
    assert!(!Tool { kind: "edit".to_string(), input: Some(json!("content")), ..Tool::default() }.writes_whole(), "an input that is no object");
}
