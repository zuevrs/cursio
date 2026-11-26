//! A stand-in for the screen of Antigravity's CLI (`agy`) after it refused a turn on the person's account, for the tests of the way back from that screen (his A1132b). No real agent runs.
//!
//! What is real is the one line it refuses with: SEEN on 2026-11-27, Antigravity CLI 1.5.18, in a person's window: its screen replayed the Thread's turn, printed this line, and printed it again
//! after the next line he sent. The header and the prompt that stand about it are the stand-in's own and say nothing of the real program's.
//!
//! The same lines are given two ways: as the bytes that a pane's emulator is fed with (`screen`: a window test that has no pty), and as the lines of a script that a pane can run to print the
//! same and stay up (`script`: `agent_program::staged` puts it in a file).

/// The line that the real screen printed when it refused a turn (SEEN: Antigravity CLI 1.5.18, 2026-11-27).
pub const REFUSAL: &str = "Eligibility check failed: Your current account is not eligible for Antigravity, because it is not currently available in your location.";

/// What the stand-in draws, top to bottom: its header, the refusal, and the prompt that it waits at.
pub const LINES: [&str; 3] = ["Antigravity CLI 1.5.18 (stand-in)", REFUSAL, "> "];

/// What the stand-in draws before it has refused anything: the header and the prompt, so that a test has a screen of the same program that is not refusing.
pub const IDLE_LINES: [&str; 2] = ["Antigravity CLI 1.5.18 (stand-in)", "> "];

/// The bytes that put `lines` on the screen of a program that took the whole of it (the alternate screen, cleared first), one line for a row.
pub fn bytes_of(lines: &[&str]) -> Vec<u8> {
    format!("\x1b[?1049h\x1b[2J\x1b[H{}", lines.join("\r\n")).into_bytes()
}

/// The screen of the stand-in that has refused a turn.
pub fn screen() -> Vec<u8> {
    bytes_of(&LINES)
}

/// The lines of a script that prints what the stand-in draws and stays up, for `agent_program::staged`.
pub fn script() -> String {
    let mut script: String = LINES.iter().map(|line| format!("printf '%s\\n' '{line}'\n")).collect();
    script.push_str("sleep 30\n");
    script
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_and_the_script_say_the_same_lines_and_a_powershell_can_say_them_too() {
        let drawn = String::from_utf8(screen()).unwrap();
        for line in LINES {
            assert!(drawn.contains(line), "{line:?} is on the screen");
            assert!(script().contains(&format!("'{line}'")), "{line:?} is in the script");
        }
        assert!(!bytes_of(&IDLE_LINES).windows(REFUSAL.len()).any(|window| window == REFUSAL.as_bytes()), "the idle screen holds no refusal");
        // The lines of a stand-in are ones that `agent_program` knows how to say in PowerShell (it panics at one that it does not).
        let said = crate::testkit::agent_program::lines_in_powershell(&script());
        assert!(said.contains("Eligibility check failed"), "{said}");
    }

    /// The card finds its refusal on a screen whatever the width of the pane: a row that ends in a line break splits the line wherever the pane is narrow, also inside a word. A screen with
    /// no refusal on it, and one that holds only the words of another line, are not taken for one.
    #[test]
    fn the_card_finds_the_refusal_where_a_narrow_pane_wraps_it_and_only_there() {
        let wrapped = |columns: usize| REFUSAL.as_bytes().chunks(columns).map(|row| String::from_utf8_lossy(row).into_owned()).collect::<Vec<_>>().join("\n");
        for columns in [133, 80, 40, 12] {
            let screen = format!("{}\n{}\n> \n", LINES[0], wrapped(columns));
            assert!(crate::vendors::antigravity::refused_on_screen(&screen), "a pane {columns} columns wide splits the line and the card finds it: {screen:?}");
        }
        for screen in [LINES[0].to_string() + "\n> \n", "Eligibility check passed\n".to_string(), String::new()] {
            assert!(!crate::vendors::antigravity::refused_on_screen(&screen), "{screen:?} holds no refusal");
        }
    }
}
