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
//! folder of its project and the id of its Thread), and the press asks where that is now (`arrive`): the pane that holds the Thread wherever it went (or that took
//! it over when its agent was switched), else the pane of the same number if it is still in the same project, else the project's own tab, else nothing, which the
//! window says in a quiet line.
//!
//! What a person keeps private (`hide_private`) is taken out of the words once, where they become what the system is told (`masked`), so that both
//! platforms and the record say the same.

use crate::graphemes;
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

/// The fewest letters of the computer's name that a place keeps beside a folder, its ellipsis one of them: the start of a name still says which computer it is.
const COMPUTER_LEAST: usize = 5;

/// What stands where a cut took letters out.
const ELLIPSIS: &str = "\u{2026}";

/// What tells a project from another of the window that is called alike: the computer when the pane is on another one, then the folder above the
/// project where two of that computer are called alike (`projects::tell_apart`). `folders` is that folder for this project first and then for each of the
/// projects that are called as it is, and empty where its name is its own. None where neither is needed.
///
/// The place is the one part of the line that is cut as a whole (`lead`), and the folder, which is what tells two projects of one computer apart, stands last in
/// it: cut as one, a long computer's name took all the room and the folder went with the end. The computer is the same for each twin, so where the two do not fit
/// it is the computer that gives way, down to `COMPUTER_LEAST` letters, and a folder that still does not fit is cut so that it does not read as a twin's (`fit`).
pub fn place_of(computer: Option<&str>, folders: &[String]) -> Option<String> {
    let tidy = |text: &str| plain(text, usize::MAX);
    let computer = computer.map(tidy).filter(|computer| !computer.is_empty());
    let mut told: Vec<String> = folders.iter().map(|folder| tidy(folder)).collect();
    if told.first().is_none_or(String::is_empty) {
        return computer;
    }
    told.retain(|folder| !folder.is_empty());
    let longest = told.iter().map(|folder| folder.chars().count()).max().unwrap_or(0);
    let (computer_room, folder_room) = match &computer {
        Some(computer) => {
            let both = PLACE_LETTERS - JOINT.chars().count();
            let kept = computer.chars().count().min(both.saturating_sub(longest).max(COMPUTER_LEAST));
            (kept, both - kept)
        }
        None => (0, PLACE_LETTERS),
    };
    let folder = fit(&told, folder_room).swap_remove(0);
    Some(match computer {
        Some(computer) => format!("{}{JOINT}{folder}", plain(&computer, computer_room)),
        None => folder,
    })
}

/// Each of `folders` in at most `room` letters, every one cut the same way, so that two that differ do not come out reading alike. The first way is how a long part is cut
/// anywhere in the line: its start and an ellipsis. Two projects of one name whose folders begin with the same long run of letters (`acme-corporation-eu`,
/// `acme-corporation-us`) are told apart by what ends them, which that cut takes away: the next way keeps the start and the end (`graphemes::middle`), and the last the end alone.
/// Where none of them tells the twins apart there is no cut that does in so few letters, and the first is what is said, as it always was.
fn fit(folders: &[String], room: usize) -> Vec<String> {
    if folders.iter().all(|folder| folder.chars().count() <= room) {
        return folders.to_vec();
    }
    let ways: [fn(&str, usize) -> String; 3] = [start_of, ends_of, end_of];
    for way in ways {
        let cut: Vec<String> = folders.iter().map(|folder| way(folder, room)).collect();
        if !(0..cut.len()).any(|at| (at + 1..cut.len()).any(|other| cut[at] == cut[other] && folders[at] != folders[other])) {
            return cut;
        }
    }
    folders.iter().map(|folder| start_of(folder, room)).collect()
}

/// The start of the text and an ellipsis, as every part of the line is cut (`plain`).
fn start_of(text: &str, room: usize) -> String {
    plain(text, room)
}

/// The start and the end of the text with an ellipsis between them.
fn ends_of(text: &str, room: usize) -> String {
    graphemes::middle(text, room)
}

/// An ellipsis and the end of the text, whole clusters only.
fn end_of(text: &str, room: usize) -> String {
    if text.chars().count() <= room {
        return text.to_string();
    }
    format!("{ELLIPSIS}{}", graphemes::tail(text, room.saturating_sub(1)))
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
    pub(crate) recipient: Option<crate::assistant_notifications::Recipient>,
    pub project: Option<PathBuf>,
    pub thread: Option<String>,
}

/// What a window holds now, of one pane, to find a banner's target among: the number, the folder of the project its tab is in, its Thread, and the sessions that Thread
/// went on from. A Thread whose agent was switched is in a pane of a new number and holds the new agent's session, and the session of the agent before it is one of those
/// the pane carries (`Terminal::carried_sessions`): a banner that was told before the switch still names that one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub pane: u32,
    pub project: Option<PathBuf>,
    pub thread: Option<String>,
    pub carried: Vec<String>,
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
/// than one holds it, else the one of the banner's own project, a project of the same name being another one, else the lowest number), and where no pane
/// holds it, the pane that took it over when its agent was switched, found the same way (`Seat::carried`); a pane that
/// holds another Thread by now is still the tab the banner named, unless its tab is in another project, where the number has been given to something
/// else; and when the Thread is gone, the project's tab is better than a window that shows nothing of it.
pub fn arrive(told: u32, anchor: Option<&Anchor>, seats: &[Seat]) -> Arrival {
    arrive_by(told, anchor, seats, |a, b| a == b)
}

/// Follow changes in the spelling of a local folder (drive letter, case or an extended Windows path).
/// The paths of a remote computer keep their own spelling even when this window is on Windows.
pub fn arrive_local(told: u32, anchor: Option<&Anchor>, seats: &[Seat]) -> Arrival {
    arrive_by(told, anchor, seats, crate::os_fs::same_place)
}

fn arrive_by(told: u32, anchor: Option<&Anchor>, seats: &[Seat], same: fn(&std::path::Path, &std::path::Path) -> bool) -> Arrival {
    let Some(anchor) = anchor else { return Arrival::Pane(told) };
    // A seat has no assistant identity. Only the workspace can validate
    // this address, even when the session and the pane number both match.
    if anchor.recipient.is_some() { return Arrival::Gone }
    let in_project = |seat: &Seat| matches!((&anchor.project, &seat.project), (Some(was), Some(now)) if same(was, now));
    if let Some(thread) = anchor.thread.as_deref() {
        let holding: Vec<&Seat> = seats.iter().filter(|seat| seat.thread.as_deref() == Some(thread)).collect();
        let heirs: Vec<&Seat> = seats.iter().filter(|seat| seat.carried.iter().any(|before| before == thread)).collect();
        if let Some(pane) = nearest(told, &holding, in_project).or_else(|| nearest(told, &heirs, in_project)) {
            return Arrival::Pane(pane);
        }
    }
    if let Some(seat) = seats.iter().find(|seat| seat.pane == told) {
        let given_away = matches!((&anchor.project, &seat.project), (Some(was), Some(now)) if !same(was, now));
        if !given_away {
            return Arrival::Pane(told);
        }
    }
    // The tab lookup uses the path as it appears in the current window.
    seats.iter().find(|seat| in_project(seat)).and_then(|seat| seat.project.clone()).map_or(Arrival::Gone, Arrival::Project)
}

/// The pane of `panes` that a press on a banner told for `told` comes to: the one that was `told`, else the lowest number of those in the banner's own `project` (a project of
/// the same name being another one), else the lowest number.
fn nearest(told: u32, panes: &[&Seat], in_project: impl Fn(&Seat) -> bool) -> Option<u32> {
    panes
        .iter()
        .copied()
        .find(|seat| seat.pane == told)
        .or_else(|| panes.iter().copied().filter(|seat| in_project(seat)).min_by_key(|seat| seat.pane))
        .or_else(|| panes.iter().copied().min_by_key(|seat| seat.pane))
        .map(|seat| seat.pane)
}

/// The words with every email address taken out for a mask, while the window hides what is private; the words as they are otherwise.
pub fn masked(hide: bool, words: &str) -> Cow<'_, str> {
    if hide { crate::privacy::hide_emails(words) } else { Cow::Borrowed(words) }
}

pub(crate) use super::assistant::lost_banner;

#[cfg(test)]
mod recipient_tests {
    use super::*;

    #[test]
    fn ordinary_navigation_cannot_downgrade_a_bound_address() {
        let mut anchor = Anchor {
            project: Some("shared".into()),
            thread: Some("same".into()),
            recipient: Some(crate::assistant_notifications::Recipient {
                assistant: "owner".into(), binding: "original".into(), task: None,
            }),
        };
        let seats = [Seat { pane: 7, project: anchor.project.clone(), thread: anchor.thread.clone(), carried: vec![] }];
        assert_eq!(arrive(7, Some(&anchor), &seats), Arrival::Gone);
        anchor.recipient = None;
        assert_eq!(arrive(7, Some(&anchor), &seats), Arrival::Pane(7));
    }
}
