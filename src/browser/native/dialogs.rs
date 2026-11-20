//! What a page's own dialogs say when the window shows them. A page asks for three (`alert`, `confirm`, `prompt`) and for files (`<input type=file>`); the sheets that show them are the
//! system's (`macos.rs`), and what is settled here is the part that needs no sheet: whose words they are, how long they may be, which buttons they have, and how the end of a sheet is read.
//! A page can send any text to a dialog, so what it says is cleaned as every other text of a page is (`wire::without_turning`) and cut to what a sheet holds.

use super::history::one_line;
use crate::graphemes;
use crate::wire::without_turning;

/// The most letters of a page's message that a sheet shows. A page can send a book to a dialog, and a sheet has the room of a window.
const MOST_MESSAGE: usize = 1_000;
/// The most letters of the host that the title names.
const MOST_HOST: usize = 80;
/// The most letters that a prompt starts its line with.
const MOST_FIELD: usize = 1_000;

/// What `NSAlertFirstButtonReturn` is: a sheet ends with this when its first button, the one that says yes, was pressed. The next button ends it with the next number.
const FIRST_BUTTON: isize = 1000;
/// What `NSModalResponseOK` is: a panel ends with this when a file was taken.
const TAKEN: isize = 1;

/// Which of the three dialogs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `alert`: the page says something and the person says OK.
    Alert,
    /// `confirm`: the page asks, and the person says OK or Cancel.
    Confirm,
    /// `prompt`: the page asks for a line, and the person types it and says OK, or says Cancel.
    Prompt,
}

/// What a sheet is made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    /// Whose words these are: the host that asked, as a browser has always put it, so that a page cannot speak as the window.
    pub title: String,
    /// What the page said, cleaned and within its limit.
    pub message: String,
    /// The buttons, the one that says yes first.
    pub buttons: Vec<String>,
}

/// The title of a sheet: the host that asked. A page that has none (one that is made of its own text) is only `This page`.
fn title(host: &str) -> String {
    let host = one_line(host, MOST_HOST);
    if host.is_empty() { tr!("This page says").to_string() } else { tr_f!("{host} says", host = host) }
}

/// What the page said: its own lines (a message can have several), nothing that turns the reading round, no control character, and no more than a sheet holds.
fn message(text: &str) -> String {
    let lines = text.replace("\r\n", "\n").replace('\r', "\n");
    let clean: String = without_turning(&lines).chars().map(|ch| if ch.is_control() && ch != '\n' { ' ' } else { ch }).collect();
    let clean = clean.trim();
    let kept = graphemes::head(clean, MOST_MESSAGE);
    if kept.len() < clean.len() { format!("{}…", kept.trim_end()) } else { kept.to_string() }
}

/// The words of the sheet that a page's dialog is shown in.
pub fn sheet(kind: Kind, host: &str, said: &str) -> Words {
    let mut buttons = vec![tr!("OK").to_string()];
    if kind != Kind::Alert {
        buttons.push(tr!("Cancel").to_string());
    }
    Words { title: title(host), message: message(said), buttons }
}

/// What the line of a prompt starts with: what the page offered, as one piece of text that is bounded and cannot turn the reading round.
pub fn field_start(offered: &str) -> String {
    let clean: String = without_turning(offered).chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    graphemes::head(&clean, MOST_FIELD).to_string()
}

/// Whether a sheet ended with a yes: its first button. A sheet that was ended from outside (the page's tab went) says no.
pub fn said_yes(response: isize) -> bool {
    response == FIRST_BUTTON
}

/// Whether a panel ended with files taken. Cancel, and a panel ended from outside, give the page none.
pub fn chose_files(response: isize) -> bool {
    response == TAKEN
}

/// What a prompt gives the page: what was typed after a yes, and nothing (`null`) after anything else. A line left empty is an answer.
pub fn prompt_answer(response: isize, typed: String) -> Option<String> {
    said_yes(response).then_some(typed)
}
