//! A first message that is too long to be typed into a fresh shell goes by a file, and the shell removes the file as it reads it (`fix201`: the brief of
//! moving in and the words of a New Task; a terminal that the shell has not taken over yet holds 1,024 bytes of what is typed, so a line over that never
//! started the agent).

use super::*;
use crate::testkit::scratch::Scratch;

#[test]
fn the_line_that_reads_a_file_names_it_twice_so_that_the_shell_removes_it_as_it_reads_it() {
    let plain = Path::new("/data/briefs/20261105T000000Z-moving-in-to-claude.md");
    assert_eq!(
        start_line_from_file("claude", plain, FileReader::Posix).as_deref(),
        Some("claude \"$(cat /data/briefs/20261105T000000Z-moving-in-to-claude.md; rm -f /data/briefs/20261105T000000Z-moving-in-to-claude.md)\"")
    );
    assert_eq!(
        start_line_from_file("opencode", Path::new("/a b/it's.md"), FileReader::Posix).as_deref(),
        Some("opencode --prompt \"$(cat '/a b/it'\\''s.md'; rm -f '/a b/it'\\''s.md')\"")
    );
    assert_eq!(start_line_from_file("gemini", Path::new("/x.md"), FileReader::Posix).as_deref(), Some("gemini -i \"$(cat /x.md; rm -f /x.md)\""));
    assert_eq!(
        start_line_from_file("/opt/bin/claude --model best", Path::new("/x.md"), FileReader::Posix).as_deref(),
        Some("/opt/bin/claude --model best \"$(cat /x.md; rm -f /x.md)\""),
        "the path's own name is read, as it is for a line typed whole"
    );
    // Mended to the new fact: Grok was in this list, for a card that said its first message is no word of its line; its help says `[PROMPT]`, the card says `Some("")` and the list of
    // programs reads the card, so it has a line like Claude Code's and hermes takes its place among the agents that have none.
    assert_eq!(start_line_from_file("grok", Path::new("/x.md"), FileReader::Posix).as_deref(), Some("grok \"$(cat /x.md; rm -f /x.md)\""));
    for command in ["hermes", "dsh", "", "   ", "cursio acp -- claude-agent-acp"] {
        assert_eq!(start_line_from_file(command, Path::new("/x.md"), FileReader::Posix), None, "{command:?}");
    }
}

#[test]
fn a_line_that_can_be_typed_is_typed_and_a_longer_one_goes_by_a_file() {
    let home = Scratch::new("first_message_limit");
    let dir = home.path().join("briefs");
    let most = format!("claude {}", "x".repeat(MOST_TYPED_LINE - "claude ".len()));
    assert_eq!(most.len(), MOST_TYPED_LINE);
    assert_eq!(typed_or_from_file("claude", most.clone(), "the words", "new task", &dir, 1, "zsh"), most, "a line of the most is typed as it is");
    assert!(!dir.exists(), "and nothing is written for it");

    let line = typed_or_from_file("claude", format!("{most}x"), "the words", "new task", &dir, 1, "zsh");
    assert!(line.starts_with("claude \"$(cat "), "one byte more goes by a file: {line}");
    let files: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().flatten().map(|entry| entry.path()).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(std::fs::read_to_string(&files[0]).unwrap(), "the words", "the file has the text, not the line that was too long");
    assert!(files[0].file_name().unwrap().to_string_lossy().ends_with("-new-task-to-claude.md"), "{files:?}");
}

#[test]
fn nothing_is_written_for_an_agent_with_no_first_message_or_in_a_folder_that_cannot_be_made() {
    let home = Scratch::new("first_message_none");
    let dir = home.path().join("briefs");
    // Mended to the new fact: this was Grok, which has a line that reads a file now (its card says `Some("")`); dsh has none.
    let long = format!("dsh {}", "x".repeat(2 * MOST_TYPED_LINE));
    assert_eq!(typed_or_from_file("dsh", long.clone(), "the words", "new task", &dir, 1, "zsh"), long, "no line could read it");
    assert!(!dir.exists(), "so no file is made for it");

    std::fs::write(home.create().join("in the way"), "a file where a folder should be").unwrap();
    let blocked = home.path().join("in the way").join("briefs");
    let typed = format!("claude {}", "x".repeat(2 * MOST_TYPED_LINE));
    assert_eq!(typed_or_from_file("claude", typed.clone(), "the words", "new task", &blocked, 1, "zsh"), typed, "a line that may arrive changed is better than no agent");
}

#[cfg(unix)]
#[test]
fn a_shell_that_reads_that_line_gets_the_text_whole_and_the_file_is_gone() {
    let home = Scratch::new("first_message_shell");
    let dir = home.path().join("a folder with spaces").join("briefs");
    // Line breaks, quotes and the signs that a shell makes much of: all of it arrives as it is.
    let text = "first line\nsecond 'quoted' \"double\" $HOME `tick` \\\\ line\n\n  indented last line";
    let file = save(&dir, "new task", "claude", text, 1_793_000_000).expect("a file");
    let line = start_line_from_file("claude", &file, FileReader::Posix).expect("a line");
    // `claude` takes its first message as its first word, so what follows the program is the word that the shell is given.
    let word = line.strip_prefix("claude ").expect("the word after the program");
    let out = std::process::Command::new("/bin/sh").arg("-c").arg(format!("printf %s {word}")).output().expect("sh runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout), text, "the shell gave the text whole");
    assert!(!file.exists(), "and it removed the file as it read it");
}
