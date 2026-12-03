//! The key `thread_background` (`design30_thread_glyph_field`): what an empty file says, what the file's two words give, that the words of the three pictures that went are read as the field,
//! that a wrong word costs the key and not the file, the line of the template where a person finds it, the row of `docs/REFERENCE.md` that tells it and what the settings write for it.
use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{Change, Pick, Setting, apply};
use crate::testkit::small::template_line;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// `text` as the config file of a folder of its own, read the way the window reads it.
fn load(name: &str, text: &str) -> (Config, Option<String>) {
    let dir = kit::folder(name);
    let path = dir.join("config.toml");
    std::fs::write(&path, text).unwrap();
    let read = Config::load_from(&path);
    let _ = std::fs::remove_dir_all(&dir);
    read
}

/// The two words, in the order of the list that the row of Settings is made from (`chat_ui::backdrops::LIST`, whose own test holds it to this).
const WORDS: [(&str, ThreadBackground); 2] = [("glyphs", ThreadBackground::Glyphs), ("off", ThreadBackground::Off)];

/// The words of the three small pictures that the window used to draw itself, which a file written before they went may still say.
const WENT: [&str; 3] = ["aurora", "dots", "dusk"];

#[test]
fn the_field_is_there_until_the_person_says_another_word_and_the_two_words_are_read() {
    use ThreadBackground::*;
    assert_eq!(Config::default().thread_background, Glyphs);
    assert_eq!(Config::parse("").unwrap().thread_background, Glyphs, "an old file that says nothing has the field, as every new one does");
    for (word, want) in WORDS {
        assert_eq!(Config::parse(&format!("thread_background = \"{word}\"")).unwrap().thread_background, want, "{word}");
        assert_eq!(want.word(), word, "the word that is written is the word that is read");
    }
    // MENDED to the new fact (rule 8): the three words after `off` went with their pictures, and a word that is none of the two is still refused.
    assert!(Config::parse("thread_background = \"matrix\"").is_err(), "a word that is none of the two is refused by the strict reader");
    assert!(Config::parse("thread_background = \"plain\"").is_err(), "`Plain` is the name of the row, the word of the file is `off`");
    assert!(Config::parse("thread_background = false").is_err(), "a switch is not one of the two");
    assert_eq!(Config::parse(&template_line("thread_background")).unwrap().thread_background, Glyphs, "the template's line is the default");
    let first_table = TEMPLATE.lines().position(|line| line.starts_with("# [")).unwrap();
    let at = TEMPLATE.lines().position(|line| line.starts_with("# thread_background = ")).unwrap();
    assert!(at < first_table, "the key stands before the first table of the template");
}

#[test]
fn the_words_of_the_pictures_that_went_are_read_as_the_field_and_no_fault_is_told() {
    for word in WENT {
        assert_eq!(Config::parse(&format!("thread_background = \"{word}\"")).unwrap().thread_background, ThreadBackground::Glyphs, "{word}: the strict reader reads the field");
        let (config, problem) = load(&format!("thread-background-went-{word}"), &format!("tabs = \"vertical\"\nthread_background = \"{word}\"\n"));
        assert_eq!(config.thread_background, ThreadBackground::Glyphs, "{word}: the field of letters");
        assert_eq!(config.tabs, TabsLayout::Vertical, "{word}: the rest of the file is used");
        assert_eq!(problem, None, "{word}: a file written before the picture went has no fault");
        assert_eq!(ThreadBackground::from_word(word), Some(ThreadBackground::Glyphs), "{word}");
    }
    assert_eq!(ThreadBackground::from_word("plasma"), None, "a word that never was one is still no word");
}

#[test]
fn a_wrong_word_for_thread_background_costs_that_key_and_not_the_file() {
    let (config, problem) = load("thread-background-bad-word", "tabs = \"vertical\"\nthread_background = \"matrix\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("thread_background") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert_eq!(config.thread_background, ThreadBackground::Glyphs, "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_thread_background_writes_one_key_at_the_top_whatever_the_file_has() {
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for (_, setting) in WORDS {
        let pick = Pick::ThreadBackground(setting.clone());
        assert_eq!(pick.changes(), [Change::Set { table: "", key: "thread_background", value: Setting::Text(setting.word().to_string()) }]);
        for start in [TEMPLATE, own_agents, ""] {
            let written = apply(start, &pick.changes()).unwrap();
            let config = Config::parse(&written).unwrap();
            assert_eq!(config.thread_background, setting, "{written}");
            let line = format!("thread_background = \"{}\"", setting.word());
            assert!(written.lines().take_while(|line| !line.starts_with('[')).any(|found| found == line), "{written}");
            assert_eq!(written.lines().filter(|found| found.starts_with("thread_background")).count(), 1, "{written}");
            assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{written}");
        }
    }
}

#[test]
fn the_reference_tells_thread_background() {
    let start = "| `thread_background` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for thread_background");
    for word in [
        "`\"glyphs\"`",
        "`off`",
        "`aurora`",
        "`dots`",
        "`dusk`",
        "`Thread background`",
        "empty Thread",
        "behind the whole Thread",
        "This project",
        "first message",
        "400 ms",
        "300 points",
        "20 seconds",
        "`agent_icons`",
        "reduced motion",
        "none of these",
        // b2695: a plugin's scene is named by its key and kept in the file while the plugin is off.
        "`plugin-id/scene-id`",
        "`[[backgrounds]]`",
        "while its plugin is off",
    ] {
        assert!(row.contains(word), "the row of thread_background does not say {word}: {row}");
    }
}
