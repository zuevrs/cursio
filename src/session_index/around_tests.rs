//! The messages that stand next to a hit (`Index::around`), for the preview under the row that is lit: only what the index holds, only words that were said, none for a hit that the index no
//! longer holds as the hit saw it or that this window may no longer look through.

use super::*;
use serde_json::json;
use std::io::Write as _;

fn said(who: Who, at: u32, text: &str) -> Said {
    Said { who, at: NonZeroU32::new(at), text: text.into() }
}

fn thread(file: PathBuf, len: u64, messages: Vec<Said>) -> Arc<Record> {
    Arc::new(Record { product: Product::Claude, id: "t1".to_string(), cwd: "/work/app".to_string(), title: "Warm it".to_string(), at: 5_000, file, len, stamp: 2, messages })
}

fn talk() -> Vec<Said> {
    vec![
        said(Who::You, 100, "start"),
        said(Who::Agent, 110, "a plan"),
        said(Who::You, 120, "warm the cache"),
        said(Who::Agent, 130, "done"),
        said(Who::You, 0, "thanks"),
        said(Who::Agent, 150, "bye"),
    ]
}

fn first_hit(index: &Index, query: &str) -> Hit {
    index.search_beyond(&Words::parse(query).unwrap(), 4, &[], &[]).hits.remove(0)
}

fn texts(near: &[Near]) -> Vec<&str> {
    near.iter().map(|near| near.text.as_str()).collect()
}

#[test]
fn the_neighbours_are_the_messages_before_and_after_in_order_with_who_said_them_and_when() {
    let index = Index::build(vec![thread(std::env::current_exe().unwrap(), 1, talk())]);
    let hit = first_hit(&index, "cache");
    assert_eq!(hit.place, 2);
    let around = index.around(&hit, None, 2).expect("a preview");
    assert_eq!((around.found.text.as_str(), around.found.who, around.found.said_at), ("warm the cache", Who::You, Some(120)), "the message that was found stands in the middle, with its own time");
    assert_eq!(texts(&around.before), ["start", "a plan"], "the oldest first, so that the last of them is the one next to the message");
    assert_eq!(texts(&around.after), ["done", "thanks"], "the nearest first");
    assert_eq!((around.before[1].who, around.before[1].said_at), (Who::Agent, Some(110)));
    assert_eq!((around.after[1].who, around.after[1].said_at), (Who::You, None), "a message with no time says none");
    let one = index.around(&hit, None, 1).unwrap();
    assert_eq!((texts(&one.before), texts(&one.after)), (vec!["a plan"], vec!["done"]));
    assert!(index.around(&hit, None, 0).unwrap().is_empty());
}

#[test]
fn at_the_ends_of_a_thread_there_is_nothing_beyond_them() {
    let index = Index::build(vec![thread(std::env::current_exe().unwrap(), 1, talk())]);
    let first = index.around(&first_hit(&index, "start"), None, 3).unwrap();
    assert!(first.before.is_empty());
    assert_eq!(texts(&first.after), ["a plan", "warm the cache", "done"]);
    let last = index.around(&first_hit(&index, "bye"), None, 3).unwrap();
    assert!(last.after.is_empty());
    assert_eq!(texts(&last.before), ["warm the cache", "done", "thanks"]);
}

#[test]
fn a_neighbour_is_one_line_and_a_long_one_is_cut() {
    let long = format!("first line\n\n  second   line {}", "word ".repeat(200));
    let index = Index::build(vec![thread(std::env::current_exe().unwrap(), 1, vec![said(Who::You, 1, "warm the cache"), said(Who::Agent, 2, &long)])]);
    let around = index.around(&first_hit(&index, "cache"), None, 1).unwrap();
    let line = &around.after[0].text;
    assert!(line.starts_with("first line second line word word"), "{line}");
    assert!(!line.contains('\n') && !line.contains("  "));
    assert!(line.ends_with('\u{2026}') && line.chars().count() <= 241, "{} letters", line.chars().count());
}

#[test]
fn a_thread_that_is_not_as_the_hit_saw_it_has_no_preview() {
    let exe = std::env::current_exe().unwrap();
    let index = Index::build(vec![thread(exe.clone(), 1, talk())]);
    let hit = first_hit(&index, "cache");
    assert!(index.around(&hit, None, 2).is_some());
    // Written to since: another size.
    assert!(Index::build(vec![thread(exe.clone(), 2, talk())]).around(&hit, None, 2).is_none());
    // Gone from the index.
    assert!(Index::build(Vec::new()).around(&hit, None, 2).is_none());
    // Not the same file.
    assert!(Index::build(vec![thread(exe.with_extension("other"), 1, talk())]).around(&hit, None, 2).is_none());
    // The same size and time, and another message at that place (a Thread that was rewritten and read again).
    let mut other = talk();
    other[2] = said(Who::You, 120, "clear the cache");
    assert!(Index::build(vec![thread(exe.clone(), 1, other)]).around(&hit, None, 2).is_none());
    // Fewer messages than the place says.
    assert!(Index::build(vec![thread(exe, 1, talk()[..2].to_vec())]).around(&hit, None, 2).is_none());
}

#[test]
fn a_thread_that_this_window_may_no_longer_look_through_has_no_preview() {
    let exe = std::env::current_exe().unwrap();
    let index = Index::build(vec![thread(exe.clone(), 1, talk())]);
    let hit = first_hit(&index, "cache");
    let here = Scope { accounts: vec![(Product::Claude, exe.parent().unwrap().to_path_buf())], ..Scope::default() };
    assert!(index.around(&hit, Some(&here), 2).is_some());
    let another = Scope { accounts: vec![(Product::Claude, PathBuf::from("/another/account"))], ..Scope::default() };
    assert!(index.around(&hit, Some(&another), 2).is_none(), "the account that is in use is not the one that keeps it");
    let taken_out = Scope { fenced: true, ..Scope::default() };
    assert!(index.around(&hit, Some(&taken_out), 2).is_none(), "the project was taken out of the lists");
}

#[test]
fn what_a_tool_printed_what_was_thought_and_what_was_added_are_never_in_a_preview() {
    let dir = std::env::temp_dir().join(format!("cursio-session-around-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("claude.jsonl");
    let mut out = File::create(&file).unwrap();
    for line in [
        json!({"type": "user", "message": {"role": "user", "content": "warm the cache"}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [
            {"type": "thinking", "thinking": "private thought words"},
            {"type": "text", "text": "It is warm."},
            {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "echo toolsecret"}}
        ]}}),
        json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": "toolsecret printed"}]}}),
        json!({"type": "user", "isMeta": true, "message": {"role": "user", "content": "meta words"}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "All done."}]}}),
    ] {
        writeln!(out, "{line}").unwrap();
    }
    drop(out);
    let messages = read_messages(Product::Claude, &file).unwrap();
    let index = Index::build(vec![thread(file, 1, messages)]);
    let around = index.around(&first_hit(&index, "cache"), None, 5).unwrap();
    assert_eq!(texts(&around.after), ["It is warm.", "All done."]);
    let everything: String = around.before.iter().chain(&around.after).map(|near| near.text.as_str()).collect();
    assert!(!everything.contains("toolsecret") && !everything.contains("thought") && !everything.contains("meta"));
}

#[test]
fn a_message_said_again_and_again_is_told_by_how_many_that_begin_as_it_does_came_before_it() {
    let exe = std::env::current_exe().unwrap();
    let again = vec![
        said(Who::You, 1, "continue the cache work"),
        said(Who::Agent, 2, "which part?"),
        said(Who::You, 3, "continue the cache work"),
        said(Who::Agent, 4, "the cache, then"),
        said(Who::You, 5, "Continue the cache work"),
    ];
    let index = Index::build(vec![thread(exe.clone(), 1, again.clone())]);
    let mut hit = first_hit(&index, "continue cache");
    assert_eq!((hit.place, index.occurrence(&hit)), (0, Some(0)), "the first of them has none before it");
    hit.place = 2;
    assert_eq!(index.occurrence(&hit), Some(1));
    hit.place = 4;
    assert_eq!(index.occurrence(&hit), Some(2), "a letter in capitals is the same phrase: three of them, and this is the third");
    // The place of a message of the agent's is not the place of the message that was found.
    hit.place = 1;
    assert_eq!(index.occurrence(&hit), None);
    // A Thread that was written to since is not the Thread that the hit saw.
    hit.place = 4;
    assert_eq!(Index::build(vec![thread(exe, 2, again)]).occurrence(&hit), None);
}
