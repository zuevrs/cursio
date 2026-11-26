//! What the host reads of a plugin that is a script: the stamp of the SDK on the first line of its copy (`//` in a Rust or a Node copy, `#` in a Python one), the refusal of a copy that is newer than this
//! Cursio's or has no number, which copy is judged when a folder has more than one, and what a person is told when the interpreter of a plugin is not there.

use super::*;
use crate::plugin_scaffold::{Language, scaffold_plugin_in};
use crate::testkit::scratch::Scratch;

fn manifest_of(dir: &Path) -> PluginManifest {
    let text = std::fs::read_to_string(dir.join("plugin.toml")).expect("the manifest is there");
    let id = dir.file_name().and_then(|name| name.to_str()).expect("the folder of a plugin is named by its id");
    parse_manifest(&text, id).expect("the manifest of a scaffold is valid")
}

#[test]
fn the_stamp_is_read_from_a_line_comment_of_either_kind() {
    let rust = needs::read_sdk_stamp("// cursio-plugin-sdk: 1.2 (cursio 0.1.0, build abc)");
    let python = needs::read_sdk_stamp("# cursio-plugin-sdk: 1.2 (cursio 0.1.0, build abc)");
    assert_eq!(rust, python, "the comment is the language's and the stamp is the same");
    assert!(matches!(&python, Some(Ok(stamp)) if (stamp.major, stamp.minor) == (1, 2) && stamp.cursio.as_deref() == Some("0.1.0")), "{python:?}");

    assert!(matches!(needs::read_sdk_stamp("  #cursio-plugin-sdk:2"), Some(Ok(stamp)) if (stamp.major, stamp.minor) == (2, 0)), "blanks are not part of it, and a number alone is `2.0`");
    assert!(matches!(needs::read_sdk_stamp("# cursio-plugin-sdk: two"), Some(Err(said)) if said == "two"), "a stamp that is no number says what it says");
    for no_stamp in ["", "import cursio_plugin", "#!/usr/bin/env python3", "# a comment", "#cursio-plugin-sdk", "#![allow(dead_code)]", "\"\"\"docstring\"\"\""] {
        assert_eq!(needs::read_sdk_stamp(no_stamp), None, "{no_stamp:?} is not a stamp");
    }
}

#[test]
fn a_scaffold_of_each_language_carries_the_stamp_of_the_sdk_that_this_cursio_has_and_is_not_refused() {
    let root = Scratch::new("script-stamp-scaffold");
    for language in Language::ALL {
        let id = format!("made-in-{}", language.name().to_lowercase());
        let dir = scaffold_plugin_in(&root.join("plugins"), &id, None, language).expect("written");
        let stamp = needs::sdk_stamp_in(&dir).unwrap_or_else(|| panic!("the copy of the {} SDK has a stamp", language.name())).expect("a number");
        assert_eq!((stamp.major, stamp.minor), needs::host_sdk(), "{}", language.name());
        assert_eq!(stamp.cursio.as_deref(), Some(env!("CARGO_PKG_VERSION")), "the copy says which Cursio made it");
        assert_eq!(needs::turn_on_refusal(&manifest_of(&dir), &dir, needs::RUNNING), None, "{}: nothing stands in the way of turning it on", language.name());
    }
}

#[test]
fn a_copy_of_a_script_sdk_from_a_newer_cursio_or_with_no_number_is_refused_in_words_that_name_the_file() {
    let root = Scratch::new("script-stamp-refused");
    for (language, comment) in [(Language::Python, "#"), (Language::Node, "//")] {
        let id = format!("made-in-{}", language.name().to_lowercase());
        let dir = scaffold_plugin_in(&root.join("plugins"), &id, None, language).expect("written");
        let sdk = dir.join(language.sdk_file());
        let text = std::fs::read_to_string(&sdk).unwrap();
        let body = text.split_once('\n').map_or("", |(_, rest)| rest);

        std::fs::write(&sdk, format!("{comment} cursio-plugin-sdk: 9.0 (cursio 9.9.9, build x)\n{body}")).unwrap();
        let newer = needs::turn_on_refusal(&manifest_of(&dir), &dir, needs::RUNNING).expect("a newer SDK is refused");
        assert!(newer.contains("SDK 9.0") && newer.contains("update Cursio"), "{newer}");

        std::fs::write(&sdk, format!("{comment} cursio-plugin-sdk: lots\n{body}")).unwrap();
        let bad = needs::turn_on_refusal(&manifest_of(&dir), &dir, needs::RUNNING).expect("a stamp with no number is refused");
        assert!(bad.contains(&format!("first line of {}", language.sdk_file())) && bad.contains("`lots`"), "{bad}");

        std::fs::write(&sdk, body).unwrap();
        assert_eq!(needs::turn_on_refusal(&manifest_of(&dir), &dir, needs::RUNNING), None, "a copy with no stamp is not refused");
    }
}

#[test]
fn the_copy_that_is_judged_is_the_first_that_is_there_in_the_order_rust_python_node() {
    let root = Scratch::new("script-stamp-order");
    let dir = scaffold_plugin_in(&root.join("plugins"), "mixed", None, Language::Rust).expect("written");
    std::fs::write(dir.join("src/cursio_plugin.py"), "# cursio-plugin-sdk: 9.0\n").unwrap();
    let stamp = needs::sdk_stamp_in(&dir).expect("a copy").expect("a number");
    assert_eq!((stamp.major, stamp.minor), needs::host_sdk(), "the Rust copy comes first");
    std::fs::remove_file(dir.join("src/cursio_plugin.rs")).unwrap();
    let stamp = needs::sdk_stamp_in(&dir).expect("a copy").expect("a number");
    assert_eq!(stamp.major, 9, "and the Python one is read when there is no Rust one");
    std::fs::remove_file(dir.join("src/cursio_plugin.py")).unwrap();
    assert_eq!(needs::sdk_stamp_in(&dir), None, "no copy, nothing to judge");
}

#[test]
fn a_person_whose_computer_has_no_python_or_node_is_told_what_to_get_and_what_else_is_not() {
    let missing = std::io::Error::from(std::io::ErrorKind::NotFound);
    let python = run_names::start_failure(Path::new("python3"), &missing);
    assert!(python.starts_with("failed to start `python3`: "), "{python}");
    assert!(python.contains("Python 3.8 or newer") && python.contains("reload the plugin"), "{python}");
    assert!(run_names::start_failure(Path::new("/usr/bin/python"), &missing).contains("Python 3.8 or newer"));
    assert!(run_names::start_failure(Path::new("py"), &missing).contains("Python 3.8 or newer"), "the launcher of Windows is Python");
    let node = run_names::start_failure(Path::new("node"), &missing);
    assert!(node.contains("Node 18 or newer") && node.contains("reload the plugin"), "{node}");
    if cfg!(windows) {
        assert!(run_names::start_failure(Path::new("C:\\Python39\\python.exe"), &missing).contains("Python 3.8"), "an `.exe` of Windows is the same program there");
    }

    for other in ["sh", "my-python-tool", "target/release/demo"] {
        let said = run_names::start_failure(Path::new(other), &missing);
        assert!(!said.contains("install") && said.starts_with(&format!("failed to start `{other}`: ")), "{said}");
    }
    let refused = run_names::start_failure(Path::new("python3"), &std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    assert!(!refused.contains("install"), "an interpreter that is there and is refused is not one to install: {refused}");
}
