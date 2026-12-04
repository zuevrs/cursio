//! What the writer of the settings sheet does with a JSON file, on throwaway files of Cursor Agent in a throwaway home: it changes ONE value and keeps the rest as it stands, byte for byte
//! (the order of the keys, the indent, the spaces round a colon, the line ends, a key it has never heard of, and the sign-in that the same file holds: a fake here, and in no sentence).
//! What it refuses is here too. No real Cursor Agent runs, and no file of the person who runs the tests is read.

use super::tests::DAY;
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::vendors::settings_sheet::SettingsFile;

pub(super) const VIM: &[&str] = &["editor", "vimMode"];

/// The sign-in that a real file holds under `authInfo`: fakes. They must come out of every change where they went in, and be in no sentence.
pub(super) const TOKEN: &str = "FAKE-SECRET-VALUE-0002";
pub(super) const EMAIL: &str = "a@example.invalid";

/// A file as Cursor Agent keeps one: nested objects, two lists of rules, the sign-in, a key that no card knows and a list that holds an object.
pub(super) const CONFIG: &str = "{\n  \"version\": 1,\n  \"editor\": {\n    \"vimMode\": false,\n    \"wrap\": true\n  },\n  \"permissions\": {\n    \"allow\": [\n      \"Shell(ls)\",\n      \"Read(src/**)\"\n    ],\n    \"deny\": [\n      \"Shell(rm)\"\n    ]\n  },\n  \"authInfo\": {\n    \"email\": \"a@example.invalid\",\n    \"token\": \"FAKE-SECRET-VALUE-0002\"\n  },\n  \"unknownKey\": [1, {\"deep\": null}]\n}\n";

/// A Cursor Agent folder in a throwaway home. Its backups are kept in the home too, outside the folder of the agent, as Cursio's own folder is outside it.
pub(super) struct CursorBench {
    pub home: TestHome,
    pub file: PathBuf,
    pub copies: PathBuf,
}

impl CursorBench {
    /// A home with `.cursor/cli-config.json` holding `text`.
    pub fn with(name: &str, text: &str) -> CursorBench {
        let home = TestHome::new(name);
        let file = home.write(".cursor/cli-config.json", text);
        let copies = home.path("cursio/settings-backups/cursor");
        CursorBench { home, file, copies }
    }

    /// A home with the folder of the agent and no file in it.
    pub fn without_file(name: &str) -> CursorBench {
        let home = TestHome::new(name);
        std::fs::create_dir_all(home.path(".cursor")).unwrap();
        let file = home.path(".cursor/cli-config.json");
        let copies = home.path("cursio/settings-backups/cursor");
        CursorBench { home, file, copies }
    }

    /// A home that has nothing of the agent at all.
    pub fn without_folder(name: &str) -> CursorBench {
        let home = TestHome::new(name);
        let file = home.path(".cursor/cli-config.json");
        let copies = home.path("cursio/settings-backups/cursor");
        CursorBench { home, file, copies }
    }

    pub fn place(&self) -> Place<'_> {
        Place { vendor: VendorId::Cursor, file: &self.file, copies: self.copies.clone(), day: DAY.to_string() }
    }

    pub fn set(&self, path: &[&str], put: Put<'_>) -> Result<Done, Refusal> {
        change(&self.place(), path, Act::Set(put))
    }

    pub fn unset(&self, path: &[&str]) -> Result<Done, Refusal> {
        change(&self.place(), path, Act::Unset)
    }

    pub fn back(&self, path: &[&str], was: &Was) -> Result<Done, Refusal> {
        change(&self.place(), path, Act::Back(was))
    }

    pub fn text(&self) -> String {
        std::fs::read_to_string(&self.file).unwrap()
    }

    /// The names in the folder of the agent: nothing but the file stays there (no backup, no piece of a write).
    pub fn in_the_folder(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.file.parent().unwrap()).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    pub fn copy_names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.copies).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        names.sort();
        names
    }

    /// The file is exactly `text`, nothing is beside it and no backup was kept.
    pub fn untouched(&self, text: &str) {
        assert_eq!(self.text(), text, "the file is as it was");
        assert_eq!(self.in_the_folder(), ["cli-config.json"], "no piece of a write beside the file");
        assert_eq!(self.copy_names(), Vec::<String>::new(), "no backup of a file that was not changed");
    }
}

#[test]
fn a_switch_is_set_where_it_stands_and_every_other_byte_stays() {
    let bench = CursorBench::with("json-set", CONFIG);
    let done = bench.set(VIM, Put::Flag(true)).unwrap();
    assert_eq!(done, Done { was: Was::Value("false".to_string()), changed: true });
    assert_eq!(bench.text(), CONFIG.replacen("\"vimMode\": false", "\"vimMode\": true", 1));
    // The same again says so and writes nothing.
    let again = bench.set(VIM, Put::Flag(true)).unwrap();
    assert_eq!(again, Done { was: Was::Value("true".to_string()), changed: false });
    assert_eq!(bench.in_the_folder(), ["cli-config.json"]);
    // The key that was set is taken out, and the object that holds other keys stays.
    let done = bench.unset(VIM).unwrap();
    assert_eq!(done, Done { was: Was::Value("true".to_string()), changed: true });
    assert_eq!(bench.text(), CONFIG.replacen("    \"vimMode\": false,\n", "", 1));
}

#[test]
fn a_key_that_is_not_there_is_added_after_the_last_key_in_the_layout_of_the_file() {
    let bench = CursorBench::with("json-add", "{\n    \"theme\": \"dark\"\n}\n");
    let done = bench.set(VIM, Put::Flag(true)).unwrap();
    assert_eq!(done, Done { was: Was::Unset, changed: true });
    assert_eq!(bench.text(), "{\n    \"theme\": \"dark\",\n    \"editor\": {\n        \"vimMode\": true\n    }\n}\n");
    let bench = CursorBench::with("json-add-compact", "{\"theme\":\"dark\",\"editor\":{\"wrap\":true}}");
    bench.set(VIM, Put::Flag(false)).unwrap();
    assert_eq!(bench.text(), "{\"theme\":\"dark\",\"editor\":{\"wrap\":true,\"vimMode\":false}}");
}

#[test]
fn a_change_is_undone_to_the_byte_whether_the_key_was_there_or_not() {
    let bench = CursorBench::with("json-undo-there", CONFIG);
    let done = bench.set(VIM, Put::Flag(true)).unwrap();
    assert!(bench.back(VIM, &done.was).unwrap().changed);
    assert_eq!(bench.text(), CONFIG);
    let plain = "{\n  \"x\": 1\n}\n";
    let bench = CursorBench::with("json-undo-new", plain);
    let done = bench.set(VIM, Put::Flag(true)).unwrap();
    assert_eq!(done.was, Was::Unset);
    assert_ne!(bench.text(), plain);
    // The object that the key made goes with it.
    assert!(bench.back(VIM, &done.was).unwrap().changed);
    assert_eq!(bench.text(), plain);
}

#[test]
fn the_line_ends_the_byte_order_mark_and_the_mode_of_the_file_stay() {
    let crlf = CONFIG.replace('\n', "\r\n");
    let bench = CursorBench::with("json-crlf", &crlf);
    bench.set(VIM, Put::Flag(true)).unwrap();
    assert_eq!(bench.text(), crlf.replacen("\"vimMode\": false", "\"vimMode\": true", 1));
    let marked = format!("\u{feff}{CONFIG}");
    let bench = CursorBench::with("json-bom", &marked);
    bench.set(VIM, Put::Flag(true)).unwrap();
    assert_eq!(bench.text(), marked.replacen("\"vimMode\": false", "\"vimMode\": true", 1));
    // Two kinds of line end in one file cannot be kept, so the file is left alone.
    let mixed = "{\r\n  \"a\": 1\n}\n";
    let bench = CursorBench::with("json-mixed", mixed);
    assert_eq!(bench.set(VIM, Put::Flag(true)), Err(Refusal::MixedBreaks));
    bench.untouched(mixed);
    // The mode is a Unix fact: Windows has no mode of this kind (`atomic_file::PRIVATE`), and the file there has the one that its folder passes on.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        for mode in [0o600, 0o640, 0o644] {
            let bench = CursorBench::with(&format!("json-mode-{mode:o}"), CONFIG);
            std::fs::set_permissions(&bench.file, std::fs::Permissions::from_mode(mode)).unwrap();
            bench.set(VIM, Put::Flag(true)).unwrap();
            assert_eq!(std::fs::metadata(&bench.file).unwrap().permissions().mode() & 0o7777, mode, "{mode:o} stays");
            assert_eq!(bench.in_the_folder(), ["cli-config.json"]);
        }
        let bench = CursorBench::without_file("json-new-mode");
        bench.set(VIM, Put::Flag(true)).unwrap();
        assert_eq!(std::fs::metadata(&bench.file).unwrap().permissions().mode() & 0o7777, 0o600, "a new file is for the person alone");
    }
}

#[test]
fn a_file_that_is_not_there_is_made_in_a_folder_that_is_there_and_never_in_one_that_is_not() {
    let bench = CursorBench::without_file("json-made");
    assert_eq!(bench.unset(VIM), Ok(Done { was: Was::Unset, changed: false }));
    assert!(!bench.file.exists(), "taking a key out of nothing makes no file");
    let done = bench.set(VIM, Put::Flag(true)).unwrap();
    assert_eq!(done, Done { was: Was::Unset, changed: true });
    assert_eq!(bench.text(), "{\n  \"editor\": {\n    \"vimMode\": true\n  }\n}\n");
    assert_eq!(bench.in_the_folder(), ["cli-config.json"]);
    assert!(!bench.copies.exists(), "a file that was not there has no backup");

    let bench = CursorBench::without_folder("json-no-folder");
    assert_eq!(bench.set(VIM, Put::Flag(true)), Err(Refusal::NoFolder));
    assert_eq!(bench.unset(VIM), Ok(Done { was: Was::Unset, changed: false }));
    assert!(!bench.home.path(".cursor").exists(), "no folder is made for an agent that is not here");
    assert!(!bench.copies.exists());
}

#[test]
fn a_file_with_nothing_in_it_is_an_object_with_nothing_in_it() {
    for (name, text) in [("empty", ""), ("blank", "\n  \n")] {
        let bench = CursorBench::with(&format!("json-{name}"), text);
        assert_eq!(bench.unset(VIM), Ok(Done { was: Was::Unset, changed: false }), "{name}");
        assert_eq!(bench.text(), text, "{name}");
        let done = bench.set(VIM, Put::Flag(true)).unwrap();
        assert_eq!(done, Done { was: Was::Unset, changed: true }, "{name}");
        assert_eq!(bench.text(), "{\n  \"editor\": {\n    \"vimMode\": true\n  }\n}\n", "{name}");
    }
}

#[test]
fn a_file_that_is_no_json_or_holds_a_name_twice_or_a_list_where_a_value_goes_is_left_as_it_is_in_words_with_nothing_of_the_file() {
    let cases: [(&str, Refusal); 8] = [
        ("{\n  \"a\": 1,\n  // note\n  \"b\": 2\n}\n", Refusal::NotValidJson { line: Some(3) }),
        ("{\"a\":1,}", Refusal::NotValidJson { line: Some(1) }),
        ("{'a': 1}", Refusal::NotValidJson { line: Some(1) }),
        ("{\"editor\":{\"vimMode\":false},\"editor\":{}}", Refusal::Twice),
        ("[]", Refusal::NotOneValue),
        ("{\"editor\":\"vim\"}", Refusal::NotOneValue),
        ("{\"editor\":{\"vimMode\":[true]}}", Refusal::NotOneValue),
        ("{\"editor\":{\"vimMode\":{}}}", Refusal::NotOneValue),
    ];
    for (at, (text, refusal)) in cases.into_iter().enumerate() {
        let bench = CursorBench::with(&format!("json-refuse-{at}"), text);
        assert_eq!(bench.set(VIM, Put::Flag(true)), Err(refusal.clone()), "set {text:?}");
        assert_eq!(bench.unset(VIM), Err(refusal.clone()), "unset {text:?}");
        assert_eq!(bench.back(VIM, &Was::Value("true".to_string())), Err(refusal.clone()), "back {text:?}");
        bench.untouched(text);
        let words = refusal.words("Cursor Agent");
        assert!(!words.contains("note") && !words.contains("vim"), "{words}");
    }
    let words = Refusal::NotValidJson { line: Some(3) }.words("Cursor Agent");
    assert_eq!(words, "The file is not valid JSON at line 3, so Cursio left it as it is. Mend it in the file.");
    assert_eq!(Refusal::NotValidJson { line: None }.words("Cursor Agent"), "The file is not valid JSON, so Cursio left it as it is. Mend it in the file.");
    assert_eq!(Refusal::Twice.words("Cursor Agent"), "A name stands twice in the file, so Cursio could not tell which of them the agent reads and left it as it is. Edit it in the file.");
}

#[test]
fn a_file_that_is_not_text_a_folder_or_read_only_is_not_touched() {
    let bench = CursorBench::with("json-bytes", "");
    std::fs::write(&bench.file, [0xc3, 0x28, b'{']).unwrap();
    assert_eq!(bench.set(VIM, Put::Flag(true)), Err(Refusal::NotText));
    assert_eq!(std::fs::read(&bench.file).unwrap(), [0xc3, 0x28, b'{']);

    let bench = CursorBench::without_file("json-folder");
    std::fs::create_dir_all(&bench.file).unwrap();
    assert_eq!(bench.set(VIM, Put::Flag(true)), Err(Refusal::NotAFile));
    assert_eq!(bench.unset(VIM), Err(Refusal::NotAFile));

    // Read-only is the person's word about the file, here and on Unix alike (the mark of the file, not who is asking).
    let bench = CursorBench::with("json-readonly", CONFIG);
    let mut mark = std::fs::metadata(&bench.file).unwrap().permissions();
    mark.set_readonly(true);
    std::fs::set_permissions(&bench.file, mark.clone()).unwrap();
    let refusal = bench.set(VIM, Put::Flag(true)).unwrap_err();
    assert_eq!(refusal, Refusal::Failed("permission was denied".to_string()));
    assert_eq!(refusal.words("Cursor Agent"), "The file was not saved: permission was denied.");
    assert_eq!(bench.unset(VIM), Err(Refusal::Failed("permission was denied".to_string())));
    #[allow(clippy::permissions_set_readonly_false)]
    {
        mark.set_readonly(false);
    }
    std::fs::set_permissions(&bench.file, mark).unwrap();
    bench.untouched(CONFIG);
}

#[test]
fn a_file_that_somebody_wrote_while_it_was_being_edited_is_left_as_they_wrote_it() {
    let bench = CursorBench::with("json-changed", CONFIG);
    let theirs = "{\"theirs\":true}\n";
    let file = bench.file.clone();
    let done = edit_json(&bench.place(), true, |base| {
        // The agent itself edits this file: it writes between the reading and the saving.
        std::fs::write(&file, theirs).unwrap();
        json::set(base, VIM, "true").map(Some)
    });
    assert_eq!(done, Err(Refusal::Changed));
    bench.untouched(theirs);
    assert_eq!(Refusal::Changed.words("Cursor Agent"), "The file changed while Cursio was saving, so Cursio left it as it is. Try again.");
}

#[test]
fn the_backup_of_the_day_holds_the_file_as_it_was_and_a_later_change_does_not_replace_it() {
    let bench = CursorBench::with("json-backup", CONFIG);
    bench.set(VIM, Put::Flag(true)).unwrap();
    assert_eq!(bench.copy_names(), ["cli-config-2026-11-10.json"]);
    let copy = bench.copies.join("cli-config-2026-11-10.json");
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), CONFIG);
    bench.unset(VIM).unwrap();
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), CONFIG, "it is how the file stood when the day began");
    assert_eq!(bench.in_the_folder(), ["cli-config.json"], "never beside the person's file");
}

#[test]
fn a_card_whose_file_the_agent_reads_with_comments_in_it_is_never_written() {
    const KEY: SettingKey = SettingKey { id: "t", label: "T", about: "", paths: &[&["t"]], kind: KeyKind::Toggle };
    let sheet = |format| SettingsSheet {
        door: "",
        file: Some(SettingsFile { names: &["x.json"], format }),
        keys: &[KEY],
        counted: &[],
        rules: &[],
        rules_hint: "",
        project_servers: &[],
        note: None,
    };
    assert_eq!(written_in(&sheet(FileFormat::Json), &["t"]), Ok((KEY, FileFormat::Json)));
    assert_eq!(written_in(&sheet(FileFormat::Toml), &["t"]), Ok((KEY, FileFormat::Toml)));
    assert_eq!(written_in(&sheet(FileFormat::Jsonc), &["t"]), Err(Refusal::NotAKey));
    assert_eq!(written_in(&sheet(FileFormat::Json), &["other"]), Err(Refusal::NotAKey));
    // And of the cards there are, none that is read with comments has a key that is written.
    for vendor in VendorId::ALL {
        let Some(sheet) = vendor.spec().settings_sheet else { continue };
        if sheet.file.is_some_and(|file| file.format == FileFormat::Jsonc) {
            for key in sheet.keys {
                assert!(!key.kind.is_written(), "{vendor:?}: {}", key.id);
                for path in key.paths {
                    assert_eq!(written_key(vendor, path), Err(Refusal::NotAKey), "{vendor:?}: {path:?}");
                }
            }
        }
    }
}

#[test]
fn a_key_that_the_card_does_not_name_or_a_word_that_is_not_its_own_is_refused_and_the_sign_in_is_never_opened() {
    let bench = CursorBench::with("json-not-a-key", CONFIG);
    for path in [&["authInfo", "token"][..], &["authInfo", "email"], &["authInfo"], &["permissions", "allow"], &["approvalMode"], &["model"], &[], &["editor"]] {
        assert_eq!(bench.set(path, Put::Flag(true)), Err(Refusal::NotAKey), "set {path:?}");
        assert_eq!(bench.unset(path), Err(Refusal::NotAKey), "unset {path:?}");
        assert_eq!(bench.back(path, &Was::Value("true".to_string())), Err(Refusal::NotAKey), "back {path:?}");
    }
    // A switch takes the two sides of a switch and no word; and what a recorded value may be is one value.
    assert_eq!(bench.set(VIM, Put::Word("on")), Err(Refusal::NotAChoice));
    for was in ["", " true", "[true]", "{}", "tru", "\"a\" // c"] {
        assert_eq!(bench.back(VIM, &Was::Value(was.to_string())), Err(Refusal::NotOneValue), "{was:?}");
    }
    bench.untouched(CONFIG);
}

#[test]
fn nothing_of_the_sign_in_is_in_a_sentence_that_a_change_says_or_in_what_it_returns() {
    let bench = CursorBench::with("json-sign-in", CONFIG);
    let done = bench.set(VIM, Put::Flag(true)).unwrap();
    let mut said = format!("{done:?}");
    // Files that are refused with the sign-in in them: no JSON, a name twice on the way, a value where an object goes.
    let broken = [
        "{\"authInfo\":{\"email\":\"a@example.invalid\",\"token\":\"FAKE-SECRET-VALUE-0002\"},}",
        "{\"editor\":{\"token\":\"FAKE-SECRET-VALUE-0002\"},\"editor\":1,\"authInfo\":\"a@example.invalid\"}",
        "{\"authInfo\":\"FAKE-SECRET-VALUE-0002\",\"editor\":\"a@example.invalid\"}",
    ];
    for (at, text) in broken.into_iter().enumerate() {
        let bench = CursorBench::with(&format!("json-sign-in-{at}"), text);
        let refusal = bench.set(VIM, Put::Flag(true)).unwrap_err();
        said.push_str(&format!("{refusal:?} {}", refusal.words("Cursor Agent")));
    }
    assert!(!said.contains(TOKEN) && !said.contains(EMAIL), "{said}");
    // What the file holds beside the key is the same bytes after the change.
    assert!(bench.text().contains(TOKEN) && bench.text().contains(EMAIL));
}
