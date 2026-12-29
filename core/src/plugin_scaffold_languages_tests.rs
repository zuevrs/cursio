//! `cursio plugin new` in each of the three languages: the files that a template is, the manifest that tells the host how to run it, and the copy of the SDK that it carries. A Python or a Node
//! plugin is a program that the host starts as it stands, so it has no `Cargo.toml`, no `build` line and no folder of build output, and what a Rust plugin has stays as it was.

use super::*;
use crate::plugin_host::parse_manifest;
use crate::testkit::scratch::Scratch;
use std::fs;

/// The files below `dir`, each as `a/b` from `dir`, in the order of their names.
fn files_of(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        let mut paths: Vec<_> = fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                walk(&path, base, out);
            } else {
                let parts: Vec<_> = path.strip_prefix(base).unwrap().components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect();
                out.push(parts.join("/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out
}

fn manifest_in(dir: &Path, id: &str) -> crate::plugin_host::PluginManifest {
    parse_manifest(&fs::read_to_string(dir.join("plugin.toml")).unwrap(), id).expect("the manifest of a template is valid")
}

fn first_line(path: &Path) -> String {
    fs::read_to_string(path).unwrap().lines().next().unwrap_or_default().to_string()
}

/// What follows the first line: the SDK's own text, without the line that the copy's stamp is.
fn after_stamp(text: &str) -> &str {
    text.split_once('\n').map_or("", |(_, rest)| rest)
}

#[test]
fn a_python_plugin_is_a_manifest_a_program_and_the_sdk_that_it_imports() {
    let root = Scratch::new("scaffold-python");
    let dir = scaffold_plugin_in(&root.join("plugins"), "snake-count", Some("Counts the agents"), Language::Python).expect("written");
    assert_eq!(files_of(&dir), [".gitignore", "README.md", "plugin.toml", "src/cursio_plugin.py", "src/main.py"], "nothing of Cargo in a Python plugin");

    let manifest = manifest_in(&dir, "snake-count");
    assert_eq!((manifest.id.as_str(), manifest.name.as_str(), manifest.description.as_str()), ("snake-count", "Snake Count", "Counts the agents"));
    let python = if cfg!(windows) { "python" } else { "python3" };
    assert_eq!(manifest.run, [python, "-B", "src/main.py"], "the host starts the program as it stands");
    assert_eq!(manifest.build, None, "a script has no build line");
    assert_eq!(manifest.commands.iter().map(|command| command.id.as_str()).collect::<Vec<_>>(), ["status"]);
    assert_eq!(manifest.rail.iter().map(|chip| chip.id.as_str()).collect::<Vec<_>>(), ["agents"]);

    let sdk = dir.join("src/cursio_plugin.py");
    assert!(first_line(&sdk).starts_with("# cursio-plugin-sdk: 1.1 (cursio "), "{}", first_line(&sdk));
    assert_eq!(after_stamp(&fs::read_to_string(&sdk).unwrap()), after_stamp(RAW_SDK_PY), "the copy is the SDK of this build, but for its first line");
    assert_eq!(fs::read_to_string(dir.join("src/main.py")).unwrap(), STARTER_PY);
    assert_eq!(fs::read_to_string(dir.join(".gitignore")).unwrap(), "__pycache__/\n");
    assert_eq!(fs::read_to_string(dir.join("README.md")).unwrap(), plugin_readme_md(Language::Python));
}

#[test]
fn a_node_plugin_is_a_manifest_a_program_and_the_sdk_that_it_imports() {
    let root = Scratch::new("scaffold-node");
    let dir = scaffold_plugin_in(&root.join("plugins"), "node-count", None, Language::Node).expect("written");
    assert_eq!(files_of(&dir), [".gitignore", "README.md", "plugin.toml", "src/cursio_plugin.mjs", "src/main.mjs"], "nothing of Cargo in a Node plugin");

    let manifest = manifest_in(&dir, "node-count");
    assert_eq!(manifest.run, ["node", "src/main.mjs"]);
    assert_eq!(manifest.build, None, "a script has no build line");
    assert_eq!(manifest.commands.iter().map(|command| command.id.as_str()).collect::<Vec<_>>(), ["status"]);

    let sdk = dir.join("src/cursio_plugin.mjs");
    assert!(first_line(&sdk).starts_with("// cursio-plugin-sdk: 1.1 (cursio "), "{}", first_line(&sdk));
    assert_eq!(after_stamp(&fs::read_to_string(&sdk).unwrap()), after_stamp(RAW_SDK_MJS), "the copy is the SDK of this build, but for its first line");
    assert_eq!(fs::read_to_string(dir.join("src/main.mjs")).unwrap(), STARTER_MJS);
    assert_eq!(fs::read_to_string(dir.join(".gitignore")).unwrap(), "node_modules/\n");
    assert_eq!(fs::read_to_string(dir.join("README.md")).unwrap(), plugin_readme_md(Language::Node));
}

#[test]
fn a_rust_plugin_is_what_it_was_before_the_other_two_were_added() {
    let root = Scratch::new("scaffold-rust-still");
    let dir = scaffold_plugin_in(&root.join("plugins"), "rusty", None, Language::Rust).expect("written");
    assert_eq!(files_of(&dir), [".gitignore", "Cargo.lock", "Cargo.toml", "README.md", "plugin.toml", "src/cursio_plugin.rs", "src/main.rs"]);
    let manifest = manifest_in(&dir, "rusty");
    assert_eq!(manifest.run, ["target/release/rusty"]);
    assert_eq!(manifest.build.as_ref().map(|build| build.join(" ")).as_deref(), Some("cargo build --release"));
    assert!(first_line(&dir.join("src/cursio_plugin.rs")).starts_with("// cursio-plugin-sdk: 1.1 (cursio "));
    assert_eq!(fs::read_to_string(dir.join(".gitignore")).unwrap(), "target/\n");

    let other = scaffold_plugin(&root.join("plugins"), "rusty-too", None).expect("the call that has no language still makes a Rust plugin");
    assert_eq!(files_of(&other), files_of(&dir));
}

#[test]
fn what_a_language_is_called_and_where_its_files_go() {
    assert_eq!(Language::ALL.map(Language::flag), ["--rust", "--python", "--node"]);
    assert_eq!(Language::ALL.map(Language::name), ["Rust", "Python", "Node"]);
    assert_eq!(Language::ALL.map(Language::sdk_file), ["src/cursio_plugin.rs", "src/cursio_plugin.py", "src/cursio_plugin.mjs"]);
    assert_eq!(Language::ALL.map(Language::main_file), ["src/main.rs", "src/main.py", "src/main.mjs"]);
    assert_eq!(Language::default(), Language::Rust, "the language of a plugin that was not asked for is the one that was the only");
    assert_eq!(Language::ALL.map(Language::builds), [true, false, false], "only a Rust plugin is built");
}

#[test]
fn the_ids_that_cargo_refuses_are_fine_for_a_script_and_the_ids_that_all_refuse_stay_refused() {
    let root = Scratch::new("scaffold-ids");
    let plugins = root.join("plugins");
    assert!(scaffold_plugin_in(&plugins, "2fa", None, Language::Rust).is_err(), "a crate cannot be named by a digit first");
    assert!(scaffold_plugin_in(&plugins, "deps", None, Language::Rust).is_err(), "nor by a folder that cargo makes in `target`");
    scaffold_plugin_in(&plugins, "2fa", None, Language::Python).expect("a Python plugin has no crate to name");
    scaffold_plugin_in(&plugins, "deps", None, Language::Node).expect("nor has a Node plugin");

    for language in Language::ALL {
        for bad in ["", "Upper", "-lead", "a/b", "dot.dot", "has space"] {
            assert!(scaffold_plugin_in(&plugins, bad, None, language).is_err(), "{bad:?} is not an id of a {} plugin", language.name());
        }
    }
    assert!(!plugins.join("Upper").exists() && !plugins.join("a").exists(), "a refused id leaves nothing");
}

#[test]
fn a_folder_that_is_there_is_not_written_over_in_any_language() {
    let root = Scratch::new("scaffold-twice");
    let plugins = root.join("plugins");
    for language in Language::ALL {
        let id = format!("again-{}", language.name().to_lowercase());
        let dir = scaffold_plugin_in(&plugins, &id, None, language).expect("the first time");
        let program = dir.join(language.main_file());
        fs::write(&program, "mine\n").unwrap();
        let refused = scaffold_plugin_in(&plugins, &id, None, language).expect_err("the second time");
        assert!(refused.contains("already exists"), "{refused}");
        assert_eq!(fs::read_to_string(&program).unwrap(), "mine\n", "the work of a person is still there");
    }
}

#[test]
fn the_readme_of_a_plugin_is_the_guide_for_its_language_and_the_skill_is_the_guide_for_all_three() {
    let python = plugin_readme_md(Language::Python);
    let node = plugin_readme_md(Language::Node);
    let rust = plugin_readme_md(Language::Rust);
    assert!(python.starts_with("# Writing a Cursio Plugin (Python)") && python.contains("python3 -B src/main.py") && python.contains("src/cursio_plugin.py"));
    assert!(node.starts_with("# Writing a Cursio Plugin (Node)") && node.contains("node src/main.mjs") && node.contains("src/cursio_plugin.mjs"));
    assert!(rust.contains("\"cargo\", \"build\", \"--release\"") && rust.contains("src/cursio_plugin.rs"));
    assert!(!python.contains("src/cursio_plugin.mjs") && !node.contains("src/cursio_plugin.py"), "a README keeps to its own language");

    let all = plugin_authoring_guide_md();
    for language in Language::ALL {
        assert!(all.contains(language.sdk_file()), "the whole guide names {}", language.sdk_file());
        assert!(all.contains(language.flag()), "and the flag {}", language.flag());
    }
    assert!(all.len() > rust.len() && all.len() > python.len() && all.len() > node.len(), "the whole guide holds what each README says");
}

#[test]
fn the_three_starters_declare_the_same_command_and_chip_and_the_scripts_the_same_events() {
    let rust = render_main_rs("x");
    for (language, text) in [(Language::Rust, rust.as_str()), (Language::Python, STARTER_PY), (Language::Node, STARTER_MJS)] {
        for word in ["agents", "status", "working"] {
            assert!(text.contains(word), "the {} starter says `{word}`", language.name());
        }
    }
    for (language, text) in [(Language::Python, STARTER_PY), (Language::Node, STARTER_MJS)] {
        for word in ["agent_state", "pane_exited"] {
            assert!(text.contains(word), "the {} starter listens to `{word}`", language.name());
        }
    }
}
