//! A stand-in for the screen of Gemini CLI after Google refused a personal account, for the tests of the way back from that screen (his A1273, 2026-12-06). No real agent runs.
//!
//! What is real is the text of his picture (Gemini CLI 0.68, his Mac): the browser said `Authentication succeeded`, and under the `Get started` menu the screen printed, in red, `Failed to sign in. Message:` and
//! Google's sentence. The tips above it are the program's own words as the real screens show them (`vendors/real_screens`); the address of the page and the colours are left out, which the reading does not use.
//!
//! The lines are given as the bytes that a pane's emulator is fed with (`bytes_of`: a window test that has no pty). Gemini CLI 0.68 draws in the main screen, not the alternate one: its real captures begin with the
//! shell's own prompt row, so what the stand-in draws stays in the grid where the program ends.

/// The line that the real screen printed, after `Failed to sign in. Message: ` (SEEN 2026-12-06): Google's sentence, which the card of the agent also keeps (`vendors::gemini::INDIVIDUALS_REFUSED_SAYS`).
pub const REFUSAL: &str = crate::vendors::gemini::INDIVIDUALS_REFUSED_SAYS;

/// What the stand-in draws after a sign-in that the browser called good and Google refused, top to bottom.
pub const LINES: [&str; 17] = [
    "Tips for getting started:",
    "1. Create GEMINI.md files to customize your interactions",
    "2. /help for more information",
    "3. Ask coding questions, edit code or run commands",
    "4. Be specific for the best results",
    "",
    "Attempting to open authentication page in your browser.",
    "Waiting for authentication...",
    "Authentication succeeded",
    "",
    "? Get started",
    "  How would you like to authenticate for this project?",
    "  1. Sign in with Google",
    "  2. Use Gemini API Key",
    "  3. Vertex AI",
    "  Failed to sign in. Message: This client is no longer supported for Gemini Code Assist for individuals. To continue using Gemini, please migrate to the Antigravity suite of products: https://antigravity.google",
    "  (Use Enter to select)",
];

/// What the stand-in draws when the sign-in worked: the same tips, and the word of the program that it is signed in; no menu and no failure.
pub const SIGNED_IN_LINES: [&str; 7] = [
    "Tips for getting started:",
    "1. Create GEMINI.md files to customize your interactions",
    "2. /help for more information",
    "",
    "Waiting for authentication...",
    "Authentication succeeded",
    "Type your message or @path/to/file",
];

/// The bytes that put `lines` on the screen of a program that draws in the main screen, one line for a row, after a clear.
pub fn bytes_of(lines: &[&str]) -> Vec<u8> {
    format!("\x1b[2J\x1b[H{}", lines.join("\r\n")).into_bytes()
}

/// The screen of the stand-in that Google refused.
pub fn screen() -> Vec<u8> {
    bytes_of(&LINES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stand_in_carries_the_one_sentence_that_the_picture_has_and_the_signed_in_one_does_not() {
        assert!(LINES.iter().any(|line| line.contains(REFUSAL)), "the real sentence is in a line of it");
        assert!(!SIGNED_IN_LINES.iter().any(|line| line.contains("no longer supported")));
        assert!(String::from_utf8(screen()).unwrap().contains("Failed to sign in. Message: This client is no longer supported"));
    }
}
