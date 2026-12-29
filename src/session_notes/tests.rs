//! The file of notes: what a note is made of, that it survives the window, that a Computer's note is its own, that two windows keep
//! each other's notes, that a file it cannot read is kept, and that no code that talks to an agent can reach it.

use super::*;
use std::path::PathBuf;

/// A folder of this test alone.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-notes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_note_is_one_quiet_line_of_at_most_160_characters() {
    assert_eq!(clean("  check the\n\tmigration  first \r\n"), Some("check the migration first".to_string()));
    assert_eq!(clean("a\u{1b}[31mb\u{7}c"), Some("a [31mb c".to_string()), "a control character is a space, never kept");
    assert_eq!(clean(" \n\t "), None, "nothing is left of a note of blanks");
    assert_eq!(clean(""), None);
    let long = "word ".repeat(100);
    let cut = clean(&long).unwrap();
    assert!(cut.chars().count() <= MOST_CHARS, "{}", cut.chars().count());
    assert!(cut.ends_with("word"), "the cut leaves no trailing space: {cut:?}");
}

#[test]
fn a_cut_never_falls_inside_a_family_of_emoji_a_flag_or_a_letter_with_its_accents() {
    // The family is seven chars and one cluster; put it so that the cut lands in the middle of it.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    for lead in [MOST_CHARS - 6, MOST_CHARS - 3, MOST_CHARS - 1] {
        let text = format!("{}{family} after", "a".repeat(lead));
        let cut = clean(&text).unwrap();
        assert!(!cut.contains('\u{200d}') || cut.contains(family), "half a family was kept: {cut:?}");
        assert!(cut.chars().count() <= MOST_CHARS);
    }
    let flag = "\u{1f1e9}\u{1f1ea}";
    let text = format!("{}{flag}", "b".repeat(MOST_CHARS - 1));
    let cut = clean(&text).unwrap();
    assert!(!cut.contains('\u{1f1e9}'), "one letter of a flag was kept: {cut:?}");
    let accents = "e\u{301}\u{302}\u{303}\u{304}";
    let text = format!("{}{accents}", "c".repeat(MOST_CHARS - 2));
    let cut = clean(&text).unwrap();
    assert!(!cut.ends_with('e'), "a letter that lost its accents was kept: {cut:?}");
}

#[test]
fn a_note_is_written_read_changed_and_taken_away_and_stays_after_the_window_is_gone() {
    let dir = folder("roundtrip");
    let path = dir.join(FILE);
    let (notes, saved) = edit(&path, None, "claude:abc", Some("  the login bug  "), 1_000);
    saved.unwrap();
    assert_eq!(notes.unwrap().get(None, "claude:abc"), Some("the login bug"));
    // A window that opens later reads it from the file and from nowhere else.
    assert_eq!(load(&path).get(None, "claude:abc"), Some("the login bug"));
    let (_, saved) = edit(&path, None, "claude:abc", Some("the login bug, fixed"), 2_000);
    saved.unwrap();
    assert_eq!(load(&path).get(None, "claude:abc"), Some("the login bug, fixed"));
    assert_eq!(load(&path).len(), 1, "a changed note is not a second note");
    for gone in [None, Some(""), Some("   \n ")] {
        let (_, saved) = edit(&path, None, "claude:abc", Some("again"), 3_000);
        saved.unwrap();
        let (notes, saved) = edit(&path, None, "claude:abc", gone, 4_000);
        saved.unwrap();
        assert_eq!(notes.unwrap().get(None, "claude:abc"), None, "{gone:?} takes the note away");
        assert_eq!(load(&path).len(), 0);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_session_on_a_computer_has_a_note_of_its_own_in_this_file() {
    let dir = folder("machine");
    let path = dir.join(FILE);
    edit(&path, None, "codex:one", Some("here"), 1).1.unwrap();
    edit(&path, Some("studio"), "codex:one", Some("on the studio"), 2).1.unwrap();
    edit(&path, Some("mini"), "codex:one", Some("on a server"), 3).1.unwrap();
    let notes = load(&path);
    assert_eq!(notes.get(None, "codex:one"), Some("here"));
    assert_eq!(notes.get(Some("studio"), "codex:one"), Some("on the studio"));
    assert_eq!(notes.get(Some("mini"), "codex:one"), Some("on a server"));
    assert_eq!(notes.get(Some("other"), "codex:one"), None, "another computer with the same id shares nothing");
    // A computer with no name is no computer.
    assert_eq!(notes.get(Some("  "), "codex:one"), Some("here"));
    edit(&path, Some("studio"), "codex:one", None, 4).1.unwrap();
    let notes = load(&path);
    assert_eq!(notes.get(Some("studio"), "codex:one"), None);
    assert_eq!(notes.get(None, "codex:one"), Some("here"), "taking one away leaves the others");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn two_windows_that_write_notes_at_once_keep_every_note() {
    let dir = folder("two-windows");
    let path = dir.join(FILE);
    let windows: Vec<_> = ["a", "b"]
        .into_iter()
        .map(|window| {
            let path = path.clone();
            std::thread::spawn(move || {
                for n in 0..20u64 {
                    let (_, saved) = edit(&path, None, &format!("claude:{window}{n}"), Some(&format!("note {window}{n}")), 1_000 + n);
                    saved.unwrap();
                }
            })
        })
        .collect();
    for window in windows {
        window.join().unwrap();
    }
    let notes = load(&path);
    for window in ["a", "b"] {
        for n in 0..20 {
            assert_eq!(notes.get(None, &format!("claude:{window}{n}")), Some(format!("note {window}{n}").as_str()), "{window}{n} was erased");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_cannot_be_read_is_kept_beside_itself_before_a_note_is_written() {
    let dir = folder("unread");
    let path = dir.join(FILE);
    std::fs::write(&path, "{ this is what a hand left here").unwrap();
    assert_eq!(load(&path).len(), 0, "a file that is not read shows no notes");
    let (notes, saved) = edit(&path, None, "claude:x", Some("first note"), 1);
    saved.unwrap();
    assert_eq!(notes.unwrap().get(None, "claude:x"), Some("first note"));
    let kept = std::fs::read_to_string(dir.join(format!("{FILE}.bad"))).unwrap();
    assert_eq!(kept, "{ this is what a hand left here", "what was there is the person's and is kept");
    assert_eq!(load(&path).get(None, "claude:x"), Some("first note"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_not_text_or_is_too_big_shows_no_notes_and_is_kept_too() {
    let dir = folder("binary");
    let path = dir.join(FILE);
    std::fs::write(&path, [0xff, 0xfe, 0x00, 0x9f, 0x92, 0x96]).unwrap();
    assert_eq!(load(&path).len(), 0);
    edit(&path, None, "pi:1", Some("kept the bytes"), 1).1.unwrap();
    assert_eq!(std::fs::read(dir.join(format!("{FILE}.bad"))).unwrap(), vec![0xff, 0xfe, 0x00, 0x9f, 0x92, 0x96]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn the_file_is_the_persons_alone() {
    use std::os::unix::fs::PermissionsExt;
    let dir = folder("private");
    let path = dir.join(FILE);
    edit(&path, None, "omp:1", Some("private"), 1).1.unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "{mode:o}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_to_the_file_in_a_dotfiles_repository_stays_a_link() {
    let dir = folder("link");
    let target = dir.join("dotfiles-notes.json");
    let path = dir.join(FILE);
    std::fs::write(&target, "{}").unwrap();
    std::os::unix::fs::symlink(&target, &path).unwrap();
    edit(&path, None, "claude:l", Some("through the link"), 1).1.unwrap();
    assert!(std::fs::symlink_metadata(&path).unwrap().file_type().is_symlink(), "the link was replaced by a plain file");
    assert!(std::fs::read_to_string(&target).unwrap().contains("through the link"));
    assert_eq!(load(&path).get(None, "claude:l"), Some("through the link"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_oldest_notes_go_when_there_are_too_many() {
    let mut notes = Notes::default();
    for n in 0..(MOST as u64 + 5) {
        notes.apply(None, &format!("claude:{n}"), Some("x"), 10_000 + n);
    }
    assert_eq!(notes.len(), MOST);
    assert_eq!(notes.get(None, "claude:0"), None, "the first written is the first to go");
    assert_eq!(notes.get(None, "claude:4"), None);
    assert_eq!(notes.get(None, "claude:5"), Some("x"));
    assert_eq!(notes.get(None, &format!("claude:{}", MOST + 4)), Some("x"));
}

#[test]
fn a_hostile_file_never_panics_and_shows_what_it_can() {
    let dir = folder("hostile");
    let path = dir.join(FILE);
    for text in [
        "",
        "null",
        "[]",
        "{\"notes\": 3}",
        "{\"notes\": {\"claude:a\": 7}}",
        "{\"notes\": {\"claude:a\": {\"text\": 7}}}",
        "{\"notes\": {\"claude:a\": {\"text\": \"fine\"}}, \"later\": {\"a\": 1}}",
        "{\"notes\": {\"claude:a\": {\"text\": \"\"}}}",
    ] {
        std::fs::write(&path, text).unwrap();
        let notes = load(&path);
        let _ = notes.get(None, "claude:a");
    }
    std::fs::write(&path, "{\"notes\": {\"claude:a\": {\"text\": \"fine\"}}, \"later\": {\"a\": 1}}").unwrap();
    assert_eq!(load(&path).get(None, "claude:a"), Some("fine"), "a field that a newer build added is no reason to lose the notes");
    std::fs::write(&path, "{\"notes\": {\"claude:a\": {\"text\": \"\"}}}").unwrap();
    assert_eq!(load(&path).get(None, "claude:a"), None, "an empty note is none");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every `.rs` file under `dir`, as a path relative to `src`.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The note of a session is the person's own and is never told to an agent: not in a prompt, not through the tools that an agent is
/// given (`mcp`), not through its hooks, not in what the server tells a pane, not in what a hand-off carries. The store is read by the
/// window's own code (the Sessions panel, the one search, the palette) and by nothing that speaks to an agent. A new reader is a new
/// line of this list, which is the moment to ask who it would tell.
#[test]
fn no_code_that_talks_to_an_agent_reads_the_notes() {
    let src = crate::testkit::tree::root().join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    let core = crate::testkit::tree::root().join("core/src");
    sources(&core, &mut files);
    let name = |path: &Path| path.strip_prefix(&src).or_else(|_| path.strip_prefix(&core)).unwrap().to_string_lossy().replace('\\', "/");
    let readers: Vec<String> = files
        .iter()
        .filter(|path| {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            text.contains("session_notes::") || text.contains("session-notes.json") || text.contains("mod session_notes")
        })
        .map(|path| name(path))
        .filter(|name| !name.starts_with("session_notes"))
        .collect();
    // The window's own code, and the one file that says there is such a module.
    let allowed = |name: &str| {
        name == "main.rs"
            || name == "workspace/goto.rs"
            || name == "workspace/palette.rs"
            || name == "workspace/actions.rs"
            || name.starts_with("workspace/card/")
            || name.starts_with("workspace/card.rs")
    };
    let strangers: Vec<&String> = readers.iter().filter(|name| !allowed(name)).collect();
    assert!(strangers.is_empty(), "these files read the session notes and are not the window's own code: {strangers:?}");
    // And the places where an agent is spoken to, one by one, whether or not they mention the store today.
    let toward_agents = [
        "acp/",
        "acp.rs",
        "mcp/",
        "mcp.rs",
        "hooks/",
        "hooks.rs",
        "server.rs",
        "server_power.rs",
        "vendors/",
        "chat.rs",
        "chat_msgs.rs",
        "chat_tools.rs",
        "tsp.rs",
        "workspace/handoff",
        "handoff",
        "prompts",
        "agent_start",
        "worktree",
    ];
    for name in &readers {
        assert!(!toward_agents.iter().any(|prefix| name.starts_with(prefix)), "{name} talks to an agent and must not read the notes");
    }
    // The module itself says nothing of an agent either: it takes a key and a text, and gives a text back.
    let own = std::fs::read_to_string(src.join("session_notes.rs")).unwrap();
    let before_tests = own.split("#[cfg(test)]").next().unwrap();
    for word in ["acp", "mcp", "hooks", "prompt"] {
        assert!(!before_tests.contains(&format!("crate::{word}")), "session_notes.rs reaches for {word}");
    }
}
