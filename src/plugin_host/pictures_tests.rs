//! The picture kind in a plugin's document, as the host does it (b2696). A stand-in plugin is the lines that a plugin PROCESS writes to its output, fed to the engine as its reader gives
//! them (as the panel tests of the engine do): what the engine tells the windows is read from the effects it returns. No program is started, nothing is fetched, and a picture is a file in
//! a folder of the test's own. Plugins with no `run` may give pictures too, but a picture is only ever sent by a process: the data-only plugins have no way to say one.

use super::*;
use crate::plugin_proto::picture;
use crate::testkit::scratch::Scratch;

/// A real PNG of `width` by `height`.
pub(super) fn png(width: u32, height: u32) -> Vec<u8> {
    crate::term_images::encode_uncompressed_png(width, height, 6, &vec![120u8; (width * height * 4) as usize]).expect("a PNG")
}

/// An engine with one plugin, `demo`, that is running (its first run is 1), declares the panel `main` and the fence `kanban` and the word `places` (so that it may fill the places of the
/// window), and has a PNG of 5 by 3 at `img/logo.png` in its folder. The scratch folder is the test's: it goes away when it is dropped.
pub(super) fn running_demo(name: &str, t0: Instant) -> (Engine, Scratch) {
    running_demo_with(name, t0, "capabilities = [\"places\"]\n")
}

/// The same with the lines that stand above the first table of the manifest chosen by the test (`capabilities`, for a plugin that declares none or other words than the places').
pub(super) fn running_demo_with(name: &str, t0: Instant, top: &str) -> (Engine, Scratch) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    let (data, plugin) = (root.join("data"), root.join("plugin"));
    std::fs::create_dir_all(plugin.join("img")).expect("the plugin's folder");
    std::fs::create_dir_all(&data).expect("the engine's folder");
    std::fs::write(plugin.join("img/logo.png"), png(5, 3)).expect("a picture");
    let mut engine = Engine::new(Budgets::default(), data, None, false);
    let manifest = parse_manifest(
        &format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"-c\", \"true\"]\n{top}[[panels]]\nid = \"main\"\ntitle = \"Main\"\n[[fences]]\nlang = \"kanban\"\n"),
        "demo",
    )
    .expect("a manifest");
    let disc = DiscoveredPlugin { id: "demo".to_string(), dir: plugin, manifest_sha256: Some("sha1".to_string()), run_sha256: None, manifest: Ok(manifest) };
    let mut approvals = ApprovalStore::default();
    approvals.approve("demo", "sha1", "cli", 1);
    engine.sync(vec![disc], &HashSet::from(["demo".to_string()]), &approvals, &BTreeMap::new(), t0);
    assert_eq!(engine.slots["demo"].status, PluginStatus::Running);
    (engine, scratch)
}

/// One request from the plugin `demo` (its first run), as the host reads a line of its output.
pub(super) fn said(engine: &mut Engine, method: &str, params: Value, now: Instant) -> Vec<EngineEffect> {
    let line = json!({ "jsonrpc": "2.0", "id": 5, "method": method, "params": params }).to_string();
    engine.on_stdout_line("demo", 1, &line, now).0
}

/// The documents that the effects tell the windows of.
pub(super) fn panel_news(effects: &[EngineEffect]) -> Vec<&tsp::Native> {
    effects.iter().filter_map(|effect| match effect { EngineEffect::PanelNews { news, .. } => Some(news), _ => None }).collect()
}

/// The answer that the plugin was sent, as the text of the line, whatever it said: the error's words or the result.
pub(super) fn answers(effects: &[EngineEffect]) -> Vec<String> {
    effects.iter().filter_map(|effect| match effect { EngineEffect::SendLine { line, .. } => Some(line.clone()), _ => None }).collect()
}

/// What a window is told of the node `id` of a document: its props.
fn props_of(news: &tsp::Native, id: &str) -> serde_json::Map<String, Value> {
    let tsp::Native::Snapshot { surfaces, .. } = news else { panic!("a snapshot") };
    surfaces[0]
        .ops
        .iter()
        .find(|op| op[0] == "add" && op[1] == id)
        .and_then(|op| op[4]["p"].as_object().cloned())
        .unwrap_or_else(|| panic!("no node `{id}` in {surfaces:?}"))
}

fn doc_of_picture(spec: Value) -> Value {
    json!({ "k": "col", "c": [{ "id": "logo", "k": "image", "p": spec }] })
}

#[test]
fn a_document_with_a_picture_from_the_plugins_folder_is_told_with_the_file_the_host_kept() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("picture-doc", t0);
    let doc = doc_of_picture(json!({ "src": "img/logo.png", "alt": "the logo" }));
    let told = said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": doc }), t0);
    let news = panel_news(&told);
    assert_eq!(news.len(), 1, "the document is told: {told:?}");
    let props = props_of(news[0], "logo");
    let file = props.get("file").and_then(Value::as_str).unwrap_or_else(|| panic!("a window is told the file that the host kept, not the plugin's words for where the picture is: {props:?}"));
    assert!(picture::is_kept(file), "a file of the host's own folder: {file}");
    assert_eq!((props["pw"].as_u64(), props["ph"].as_u64()), (Some(5), Some(3)), "the size that the host read");
    assert!(!props.contains_key("src") && props["alt"] == "the logo", "{props:?}");
    assert_eq!(std::fs::read(file).unwrap(), png(5, 3), "what is drawn is what was checked");
}

#[test]
fn a_picture_that_is_an_address_or_leaves_the_folder_refuses_the_document_with_the_reason_and_the_last_good_one_stays() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("picture-refused", t0);
    said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": doc_of_picture(json!({ "src": "img/logo.png" })) }), t0);
    assert!(engine.slots["demo"].panels["main"].shown);
    let refused = said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": doc_of_picture(json!({ "src": "https://example.com/logo.png" })) }), t0 + Duration::from_millis(200));
    assert!(panel_news(&refused).is_empty(), "a document with such a picture is not told");
    assert!(answers(&refused).iter().any(|line| line.contains("\"error\"") && line.contains("address") && line.contains("fetches nothing")), "the plugin is answered with the reason: {refused:?}");
    assert!(
        refused.iter().any(|effect| matches!(effect, EngineEffect::BroadcastToast { level, sub: Some(sub), .. } if level == "bad" && sub.contains("address"))),
        "{refused:?}"
    );
    assert!(!refused.iter().any(|effect| matches!(effect, EngineEffect::PanelClosed { .. })), "the last good document is left");
    // A path that leaves the folder, and bytes that are no picture.
    let out = said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": doc_of_picture(json!({ "src": "../data/x.png" })) }), t0 + Duration::from_secs(6));
    assert!(answers(&out).iter().any(|line| line.contains("\"error\"") && line.contains("..")), "{out:?}");
    let no_picture = said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": doc_of_picture(json!({ "data": crate::mcp::base64(b"<svg></svg>") })) }), t0 + Duration::from_secs(12));
    assert!(answers(&no_picture).iter().any(|line| line.contains("\"error\"") && line.contains("PNG")), "{no_picture:?}");
    assert!(engine.slots["demo"].panels["main"].shown);
}

#[test]
fn a_document_with_more_pictures_than_a_document_holds_is_a_refusal_of_the_budget_and_names_the_cap() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("picture-many", t0);
    let many: Vec<Value> = (0..=picture::MOST_PICTURES).map(|n| json!({ "id": format!("p{n}"), "k": "image", "p": { "src": "img/logo.png" } })).collect();
    let refused = said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": { "k": "col", "c": many } }), t0);
    assert!(panel_news(&refused).is_empty());
    assert!(answers(&refused).iter().any(|line| line.contains("more than 8 pictures")), "{refused:?}");
}

#[test]
fn the_answer_to_a_fence_with_a_picture_is_settled_like_a_panel_and_a_bad_one_is_an_error_for_the_window() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = running_demo("picture-fence", t0);
    let ask = |engine: &mut Engine, token: u64, answer: Value| {
        let asked = engine.fence("demo", "kanban", "todo", token, t0).expect("a fence that the plugin draws");
        let sent: Value = serde_json::from_str(&answers(&asked)[0]).unwrap();
        let line = json!({ "jsonrpc": "2.0", "id": sent["id"], "result": { "doc": answer } }).to_string();
        engine.on_stdout_line("demo", 1, &line, t0 + Duration::from_millis(30)).0
    };
    let done = ask(&mut engine, 7, doc_of_picture(json!({ "src": "img/logo.png" })));
    let good = done.iter().find_map(|effect| match effect { EngineEffect::FenceDone { token: 7, result: Ok(news) } => Some(news), _ => None }).expect("the block is drawn");
    assert!(props_of(good, "logo")["file"].as_str().is_some_and(picture::is_kept));
    let done = ask(&mut engine, 8, doc_of_picture(json!({ "src": "http://example.com/a.png" })));
    assert!(done.iter().any(|effect| matches!(effect, EngineEffect::FenceDone { token: 8, result: Err(why) } if why.contains("address"))), "{done:?}");
}
