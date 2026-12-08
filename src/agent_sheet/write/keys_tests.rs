//! What the writer of the settings sheet does with the keys of pi's and Cursor Agent's own JSON files that the page changes (`agent_page::file_keys`): pi's `theme` and `hideThinkingBlock` in
//! `~/.pi/agent/settings.json`, and Cursor Agent's `display.showThinkingBlocks` and `display.showLineNumbers` beside its `editor.vimMode` (`json_tests`). A throwaway home holds the files, no real agent runs, and the
//! fakes that stand where a proxy's password or a sign-in would are in no sentence. The file is changed by its text: a key it has never heard of, the order, the indent and the line ends stay.

use super::json_tests::{CONFIG, TOKEN};
use super::tests::DAY;
use super::*;
use crate::agent_sheet::test_home::TestHome;

const THEME: &[&str] = &["theme"];
const HIDE: &[&str] = &["hideThinkingBlock"];
const THINKING: &[&str] = &["display", "showThinkingBlocks"];
const LINES: &[&str] = &["display", "showLineNumbers"];

/// A fake password in an address that pi's file may hold in a key that is none of the page's.
const PROXY_PASSWORD: &str = "FAKE-SECRET-VALUE-0003";

/// A file as pi keeps one (a JSON object written with two spaces), with a key that no card knows and keys that are never written from the page.
fn pi_config() -> String {
    format!(
        "{{\n  \"defaultProvider\": \"anthropic\",\n  \"defaultModel\": \"model-x\",\n  \"defaultThinkingLevel\": \"high\",\n  \"theme\": \"dark\",\n  \"packages\": [\"npm:@scope/pack@1.0.0\"],\n  \"compaction\": {{ \"enabled\": true }},\n  \"httpProxy\": \"http://user:{PROXY_PASSWORD}@proxy.example.invalid:8080\",\n  \"unknown\": {{ \"a\": [1, 2, {{ \"b\": null }}] }}\n}}\n"
    )
}

/// An agent's folder in a throwaway home, with the file of the agent in it: `.pi/agent/settings.json` or `.cursor/cli-config.json`.
struct Bench {
    vendor: VendorId,
    home: TestHome,
    file: PathBuf,
    copies: PathBuf,
}

impl Bench {
    fn of(vendor: VendorId, name: &str, text: Option<&str>) -> Bench {
        let home = TestHome::new(name);
        let relative = if vendor == VendorId::Pi { ".pi/agent/settings.json" } else { ".cursor/cli-config.json" };
        let file = match text {
            Some(text) => home.write(relative, text),
            None => home.path(relative),
        };
        let copies = home.path("cursio/settings-backups/agent");
        Bench { vendor, home, file, copies }
    }

    fn pi(name: &str, text: &str) -> Bench {
        Bench::of(VendorId::Pi, name, Some(text))
    }

    fn cursor(name: &str, text: &str) -> Bench {
        Bench::of(VendorId::Cursor, name, Some(text))
    }

    fn place(&self) -> Place<'_> {
        Place { vendor: self.vendor, file: &self.file, copies: self.copies.clone(), day: DAY.to_string() }
    }

    fn set(&self, path: &[&str], put: Put<'_>) -> Result<Done, Refusal> {
        change(&self.place(), path, Act::Set(put))
    }

    fn unset(&self, path: &[&str]) -> Result<Done, Refusal> {
        change(&self.place(), path, Act::Unset)
    }

    fn back(&self, path: &[&str], was: &Was) -> Result<Done, Refusal> {
        change(&self.place(), path, Act::Back(was))
    }

    fn text(&self) -> String {
        std::fs::read_to_string(&self.file).unwrap()
    }

    fn names_beside_the_file(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.file.parent().unwrap()).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }
}

#[test]
fn a_theme_is_set_in_place_and_every_other_byte_of_the_file_stays() {
    let config = pi_config();
    let bench = Bench::pi("keys-theme-set", &config);
    for word in ["light", "system", "dark"] {
        let before = bench.text();
        let done = bench.set(THEME, Put::Word(word)).unwrap();
        let held = if before.contains("\"theme\": \"dark\"") { "dark" } else if before.contains("\"theme\": \"light\"") { "light" } else { "system" };
        assert_eq!(done, Done { was: Was::Value(format!("\"{held}\"")), changed: held != word }, "{word}");
        assert_eq!(bench.text(), config.replacen("\"theme\": \"dark\"", &format!("\"theme\": \"{word}\""), 1), "{word}");
    }
    // The keys that are never written from the page are the same bytes, the proxy's password and the list of packages among them.
    assert_eq!(bench.text(), config);
    assert_eq!(bench.names_beside_the_file(), ["settings.json"], "no piece of a write and no backup beside the file");
}

#[test]
fn a_word_that_is_not_one_of_the_three_is_refused_and_a_theme_of_a_persons_own_is_kept_until_a_word_is_picked_and_comes_back_by_undo() {
    let bench = Bench::pi("keys-theme-own", &pi_config().replacen("\"dark\"", "\"my-theme\"", 1));
    let own = bench.text();
    for word in ["solarized", "Dark", "", "my-theme"] {
        assert_eq!(bench.set(THEME, Put::Word(word)), Err(Refusal::NotAChoice), "{word:?}");
    }
    assert_eq!(bench.set(THEME, Put::Flag(true)), Err(Refusal::NotAChoice));
    assert_eq!(bench.text(), own);
    let done = bench.set(THEME, Put::Word("light")).unwrap();
    assert_eq!(done.was, Was::Value("\"my-theme\"".to_string()));
    assert_eq!(bench.text(), own.replacen("\"my-theme\"", "\"light\"", 1));
    assert!(bench.back(THEME, &done.was).unwrap().changed);
    assert_eq!(bench.text(), own, "Undo gives the person's own theme back, as it was spelled");
}

#[test]
fn the_entry_default_takes_the_key_out_with_nothing_else_and_undo_puts_it_back_with_its_value_after_the_last_key() {
    let config = pi_config();
    let bench = Bench::pi("keys-theme-unset", &config);
    let done = bench.unset(THEME).unwrap();
    assert_eq!(done, Done { was: Was::Value("\"dark\"".to_string()), changed: true });
    let without = config.replacen("  \"theme\": \"dark\",\n", "", 1);
    assert_eq!(bench.text(), without);
    assert_eq!(bench.unset(THEME), Ok(Done { was: Was::Unset, changed: false }), "taking out what is not there writes nothing");
    assert!(bench.back(THEME, &done.was).unwrap().changed);
    // The key has its value again; it is added the way a key that was never there is, after the last key, and no other byte of the file moves (Codex's TOML does the same: Undo of a key that was taken out is a
    // write of its value, which puts it after the others).
    let last = "  \"unknown\": { \"a\": [1, 2, { \"b\": null }] }\n}\n";
    assert!(without.ends_with(last), "the file ends with the key that is not written from the page");
    let again = format!("{}  \"unknown\": {{ \"a\": [1, 2, {{ \"b\": null }}] }},\n  \"theme\": \"dark\"\n}}\n", &without[..without.len() - last.len()]);
    assert_eq!(bench.text(), again);
}

#[test]
fn a_key_that_is_not_in_the_file_is_added_after_the_last_key_in_the_layout_of_the_file_and_undo_takes_it_out_again() {
    let plain = "{\n  \"defaultModel\": \"model-x\"\n}\n";
    let bench = Bench::pi("keys-hide-add", plain);
    let done = bench.set(HIDE, Put::Flag(true)).unwrap();
    assert_eq!(done, Done { was: Was::Unset, changed: true });
    assert_eq!(bench.text(), "{\n  \"defaultModel\": \"model-x\",\n  \"hideThinkingBlock\": true\n}\n");
    assert_eq!(bench.set(HIDE, Put::Flag(true)), Ok(Done { was: Was::Value("true".to_string()), changed: false }));
    let off = bench.set(HIDE, Put::Flag(false)).unwrap();
    assert_eq!(off.was, Was::Value("true".to_string()));
    assert_eq!(bench.text(), "{\n  \"defaultModel\": \"model-x\",\n  \"hideThinkingBlock\": false\n}\n");
    assert!(bench.back(HIDE, &done.was).unwrap().changed);
    assert_eq!(bench.text(), plain);
    // A file that is written on one line is changed on that line.
    let bench = Bench::pi("keys-hide-inline", "{\"theme\":\"dark\"}");
    bench.set(HIDE, Put::Flag(true)).unwrap();
    assert_eq!(bench.text(), "{\"theme\":\"dark\",\"hideThinkingBlock\":true}");
    // The theme is added the same way.
    let bench = Bench::pi("keys-theme-add", plain);
    bench.set(THEME, Put::Word("system")).unwrap();
    assert_eq!(bench.text(), "{\n  \"defaultModel\": \"model-x\",\n  \"theme\": \"system\"\n}\n");
}

#[test]
fn the_thinking_of_cursor_agent_makes_its_object_where_there_is_none_and_joins_the_one_that_is_there() {
    let bench = Bench::cursor("keys-thinking-make", CONFIG);
    let done = bench.set(THINKING, Put::Flag(true)).unwrap();
    assert_eq!(done, Done { was: Was::Unset, changed: true });
    let last = "  \"unknownKey\": [1, {\"deep\": null}]\n}\n";
    assert_eq!(bench.text(), CONFIG.replacen(last, "  \"unknownKey\": [1, {\"deep\": null}],\n  \"display\": {\n    \"showThinkingBlocks\": true\n  }\n}\n", 1));
    // Everything that the file held is where it was: taking the new key out again gives the file back.
    assert!(bench.back(THINKING, &done.was).unwrap().changed);
    assert_eq!(bench.text(), CONFIG, "the object that the key made goes with it");

    let shared = "{\n  \"display\": {\n    \"showLineNumbers\": true\n  },\n  \"editor\": {\n    \"vimMode\": true\n  }\n}\n";
    let bench = Bench::cursor("keys-thinking-join", shared);
    bench.set(THINKING, Put::Flag(true)).unwrap();
    assert_eq!(bench.text(), "{\n  \"display\": {\n    \"showLineNumbers\": true,\n    \"showThinkingBlocks\": true\n  },\n  \"editor\": {\n    \"vimMode\": true\n  }\n}\n");
    // Taking the key out leaves the object that holds another key, and the vim key is not moved by either.
    bench.unset(THINKING).unwrap();
    assert_eq!(bench.text(), shared);
}

#[test]
fn the_line_numbers_of_cursor_agent_join_the_display_object_beside_the_thinking_and_each_goes_without_moving_the_other() {
    let shared = "{\n  \"display\": {\n    \"showThinkingBlocks\": true\n  },\n  \"editor\": {\n    \"vimMode\": true\n  }\n}\n";
    let bench = Bench::cursor("keys-lines-join", shared);
    let done = bench.set(LINES, Put::Flag(true)).unwrap();
    assert_eq!(done, Done { was: Was::Unset, changed: true });
    let both = "{\n  \"display\": {\n    \"showThinkingBlocks\": true,\n    \"showLineNumbers\": true\n  },\n  \"editor\": {\n    \"vimMode\": true\n  }\n}\n";
    assert_eq!(bench.text(), both);
    // Off is a value the person may want as much as on: it is written as `false`, and a second press of the same word writes nothing.
    let off = bench.set(LINES, Put::Flag(false)).unwrap();
    assert_eq!(off, Done { was: Was::Value("true".to_string()), changed: true });
    assert_eq!(bench.text(), both.replacen("\"showLineNumbers\": true", "\"showLineNumbers\": false", 1));
    assert_eq!(bench.set(LINES, Put::Flag(false)), Ok(Done { was: Was::Value("false".to_string()), changed: false }));
    // Undo of the first press takes the key out again, and the thinking, the object that holds both and the vim key are the bytes they were.
    assert!(bench.back(LINES, &done.was).unwrap().changed);
    assert_eq!(bench.text(), shared);
    // The thinking set while the line numbers stand is no move of them either.
    bench.set(LINES, Put::Flag(true)).unwrap();
    bench.set(THINKING, Put::Flag(false)).unwrap();
    assert_eq!(bench.text(), both.replacen("\"showThinkingBlocks\": true", "\"showThinkingBlocks\": false", 1));
}

#[test]
fn a_value_that_is_a_list_or_an_object_where_a_switch_goes_is_not_written_over() {
    for (at, text) in ["{\"hideThinkingBlock\": [true]}", "{\"hideThinkingBlock\": {\"a\": 1}}"].into_iter().enumerate() {
        let bench = Bench::pi(&format!("keys-over-{at}"), text);
        assert_eq!(bench.set(HIDE, Put::Flag(true)), Err(Refusal::NotOneValue), "{text}");
        assert_eq!(bench.unset(HIDE), Err(Refusal::NotOneValue), "{text}");
        assert_eq!(bench.text(), text);
        assert_eq!(bench.names_beside_the_file(), ["settings.json"]);
    }
    for (at, text) in ["{\"theme\": [\"dark\"]}", "{\"theme\": {\"light\": \"a\", \"dark\": \"b\"}}"].into_iter().enumerate() {
        let bench = Bench::pi(&format!("keys-over-theme-{at}"), text);
        assert_eq!(bench.set(THEME, Put::Word("dark")), Err(Refusal::NotOneValue), "{text}");
        assert_eq!(bench.text(), text, "a theme of a person's that is a pair is kept");
    }
}

#[test]
fn a_pi_file_with_a_comment_a_trailing_comma_a_name_twice_or_no_object_is_left_as_it_is_and_what_is_said_has_nothing_of_the_file() {
    let secret = format!("{{\"httpProxy\": \"http://u:{PROXY_PASSWORD}@h.example.invalid\", // note\n \"theme\": \"dark\"}}");
    let cases = [
        (secret.as_str(), Refusal::NotValidJson { line: Some(1) }),
        ("{\"theme\": \"dark\",}", Refusal::NotValidJson { line: Some(1) }),
        ("{\"theme\": \"dark\", \"theme\": \"light\"}", Refusal::Twice),
        ("\"dark\"", Refusal::NotOneValue),
    ];
    for (at, (text, refusal)) in cases.into_iter().enumerate() {
        let bench = Bench::pi(&format!("keys-refuse-{at}"), text);
        let said = match bench.set(THEME, Put::Word("light")) {
            Err(got) => {
                assert_eq!(got, refusal, "{text}");
                got.words("pi")
            }
            Ok(done) => panic!("written over {text:?}: {done:?}"),
        };
        assert!(!said.contains(PROXY_PASSWORD) && !said.contains("note") && !said.contains("httpProxy"), "{said}");
        assert_eq!(bench.unset(THEME), Err(refusal), "{text}");
        assert_eq!(bench.text(), text, "the file is as it was");
        assert_eq!(bench.names_beside_the_file(), ["settings.json"]);
    }
}

#[test]
fn a_pi_file_that_is_not_there_is_made_in_the_folder_that_is_there_and_no_folder_is_made_for_an_agent_that_is_not_here() {
    let bench = Bench::of(VendorId::Pi, "keys-pi-new", None);
    std::fs::create_dir_all(bench.file.parent().unwrap()).unwrap();
    let done = bench.set(HIDE, Put::Flag(true)).unwrap();
    assert_eq!(done, Done { was: Was::Unset, changed: true });
    assert_eq!(bench.text(), "{\n  \"hideThinkingBlock\": true\n}\n");
    assert!(!bench.copies.exists(), "a file that was not there has no backup");

    let bench = Bench::of(VendorId::Pi, "keys-pi-none", None);
    assert_eq!(bench.set(THEME, Put::Word("dark")), Err(Refusal::NoFolder));
    assert_eq!(bench.set(HIDE, Put::Flag(true)), Err(Refusal::NoFolder));
    assert!(!bench.home.path(".pi").exists(), "no folder is made, not even the first one");
    assert!(!bench.copies.exists());
    assert_eq!(Refusal::NoFolder.words("pi"), "pi has no folder here yet, so there is nowhere to save this.");
}

#[test]
fn the_keys_of_each_card_are_the_agents_own_and_the_other_agent_is_refused_the_key_of_this_one() {
    assert_eq!(written_key(VendorId::Pi, THEME).map(|(key, format)| (key.id, format)), Ok(("theme", FileFormat::Json)));
    assert_eq!(written_key(VendorId::Pi, HIDE).map(|(key, format)| (key.id, format)), Ok(("hide_thinking", FileFormat::Json)));
    assert_eq!(written_key(VendorId::Cursor, THINKING).map(|(key, format)| (key.id, format)), Ok(("thinking", FileFormat::Json)));
    assert_eq!(written_key(VendorId::Cursor, LINES).map(|(key, format)| (key.id, format)), Ok(("line_numbers", FileFormat::Json)));
    // A theme is not a key of Cursor Agent's, nor the thinking or the line numbers of pi's, and pi's own other keys (the model, the level, the proxy, the packages) are never written.
    assert_eq!(written_key(VendorId::Cursor, THEME), Err(Refusal::NotAKey));
    assert_eq!(written_key(VendorId::Pi, THINKING), Err(Refusal::NotAKey));
    assert_eq!(written_key(VendorId::Pi, LINES), Err(Refusal::NotAKey));
    for path in [&["defaultModel"][..], &["defaultProvider"], &["defaultThinkingLevel"], &["httpProxy"], &["packages"], &["extensions"], &["compaction", "enabled"]] {
        assert_eq!(written_key(VendorId::Pi, path), Err(Refusal::NotAKey), "{path:?}");
    }
    for path in [&["approvalMode"][..], &["authInfo", "email"], &["network"], &["display"], &["display", "mode"]] {
        assert_eq!(written_key(VendorId::Cursor, path), Err(Refusal::NotAKey), "{path:?}");
    }
    // Nothing of the sign-in's fake is in what a change returns.
    let bench = Bench::cursor("keys-sign-in", CONFIG);
    let done = bench.set(THINKING, Put::Flag(true)).unwrap();
    assert!(!format!("{done:?}").contains(TOKEN));
}
