//! A plugin that has nothing to build: a Python or a Node script is run as it stands, so it has no `build` line and no `Cargo.toml`. `cursio plugin build` says so in a word and writes nothing
//! (a `cargo build` there would only fail, and leave a log and a status that say a build failed that no one asked for), and `cursio plugin dev` only reloads it when a file changes.

use super::*;
use crate::testkit::scratch::Scratch;

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_plugin_with_no_build_line_and_no_cargo_toml_has_nothing_to_build_and_nothing_is_written() {
    let scratch = Scratch::new("plugin-build-nothing");
    let plugin_dir = scratch.create().join("plugin");
    fs::create_dir_all(plugin_dir.join("src")).unwrap();
    fs::write(plugin_dir.join("src/main.py"), "print()\n").unwrap();
    let data_dir = scratch.path().join("data");

    let run = argv(&["python3", "-B", "src/main.py"]);
    let outcome = build_plugin_dir("demo", &plugin_dir, &data_dir, None, Some(&run), &Budgets::default()).expect("nothing to build is an outcome, not a failure");
    assert_eq!(outcome.exit_code, 0);
    assert!(!outcome.timed_out);
    assert!(outcome.status.ok, "{:?}", outcome.status);
    assert_eq!(outcome.status.message.as_deref(), Some(NOTHING_TO_BUILD));
    assert_eq!((outcome.status.binary.as_deref(), outcome.status.error.as_deref()), (None, None), "there is no program that a build made, and no error");
    assert!(outcome.stdout_summary.contains("demo: nothing to build"), "{}", outcome.stdout_summary);
    assert!(outcome.stdout_summary.contains("cursio plugin reload demo"), "it says what an edit needs: {}", outcome.stdout_summary);
    assert!(!data_dir.exists(), "no log and no status of a build that did not happen");
    assert!(!plugin_dir.join("target").exists());
}

#[test]
fn a_build_line_or_a_cargo_toml_is_a_build_as_it_was() {
    let scratch = Scratch::new("plugin-build-still");
    let plugin_dir = scratch.create().join("plugin");
    fs::create_dir_all(&plugin_dir).unwrap();

    assert_eq!(build_words(None, &plugin_dir), None, "no line and no manifest of a crate");
    assert_eq!(build_words(Some(&[]), &plugin_dir), None, "an empty line is no line");
    assert_eq!(build_words(Some(&argv(&["make", "all"])), &plugin_dir).as_deref(), Some("make all"), "a build line is the build, with or without a crate");

    fs::write(plugin_dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    assert_eq!(build_words(None, &plugin_dir).as_deref(), Some("cargo build --release"), "a crate is built as it was when it names no build");
    assert_eq!(build_words(Some(&[]), &plugin_dir).as_deref(), Some("cargo build --release"));
}

#[test]
fn a_plugin_that_names_a_build_is_built_and_leaves_its_log() {
    let scratch = Scratch::new("plugin-build-named");
    let plugin_dir = scratch.create().join("plugin");
    fs::create_dir_all(&plugin_dir).unwrap();
    let data_dir = scratch.path().join("data");
    // A build line that says something, in the shell that the system has: `sh -c` on a Unix, `cmd /C` on Windows.
    let words = if cfg!(windows) { argv(&["cmd", "/C", "echo made-it"]) } else { argv(&["sh", "-c", "echo made-it"]) };
    let outcome = build_plugin_dir("demo", &plugin_dir, &data_dir, Some(&words), None, &Budgets::default()).expect("the build runs");
    assert_ne!(outcome.status.message.as_deref(), Some(NOTHING_TO_BUILD), "{:?}", outcome.status);
    assert_eq!(outcome.exit_code, 0);
    assert!(outcome.log_path.is_file(), "a build leaves its log: {}", outcome.log_path.display());
}

#[test]
fn the_watch_of_a_plugin_that_has_nothing_to_build_says_changed() {
    let scratch = Scratch::new("plugin-build-dev-line");
    let plugin_dir = scratch.create().join("plugin");
    fs::create_dir_all(&plugin_dir).unwrap();
    let data_dir = scratch.path().join("data");
    let outcome = build_plugin_dir("demo", &plugin_dir, &data_dir, None, None, &Budgets::default()).expect("nothing to build");
    assert_eq!(format_dev_output(&outcome, true), "changed (reloaded)\n");
    assert_eq!(format_dev_output(&outcome, false), "changed\n");

    let built = BuildOutcome {
        exit_code: 0,
        timed_out: false,
        status: BuildStatus { ok: true, when: Some(1), message: Some("built".into()), binary: None, seconds: Some(4.14), error: None, state: Some("ok".into()) },
        stdout_summary: String::new(),
        log_path: PathBuf::from("build.log"),
    };
    assert_eq!(format_dev_output(&built, true), "built in 4.1s (reloaded)\n", "a build keeps the words that it had");
    assert_eq!(format_dev_output(&built, false), "built in 4.1s\n");
}
