//! The pictures of a plugin's document (b2696): an `image` node is read by the host where the plugin runs, and a window is told the file that the host kept for it (`file`, `pw`, `ph`)
//! and none of what the plugin wrote to say where the picture is (`src`, `data`, or a `file` of its own). A document with a picture that is refused is refused whole.

use crate::plugin_proto::picture;
use crate::testkit::scratch::Scratch;
use crate::tsp::panel::{self, Refused, news, news_with_pictures};
use crate::tsp::{Doc, Native};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::PathBuf;

fn png(width: u32, height: u32) -> Vec<u8> {
    crate::term_images::encode_uncompressed_png(width, height, 6, &vec![90u8; (width * height * 4) as usize]).expect("a PNG")
}

/// A plugin's folder and the folder of kept pictures, in one scratch folder.
struct Place {
    _scratch: Scratch,
    plugin: PathBuf,
    kept: PathBuf,
}

fn place(name: &str) -> Place {
    let scratch = Scratch::new(name);
    let plugin = scratch.create().join("plugin");
    fs::create_dir_all(plugin.join("img")).expect("the plugin's folder");
    let kept = scratch.path().join("kept");
    Place { _scratch: scratch, plugin, kept }
}

/// A document with `children` in its column, as a plugin writes one.
fn column(children: Vec<Value>) -> Value {
    json!({ "id": "panel", "mode": "inline", "listen": true,
        "ops": [["add", "main", "panel", null, { "id": "main", "k": "col", "c": children }]] })
}

fn told(news: &Native, id: &str) -> Map<String, Value> {
    let Native::Snapshot { surfaces, .. } = news else { panic!("a snapshot") };
    for op in &surfaces[0].ops {
        if op[0] == "add" && op[1] == id {
            return op[4]["p"].as_object().cloned().unwrap_or_default();
        }
    }
    panic!("no node `{id}` in {surfaces:?}");
}

#[test]
fn an_image_node_is_told_with_the_file_the_host_kept_and_none_of_the_plugins_words_for_where_it_is() {
    let place = place("panel-picture");
    fs::write(place.plugin.join("img/logo.png"), png(9, 6)).unwrap();
    let doc = column(vec![
        json!({ "id": "logo", "k": "image", "p": { "src": "img/logo.png", "alt": "the logo", "w": 32, "file": "/etc/passwd", "pw": 1, "ph": 1 } }),
        json!({ "id": "bytes", "k": "image", "p": { "data": crate::mcp::base64(&png(2, 3)) } }),
        json!({ "id": "words", "k": "text", "p": { "text": "src stays a word here", "src": "img/logo.png" } }),
    ]);
    let made = news_with_pictures(&doc, &place.plugin, &place.kept).expect("a document with two pictures");
    let logo = told(&made, "logo");
    let file = logo["file"].as_str().expect("the kept file");
    assert_eq!(PathBuf::from(file).parent(), Some(place.kept.as_path()), "the file is the host's, not the plugin's nor `/etc/passwd`");
    assert_eq!((logo["pw"].as_u64(), logo["ph"].as_u64()), (Some(9), Some(6)), "the size is what the host read, not the plugin's word");
    assert!(!logo.contains_key("src") && !logo.contains_key("data"), "{logo:?}");
    assert_eq!((logo["alt"].as_str(), logo["w"].as_u64()), (Some("the logo"), Some(32)), "what the plugin said of the look stays");
    let bytes = told(&made, "bytes");
    assert!(bytes["file"].as_str().is_some_and(|file| PathBuf::from(file).parent() == Some(place.kept.as_path())) && !bytes.contains_key("data"), "{bytes:?}");
    // A node of another kind is told as it was written, whatever words it has: it is no picture, so no file is read or kept for it.
    let words = told(&made, "words");
    assert_eq!((words["src"].as_str(), words["text"].as_str()), (Some("img/logo.png"), Some("src stays a word here")));
    assert!(!words.contains_key("file") && !words.contains_key("pw"), "{words:?}");
}

#[test]
fn an_image_found_by_ops_is_settled_too_and_a_document_with_none_is_told_as_it_always_was() {
    let place = place("panel-picture-ops");
    fs::write(place.plugin.join("img/a.png"), png(4, 4)).unwrap();
    let by_ops = json!({ "id": "panel", "ops": [
        ["add", "main", "panel", null, { "id": "main", "k": "col" }],
        ["add", "i", "main", null, { "id": "i", "k": "image", "p": { "src": "img/a.png" } }],
        ["set", "i", { "alt": "late" }],
    ] });
    let made = news_with_pictures(&by_ops, &place.plugin, &place.kept).expect("ops with a picture");
    let props = told(&made, "i");
    assert!(props["file"].as_str().is_some() && !props.contains_key("src") && props["alt"] == "late", "{props:?}");
    let plain = column(vec![json!({ "id": "t", "k": "text", "p": { "text": "no picture here" } })]);
    assert_eq!(news_with_pictures(&plain, &place.plugin, &place.kept).unwrap(), news(&plain).unwrap());
    assert!(!place.kept.join("anything").exists());
}

#[test]
fn a_document_with_a_picture_that_is_refused_is_refused_whole_and_says_which() {
    let place = place("panel-picture-refused");
    let one = |props: Value| column(vec![json!({ "id": "ok", "k": "text", "p": { "text": "fine" } }), json!({ "id": "pic", "k": "image", "p": props })]);
    let refused = |doc: Value| news_with_pictures(&doc, &place.plugin, &place.kept).expect_err("a document that is not taken");
    match refused(one(json!({ "src": "https://example.com/a.png" }))) {
        Refused::Bad(why) => assert!(why.contains("image `pic`") && why.contains("address"), "{why}"),
        other => panic!("a bad document: {other:?}"),
    }
    match refused(one(json!({ "src": "../secret.png" }))) {
        Refused::Bad(why) => assert!(why.contains("image `pic`"), "{why}"),
        other => panic!("a bad document: {other:?}"),
    }
    match refused(one(json!({}))) {
        Refused::Bad(why) => assert!(why.contains("one of the two"), "{why}"),
        other => panic!("a bad document: {other:?}"),
    }
    // A document over a cap is a refusal of the budget, which the host says as such.
    let many: Vec<Value> = (0..=picture::MOST_PICTURES).map(|n| json!({ "id": format!("p{n}"), "k": "image", "p": { "data": crate::mcp::base64(&png(1 + n as u32, 1)) } })).collect();
    match refused(column(many)) {
        Refused::Budget(why) => assert!(why.contains("pictures"), "{why}"),
        other => panic!("a budget refusal: {other:?}"),
    }
    assert!(fs::read_dir(&place.kept).map_or(0, |entries| entries.count()) <= picture::MOST_PICTURES, "at most what was taken before the count was reached");
}

#[test]
fn the_alt_words_of_a_picture_are_what_a_script_and_a_menu_read_of_it() {
    let place = place("panel-picture-words");
    fs::write(place.plugin.join("img/a.png"), png(4, 4)).unwrap();
    let doc = column(vec![json!({ "id": "pic", "k": "image", "p": { "src": "img/a.png", "alt": "build status" } })]);
    let made = news_with_pictures(&doc, &place.plugin, &place.kept).unwrap();
    let mut shown = Doc::default();
    shown.apply_native(&made);
    let words = panel::describe(&shown);
    assert!(words.contains("image pic: build status"), "{words}");
}
