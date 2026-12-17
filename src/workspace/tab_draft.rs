//! Files let go on a tab of the strip or the list: they go onto the message of that tab's Thread, and onto no other, whichever tab is in front.
//!
//! What the pointer is on is the whole of the answer. The chip of a tab of one pane, or its row, is that pane's. A stack of several panes has no one Thread that a drop on its
//! body could mean: the one in front, the one that had the keyboard and the first are all guesses, and a file that goes to the wrong Thread is in front of the wrong agent. So
//! there a drop names a card (the one in front, the strip of a card behind it, a target of the tray that a rest of the carried files opens, a card of the fan), and a drop on the
//! body of such a tab says why it did nothing.
//!
//! The recipient is found from the numbers that the window gives every tab and pane for good (`Aim`), when the files are let go: a tab that was closed or moved, a pane that left
//! its tab, a Thread that is being switched to another agent are met as what they are, and the files go nowhere else (the pane that has the keyboard is never the way out). The
//! message is the Thread's own (`ChatView::attach_counted`): its checks, its limit of files, its notes, its draft that is saved. Nothing is sent, no agent is started and no
//! permission is asked or given by a drop. The tab stays where it is: no tab is brought to the front, no focus, scroll or selection moves.
//!
//! Folders still open as tabs (`tab_drop.rs`). Files and folders let go together do neither: a drop is one thing or it is refused whole.

use super::*;
use crate::chat_ui::{ChatView, Taken};
use crate::reasons::{Reason, Spot};
use crate::sidebar::fan;

/// What a drop of files names as its recipient: a tab of this window by its number, and, in a stack, one pane of it. A tab is named without a pane where the drop is on the tab as
/// a whole (its chip, its row): it is the recipient then only if it holds one pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Aim {
    pub(super) tab: u64,
    pub(super) pane: Option<PaneId>,
}

impl Aim {
    /// The tab as a whole.
    pub(super) fn tab(tab: u64) -> Aim {
        Aim { tab, pane: None }
    }

    /// One pane of the tab, as a card of its stack says.
    pub(super) fn card(tab: u64, pane: PaneId) -> Aim {
        Aim { tab, pane: Some(pane) }
    }
}

/// What the disk says a path is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Folder,
    File,
    Gone,
}

fn kind_of(path: &Path) -> Kind {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_dir() => Kind::Folder,
        Ok(_) => Kind::File,
        Err(_) => Kind::Gone,
    }
}

/// What the carried paths are, asked together as one question on a thread of the disk's own and waited for a blink (`stuck_disk`): the lights ask it at each frame of a drag, so a mount that
/// does not answer holds one thread and one blink and not one for each path. None when the disk did not answer.
fn kinds_of(paths: &[PathBuf]) -> Option<Vec<Kind>> {
    crate::stuck_disk::among("dropfiles", paths, |path| kind_of(path))
}

/// What the paths of a drop are, taken together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Carried {
    /// Files and nothing else: what is not a folder, in the order it was let go. A path that is gone since is among them, and the Thread that is given it says so in its own note.
    Files(Vec<PathBuf>),
    /// Folders and nothing else (what the strip has always opened as tabs).
    Folders,
    /// Files and folders together.
    Mixed,
    /// Nothing that is there.
    Gone,
    /// The disk did not answer within a blink, so nothing is known of the paths.
    Unknown,
}

/// What `paths` are, given what the disk said of each (`kinds`, in their order).
pub(super) fn carried(paths: &[PathBuf], kinds: Option<Vec<Kind>>) -> Carried {
    let Some(kinds) = kinds.filter(|kinds| kinds.len() == paths.len()) else { return Carried::Unknown };
    let folders = kinds.iter().filter(|kind| **kind == Kind::Folder).count();
    let files = kinds.iter().filter(|kind| **kind == Kind::File).count();
    match (files, folders) {
        (0, 0) => Carried::Gone,
        (0, _) => Carried::Folders,
        (_, 0) => Carried::Files(paths.iter().zip(&kinds).filter(|(_, kind)| **kind != Kind::Folder).map(|(path, _)| path.clone()).collect()),
        _ => Carried::Mixed,
    }
}

impl Carried {
    /// What the paths are, as the disk says now.
    pub(super) fn of(paths: &[PathBuf]) -> Carried {
        carried(paths, kinds_of(paths))
    }
}

/// Why a tab or a card cannot take the files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    /// The tab is not in the window any more, or the pane is not in the tab.
    Gone,
    /// The tab holds several panes and the drop names none of them.
    Several,
    /// The pane is a Terminal or the Browser, or has no Thread.
    NoThread,
    /// The pane is the page of a new tab, where no agent is chosen yet.
    NoAgent,
    /// The Thread is behind the agent's own screen.
    Hidden,
    /// The Thread is being switched to the other form or continued in a project.
    Busy,
    /// The Thread's own reason (another computer).
    Thread(Reason),
}

impl Refusal {
    /// The sentence that says it.
    pub(super) fn reason(self) -> Reason {
        match self {
            Refusal::Gone => Reason::DropTabGone,
            Refusal::Several => Reason::DropSeveralPanes,
            Refusal::NoThread => Reason::DropNoThread,
            Refusal::NoAgent => Reason::DropNoAgent,
            Refusal::Hidden => Reason::DropThreadHidden,
            Refusal::Busy => Reason::DropThreadBusy,
            Refusal::Thread(reason) => reason,
        }
    }
}

/// The message that takes the files: the Thread it belongs to, and the pane that Thread is in.
pub(super) struct Draft {
    pub(super) pane: PaneId,
    pub(super) chat: Entity<ChatView>,
}

/// What became of the files that were put, as one line says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Told {
    /// Every file that was not along already went along.
    Added(usize),
    /// Some went along and `of - added` could not.
    Part { added: usize, of: usize },
    /// All of them were along already.
    Already(usize),
    /// None went along.
    Nothing,
}

/// What `taken` says of `offered` files, as the line for the person.
pub(super) fn told(offered: usize, taken: Taken) -> Told {
    let added = taken.now + taken.later;
    let left_out = offered.saturating_sub(added + taken.already);
    match (added, left_out) {
        (0, 0) if taken.already > 0 => Told::Already(taken.already),
        (0, _) => Told::Nothing,
        (added, 0) => Told::Added(added),
        (added, left_out) => Told::Part { added, of: added + left_out },
    }
}

impl Told {
    /// The line, with the name of the Thread that was given the files.
    pub(super) fn words(self, title: &str) -> String {
        match self {
            Told::Added(n) => tr_n!(n, "Added {n} file to {title}", "Added {n} files to {title}", title = title),
            Told::Part { added, of } => tr_n!(
                of,
                "Added {added} of {n} file to {title}: the rest could not be attached",
                "Added {added} of {n} files to {title}: the rest could not be attached",
                added = added,
                title = title
            ),
            Told::Already(n) => tr_n!(n, "{n} file is in the message of {title} already", "{n} files are in the message of {title} already", title = title),
            Told::Nothing => tr_f!("Nothing was added to {title}: the files could not be attached", title = title),
        }
    }

    /// Whether the line is one of a fault: files that could not be attached.
    pub(super) fn is_trouble(self) -> bool {
        matches!(self, Told::Part { .. } | Told::Nothing)
    }
}

/// Where the zone of the card in `slot` of a fan that is `open` of the way stands (from the left edge of the cards) and how wide it is: the part of the card that is not under the card
/// before it, and, once the fan is open, the air before it. The zones of a row never lie over one another, so that what carried files are over is ONE card and the light shows which.
pub(super) fn zone(slot: usize, open: f32) -> (f32, f32) {
    let to = fan::left(slot, open) + fan::MARK;
    let from = if slot == 0 { 0.0 } else { fan::left(slot - 1, open) + fan::MARK };
    (from, to - from)
}

#[cfg(test)]
thread_local! {
    /// What the lights of the targets were asked while files were carried over them: each target that was under the pointer, and whether it lit.
    static LIGHTS: std::cell::RefCell<Vec<(Aim, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The lights that were asked since the last call, for a test.
#[cfg(test)]
pub(super) fn take_lights() -> Vec<(Aim, bool)> {
    LIGHTS.with(|lights| std::mem::take(&mut *lights.borrow_mut()))
}

/// The look of the target `aim` while files are carried over it: lit only where the Thread behind it takes them (`takes`) and what is carried is files alone. The same wash and ring as every
/// other place that would take what is carried (`lit_for_carried`).
fn style_target(style: gpui_kit::StyleRefinement, aim: Aim, takes: bool, dropped: &ExternalPaths, theme: &Theme) -> gpui_kit::StyleRefinement {
    let lit = takes && matches!(Carried::of(dropped.paths()), Carried::Files(_));
    #[cfg(test)]
    LIGHTS.with(|lights| lights.borrow_mut().push((aim, lit)));
    let _ = aim;
    if lit { super::tab_drop::lit_for_carried(style, theme) } else { style }
}

impl Workspace {
    /// The Thread whose message a drop on `aim` puts files on, or why it is none. It is asked of the tab and pane numbers as they are now, so a drop that was aimed before a tab was closed,
    /// moved or turned into a Terminal is told so, and goes nowhere else.
    pub(super) fn draft_of(&self, aim: Aim, cx: &gpui_kit::App) -> Result<Draft, Refusal> {
        let tab = self.tabs.iter().find(|tab| tab.id == aim.tab).ok_or(Refusal::Gone)?;
        let pane = match aim.pane {
            Some(pane) if self.float.holds(tab, pane) => pane,
            Some(_) => return Err(Refusal::Gone),
            None => match self.float.panes(tab).as_slice() {
                [only] => *only,
                [] => return Err(Refusal::Gone),
                _ => return Err(Refusal::Several),
            },
        };
        let view = self.panes.get(&pane).ok_or(Refusal::Gone)?;
        if view.browser.is_some() {
            return Err(Refusal::NoThread);
        }
        if view.page || view.cold_page {
            return Err(Refusal::NoAgent);
        }
        let chat = view.chat.clone().ok_or(Refusal::NoThread)?;
        if !view.chat_shown {
            return Err(Refusal::Hidden);
        }
        if view.switching.is_some() || view.attaching.is_some() {
            return Err(Refusal::Busy);
        }
        chat.read(cx).takes_dropped_files().map_err(Refusal::Thread)?;
        Ok(Draft { pane, chat })
    }

    /// The light and the drop of a place that takes files carried from a file manager for the Thread `aim` names: the place lights while they are over it if its Thread would take them, and
    /// they are put on the message when they are let go there (`drop_files_on`). A place that is no target of a Thread has no business with this: the strip and the list take folders on their own.
    pub(super) fn files_target<E: InteractiveElement>(&self, element: E, aim: Aim, cx: &Context<Self>) -> E {
        let theme = self.theme;
        let takes = self.draft_of(aim, cx).is_ok();
        element
            .drag_over::<ExternalPaths>(move |style, dropped, _, _| style_target(style, aim, takes, dropped, &theme))
            .on_drop(cx.listener(move |this, dropped: &ExternalPaths, window, cx| {
                cx.stop_propagation();
                this.drop_files_on(aim, dropped.paths(), window, cx);
            }))
    }

    /// A drop of `paths` on the target `aim`: files go onto the message of its Thread, folders open as tabs as they do anywhere on the strip, and anything else is told why it did nothing.
    pub(super) fn drop_files_on(&mut self, aim: Aim, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        match Carried::of(paths) {
            Carried::Folders => self.drop_paths_on_strip(paths, window, cx),
            Carried::Files(files) => self.put_files_on(aim, &files, cx),
            Carried::Mixed => self.refuse_drop(Reason::DropMixed, cx),
            Carried::Gone => self.refuse_drop(Reason::DropGone, cx),
            Carried::Unknown => self.refuse_drop(Reason::DropDiskSilent, cx),
        }
    }

    /// Says why a drop did nothing, on the pane that has the keyboard in the tab in front, in plain words.
    fn refuse_drop(&mut self, reason: Reason, cx: &mut Context<Self>) {
        self.say_plain_here(reason.at(Spot::Notice).to_string(), cx);
    }

    /// Puts `files` on the message of the Thread that `aim` names, if it still takes them, and says what became of them where the person is looking.
    fn put_files_on(&mut self, aim: Aim, files: &[PathBuf], cx: &mut Context<Self>) {
        let draft = match self.draft_of(aim, cx) {
            Ok(draft) => draft,
            Err(refusal) => return self.refuse_drop(refusal.reason(), cx),
        };
        let title = self.recipient_title(aim.tab, draft.pane, cx);
        let taken = draft.chat.update(cx, |chat, cx| chat.attach_counted(files, cx));
        let said = told(files.len(), taken);
        self.say_here(said.words(&title), said.is_trouble(), cx);
        cx.notify();
    }

    /// What the note calls the recipient: its tab as the strip names it, and, where the tab holds several panes, the agent of the pane that took the files. The title of such a tab is what its front
    /// card says, which is not always the Thread that took them, so it is not put beside the name.
    fn recipient_title(&self, tab_id: u64, pane: PaneId, cx: &gpui_kit::App) -> String {
        let Some(ix) = self.tabs.iter().position(|tab| tab.id == tab_id) else { return String::new() };
        let agents = self.agents(cx);
        let title = self.tab_titles(&agents, cx).get(ix).cloned().unwrap_or_default();
        let panes = self.float.panes(&self.tabs[ix]);
        if panes.len() < 2 {
            return title;
        }
        let badges = self.badges_told_by_program(&panes, &agents, cx);
        let named = badges.iter().find(|badge| badge.pane == pane).map(|badge| super::tab_tray::name_of(&badge.said)).filter(|name| !name.is_empty());
        named.map_or(title, str::to_string)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn what_is_carried_is_files_folders_both_or_nothing() {
        let named = paths(&["/a", "/b", "/c"]);
        let table = [
            (vec![Kind::File, Kind::File, Kind::File], Carried::Files(named.clone())),
            (vec![Kind::Folder, Kind::Folder, Kind::Folder], Carried::Folders),
            (vec![Kind::File, Kind::Folder, Kind::File], Carried::Mixed),
            (vec![Kind::Gone, Kind::Gone, Kind::Gone], Carried::Gone),
            // A path that is gone does not make a drop mixed, and goes on with the files for the Thread to say so.
            (vec![Kind::File, Kind::Gone, Kind::File], Carried::Files(named.clone())),
            // Nor does it keep folders from opening.
            (vec![Kind::Folder, Kind::Gone, Kind::Folder], Carried::Folders),
            (vec![Kind::Gone, Kind::Folder, Kind::File], Carried::Mixed),
        ];
        for (kinds, said) in table {
            assert_eq!(carried(&named, Some(kinds.clone())), said, "{kinds:?}");
        }
    }

    #[test]
    fn files_keep_the_order_they_were_let_go_in_and_leave_the_folders_out() {
        let named = paths(&["/z", "/dir", "/a", "/m"]);
        let kinds = vec![Kind::File, Kind::Gone, Kind::File, Kind::File];
        assert_eq!(carried(&named, Some(kinds)), Carried::Files(paths(&["/z", "/dir", "/a", "/m"])));
        assert_eq!(carried(&paths(&["/z", "/dir"]), Some(vec![Kind::File, Kind::Folder])), Carried::Mixed);
    }

    #[test]
    fn a_disk_that_did_not_answer_knows_nothing_of_the_paths() {
        let named = paths(&["/a"]);
        assert_eq!(carried(&named, None), Carried::Unknown);
        assert_eq!(carried(&named, Some(vec![])), Carried::Unknown, "an answer for fewer paths than were carried is no answer");
        assert_eq!(carried(&[], Some(vec![])), Carried::Gone);
    }

    #[test]
    fn the_disk_tells_a_file_a_folder_and_a_path_that_is_not_there() {
        let dir = std::env::temp_dir().join(format!("cursio-draft-kinds-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), "x").unwrap();
        let named = vec![dir.join("a.txt"), dir.join("sub"), dir.join("none.txt")];
        assert_eq!(kinds_of(&named), Some(vec![Kind::File, Kind::Folder, Kind::Gone]));
        assert_eq!(Carried::of(&named[..1]), Carried::Files(named[..1].to_vec()));
        assert_eq!(Carried::of(&named), Carried::Mixed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_became_of_the_files_is_told_by_what_the_thread_took() {
        let taken = |now, later, already| Taken { now, later, already };
        let table = [
            (3, taken(3, 0, 0), Told::Added(3)),
            // A picture that is being made goes along as the others do.
            (2, taken(1, 1, 0), Told::Added(2)),
            (3, taken(1, 0, 0), Told::Part { added: 1, of: 3 }),
            // A file that was along already needs nothing more.
            (3, taken(2, 0, 1), Told::Added(2)),
            (3, taken(1, 0, 1), Told::Part { added: 1, of: 2 }),
            (2, taken(0, 0, 2), Told::Already(2)),
            (2, taken(0, 0, 0), Told::Nothing),
            (2, taken(0, 0, 1), Told::Nothing),
        ];
        for (offered, taken, said) in table {
            assert_eq!(told(offered, taken), said, "{offered} offered, {taken:?}");
        }
        assert!(Told::Nothing.is_trouble() && Told::Part { added: 1, of: 2 }.is_trouble());
        assert!(!Told::Added(1).is_trouble() && !Told::Already(1).is_trouble());
    }

    #[test]
    fn the_zones_of_a_fan_never_lie_over_one_another_and_cover_what_is_seen_of_every_card() {
        for open in [0.0, 0.25, 0.5, 1.0] {
            let mut edge = 0.0;
            for slot in 0..6 {
                let (from, width) = zone(slot, open);
                assert!((from - edge).abs() < 1e-4, "slot {slot} at {open}: it begins where the one before ends");
                assert!(width > 0.0);
                edge = from + width;
                assert!((edge - (fan::left(slot, open) + fan::MARK)).abs() < 1e-4, "it ends where its own card does");
            }
        }
        // At rest the first card is seen whole and every other one by its step.
        assert_eq!(zone(0, 0.0), (0.0, fan::MARK));
        assert_eq!(zone(2, 0.0), (fan::left(1, 0.0) + fan::MARK, fan::REST_STEP));
    }

    #[test]
    fn every_refusal_says_itself_in_a_sentence_that_the_table_has() {
        for refusal in [
            Refusal::Gone,
            Refusal::Several,
            Refusal::NoThread,
            Refusal::NoAgent,
            Refusal::Hidden,
            Refusal::Busy,
            Refusal::Thread(Reason::NoFilesToAnotherComputer),
        ] {
            assert!(!refusal.reason().at(Spot::Notice).is_empty(), "{refusal:?}");
        }
    }
}
