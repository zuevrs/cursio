//! The word that a helper's line names its agent by (`agent_word`) when no card knows the program, and the Worktree that is named from it: the program of a line is a file, and Windows runs
//! a file by its ending, which is no part of what the program is called.

use super::*;

/// `aider.exe --yes` is the helper `aider`, as `aider --yes` is: the Worktree and the branch are `aider-1`, and not `aider-exe-1`. `.exe`, `.com`, `.cmd` and `.bat` are what Windows runs a file
/// by (`procinfo::program_name` takes the same four off for the names of the tabs and the rail), in any case, one ending and no more, and a name that is no more than an ending is kept as it is.
/// Another system has no such endings: there the file is called what it is called.
#[test]
fn a_program_that_windows_runs_by_its_ending_names_its_worktree_by_the_name_of_its_file() {
    for (line, windows, elsewhere) in [
        ("aider.exe --yes", "aider", "aider.exe"),
        ("my-agent.EXE --yes", "my-agent", "my-agent.EXE"),
        ("MY-AGENT.EXE --yes", "my-agent", "MY-AGENT.EXE"),
        ("FOO=1 tool.cmd run", "tool", "tool.cmd"),
        ("old.bat", "old", "old.bat"),
        ("dos.com -x", "dos", "dos.com"),
        ("agent.exe.exe", "agent.exe", "agent.exe.exe"),
        ("my.tool --x", "my.tool", "my.tool"),
        (".exe --x", ".exe", ".exe"),
    ] {
        let want = if cfg!(windows) { windows } else { elsewhere };
        assert_eq!(agent_word(line).as_deref(), Some(want), "{line:?}");
    }
    // What the helper's Worktree is called, from the word of its line.
    let word = agent_word("aider.exe --yes");
    let called = Called { agent: word.as_deref(), ..Called::default() };
    assert_eq!(called.base(), if cfg!(windows) { "aider" } else { "aider-exe" });
}

/// A program that has a card is found by the card, whatever ending Windows runs it by, and says the key of the card (the same one as `claude --model opus` does).
#[test]
fn a_program_that_has_a_card_is_named_by_the_card_with_or_without_the_ending() {
    let bare = agent_word("claude --model opus");
    assert_eq!(bare.as_deref(), Some("claude"));
    for line in ["claude.exe --model opus", "claude.cmd --model opus"] {
        assert_eq!(agent_word(line), bare, "{line:?}");
    }
}

/// A program that is spelled with its folder in front, in quotes or as a path from a drive, is named by the name of its file on Windows, with the folder and the ending off. The splitter keeps the
/// backslashes of a word that begins with a drive there (`catalogue::split_command_line`), and a backslash in any other word is still the splitter's to refuse.
#[cfg(windows)]
#[test]
fn a_program_with_its_folder_in_front_names_its_worktree_by_the_name_of_its_file() {
    assert_eq!(agent_word(r#""C:\tools\aider.exe" --yes"#).as_deref(), Some("aider"));
    assert_eq!(agent_word(r#""C:\Program Files\My Agent\my-agent.cmd" run"#).as_deref(), Some("my-agent"));
    // A pin that the change of the splitter breaks, mended to the new fact: a path from a drive that is not in quotes used to be refused here (`None`), and is a program now.
    assert_eq!(agent_word(r"C:\tools\aider.exe --yes").as_deref(), Some("aider"));
    assert_eq!(agent_word(r"tools\aider.exe --yes"), None, "a backslash in a word that does not begin with a drive is still refused by the splitter");
}
