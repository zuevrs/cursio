//! The line of a hook for an agent that may run outside a pane (`build228` t2). In a pane the line runs the program that `CURSIO_BIN` names; outside one, where a server is
//! listening and this program is where it was, it runs this program with the same words, and the server is told of an agent that the person started in a terminal of their
//! own. The line is read by `cmd`, by PowerShell and by a Git Bash alike, so what it names is held to what each of them reads as one plain word. Every system reads it the same.

use super::*;

const BIN: &str = r"C:\Users\me\AppData\Local\Cursio\cursio.exe";
const SOCKET: &str = r"C:\Users\me\AppData\Roaming\cursio\cursio.sock";

#[test]
fn the_line_of_a_hook_runs_this_program_where_a_server_is_listening_and_writes_no_place_that_a_shell_reads_by_its_own_rules() {
    for agent in ["claude", "codex", "gemini", "cursor"] {
        let line = hook_line_outside(agent, BIN, SOCKET).unwrap_or_else(|| panic!("{agent}: plain paths are written in the line"));
        // The pane's own way stays first and whole: the line that was written before this one is what a pane runs.
        let in_a_pane = format!("if ({HOOK_BIN}) {{ & ({HOOK_BIN}) hook {agent} }}");
        assert!(line.contains(&in_a_pane), "{agent}: {line}");
        // Outside a pane it asks whether the socket's file and the program are there, and runs the program with the same words.
        assert!(line.contains(&format!("elseif ((Test-Path -LiteralPath '{SOCKET}') -and (Test-Path -LiteralPath '{BIN}')) {{ & '{BIN}' hook {agent} }}")), "{agent}: {line}");
        assert!(line.starts_with("powershell.exe -NoProfile -NonInteractive -Command \"") && line.ends_with('"'), "{agent}: {line}");
        // `cmd` reads `%`, PowerShell and a Git Bash read `$` and the backtick, and a double quote ends the command: none of them is in it.
        assert!(!line.contains(['$', '%', '`']) && line.matches('"').count() == 2, "{agent}: {line}");
        // Cursio's own program and the settings of an agent have always told a hook of Cursio's by these words (`install::ours`).
        assert!(crate::install::ours(&line, agent), "{agent}: a hook that is written again takes the place of the old line");
        assert!(!crate::install::ours(&line, "nothing"), "{agent}");
    }
    // Gemini CLI wants an object from whoever runs the command, whichever way it went: after the last of the two.
    let gemini = hook_line_outside("gemini", BIN, SOCKET).unwrap();
    assert!(gemini.ends_with(" else { Write-Output '{}' }\""), "{gemini}");
    assert!(!hook_line_outside("claude", BIN, SOCKET).unwrap().contains("Write-Output"));
    // What it names is held to what the three shells read as one plain word. A drive, `\` between the names, spaces are fine in a name, and so are dots, dashes and accents.
    // An apostrophe is one too (a person with `C:\Users\O'Neil`): it was refused, and he had hooks that were silent outside a pane (b2466). Now it is written twice, which is how PowerShell
    // reads one inside its own quotes, and no other shell reads a quote that is in the double quotes of the line.
    for good in [
        r"C:\Program Files\Cursio\cursio.exe",
        r"D:\tools\Cursio-1.2\cursio.exe",
        r"C:\Users\Zoë work\cursio.exe",
        r"c:\a\b.sock",
        r"C:\Users\O'Neil\cursio.exe",
        r"C:\Users\'tis\cursio.exe",
        r"C:\Users\a''b'\cursio.exe",
    ] {
        assert!(hook_line_outside("claude", good, SOCKET).is_some(), "{good}");
        assert!(hook_line_outside("claude", BIN, good).is_some(), "{good}");
    }
    let apostrophes = hook_line_outside("claude", r"C:\Users\O'Neil\cursio.exe", r"C:\Users\O'Neil\cursio.sock").unwrap();
    let doubled = r"elseif ((Test-Path -LiteralPath 'C:\Users\O''Neil\cursio.sock') -and (Test-Path -LiteralPath 'C:\Users\O''Neil\cursio.exe')) { & 'C:\Users\O''Neil\cursio.exe' hook claude }";
    assert!(apostrophes.contains(doubled), "each apostrophe of a place is written twice, in the one quote of the place: {apostrophes}");
    assert!(apostrophes.starts_with("powershell.exe -NoProfile -NonInteractive -Command \"") && apostrophes.ends_with('"') && apostrophes.matches('"').count() == 2, "{apostrophes}");
    assert!(crate::install::ours(&apostrophes, "claude"), "a hook that is written again takes the place of the old line");
    // A letter that one of the three reads by its own rules, a place that has no drive, and one that is not spelt whole.
    for bad in [
        r"C:\Users\me\100%\cursio.exe",
        r"C:\Users\me\$home\cursio.exe",
        "C:\\Users\\me\\a\"b\\cursio.exe",
        "C:\\Users\\me\\a`b\\cursio.exe",
        r"C:\Users\me\a&b\cursio.exe",
        r"C:\Users\me\a^b\cursio.exe",
        r"C:\Users\me\a;b\cursio.exe",
        r"C:\Users\me\a|b\cursio.exe",
        r"C:\Users\me\a(b)\cursio.exe",
        r"C:\Users\me\work [old]\cursio.exe",
        r"C:\Users\me\a!b\cursio.exe",
        "C:\\Users\\me\\a\nb\\cursio.exe",
        r"C:\Users\me\\cursio.exe",
        r"C:/Users/me/cursio.exe",
        r"\\host\share\cursio.exe",
        r"cursio.exe",
        r"C:",
        "",
    ] {
        assert_eq!(hook_line_outside("claude", bad, SOCKET), None, "{bad:?} as the program");
        assert_eq!(hook_line_outside("claude", BIN, bad), None, "{bad:?} as the socket");
    }
}
