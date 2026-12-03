//! The key `thread_background` when it names a scene that a plugin gives (b2695): a key written as one (`plugin-id/scene-id`) is read as it stands, WHETHER OR NOT any plugin gives it, and is
//! kept in the file as it was written, so that turning a plugin off does not lose the person's choice; any other word is still a fault of that key alone.
use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{Pick, apply};

/// `text` as the config file of a folder of its own, read the way the window reads it.
fn load(name: &str, text: &str) -> (Config, Option<String>) {
    let dir = kit::folder(name);
    let path = dir.join("config.toml");
    std::fs::write(&path, text).unwrap();
    let read = Config::load_from(&path);
    let _ = std::fs::remove_dir_all(&dir);
    read
}

#[test]
fn a_scenes_key_is_read_as_it_stands_whether_or_not_a_plugin_gives_it() {
    for key in ["forest/dawn", "a/b", "my-plugin_2/dusk-3", "0x/9", "forest/aurora"] {
        let read = Config::parse(&format!("thread_background = \"{key}\"")).unwrap_or_else(|why| panic!("{key}: {why}"));
        assert_eq!(read.thread_background, ThreadBackground::Scene(key.to_string()), "{key}");
        assert_eq!(read.thread_background.word(), key, "the word that is written is the word that is read");
        assert_eq!(ThreadBackground::from_word(key), Some(read.thread_background.clone()), "{key}");
    }
    // The two words are still the two, a word of a picture that went is the field, and a scene that wears the name of one of them is a scene, with its plugin before the slash.
    assert_eq!(ThreadBackground::from_word("off"), Some(ThreadBackground::Off));
    assert_eq!(ThreadBackground::from_word("aurora"), Some(ThreadBackground::Glyphs), "MENDED to the new fact (rule 8): the word alone is read as the field");
    assert_eq!(ThreadBackground::from_word("forest/aurora"), Some(ThreadBackground::Scene("forest/aurora".to_string())));
    // A key that is the longest the ids allow on both sides is read; one letter more on either side is not.
    let (plugin, scene) = ("p".repeat(40), "s".repeat(40));
    assert!(ThreadBackground::from_word(&format!("{plugin}/{scene}")).is_some());
    assert!(ThreadBackground::from_word(&format!("{plugin}p/{scene}")).is_none() && ThreadBackground::from_word(&format!("{plugin}/{scene}s")).is_none());
}

#[test]
fn a_scenes_key_stays_in_the_file_as_written_when_something_else_is_changed_and_when_it_is_picked_again() {
    let start = "thread_background = \"forest/dawn\"\nglass = true\n";
    let (config, problem) = load("thread-background-scene-kept", start);
    assert_eq!(problem, None, "a key that no plugin gives is no mistake of the file: nothing is left out and nothing is told");
    assert_eq!(config.thread_background, ThreadBackground::Scene("forest/dawn".to_string()));

    // Another setting is changed: the key's line is as it was.
    let written = apply(start, &Pick::FileIcons(FileIcons::Colour).changes()).unwrap();
    assert_eq!(written.lines().filter(|line| *line == "thread_background = \"forest/dawn\"").count(), 1, "{written}");
    assert_eq!(Config::parse(&written).unwrap().thread_background, ThreadBackground::Scene("forest/dawn".to_string()), "{written}");

    // The key is picked: one line at the top, the key itself, and it reads back.
    let key = ThreadBackground::Scene("forest/dawn".to_string());
    let pick = Pick::ThreadBackground(key.clone());
    for from in [TEMPLATE, "", "thread_background = \"off\"\n"] {
        let written = apply(from, &pick.changes()).unwrap();
        assert_eq!(Config::parse(&written).unwrap().thread_background, key, "{written}");
        assert_eq!(written.lines().filter(|line| line.starts_with("thread_background")).count(), 1, "{written}");
        assert!(written.lines().take_while(|line| !line.starts_with('[')).any(|line| line == "thread_background = \"forest/dawn\""), "{written}");
    }
    // And one of the two picked over a scene's key takes the key out for good: it is the person's own choice.
    let back = apply(start, &Pick::ThreadBackground(ThreadBackground::Off).changes()).unwrap();
    assert_eq!(Config::parse(&back).unwrap().thread_background, ThreadBackground::Off, "{back}");
    assert!(!back.contains("forest/dawn"), "{back}");
}

#[test]
fn a_word_that_is_neither_one_of_the_two_nor_written_as_a_scenes_key_costs_that_key_and_not_the_file() {
    let bad = [
        "matrix", "plain", "Aurora", "forest/", "/dawn", "/", "forest//dawn", "forest/dawn/x", "Forest/dawn", "forest/Dawn", "forest/da wn", "forest /dawn", " forest/dawn", "forest/dawn ",
        "-forest/dawn", "forest/-dawn", "_forest/dawn", "forest\\dawn", "../x/dawn", "forest/../dawn", "forest/dawn.png", "forest/dawn\u{200b}", "",
    ];
    for word in bad {
        // The word is what the string says, so a backslash of it is written as TOML writes one (an escape that TOML does not know would be the whole file's fault, not the key's).
        let written = word.replace('\\', "\\\\");
        assert!(Config::parse(&format!("thread_background = \"{written}\"")).is_err(), "{word:?} is refused by the strict reader");
        let (config, problem) = load("thread-background-scene-bad", &format!("tabs = \"vertical\"\nthread_background = \"{written}\"\nglass = true\n"));
        let problem = problem.unwrap_or_else(|| panic!("{word:?}: the mistake is told"));
        assert!(problem.contains("thread_background") && problem.contains("line 2"), "{word:?}: the line says which key and where: {problem}");
        assert!(problem.contains("plugin-id/scene-id"), "{word:?}: and how a scene's key is written: {problem}");
        assert_eq!(config.thread_background, ThreadBackground::Glyphs, "{word:?}: the key that is wrong has its default");
        assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "{word:?}: the rest of the file is used: {problem}");
    }
    // A longer id than a plugin may have is not a key either, and neither is a number or a switch.
    assert!(Config::parse(&format!("thread_background = \"{}/dawn\"", "p".repeat(41))).is_err());
    assert!(Config::parse("thread_background = 3").is_err() && Config::parse("thread_background = true").is_err());
}
