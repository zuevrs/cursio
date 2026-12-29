//! The tree of an omp session, read (build72 q3: omp's `/tree` and `/branch`).
//!
//! omp keeps a session as a tree of entries: each entry names the one before it (`parentId`), and a branch is where two entries name the same
//! one. `get_tree` answers with the tree as nested JSON, each entry inside its parent's `children`, so a session of a hundred turns is a chain
//! of some five hundred levels. `serde_json` stops at 128 levels and refuses such a line, which made the answer vanish without a word; so
//! the line is read here by a scanner that counts the levels itself, keeps the byte range of each entry, and parses each entry on its own (an
//! entry is shallow). What the window needs of it is only the turns of the person: what was asked, the turn before it, and whether it is on
//! the way to where the session is now.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::chat::TreeTurn;

/// The most turns that are kept of a tree, the newest of them: a window lists them and an event holds only so many.
pub const MOST_TURNS: usize = 600;

/// The longest text of a turn that is kept, in letters: a row shows one line of it.
const MOST_TEXT: usize = 240;

/// How many bytes of JSON one event of turns holds at most: a window takes an event of at most `osc::REPORT_LIMIT` (64 KiB) and drops a longer
/// one whole.
const MOST_CHUNK: usize = 32 * 1024;

/// What omp answered to `get_tree`.
#[derive(Debug, PartialEq)]
pub enum Answer {
    /// omp said that it could not, in its own words.
    Failed(String),
    /// The turns of the person in the tree, in the order of the tree (a turn after the one it follows), the newest `MOST_TURNS` of them.
    Read(Vec<TreeTurn>),
}

/// The turns as a window is told them: in groups that each fit in one event, in order. A group holds at least one turn.
pub fn chunks(turns: Vec<TreeTurn>) -> Vec<Vec<TreeTurn>> {
    let mut groups: Vec<Vec<TreeTurn>> = Vec::new();
    let mut size = 0usize;
    for turn in turns {
        let own = serde_json::to_string(&turn).map_or(0, |json| json.len()) + 1;
        match groups.last_mut() {
            Some(last) if size + own <= MOST_CHUNK => {
                size += own;
                last.push(turn);
            }
            _ => {
                size = own;
                groups.push(vec![turn]);
            }
        }
    }
    groups
}

/// The name that the request had, which the answer repeats (`"id":"rpc_7"`): where the bridge keeps what it asked.
pub fn request_id(line: &str) -> Option<&str> {
    let bytes = line.as_bytes();
    let from = bytes[..bytes.len().min(256)].windows(6).position(|window| window == b"\"id\":\"")? + 6;
    let rest = line.get(from..)?;
    rest.find('"').map(|to| &rest[..to])
}

/// The answer that `line` is, when it is the answer to `get_tree`; none for any other line. It reads the line whatever its depth. Every line
/// that omp writes comes here first, so a line that is no answer to `get_tree` is let go of after a look at its head.
pub fn answer(line: &str) -> Option<Answer> {
    let head_bytes = &line.as_bytes()[..line.len().min(256)];
    if !head_bytes.windows(8).any(|window| window == b"get_tree") {
        return None;
    }
    let head: String = line.bytes().take(256).filter(|byte| !byte.is_ascii_whitespace()).map(char::from).collect();
    if !head.contains("\"command\":\"get_tree\"") {
        return None;
    }
    if head.contains("\"success\":false") {
        let said = serde_json::from_str::<Value>(line).ok().and_then(|value| value.get("error").and_then(Value::as_str).map(str::to_string));
        return Some(Answer::Failed(said.filter(|words| !words.trim().is_empty()).unwrap_or_else(|| tr!("omp could not read the tree").to_string())));
    }
    let found = scan(line);
    let raws: Vec<Raw> = found.entries.iter().filter_map(|&(from, to)| raw_of(&line[from..to])).collect();
    Some(Answer::Read(turns_of(&raws, found.leaf.as_deref())))
}

/// The turns of the way, from what `get_branch_messages` says (`[{entryId, text}]`, the user messages of the branch that the session is on, in
/// order): each follows the one before. It is small where the whole tree is not, and is what a window shows first.
pub fn way_of(messages: &Value) -> Vec<TreeTurn> {
    let mut turns: Vec<TreeTurn> = Vec::new();
    for message in messages.as_array().into_iter().flatten() {
        let Some(id) = message.get("entryId").and_then(Value::as_str).filter(|id| !id.is_empty()) else { continue };
        let words = message.get("text").and_then(Value::as_str).unwrap_or_default();
        let parent = turns.last().map(|last| last.id.clone());
        turns.push(TreeTurn { id: id.to_string(), parent, text: words_of(words), at: None, on_path: true });
    }
    kept(turns)
}

/// The newest `MOST_TURNS` of `turns`; a turn whose parent was left out has none, so that it begins a branch of its own.
fn kept(mut turns: Vec<TreeTurn>) -> Vec<TreeTurn> {
    if turns.len() > MOST_TURNS {
        turns.drain(..turns.len() - MOST_TURNS);
        let names: HashSet<String> = turns.iter().map(|turn| turn.id.clone()).collect();
        for turn in &mut turns {
            if turn.parent.as_ref().is_some_and(|parent| !names.contains(parent)) {
                turn.parent = None;
            }
        }
    }
    turns
}

/// What a person typed, as a row can hold it: no control characters but a newline or a tab, no space at the ends, and at most `MOST_TEXT` letters
/// (a cluster is never cut).
fn words_of(text: &str) -> String {
    let clean: String = text.chars().filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\t')).collect();
    crate::graphemes::head(clean.trim(), MOST_TEXT).to_string()
}

/// One entry of the tree, as much of it as the turns need.
struct Raw {
    id: String,
    parent: Option<String>,
    /// For an entry that the person wrote: what it says and when.
    user: Option<(String, Option<u64>)>,
}

fn raw_of(entry: &str) -> Option<Raw> {
    let value: Value = serde_json::from_str(entry).ok()?;
    let id = value.get("id").and_then(Value::as_str).filter(|id| !id.is_empty())?.to_string();
    let parent = value.get("parentId").and_then(Value::as_str).map(str::to_string);
    let message = value.get("message").filter(|_| value.get("type").and_then(Value::as_str) == Some("message"));
    let user = message.filter(|message| message.get("role").and_then(Value::as_str) == Some("user")).map(|message| {
        let words = match message.get("content") {
            Some(Value::String(text)) => words_of(text),
            Some(Value::Array(parts)) => {
                let texts: Vec<&str> = parts
                    .iter()
                    .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
                    .filter_map(|part| part.get("text").and_then(Value::as_str))
                    .collect();
                words_of(&texts.join("\n"))
            }
            _ => String::new(),
        };
        (words, message.get("timestamp").and_then(Value::as_u64))
    });
    Some(Raw { id, parent, user })
}

/// The turns of the person among `raws`, which come in the order of the tree, a parent before its children; `leaf` is where the session is now.
fn turns_of(raws: &[Raw], leaf: Option<&str>) -> Vec<TreeTurn> {
    let mut parent_of: HashMap<&str, Option<&str>> = HashMap::with_capacity(raws.len());
    // For each entry, the nearest turn of the person above it: one step each, as the parent was met before it.
    let mut above: HashMap<&str, Option<&str>> = HashMap::with_capacity(raws.len());
    let mut users: HashSet<&str> = HashSet::new();
    let mut turns = Vec::new();
    for raw in raws {
        parent_of.insert(raw.id.as_str(), raw.parent.as_deref());
        let near = raw.parent.as_deref().and_then(|parent| if users.contains(parent) { Some(parent) } else { above.get(parent).copied().flatten() });
        above.insert(raw.id.as_str(), near);
        if let Some((text, at)) = &raw.user {
            users.insert(raw.id.as_str());
            turns.push(TreeTurn { id: raw.id.clone(), parent: near.map(str::to_string), text: text.clone(), at: *at, on_path: false });
        }
    }
    // The way: the entry where the session is, and each entry above it. A loop in what omp said ends it.
    let mut way: HashSet<&str> = HashSet::new();
    let mut at = leaf;
    while let Some(id) = at {
        if !way.insert(id) {
            break;
        }
        at = parent_of.get(id).copied().flatten();
    }
    for turn in &mut turns {
        turn.on_path = way.contains(turn.id.as_str());
    }
    kept(turns)
}

/// What the scan of a line found.
#[derive(Default)]
struct Found {
    /// The byte range of the object of each entry, in the order of the tree.
    entries: Vec<(usize, usize)>,
    /// Where the session is now (`leafId`).
    leaf: Option<String>,
}

/// One level that is open while the line is scanned.
enum Level {
    /// An array: the `tree`, or the `children` of an entry, whose objects are entries of the tree.
    Array { nodes: bool },
    /// An object: whether it is one entry of the tree (with its `children`), what it was last given a key for, and whether the next string is a key.
    Object { node: bool, key: (usize, usize), expect_key: bool },
}

/// Reads `line` for the entries of the tree without recursion, so that no depth stops it. Only the levels `data`, `tree`, an entry's own object and
/// `children` are looked into; the inside of an entry is skipped whole, strings included, so nothing in a person's words can look like a level.
fn scan(line: &str) -> Found {
    let bytes = line.as_bytes();
    let mut found = Found::default();
    let mut stack: Vec<Level> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                let end = string_end(bytes, i);
                let inner = (i + 1, end.saturating_sub(1).max(i + 1));
                // `leafId` is a key of the object `data`, which is the second level.
                let in_data = stack.len() == 2;
                match stack.last_mut() {
                    Some(Level::Object { key, expect_key, .. }) if *expect_key => {
                        *key = inner;
                        *expect_key = false;
                    }
                    Some(Level::Object { key, .. }) if in_data && &bytes[key.0..key.1] == b"leafId" => {
                        found.leaf = serde_json::from_str::<String>(&line[i..end]).ok().filter(|leaf| !leaf.is_empty());
                    }
                    _ => {}
                }
                i = end;
                continue;
            }
            b'{' => {
                if let Some(Level::Object { node: true, key, .. }) = stack.last()
                    && &bytes[key.0..key.1] == b"entry"
                {
                    let end = skip_value(bytes, i);
                    found.entries.push((i, end));
                    i = end;
                    continue;
                }
                let node = matches!(stack.last(), Some(Level::Array { nodes: true }));
                stack.push(Level::Object { node, key: (0, 0), expect_key: true });
            }
            b'[' => {
                let nodes = matches!(stack.last(), Some(Level::Object { key, .. }) if matches!(&bytes[key.0..key.1], b"tree" | b"children"));
                stack.push(Level::Array { nodes });
            }
            b'}' | b']' => {
                stack.pop();
            }
            b',' => {
                if let Some(Level::Object { expect_key, .. }) = stack.last_mut() {
                    *expect_key = true;
                }
            }
            _ => {}
        }
        i += 1;
    }
    found
}

/// Where the string that begins at `start` (a quote) ends: the index after its closing quote, or the end of the line where it has none.
fn string_end(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// Where the object or array that begins at `start` ends: the index after its closing bracket, or the end of the line where it has none.
fn skip_value(bytes: &[u8], start: usize) -> usize {
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                i = string_end(bytes, i);
                continue;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The entry of a message of the person.
    fn user(id: &str, parent: Option<&str>, text: &str, at: u64) -> Value {
        json!({"type": "message", "id": id, "parentId": parent, "timestamp": "2026-10-27T08:00:00.000Z",
               "message": {"role": "user", "content": [{"type": "text", "text": text}], "timestamp": at}})
    }

    /// The entry of a message of the agent (not a turn of the person's).
    fn agent(id: &str, parent: Option<&str>) -> Value {
        json!({"type": "message", "id": id, "parentId": parent, "message": {"role": "assistant", "content": [{"type": "text", "text": "Done."}]}})
    }

    /// A line as omp writes it: the entries as given in `nodes`, each `(entry, children)`.
    fn line(nodes: Value, leaf: &str) -> String {
        json!({"id": "cursio-9", "type": "response", "command": "get_tree", "success": true, "data": {"tree": nodes, "leafId": leaf}}).to_string()
    }

    fn node(entry: Value, children: Vec<Value>) -> Value {
        json!({"entry": entry, "children": children})
    }

    fn read(line: &str) -> Vec<TreeTurn> {
        match answer(line) {
            Some(Answer::Read(turns)) => turns,
            other => panic!("the answer should be a tree: {other:?}"),
        }
    }

    #[test]
    fn a_fork_is_two_turns_that_follow_the_same_one() {
        let tree = vec![node(
            user("u1", None, "first", 1000),
            vec![node(
                agent("a1", Some("u1")),
                vec![
                    node(user("u2", Some("a1"), "the way that was dropped", 2000), vec![node(agent("a2", Some("u2")), vec![])]),
                    node(user("u3", Some("a1"), "the way that stays", 3000), vec![node(agent("a3", Some("u3")), vec![])]),
                ],
            )],
        )];
        let turns = read(&line(json!(tree), "a3"));
        let ids: Vec<&str> = turns.iter().map(|turn| turn.id.as_str()).collect();
        assert_eq!(ids, ["u1", "u2", "u3"], "the turns come in the order of the tree");
        assert_eq!(turns[0].parent, None);
        assert_eq!((turns[1].parent.as_deref(), turns[2].parent.as_deref()), (Some("u1"), Some("u1")), "the agent's entry between them is no turn");
        assert_eq!(turns.iter().map(|turn| turn.on_path).collect::<Vec<_>>(), [true, false, true]);
        assert_eq!(turns[2].text, "the way that stays");
        assert_eq!(turns[2].at, Some(3000));
    }

    #[test]
    fn a_chain_of_hundreds_of_levels_is_read_where_serde_json_refuses_it() {
        // Each turn is two entries deep, so 500 turns are 1,000 levels of nesting: far past what the parser takes. The line is written level by level,
        // as text, and is never held as a `Value`: a `Value` that deep is copied, written and dropped by recursion, which needs more stack than the
        // 2 MiB that the thread of a test has by default on Windows, and what the reader is given is a line of text.
        let mut text = String::from(r#"{"id":"cursio-9","type":"response","command":"get_tree","success":true,"data":{"tree":["#);
        for n in 0..500u64 {
            let parent = (n > 0).then(|| format!("a{}", n - 1));
            let words = if n == 499 { "last".to_string() } else { format!("turn {n}") };
            let (turn, reply) = (user(&format!("u{n}"), parent.as_deref(), &words, n), agent(&format!("a{n}"), Some(&format!("u{n}"))));
            text.push_str(&format!(r#"{{"entry":{turn},"children":[{{"entry":{reply},"children":["#));
        }
        text.push_str(&"]}]}".repeat(500));
        text.push_str(r#"],"leafId":"a499"}}"#);
        assert!(serde_json::from_str::<Value>(&text).is_err(), "the fixture must be deeper than the parser's limit");
        let turns = read(&text);
        assert_eq!(turns.len(), MOST_TURNS.min(500));
        assert!(turns.iter().all(|turn| turn.on_path), "a chain with no fork is all on the way");
        assert_eq!(turns.last().map(|turn| turn.text.as_str()), Some("last"));
        assert_eq!(turns[1].parent.as_deref(), Some(turns[0].id.as_str()));
    }

    #[test]
    fn only_the_newest_turns_are_kept_and_the_oldest_kept_one_begins_a_branch() {
        let mut turns: Vec<TreeTurn> = (0..MOST_TURNS + 5)
            .map(|n| TreeTurn { id: format!("u{n}"), parent: n.checked_sub(1).map(|p| format!("u{p}")), text: n.to_string(), at: None, on_path: true })
            .collect();
        turns = kept(turns);
        assert_eq!(turns.len(), MOST_TURNS);
        assert_eq!(turns[0].id, "u5");
        assert_eq!(turns[0].parent, None, "its parent was left out");
        assert_eq!(turns[1].parent.as_deref(), Some("u5"));
    }

    #[test]
    fn a_failure_says_what_omp_said_and_a_line_that_is_no_tree_is_none() {
        let failed = json!({"id": "cursio-3", "type": "response", "command": "get_tree", "success": false, "error": "no session"}).to_string();
        assert_eq!(answer(&failed), Some(Answer::Failed("no session".to_string())));
        let mute = json!({"type": "response", "command": "get_tree", "success": false}).to_string();
        assert_eq!(answer(&mute), Some(Answer::Failed("omp could not read the tree".to_string())));
        let other = json!({"type": "response", "command": "get_state", "success": true, "data": {}}).to_string();
        assert_eq!(answer(&other), None);
        assert_eq!(answer("not json at all"), None);
        assert_eq!(answer(""), None);
    }

    #[test]
    fn what_the_person_wrote_cannot_pass_for_a_level_of_the_tree() {
        // A prompt that holds the very bytes of a node, quoted as a JSON person would write them, and an agent's entry that holds a key called `entry`.
        let tricky = r#"{"entry":{"id":"fake","parentId":null,"type":"message","message":{"role":"user","content":"x"}}} ]]]]}}}} "#;
        let mut inner = agent("a1", Some("u1"));
        inner["message"]["details"] = json!({"entry": {"id": "fake2", "parentId": null, "type": "message", "message": {"role": "user", "content": "y"}}, "children": [1, 2]});
        let tree = vec![node(user("u1", None, tricky, 1), vec![node(inner, vec![node(user("u2", Some("a1"), "real", 2), vec![])])])];
        let turns = read(&line(json!(tree), "u2"));
        assert_eq!(turns.iter().map(|turn| turn.id.as_str()).collect::<Vec<_>>(), ["u1", "u2"], "no turn is made of what a person wrote");
        assert_eq!(turns[0].text, crate::graphemes::head(tricky.trim(), MOST_TEXT));
        assert_eq!(turns[1].parent.as_deref(), Some("u1"));
    }

    #[test]
    fn a_line_that_is_cut_off_or_broken_gives_what_was_read_and_never_a_panic() {
        let tree = vec![node(user("u1", None, "first", 1), vec![node(user("u2", Some("u1"), "second", 2), vec![])])];
        let whole = line(json!(tree), "u2");
        for cut in (0..whole.len()).filter(|n| whole.is_char_boundary(*n)) {
            let _ = answer(&whole[..cut]);
        }
        let junk = whole.replace('}', "").replace("\"entry\":", "\"entry\":\"");
        let _ = answer(&junk);
        let deep = format!(
            "{{\"type\":\"response\",\"command\":\"get_tree\",\"success\":true,\"data\":{{\"tree\":{}{}}}}}",
            "[{\"children\":".repeat(20_000),
            "]}".repeat(20_000)
        );
        assert_eq!(answer(&deep), Some(Answer::Read(Vec::new())), "levels with no entries make no turns");
    }

    #[test]
    fn text_is_cleaned_cut_whole_and_a_turn_with_no_words_is_still_a_turn() {
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let long = format!("{}{family}", "a".repeat(MOST_TEXT - 2));
        let entries = vec![
            node(user("u1", None, "  be\u{7}ll\u{1b}[31m x  ", 1), vec![]),
            node(user("u2", None, &long, 2), vec![]),
            node(json!({"type": "message", "id": "u3", "parentId": null, "message": {"role": "user", "content": [{"type": "image", "data": "x"}]}}), vec![]),
            node(json!({"type": "message", "id": "u4", "parentId": null, "message": {"role": "user", "content": "plain text"}}), vec![]),
        ];
        let turns = read(&line(json!(entries), "u4"));
        assert_eq!(turns.len(), 4);
        assert_eq!(turns[0].text, "bell[31m x", "no control character stays and no space is left at the ends");
        assert_eq!(turns[1].text, "a".repeat(MOST_TEXT - 2), "a family of emoji is never cut in the middle");
        assert_eq!(turns[2].text, "", "an image alone is a turn with no words");
        assert_eq!(turns[3].text, "plain text");
    }

    #[test]
    fn the_way_is_the_messages_of_the_branch_each_after_the_one_before() {
        let messages = json!([{"entryId": "u1", "text": "one"}, {"entryId": "", "text": "no id"}, {"entryId": "u2", "text": "two"}, {"text": "no entry"}]);
        let turns = way_of(&messages);
        assert_eq!(turns.iter().map(|turn| (turn.id.as_str(), turn.parent.as_deref(), turn.on_path)).collect::<Vec<_>>(), [("u1", None, true), ("u2", Some("u1"), true)]);
        assert!(way_of(&json!({"messages": []})).is_empty());
        assert!(way_of(&Value::Null).is_empty());
    }

    #[test]
    fn a_tree_is_told_in_groups_that_each_fit_in_one_event() {
        let turns: Vec<TreeTurn> = (0..MOST_TURNS)
            .map(|n| TreeTurn { id: format!("{n:0>36}"), parent: Some(format!("{:0>36}", n.saturating_sub(1))), text: "x".repeat(MOST_TEXT), at: Some(1_700_000_000_000), on_path: n % 2 == 0 })
            .collect();
        let groups = chunks(turns.clone());
        assert!(groups.len() > 1, "{} groups", groups.len());
        for group in &groups {
            let bytes = serde_json::to_string(&crate::chat::Event::Tree { turns: group.clone(), append: true, complete: true, error: None }).unwrap().len();
            assert!(bytes < crate::osc::REPORT_LIMIT / 2 + 512, "a group is {bytes} bytes");
        }
        assert_eq!(groups.concat(), turns, "nothing is lost and the order is kept");
        assert!(chunks(Vec::new()).is_empty());
    }
}
