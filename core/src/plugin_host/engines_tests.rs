//! What a plugin asks of the Cursio that runs it (`engines.cursio`, the stamp of the SDK it was made with; `needs.rs`): the lowest build is read
//! and refused where it is not a version, the turn-on refuses a plugin that needs a newer Cursio in words that say which, a bad stamp is refused in
//! words, and a manifest with none of it, or a plugin with no copy of the SDK, behaves as it did. Nothing here starts a program: manifests are
//! read, files are looked at, and the one supervisor that runs is in safe mode.

use super::approval_files_tests::Quiet;
use super::needs::{self, SdkStamp, read_sdk_stamp, turn_on_refusal};
use super::*;
use crate::testkit::scratch::Scratch;

fn manifest(extra: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n{extra}")
}

fn parsed(extra: &str) -> PluginManifest {
    parse_manifest(&manifest(extra), "demo").unwrap_or_else(|why| panic!("{extra:?}: {why}"))
}

fn refused(extra: &str) -> String {
    parse_manifest(&manifest(extra), "demo").expect_err(extra)
}

// ---- engines.cursio ---------------------------------------------------------------------------------------

#[test]
fn the_lowest_cursio_a_plugin_runs_on_is_read_from_a_table_or_an_inline_table() {
    assert_eq!(parsed("engines = { cursio = \"0.2.0\" }\n").engines.cursio.as_deref(), Some("0.2.0"));
    assert_eq!(parsed("\n[engines]\ncursio = \"0.2.0-alpha.1\"\n").engines.cursio.as_deref(), Some("0.2.0-alpha.1"));
    let none = parsed("");
    assert_eq!(none.engines.cursio, None);
    assert!(none.unknown.is_empty(), "{:?}", none.unknown);
    let other = parsed("engines = { node = \"20\" }\n");
    assert_eq!(other.engines.cursio, None, "a table that does not name Cursio asks nothing of it");
}

#[test]
fn a_lowest_cursio_that_is_not_a_version_refuses_the_manifest_in_words() {
    for bad in ["", "soon", "latest", "1..2", "0.2.x", ">=0.2", "0.2.0 beta"] {
        let said = refused(&format!("engines = {{ cursio = \"{bad}\" }}\n"));
        assert!(said.starts_with("line 6:") && said.contains("engines.cursio") && said.contains("is not a version"), "{bad:?}: {said}");
    }
    assert!(parse_manifest(&manifest("engines = { cursio = 2 }\n"), "demo").is_err(), "a number is not a version either");
}

#[test]
fn a_plugin_that_needs_a_newer_cursio_is_refused_in_words_that_say_which_and_one_that_does_not_is_not() {
    let dir = Scratch::new("engines-newer");
    dir.create();
    let said = |needs: &str, running: &str| turn_on_refusal(&parsed(&format!("engines = {{ cursio = \"{needs}\" }}\n")), &dir, running);

    let words = said("0.2.0", "0.1.0-alpha.4").expect("a newer Cursio is needed");
    assert_eq!(words, "plugin `demo` needs Cursio 0.2.0 or newer, and this is Cursio 0.1.0-alpha.4: update Cursio, then turn it on");
    assert!(said("0.1.0", "0.1.0-alpha.4").is_some(), "a release is newer than its own alphas");
    assert!(said("0.1.0-alpha.5", "0.1.0-alpha.4").is_some(), "and the next alpha is newer than this one");
    assert!(said("0.10.0", "0.9.0").is_some(), "numbers are numbers");

    assert_eq!(said("0.1.0-alpha.4", "0.1.0-alpha.4"), None, "this very Cursio is enough");
    assert_eq!(said("0.1.0-alpha.3", "0.1.0-alpha.4"), None, "an older one is");
    assert_eq!(said("0.1", "0.1.0"), None);
    assert_eq!(turn_on_refusal(&parsed(""), &dir, "0.0.1"), None, "a manifest that names none behaves as it always did");
}

// ---- the stamp of the SDK ---------------------------------------------------------------------------------

#[test]
fn the_sdk_stamp_takes_a_number_or_a_number_with_a_minor_and_the_note_that_cursio_adds() {
    let stamp = |line: &str| read_sdk_stamp(line).expect("a stamp").expect("a good one");
    assert_eq!(stamp("// cursio-plugin-sdk: 1"), SdkStamp { major: 1, minor: 0, cursio: None }, "the stamp that the SDK had is `1.0`");
    assert_eq!(stamp("// cursio-plugin-sdk: 1.2"), SdkStamp { major: 1, minor: 2, cursio: None });
    assert_eq!(stamp("// cursio-plugin-sdk: 1 (cursio 0.1.0)"), SdkStamp { major: 1, minor: 0, cursio: Some("0.1.0".into()) }, "what the first-party plugins carry");
    assert_eq!(
        stamp("// cursio-plugin-sdk: 1.2 (cursio 0.2.0-alpha.1, build 1a2b3c4d)"),
        SdkStamp { major: 1, minor: 2, cursio: Some("0.2.0-alpha.1".into()) },
        "what the scaffold writes"
    );
    assert_eq!(stamp("//cursio-plugin-sdk:1").major, 1, "no space is needed");
    assert_eq!(stamp("  // cursio-plugin-sdk:   3.14  ").minor, 14);
    assert_eq!(stamp("// cursio-plugin-sdk: 1 (made by hand)").cursio, None, "a note that says no Cursio names none");

    assert_eq!(read_sdk_stamp("use serde_json::json;"), None, "a first line that is no stamp is none");
    assert_eq!(read_sdk_stamp(""), None);
    assert_eq!(read_sdk_stamp("// a copy of the SDK"), None);
}

#[test]
fn a_stamp_that_is_not_a_number_is_read_as_bad_and_says_what_it_said() {
    for (line, said) in [
        ("// cursio-plugin-sdk:", ""),
        ("// cursio-plugin-sdk: banana", "banana"),
        ("// cursio-plugin-sdk: 1.2.3", "1.2.3"),
        ("// cursio-plugin-sdk: 1.", "1."),
        ("// cursio-plugin-sdk: .2", ".2"),
        ("// cursio-plugin-sdk: -1", "-1"),
        ("// cursio-plugin-sdk: 1.x", "1.x"),
        ("// cursio-plugin-sdk: 99999", "99999"),
        ("// cursio-plugin-sdk: v1", "v1"),
    ] {
        assert_eq!(read_sdk_stamp(line), Some(Err(said.to_string())), "{line}");
    }
    let hostile = read_sdk_stamp(&format!("// cursio-plugin-sdk: \u{1b}[2J{}", "x".repeat(500))).unwrap().unwrap_err();
    assert!(!hostile.chars().any(char::is_control) && hostile.chars().count() <= 41, "{hostile:?}");
}

/// A plugin folder whose copy of the SDK starts with `first`.
fn with_sdk(name: &str, first: &str) -> Scratch {
    let dir = Scratch::new(name);
    dir.create();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src").join("cursio_plugin.rs"), format!("{first}\nuse std::io;\n")).unwrap();
    dir
}

#[test]
fn the_turn_on_reads_the_stamp_of_the_sdk_a_plugin_carries_and_refuses_a_bad_one_or_one_this_cursio_is_too_old_for() {
    let plain = parsed("");
    // This Cursio's own SDK is the newest a plugin may have been made with.
    // Mended to the new fact: the copy of the SDK that Cursio ships is `1.1` since its method `agents_deny` (it was `1.0`), here and in the two messages below.
    assert_eq!(needs::host_sdk(), (1, 1), "the stamp on the copy of the SDK that Cursio ships");
    for ok in ["// cursio-plugin-sdk: 1", "// cursio-plugin-sdk: 1.0", "// cursio-plugin-sdk: 1.1", "// cursio-plugin-sdk: 1 (cursio 0.1.0)", "// cursio-plugin-sdk: 1 (cursio 0.1.0-alpha.4, build abc)"] {
        assert_eq!(turn_on_refusal(&plain, &with_sdk("engines-sdk-ok", ok), "0.1.0-alpha.4"), None, "{ok}");
    }
    let newer = turn_on_refusal(&plain, &with_sdk("engines-sdk-minor", "// cursio-plugin-sdk: 1.2 (cursio 0.2.0, build abc)"), "0.1.0-alpha.4").expect("a newer SDK");
    assert_eq!(newer, "plugin `demo` was made with SDK 1.2 (from Cursio 0.2.0), and this Cursio has SDK 1.1: update Cursio, then turn it on");
    let bare = turn_on_refusal(&plain, &with_sdk("engines-sdk-major", "// cursio-plugin-sdk: 2"), "0.1.0-alpha.4").expect("a newer SDK");
    assert_eq!(bare, "plugin `demo` was made with SDK 2.0, and this Cursio has SDK 1.1: update Cursio, then turn it on", "no note, no `from`");

    let bad = turn_on_refusal(&plain, &with_sdk("engines-sdk-bad", "// cursio-plugin-sdk: banana"), "0.1.0-alpha.4").expect("a bad stamp");
    assert_eq!(bad, "plugin `demo` has a bad SDK stamp on the first line of src/cursio_plugin.rs (it says `banana`): it should be a number like `1` or `1.2`");
    let empty = turn_on_refusal(&plain, &with_sdk("engines-sdk-empty", "// cursio-plugin-sdk:"), "0.1.0-alpha.4").expect("a bad stamp");
    assert!(empty.contains("(it says nothing)"), "{empty}");

    // A plugin with no copy of the SDK, or whose first line is no stamp, is as it always was.
    let none = Scratch::new("engines-sdk-none");
    none.create();
    assert_eq!(turn_on_refusal(&plain, &none, "0.1.0-alpha.4"), None);
    assert_eq!(turn_on_refusal(&plain, &with_sdk("engines-sdk-other", "// my own copy"), "0.1.0-alpha.4"), None);
    // The engines come first: a plugin that needs a newer Cursio is told that, whatever its stamp.
    let both = parsed("engines = { cursio = \"9.0.0\" }\n");
    assert!(turn_on_refusal(&both, &with_sdk("engines-sdk-both", "// cursio-plugin-sdk: banana"), "0.1.0-alpha.4").unwrap().contains("needs Cursio 9.0.0"));
}

// ---- the host ---------------------------------------------------------------------------------------------

#[test]
fn the_host_refuses_to_turn_on_a_plugin_that_needs_a_newer_cursio_and_writes_no_approval() {
    let base = Scratch::new("engines-host");
    base.create();
    let (plugins, data) = (base.join("plugins"), base.join("data"));
    for (id, extra) in [("future", "engines = { cursio = \"999.0.0\" }\n"), ("now", "engines = { cursio = \"0.0.1\" }\n"), ("none", "")] {
        let dir = plugins.join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plugin.toml"), manifest(extra).replace("id = \"demo\"", &format!("id = \"{id}\""))).unwrap();
        std::fs::write(dir.join("run.sh"), "echo one\n").unwrap();
    }
    std::fs::create_dir_all(&data).unwrap();
    let quiet = Arc::new(Quiet::default());
    let setup = Setup {
        plugins_dir: plugins,
        data_dir: data.clone(),
        sock_path: base.join("cursio.sock"),
        machine: None,
        safe_mode: true,
        budgets: Budgets::default(),
        backend: Box::new(Arc::clone(&quiet)),
    };
    let (tx, rx) = mpsc::channel();
    let tx_loop = tx.clone();
    let checkers = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counting = Arc::clone(&checkers);
    let thread = std::thread::spawn(move || run_supervisor(setup, rx, tx_loop, counting));
    let host = Handle { tx, checkers };
    let asked = Instant::now();
    while host.list().is_empty() && asked.elapsed() < crate::testkit::slack_for(Duration::from_secs(60)) {}

    let list = host.list();
    let future = list.iter().find(|plugin| plugin.id == "future").unwrap();
    assert_eq!(
        future.cannot_turn_on.as_deref(),
        Some(format!("plugin `future` needs Cursio 999.0.0 or newer, and this is Cursio {}: update Cursio, then turn it on", needs::RUNNING).as_str()),
        "the list says it, so that the card can say it before it is pressed"
    );
    assert!(list.iter().filter(|plugin| plugin.id != "future").all(|plugin| plugin.cannot_turn_on.is_none()), "and says nothing of the others");

    let refused = host.set_enabled("future", true, false, "cli").unwrap_err();
    assert!(refused.contains("needs Cursio 999.0.0 or newer"), "{refused}");
    assert!(!ApprovalStore::load(&data).plugins.contains_key("future"), "no approval was written");
    assert!(!quiet.enabled.lock().unwrap().contains("future"), "and nothing was turned on in the config");

    host.set_enabled("now", true, false, "cli").expect("a plugin that needs an older Cursio is turned on");
    host.set_enabled("none", true, false, "cli").expect("so is one that names none");
    host.shutdown();
    let _ = thread.join();
}
