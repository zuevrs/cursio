//! The colour that a person gave each project is kept in the layout (`build100_g3`, t3, `workspace/project_colour.rs`): written as the project's
//! folder and the colour's word, none written when none was given, read as none from every layout that was written before the colours, the colour
//! of a copy of a project is the project's own, and a key that cannot be read costs the colours and nothing else of the layout.

use super::*;
use restore_state_tests::HISTORY;
use std::path::Path;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-colour-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // The folder as the disk spells it (a Mac's temporary folder is a link): `migrate_projects` reads a project by its real folder.
    crate::os_fs::canonical(&dir).unwrap()
}

/// `text` as the layout file of a folder of its own, loaded the way the window loads it.
fn load(name: &str, text: &str) -> State {
    let path = folder(name).join("state.json");
    std::fs::write(&path, text).unwrap();
    State::load_from(&path)
}

#[test]
fn a_layout_from_before_the_colours_reads_with_none_given() {
    let old = include_str!("fixtures/state_85c60ca7.json");
    assert!(!old.contains("project_colours"), "the fixture is a layout of before the colours");
    assert!(load("old-85c60ca7", old).project_colours.is_empty());
    for (commit, text) in HISTORY {
        assert!(!text.contains("project_colours"), "{commit} is a layout of before the colours");
        let state = load(&format!("old-{commit}"), text);
        assert!(state.project_colours.is_empty(), "{commit}: {:?}", state.project_colours);
    }
}

#[test]
fn a_colour_is_written_as_the_folder_and_the_word_in_order_and_a_layout_with_none_writes_no_key() {
    let coloured = State {
        project_colours: [("/Users/me/code/other".to_string(), "blue".to_string()), ("/Users/me/code/app".to_string(), "teal".to_string())].into(),
        ..State::default()
    };
    let text = serde_json::to_string(&coloured).unwrap();
    assert!(text.contains(r#""project_colours":{"/Users/me/code/app":"teal","/Users/me/code/other":"blue"}"#), "{text}");
    assert_eq!(serde_json::from_str::<State>(&text).unwrap().project_colours, coloured.project_colours);
    assert!(!serde_json::to_string(&State::default()).unwrap().contains("project_colours"), "none given: no key, the file of before");
    assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().project_colours.is_empty());
}

#[test]
fn a_colour_survives_a_save_and_a_load_and_is_kept_without_a_tab_of_the_project() {
    let dir = folder("round-trip");
    let (app, other) = (dir.join("app"), dir.join("other"));
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let path = dir.join("state.json");
    let colours: std::collections::BTreeMap<String, String> =
        [(app.to_string_lossy().into_owned(), "red".to_string()), (other.to_string_lossy().into_owned(), "pink".to_string())].into();
    State { project_colours: colours.clone(), ..State::default() }.save_to(&path).unwrap();
    assert_eq!(State::load_from(&path).project_colours, colours, "no tab of either project is in the layout: the colour is the folder's");
}

#[test]
fn a_colour_that_was_given_in_a_copy_of_a_project_is_the_colour_of_the_project() {
    let tmp = std::env::temp_dir().join(format!("cursio-colour-copy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let repo = tmp.join("app");
    let live_copy = tmp.join("custom-wt/feat-a");
    std::fs::create_dir_all(repo.join(".git/worktrees/feat-a")).unwrap();
    std::fs::create_dir_all(&live_copy).unwrap();
    std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(live_copy.join(".git"), format!("gitdir: {}\n", repo.join(".git/worktrees/feat-a").display())).unwrap();
    std::fs::write(repo.join(".git/worktrees/feat-a/commondir"), "../..\n").unwrap();
    std::fs::write(repo.join(".git/worktrees/feat-a/HEAD"), "ref: refs/heads/feat-a\n").unwrap();
    let home = tmp.join("home");
    std::fs::create_dir_all(&home).unwrap();

    // The colour of the copy, and the colour of the project itself: the project has ONE, and it is the first of the two in the order of the folders.
    let mut state = State {
        project_colours: [(live_copy.to_string_lossy().into_owned(), "green".to_string()), (repo.to_string_lossy().into_owned(), "purple".to_string())].into(),
        ..State::default()
    };
    state.migrate_projects(Some(&home));
    assert_eq!(state.project_colours.len(), 1, "{:?}", state.project_colours);
    let (root, word) = state.project_colours.iter().next().unwrap();
    assert!(crate::projects::same_folder(Path::new(root), &repo), "{root}");
    assert!(["green", "purple"].contains(&word.as_str()), "{word}");
}

#[test]
fn colours_that_cannot_be_read_cost_the_colours_and_nothing_else() {
    // A newer build, or a hand, wrote another shape where the map is: the key is left out and the rest of the layout stays.
    for (name, bad) in [("a list", r#"["teal", "red"]"#), ("numbers", r#"{"/p": 5}"#), ("a word", r#""teal""#), ("a number", "7"), ("null", "null")] {
        let text = format!(r#"{{"server_id":7,"active":0,"tabs":[],"font_size":15.0,"project_colours":{bad}}}"#);
        let state = load(&format!("bad-{}", name.replace(' ', "-")), &text);
        assert!(state.project_colours.is_empty(), "{name}: {:?}", state.project_colours);
        assert_eq!(state.font_size, Some(15.0), "{name}: the rest of the layout is kept");
    }
}

#[test]
fn colours_with_hostile_folders_and_words_are_kept_as_written_and_nothing_breaks() {
    // Not folders that exist, and not words that this build knows: whatever text was written is read back whole (what is drawn is the window's to say).
    let hostile: std::collections::BTreeMap<String, String> = [
        (String::new(), "red".to_string()),
        ("/".to_string(), String::new()),
        ("relative/path".to_string(), "teal".to_string()),
        ("/with space/and\ttab".to_string(), "pink\n".to_string()),
        ("/emoji/\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}".to_string(), "\u{1F1F7}\u{1F1FA}".to_string()),
        ("/quote\"/back\\slash".to_string(), "\u{5D3}\u{5D5}\u{5D7}".to_string()),
        (format!("/{}", "long/".repeat(2_000)), "x".repeat(10_000)),
    ]
    .into();
    let text = serde_json::to_string(&State { project_colours: hostile.clone(), ..State::default() }).unwrap();
    assert_eq!(serde_json::from_str::<State>(&text).unwrap().project_colours, hostile);
}
