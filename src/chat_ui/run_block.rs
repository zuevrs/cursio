//! The Run button in the head of a block of shell in the Thread: which blocks have one, and what a press types into the new Terminal tab. What is decided is a plain function
//! with a test; the press itself is the Thread's event `ChatEvent::RunInTerminal` and the window's `Workspace::run_block_in_terminal`.

use super::*;
use crate::highlight::Lang;

/// The most of a block that a press types: a script longer than this is something to read and to copy, and is not typed into a shell with one press.
pub const MOST_BYTES: usize = 16 * 1024;

/// Whether a fence that names this language is a shell's (`sh`, `bash`, `zsh`, `shell`, `ksh`, however the agent wrote the word after the fence). A `console` block is no command:
/// it is a session, the lines that were typed and what they printed together, so it has no Run.
pub fn is_shell(lang: &str) -> bool {
    Lang::from_fence(lang) == Some(Lang::Shell)
}

/// A mark that turns the order of the letters round, or that has no width: what is drawn is then not what would be typed.
fn hides(ch: char) -> bool {
    matches!(ch, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// A line that runs something: not blank, not a comment.
fn is_command(line: &str) -> bool {
    let line = line.trim_start();
    !line.is_empty() && !line.starts_with('#')
}

/// What a press on Run types into the new shell: the lines of the block, each ended by Return, so that every one runs as it would if the person had typed it. The prompt that some
/// agents put before each command (`$ npm test`) is taken off, but only when every command has one (a block that mixes them is left as it was written); blank lines inside the block
/// and the lines that are comments stay where they are (a here-document needs them), the blank lines at its ends and the spaces at the ends of its lines go. None where there is
/// nothing to run (a block of blank lines and comments), where the block is longer than `MOST_BYTES`, and where it holds a control character (a Return inside a line, a Tab, which a
/// shell takes as a request for a completion, an escape that walks the history, a Control-D that ends the shell) or a mark that hides what it says: a key that no one saw typed is
/// not put into a person's shell by a block of text.
pub fn typed_lines(code: &str) -> Option<String> {
    if code.len() > MOST_BYTES {
        return None;
    }
    let code = code.replace("\r\n", "\n");
    if code.chars().any(|ch| (ch.is_control() && ch != '\n') || hides(ch)) {
        return None;
    }
    let lines: Vec<&str> = code.lines().map(str::trim_end).collect();
    let first = lines.iter().position(|line| !line.is_empty())?;
    let last = lines.iter().rposition(|line| !line.is_empty())?;
    let lines = &lines[first..=last];
    if !lines.iter().any(|line| is_command(line)) {
        return None;
    }
    let prompted = lines.iter().filter(|line| is_command(line)).all(|line| line.starts_with("$ "));
    let mut typed = String::new();
    for line in lines {
        typed.push_str(if prompted { line.strip_prefix("$ ").unwrap_or(line) } else { line });
        typed.push('\r');
    }
    Some(typed)
}

/// What `Open in Terminal Pane` types into the new shell for a command that the agent ran: the command line as it is, with no Return after it, so that the person reads it and runs it or leaves it. None where it is more than
/// one line (a Return between lines would run the first as it was typed) and wherever `typed_lines` would refuse it: nothing to run, too long, a key or a mark that hides what it says.
pub fn typed_command(command: &str) -> Option<String> {
    let typed = typed_lines(command)?;
    let line = typed.strip_suffix('\r')?;
    (!line.contains('\r')).then(|| line.trim().to_string())
}

impl ChatView {
    /// The Run button of a block of shell: the window opens a new Terminal tab in this Thread's folder and types the block into it. A block that has nothing to run, or too much, asks for nothing.
    pub(super) fn run_block(&mut self, code: &str, cx: &mut Context<Self>) {
        if let Some(typed) = typed_lines(code) {
            cx.emit(ChatEvent::RunInTerminal(typed));
        }
    }
}
