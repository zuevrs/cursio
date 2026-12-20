//! The note that says a session cannot be opened in this Thread and that a new tab opens it (`fix172` t2b): omp's `/resume` window asked for a session of another
//! folder, or by its id, which omp cannot open in a Thread that is up (`omp_rpc::SESSION_OF_ANOTHER_FOLDER`, `SESSION_BY_ITS_ID`). The Thread stays as it was and the
//! note says why; at the end of its words one plain button, `New tab`, opens that session in a new tab where it was made, as the window's own `New tab` does.
//! The note is one of the Thread's own rows; the session is what the window asked for last (`remember_refusal`), so only the notes that came after that ask
//! have the button.
//!
//! Since `fix198` a person is not left to press it where the window can do it itself: the sheet sends a session of another folder to a new tab before it asks the
//! program anything (`Past::opening_from`), and the refusal that still comes for the last ask (a session known by its id only, a folder that the Thread's words did not
//! show to be another) opens the tab BY ITSELF, once for each ask (`open_refused_by_itself`), and is replaced by one quiet line that says where the session went.
//!
//! Since `fix200` (t2) the act is ONE line in the end. The window says `Opening the session` while it waits for the agent (`ON_ITS_WAY`); when the agent's
//! refusal comes, that line and the refusal are taken back together and the line that says where the session went stands in their place (the same way a rolled-back
//! turn is taken, `ChatLog::spent`); and when a session could not be opened at all, the line that said it was on its way goes and the red failure keeps its own words.

use super::*;
use crate::sessions::Past;

/// The word of the button, the same as the window of the sessions has for it.
const NEW_TAB: &str = tr_const!("New tab");

/// What the window says while it waits for the agent to open a session in this Thread (`omp_sheets::host`, `resume_here`). It is a line for the wait, so it does not stay
/// beside what came of it: `open_refused_by_itself` takes it back when the open failed or was taken over by a new tab (`fix200` t2, his b836).
pub(in crate::chat_ui) const ON_ITS_WAY: &str = tr_const!("Opening the session\u{2026}");

/// How many letters of a session's title and of its folder's name the line that says where a tab was opened keeps: the title is the person's first words in the
/// session and may be a paragraph, a folder's last name is short as a rule.
const TITLE_LETTERS: usize = 60;
const FOLDER_LETTERS: usize = 30;

/// What the window asked this Thread for last, as far as a note of a refusal needs it (`remember_refusal`).
#[derive(Clone)]
pub(in crate::chat_ui) struct Refusal {
    /// How many rows the Thread had when the window asked: a note that says it cannot be opened here is about the ask when it comes after them.
    rows: usize,
    past: Past,
    /// The window opened the tab for this ask by itself: it does that once for an ask, so a second refusal of the same ask is a note with its button.
    taken: bool,
}

/// The row of the note number `ix`: its words and its button.
pub(super) fn row(ix: usize, text: &str, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let offer = button::Offer {
        label: tr!(NEW_TAB),
        words: "chat-note-refused",
        button: "chat-note-refused-tab",
        bad: true,
        press: |this, _, cx| this.open_refused_in_a_new_tab(cx),
    };
    button::row(ix, text, offer, theme, view, cx)
}

impl ChatView {
    /// The session that is asked for in this Thread, with how many rows the Thread had when it was asked: the note that says it cannot be opened here comes
    /// after them, and its button opens exactly this session in a new tab.
    pub(in crate::chat_ui) fn remember_refusal(&mut self, past: &Past, cx: &App) {
        let rows = self.terminal.read(cx).chat().map_or(0, |log| log.items.len());
        self.refused_open = Some(Refusal { rows, past: past.clone(), taken: false });
    }

    /// The session that the note number `ix` is about, when it came after the last ask.
    pub(super) fn refused_for(&self, ix: usize) -> Option<Past> {
        self.refused_open.as_ref().filter(|ask| ix >= ask.rows).map(|ask| ask.past.clone())
    }

    /// The button of the note: the session in a new tab, and this Thread as it is.
    pub(super) fn open_refused_in_a_new_tab(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = self.refused_open.clone() else { return };
        cx.emit(ChatEvent::ResumeOmp(Box::new(ask.past)));
    }

    /// The refusal of the LAST ask has come (`fix198` t2): the window opens that session in a new tab by itself, and one quiet line, `Opened in a new tab: <title> (<folder>)`,
    /// stands in the place of the red note, which no person is left to answer with a press. Once for each ask. These stay what they were, the red note and its button: a second
    /// refusal of the same ask, one that comes after the person said or did something else (a row that is no note stands between the ask and the refusal), one for an ask that
    /// was never made (no session is remembered), one that does not say that a new tab opens it, and one where no tab can open (`a_tab_can_open`).
    ///
    /// ONE line for one act (`fix200` t2, his b836): where the log ends in the two rows of the act, the line that said the session was on its way and the failure, both go and
    /// one row takes their place, the line that says where the session went (when the tab was opened) or the failure with its own words (when nothing opened). This is for
    /// every failure to open a session that comes straight after the ask, the ones that name no new tab too: `Opening the session` is a line for the wait and no one stays
    /// under a failure of it. Where the log ends in anything else, the old way stays: the failure is replaced in its place, or left.
    pub(in crate::chat_ui) fn open_refused_by_itself(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = self.refused_open.as_ref().filter(|ask| !ask.taken) else { return };
        let (rows, past) = (ask.rows, ask.past.clone());
        let Some(failed) = self.terminal.read(cx).chat().and_then(|log| failure_after(log, rows)) else { return };
        let takes_it = crate::chat::is_new_tab_note(&failed.words) && self.a_tab_can_open(&past);
        if !takes_it {
            if failed.ends_the_act {
                self.terminal.update(cx, |terminal, cx| {
                    terminal.chat_spent(crate::chat::ChatLog::TRUNCATE_TAG + rows, cx);
                    terminal.note(&failed.words, cx);
                });
            }
            return;
        }
        if let Some(ask) = self.refused_open.as_mut() {
            ask.taken = true;
        }
        let words = opened_words(&past);
        self.terminal.update(cx, |terminal, cx| {
            if failed.ends_the_act {
                terminal.chat_spent(crate::chat::ChatLog::TRUNCATE_TAG + rows, cx);
                terminal.note_plainly(&words, cx);
            } else {
                terminal.replace_red_note(failed.at, &words, cx);
            }
        });
        cx.emit(ChatEvent::ResumeOmp(Box::new(past)));
    }

    /// Whether the window can open `past` in a new tab, which is what `Workspace::resume_session` asks before it does: the folder is there on THIS computer and the agent has
    /// a start line that goes back to a session. The line that says a session was opened is never said of a tab that did not open. A Thread on another computer is left to the
    /// button: the folder of that disk is for its shell to say.
    fn a_tab_can_open(&self, past: &Past) -> bool {
        self.local && past.cwd.is_dir() && past.product.resume_pane(&past.id, true, true).is_some()
    }
}

/// The failure to open a session that answers the ask made when the log had `rows` rows, and how it stands (`failure_after`).
struct Failed {
    /// The place of the red note.
    at: usize,
    words: String,
    /// The log ends in exactly two rows after the ask: the line that said the session was on its way (`ON_ITS_WAY`), and this note. They are the two rows of one act, and
    /// one row takes their place.
    ends_the_act: bool,
}

/// The place of the failure that answers the ask made when the log had `rows` rows: the first red note of a session that could not be opened after them, when nothing but notes
/// stands before it (the line that says the session is on its way is one). A row that is no note between the two is what the person did or the agent said after the ask, and
/// the failure is then for an ask that is no longer the last.
fn failure_after(log: &crate::chat::ChatLog, rows: usize) -> Option<Failed> {
    for (at, item) in log.items.iter().enumerate().skip(rows) {
        match item {
            crate::chat::Item::Note { text, bad: true } if crate::chat::is_open_failure(text) => {
                let on_its_way = matches!(&log.items[rows], crate::chat::Item::Note { text, bad: false } if text == tr!(ON_ITS_WAY));
                let ends_the_act = on_its_way && at == rows + 1 && log.items.len() == at + 1;
                return Some(Failed { at, words: text.clone(), ends_the_act });
            }
            crate::chat::Item::Note { .. } => {}
            _ => return None,
        }
    }
    None
}

/// At most `most` letters of `words`, never through the middle of a cluster, and an ellipsis where it was cut (`graphemes::head`), with no space left before it.
fn cut(words: &str, most: usize) -> String {
    if words.chars().count() <= most {
        return words.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(words, most).trim_end())
}

/// The one quiet line that says where the window opened a session: `Opened in a new tab: <title> (<folder>)`. The title is the session's own on one line (`Untitled session`
/// where it has none, as the Sessions panel says it), the folder the last name of the one the session was made in, or what the assistant is called now where it is the folder that Cursio made for
/// one assistant alone (`sessions::folder_name_here`); a session that names no folder has no brackets.
fn opened_words(past: &Past) -> String {
    let flat = past.title.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = if flat.is_empty() { crate::asked::UNTITLED.to_string() } else { cut(&flat, TITLE_LETTERS) };
    let folder = cut(&crate::sessions::folder_name_here(&past.cwd), FOLDER_LETTERS);
    if folder.is_empty() { tr_f!("Opened in a new tab: {title}", title = title) } else { tr_f!("Opened in a new tab: {title} ({folder})", title = title, folder = folder) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::SystemTime;

    fn past(title: &str, cwd: &str) -> Past {
        Past {
            product: crate::sessions::Product::Omp,
            id: "s1".into(),
            title: title.into(),
            cwd: PathBuf::from(cwd),
            at: SystemTime::UNIX_EPOCH,
            file: None,
            archived: false,
            named: false,
        }
    }

    #[test]
    fn the_line_says_the_title_and_the_last_name_of_the_folder_in_plain_words() {
        assert_eq!(opened_words(&past("Mend the link", "/Users/me/proj")), "Opened in a new tab: Mend the link (proj)");
        assert_eq!(opened_words(&past("Mend the link", "/Users/me/proj/")), "Opened in a new tab: Mend the link (proj)", "a slash at the end of the folder changes nothing");
    }

    #[test]
    fn a_title_of_many_lines_is_one_line_and_a_long_one_is_cut_whole_with_an_ellipsis() {
        assert_eq!(opened_words(&past("Mend\n  the\tlink", "/w/proj")), "Opened in a new tab: Mend the link (proj)", "white space is one space");
        let long = "word ".repeat(40);
        let said = opened_words(&past(&long, "/w/proj"));
        let title = said.strip_prefix("Opened in a new tab: ").and_then(|rest| rest.strip_suffix(" (proj)")).expect("the shape of the line");
        assert!(title.ends_with('\u{2026}') && title.chars().count() <= TITLE_LETTERS + 1, "cut at {TITLE_LETTERS} letters and an ellipsis: {title:?}");
        assert!(!title.trim_end_matches('\u{2026}').ends_with(' '), "no space before the ellipsis: {title:?}");
    }

    #[test]
    fn a_cut_never_goes_through_a_cluster_of_letters() {
        // A family of emoji is one cluster of 7 chars: a cut that falls inside it takes none of it, and a letter with its accent (two chars) stays whole.
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
        let words = format!("{}{family}{}", "a".repeat(TITLE_LETTERS - 3), "b".repeat(20));
        let cut_at = cut(&words, TITLE_LETTERS);
        assert!(cut_at.ends_with('\u{2026}'));
        let kept = cut_at.trim_end_matches('\u{2026}');
        assert!(kept.chars().all(|letter| letter == 'a'), "no piece of the family is left: {kept:?}");
        let accented = format!("{}e\u{301}{}", "a".repeat(TITLE_LETTERS - 1), "b".repeat(5));
        let kept = cut(&accented, TITLE_LETTERS);
        assert!(!kept.contains('e') && !kept.contains('\u{301}'), "the letter is not left without its accent, nor the accent alone: {kept:?}");
    }

    #[test]
    fn a_session_with_no_title_and_one_with_no_folder_are_still_a_whole_line() {
        assert_eq!(opened_words(&past("", "/w/proj")), "Opened in a new tab: Untitled session (proj)");
        assert_eq!(opened_words(&past("  \n ", "/w/proj")), "Opened in a new tab: Untitled session (proj)");
        assert_eq!(opened_words(&past("Mend the link", "")), "Opened in a new tab: Mend the link", "no folder, no brackets");
    }

    #[test]
    fn the_line_has_no_full_stop_and_no_red_words() {
        let said = opened_words(&past("Mend the link", "/w/proj"));
        assert!(!said.ends_with('.') && !said.to_lowercase().contains("could not") && !said.contains("New tab opens"), "{said:?}");
        assert!(!crate::chat::is_new_tab_note(&said), "it is not taken for the refusal it replaces");
    }
}
