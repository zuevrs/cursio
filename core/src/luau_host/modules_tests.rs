//! `require`: the files of the plugin's folder load and run once, and nothing outside the folder, nothing that is not a `.luau` file and nothing that is not a plain
//! file is ever read.

use std::fs;

use serde_json::{Value as Json, json};

use super::support::{plugin, scratch};
use super::{Failure, Limits, Spec, Vm};
use crate::testkit::hostile;

const TRY: &str = "function try(name) local ok, err = pcall(require, name) return { ok = ok, err = tostring(err) } end";

fn start_in(folder: std::path::PathBuf, limits: Limits) -> Result<Vm, Failure> {
    let mut spec = Spec::new("modules", folder);
    spec.limits = limits;
    Vm::start(spec)
}

/// The text of the error that `require(name)` gave, from inside the plugin.
fn refused(vm: &Vm, name: &str) -> String {
    let answer = vm.call("try", json!(name)).expect("pcall answers");
    assert_eq!(answer["ok"], json!(false), "{name:?} loaded");
    answer["err"].as_str().expect("text").to_string()
}

#[test]
fn a_module_of_the_folder_loads_runs_once_and_is_kept() {
    let folder = plugin(
        "kept",
        &[
            ("main.luau", "local cards = require('lib/cards') require('lib/cards') require('lib/other')\nfunction render(n) return cards.make(n) end\nfunction loads() return { cards = cards_loads, other = other_loads } end"),
            ("lib/cards.luau", "cards_loads = (cards_loads or 0) + 1\nlocal M = {}\nfunction M.make(n) return { count = n, label = 'card ' .. n } end\nreturn M"),
            ("lib/other.luau", "other_loads = (other_loads or 0) + 1\nrequire('lib/cards')"),
        ],
    );
    let vm = start_in(folder, Limits::default()).expect("starts");
    assert_eq!(vm.call("render", json!(3)), Ok(json!({ "count": 3, "label": "card 3" })));
    assert_eq!(vm.call("loads", Json::Null), Ok(json!({ "cards": 1, "other": 1 })));
    assert_eq!(vm.modules(), ["main.luau", "lib/cards.luau", "lib/other.luau"]);
}

#[test]
fn a_module_that_is_asked_for_again_is_answered_from_what_is_kept() {
    let folder = plugin("again", &[("main.luau", "function get() return require('lib/cards') end"), ("lib/cards.luau", "return { n = 1 }")]);
    let vm = start_in(folder.clone(), Limits::default()).expect("starts");
    assert_eq!(vm.call("get", Json::Null), Ok(json!({ "n": 1 })));
    fs::remove_file(folder.join("lib/cards.luau")).expect("the file goes");
    assert_eq!(vm.call("get", Json::Null), Ok(json!({ "n": 1 })), "kept: the disk is not looked at a second time");
    assert_eq!(vm.modules(), ["main.luau", "lib/cards.luau"]);
}

#[test]
fn a_module_that_returns_nothing_is_true_and_one_that_returns_a_value_is_that_value() {
    let folder = plugin(
        "values",
        &[
            ("main.luau", "function kinds() return { nothing = require('nothing'), number = require('number'), text = require('text') } end"),
            ("nothing.luau", "x = 1"),
            ("number.luau", "return 42"),
            ("text.luau", "return 'hello'"),
        ],
    );
    let vm = start_in(folder, Limits::default()).expect("starts");
    assert_eq!(vm.call("kinds", Json::Null), Ok(json!({ "nothing": true, "number": 42, "text": "hello" })));
}

#[test]
fn a_name_that_says_a_place_outside_the_folder_is_not_a_module_name() {
    let parent = scratch("outside");
    fs::write(parent.join("secret.luau"), "return 'leaked'").expect("a file");
    let folder = parent.join("plugin");
    fs::create_dir_all(folder.join("lib")).expect("a folder");
    fs::write(folder.join("main.luau"), TRY).expect("a file");
    fs::write(folder.join("lib/cards.luau"), "return 1").expect("a file");
    let vm = start_in(folder, Limits::default()).expect("starts");
    for name in [
        "../secret",
        "lib/../../secret",
        "/etc/passwd",
        "/secret",
        "lib//cards",
        "lib/",
        "/lib/cards",
        "",
        "lib\\cards",
        "C:/secret",
        "C:\\secret",
        "lib/cards.luau",
        "lib/car ds",
        "lib/cards\u{0}",
        "lib/./cards",
        "~/secret",
        "%2e%2e/secret",
        "\u{202e}secret",
    ] {
        let why = refused(&vm, name);
        assert!(why.contains("is not a module name") || why.contains("a module name has"), "{name:?}: {why}");
    }
    let very_long = format!("lib/{}", "a".repeat(300));
    assert!(refused(&vm, &very_long).contains("a module name has 1 to 200"));
    assert!(refused(&vm, "lib/nothing_here").contains("no module lib/nothing_here"));
}

#[test]
fn a_name_that_is_refused_is_shown_cut_between_whole_clusters() {
    let vm = start_in(plugin("namecut", &[("main.luau", TRY)]), Limits::default()).expect("starts");
    hostile::each_cluster_at_the_cut(60, "tail", |what, line, kept| {
        let why = refused(&vm, line);
        assert!(why.contains(&format!("{kept} is not a module name")), "{what}: {why}");
    });
}

#[cfg(unix)]
#[test]
fn a_link_that_leaves_the_folder_or_points_at_another_kind_of_file_is_refused() {
    use std::os::unix::fs::symlink;
    let parent = scratch("links");
    fs::write(parent.join("secret.luau"), "return 'leaked'").expect("a file");
    fs::write(parent.join("secret.txt"), "not code").expect("a file");
    let folder = parent.join("plugin");
    fs::create_dir_all(folder.join("lib")).expect("a folder");
    fs::write(folder.join("main.luau"), TRY).expect("a file");
    fs::write(folder.join("lib/real.luau"), "return 'real'").expect("a file");
    fs::write(folder.join("lib/data.txt"), "not code").expect("a file");
    symlink(parent.join("secret.luau"), folder.join("lib/out.luau")).expect("a link");
    symlink("../../secret.luau", folder.join("lib/relative_out.luau")).expect("a link");
    symlink(parent.join("secret.txt"), folder.join("lib/to_text.luau")).expect("a link");
    symlink("data.txt", folder.join("lib/inside_text.luau")).expect("a link");
    symlink("real.luau", folder.join("lib/alias.luau")).expect("a link");
    symlink(parent.clone(), folder.join("lib/up")).expect("a link");
    let vm = start_in(folder, Limits::default()).expect("starts");
    assert!(refused(&vm, "lib/out").contains("outside the plugin's folder"));
    assert!(refused(&vm, "lib/relative_out").contains("outside the plugin's folder"));
    assert!(refused(&vm, "lib/to_text").contains("outside the plugin's folder"));
    assert!(refused(&vm, "lib/inside_text").contains("not a .luau file"));
    assert!(refused(&vm, "lib/up/secret").contains("outside the plugin's folder"));
    // A link that stays inside the folder and ends at a .luau file is that file.
    let alias = vm.call("try", json!("lib/alias")).expect("pcall answers");
    assert_eq!(alias["ok"], json!(true));
    assert_eq!(vm.modules(), ["main.luau", "lib/real.luau"], "the file is named by where it is, not by the link");
}

#[cfg(unix)]
#[test]
fn a_pipe_is_not_read_and_does_not_hold_the_load() {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let folder = plugin("pipe", &[("main.luau", TRY)]);
    let path = CString::new(folder.join("pipe.luau").as_os_str().as_bytes()).expect("a path");
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0, "a pipe was made");
    let vm = start_in(folder, Limits::default()).expect("starts");
    assert!(refused(&vm, "pipe").contains("is not a file"));
}

#[test]
fn a_folder_is_not_a_module_and_a_file_that_is_too_large_is_not_read() {
    let big = format!("return '{}'", "x".repeat(150));
    let folder = plugin("kinds", &[("main.luau", TRY), ("big.luau", &big), ("small.luau", "return 1")]);
    fs::create_dir_all(folder.join("dir.luau")).expect("a folder");
    let vm = start_in(folder, Limits { source_bytes: 120, ..Limits::default() }).expect("starts");
    assert!(refused(&vm, "dir").contains("is not a file"));
    let why = refused(&vm, "big");
    assert!(why.contains("big.luau is larger than 120 bytes"), "{why}");
    assert_eq!(vm.call("try", json!("small")).expect("pcall answers")["ok"], json!(true));
}

#[test]
fn a_file_of_compiled_bytecode_is_not_loaded() {
    let folder = plugin("compiled", &[("main.luau", TRY)]);
    fs::write(folder.join("blob.luau"), b"\x05\x00\x01compiled, as far as anyone can tell").expect("a file");
    let vm = start_in(folder, Limits::default()).expect("starts");
    let why = refused(&vm, "blob");
    assert!(why.to_lowercase().contains("binary") || why.contains("blob.luau"), "{why}");
}

#[test]
fn modules_that_ask_for_each_other_are_an_error_that_names_the_way_round() {
    let folder = plugin(
        "cycle",
        &[("main.luau", TRY), ("a.luau", "require('b')"), ("b.luau", "require('c')"), ("c.luau", "require('a')"), ("fine.luau", "return 7")],
    );
    let vm = start_in(folder, Limits::default()).expect("starts");
    let why = refused(&vm, "a");
    assert!(why.contains("requires itself") && why.contains("a.luau -> b.luau -> c.luau -> a.luau"), "{why}");
    let again = refused(&vm, "b");
    assert!(again.contains("b.luau -> c.luau -> a.luau -> b.luau"), "a failed load leaves nothing half-run: {again}");
    assert_eq!(vm.call("try", json!("fine")).expect("pcall answers")["ok"], json!(true));
}

#[test]
fn an_error_in_a_module_names_its_file_and_line() {
    let folder = plugin("badmodule", &[("main.luau", TRY), ("lib/bad.luau", "local x = nil\nreturn x.y")]);
    let vm = start_in(folder, Limits::default()).expect("starts");
    let why = refused(&vm, "lib/bad");
    assert!(why.contains("lib/bad.luau:2:"), "{why}");
    assert!(!why.contains(&std::env::temp_dir().display().to_string()), "an error does not tell where the folder is: {why}");
}

#[test]
fn a_plugin_with_no_entry_file_does_not_start() {
    let folder = scratch("noentry");
    match start_in(folder.clone(), Limits::default()) {
        Err(Failure::Files(why)) => assert!(why.contains("no module main"), "{why}"),
        other => panic!("{:?}", other.map(|_| ())),
    }
    match start_in(folder.join("not-there"), Limits::default()) {
        Err(Failure::Files(why)) => assert!(why.contains("folder") && !why.contains("os error"), "{why}"),
        other => panic!("{:?}", other.map(|_| ())),
    }
    let mut spec = Spec::new("odd", plugin("oddentry", &[("main.luau", "x = 1")]));
    spec.entry = "../main".to_string();
    assert!(matches!(Vm::start(spec), Err(Failure::Files(_))));
}

#[test]
fn another_entry_file_can_be_named() {
    let mut spec = Spec::new("entry", plugin("otherentry", &[("start.luau", "function ok() return 'started' end")]));
    spec.entry = "start".to_string();
    let vm = Vm::start(spec).expect("starts");
    assert_eq!(vm.call("ok", Json::Null), Ok(json!("started")));
}
