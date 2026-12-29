//! A VM that is started from a `Bundle` (b2711): `require` serves the bytes that were read once and never looks at the folder again, so that the code that runs is the code that an approval was
//! judged against, whatever is written to the folder after.

use std::fs;
use std::sync::Arc;

use serde_json::{Value as Json, json};

use super::support::plugin;
use super::{Limits, Spec, Vm};
use crate::plugin_host::luau_files::Bundle;

const TRY: &str = "function try(name) local ok, err = pcall(require, name) return { ok = ok, err = tostring(err) } end";

fn start_from(folder: &std::path::Path) -> Vm {
    let bundle = Bundle::read(folder).expect("a folder that is a Luau plugin's");
    let mut spec = Spec::new("bundle", folder);
    spec.bundle = Some(Arc::new(bundle));
    spec.entry = "init".to_string();
    spec.limits = Limits::default();
    Vm::start(spec).expect("starts")
}

fn refused(vm: &Vm, name: &str) -> String {
    let answer = vm.call("try", json!(name)).expect("pcall answers");
    assert_eq!(answer["ok"], json!(false), "{name:?} loaded");
    answer["err"].as_str().expect("text").to_string()
}

#[test]
fn a_module_is_served_from_what_was_read_and_a_file_that_is_written_after_is_not_what_loads() {
    let folder = plugin(
        "bundle-read-once",
        &[("init.luau", "function get() return require('lib/cards') end\nfunction later() return require('lib/later') end"), ("lib/cards.luau", "return { n = 'read' }"), ("lib/later.luau", "return { n = 'also read' }")],
    );
    let vm = start_from(&folder);
    // The folder is written after the read and before the code asks: one file is written again, one is taken away and one is added.
    fs::write(folder.join("lib/cards.luau"), "return { n = 'swapped' }").unwrap();
    fs::remove_file(folder.join("lib/later.luau")).unwrap();
    fs::write(folder.join("lib/added.luau"), "return { n = 'added' }").unwrap();

    assert_eq!(vm.call("get", Json::Null), Ok(json!({ "n": "read" })), "the bytes that were read, not what the folder holds now");
    assert_eq!(vm.call("later", Json::Null), Ok(json!({ "n": "also read" })), "a file that was taken away is still there for the code that was approved with it");
    assert_eq!(vm.modules(), ["init.luau", "lib/cards.luau", "lib/later.luau"], "the names of what was loaded are the same as the folder's loader gives");
}

#[test]
fn a_bundle_refuses_what_the_folder_loader_refuses_in_the_same_words() {
    let folder = plugin("bundle-refused", &[("init.luau", TRY), ("lib/cards.luau", "return 1"), ("notes.txt", "words")]);
    let vm = start_from(&folder);
    for name in ["../outside", "/etc/passwd", "lib/cards.luau", "lib\\cards", ""] {
        let said = refused(&vm, name);
        let folder_said = {
            let mut spec = Spec::new("folder", &folder);
            spec.entry = "init".to_string();
            let loose = Vm::start(spec).expect("starts");
            refused(&loose, name)
        };
        assert_eq!(said, folder_said, "the bundle and the folder word {name:?} alike");
    }
    // A file that the folder does not hold is no module, and one that is no `.luau` file is none either.
    assert!(refused(&vm, "lib/absent").contains("no module lib/absent"), "{}", refused(&vm, "lib/absent"));
    assert!(refused(&vm, "notes").contains("no module notes"), "{}", refused(&vm, "notes"));
}

#[cfg(unix)]
#[test]
fn a_file_that_leads_out_of_the_folder_is_refused_to_the_code_though_it_is_pinned() {
    let folder = plugin("bundle-link-out", &[("init.luau", TRY)]);
    let outside = plugin("bundle-link-out-target", &[("shared.luau", "return 'outside'")]);
    crate::os_fs::symlink(outside.join("shared.luau"), folder.join("shared.luau")).unwrap();
    let vm = start_from(&folder);
    let said = refused(&vm, "shared");
    assert!(said.contains("module shared is outside the plugin's folder"), "{said}");
}
