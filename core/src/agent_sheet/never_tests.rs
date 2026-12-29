//! What the readers and the cards of the settings of an agent must NEVER do, said as tests that fail the day one does (the owner chose the way
//! that only reads, 2026-10-21; way B, with controls that write a key into an agent's file, came for Codex alone, one agent at a time, and
//! its one writer is `agent_sheet::write`, which a press on a control calls and a read never does): write a byte of an agent's files or make
//! a folder for it by reading, hold a call that writes or starts a program outside that writer, say that a running agent has what a file
//! says, or word a way to ask no questions. The window side of the same is `settings_ui::window_tests::agent_page_never`, and the writer's one door is
//! pinned by `settings_ui::tests::agent_page_writes`.

use super::test_home::TestHome;
use crate::vendors::VendorId;

const SEVEN: [VendorId; 7] = [VendorId::Claude, VendorId::Codex, VendorId::Cursor, VendorId::OpenCode, VendorId::Pi, VendorId::Gemini, VendorId::Dsh];

#[test]
fn reading_the_files_of_the_seven_writes_no_byte_and_makes_no_file_or_folder() {
    let home = TestHome::of_all_seven("never-read");
    let before = home.snapshot();
    assert!(before.len() > 20 && before.values().all(|line| line.contains("changed 1000000000000000000")), "the fixture is as old as it was made: {before:#?}");
    for vendor in SEVEN {
        // A sheet is read each time it is opened, so twice here.
        for _ in 0..2 {
            let facts = home.facts(vendor);
            let _ = facts.can_open_file();
            let _ = facts.servers.len() + facts.rules.len() + facts.settings.len();
        }
        assert_eq!(home.snapshot(), before, "{vendor:?}: reading a sheet wrote a byte, made a file or a folder, or took one away");
    }
}

#[test]
fn a_home_that_has_nothing_of_an_agent_gets_nothing_made_for_it_by_a_read() {
    for vendor in SEVEN {
        let home = TestHome::new("never-bare-read");
        let before = home.snapshot();
        assert_eq!(before.keys().collect::<Vec<_>>(), ["project"], "the home has the project folder and nothing else");
        let facts = home.facts(vendor);
        assert!(!facts.folder_exists, "{vendor:?}: its folder is not there, and the sheet says so");
        assert_eq!(home.snapshot(), before, "{vendor:?}: a read made a folder or a file where the agent has none");
    }
}

/// What the modules of the sheet may not call: a function that writes, makes, moves or takes away a file, or starts a program. The sheet
/// asks the Mac to open a file or a folder through `files::open`, which is not in these modules, and that is the only way out.
const WRITERS: &[&str] = &[
    "fs::write(",
    "File::create",
    "create_dir",
    "OpenOptions",
    "remove_file(",
    "remove_dir",
    "fs::rename(",
    "fs::copy(",
    "set_permissions(",
    ".set_len(",
    "write_all(",
    "hard_link(",
    "symlink(",
    "Command::new(",
    ".spawn(",
    "toml_edit",
    "to_writer(",
];

#[test]
fn the_modules_of_the_sheet_have_no_call_that_writes_makes_moves_or_starts() {
    let modules = [
        ("core/src/agent_sheet.rs", crate::testkit::tree::read("core/src/agent_sheet.rs")),
        ("core/src/vendors/settings_sheet.rs", include_str!("../vendors/settings_sheet.rs")),
    ];
    let mut found = String::new();
    for (path, text) in modules {
        for (number, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            for writer in WRITERS {
                if code.contains(writer) {
                    found.push_str(&format!("{path}:{}: {writer}: {}\n", number + 1, line.trim()));
                }
            }
        }
    }
    assert!(found.is_empty(), "the sheet only reads; these lines write, make, move or start:\n{found}");
}

/// Every sentence and word that the cards of the seven give the sheet, with the agent it is from.
fn words_of_the_cards() -> Vec<(VendorId, String)> {
    let mut all = Vec::new();
    for vendor in SEVEN {
        let sheet = vendor.spec().settings_sheet.expect("the agent has a sheet");
        let mut push = |text: &str| all.push((vendor, text.to_string()));
        push(sheet.door);
        for key in sheet.keys {
            push(key.label);
            push(key.about);
            // The words of a choice that the page writes are the card's words too, the ones that are only named included.
            for word in key.kind.words() {
                push(word.shown);
            }
        }
        for counted in sheet.counted {
            push(counted.one);
            push(counted.many);
        }
        for rule in sheet.rules {
            if let crate::vendors::settings_sheet::Rule::File { skip: Some(skip), .. } = rule {
                push(skip.why);
                if let Some(above) = skip.above {
                    push(above);
                }
            }
        }
    }
    all
}

#[test]
fn no_card_says_that_an_agent_that_runs_has_what_a_file_says() {
    let words = words_of_the_cards();
    assert!(words.len() > 60, "the cards were read: {}", words.len());
    for (vendor, text) in &words {
        let lower = text.to_lowercase();
        let tokens: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).collect();
        for claim in ["now", "already", "applied", "immediately", "instantly", "live", "running"] {
            assert!(!tokens.contains(&claim), "{vendor:?}: {text:?} says {claim:?}: the sheet says what a NEW Thread starts with, and a running agent has what it started with");
        }
        for claim in ["at once", "right away", "takes effect", "picks up", "reloads"] {
            assert!(!lower.contains(claim), "{vendor:?}: {text:?} says {claim:?}");
        }
    }
}

#[test]
fn no_card_words_a_way_to_ask_no_questions_or_to_change_a_setting() {
    for (vendor, text) in words_of_the_cards() {
        let lower = text.to_lowercase();
        for word in ["bypass", "dangerously", "yolo", "skip permissions", "skip-permissions", "set it", "change it", "turn it on", "turn it off", "click to", "toggle"] {
            assert!(!lower.contains(word), "{vendor:?}: {text:?} has {word:?}: the sheet shows what a file says and offers nothing to set");
        }
    }
}

/// A file of a test, which may name the writer to prove what it does.
fn is_test_file(path: &str) -> bool {
    path.contains("tests.rs") || path.contains("/tests/") || path.contains("/window_tests/") || path.contains("_tests/") || path.contains("_tests.rs")
}

#[test]
fn no_file_of_the_program_but_the_page_names_the_writer() {
    let src = crate::testkit::tree::root().join("src");
    let mut files = Vec::new();
    crate::testkit::rs_files::walk(&src, &mut files);
    let core = crate::testkit::tree::root().join("core/src");
    crate::testkit::rs_files::walk(&core, &mut files);
    assert!(files.len() > 500, "the walk of src finds the program's files; it found {}", files.len());
    let mut found = String::new();
    for file in files {
        let path = file.to_string_lossy().replace('\\', "/");
        // Mended to the new fact (`agent_page_starts`, his answer `d69_writes`): the page of one agent in Settings is the second door of the writer, for the four keys of Codex's file that
        // Cursio ever writes, by a press and an Undo (`settings_ui/agent_page/starts.rs`); `settings_ui/tests/agent_page_writes.rs` pins that file to those two calls and to Codex's keys.
        let own = ["core/src/agent_sheet.rs", "core/src/agent_sheet/write.rs", "src/settings_ui/agent_page/starts.rs"].iter().any(|own| path.ends_with(own));
        if !path.ends_with(".rs") || is_test_file(&path) || own || path.contains("core/src/agent_sheet/write/") {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        for (number, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if code.contains("agent_sheet::write") || (code.contains("agent_sheet::{") && code.contains("write")) {
                found.push_str(&format!("{}:{}: {}\n", path.rsplit("/src/").next().unwrap_or(&path), number + 1, line.trim()));
            }
        }
    }
    assert!(found.is_empty(), "the one writer of an agent's file is called from a press on a control of the sheet's page, and from nowhere else (a read, a command, a script step, an agent's tool):\n{found}");
}
