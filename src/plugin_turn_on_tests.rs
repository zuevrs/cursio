//! What turning a plugin on says of how it builds and where it came from (fix108 `o5`, L5 of fix103): the lines `Build:` and `From:` of
//! `cursio plugin enable`, the words behind them (`build_words`, `PluginSource::came_from_line`) and the list that carries them to the window.
//! Nothing here starts a program: a folder of files is read, and the engine that is asked for its list is never run.

use super::*;
#[cfg(unix)]
use crate::plugin_build::build_words;
use crate::plugin_proto::{PluginManifest, PluginSource};
use crate::testkit::scratch::Scratch;

fn folder(name: &str) -> Scratch {
    let dir = Scratch::new(name);
    dir.create();
    dir
}

fn record(url: &str, rev: &str) -> PluginSource {
    PluginSource { url: url.into(), rev: rev.into(), ..Default::default() }
}

fn manifest_with(build: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\ndescription = \"A plugin of a test\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n{build}")
}

#[cfg(unix)]
#[test]
fn the_build_words_are_the_build_line_or_cargo_build_and_nothing_where_there_is_no_build() {
    let with_cargo = folder("build-words-cargo");
    std::fs::write(with_cargo.join("Cargo.toml"), "[package]\nname = \"x\"\n").unwrap();
    let without = folder("build-words-none");
    let line: Vec<String> = ["make", "-C", "src"].iter().map(|word| word.to_string()).collect();
    assert_eq!(build_words(Some(&line), &without).as_deref(), Some("make -C src"), "a build line is said as it runs");
    assert_eq!(build_words(Some(&line), &with_cargo).as_deref(), Some("make -C src"), "the build line wins over a Cargo.toml");
    assert_eq!(build_words(None, &with_cargo).as_deref(), Some("cargo build --release"), "no line and a Cargo.toml: what the build does");
    assert_eq!(build_words(Some(&[]), &with_cargo).as_deref(), Some("cargo build --release"), "an empty line is no line: `build_plugin_dir` reads it so");
    assert_eq!(build_words(None, &without), None, "a program that runs as it is has no build to say");
    assert_eq!(build_words(Some(&[]), &without), None);

    // What a manifest says is the plugin author's: no control character of it reaches a terminal or a card, and a long line is cut whole.
    let hostile: Vec<String> = ["sh", "-c", "echo \u{1b}[2J\nrm \u{202e}x"].iter().map(|word| word.to_string()).collect();
    let said = build_words(Some(&hostile), &without).unwrap();
    assert!(!said.chars().any(|ch| ch.is_control() || crate::graphemes::is_unseen(ch)), "{said:?}");
    let long = vec!["x".repeat(5000)];
    let said = build_words(Some(&long), &without).unwrap();
    assert!(said.chars().count() <= 301 && said.ends_with('\u{2026}'), "a line of 5000 letters is cut: {} chars", said.chars().count());
}

#[test]
fn the_place_a_plugin_came_from_is_its_url_at_a_short_revision_and_never_a_password() {
    let line = |url: &str, rev: &str| record(url, rev).came_from_line();
    assert_eq!(line("https://example.com/owner/notes.git", "0123456789abcdef").as_deref(), Some("https://example.com/owner/notes.git at 0123456"));
    assert_eq!(line("git@github.com:owner/notes.git", "abc1234def").as_deref(), Some("git@github.com:owner/notes.git at abc1234"), "the user of an scp address is no secret");
    assert_eq!(line("/Users/me/dev/notes", "folder").as_deref(), Some("/Users/me/dev/notes (a folder on this Mac)"));
    assert_eq!(line("https://example.com/owner/notes.git", "").as_deref(), Some("https://example.com/owner/notes.git"), "no revision, no `at`");
    assert_eq!(line("", "0123456"), None, "a record that names no place says nothing");
    assert_eq!(line("   ", "0123456"), None);

    // A password or a token that a person typed into the URL is not shown: the line is read over a shoulder and stays in a terminal's scrollback.
    for url in [
        "https://me:secret@example.com/o/r.git",
        "https://secret@example.com/o/r.git",
        "https://me:p@secret@example.com/o/r.git",
        "https://example.com/o/r.git?token=secret#frag",
        "https://me:secret@example.com:8443/o/r.git?x=1",
    ] {
        let said = line(url, "0123456789").unwrap();
        assert!(!said.contains("secret") && !said.contains('@') && !said.contains('?') && !said.contains('#'), "{url} was shown as {said}");
        assert!(said.starts_with("https://example.com") && said.ends_with(" at 0123456"), "{said}");
    }
    assert!(line("/Users/me/dev/notes#2?", "folder").unwrap().starts_with("/Users/me/dev/notes#2?"), "a folder with a # in its name is a folder, not a URL");

    // What a record says is a file's: no control character or hidden letter of it reaches a terminal or a card, and a long url is cut whole.
    let said = line("https://example.com/\u{1b}[2J\n/r\u{202e}", "0123456").unwrap();
    assert!(!said.chars().any(|ch| ch.is_control() || crate::graphemes::is_unseen(ch)), "{said:?}");
    let said = line(&format!("https://example.com/{}", "x".repeat(5000)), "0123456").unwrap();
    assert!(
        said.ends_with("\u{2026} at 0123456") && said.chars().count() <= 301 + " at 0123456".len(),
        "a url of 5000 letters is cut, and the revision still follows it: {} chars",
        said.chars().count()
    );
}

#[test]
fn enable_prints_a_build_line_and_a_from_line_where_it_has_the_data_and_none_where_it_has_not() {
    let plugins = folder("enable-lines");
    let id = "demo";
    let dir = plugins.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plugin.toml"), manifest_with("build = [\"make\", \"-C\", \"src\"]\n")).unwrap();
    let found = plugin_host::discover_one(id, &dir);
    let manifest: &PluginManifest = found.manifest.as_ref().expect("the manifest of the test reads");
    let source = record("https://example.com/owner/notes.git", "0123456789abcdef");

    let all = enable_lines(manifest, &dir, Some(&source), "none");
    let words = all.join("\n");
    let at = |start: &str| all.iter().position(|line| line.starts_with(start));
    assert_eq!(all[0], "Plugin:  demo (Demo 0.1.0)", "{words}");
    assert_eq!(all.iter().find(|line| line.starts_with("Build:")).map(String::as_str), Some("Build:   make -C src"), "{words}");
    assert_eq!(all.iter().find(|line| line.starts_with("From:")).map(String::as_str), Some("From:    https://example.com/owner/notes.git at 0123456"), "{words}");
    assert!(at("Run:") < at("Build:") && at("Build:") < at("From:") && at("From:") < at("Env:"), "the order: what runs, how it builds, where it came from, what it is given\n{words}");
    assert_eq!(all.last().map(String::as_str), Some("Env:     none"));

    let no_source = enable_lines(manifest, &dir, None, "none");
    assert!(no_source.iter().any(|line| line.starts_with("Build:")) && !no_source.iter().any(|line| line.starts_with("From:")), "no record, no From line");

    std::fs::write(dir.join("plugin.toml"), manifest_with("")).unwrap();
    let found = plugin_host::discover_one(id, &dir);
    let plain = enable_lines(found.manifest.as_ref().unwrap(), &dir, None, "none");
    assert_eq!(plain.len(), 4, "a program that runs as it is, and was not installed from anywhere, is told as it always was: {plain:?}");
    assert!(plain.iter().all(|line| !line.starts_with("Build:") && !line.starts_with("From:")), "{plain:?}");
}

#[test]
fn the_list_of_plugins_carries_how_each_builds_and_where_it_came_from_and_says_nothing_where_it_has_not() {
    let base = folder("list-build-from");
    let (plugins, data) = (base.join("plugins"), base.join("data"));
    for (id, build) in [("built", "build = [\"make\", \"-C\", \"src\"]\n"), ("script", "")] {
        let dir = plugins.join(id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plugin.toml"), manifest_with(build).replace("id = \"demo\"", &format!("id = \"{id}\""))).unwrap();
        std::fs::create_dir_all(plugin_host::source_record_path(&data, id).parent().unwrap()).unwrap();
    }
    plugin_host::write_source_record(&data, "built", &record("https://example.com/owner/notes.git", "0123456789abcdef")).unwrap();

    let mut engine = Engine::new(plugin_host::Budgets::default(), data, None, false);
    let _ = engine.sync(
        plugin_host::discover_plugins(&plugins),
        &std::collections::HashSet::new(),
        &ApprovalStore::default(),
        &std::collections::BTreeMap::new(),
        std::time::Instant::now(),
    );
    let summaries = engine.summaries();
    let named = |id: &str| summaries.iter().find(|summary| summary.id == id).unwrap_or_else(|| panic!("{id} is not in the list"));
    assert_eq!(named("built").build_words.as_deref(), Some("make -C src"));
    assert_eq!(named("built").came_from.as_deref(), Some("https://example.com/owner/notes.git at 0123456"));
    assert_eq!((named("script").build_words.as_deref(), named("script").came_from.as_deref()), (None, None));

    let json = format_list_json(&summaries).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    let of = |id: &str| parsed.as_array().unwrap().iter().find(|plugin| plugin["id"] == id).unwrap().clone();
    assert_eq!(of("built")["came_from"], "https://example.com/owner/notes.git at 0123456");
    assert!(of("script").get("came_from").is_none() && of("script").get("build_words").is_none(), "a plugin with no data has no keys for it: {}", of("script"));
}
