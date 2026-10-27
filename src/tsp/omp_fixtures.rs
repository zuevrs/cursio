//! What omp 18.13.0 describes, written from its source and not recorded from a run (omp is never run here): the shapes that the
//! tests of the host feed it. The Ask dialog is `pi-tui/src/overlays/ask-dialog.ts` `describe()`, the events are
//! `pi-wire/src/tsp.ts` and the hello is `pi-tui/src/native/encode.ts` (their copies are in
//! `.par/runs/research18_tern_omp_surfaces/evidence/omp-18.13.0/`).

use super::*;

pub(super) const SIZE: Size = Size { cols: 60, rows: 12, cell_w: 8, cell_h: 17 };

/// One message of the protocol, as the program writes it.
pub(super) fn feed(tsp: &mut Tsp, verb: char, body: Value) -> Fed {
    tsp.feed(format!("\x1b_tsp;{verb};{body}\x1b\\").as_bytes())
}

/// The messages that bytes written to a program hold, read back: what the host replied, or what a window said.
pub(super) fn said(bytes: &[u8]) -> Vec<Value> {
    String::from_utf8_lossy(bytes)
        .split("\x1b\\")
        .filter(|part| !part.is_empty())
        .map(|part| {
            let body = part.strip_prefix("\x1b_tsp;").expect("every message is one");
            serde_json::from_str(&body[2..]).expect("with a body in JSON")
        })
        .collect()
}

/// What a window that was told these pieces of news holds.
pub(super) fn window_of(news: &[Native]) -> Doc {
    let mut window = Doc::default();
    for one in news {
        window.apply_native(one);
    }
    window
}

/// Omp's query, which lists what it applies for a terminal that edits: `edit`, `undo` and `send`.
pub(super) fn omp_query(tsp: &mut Tsp) -> Fed {
    feed(tsp, 'q', json!({ "q": "hello", "v": [1], "features": ["edit", "undo", "send"] }))
}

/// A surface with the three regions that omp fills, as it opens one.
pub(super) fn open_regions(tsp: &mut Tsp) {
    feed(tsp, 'o', json!({ "id": "s:1", "mode": "inline", "title": "omp", "role": "omp.session" }));
    let ops = json!([
        ["add", "main", "s:1", null, { "id": "main", "k": "col" }],
        ["add", "dock", "s:1", null, { "id": "dock", "k": "col" }],
        ["add", "layer", "s:1", null, { "id": "layer", "k": "col" }]
    ]);
    feed(tsp, 'f', json!({ "sf": "s:1", "s": 1, "ops": ops }));
}

/// Puts a node under a region, as a frame of the program does.
pub(super) fn add_to(tsp: &mut Tsp, region: &str, node: Value, s: u64) -> Fed {
    feed(tsp, 'f', json!({ "sf": "s:1", "s": s, "ops": [["add", node["id"], region, null, node]] }))
}

fn button(id: &str, label: &str, act: &str, keys: &[&str]) -> Value {
    let mut inside = vec![json!({ "id": format!("{id}.l"), "k": "text", "p": { "text": label } })];
    if !keys.is_empty() {
        inside.push(json!({ "id": format!("{id}.k"), "k": "kbd", "p": { "keys": keys } }));
    }
    json!({ "id": id, "k": "row", "p": { "role": "omp.btn", "gap": "xs", "align": "center", "actions": { "click": act } }, "c": inside })
}

fn item(root: &str, key: &str, label: &str, role: &str, detail: Option<&str>, recommended: bool, checked: bool) -> Value {
    let mut p = json!({ "label": [{ "t": label }], "role": role });
    if let Some(detail) = detail {
        p["detail"] = json!([{ "t": detail }]);
    }
    if recommended {
        p["value"] = json!([{ "t": "Recommended" }]);
    }
    if checked {
        p["tone"] = json!("accent");
        p["icon"] = json!("check");
    }
    json!({ "id": format!("{root}/q0/{key}"), "k": "item", "p": p })
}

fn bar(root: &str, buttons: Vec<Value>) -> Value {
    let mut all = vec![json!({ "id": format!("{root}/sp"), "k": "spacer", "p": { "grow": 1 } })];
    all.extend(buttons);
    json!({ "id": format!("{root}/actions"), "k": "row", "p": { "role": "omp.actions", "gap": "sm" }, "c": all })
}

/// The Ask dialog of `/askdemo two` (two questions and a Review page) as omp 18.13.0 describes it on the first question: a `col` of
/// role `omp.editor.ask` in the composer's place (no `overlay`, no `layer`), with the question tabs, the question, the answers
/// as `omp.ask.option` rows (the last is `omp.ask.other`, with the keys `option:N` and `other`) and the action bar.
pub(super) fn ask_in_dock(active: &str, selected: &str) -> Value {
    let root = "ask";
    json!({ "id": root, "k": "col", "p": { "role": "omp.editor.ask", "gap": "md" }, "c": [
        { "id": format!("{root}/head"), "k": "row", "p": { "role": "omp.ask.head", "align": "center" }, "c": [
            { "id": format!("{root}/tabs"), "k": "tabs", "p": { "role": "omp.ask.questions", "active": active, "actions": { "click": "select" }, "items": [
                { "id": "0", "label": [{ "t": "Mode" }] }, { "id": "1", "label": [{ "t": "Parts" }] }, { "id": "submit", "label": [{ "t": "Review" }] }] } }] },
        { "id": format!("{root}/question"), "k": "md", "p": { "role": "omp.ask.question", "text": "How should the work be done?" } },
        { "id": format!("{root}/q0"), "k": "list", "p": { "role": "omp.ask.options", "selected": selected }, "c": [
            item(root, "option:0", "Review", "omp.ask.option", Some("Look at the last commits"), true, false),
            item(root, "option:1", "Ship", "omp.ask.option", Some("Cut a release"), false, false),
            item(root, "option:2", "Wait", "omp.ask.option", None, false, false),
            item(root, "other", "Other\u{2026}", "omp.ask.other", Some("Type your own answer"), false, false)] },
        bar(root, vec![
            button(&format!("{root}/hide"), "Hide", "hide", &["ctrl", "h"]),
            button(&format!("{root}/note"), "Note", "note", &["n"]),
            button(&format!("{root}/cancel"), "Skip", "cancel", &["esc"]),
            button(&format!("{root}/submit"), "Next", "submit", &["enter"])]),
    ] })
}

/// The same dialog on a question of boxes (`multi`): rows of role `omp.ask.check`, the last `omp.ask.other.check`, a ticked one
/// carries the check glyph, and a row that the cursor is on has its key in `selected`.
pub(super) fn ask_boxes_in_dock() -> Value {
    let root = "ask";
    json!({ "id": root, "k": "col", "p": { "role": "omp.editor.ask", "gap": "md" }, "c": [
        { "id": format!("{root}/question"), "k": "md", "p": { "role": "omp.ask.question", "text": "Which parts?" } },
        { "id": format!("{root}/q0"), "k": "list", "p": { "role": "omp.ask.options", "selected": "option:1" }, "c": [
            item(root, "option:0", "Tests", "omp.ask.check", None, false, false),
            item(root, "option:1", "Lints", "omp.ask.check", Some("clippy and fmt"), false, true),
            item(root, "other", "Other\u{2026}", "omp.ask.other.check", Some("Type your own answer"), false, false)] },
        bar(root, vec![
            button(&format!("{root}/cancel"), "Skip", "cancel", &["esc"]),
            button(&format!("{root}/submit"), "Submit", "submit", &["enter"])]),
    ] })
}

/// The Review page of the same dialog: what is unanswered, then each answer as a pair, and Submit.
pub(super) fn ask_review_in_dock() -> Value {
    let root = "ask";
    json!({ "id": root, "k": "col", "p": { "role": "omp.editor.ask", "gap": "md" }, "c": [
        { "id": format!("{root}/head"), "k": "row", "p": { "role": "omp.ask.head", "align": "center" }, "c": [
            { "id": format!("{root}/tabs"), "k": "tabs", "p": { "role": "omp.ask.questions", "active": "submit", "actions": { "click": "select" }, "items": [
                { "id": "0", "label": [{ "t": "\u{2713} ", "s": "success" }, { "t": "Mode" }] }, { "id": "1", "label": [{ "t": "Parts" }] },
                { "id": "submit", "label": [{ "t": "Review" }] }] } }] },
        { "id": format!("{root}/notice"), "k": "text", "p": { "role": "omp.ask.notice", "spans": [
            { "t": "1 unanswered", "s": "warning" }, { "t": " \u{b7} Submit still sends the rest" }] } },
        { "id": format!("{root}/answers"), "k": "kv", "p": { "role": "omp.ask.answers", "items": [
            { "k": "Mode", "v": [{ "t": "Review" }] }, { "k": "Parts", "v": [{ "t": "Unanswered", "s": "warning" }] }] } },
        bar(root, vec![
            button(&format!("{root}/cancel"), "Skip", "cancel", &["esc"]),
            button(&format!("{root}/submit"), "Submit", "submit", &["enter"])]),
    ] })
}

/// The dialog hidden: one row in the composer's place, the question clipped to a line, Skip and Show.
pub(super) fn ask_hidden_in_dock() -> Value {
    let root = "ask";
    let summary = json!({ "id": format!("{root}/summary"), "k": "text", "p": { "role": "omp.ask.summary", "truncate": "end", "spans": [
        { "t": "Question  ", "s": "muted" }, { "t": "How should the work be done?" }] } });
    let items = vec![summary, button(&format!("{root}/cancel"), "Skip", "cancel", &["esc"]), button(&format!("{root}/show"), "Show", "show", &["ctrl", "h"])];
    json!({ "id": root, "k": "col", "p": { "role": "omp.editor.ask.hidden", "gap": "md" }, "c": [
        { "id": format!("{root}/actions"), "k": "row", "p": { "role": "omp.actions", "gap": "sm" }, "c": items }] })
}
