//! `cursio plugin check` on plugins of kind `luau` (b2709): the code is run once in the window's own VM behind the engine's own door, and what it asked for is read back. Nothing here starts a program, opens
//! a window or writes to a person's folders, so the cases run headless in `cargo test`, the way the plugins of the repository are loaded by the command itself.

use super::*;
use crate::plugin_proto::LUAU_SINCE;
use crate::testkit::scratch::Scratch;

/// A plugin of kind `luau`, `demo`, whose manifest has the lines `top` after `engines` and whose entry is `code`.
fn luau_plugin(name: &str, top: &str, code: &str) -> Scratch {
    let scratch = Scratch::new(name);
    let dir = scratch.create();
    let manifest = format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n{top}");
    std::fs::write(dir.join("plugin.toml"), manifest).expect("a manifest");
    std::fs::write(dir.join("init.luau"), code).expect("the entry");
    scratch
}

/// The manifest lines of a plugin that may fill places and has one panel, `board`.
const PLACES_AND_A_PANEL: &str = "capabilities = [\"places\"]\n\n[[panels]]\nid = \"board\"\ntitle = \"Board\"\n";

#[test]
fn a_luau_plugin_that_fills_a_chip_and_draws_a_panel_is_loaded_and_what_it_drew_is_read_back() {
    let plugin = luau_plugin(
        "check-draws",
        PLACES_AND_A_PANEL,
        "cursio.place{ place = \"pane.chip\", data = { text = \"3 open\", tone = \"good\", tip = \"Open pull requests\" } }\n\
         cursio.panel{ panel = \"board\", doc = ui.col{ ui.text(\"Board\"), ui.row{ ui.badge(\"3\") } } }\n\
         print(\"drawn\")\n",
    );
    let report = check_folder(plugin.path(), None);
    assert!(report.ok, "{}", report.words());
    assert_eq!((report.kind, report.id.as_str()), ("luau", "demo"));
    assert_eq!(report.files.len(), 1, "{:?}", report.files);
    assert_eq!(report.printed, ["drawn"]);
    assert!(report.memory_bytes > 0, "the VM held something");
    let [chip] = report.places.as_slice() else { panic!("one chip: {:?}", report.places) };
    assert_eq!((chip.place.as_str(), chip.text.as_str(), chip.tone, chip.tip.as_str()), ("pane.chip", "3 open", Some("good"), "Open pull requests"));
    let [panel] = report.panels.as_slice() else { panic!("one panel: {:?}", report.panels) };
    assert_eq!((panel.panel.as_str(), panel.nodes), ("board", 4));
    assert_eq!(panel.outline, ["col", "  text \"Board\"", "  row", "    badge \"3\""]);

    let words = report.words();
    assert!(words.contains("pane.chip: \"3 open\", tone good") && words.contains("board: 4 nodes") && words.ends_with("ok\n"), "{words}");
    let json = report.json();
    assert_eq!((json["ok"].as_bool(), json["places"][0]["text"].as_str(), json["panels"][0]["nodes"].as_u64()), (Some(true), Some("3 open"), Some(4)), "{json}");
}

#[test]
fn code_that_does_not_load_is_a_problem_that_names_its_file_and_line_and_the_report_says_not_ok() {
    let plugin = luau_plugin("check-syntax", "", "local ready = true\nlocal = = 1\n");
    let report = check_folder(plugin.path(), None);
    assert!(!report.ok && report.files.is_empty(), "{}", report.words());
    let [problem] = report.problems.as_slice() else { panic!("one problem: {:?}", report.problems) };
    assert!(problem.contains("init") && problem.contains(":2"), "the file and the line: {problem}");
    assert!(report.words().ends_with("not ok: 1 problem\n"), "{}", report.words());
}

#[test]
fn a_call_that_the_door_refused_is_a_problem_even_when_the_code_caught_the_error_itself() {
    let plugin = luau_plugin("check-refused", "", "local ok = pcall(cursio.place, { place = \"pane.chip\", data = { text = \"x\" } })\nprint(ok)\n");
    let report = check_folder(plugin.path(), None);
    assert!(!report.ok && report.places.is_empty(), "{}", report.words());
    assert_eq!(report.printed, ["false"], "the code saw the refusal and went on");
    let [problem] = report.problems.as_slice() else { panic!("one problem: {:?}", report.problems) };
    assert!(problem.starts_with("cursio.place `pane.chip` was refused: permission_denied") && problem.contains("places"), "{problem}");
}

#[test]
fn a_panel_that_the_manifest_did_not_name_is_refused_in_the_words_a_program_is_told() {
    let plugin = luau_plugin("check-no-panel", "capabilities = [\"places\"]\n", "cursio.panel{ panel = \"board\", doc = ui.text(\"x\") }\n");
    let report = check_folder(plugin.path(), None);
    assert!(!report.ok && report.panels.is_empty(), "{}", report.words());
    assert!(report.problems.iter().any(|problem| problem.contains("board") && problem.contains("[[panels]]")), "{:?}", report.problems);
}

#[test]
fn chips_set_one_after_another_leave_the_newest_and_a_chip_taken_away_leaves_none() {
    let set = |text: &str| format!("cursio.place{{ place = \"pane.chip\", data = {{ text = \"{text}\" }} }}\n");
    let plugin = luau_plugin("check-newest", "capabilities = [\"places\"]\n", &format!("{}{}{}", set("first"), set("second"), set("third")));
    let report = check_folder(plugin.path(), None);
    assert!(report.ok, "calls that come too soon are held, not refused: {}", report.words());
    let [chip] = report.places.as_slice() else { panic!("one chip stands: {:?}", report.places) };
    assert_eq!(chip.text, "third");

    let gone = luau_plugin("check-taken-away", "capabilities = [\"places\"]\n", &format!("{}cursio.place{{ place = \"pane.chip\" }}\n", set("first")));
    let report = check_folder(gone.path(), None);
    assert!(report.ok && report.places.is_empty(), "{}", report.words());
}

#[test]
fn a_function_of_the_code_is_called_once_with_the_data_made_up_for_it_and_what_it_gave_is_told() {
    let plugin = luau_plugin(
        "check-call",
        "",
        "function double(n)\n    return n * 2\nend\n\
         function ground_for(project)\n    return { scene = project.name == \"api\" and \"night\" or \"day\", path = project.path }\nend\n",
    );
    let number = Ask { function: "double".to_string(), with: json!(21) };
    let report = check_folder(plugin.path(), Some(&number));
    assert!(report.ok, "{}", report.words());
    assert_eq!(report.answer.as_ref().map(|answer| answer.gave.clone()), Some(json!(42)));
    assert!(report.words().contains("called   double(21) gave 42"), "{}", report.words());

    let project = Ask { function: "ground_for".to_string(), with: json!({ "name": "api", "path": "/work/api" }) };
    let report = check_folder(plugin.path(), Some(&project));
    assert_eq!(report.answer.as_ref().map(|answer| answer.gave.clone()), Some(json!({ "scene": "night", "path": "/work/api" })), "{}", report.words());
    let told = report.json();
    assert_eq!((&told["asked"]["function"], &told["asked"]["with"]["name"], &told["answer"]["gave"]["scene"]), (&json!("ground_for"), &json!("api"), &json!("night")), "the request and the answer are both in the JSON: {told}");
    let other = Ask { with: json!({ "name": "web", "path": "/work/web" }), ..project };
    let report = check_folder(plugin.path(), Some(&other));
    assert_eq!(report.answer.as_ref().map(|answer| answer.gave["scene"].clone()), Some(json!("day")), "the answer follows the data it is given");
}

#[test]
fn a_function_that_is_not_there_or_that_fails_is_a_problem_that_names_it() {
    let plugin = luau_plugin("check-call-fails", "", "function breaks()\n    error(\"no luck\")\nend\n");
    let missing = Ask { function: "nothing_here".to_string(), with: Value::Null };
    let report = check_folder(plugin.path(), Some(&missing));
    assert!(!report.ok && report.answer.is_none(), "{}", report.words());
    assert_eq!(report.json()["asked"]["function"], json!("nothing_here"), "a call that failed is still told as asked");
    assert!(report.problems.iter().any(|problem| problem.starts_with("calling `nothing_here` failed")), "{:?}", report.problems);

    let fails = Ask { function: "breaks".to_string(), with: Value::Null };
    let report = check_folder(plugin.path(), Some(&fails));
    assert!(report.problems.iter().any(|problem| problem.starts_with("calling `breaks` failed") && problem.contains("no luck")), "{:?}", report.problems);
}

#[test]
fn a_function_that_never_ends_is_stopped_at_the_deadline_that_the_window_holds_it_to_and_the_check_comes_back() {
    let plugin = luau_plugin("check-call-spins", "", "function spin()\n    while true do end\nend\nprint(\"loaded\")\n");
    let began = std::time::Instant::now();
    let report = check_folder(plugin.path(), Some(&Ask { function: "spin".to_string(), with: Value::Null }));
    assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(30)), "the check did not come back in time");
    assert!(!report.ok && report.answer.is_none(), "{}", report.words());
    assert!(report.problems.iter().any(|problem| problem.starts_with("calling `spin` failed") && problem.contains("ran out of time")), "{:?}", report.problems);
    assert_eq!(report.printed, ["loaded"], "what the load did is told all the same");
}

#[test]
fn a_module_of_the_folder_is_loaded_by_require_and_listed_and_one_that_is_not_there_is_a_problem() {
    let plugin = luau_plugin(
        "check-require",
        "capabilities = [\"places\"]\n",
        "local words = require(\"lib/words\")\ncursio.place{ place = \"pane.chip\", data = { text = words.say(\"hi\") } }\n",
    );
    std::fs::create_dir_all(plugin.path().join("lib")).expect("a folder");
    std::fs::write(plugin.path().join("lib/words.luau"), "return { say = function(text) return text .. \"!\" end }\n").expect("a module");
    let report = check_folder(plugin.path(), None);
    assert!(report.ok, "{}", report.words());
    assert_eq!(report.files.len(), 2, "the entry and its module: {:?}", report.files);
    assert_eq!(report.places[0].text, "hi!");

    let lost = luau_plugin("check-require-lost", "", "require(\"lib/gone\")\n");
    let report = check_folder(lost.path(), None);
    assert!(!report.ok && report.problems.iter().any(|problem| problem.contains("lib/gone")), "{:?}", report.problems);
}

#[test]
fn the_picture_of_a_chip_is_kept_in_a_folder_of_the_check_and_none_is_left_in_the_persons_own() {
    // A picture of a colour of its own, so that no file of another test is taken for the check's.
    let shade = 20 + u8::try_from(std::process::id() % 200).expect("under 200");
    let bytes = crate::term_images::encode_uncompressed_png(3, 2, 6, &[shade; 24]).expect("a PNG");
    let plugin = luau_plugin(
        "check-picture",
        "capabilities = [\"places\"]\n",
        "cursio.place{ place = \"pane.chip\", data = { text = \"x\", picture = { src = \"dot.png\" } } }\n",
    );
    std::fs::write(plugin.path().join("dot.png"), &bytes).expect("a picture");
    let report = check_folder(plugin.path(), None);
    assert!(report.ok, "{}", report.words());
    assert_eq!(report.places[0].picture.as_deref(), Some("3x2"), "the host read the picture");

    let own = crate::plugin_proto::picture::kept_dir();
    let left = std::fs::read_dir(&own).into_iter().flatten().flatten().any(|entry| std::fs::read(entry.path()).is_ok_and(|kept| kept == bytes));
    assert!(!left, "a check leaves no picture in {}", own.display());
}

#[test]
fn the_folder_of_a_check_is_made_new_for_the_person_alone_and_goes_with_the_check() {
    let path = {
        let held = luau::Scratch::new().expect("a folder");
        assert!(held.0.is_dir(), "{}", held.0.display());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::symlink_metadata(&held.0).expect("its mode").permissions().mode() & 0o777;
            assert_eq!(mode, 0o700, "no other account can put a file in it or read one out of it");
        }
        let other = luau::Scratch::new().expect("a second folder");
        assert_ne!(held.0, other.0, "each check has a folder of its own, and one that was there before is never taken");
        held.0.clone()
    };
    assert!(!path.exists(), "the folder is taken away when the check ends: {}", path.display());
}
