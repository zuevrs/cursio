//! A plugin's panel as a document: what a plugin sends (`ui.panel.set { panel, doc }`, or the answer to a fence) is checked
//! against the budgets and turned into the news (`Native`) that a window folds into a `Doc` with `apply_native`, and what the person
//! does in the panel goes back as an `Input`, which `InputWire` writes in the shapes serde can read back.
//!
//! The news is always a whole `Snapshot` of one surface, written flat (one `add` for each node, parents first) whatever shape the
//! plugin sent: a plugin that wrote its tree as deep as the protocol lets it would otherwise send a window JSON that is too deep to
//! read back. Nothing here knows of GPUI, of the plugin host or of the server: plain functions, tested as such.

use super::{Doc, Input, Mode, Native, Opened, Surface, SurfaceNode};
use crate::plugin_proto::picture;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;
use std::time::Duration;

/// What one panel may hold: nodes, and bytes of text in all of them.
pub const PANEL_NODES: usize = 10_000;
pub const PANEL_TEXT: usize = 1 << 20;
/// The host sends news of a panel at most once in this long, and the newest document waits for its turn (ten updates a second).
pub const PANEL_HOLD: Duration = Duration::from_millis(100);
/// The longest id of a panel and of a surface in it.
pub const ID_BYTES: usize = 64;

/// Why a document was not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// More than a panel may hold: the plugin is to say less. The panel keeps the last document that was good.
    Budget(String),
    /// Not a document that the protocol reads.
    Bad(String),
}

impl Refused {
    pub fn message(&self) -> &str {
        match self {
            Refused::Budget(why) | Refused::Bad(why) => why,
        }
    }
}

/// The news that makes a window hold `doc`: what a plugin sends as the document of a panel. It is the `Opened` shape (`id`, `mode`,
/// `listen`, `ops`), or a root node (`k`, `p`, `c`) when it has no `ops`; the SDK writes both.
pub fn news(doc: &Value) -> Result<Native, Refused> {
    let object = doc.as_object().ok_or_else(|| Refused::Bad("a document is an object with `ops` or a root node".into()))?;
    let id = object.get("id").and_then(Value::as_str).filter(|id| !id.is_empty() && id.len() <= ID_BYTES).unwrap_or("panel");
    let listen = object.get("listen").and_then(Value::as_bool).unwrap_or(true);
    let mut surface = Surface::new(id, Mode::Inline, listen);
    match object.get("ops").and_then(Value::as_array) {
        Some(ops) => {
            for op in ops {
                surface.apply(op).map_err(Refused::Bad)?;
            }
        }
        None if object.contains_key("k") => {
            let root = json!({ "id": "main", "k": object["k"], "p": object.get("p").cloned().unwrap_or(json!({})), "c": object.get("c").cloned().unwrap_or(json!([])) });
            surface.apply(&json!(["add", "main", id, null, root])).map_err(Refused::Bad)?;
        }
        None => return Err(Refused::Bad("a document has `ops`, or a root node with `k`".into())),
    }
    let (nodes, text) = (surface.nodes.len(), text_bytes(&surface));
    if nodes > PANEL_NODES {
        return Err(Refused::Budget(format!("{nodes} nodes, and a panel may have {PANEL_NODES}")));
    }
    if text > PANEL_TEXT {
        return Err(Refused::Budget(format!("{} KiB of text, and a panel may have {} KiB", text.div_ceil(1024), PANEL_TEXT / 1024)));
    }
    let opened = Opened { id: surface.id.clone(), mode: surface.mode.name().into(), listen, applies: Vec::new(), ops: surface.rebuild() };
    Ok(Native::Snapshot { structured: true, surfaces: vec![opened] })
}

/// The news that makes a window hold `doc`, for a document that a plugin PROCESS sent (b2696): what `news` makes of it, with each `image` node settled. A picture of a document is read
/// where the plugin runs, from the plugin's `folder` or from the bytes the node holds, checked and kept as a file in `keep_in` (`plugin_proto::picture`), and the node that a window is told
/// has that file (`file`) and its size in pixels (`pw`, `ph`) in place of what the plugin wrote (`src`, `data`, and any `file` of its own: a window is told no path that the host did not
/// write). A document with a picture that is refused is refused whole: over a cap it is a budget refusal, and otherwise a bad document.
pub fn news_with_pictures(doc: &Value, folder: &Path, keep_in: &Path) -> Result<Native, Refused> {
    let mut news = news(doc)?;
    settle_pictures(&mut news, folder, keep_in)?;
    Ok(news)
}

/// The `image` nodes of `news`, each given the file that the host kept for it. The ops of a snapshot are flat (`["add", id, parent, before, node]`, `Surface::rebuild`), whatever shape
/// the plugin wrote, so that this is the one place where a node of that kind is found.
fn settle_pictures(news: &mut Native, folder: &Path, keep_in: &Path) -> Result<(), Refused> {
    let Native::Snapshot { surfaces, .. } = news else { return Ok(()) };
    let mut budget = picture::Budget::default();
    for opened in surfaces {
        for op in &mut opened.ops {
            let Some(parts) = op.as_array_mut() else { continue };
            if parts.first().and_then(Value::as_str) != Some("add") {
                continue;
            }
            let id = parts.get(1).and_then(Value::as_str).unwrap_or_default().to_string();
            let Some(node) = parts.get_mut(4).and_then(Value::as_object_mut) else { continue };
            if node.get("k").and_then(Value::as_str) != Some("image") {
                continue;
            }
            let mut props = node.get("p").and_then(Value::as_object).cloned().unwrap_or_default();
            let kept = picture::take(&props, folder, keep_in, &mut budget).map_err(|refusal| match refusal {
                picture::Refusal::Cap(why) => Refused::Budget(why),
                picture::Refusal::Bad(why) => Refused::Bad(format!("image `{id}`: {why}")),
            })?;
            for key in ["src", "data", "file", "pw", "ph"] {
                props.remove(key);
            }
            props.insert("file".into(), json!(kept.file));
            props.insert("pw".into(), json!(kept.width));
            props.insert("ph".into(), json!(kept.height));
            node.insert("p".into(), Value::Object(props));
        }
    }
    Ok(())
}

/// The news that makes a window hold nothing of a panel: it is closed.
pub fn closing() -> Native {
    Native::Snapshot { structured: false, surfaces: Vec::new() }
}

/// Whether `news` leaves something open: a panel that has no surface any more is closed.
pub fn is_open(news: &Native) -> bool {
    !matches!(news, Native::Snapshot { surfaces, .. } if surfaces.is_empty())
}

/// The bytes of text that a surface holds: every string in the properties of its nodes, however deep in them.
fn text_bytes(surface: &Surface) -> usize {
    fn of(value: &Value) -> usize {
        match value {
            Value::String(text) => text.len(),
            Value::Array(items) => items.iter().map(of).sum(),
            Value::Object(fields) => fields.values().map(of).sum(),
            _ => 0,
        }
    }
    surface.nodes.values().map(|node| node.props.values().map(of).sum::<usize>()).sum()
}

/// Which of a plugin's blocks in the chat is which: the plugin, the language of the fence and a hash of the code, so that the same
/// code is asked of the plugin once. The hash is FNV-1a on the bytes, which is the same in every run and build.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FenceKey {
    pub plugin: String,
    pub lang: String,
    pub code: u64,
}

impl FenceKey {
    pub fn of(plugin: &str, lang: &str, code: &str) -> FenceKey {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in code.bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        FenceKey { plugin: plugin.to_string(), lang: lang.to_string(), code: hash }
    }
}

/// The most code of one fence that is sent to a plugin: a block longer than this is shown as the code it is.
pub const FENCE_CODE: usize = 64 * 1024;

/// What a document says, as lines for a script: the number of its nodes, then each shown node of the screen by kind and id, indented by
/// its depth, with the words it holds. A script reads it to see that a panel is what the plugin said it should be.
pub fn describe(doc: &Doc) -> String {
    const LINES: usize = 400;
    fn words(node: &SurfaceNode) -> String {
        for key in ["text", "label", "title", "head", "value", "spans", "alt"] {
            let found = match node.props.get(key) {
                Some(Value::String(text)) => text.clone(),
                Some(Value::Array(runs)) => runs.iter().filter_map(|run| run.get("t").and_then(Value::as_str)).collect(),
                _ => String::new(),
            };
            if !found.trim().is_empty() {
                return found.lines().next().unwrap_or_default().to_string();
            }
        }
        String::new()
    }
    fn walk(surface: &crate::tsp::Surface, id: &str, depth: usize, out: &mut String, lines: &mut usize) {
        let Some(node) = surface.nodes.get(id) else { return };
        if node.hidden() || *lines >= LINES {
            return;
        }
        *lines += 1;
        let text = words(node);
        out.push_str(&format!("{}{} {}{}\n", "  ".repeat(depth.min(12)), node.kind, id, if text.is_empty() { String::new() } else { format!(": {text}") }));
        for child in &node.children {
            walk(surface, child, depth + 1, out, lines);
        }
    }
    let Some(surface) = doc.live() else { return "no document\n".to_string() };
    let mut out = format!("{} nodes\n", surface.nodes.len());
    let mut lines = 0;
    walk(surface, &surface.id, 0, &mut out, &mut lines);
    out
}

/// What the person did in a panel, as it is written on the wire between a window and the server. The shapes of `Input` that hold a
/// `&'static str` (the button, the modifiers) cannot be read back by serde, so these hold the words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InputWire {
    Pointer {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        act: Option<String>,
        #[serde(default = "left")]
        button: String,
        #[serde(default)]
        x: f32,
        #[serde(default)]
        y: f32,
    },
    Key {
        key: String,
        #[serde(default)]
        mods: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
    Edit {
        id: String,
        #[serde(default)]
        at: usize,
        #[serde(default)]
        removed: usize,
        #[serde(default)]
        inserted: String,
        #[serde(default)]
        text: String,
        #[serde(default)]
        cursor: usize,
        #[serde(default)]
        anchor: usize,
    },
}

fn left() -> String {
    "left".into()
}

/// The buttons and modifiers that the window says by name, as the words it says them in; any other word is taken as the main button
/// and no modifier, so that a message from a newer window is read and not refused.
const BUTTONS: [&str; 3] = ["left", "right", "middle"];
const MODS: [&str; 5] = ["shift", "ctrl", "alt", "cmd", "super"];

impl From<InputWire> for Input {
    fn from(wire: InputWire) -> Input {
        match wire {
            InputWire::Pointer { id, act, button, x, y } => {
                Input::Pointer { id, act, button: BUTTONS.into_iter().find(|name| *name == button).unwrap_or("left"), x, y }
            }
            InputWire::Key { key, mods, text } => {
                Input::Key { key, mods: mods.iter().filter_map(|word| MODS.into_iter().find(|name| name == word)).collect(), text }
            }
            InputWire::Edit { id, at, removed, inserted, text, cursor, anchor } => Input::Edit { id, at, removed, inserted, text, cursor, anchor },
        }
    }
}

impl From<Input> for InputWire {
    fn from(input: Input) -> InputWire {
        match input {
            Input::Pointer { id, act, button, x, y } => InputWire::Pointer { id, act, button: button.to_string(), x, y },
            Input::Key { key, mods, text } => InputWire::Key { key, mods: mods.into_iter().map(str::to_string).collect(), text },
            Input::Edit { id, at, removed, inserted, text, cursor, anchor } => InputWire::Edit { id, at, removed, inserted, text, cursor, anchor },
        }
    }
}

impl Serialize for Input {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        InputWire::from(self.clone()).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Input {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Input, D::Error> {
        InputWire::deserialize(deserializer).map(Input::from)
    }
}

/// The most text of one edit or key that the host passes on to a plugin: more is cut, so that a paste into a field of a panel does
/// not become a message that is over the plugin's line.
pub const INPUT_TEXT: usize = 32 * 1024;

/// An input as it is passed on: its texts cut to `INPUT_TEXT` bytes at the end of a whole cluster (a family of emoji that does not fit is left
/// out, not passed on as some of its members), and a pointer's place kept to a point.
pub fn bounded(input: Input) -> Input {
    fn cut(text: String) -> String {
        if text.len() <= INPUT_TEXT {
            return text;
        }
        crate::graphemes::head_bytes(&text, INPUT_TEXT).to_string()
    }
    match input {
        Input::Key { key, mods, text } => Input::Key { key, mods, text: text.map(cut) },
        Input::Edit { id, at, removed, inserted, text, cursor, anchor } => {
            Input::Edit { id, at, removed, inserted: cut(inserted), text: cut(text), cursor, anchor }
        }
        pointer => pointer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tsp::MAX_DEPTH;
    use crate::tsp::Doc;

    fn column(children: Vec<Value>) -> Value {
        json!({ "id": "panel", "mode": "inline", "listen": true, "k": "col", "p": {}, "c": [],
            "ops": [["add", "main", "panel", null, { "id": "main", "k": "col", "c": children }]] })
    }

    fn doc_of(news: &Native) -> Doc {
        let mut doc = Doc::default();
        doc.apply_native(news);
        doc
    }

    #[test]
    fn a_document_is_news_that_builds_the_same_tree_when_a_window_folds_it_in() {
        let sent = column(vec![
            json!({ "id": "head", "k": "text", "p": { "text": "Open PRs" } }),
            json!({ "id": "list", "k": "list", "p": { "selected": "a" }, "c": [
                { "id": "a", "k": "item", "p": { "label": "One", "actions": { "click": "open:1" } } },
                { "id": "b", "k": "item", "p": { "label": "Two" } },
            ] }),
        ]);
        let news = news(&sent).expect("a good document");
        let doc = doc_of(&news);
        let surface = doc.live().expect("a surface is open");
        assert_eq!((surface.id.as_str(), surface.nodes.len()), ("panel", 6));
        assert_eq!(surface.nodes["list"].children, ["a", "b"]);
        assert_eq!(surface.nodes["a"].props["actions"]["click"], "open:1");
        // The same document built by hand, one op at a time, is the same tree: ids, kinds, props and the order of the children.
        let mut by_hand = Doc::default();
        by_hand.apply_native(&Native::Snapshot {
            structured: true,
            surfaces: vec![Opened {
                id: "panel".into(),
                mode: "inline".into(),
                listen: true,
                applies: Vec::new(),
                ops: vec![
                    json!(["add", "main", "panel", null, { "id": "main", "k": "col" }]),
                    json!(["add", "head", "main", null, { "id": "head", "k": "text", "p": { "text": "Open PRs" } }]),
                    json!(["add", "list", "main", null, { "id": "list", "k": "list", "p": { "selected": "a" } }]),
                    json!(["add", "a", "list", null, { "id": "a", "k": "item", "p": { "label": "One", "actions": { "click": "open:1" } } }]),
                    json!(["add", "b", "list", null, { "id": "b", "k": "item", "p": { "label": "Two" } }]),
                ],
            }],
        });
        let hand = by_hand.live().expect("a surface");
        assert_eq!(hand.nodes.len(), surface.nodes.len());
        for (id, node) in &surface.nodes {
            let other = &hand.nodes[id];
            assert_eq!((&node.kind, &node.props, &node.children, &node.parent), (&other.kind, &other.props, &other.children, &other.parent), "{id}");
        }
    }

    #[test]
    fn a_second_snapshot_takes_the_place_of_the_first_and_closing_leaves_nothing() {
        let mut doc = Doc::default();
        doc.apply_native(&news(&column(vec![json!({ "id": "x", "k": "text", "p": { "text": "first" } })])).unwrap());
        doc.apply_native(&news(&column(vec![json!({ "id": "y", "k": "text", "p": { "text": "second" } })])).unwrap());
        let surface = doc.live().expect("a surface");
        assert!(surface.nodes.contains_key("y") && !surface.nodes.contains_key("x"));
        assert!(is_open(&news(&column(Vec::new())).unwrap()));
        doc.apply_native(&closing());
        assert!(!doc.is_open() && !is_open(&closing()));
    }

    #[test]
    fn a_document_with_only_a_root_node_is_taken_too() {
        let sent = json!({ "k": "col", "p": { "gap": 4 }, "c": [{ "id": "t", "k": "text", "p": { "text": "hi" } }] });
        let doc = doc_of(&news(&sent).unwrap());
        let surface = doc.live().expect("a surface");
        assert_eq!(surface.id, "panel");
        assert_eq!(surface.nodes["main"].props["gap"], 4);
        assert_eq!(surface.nodes["main"].children, ["t"]);
    }

    #[test]
    fn what_is_not_a_document_is_refused_with_a_reason() {
        for bad in [json!("text"), json!([1, 2]), json!({ "id": "p" }), json!({ "ops": [["add", "x"]] }), json!({ "ops": ["add"] })] {
            assert!(matches!(news(&bad), Err(Refused::Bad(_))), "{bad}");
        }
    }

    #[test]
    fn a_document_over_ten_thousand_nodes_is_refused_as_over_budget() {
        let rows: Vec<Value> = (0..PANEL_NODES).map(|at| json!({ "id": format!("n{at}"), "k": "text", "p": { "text": "x" } })).collect();
        let refused = news(&column(rows)).expect_err("main, the surface and the rows are more than the budget");
        assert!(matches!(&refused, Refused::Budget(why) if why.contains("10000")), "{refused:?}");
        let fits: Vec<Value> = (0..PANEL_NODES - 2).map(|at| json!({ "id": format!("n{at}"), "k": "text" })).collect();
        assert!(news(&column(fits)).is_ok(), "the surface, main and {} rows are exactly the budget", PANEL_NODES - 2);
    }

    #[test]
    fn a_document_over_a_mebibyte_of_text_is_refused_as_over_budget() {
        let big = "x".repeat(PANEL_TEXT / 2 + 1);
        let sent = column(vec![
            json!({ "id": "a", "k": "md", "p": { "text": big.clone() } }),
            json!({ "id": "b", "k": "md", "p": { "text": [{ "t": big }] } }),
        ]);
        assert!(matches!(news(&sent), Err(Refused::Budget(why)) if why.contains("KiB")));
        let half = "x".repeat(PANEL_TEXT / 2);
        assert!(news(&column(vec![json!({ "id": "a", "k": "md", "p": { "text": half } })])).is_ok());
    }

    #[test]
    fn a_tree_deeper_than_the_protocol_allows_is_refused_and_one_at_the_limit_is_taken() {
        let ops = |levels: usize| -> Value {
            let mut ops = vec![json!(["add", "n0", "panel", null, { "id": "n0", "k": "col" }])];
            for level in 1..levels {
                ops.push(json!(["add", format!("n{level}"), format!("n{}", level - 1), null, { "id": format!("n{level}"), "k": "col" }]));
            }
            json!({ "id": "panel", "ops": ops })
        };
        assert!(news(&ops(MAX_DEPTH)).is_ok());
        assert!(matches!(news(&ops(MAX_DEPTH + 1)), Err(Refused::Bad(why)) if why.contains("deeper")));
    }

    #[test]
    fn the_news_is_flat_however_deep_the_document_was_nested() {
        let mut node = json!({ "id": "leaf", "k": "text", "p": { "text": "deep" } });
        for level in 0..40 {
            node = json!({ "id": format!("c{level}"), "k": "col", "c": [node] });
        }
        let sent = json!({ "id": "panel", "ops": [["add", "main", "panel", null, node]] });
        let Native::Snapshot { surfaces, .. } = news(&sent).unwrap() else { panic!("a snapshot") };
        // Each op carries one node and no `c`: nothing in it is deeper than a node.
        assert!(surfaces[0].ops.iter().all(|op| op[4].get("c").is_none()));
        // And what is sent can be written and read back as a line.
        let line = serde_json::to_string(&surfaces[0]).unwrap();
        assert_eq!(serde_json::from_str::<Opened>(&line).unwrap(), surfaces[0]);
    }

    #[test]
    fn the_key_of_a_fence_is_the_same_for_the_same_code_and_differs_by_plugin_language_and_code() {
        let key = FenceKey::of("p", "mermaid", "graph TD");
        assert_eq!(key, FenceKey::of("p", "mermaid", "graph TD"));
        assert_ne!(key, FenceKey::of("q", "mermaid", "graph TD"));
        assert_ne!(key, FenceKey::of("p", "dot", "graph TD"));
        assert_ne!(key, FenceKey::of("p", "mermaid", "graph LR"));
        assert_eq!(FenceKey::of("p", "x", "").code, 0xcbf2_9ce4_8422_2325);
    }

    #[test]
    fn an_input_goes_through_the_wire_and_comes_back_as_it_was() {
        let inputs = [
            Input::Pointer { id: "pr-12/review".into(), act: Some("review:12".into()), button: "left", x: 3.5, y: 4.0 },
            Input::Pointer { id: "row".into(), act: None, button: "right", x: 0.0, y: 0.0 },
            Input::Key { key: "enter".into(), mods: vec!["ctrl", "shift"], text: Some("\n".into()) },
            Input::Edit { id: "filter".into(), at: 2, removed: 1, inserted: "é".into(), text: "abé".into(), cursor: 3, anchor: 3 },
            // A selection: the cursor and the anchor are two places, and each one comes back as the place it was.
            Input::Edit { id: "filter".into(), at: 0, removed: 0, inserted: "a".into(), text: "abé".into(), cursor: 3, anchor: 1 },
        ];
        for input in inputs {
            let line = serde_json::to_string(&input).unwrap();
            assert_eq!(serde_json::from_str::<Input>(&line).unwrap(), input, "{line}");
        }
        // A word that this build does not know is the main button and no modifier, not a refusal.
        let odd = r#"{"kind":"pointer","id":"x","button":"thumb"}"#;
        assert_eq!(serde_json::from_str::<Input>(odd).unwrap(), Input::Pointer { id: "x".into(), act: None, button: "left", x: 0.0, y: 0.0 });
        let keyed = r#"{"kind":"key","key":"a","mods":["hyper","alt"]}"#;
        assert_eq!(serde_json::from_str::<Input>(keyed).unwrap(), Input::Key { key: "a".into(), mods: vec!["alt"], text: None });
    }

    #[test]
    fn a_long_text_in_an_input_is_cut_at_a_character_before_it_is_passed_on() {
        let long = "é".repeat(INPUT_TEXT);
        let Input::Edit { inserted, text, .. } = bounded(Input::Edit { id: "f".into(), at: 0, removed: 0, inserted: long.clone(), text: long, cursor: 0, anchor: 0 }) else { panic!("an edit") };
        assert!(inserted.len() <= INPUT_TEXT && text.len() <= INPUT_TEXT);
        assert!(inserted.chars().all(|ch| ch == 'é'));
        let pointer = Input::Pointer { id: "a".into(), act: None, button: "left", x: 1.0, y: 2.0 };
        assert_eq!(bounded(pointer.clone()), pointer);
    }

    #[test]
    fn a_long_text_in_an_input_is_cut_between_clusters_and_a_family_that_does_not_fit_is_left_out_whole() {
        // The count falls right after the first member of a family: that is the end of a whole char, and the joiner after it is what the cut loses.
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
        let room = INPUT_TEXT - 4;
        let long = format!("{}{family}", "a".repeat(room));
        // The cut is compared by its length and its end: a failure that printed 32 KB of letters twice would say nothing.
        let only_letters = |cut: &str| cut.len() == room && cut.bytes().all(|byte| byte == b'a');
        let Input::Edit { inserted, text, .. } = bounded(Input::Edit { id: "f".into(), at: 0, removed: 0, inserted: long.clone(), text: long.clone(), cursor: 0, anchor: 0 }) else { panic!("an edit") };
        assert!(only_letters(&inserted), "the family is not passed on as a man: {} bytes ending {:?}", inserted.len(), inserted.chars().last());
        assert!(only_letters(&text), "nor in the whole text of the field: {} bytes ending {:?}", text.len(), text.chars().last());
        let Input::Key { text, .. } = bounded(Input::Key { key: "v".into(), mods: vec![], text: Some(long) }) else { panic!("a key") };
        assert!(text.as_deref().is_some_and(only_letters), "nor in the text of a key: {:?} bytes", text.as_ref().map(String::len));
        // A family that ends within the count is whole.
        let fits = format!("{}{family}", "a".repeat(INPUT_TEXT - 25));
        let Input::Key { text, .. } = bounded(Input::Key { key: "v".into(), mods: vec![], text: Some(fits.clone()) }) else { panic!("a key") };
        assert!(text.as_deref() == Some(fits.as_str()), "a family that fits is passed on whole: {:?} bytes of {}", text.as_ref().map(String::len), fits.len());
    }

    #[test]
    fn a_click_is_told_to_a_plugin_as_the_same_message_that_a_pane_would_read() {
        let input = Input::Pointer { id: "ok".into(), act: Some("go".into()), button: "left", x: 1.0, y: 2.0 };
        let body = crate::tsp::input_body("panel", &input);
        assert_eq!(body["ev"], "pointer");
        assert_eq!((body["sf"].as_str(), body["id"].as_str(), body["do"].as_str()), (Some("panel"), Some("ok"), Some("go")));
        // The pane's line is this body with its framing: what a pane's program reads is unchanged.
        assert_eq!(crate::tsp::input_wire("panel", &input), crate::tsp::wire('e', &body));
    }
}
