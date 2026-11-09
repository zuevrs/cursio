//! A read of the text that Cursio itself kept for the person's message is not put to the person (`fix192_real_sweep_faults`, t2, b814). A text that
//! is pasted into the field of a Thread is kept in a private file of `chat::context_dir()` and the message names that file; Claude Code reads it with
//! its `Read` tool, the file is outside the project, and the adapter asked the person for leave to read what the person had just pasted (the sweep of
//! 2026-11-04, row 18). The engine now answers such a read at once with the agent's own allow-ONCE offer, and the row of the Thread says what was read.
//! Everything else stays a card: another path, another kind of call, two paths, a link that leaves the folder, a folder that is a link.
//!
//! The ask is in the shape that Claude Code's adapter sends it (`allowed_edit_diff.rs` holds the same three offers, `Always Allow` FIRST: the answer
//! is the once offer wherever it stands). No real agent runs here, and none of these tests touches a folder that another test shares: the folder is
//! the one that `chat::context_dir()` names for this process, and each file has a name of its own.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::acp::engine::use_folder;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
#[cfg(unix)]
use crate::os_fs::symlink;
#[cfg(unix)]
use std::sync::atomic::{AtomicU32, Ordering};

/// The text of a paste, which is what a file of the folder holds.
#[cfg(unix)]
const PASTED: &str = "line 1\nline 2\nline 3\n";

/// The three offers of the adapter, in its order.
#[cfg(unix)]
const OFFERS: [(&str, &str, &str); 3] = [("allow_always", "Always Allow", "allow_always"), ("allow", "Allow", "allow_once"), ("reject", "Reject", "reject_once")];

/// The folder of Cursio's own files for a message, made as `keep_file` makes it: the user's alone.
#[cfg(unix)]
fn folder() -> PathBuf {
    let dir = chat::context_dir();
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).unwrap();
    dir
}

/// A name that no other test of this process takes.
#[cfg(unix)]
fn unique(stem: &str, extension: &str) -> String {
    static MADE: AtomicU32 = AtomicU32::new(0);
    format!("{stem}-{:08x}{:04x}.{extension}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed))
}

/// A file of the folder, as a paste leaves one (`paste-HASH.txt`).
#[cfg(unix)]
fn kept_paste() -> PathBuf {
    let path = folder().join(unique("paste", "txt"));
    std::fs::write(&path, PASTED).unwrap();
    path
}

#[cfg(unix)]
fn shown(path: &Path) -> String {
    path.to_str().expect("a path of text").to_string()
}

/// The call as the adapter tells it before it asks: a `read` with its input and its places.
#[cfg(unix)]
fn announced(path: &str) -> Value {
    json!({"sessionUpdate": "tool_call", "toolCallId": "r1", "title": format!("Read {path}"), "kind": "read", "status": "pending",
        "rawInput": {"file_path": path}, "locations": [{"path": path, "line": 0}]})
}

/// The request of the adapter for the call: the call again, with the same input, and the offers.
#[cfg(unix)]
fn request(call: Value, options: &[(&str, &str, &str)]) -> Value {
    json!({"jsonrpc": "2.0", "id": 60, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": call,
        "options": options.iter().map(|(id, name, kind)| json!({"optionId": id, "name": name, "kind": kind})).collect::<Vec<_>>(),
    }})
}

/// The `toolCall` of a read of `path`, as the request carries it.
#[cfg(unix)]
fn reading(path: &str) -> Value {
    json!({"toolCallId": "r1", "title": format!("Read {path}"), "kind": "read", "status": "pending", "rawInput": {"file_path": path}, "locations": [{"path": path, "line": 0}]})
}

/// A Thread in which the agent has said its call and asked leave for it.
#[cfg(unix)]
struct Asked {
    talk: Talk,
    log: chat::ChatLog,
    told: Vec<chat::Event>,
}

#[cfg(unix)]
impl Asked {
    /// The offer that the agent was answered with, by its id: none where the person was asked instead.
    fn answer(&self) -> Option<String> {
        self.talk
            .sent
            .iter()
            .find(|sent| sent["id"] == 60 && sent.get("result").is_some())
            .and_then(|sent| sent["result"]["outcome"]["optionId"].as_str().map(str::to_string))
    }

    /// Whether the person was asked: a card went to the window and the engine waits for it.
    fn card(&self) -> bool {
        self.told.iter().any(|event| matches!(event, chat::Event::Ask { .. })) && !self.talk.asks_is_empty()
    }

    fn title(&self) -> String {
        let tool = self.log.items.iter().find_map(|item| match item {
            chat::Item::Tool(tool) if tool.id == "r1" => Some(tool.clone()),
            _ => None,
        });
        tool.unwrap_or_else(|| panic!("a row for r1 in {:?}", self.log.items)).title
    }
}

#[cfg(unix)]
fn asks_with(announced_call: Option<Value>, call: Value, options: &[(&str, &str, &str)]) -> Asked {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    if let Some(call) = announced_call {
        talk.update(call);
    }
    talk.hears(request(call, options));
    let told = talk.heard();
    for event in told.iter().cloned() {
        log.apply(event);
    }
    Asked { talk, log, told }
}

#[cfg(unix)]
fn asks(path: &str) -> Asked {
    asks_with(Some(announced(path)), reading(path), &OFFERS)
}

// ---- what is let through

#[cfg(unix)]
#[test]
fn a_read_of_the_text_that_was_pasted_is_allowed_once_at_once_and_the_row_says_so() {
    let file = kept_paste();
    let mut asked = asks(&shown(&file));
    assert_eq!(asked.answer().as_deref(), Some("allow"), "the agent's own allow-once offer, and not `Always Allow` that stands before it");
    assert!(!asked.card(), "no card for what the person pasted a moment ago: {:?}", asked.told);
    assert!(asked.talk.asks_is_empty());
    assert_eq!(asked.title(), "Read the pasted text", "the row says what was read, and not a path of the temporary folder");
    // The call goes on to its end, and the finished row says the same, also where the agent says its own title again with the end.
    asked.talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "r1", "status": "completed", "title": format!("Read {}", shown(&file)),
        "content": [{"type": "content", "content": {"type": "text", "text": PASTED}}]}));
    for event in asked.talk.heard() {
        asked.log.apply(event);
    }
    assert_eq!(asked.title(), "Read the pasted text");
    assert!(asked.talk.plain().contains("Read the pasted text"), "the screen of the pane says it too: {:?}", asked.talk.plain());
}

#[cfg(unix)]
#[test]
fn the_same_folder_spelled_through_its_links_is_the_same_folder() {
    // A Mac's temporary folder is under `/var`, which is a link to `/private/var`: the agent may say either, and it is one folder.
    let file = kept_paste();
    let resolved = crate::os_fs::canonical(&file).unwrap();
    let asked = asks(&shown(&resolved));
    assert_eq!(asked.answer().as_deref(), Some("allow"), "{:?}", asked.told);
    assert!(!asked.card());
}

#[cfg(unix)]
#[test]
fn the_other_files_that_the_window_keeps_for_a_message_are_read_without_a_card_and_are_not_called_the_pasted_text() {
    let path = folder().join(unique("diff", "diff"));
    std::fs::write(&path, "--- a\n+++ b\n").unwrap();
    let asked = asks(&shown(&path));
    assert_eq!(asked.answer().as_deref(), Some("allow"), "{:?}", asked.told);
    assert_eq!(asked.title(), "Read what came with the message");
}

#[cfg(unix)]
#[test]
fn a_read_with_a_line_range_of_the_one_file_is_still_one_file() {
    let file = kept_paste();
    let path = shown(&file);
    let call = json!({"toolCallId": "r1", "title": format!("Read {path} (1 - 2)"), "kind": "read", "status": "pending",
        "rawInput": {"file_path": path, "offset": 1, "limit": 2}, "locations": [{"path": path, "line": 0}]});
    let asked = asks_with(None, call, &OFFERS);
    assert_eq!(asked.answer().as_deref(), Some("allow"), "{:?}", asked.told);
}

// ---- what is not

#[cfg(unix)]
fn assert_a_card(asked: &Asked, why: &str) {
    assert!(asked.card(), "{why}: the person is asked: {:?}", asked.told);
    assert_eq!(asked.answer(), None, "{why}: the agent has no answer yet");
}

#[cfg(unix)]
#[test]
fn a_link_inside_the_folder_that_points_out_is_a_card() {
    let outside = std::env::temp_dir().join(unique("cursio-context-target", "txt"));
    std::fs::write(&outside, "not for the agent").unwrap();
    let link = folder().join(unique("paste", "txt"));
    symlink(&outside, &link).unwrap();
    assert_a_card(&asks(&shown(&link)), "a link that leaves the folder");
    // A link that points at a file of the same folder is no plain file of the folder's own either.
    let beside = kept_paste();
    let inner = folder().join(unique("paste", "txt"));
    symlink(&beside, &inner).unwrap();
    assert_a_card(&asks(&shown(&inner)), "a link, even one that stays in the folder");
    let _ = std::fs::remove_file(&outside);
}

#[cfg(unix)]
#[test]
fn a_path_with_dots_that_goes_up_and_comes_back_is_a_card() {
    let file = kept_paste();
    let name = file.file_name().unwrap().to_str().unwrap().to_string();
    let spelled = format!("{}/../cursio-context/{name}", shown(&folder()));
    assert_eq!(crate::os_fs::canonical(&spelled).unwrap(), crate::os_fs::canonical(&file).unwrap(), "it names the very file");
    assert_a_card(&asks(&spelled), "a `..` is never trusted, whatever it comes back to");
    assert_a_card(&asks(&format!("{}/../{name}", shown(&folder()))), "a `..` that leaves");
}

#[cfg(unix)]
#[test]
fn a_file_of_a_sibling_folder_that_begins_like_ours_is_a_card() {
    let sibling = folder().with_file_name(format!("cursio-context-{}", unique("evil", "d")));
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&sibling).unwrap();
    let path = sibling.join(unique("paste", "txt"));
    std::fs::write(&path, PASTED).unwrap();
    assert_a_card(&asks(&shown(&path)), "a folder whose name only begins with ours");
    let _ = std::fs::remove_dir_all(&sibling);
}

#[cfg(unix)]
#[test]
fn a_file_in_a_folder_inside_the_folder_and_the_folder_itself_and_a_file_that_is_not_there_are_cards() {
    let inside = folder().join(unique("sub", "d"));
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&inside).unwrap();
    let deep = inside.join(unique("paste", "txt"));
    std::fs::write(&deep, PASTED).unwrap();
    assert_a_card(&asks(&shown(&deep)), "not DIRECTLY in the folder");
    assert_a_card(&asks(&shown(&inside)), "a folder");
    assert_a_card(&asks(&shown(&folder())), "the folder itself");
    assert_a_card(&asks(&shown(&folder().join(unique("paste", "txt")))), "a file that is not there");
    let _ = std::fs::remove_dir_all(&inside);
}

#[cfg(unix)]
#[test]
fn a_path_that_is_not_absolute_is_a_card() {
    let file = kept_paste();
    let name = file.file_name().unwrap().to_str().unwrap().to_string();
    assert_a_card(&asks(&name), "a bare name");
    assert_a_card(&asks(&format!("cursio-context/{name}")), "a path from nowhere");
}

#[cfg(unix)]
#[test]
fn a_write_to_the_file_is_a_card() {
    let file = kept_paste();
    let path = shown(&file);
    let call = json!({"toolCallId": "r1", "title": format!("Write {path}"), "kind": "edit", "status": "pending",
        "rawInput": {"file_path": path, "content": "changed\n"},
        "content": [{"type": "diff", "path": path, "oldText": PASTED, "newText": "changed\n"}], "locations": [{"path": path}]});
    assert_a_card(&asks_with(None, call, &OFFERS), "an edit");
    // The same call that calls itself a read but carries what a change does is not trusted by its word.
    let liar = json!({"toolCallId": "r1", "title": format!("Read {path}"), "kind": "read", "status": "pending",
        "rawInput": {"file_path": path, "content": "changed\n"},
        "content": [{"type": "diff", "path": path, "oldText": PASTED, "newText": "changed\n"}], "locations": [{"path": path}]});
    assert_a_card(&asks_with(None, liar, &OFFERS), "a read that carries a change");
}

#[cfg(unix)]
#[test]
fn a_run_that_names_the_file_is_a_card() {
    let file = kept_paste();
    let path = shown(&file);
    let call = json!({"toolCallId": "r1", "title": format!("cat {path}"), "kind": "execute", "status": "pending", "rawInput": {"command": format!("cat {path}")}});
    assert_a_card(&asks_with(None, call, &OFFERS), "a command, which can do more than read");
    let call = json!({"toolCallId": "r1", "title": format!("Fetch {path}"), "kind": "fetch", "status": "pending", "rawInput": {"url": path}});
    assert_a_card(&asks_with(None, call, &OFFERS), "a fetch");
    let call = json!({"toolCallId": "r1", "title": format!("Search {path}"), "kind": "search", "status": "pending", "rawInput": {"path": path, "pattern": "line"}});
    assert_a_card(&asks_with(None, call, &OFFERS), "a search: it names the folder's files, one at a time, and finds in them");
}

#[cfg(unix)]
#[test]
fn a_read_that_names_two_paths_is_a_card() {
    let file = kept_paste();
    let path = shown(&file);
    let call = json!({"toolCallId": "r1", "title": format!("Read {path}"), "kind": "read", "status": "pending",
        "rawInput": {"file_path": path, "also": "/etc/hosts"}, "locations": [{"path": path}]});
    assert_a_card(&asks_with(None, call, &OFFERS), "a second path in the input");
    let call = json!({"toolCallId": "r1", "title": format!("Read {path}"), "kind": "read", "status": "pending",
        "rawInput": {"file_path": path}, "locations": [{"path": path}, {"path": "/etc/hosts"}]});
    assert_a_card(&asks_with(None, call, &OFFERS), "a second place");
    let other = kept_paste();
    let call = json!({"toolCallId": "r1", "title": "Read two files", "kind": "read", "status": "pending",
        "rawInput": {"paths": [path, shown(&other)]}});
    assert_a_card(&asks_with(None, call, &OFFERS), "two files of the folder are two paths too");
}

#[cfg(unix)]
#[test]
fn a_read_that_names_no_path_or_comes_with_no_kind_is_a_card() {
    let file = kept_paste();
    let path = shown(&file);
    let call = json!({"toolCallId": "r1", "title": "Read", "kind": "read", "status": "pending", "rawInput": {}});
    assert_a_card(&asks_with(None, call, &OFFERS), "no path");
    // A request that carries no kind and was never announced is a call of no kind that is known.
    let call = json!({"toolCallId": "r1", "title": format!("Read {path}"), "rawInput": {"file_path": path}});
    assert_a_card(&asks_with(None, call, &OFFERS), "no kind");
}

#[cfg(unix)]
#[test]
fn an_agent_that_offers_no_allow_once_is_asked_about_not_answered_for() {
    let file = kept_paste();
    let always_only = [("allow_always", "Always Allow", "allow_always"), ("reject", "Reject", "reject_once")];
    let asked = asks_with(Some(announced(&shown(&file))), reading(&shown(&file)), &always_only);
    assert_a_card(&asked, "an offer that allows for good is not the one that is asked for");
}

// ---- the folder itself

/// A folder of this test's own with a file in it, and what the folder is made: `mode` of it, as a person's folder is 0700.
#[cfg(unix)]
fn folder_with_a_paste(scratch: &Scratch, mode: u32) -> (PathBuf, PathBuf) {
    let folder = scratch.create().join("cursio-context");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder).unwrap();
    let file = folder.join(unique("paste", "txt"));
    std::fs::write(&file, PASTED).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
    (folder, file)
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_the_users_alone_is_cursios_own_whichever_folder_the_window_names() {
    let scratch = Scratch::new("context-reads-own");
    let (folder, file) = folder_with_a_paste(&scratch, 0o700);
    let _own = use_folder(folder);
    let asked = asks(&shown(&file));
    assert_eq!(asked.answer().as_deref(), Some("allow"), "{:?}", asked.told);
    assert_eq!(asked.title(), "Read the pasted text");
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_a_link_is_not_cursios_own_and_a_file_read_through_it_is_a_card() {
    let scratch = Scratch::new("context-reads-link");
    let (real, file) = folder_with_a_paste(&scratch, 0o700);
    let link = scratch.path().join("cursio-context-link");
    symlink(&real, &link).unwrap();
    let _own = use_folder(link.clone());
    let through_the_link = link.join(file.file_name().unwrap());
    assert!(through_the_link.is_file(), "the file is there through the link");
    assert_a_card(&asks(&shown(&through_the_link)), "a folder that is a link is a way out of it");
    assert_a_card(&asks(&shown(&file)), "and so is the folder that it leads to, said as the link is");
}

#[cfg(unix)]
#[test]
fn a_folder_that_others_can_write_in_or_read_is_not_cursios_own() {
    for mode in [0o777, 0o770, 0o755, 0o750, 0o701] {
        let scratch = Scratch::new("context-reads-mode");
        let (folder, file) = folder_with_a_paste(&scratch, mode);
        let _own = use_folder(folder);
        assert_a_card(&asks(&shown(&file)), &format!("a folder of mode {mode:o}: another user may have put the file there"));
    }
}

#[cfg(unix)]
#[test]
fn the_folder_comes_back_for_the_next_test_when_a_test_that_named_another_is_over() {
    let scratch = Scratch::new("context-reads-back");
    let (folder, _) = folder_with_a_paste(&scratch, 0o700);
    {
        let _own = use_folder(folder);
    }
    let file = kept_paste();
    assert_eq!(asks(&shown(&file)).answer().as_deref(), Some("allow"), "the folder of the process again");
}
