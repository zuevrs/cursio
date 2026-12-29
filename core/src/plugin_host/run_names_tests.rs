//! Which file a word of a manifest's `run` line stands for. The program that is started, the files that an approval pins and the file that a
//! build leaves are one question, and a system where a program has an ending of its own (Windows: `demo.exe`) answers it with the word as it
//! is written and with the ending added: `cursio plugin new` writes the word without it, and one folder runs on both systems.

use super::*;
use crate::testkit::scratch::Scratch;

#[test]
fn the_program_that_plugin_new_names_is_the_file_that_a_build_leaves_with_the_ending_that_a_program_has_on_this_system() {
    let root = Scratch::new("run-names-ending");
    root.create();
    let dir = crate::plugin_scaffold::scaffold_plugin(&root, "demo", None).expect("scaffold");
    let raw = std::fs::read_to_string(dir.join("plugin.toml")).unwrap();
    let manifest = parse_manifest(&raw, "demo").expect("the manifest that `plugin new` writes is valid");
    assert_eq!(manifest.run, ["target/release/demo"]);

    // What `cargo build --release` leaves: `demo` where a program has no ending (a Unix: the word as it is written), `demo.exe` where it has one.
    let file = format!("target/release/demo{}", std::env::consts::EXE_SUFFIX);
    std::fs::create_dir_all(dir.join("target").join("release")).unwrap();
    std::fs::write(dir.join(&file), "x").unwrap();

    let (program, args) = resolve_run_argv(&manifest, &dir).expect("the program that `plugin new` names is found once it is built");
    assert_eq!(program, dir.join(&file), "it is the file that the build left");
    assert!(args.is_empty());

    let named = run_files::named_files(&manifest.run, &dir);
    assert_eq!(named, [("target/release/demo".to_string(), dir.join(&file))], "an approval pins that file, under the word as it is written");
    assert!(run_files::digest(&manifest.run, &dir).is_some());
    assert!(discover_one("demo", &dir).run_sha256.is_some(), "the digest that an approval keeps beside the manifest's");
}
