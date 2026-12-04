//! What a row of the Sessions list says besides its title, and which of it the person has switched on (b3720, his A1065a-b). Cursor's list has five switches under `Show`: the
//! workspace, the branch, when it was updated, which agent it was and the state of its pull request (the pieces of the subtitle of its row, read in its bundle and not copied).
//! Here three of them stand in a quiet line under the title (the folder, the branch, the agent: the line that the model's words
//! have under a Thread, one line for both) and two at the end of the row, where the time and the state of the pull request always were (`end_words`). The rows are what they
//! were until a switch is pressed: the two that were always there begin on and the others begin off.
//!
//! Everything that says something is plain data in and out (`Show`, `quiet_pieces`, `quiet_line`, `end_words`), so that it is tested without a window. What the window keeps
//! is `Show` in the groups' view (`session_groups::View`), which is written to the layout file with them.

use super::session_rows::{filter_line, funnel_caption};
use super::*;

/// What stands between two pieces of a line: the middle dot, as the row's other words have it.
pub(super) const SEP: &str = " \u{b7} ";

/// The label of the line under a title in the dump that the scripts read (a name that a machine reads, as `DUMP_PR` and `DUMP_GROUP` are).
pub(super) const DUMP_SUBTITLE: &str = "subtitle";

/// One thing a row can say. The order is the order of the switches in the funnel and of the words in the line under the title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Piece {
    /// The folder the session ran in (Cursor says workspace).
    Folder,
    /// The branch that folder is on now.
    Branch,
    /// When the session was written to last, at the end of the row.
    Updated,
    /// Which agent it was (Cursor says source).
    Source,
    /// The state of the pull request of the branch, at the end of the row.
    PullRequest,
}

impl Piece {
    pub(super) const ALL: [Piece; 5] = [Self::Folder, Self::Branch, Self::Updated, Self::Source, Self::PullRequest];

    /// What the probes, the harness and the layout file call it.
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::Branch => "branch",
            Self::Updated => "updated",
            Self::Source => "source",
            Self::PullRequest => "pr",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|piece| piece.key() == key)
    }

    /// What its switch says in the funnel.
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Folder => tr!("Folder"),
            Self::Branch => tr!("Branch"),
            Self::Updated => tr!("Updated"),
            Self::Source => tr!("Agent"),
            Self::PullRequest => tr!("Pull request"),
        }
    }

    /// The two that the rows always had begin on, so that a list is as it was until a switch is pressed.
    fn on_at_first(self) -> bool {
        matches!(self, Self::Updated | Self::PullRequest)
    }

    fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

/// Which pieces a row says: a set of the five.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Show(u8);

impl Default for Show {
    fn default() -> Self {
        Show(Piece::ALL.into_iter().filter(|piece| piece.on_at_first()).fold(0, |bits, piece| bits | piece.bit()))
    }
}

impl Show {
    pub(super) fn has(self, piece: Piece) -> bool {
        self.0 & piece.bit() != 0
    }

    /// The same set with `piece` put the other way.
    pub(super) fn toggled(self, piece: Piece) -> Show {
        Show(self.0 ^ piece.bit())
    }

    /// The rows are as they begin.
    pub(super) fn is_default(self) -> bool {
        self == Show::default()
    }

    /// Whether the line under the title has anything to say: the folder, the branch or the agent is on.
    pub(super) fn subtitle(self) -> bool {
        [Piece::Folder, Piece::Branch, Piece::Source].into_iter().any(|piece| self.has(piece))
    }

    /// What the layout file keeps: nothing while the rows are as they begin, else the keys of the pieces that are on.
    pub(super) fn saved(self) -> Option<Vec<String>> {
        (!self.is_default()).then(|| Piece::ALL.into_iter().filter(|piece| self.has(*piece)).map(|piece| piece.key().to_string()).collect())
    }

    /// What the layout file kept: a key that this build does not know (a newer build wrote it) is let go of.
    pub(super) fn from_saved(saved: Option<&[String]>) -> Show {
        match saved {
            None => Show::default(),
            Some(keys) => Show(keys.iter().filter_map(|key| Piece::from_key(key)).fold(0, |bits, piece| bits | piece.bit())),
        }
    }

    /// The harness's word for it: the pieces that are on, as `branch updated pr`.
    pub(super) fn said(self) -> String {
        Piece::ALL.into_iter().filter(|piece| self.has(*piece)).map(Piece::key).collect::<Vec<_>>().join(" ")
    }
}

/// The pieces of the quiet line under a title that are on, each as the words it says, in the order of the switches: the folder, the branch and the agent. The agent is left out
/// where the model's words are on (`list_rows = "with_model"`), for they begin with it. A piece that has nothing to say (a folder that is on no branch) is left out.
pub(super) fn quiet_pieces(show: Show, folder: &str, branch: Option<&str>, agent: &str, model_on: bool) -> Vec<String> {
    let mut pieces = Vec::new();
    if show.has(Piece::Folder) && !folder.is_empty() {
        pieces.push(folder.to_string());
    }
    if show.has(Piece::Branch)
        && let Some(branch) = branch.filter(|branch| !branch.is_empty())
    {
        pieces.push(branch.to_string());
    }
    if show.has(Piece::Source) && !model_on && !agent.is_empty() {
        pieces.push(agent.to_string());
    }
    pieces
}

/// The quiet line itself: the pieces and then the model's words, with the middle dot between them. None where there is nothing to say.
pub(super) fn quiet_line(pieces: &[String], model: Option<&str>) -> Option<String> {
    let parts: Vec<&str> = pieces.iter().map(String::as_str).chain(model).collect();
    (!parts.is_empty()).then(|| parts.join(SEP))
}

/// What stands at the end of a row, in the slot the time has: the state of the pull request, where it ran (the copy of the project it was in; or, in the list of every folder,
/// the folder, which there has the place of the time as it always had) and when it was updated. A piece that is switched off is not said.
pub(super) fn end_words(show: Show, pull: Option<&str>, place: Option<&str>, when: &str) -> String {
    let pull = pull.filter(|_| show.has(Piece::PullRequest));
    let when = show.has(Piece::Updated).then_some(when);
    [pull, place, when].into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(SEP)
}

/// The lines that the funnel's menu has for what a row says: the small word `Show` and a switch for each piece, with a tick where it is on. They stand apart under the lines above
/// them. A press on a switch turns that piece the other way and closes the menu, as every line of the funnel does.
pub(super) fn show_funnel(mut menu: PopupMenu, this: gpui_kit::WeakEntity<Workspace>, theme: Theme, show: Show) -> PopupMenu {
    menu = menu.separator();
    menu = menu.item(crate::controls::menu_item(move |_, _| probe::named(funnel_caption(tr!("Show"), theme), || "sessions-funnel-show".to_string())).disabled(true));
    for piece in Piece::ALL {
        let this = this.clone();
        menu = menu.item(
            crate::controls::menu_item(move |_, _| probe::named(filter_line(piece.word(), 0, show.has(piece), theme), move || format!("session-piece-{}", piece.key()))).on_click(
                move |_, window, cx| {
                    this.update(cx, |this, cx| {
                        this.files.card.menu = None;
                        this.focus_current(window, cx);
                        this.toggle_show(piece, cx);
                    })
                    .ok();
                },
            ),
        );
    }
    menu
}

impl Workspace {
    /// Puts a piece in what the rows say, or takes it out. What the person switched on is kept with the layout.
    pub(super) fn toggle_show(&mut self, piece: Piece, cx: &mut Context<Self>) {
        let card = &mut self.files.card;
        card.groups.show = card.groups.show.toggled(piece);
        self.touch(cx);
        cx.notify();
    }

    /// How much taller than one line a row of the earlier sessions is: the room of the quiet line under its title, the same for every row, where that line is on (the model's
    /// words with `list_rows = "with_model"`, or a piece that the person switched on under `Show`); none otherwise, so that the list is drawn as it was. It does not depend on
    /// what a row has to say, so that the list's count of rows and the rows themselves cannot disagree.
    pub(super) fn session_quiet_room(&self) -> f32 {
        if self.config.list_rows.shows_model() || self.files.card.groups.show.subtitle() { crate::model_line::session_room() } else { 0.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_are_what_they_were_until_a_switch_is_pressed_and_the_end_of_a_row_says_what_it_said() {
        let show = Show::default();
        assert!(show.has(Piece::Updated) && show.has(Piece::PullRequest), "the time and the state of the pull request were always there");
        assert!(!show.has(Piece::Folder) && !show.has(Piece::Branch) && !show.has(Piece::Source) && !show.subtitle());
        assert!(show.is_default() && show.saved().is_none(), "nothing is kept for a list as it begins");
        assert_eq!(show.said(), "updated pr");
        // A list of one project: the state, the copy of the project it ran in, and when.
        assert_eq!(end_words(show, Some("Open"), Some("fix-loader"), "3h"), "Open \u{b7} fix-loader \u{b7} 3h");
        assert_eq!(end_words(show, None, None, "3h"), "3h");
        assert_eq!(end_words(show, Some("Draft"), None, ""), "Draft");
        assert_eq!(end_words(show, None, Some("fix-loader"), ""), "fix-loader");
        // The list of every folder: the folder is in the place of the time, as it was.
        assert_eq!(end_words(show, Some("Open"), Some("api"), ""), "Open \u{b7} api");
        assert_eq!(end_words(show, None, None, ""), "");
    }

    #[test]
    fn a_switch_puts_a_piece_in_and_takes_it_out_and_the_end_of_the_row_says_only_what_is_on() {
        let none = Show::default().toggled(Piece::Updated).toggled(Piece::PullRequest);
        assert_eq!(end_words(none, Some("Open"), Some("fix-loader"), "3h"), "fix-loader", "the copy is not one of the five and stays");
        let time = none.toggled(Piece::Updated);
        assert_eq!(end_words(time, Some("Open"), None, "3h"), "3h");
        let pull = none.toggled(Piece::PullRequest);
        assert_eq!(end_words(pull, Some("Open"), None, "3h"), "Open");
        assert_eq!(pull.toggled(Piece::PullRequest), none, "a press again puts it back");
        // The three of the line under the title do not touch the end of the row.
        let all = Show::default().toggled(Piece::Folder).toggled(Piece::Branch).toggled(Piece::Source);
        assert!(all.subtitle() && !Show::default().subtitle());
        assert_eq!(end_words(all, Some("Open"), None, "3h"), "Open \u{b7} 3h");
        assert_eq!(all.said(), "folder branch updated source pr");
    }

    #[test]
    fn the_line_under_the_title_says_folder_branch_and_agent_in_that_order_and_leaves_out_what_has_nothing_to_say() {
        let all = Show::default().toggled(Piece::Folder).toggled(Piece::Branch).toggled(Piece::Source);
        let said = |show: Show, branch: Option<&str>, model_on: bool, model: Option<&str>| quiet_line(&quiet_pieces(show, "api", branch, "Claude Code", model_on), model);
        assert_eq!(said(all, Some("feat-open"), false, None).as_deref(), Some("api \u{b7} feat-open \u{b7} Claude Code"));
        assert_eq!(said(all, None, false, None).as_deref(), Some("api \u{b7} Claude Code"), "a folder on no branch has no branch to say");
        assert_eq!(said(all, Some(""), false, None).as_deref(), Some("api \u{b7} Claude Code"), "an empty word is no branch either");
        assert_eq!(said(Show::default(), Some("feat-open"), false, None), None, "nothing is on: no line");
        assert_eq!(said(Show::default().toggled(Piece::Branch), None, false, None), None, "the branch alone, and the folder is on none: no line");
        // The model's words (`list_rows = "with_model"`) begin with the agent, so the agent is not said twice; the line is one line for both.
        assert_eq!(said(all, Some("feat-open"), true, Some("Claude Code, Sonnet 5.5")).as_deref(), Some("api \u{b7} feat-open \u{b7} Claude Code, Sonnet 5.5"));
        assert_eq!(said(Show::default(), None, true, Some("Claude Code, Sonnet 5.5")).as_deref(), Some("Claude Code, Sonnet 5.5"), "the model's words alone, as they were");
    }

    #[test]
    fn the_layout_keeps_what_differs_from_the_start_and_a_key_of_a_newer_build_is_let_go_of() {
        let some = Show::default().toggled(Piece::Branch).toggled(Piece::Updated);
        let kept = some.saved().expect("it differs from the start");
        assert_eq!(kept, ["branch", "pr"]);
        assert_eq!(Show::from_saved(Some(kept.as_slice())), some, "what was kept is what is read");
        assert_eq!(Show::from_saved(None), Show::default());
        // Every switch off is kept too, as an empty list, and is not the start.
        let nothing = Show::from_saved(Some(&[] as &[String]));
        assert!(!nothing.has(Piece::Updated) && !nothing.is_default());
        assert_eq!(nothing.saved(), Some(Vec::new()));
        // A key that this build does not know is read as nothing, and the ones it knows are kept.
        let newer = ["branch".to_string(), "model".to_string(), "pr".to_string()];
        assert_eq!(Show::from_saved(Some(newer.as_slice())), some);
        // The keys are the ones the scripts click.
        let keys: Vec<&str> = Piece::ALL.iter().map(|piece| piece.key()).collect();
        assert_eq!(keys, ["folder", "branch", "updated", "source", "pr"]);
    }
}
