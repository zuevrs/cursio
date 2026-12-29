//! `cursio plugin check` on the folders that need no engine for Luau (b2709): what it says of a path that is no plugin, a manifest that does not read, a program that is not started, the scenes that are read,
//! and a manifest that names a newer Cursio. The cases that run code are in `luau_tests`.

use super::*;
use crate::plugin_proto::BACKGROUNDS_SINCE;
use crate::testkit::scratch::Scratch;

/// A picture that a scene may have as a layer.
fn png(width: u32, height: u32) -> Vec<u8> {
    crate::term_images::encode_uncompressed_png(width, height, 6, &vec![80u8; (width * height * 4) as usize]).expect("a PNG")
}

/// A plugin's folder with `manifest` as its `plugin.toml`.
fn folder(name: &str, manifest: &str) -> Scratch {
    let scratch = Scratch::new(name);
    std::fs::write(scratch.create().join("plugin.toml"), manifest).expect("a manifest");
    scratch
}

/// The manifest of a plugin that is a program, with the lines `more` after it.
fn program(more: &str) -> String {
    format!("id = \"prog\"\nname = \"Prog\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"target/release/prog\"]\n{more}")
}

#[test]
fn a_path_that_is_no_plugin_is_a_problem_in_plain_words_and_never_a_crash() {
    let scratch = Scratch::new("check-no-plugin");
    scratch.create();
    let gone = check_folder(&scratch.path().join("nowhere"), None);
    assert!(!gone.ok && gone.problems.len() == 1 && gone.problems[0].contains("cannot be opened"), "{:?}", gone.problems);

    let file = scratch.path().join("plugin.toml");
    std::fs::write(&file, "id = \"x\"\n").expect("a file");
    let not_a_folder = check_folder(&file, None);
    assert!(!not_a_folder.ok && not_a_folder.problems[0].contains("not a folder"), "{:?}", not_a_folder.problems);

    let empty = Scratch::new("check-empty-folder");
    let nothing = check_folder(empty.create(), None);
    assert!(!nothing.ok && nothing.problems[0].contains("cannot read plugin.toml") && !nothing.problems[0].contains("plugin.toml, "), "the manifest is missing and the line says so once: {:?}", nothing.problems);
    assert!(nothing.words().ends_with("not ok: 1 problem\n"), "{}", nothing.words());
}

#[test]
fn a_manifest_that_does_not_read_is_a_problem_that_says_its_line() {
    let plugin = folder("check-bad-manifest", "id = \"prog\"\nname = \"Prog\"\nversion = = 1\n");
    let report = check_folder(plugin.path(), None);
    assert!(!report.ok, "{}", report.words());
    assert!(report.problems[0].starts_with("plugin.toml, line 3"), "{:?}", report.problems);
    assert_eq!((report.kind, report.id.as_str()), ("", ""), "nothing is claimed of a manifest that was not read");
}

#[test]
fn a_program_is_not_started_by_a_check_and_the_report_says_so() {
    let plugin = folder("check-program", &program(""));
    let report = check_folder(plugin.path(), None);
    assert!(report.ok, "{}", report.words());
    assert_eq!((report.kind, report.id.as_str()), ("process", "prog"));
    assert!(report.files.is_empty() && report.printed.is_empty(), "no code was run");
    assert!(report.notes.iter().any(|note| note.contains("not started")), "{:?}", report.notes);
    let words = report.words();
    assert!(words.starts_with("Prog 0.1.0 (prog): a program\n") && words.ends_with("ok\n"), "{words}");
    let json = report.json();
    assert_eq!((json["ok"].as_bool(), json["kind"].as_str(), json["problems"].as_array().map(Vec::len)), (Some(true), Some("process"), Some(0)), "{json}");
}

#[test]
fn a_function_cannot_be_called_in_a_plugin_that_has_no_code_of_its_own() {
    let plugin = folder("check-program-call", &program(""));
    let ask = Ask { function: "ground_for".to_string(), with: Value::Null };
    let report = check_folder(plugin.path(), Some(&ask));
    assert!(!report.ok, "{}", report.words());
    assert!(report.problems.iter().any(|problem| problem.contains("`ground_for` cannot be called") && problem.contains("kind `luau`")), "{:?}", report.problems);
}

/// The manifest of a plugin that gives scenes, with the text of its `[[backgrounds]]` after it.
fn scenes_manifest(scenes: &str) -> String {
    format!(
        "id = \"sky\"\nname = \"Sky\"\nversion = \"0.1.0\"\nprotocol = 1\ncapabilities = [\"places\"]\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n{scenes}"
    )
}

/// One scene whose only layer is the picture `picture`.
fn scene(id: &str, picture: &str) -> String {
    format!("[[backgrounds]]\nid = \"{id}\"\nname = \"{id}\"\nparallax = {{ x = 12, y = 6 }}\nreduced_motion = \"off\"\n[[backgrounds.layers]]\npicture = '{picture}'\ndepth = 0.2\n")
}

#[test]
fn the_scenes_of_a_manifest_are_read_as_the_window_reads_them_and_one_that_is_left_out_is_a_problem() {
    let bytes = png(4, 2);
    let plugin = folder("check-scenes", &scenes_manifest(&format!("{}{}", scene("day", "day.png"), scene("night", "gone.png"))));
    std::fs::write(plugin.path().join("day.png"), &bytes).expect("a layer");
    let report = check_folder(plugin.path(), None);
    assert_eq!(report.kind, "scenes");
    let [day] = report.scenes.as_slice() else { panic!("one scene was read: {:?}", report.scenes) };
    assert_eq!((day.id.as_str(), day.layers, day.bytes), ("day", 1, bytes.len() as u64));
    let [problem] = report.problems.as_slice() else { panic!("one scene is left out: {:?}", report.problems) };
    assert!(problem.starts_with("scene `night` is left out: ") && problem.contains("gone.png"), "{problem}");
    assert!(!report.ok);
    assert!(report.words().contains("scene    day (day): 1 layers"), "{}", report.words());
}

#[test]
fn a_manifest_written_for_a_newer_cursio_is_a_note_and_the_check_goes_on() {
    let plugin = folder("check-newer", &program("[engines]\ncursio = \"99.0.0\"\n"));
    let report = check_folder(plugin.path(), None);
    assert!(report.ok, "a plugin written for the next build is no faulty plugin: {}", report.words());
    assert!(report.notes.iter().any(|note| note.contains("needs Cursio 99.0.0 or newer") && note.contains("the rest of this check goes on")), "{:?}", report.notes);
    assert!(report.words().contains("note     plugin `prog` needs Cursio 99.0.0"), "{}", report.words());
}

#[cfg(not(feature = "luau"))]
#[test]
fn a_luau_plugin_is_read_and_not_run_by_a_build_that_has_no_engine_and_the_report_says_why() {
    let plugin = folder(
        "check-no-engine",
        &format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{}\" }}\n", crate::plugin_proto::LUAU_SINCE),
    );
    std::fs::write(plugin.path().join("init.luau"), "return 1").expect("the entry");
    let report = check_folder(plugin.path(), None);
    assert_eq!(report.kind, "luau");
    assert!(!report.ok && report.problems.iter().any(|problem| problem.contains("no engine for Luau")), "{:?}", report.problems);
}
