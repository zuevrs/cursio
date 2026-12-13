//! The brief that the person's own agent is given, and the line that starts the agent with it: what it holds, that it is one line for each key and
//! never a line a person's text could break, that it stays short however many keys a file has, and which agents it can start.

use super::*;
use crate::import::keys::{KeyPlan, KeyRead};
use crate::import::KeySource;
use crate::testkit::scratch::Scratch;
use std::path::PathBuf;

fn block(source: KeySource, plans: Vec<KeyPlan>) -> Block {
    Block { source, path: PathBuf::from("/Users/me/.tmux.conf"), read: Ok(KeyRead { plans, ..KeyRead::default() }) }
}

fn tmux_block() -> Block {
    block(
        KeySource::Tmux,
        vec![
            KeyPlan::mapped("C-a c", "new-window", "new-tab", "prefix c".to_string()),
            KeyPlan::mapped("M-Left", "previous-window", "previous-tab", "alt-left".to_string()),
            KeyPlan::left("C-a r", "source-file ~/.tmux.conf", "Cursio has no command for it"),
        ],
    )
}

fn choice(title: &str) -> AgentChoice {
    AgentChoice { title: title.to_string(), command: title.to_lowercase() }
}

#[test]
fn the_brief_holds_the_config_the_ready_lines_and_what_has_no_command() {
    let text = brief(&[tmux_block()], Path::new("/Users/me/.config/cursio/config.toml"), None);
    // Mended to the new fact: the file is called the settings file in every sentence that names it.
    assert!(text.contains("Cursio's settings file: /Users/me/.config/cursio/config.toml"), "{text}");
    assert!(text.contains("From tmux (/Users/me/.tmux.conf):"), "{text}");
    assert!(text.contains("  C-a c | new-window | new-tab | prefix c\n"), "{text}");
    assert!(text.contains("  M-Left | previous-window | previous-tab | alt-left\n"), "{text}");
    assert!(text.contains("  C-a r | source-file ~/.tmux.conf | Cursio has no command for it\n"), "a key with no command is listed with why: {text}");
    assert!(text.contains("It has no keymap_prefix yet."), "{text}");
}

#[test]
fn the_brief_asks_for_only_lines_of_keys_the_file_shown_first_and_what_was_left_out() {
    let text = brief(&[tmux_block()], Path::new("/c/config.toml"), None);
    assert!(text.contains("Write only lines of the [keys] table"), "{text}");
    assert!(text.contains("Change nothing else in the file"), "{text}");
    assert!(text.contains("Show me the whole file as it would be before you save it, and wait for my answer"), "{text}");
    assert!(text.contains("tell me which keys you left out, and why"), "{text}");
    assert!(text.contains("Keep every line that is there"), "what a person set is theirs: {text}");
}

#[test]
fn a_prefix_the_config_has_is_told_and_one_that_cursio_cannot_have_says_why() {
    let text = brief(&[tmux_block()], Path::new("/c/config.toml"), Some("ctrl-b"));
    assert!(text.contains("It sets keymap_prefix = \"ctrl-b\" already"), "{text}");
    let read = KeyRead {
        prefix: Some(crate::import::PrefixPlan {
            found: crate::import::keys::Theirs::new("C-Space", "the prefix"),
            word: None,
            why: Some("It is a key that Cursio cannot have".to_string()),
        }),
        ..KeyRead::default()
    };
    let text = brief(&[Block { source: KeySource::Tmux, path: PathBuf::from("/t"), read: Ok(read) }], Path::new("/c/config.toml"), None);
    assert!(text.contains("Its prefix key is C-Space, which Cursio cannot have as a prefix: It is a key that Cursio cannot have"), "{text}");
    let with = brief(&[tmux_block()], Path::new("/c/config.toml"), None);
    assert!(!with.contains("Its prefix key"), "a file with no prefix says nothing of one: {with}");
}

#[test]
fn a_file_that_cannot_be_read_and_a_file_with_no_keys_are_told() {
    let gone = Block { source: KeySource::Kitty, path: PathBuf::from("/Users/me/.config/kitty/kitty.conf"), read: Err("cannot read it: no such file".to_string()) };
    let empty = block(KeySource::Zellij, Vec::new());
    let text = brief(&[gone, empty], Path::new("/c/config.toml"), None);
    assert!(text.contains("From kitty (/Users/me/.config/kitty/kitty.conf):\nThis file could not be read: cannot read it: no such file"), "{text}");
    assert!(text.contains("It has no keys that Cursio can read."), "{text}");
}

#[test]
fn text_of_a_person_cannot_break_a_line_of_the_brief() {
    // The reader cuts what it shows to one line already; the brief makes the path and the problems one line too.
    let blocks = [block(
        KeySource::Tmux,
        vec![
            KeyPlan::mapped("C-a\nc\u{7}", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466} new\nwindow", "new-tab", "prefix c".to_string()),
            KeyPlan::left("\u{5E9}\u{5DC}\u{5D5}\u{5DD}", "e\u{301}", "Cursio has no command for it\nreally"),
        ],
    )];
    let text = brief(&blocks, Path::new("/tmp/a\nb/config.toml"), Some("ctrl\na"));
    // Mended to the new fact: the file is called the settings file in every sentence that names it.
    assert!(text.contains("Cursio's settings file: /tmp/a b/config.toml\n"), "{text}");
    assert!(text.contains("keymap_prefix = \"ctrl a\" already"), "{text}");
    assert!(text.contains("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466} new window"), "a family of emoji is whole: {text}");
    assert!(text.contains("Cursio has no command for it really"), "{text}");
    assert!(text.chars().all(|ch| !ch.is_control() || ch == '\n'), "no control character but the line ends: {text}");
    assert!(text.lines().filter(|line| line.starts_with("  ")).all(|row| row.matches(" | ").count() >= 2), "each row is one line with its columns: {text}");
}

#[test]
fn a_file_with_hundreds_of_keys_makes_a_short_brief_and_the_rest_is_counted() {
    let mut plans: Vec<KeyPlan> = (0..300).map(|number| KeyPlan::mapped(&format!("key{number}"), "does a thing", "new-tab", format!("cmd-{number}"))).collect();
    plans.extend((0..200).map(|number| KeyPlan::left(&format!("other{number}"), "does another", "Cursio has no command for it")));
    let blocks: Vec<Block> = (0..3).map(|_| block(KeySource::Tmux, plans.clone())).collect();
    let text = brief(&blocks, Path::new("/c/config.toml"), None);
    let rows = text.lines().filter(|line| line.starts_with("  ")).count();
    assert_eq!(rows, MOST_ROWS, "the tables hold no more rows than that, however many files there are");
    assert!(text.contains(&format!("{} more keys are in the files above", 1500 - MOST_ROWS)), "{}", &text[text.len() - 600..]);
    assert!(text.len() < 40_000, "{} bytes", text.len());
}

#[test]
fn an_agent_with_its_own_screen_is_started_with_the_brief_as_its_first_message() {
    assert_eq!(start_line("claude", "do it").as_deref(), Some("claude 'do it'"));
    assert_eq!(start_line("codex", "x").as_deref(), Some("codex x"), "a plain word needs no quotes");
    assert_eq!(start_line("opencode", "x").as_deref(), Some("opencode --prompt x"));
    assert_eq!(start_line("gemini", "x").as_deref(), Some("gemini -i x"));
    assert_eq!(start_line("/opt/bin/claude --model best", "a'b").as_deref(), Some("/opt/bin/claude --model best 'a'\\''b'"), "the path's own name is read, and a quote is closed round");
    assert_eq!(start_line("cursor-agent", "x").as_deref(), Some("cursor-agent x"));
    // The words of a card that says them: Grok takes its first message as a plain word, Devin after two dashes and Antigravity after `-i`.
    assert_eq!(start_line("grok", "x").as_deref(), Some("grok x"));
    assert_eq!(start_line("devin", "x").as_deref(), Some("devin -- x"));
    assert_eq!(start_line("agy", "x").as_deref(), Some("agy -i x"));
}

#[test]
fn an_agent_that_takes_no_first_message_and_a_chat_are_not_started() {
    // Mended to the new fact: Grok was in this list, for a card that said its first message is no word of its line; hermes is one that has none.
    for command in ["hermes", "dsh", "aider", "", "   ", "cursio acp -- claude-agent-acp", "FOO=1"] {
        assert_eq!(start_line(command, "x"), None, "{command:?}");
        assert!(!takes_a_brief(command), "{command:?}");
    }
    assert!(takes_a_brief("claude"));
    assert!(takes_a_brief("FOO=1 claude"), "a variable in front of the program is not the program");
}

#[test]
fn a_short_brief_is_typed_as_it_is_and_the_brief_of_the_dialog_goes_by_a_file() {
    // What is short enough to be typed (`handoff::MOST_TYPED_LINE`) is typed as it was before, several lines or not, and writes nothing.
    let nowhere = Path::new("/nowhere/briefs");
    let nearly = "x".repeat(900);
    for short in ["do it", "two\nlines", nearly.as_str()] {
        assert_eq!(line_for("claude", short, nowhere, 1, "zsh"), start_line("claude", short), "{short:?}");
    }
    let text = brief(&[tmux_block()], Path::new("/Users/me/.config/cursio/config.toml"), None);
    let typed = start_line("claude", &text).expect("a line");
    assert!(typed.len() > crate::handoff::MOST_TYPED_LINE, "the brief of the dialog is too long to be typed: {} bytes", typed.len());
}

#[cfg(unix)]
#[test]
fn a_long_brief_is_written_whole_where_only_its_owner_reads_it_and_the_line_reads_and_removes_that_file() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let home = Scratch::new("keys_brief_file");
    let briefs = home.path().join("briefs");
    let text = brief(&[tmux_block()], Path::new("/Users/me/.config/cursio/config.toml"), None);
    let line = line_for("claude", &text, &briefs, 1_793_000_000, "zsh").expect("a line");
    let files: Vec<PathBuf> = std::fs::read_dir(&briefs).unwrap().flatten().map(|entry| entry.path()).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(std::fs::read_to_string(&files[0]).unwrap(), text, "the agent is given the brief whole, as the dialog showed it");
    assert!(files[0].file_name().unwrap().to_string_lossy().ends_with("-moving-in-to-claude.md"), "{files:?}");
    assert_eq!(std::fs::metadata(&files[0]).unwrap().permissions().mode() & 0o777, 0o600, "what the keys are is the person's own");
    assert_eq!(line, crate::handoff::start_line_from_file("claude", &files[0], crate::handoff::FileReader::Posix).unwrap());
    assert!(line.contains("rm -f"), "the line removes the file as it reads it: {line}");
    assert!(line.len() < 512 && !line.contains('\n'), "the line that is typed is one short line however long the brief is: {} bytes of {}", line.len(), text.len());
    assert!(!line.contains("keymap_prefix"), "none of the brief is typed: {line}");
}

#[test]
fn a_short_brief_makes_no_file_and_a_folder_that_cannot_be_made_leaves_the_brief_typed_whole() {
    let home = Scratch::new("keys_brief_none");
    let briefs = home.path().join("briefs");
    assert_eq!(line_for("claude", "do it", &briefs, 1, "zsh").as_deref(), Some("claude 'do it'"));
    assert!(!briefs.exists(), "a line that is typed as it is writes nothing");

    let long = "keep every line that is there. ".repeat(40);
    std::fs::write(home.create().join("in the way"), "a file where a folder should be").unwrap();
    let blocked = home.path().join("in the way").join("briefs");
    assert_eq!(line_for("claude", &long, &blocked, 1, "zsh"), start_line("claude", &long), "a line that may arrive changed is better than no agent");
    assert_eq!(line_for("dsh", &long, &briefs, 1, "zsh"), None, "an agent that takes no first message is not started");
    assert!(!briefs.exists());
}

#[test]
fn the_agent_used_last_comes_first_and_the_others_keep_their_places() {
    let agents = || vec![choice("Claude Code"), choice("Codex"), choice("Gemini CLI")];
    let titles = |list: Vec<AgentChoice>| list.into_iter().map(|agent| agent.title).collect::<Vec<_>>();
    assert_eq!(titles(last_used_first(agents(), &["codex".to_string()])), ["Codex", "Claude Code", "Gemini CLI"]);
    assert_eq!(titles(last_used_first(agents(), &["gemini-cli".to_string(), "codex".to_string()])), ["Gemini CLI", "Codex", "Claude Code"]);
    assert_eq!(titles(last_used_first(agents(), &[])), ["Claude Code", "Codex", "Gemini CLI"], "nothing used: the order of the list");
    assert_eq!(titles(last_used_first(agents(), &["gone-agent".to_string()])), ["Claude Code", "Codex", "Gemini CLI"], "an agent that is not here is ignored");
    assert!(last_used_first(Vec::new(), &["codex".to_string()]).is_empty());
}
