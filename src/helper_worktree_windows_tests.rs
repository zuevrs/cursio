//! A helper that is started on Windows: the words that Windows keeps for a device name no helper, and a start line that is typed there (a program with the
//! drive of its path and the ending that makes it a program, quoted where the path has a blank) names the agent and asks for the power that the same line
//! does on a Unix.

use super::*;

/// A word that a person or an agent gave as the name of a helper, and that Windows keeps for a device (`con`, `nul`, `com1`), is no name: a folder of that
/// name cannot be made there. The name is then the next one that is given, or `helper`, and is always one that the backend takes.
#[test]
fn a_word_that_windows_keeps_for_a_device_names_no_helper() {
    for word in ["con", "NUL", "aux", "Prn", "com1", "LPT9", "con.txt", "nul.tar.gz"] {
        let base = Called { name: Some(word), ..Called::default() }.base();
        assert!(worktree::tidy_name(&base).is_ok(), "{word:?} made {base:?}");
        let stem = base.split('.').next().unwrap_or(&base).to_ascii_lowercase();
        assert!(!["con", "nul", "aux", "prn", "com1", "lpt9"].contains(&stem.as_str()), "{word:?} made {base:?}");
    }
    assert_eq!(Called { name: Some("con"), task: Some("write the docs"), ..Called::default() }.base(), "write-the-docs", "the next word that is given names it");
    assert_eq!(Called { name: Some("nul"), ..Called::default() }.base(), UNNAMED, "and when there is none, nothing does");
}

/// The agent that a line names is the one of its card, whether the program is a bare name with the ending of a program, or a path with a drive in quotes (where a `\`
/// stands for itself).
#[test]
fn a_program_that_is_spelled_as_windows_spells_it_is_the_agent_it_names() {
    for (line, word) in [
        ("claude.exe --model opus", Some("claude")),
        (r#""C:\Users\me\.local\bin\claude.exe" --model opus"#, Some("claude")),
        (r#""C:\Program Files\nodejs\npx.cmd" -y @agentclientprotocol/claude-agent-acp"#, Some("claude")),
        ("codex.cmd --full-auto", Some("codex")),
        ("cursor-agent.cmd --force", Some("cursor")),
        (r#""C:\work\bin\Codex.EXE" --full-auto"#, Some("codex")),
    ] {
        assert_eq!(agent_word(line).as_deref(), word, "{line:?}");
    }
}

/// The power of a line is what its card and its words say, however the program is spelled.
#[test]
fn a_start_line_that_is_typed_as_windows_types_it_asks_for_what_the_same_line_of_a_unix_does() {
    let level = power::level_by;
    for (line, wanted) in [
        ("claude.exe", Level::Edits),
        ("claude.exe --permission-mode plan", Level::Safe),
        (r"C:\Users\me\.local\bin\claude.exe --dangerously-skip-permissions", Level::Full),
        (r#""C:\Program Files\nodejs\codex.cmd" --full-auto"#, Level::Edits),
        ("codex.exe --dangerously-bypass-approvals-and-sandbox", Level::Full),
        (r"cd C:\work\app && claude.exe --dangerously-skip-permissions", Level::Full),
        (r"dir C:\work", Level::Unknown),
    ] {
        assert_eq!(level(line), wanted, "{line:?}");
    }
}
