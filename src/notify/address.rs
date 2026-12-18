//! What a banner about a pane begins with, and what its press can find again.
//!
//! Every banner is one `Note` and ends as one `SystemNotification`: a title, a body and buttons. Windows shows the title and the body as the two lines they are
//! (`toast::xml`), and a Mac gives a banner that has a picture a subtitle as well (`picture::laid_out`). Who builds the words:
//!
//! - what an agent asks, once for each ask, from the queue (`shell/asking.rs`);
//! - what a pane did: an agent or a command that ended or failed, work that began, the bell, a program's own words and `cursio notify`
//!   (`Workspace::note`), and the end of a Manager's helpers together (`helper_notice.rs`);
//! - a Thread whose limit has reset (`limit_resume.rs`);
//! - an agent of a computer that is watched and not open (`farwatch::note_of`), which has a place and no project or Thread to name;
//! - Cursio's own words (`Notifier::announce`, the test banner), which are about no pane.
//!
//! The first line of a banner about a pane is where it is, in the words the window's own title uses (`window_title`): the project, then the tab, and
//! between them what tells a project from another that is called alike (the computer, or the folder above it). A person who looks away from the window
//! reads whose it is before anything else. The second line is who speaks and what waits for the person (`said`). Nothing here knows a window or the
//! system: the words are made from plain facts, so that a test reads what both platforms are told.
//!
//! A press must come back to the same Thread, and the number of a pane is only where it stood. So a banner also keeps what it was about (`Anchor`: the
//! folder of its project and the id of its Thread), and the press asks where that is now (`arrive`): the pane that holds the Thread wherever it went, else
//! the pane of the same number if it is still in the same project, else the project's own tab, else nothing, which the window says in a quiet line.
//!
//! What a person keeps private (`hide_private`) is taken out of the words once, where they become what the system is told (`masked`), so that both
//! platforms and the record say the same.

use crate::notify_verb::plain;
use std::borrow::Cow;
use std::path::PathBuf;

/// The most letters of the project's name and of the tab's name in the first line when nothing stands between them: the number the window's own title keeps.
pub const PART_LETTERS: usize = 36;

/// The most letters of each when a place stands between them, and of the place: the three and their two joints stay within what a title may be
/// (`notify_verb::TITLE_LETTERS`, which Windows cuts at), so that the tab, which ends the line, is never what is cut.
pub const PART_WITH_PLACE: usize = 28;
pub const PLACE_LETTERS: usize = 16;

/// What stands between the parts of a line that says several facts, as the lists of the window have it.
const JOINT: &str = " \u{b7} ";

/// Where a banner's pane is, as the first line says it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lead<'a> {
    /// What the window calls the project (`Config::project_label`).
    pub project: Option<&'a str>,
    /// What tells this project from another that is called alike: the computer it is on and the folder above it, where there is need (`place_of`).
    pub place: Option<&'a str>,
    /// What the tab is called.
    pub tab: Option<&'a str>,
}

/// The first line of a banner about a pane: `project · place · tab`, each part kept to a line and cut to its room with an ellipsis. A part that is not
/// there is left out; a tab that is called as its project says it once, as the window's title does. Empty where there is nothing to say.
pub fn lead(of: Lead<'_>) -> String {
    let part = |text: Option<&str>, most: usize| text.map(|text| plain(text, most)).filter(|text| !text.is_empty());
    let place = part(of.place, PLACE_LETTERS);
    let most = if place.is_some() { PART_WITH_PLACE } else { PART_LETTERS };
    let (project, tab) = match (part(of.project, most), part(of.tab, most)) {
        (Some(project), Some(tab)) if project == tab => (Some(project), None),
        both => both,
    };
    [project, place, tab].into_iter().flatten().collect::<Vec<_>>().join(JOINT)
}

/// What tells a project from another of the window that is called alike: the computer when the pane is on another one, then the folder above the
/// project where two of that computer are called alike (`projects::tell_apart`). None where neither is needed.
pub fn place_of(computer: Option<&str>, apart: Option<&str>) -> Option<String> {
    let said = |text: Option<&str>| text.map(str::trim).filter(|text| !text.is_empty()).map(str::to_string);
    match (said(computer), said(apart)) {
        (Some(computer), Some(apart)) => Some(format!("{computer}{JOINT}{apart}")),
        (Some(only), None) | (None, Some(only)) => Some(only),
        (None, None) => None,
    }
}

/// The second line of a banner: who speaks, what they or the program said first, and what waits for the person, in that order, each where there is one.
/// A program's own words (`cursio notify`, a terminal's notice) are no agent's, so the callers give no agent for them.
pub fn said(agent: Option<&str>, words: Option<&str>, what: &str) -> String {
    // A program that ended is named by the words and is the agent too, where an agent ran in a terminal: it is said once.
    let words = words.filter(|words| agent.is_none_or(|agent| !agent.trim().eq_ignore_ascii_case(words.trim())));
    [agent, words, Some(what)].into_iter().flatten().map(str::trim).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(JOINT)
}

/// What a banner was about when it was told, kept for its press: the folder of the project that the pane's tab was in and the id of the Thread that the
/// pane held. Either may be missing (a shell outside every project; a Thread that has not begun).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Anchor {
    pub project: Option<PathBuf>,
    pub thread: Option<String>,
}

/// What a window holds now, of one pane, to find a banner's target among: the number, the folder of the project its tab is in, and its Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub pane: u32,
    pub project: Option<PathBuf>,
    pub thread: Option<String>,
}

/// Where a press on a banner comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arrival {
    /// The pane to bring in front.
    Pane(u32),
    /// The Thread and its pane are gone, and the project still has a tab: the window shows that one.
    Project(PathBuf),
    /// Nothing of it is left.
    Gone,
}

/// Where a press on a banner that was told for the pane `told` comes to. A banner that kept nothing (an older one, or a pane with no project and no
/// Thread) goes to the number it has, as it always did. Otherwise the Thread comes first, wherever its pane is now (the pane that was `told` when more
/// than one holds it, else the one of the banner's own project, a project of the same name being another one, else the lowest number); a pane that
/// holds another Thread by now is still the tab the banner named, unless its tab is in another project, where the number has been given to something
/// else; and when the Thread is gone, the project's tab is better than a window that shows nothing of it.
pub fn arrive(told: u32, anchor: Option<&Anchor>, seats: &[Seat]) -> Arrival {
    let Some(anchor) = anchor else { return Arrival::Pane(told) };
    if let Some(thread) = anchor.thread.as_deref() {
        let holding: Vec<&Seat> = seats.iter().filter(|seat| seat.thread.as_deref() == Some(thread)).collect();
        let pane = holding
            .iter()
            .copied()
            .find(|seat| seat.pane == told)
            .or_else(|| holding.iter().copied().filter(|seat| anchor.project.is_some() && seat.project == anchor.project).min_by_key(|seat| seat.pane))
            .or_else(|| holding.iter().copied().min_by_key(|seat| seat.pane))
            .map(|seat| seat.pane);
        if let Some(pane) = pane {
            return Arrival::Pane(pane);
        }
    }
    if let Some(seat) = seats.iter().find(|seat| seat.pane == told) {
        let given_away = matches!((&anchor.project, &seat.project), (Some(was), Some(now)) if was != now);
        if !given_away {
            return Arrival::Pane(told);
        }
    }
    match &anchor.project {
        Some(project) if seats.iter().any(|seat| seat.project.as_ref() == Some(project)) => Arrival::Project(project.clone()),
        _ => Arrival::Gone,
    }
}

/// The words with every email address taken out for a mask, while the window hides what is private; the words as they are otherwise.
pub fn masked(hide: bool, words: &str) -> Cow<'_, str> {
    if hide { crate::privacy::hide_emails(words) } else { Cow::Borrowed(words) }
}
