//! The past sessions of the list of tabs (his A1089a, the form `sessions_way`, way b, «как у курсора»): where the group `Earlier` of `build130_tab_list_one_list` stood. The sessions that are
//! over are plain rows of the list, in the group of the project they belong to and after the live rows of that group: newest first, each with its agent's mark, its title and its age at the
//! right, in a quieter ink than a live row. A click on one goes back to it exactly as a click on the same row did in the card (`session_rows::session_row`, not a copy of it, so the
//! buttons, the menu, the note and the naming are the same), and the foot's words narrow them as they narrow the tabs. Every project of the list has the same under its tabs (his A1234b): its three
//! newest and one row, `More (N)`, that lists the rest in place; the arrow of its heading puts them away with its tabs, and the project in front has no more than the others (`past_blocks`).
//!
//! One switch puts them in or out: the line `Past sessions` of the funnel's menu (`SidebarState::past`, kept with the window). The live rows are there either way. What the rows have no
//! place for is the CARD's: the group's word and its fold, the field and the funnel of their own, the person's own groups, the fold of the sessions with no title and the choices of agent,
//! state and pull request. The card is the body that hangs from the clock of the strip where the tabs are along the top (`sessions_door.rs`), with the whole head of the old panel
//! (`earlier_card_body`).
//!
//! There is ONE flag for a door to the sessions, `Sessions open`: ⌥⌘S and the palette's `Sessions` set it, turn the switch on, scroll the list to the first of the rows
//! (`ask_to_see_the_sessions`) and take the keyboard to the foot's filter (`focus_sessions_panel`), from which Down walks the rows (`enter_session_rows`).
//!
//! The sessions are read while the list is drawn even when no door was asked (`earlier_follow`), by the files only and once a minute, and so is what the agents that keep no file of their
//! own (Cursor Agent, OpenCode, dsh) said they had the last time they were asked: that is on the disk as they left it, and is read from there. Asking them is a door's, as it was the open
//! panel's.

use super::history_fold::count_words;
use super::session_note_rows::{run_height, run_laid, visible_run};
use super::session_rows::{Sight, SessionsCache, folds_back, list_folds_back, list_more_words, next_batch, scroll_to_show_clear, seen_of_section};
use super::*;
use crate::workspace::sessions_door::Door;
use crate::workspace::sidebar::{HEADING, HEADING_TOP, SIDE};
use crate::workspace::sidebar::fade::Fade;
use crate::design::{self, Lit, Tone};

/// How long what was read of the sessions is believed while no door asked for them: the rows say what there is, so a minute is soon enough.
const LIST_EARLIER_FOR: Duration = Duration::from_secs(60);

/// What the head of the card's body keeps at least between its top and the first row of sessions: the one row of the filter (its well and the air under it). The accounts'
/// chips that stand under it where accounts are set up make it taller, which `earlier_section` is told of as a floor and its overscan covers.
const HEAD_FLOOR: f32 = crate::design::rhythm::CONTROL + crate::design::SM;

/// The line at the foot of the past rows, when it has a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Foot {
    /// Every row there is is listed: no line.
    None,
    /// `More (N)`: N is what a press lists, all that the first rows leave out.
    More(usize),
    /// The press listed all the rest: `Show fewer` folds the list back to its first rows.
    Fewer,
}

/// How tall the sign of the border is: a heading's height, so that the list keeps the one rhythm of its lines.
const SIGN_H: f32 = HEADING;

/// What stands over the first past row of a project's block, to tell the sessions that are over from the tabs that are open (his A1396, «не понятно вот граница сессий и просто табов»).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Sign {
    /// No past row is listed here: nothing to tell from.
    None,
    /// `Past sessions`: the rows stand in the group of their own project, after its tabs.
    Plain,
    /// `Past sessions · alpha`: the project has no group of its own (its tabs are pinned or in a section of the person's), so its rows stand under the tabs of another group and the sign says whose they are.
    Of(String),
}

impl Sign {
    /// What the sign says, none where there is no sign.
    pub(in crate::workspace) fn words(&self) -> Option<String> {
        match self {
            Sign::None => None,
            Sign::Plain => Some(tr!("Past sessions").to_string()),
            Sign::Of(project) => Some(tr_f!("Past sessions \u{b7} {name}", name = project)),
        }
    }

    /// How much room it takes in the list.
    fn height(&self) -> f32 {
        if *self == Sign::None { 0.0 } else { SIGN_H }
    }
}

/// The sign that a project's block has, from how many past rows it lists and whether the project has a group of its own in the list (`project` is its name). One sign stands over a block, under the
/// last tab of its group and over its first row, wherever a row is listed; where the project has no group of its own it says whose the rows are. A block with no row (only the line that says the
/// agents are being asked) has none. A sign is part of its block: it is drawn, folded and counted with the rows, and is no stop of the keys.
pub(in crate::workspace) fn border_sign(rows: usize, own_group: bool, project: &str) -> Sign {
    match (rows, own_group) {
        (0, _) => Sign::None,
        (_, true) => Sign::Plain,
        (_, false) => Sign::Of(project.to_string()),
    }
}

/// The past sessions of the project as one frame has them: the rows in the order they are drawn, how tall each is and the whole is, and the line at the foot.
pub(in crate::workspace) struct PastBlock {
    /// The project the rows are of: the group of its own tabs is where they stand (`sidebar::past_place`).
    pub(in crate::workspace) root: PathBuf,
    /// Whether it is the project in front: the keys of the list, its ring and a door to the sessions are its alone, and the rows of the others are only there to be pressed.
    pub(in crate::workspace) front: bool,
    /// The number of the first of its rows among the rows that a frame draws, for their names (`session-row-N`): the rows of the project in front come first.
    first_ix: usize,
    /// What was read and arranged (the items and what each was told by), as the rows are built from.
    cached: SessionsCache,
    /// The rows that are listed (places in `cached.items`): the pinned ones first, then the first of the others, newest first.
    rows: Vec<usize>,
    /// How tall each row is: the row, the room of its quiet line where the list has one, and the note under it.
    heights: Vec<f32>,
    foot: Foot,
    /// How many sessions the read kept where it was stopped by that number with more behind it: a quiet line under the rows says it (`cut_words`). None where nothing was left out.
    cut: Option<usize>,
    /// The agents that are asked for this project's sessions for the first time: a quiet line under the rows says it while they answer (`reading_words`). Empty for every other project and
    /// for an agent that is asked again; such a block may have no row at all.
    reading: Vec<String>,
    /// What stands over the first row: the sign of the border (`border_sign`), and how tall it is, which the rows stand under.
    sign: Sign,
    lead: f32,
    /// How many past sessions the project has to list in all, as the line over them says it (`count_words`): none where that is not known.
    pub(in crate::workspace) count: Option<String>,
    /// Whether the person put the rows away down to their line (`history_folded`): the block is that line alone, and its rows, its foot and the lines under them are not there.
    pub(in crate::workspace) away: bool,
    /// How tall the block is when it is whole.
    pub(in crate::workspace) height: f32,
    /// How much of it the list draws: whole, or while the heading of its project folds or unfolds the share that the move has now (`FoldMove::share`); a folded project has none.
    pub(in crate::workspace) share: f32,
}

impl PastBlock {
    /// How tall the part is that a door to the sessions brings into view: the first two rows.
    pub(in crate::workspace) fn first_look(&self) -> f32 {
        self.height.min(self.lead + 2.0 * super::calm::session_row_height())
    }

    /// The block with another sign over its rows (`border_sign`): the room it takes is counted again.
    pub(in crate::workspace) fn with_sign(mut self, sign: Sign) -> Self {
        self.height += sign.height() - self.lead;
        self.lead = sign.height();
        self.sign = sign;
        self
    }

    /// How tall the block is as the list counts it and draws it now: each of its parts as the screen holds it (`scale::laid`), for the rows are drawn one under another and a sum of the design
    /// heights is not where the last of them ends; or the share of that which a fold of its heading has left.
    pub(in crate::workspace) fn laid_height(&self) -> f32 {
        let laid = crate::scale::laid;
        let whole = laid(self.lead)
            + self.heights.iter().map(|&height| laid(height)).sum::<f32>()
            + if self.foot == Foot::None { 0.0 } else { laid(super::FOLD_ROW_H) }
            + if self.cut.is_some() { laid(super::CUT_ROW_H) } else { 0.0 }
            + if self.reading.is_empty() { 0.0 } else { laid(super::CUT_ROW_H) };
        whole * self.share
    }

    /// How far under the top of the block a stop of the walk is, and how tall it is: a row, or the line at the foot (the one stop after the rows).
    fn stop_place(&self, stop: usize) -> Option<(f32, f32)> {
        let rows = self.rows.len();
        if stop < rows {
            Some((self.lead + run_height(&self.heights, 0, stop), self.heights[stop]))
        } else if stop == rows && self.foot != Foot::None {
            Some((self.lead + run_height(&self.heights, 0, rows), super::FOLD_ROW_H))
        } else {
            None
        }
    }
}

/// The sign of the border as a line of the list: its words in the small faint type of the headings, a hairline from them to the end of the row, and at its end how many past sessions the
/// project has (where that is known) and the chevron that says whether they are put away. The word stands where the headings' and the rows' marks do. A press on the line puts the rows away
/// down to it or brings them back (`toggle_history_fold`), and the words step up a strength under the pointer, as a heading's name does.
fn sign_row(words: String, count: Option<String>, chevron: gpui_kit::AnyElement, theme: Theme, id: SharedString, press: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .w_full()
        .flex_none()
        .h(px(SIGN_H))
        .pt(px(HEADING_TOP))
        .px(px(super::calm::ROW_INSET))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .text_size(px(11.0))
        .text_color(theme.text_faint)
        .cursor_pointer()
        .hover(move |style| style.text_color(theme.text_dim))
        .child(div().min_w_0().truncate().child(SharedString::from(words)))
        .child(div().flex_1().min_w(px(design::SM)).h(px(1.0)).bg(design::line(&theme, Tone::Ground)))
        .children(count.map(|count| div().flex_none().child(SharedString::from(count))))
        .child(div().flex_none().child(chevron))
        .on_click(press)
}

/// What the second press at the end of `More (N)` says: it puts `count` sessions away at once, and they are kept (his A1248g).
fn archive_these_words(count: usize) -> String {
    tr_f!("Archive these {n}", n = count)
}

impl Workspace {
    /// Whether the sessions in view are the past rows of the list of tabs (in the layout or in its drawer) and not the card of the strip: the rows ask for the words of the foot alone,
    /// stand in one run, have no fold of the archived or the untitled ones and no row of an agent's own to press, and are dimmer than a live row. Where the list is not in the window the
    /// card is what there is (`sessions_door`, as of the last frame).
    pub(super) fn sessions_are_rows(&self) -> bool {
        self.files.pop.door.get() != Door::Card
    }

    /// The project whose past sessions the list shows: the one of the pane in front, found from the pane and not from the files' tree,
    /// which is followed only while a panel is open. A computer's project comes from its tree.
    pub(in crate::workspace) fn earlier_root(&self) -> Option<PathBuf> {
        if self.machine.is_none()
            && let Some(found) = self.focused_pane().and_then(|pane| pane.project.as_ref())
        {
            return Some(found.root.clone());
        }
        self.sessions_root()
    }

    /// Has the sessions read for the list, out of the way of the window, while the list is there (in the layout, put away or hiding: its drawer has the rows too), the switch is on and no
    /// door asked for them (an asked door's own `card_follow` does it, and asks the agents as well). Called with every frame; it does something only when the reading is due. The other
    /// projects of the list have theirs read too, one at a time, whether or not a door was asked for the one in front (`glimpse_follow`).
    pub(in crate::workspace) fn earlier_follow(&mut self, cx: &mut Context<Self>) {
        if !self.vertical() || !self.sidebar.past {
            return;
        }
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        self.glimpse_follow(cx);
        if self.files.sessions.open {
            return;
        }
        let Some(root) = self.earlier_root() else { return };
        self.card_read_marks(cx);
        self.card_read_earlier_within(&root, LIST_EARLIER_FOR, cx);
        // What the agents said the last time is read from the disk, so that the rows count those sessions as the card does, and the agents that are due for the project in front are asked,
        // quietly in the background (his A1248f: the past sessions of dsh came in only when its Thread was started): each at most once in ten minutes, and the rows come in when its answer
        // does. (A computer's agents are known by asking the computer, which the list does not do.)
        if self.machine.is_none() {
            self.card_hear(&root, LIST_EARLIER_FOR, super::Ask::List, cx);
        }
    }

    /// The past sessions of every project that the list shows a group for, as this frame has them (his A1234b: «почему когда в табе другого проекта - там показывает один таб. а когда на
    /// него перехожу - все»): the project in front first, then the others in the order of their groups. Each is what its own heading says: the arrow of the heading puts the group's
    /// past sessions away with its tabs (folded, it has none, and while it folds or unfolds, the share that the move has now), and open, it has the first three and `More (N)`. None
    /// while the switch is off, and for a project whose sessions have not been read yet, which shows no row rather than a wrong count.
    pub(in crate::workspace) fn past_blocks(&self, sections: &[crate::sidebar::Section], cx: &gpui_kit::App) -> Vec<PastBlock> {
        if !self.sidebar.past || (self.machine.is_some() && self.far.is_none()) {
            return Vec::new();
        }
        let now = widgets::now();
        let share_of = |root: &Path, folded: bool| -> f32 {
            match self.sidebar.folds.iter().find(|one| one.root == root && !one.is_over(now)) {
                Some(moving) => moving.share(now),
                None if folded => 0.0,
                None => 1.0,
            }
        };
        let front = self.earlier_root();
        let mut blocks: Vec<PastBlock> = Vec::new();
        let mut next_ix = 0;
        if let Some(root) = front.as_deref() {
            let place = crate::sidebar::past_place(sections, root);
            let folded = place.is_some_and(|(at, group)| sections[at].groups[group].folded);
            let share = share_of(root, folded);
            if share > 0.0
                && let Some(mut block) = self.past_block(root, next_ix, cx)
            {
                // A project that has no group of its own in the list has its rows after the last group's tabs: the sign says whose they are (the folder that Cursio made for one assistant alone is called
                // what the assistant is called now: `folder_label`).
                if place.is_none() {
                    let sign = border_sign(block.rows.len().max(usize::from(block.away)), false, &self.folder_label(root));
                    block = block.with_sign(sign);
                }
                block.share = share;
                // A block that is only its line still takes a number, for the next block's names are told by it.
                next_ix += block.rows.len().max(usize::from(block.away));
                blocks.push(block);
            }
        }
        // The other projects that have a group of their own: a pinned group and a section of the person's hold tabs of any project, and are no project's.
        if self.machine.is_none() && !self.session_all() {
            for group in sections.iter().flat_map(|section| section.groups.iter()) {
                let Some(root) = group.project.as_deref().filter(|_| !group.pinned && group.section.is_none()) else { continue };
                if Some(root) == front.as_deref() {
                    continue;
                }
                let share = share_of(root, group.folded);
                if share > 0.0
                    && let Some(mut block) = self.glimpse_block(root, next_ix, cx)
                {
                    block.share = share;
                    next_ix += block.rows.len().max(usize::from(block.away));
                    blocks.push(block);
                }
            }
        }
        blocks
    }

    /// The past sessions of the project in front as this frame has them: none while they are not read yet, or while the project has no row to list (the foot's words let none through, or
    /// it has only archived ones and no switch for them). They are rows of the list and say nothing of what is not there. `first_ix` is the number of the first row among all that are drawn.
    pub(in crate::workspace) fn past_block(&self, root: &Path, first_ix: usize, cx: &gpui_kit::App) -> Option<PastBlock> {
        let cached = self.cached_sessions(root, cx)?;
        let cut = self.read_cut(root);
        let reading = self.reading_agents(root);
        self.past_block_from(root, cached, cut, reading, true, first_ix)
    }

    /// The block of rows that `cached` makes for the project at `root`: what is listed, how tall each row is, the line at the foot and what it says when the read stopped at its bound
    /// (`cut`) or while the agents are asked for the first time (`reading`). The same for the project in front and for the others, so that none has more than another.
    pub(super) fn past_block_from(&self, root: &Path, cached: SessionsCache, cut: Option<usize>, reading: Vec<String>, front: bool, first_ix: usize) -> Option<PastBlock> {
        let layout = self.earlier_layout(&cached);
        if layout.rows.is_empty() && reading.is_empty() {
            return None;
        }
        let (row_h, quiet) = (super::calm::session_row_height(), self.session_quiet_room());
        let heights: Vec<f32> = layout.rows.iter().map(|&at| row_h + quiet + self.note_room(&cached.items[at].key)).collect();
        let (more, filter, rest) = (self.files.card.more, &cached.filter, cached.arranged.rest.len());
        let foot = if self.sessions_are_rows() {
            // The list of tabs: `More (N)` lists everything that the first rows leave out, and `Show fewer` puts it back, for each project by itself (`past_open`).
            if layout.hidden > 0 {
                Foot::More(layout.hidden)
            } else if list_folds_back(self.sidebar.past_open.contains(root), filter, rest) {
                Foot::Fewer
            } else {
                Foot::None
            }
        } else if layout.hidden > 0 {
            Foot::More(next_batch(more, filter, rest))
        } else if folds_back(more, filter, rest) {
            Foot::Fewer
        } else {
            Foot::None
        };
        // A block that has only the line that says the agents are asked has no foot: there is nothing for it to fold.
        let foot = if layout.rows.is_empty() { Foot::None } else { foot };
        // The sign over the rows: the plain one here, as the project has a group of its own; `past_blocks` says whose the rows are where it has none.
        let sign = border_sign(layout.rows.len(), true, "");
        // What the line over the rows says of how many there are, and whether the person put them away: the block is then that line alone, and nothing under it is counted, drawn or walked to.
        let count = count_words(layout.rows.len(), layout.hidden, cut.is_some(), !reading.is_empty());
        let away = !layout.rows.is_empty() && self.history_folded(root, &cached);
        let (rows, heights, foot, cut, reading) = if away { (Vec::new(), Vec::new(), Foot::None, None, Vec::new()) } else { (layout.rows, heights, foot, cut, reading) };
        let lead = sign.height();
        let height = lead
            + heights.iter().sum::<f32>()
            + if foot == Foot::None { 0.0 } else { super::FOLD_ROW_H }
            + if cut.is_some() { super::CUT_ROW_H } else { 0.0 }
            + if reading.is_empty() { 0.0 } else { super::CUT_ROW_H };
        Some(PastBlock { root: root.to_path_buf(), front, first_ix, cached, rows, heights, foot, cut, reading, sign, lead, count, away, height, share: 1.0 })
    }

    /// The line at the foot of a project's past rows was pressed (`More (N)` or `Show fewer`): the project lists all of its sessions, or the first three again. Only that project's
    /// block changes; the list is not scrolled, so what the person was looking at stays where it was.
    pub(in crate::workspace) fn toggle_past_open(&mut self, root: &Path, cx: &mut Context<Self>) {
        if !self.sidebar.past_open.remove(root) {
            self.sidebar.past_open.insert(root.to_path_buf());
        }
        cx.notify();
    }

    /// The line at the foot of the past rows of the project `past` is of: `More (N)` or `Show fewer`, a press of which lists the rest of its sessions or puts them away. The block names it
    /// (the one in front has the names `session-more` and `session-fewer`, as the card's has), and `focused` is the ring of a key that walked to it. `More (N)` carries a second press at its
    /// end, `Archive these N`: the other way out of a long list, which puts what the first rows leave out away in one press with one Undo (his A1248g, «мне как их убирать?»).
    fn past_foot_row(&self, past: &PastBlock, focused: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (kind, words) = match past.foot {
            Foot::More(count) => ("session-more", list_more_words(count)),
            _ => ("session-fewer", tr!("Show fewer").to_string()),
        };
        let name = if past.front { kind.to_string() } else { format!("{kind}-{}", past.first_ix) };
        let root = past.root.clone();
        let rest = if matches!(past.foot, Foot::More(_)) { super::session_bulk::left_out_by(&past.cached.items, &past.cached.arranged, &self.files.card.marks, &past.rows) } else { Vec::new() };
        let archive = (!rest.is_empty()).then(|| {
            let (count, name) = (rest.len(), if past.front { "side-past-archive".to_string() } else { format!("side-past-archive-{}", past.first_ix) });
            probe::named(
                div()
                    .id(SharedString::from(name.clone()))
                    // It gives way, with its words cut, where the list is too narrow for both: `More (N)` is the press of the line and keeps its place.
                    .min_w_0()
                    .h(px(22.0))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .lit(&theme, Lit::Row)
                    .text_size(px(11.5))
                    .text_color(theme.text_faint)
                    // The press is this one's: it must not also open the list that the line it stands in is the press of.
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.archive_sessions(rest.clone(), cx);
                    }))
                    .child(div().min_w_0().truncate().child(SharedString::from(archive_these_words(count)))),
                move || name.clone(),
            )
        });
        probe::named(
            div()
                .id(SharedString::from(name.clone()))
                .cursor_pointer()
                .lit(&theme, Lit::Row)
                .when(focused, |row| super::session_rows::ringed_stop(row, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_past_open(&root, cx)))
                .child(super::fold_row(words, theme).children(archive.map(|button| div().flex_1().min_w_0().flex().justify_end().child(button)))),
            move || name.clone(),
        )
        .into_any_element()
    }

    /// How many sessions the project has put away that the rows would list, for the line `Show archived` of the funnel's menu. Zero while the sessions are not read.
    pub(in crate::workspace) fn archived_in_list(&self, cx: &gpui_kit::App) -> usize {
        self.archived_read(cx).unwrap_or(0)
    }

    /// The same count, or None while the sessions are not read: a list that is not read is not an empty one.
    fn archived_read(&self, cx: &gpui_kit::App) -> Option<usize> {
        self.earlier_root().and_then(|root| self.cached_sessions(&root, cx)).map(|cached| cached.arranged.archived)
    }

    /// Whether the palette lists `Archived sessions`: not where the list has been read and none is put away, for the press would only turn on a filter with nothing behind it (the line
    /// `Show archived` of the funnel's menu is left out there too). A list that is not read yet may have some, so the row stays until it is.
    pub(in crate::workspace) fn archived_door_is_listed(&self, cx: &gpui_kit::App) -> bool {
        self.archived_read(cx) != Some(0)
    }

    /// The line `Show archived` of the funnel's menu was picked: the sessions that were put away are listed among the others, dimmed where they were, or are left out again.
    pub(in crate::workspace) fn toggle_show_archived(&mut self, cx: &mut Context<Self>) {
        self.files.card.show_archived = !self.files.card.show_archived;
        self.files.card.more = 0;
        self.touch(cx);
        cx.notify();
    }

    /// The keyboard goes from the filter into the rows, at the first of them, where the keys of the Sessions list are heard (`sessions_list_key`). Where no row is listed (the switch is
    /// off, the words let none through) the keyboard stays where it was, and the answer is no.
    pub(in crate::workspace) fn enter_session_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Rows that the switch has put away are no rows of the list; the card of a strip draws its rows whatever the switch says.
        let listed = !self.sessions_are_rows() || self.sidebar.past;
        let any = listed && self.sessions_root().is_some_and(|root| !self.shown_earlier_rows(&root, cx).is_empty());
        if !any {
            return false;
        }
        self.areas.let_go();
        self.files.card.session_pick = 0;
        self.ask_to_see_the_sessions(window);
        self.focus_session_rows(window, cx);
        true
    }

    /// A door to the sessions was used: the list of tabs is scrolled once to the first of the rows (`reveal_past`). Asked only where the sessions are rows of the list (in the layout or in its
    /// drawer); the press of the pointer on the list never asks, and the list keeps its scroll.
    pub(in crate::workspace) fn ask_to_see_the_sessions(&self, window: &Window) {
        if self.sessions_in_list(f32::from(crate::scale::viewport(window).width)) {
            self.sidebar.reveal_past.set(true);
        }
    }

    /// Where the sessions that were put away are listed: they are listed among the past rows (the card's own fold in a strip), and the door to the sessions is used, so that
    /// they stand dimmed where they were (`build201_tabs_calm` t4, A670: he archived some and did not know where to look at them again). The palette's `Archived sessions` does it.
    pub(in crate::workspace) fn open_archived_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.show_archived = true;
        self.show_sessions(window, cx);
        cx.notify();
    }

    /// The past rows as text, for a scripted run: whether the switch has them, how many rows stand in the list under the project in front and what the line at its foot says, and a line
    /// for each other project that has some (`past of NAME`). A project whose heading is folded says so, where the list draws none of its rows.
    pub(in crate::workspace) fn describe_past(&self, cx: &gpui_kit::App) -> String {
        if !self.sidebar.past {
            return "  past: off\n".to_string();
        }
        let rows = self.sidebar_rows(cx);
        let (sections, _) = self.sidebar_sections_counted(&rows, self.list_narrowed_now(), cx);
        let blocks = self.past_blocks(&sections, cx);
        // What follows the number of rows: the line at the foot and what the read left out. Every whole line of the dump ends in its newline, as the lines of a dump do.
        let tail = |block: &PastBlock| -> String {
            let foot = match block.foot {
                Foot::None => String::new(),
                Foot::More(count) => format!(" | {count} more"),
                Foot::Fewer => " | fewer".to_string(),
            };
            let cut = block.cut.map(|bound| format!(" | {}", cut_words(bound))).unwrap_or_default();
            // The sign of the border, last, so that what a script waits for before it is as it was.
            let sign = match &block.sign {
                Sign::None => String::new(),
                Sign::Plain => " | sign".to_string(),
                Sign::Of(project) => format!(" | sign of {project}"),
            };
            // What the line over the rows says, after the sign: how many there are, where that is known, and that they are put away.
            let count = block.count.as_deref().map(|count| format!(" | {count} listed in all")).unwrap_or_default();
            let away = if block.away { " | folded" } else { "" };
            [foot, cut, sign, count, away.to_string()].concat()
        };
        let mut out = match blocks.iter().find(|block| block.front) {
            Some(block) => format!("  past: on | {} rows{}\n", block.rows.len(), tail(block)),
            None if self.earlier_root().is_some_and(|root| crate::sidebar::past_place(&sections, &root).is_some_and(|(at, group)| sections[at].groups[group].folded)) => {
                "  past: on | folded\n".to_string()
            }
            None => "  past: on | none\n".to_string(),
        };
        for block in blocks.iter().filter(|block| !block.front) {
            out.push_str(&format!("  past of {}: {} rows{}\n", self.folder_label(&block.root), block.rows.len(), tail(block)));
        }
        out
    }

    /// The place the rows of the Sessions list are heard in, a stop of the Tab key (`sessions-list`): the keys of the list (`sessions_list_key`) and the pointer's move (the buttons of the
    /// rows come back once the pointer has left the spot where a press moved the rows, `pointer_over_rows`). The card's body and the list's rows are both made on it.
    fn sessions_list_div(&self, focus: &FocusHandle, cx: &mut Context<Self>) -> Stateful<gpui_kit::Div> {
        div()
            .id("card-sessions-list")
            .key_context(controls::stop_context("sessions-list"))
            .track_focus(focus)
            .tab_stop(true)
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                this.sessions_list_key(event, window, cx);
            }))
            .on_mouse_move(cx.listener(|this, event: &gpui_kit::MouseMoveEvent, _, cx| this.pointer_over_rows(event.position, cx)))
            .flex()
            .flex_col()
    }

    /// The place the rows of a project that is not in front stand in: the pointer's move of the list's rows (`pointer_over_rows`), and no stop of the Tab key and no keys of its own.
    fn sessions_glimpse_div(&self, first_ix: usize, cx: &mut Context<Self>) -> Stateful<gpui_kit::Div> {
        div().id(SharedString::from(format!("card-sessions-glimpse-{first_ix}"))).on_mouse_move(cx.listener(|this, event: &gpui_kit::MouseMoveEvent, _, cx| this.pointer_over_rows(event.position, cx))).flex().flex_col()
    }

    /// The past rows in the column: the rows that the list's window shows (and a space for the rest), and under them the line `Show N more` or `Show fewer`. `width` is how wide the column
    /// is, `top` how far down the list's content the block begins and `view` how tall the list's window is (both in the sizes the sidebar is laid out in), which say which of the rows are seen.
    /// `fade` is which edges of the list's window fade, for the rows to be as clear as the rows of the tabs over them (`sidebar_fade.rs`).
    #[allow(clippy::too_many_arguments)]
    pub(in crate::workspace) fn side_past(&self, past: &PastBlock, width: f32, top: f32, view: f32, fade: Fade, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let card = &self.files.card;
        let (items, seen) = (&past.cached.items, &past.cached.rows);
        let count = past.rows.len();
        // The keys of the list and the ring are the project in front's: the rows of the others are there to be pressed.
        let ring_here = past.front;
        let row_h = super::calm::session_row_height();
        // The rows tell the room they have from the width of the column: the list's rows stand 8 points in from the column's edge, so it is told 4 less. A tip that clears the column at
        // its right clears a list at the right edge at the left instead (`calm::beside` is told where the edge is).
        let rect = Rect::new(if self.list_at_right() { -width } else { 0.0 }, 0.0, width - 4.0, view);
        let focus = self.card_stop_handle("sessions-list", cx);
        let ringed = ring_here && focus.is_focused(window) && window.last_input_was_keyboard();
        let mut scroll_top = crate::scale::design((-f32::from(self.sidebar.scroll.offset().y)).max(0.0));
        // A key walked to a row or to the line at the foot (`walked_to`): the list is turned by the least that shows it whole and clear of the fade at the list's edge (`scroll_to_show_clear`). The
        // place of the row is worked out from the heights laid out above, because only this frame knows where it is.
        if ring_here
            && let Some(pick) = card.bring_pick.take()
            && let Some((from, high)) = past.stop_place(pick)
            && let Some(to) = scroll_to_show_clear(scroll_top, view, top + from, high)
        {
            self.sidebar.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-to * crate::scale::factor())));
            scroll_top = to;
        }
        let (vis_top, vis_bottom) = seen_of_section(scroll_top, view, Some(top + past.lead), 2.0 * row_h);
        let (first, last) = visible_run(&past.heights, vis_top, vis_bottom);
        let now = sessions::wall_now();
        // The stop of the Tab key and the keys of the list are the project in front's alone: a second place that tracked the same focus would take them from it.
        let mut list = if past.front { self.sessions_list_div(&focus, cx) } else { self.sessions_glimpse_div(past.first_ix, cx) }.px(px(SIDE));
        // The sign of the border stands over the first row, under the last tab of the group: the block is drawn after the tabs.
        if let Some(words) = past.sign.words() {
            let name = if past.front { "side-past-sign".to_string() } else { format!("side-past-sign-{}", past.first_ix) };
            let (root, chevron) = (past.root.clone(), crate::workspace::fold_turn::chevron(("side-past-turn", past.first_ix), past.away, self.theme.text_faint, window, cx));
            let line = sign_row(words, past.count.clone(), chevron, self.theme, SharedString::from(name.clone()), cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_history_fold(&root, cx)));
            list = list.child(fade.wrap(top, SIGN_H, probe::named(line, move || name.clone()).into_any_element()));
        }
        if first > 0 {
            list = list.child(div().h(px(run_laid(&past.heights, 0, first))).flex_none());
        }
        for ix in first..last {
            let at = past.rows[ix];
            let row = self.session_row(past.first_ix + ix, &items[at], &seen[at], now, rect, ringed && card.session_pick == ix, window, cx);
            list = list.child(fade.wrap(top + past.lead + run_height(&past.heights, 0, ix), past.heights[ix], row));
        }
        if last < count {
            list = list.child(div().h(px(run_laid(&past.heights, last, count))).flex_none());
        }
        if ring_here {
            card.sessions_rows_drawn.set(last - first);
        }
        let foot_top = top + past.lead + run_height(&past.heights, 0, count);
        let on_foot = ringed && card.session_pick == count;
        if past.foot != Foot::None {
            if self.sessions_are_rows() {
                list = list.child(fade.wrap(foot_top, super::FOLD_ROW_H, self.past_foot_row(past, on_foot, cx)));
            } else {
                match past.foot {
                    Foot::More(more) => list = list.child(fade.wrap(foot_top, super::FOLD_ROW_H, self.more_row(more, on_foot, cx))),
                    _ => list = list.child(fade.wrap(foot_top, super::FOLD_ROW_H, self.fewer_row(on_foot, cx))),
                }
            }
        }
        // Under the rows and their foot: the list is the newest of what the files have, and says so where the read stopped at its bound.
        let mut under = foot_top + if past.foot == Foot::None { 0.0 } else { super::FOLD_ROW_H };
        if let Some(bound) = past.cut {
            let line = probe::named(super::cut_row(bound, self.theme), || "side-past-cut".to_string()).into_any_element();
            list = list.child(fade.wrap(under, super::CUT_ROW_H, line));
            under += super::CUT_ROW_H;
        }
        // And the line that says which agents are asked for the first time, only while they are.
        if !past.reading.is_empty() {
            let line = probe::named(super::reading_row(&past.reading, self.theme), || "side-past-reading".to_string()).into_any_element();
            list = list.child(fade.wrap(under, super::CUT_ROW_H, line));
        }
        let (inner, outer) = if past.front { ("card-sessions-list".to_string(), "side-past".to_string()) } else { (format!("card-sessions-list-{}", past.first_ix), format!("side-past-{}", past.first_ix)) };
        probe::named(div().w_full().flex_none().child(probe::named(list, move || inner.clone())), move || outer.clone()).into_any_element()
    }

    /// The body of the sessions as the card of the tabs along the top holds it (`sessions_door.rs`): the head (the filter and its funnel, the accounts' chips) and the rows, in a scroll
    /// area that is the list's own handle, `view` tall (the clock that opened the card says what it is). `width` is how wide the card is.
    pub(in crate::workspace) fn earlier_card_body(&self, width: f32, view: f32, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let fade = Fade::of_scroll(&self.sidebar.scroll, view);
        self.earlier_body(width, HEAD_FLOOR, view, fade, window, cx)
    }

    /// The body of the card: the panel's head (the filter and its funnel, the accounts' chips) and its rows, one list of the stop `sessions-list` that the keys of the panel are heard at.
    /// The rows are built for what the scroll area shows (`Sight`): `above` is how far down that area's content the first row of sessions begins at least, so a few too many rows are
    /// built and never too few. The head is a sibling of the list and not inside it, so that a space or an Enter typed in the filter is no press of the list's row.
    fn earlier_body(&self, width: f32, above: f32, view: f32, fade: Fade, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(root) = self.sessions_root() else {
            return div().mx(px(SIDE)).child(self.sessions_nofolder(cx)).into_any_element();
        };
        let scroll_top = crate::scale::design((-f32::from(self.sidebar.scroll.offset().y)).max(0.0));
        let sight = Sight { scroll_top, viewport_h: view, fade, placed: above };
        // The rows tell the room they have from the width of the card, as the rows of the list do (`side_past`).
        let rect = Rect::new(if self.list_at_right() { -width } else { 0.0 }, 0.0, width - 4.0, view);
        let focus = self.card_stop_handle("sessions-list", cx);
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        let rows = self.sessions_list_div(&focus, cx).px(px(SIDE)).pb(px(8.0));
        let (rows, items) = if self.machine.is_some() && self.far.is_none() {
            let machine = self.machine.clone().unwrap_or_default();
            (rows.child(computer_gone(&machine, "sessions", "sessions-open-computers", theme, cx)), std::rc::Rc::new(Vec::new()))
        } else {
            self.earlier_section(rows, &root, rect, 0, Some(above), ringed, Some(sight), window, cx)
        };
        let head = self.sessions_head(&items, window, cx);
        // While rows are chosen the bar that does one thing to all of them stands between the head and the rows.
        let bar = self.sessions_chosen_bar(&root, cx);
        probe::named(
            div().key_context("SessionsBody").w_full().flex_none().flex().flex_col().child(head).children(bar).child(probe::named(rows, || "card-sessions-list".to_string())),
            || "side-past-body".to_string(),
        )
        .into_any_element()
    }
}
