//! The Branch view drawn (the plan is `branch_view`): one block that the panel shows above the files of its Branch scope, and that a popover
//! shows from the chip over the field where the panel has no room. Every part has one fixed height and every line is cut with an ellipsis,
//! so `branch_view::height` is the height the block takes (the list of files under it is laid out by that), and the same block is drawn
//! in both places. The popover is a CARD (`design::card`: 12 points of room all round, the corner of a panel): the block stands in it with
//! no room of its own at the sides, and each commit has its age at the right and the fork row the base's name as a small tag, which the
//! panel's rows do not have (`branch_view::card_height` is the card's height).
//!
//! The colours follow the calm rules: his own lane in the accent and the base's in the faint ink (the owner's picture has his lane blue and
//! the base's grey), the state dots and the mark of the verdict in the tokens for dots (`waiting`, `done`, `danger`), the words that say a state in the pair that
//! reads as text (`warn`, `ok`), and the commits of the base that clash with the branch lie on a tint of `warn`. There is no line round
//! anything and the one button is the one fill.

use super::*;
use crate::chat_ui::branch_dot;
use crate::design::card as anatomy;
use gpui_kit::component::{Disableable as _, Sizable as _, switch::Switch};
use crate::workspace::card::branch_view::{self, Mark, Plan, Tone};
use crate::workspace::card::commit_page;
use crate::design::{Form, Lit, Shaped};

const HEAD: f32 = 28.0;
const VERDICT: f32 = 24.0;
const ROW: f32 = 24.0;
const LINE: f32 = 22.0;
const DRAFT: f32 = 28.0;
const FOOT: f32 = 36.0;
/// The tag of the fork row: 16 points high and at most 88 across.
const TAG_HIGH: f32 = 16.0;
const TAG_MOST: f32 = 88.0;
/// The line under the view in the panel's Branch scope: one row, and over it a hairline.
const BRANCH_LINE: f32 = 32.0;
/// The small switch of the kit, as the loop's rows draw it (28 by 16: beside the full one of 36 the name `Fix failing checks and comments`
/// no longer fits the panel's 244 points and lost its last word to an ellipsis), the line of a loop row that holds the name and the switch,
/// and a line of the words under it that say what it does.
const SWITCH: (f32, f32) = (28.0, 16.0);
const LOOP_TOP_LINE: f32 = 20.0;
const LOOP_HINT_LINE: f32 = 14.0;

/// The colour of words that say how a thing stands: the pair that reads as text, and never the colour of a dot.
fn word_colour(tone: Tone, theme: Theme) -> gpui_kit::Hsla {
    match tone {
        Tone::Waiting => theme.warn,
        Tone::Done => theme.ok,
        Tone::Danger => theme.danger,
        Tone::Quiet => theme.text_dim,
    }
}

/// What a commit of the base that clashes with the branch lies on: the amber over `ground`, the fill of what the block stands on.
fn clash_tint(ground: gpui_kit::Hsla, theme: Theme) -> gpui_kit::Hsla {
    crate::theme::mix(ground, theme.warn, 0.14)
}

/// Where the parts of the block stand from its sides, in points. The panel's block fills the panel's width and keeps its own room. In the
/// popover the block stands in a card, which has `anatomy::PAD` all round, so what is written begins at the edge of what the card holds, the
/// graph is `XS` in from it, and the tint of a row reaches `XS` outside of its text, into the room of the card.
struct Room {
    /// The head, the checks line and the foot at both sides, and the right end of the verdict.
    edge: f32,
    /// Where the lanes of the graph begin: the left of the verdict row and of the line of earlier commits (a row puts its own room there).
    graph: f32,
    /// A row: its margin at both sides (below zero its tint reaches out of the block), and its room inside at the left and at the right.
    row: (f32, f32, f32),
}

const PANEL_ROOM: Room = Room { edge: design::SM, graph: design::XS + design::SM, row: (design::XS, design::SM, design::SM) };
const CARD_ROOM: Room = Room { edge: 0.0, graph: design::XS, row: (-design::XS, design::SM, design::XS) };

/// Where the lanes of the graph run: the base's at the left and his at the right of a narrow gutter, each a hairline 1.5 pt wide.
const GUTTER: f32 = 18.0;
const BASE_X: f32 = 5.0;
const HIS_X: f32 = 13.0;
const LANE_LINE: f32 = 1.5;

/// The mark before `Into main` (`branch_view::mark`) is 14 points across and stands in the column of the lanes, centred on the base's, with
/// a dotted line of its colour down to the dot of the first commit. The text of its row then begins where the subjects of the commits do:
/// the verdict row is `Room::graph` in from the edge, where the rows put their own gutter.
const MARK: f32 = 14.0;

/// A round thing of the mark: a disc of the colour, or a ring of it with nothing inside. The one place the mark is made round.
fn round(colour: gpui_kit::Hsla, size: f32, ring: bool) -> gpui_kit::Div {
    let shape = div().flex_none().size(px(size)).flex().items_center().justify_center().shaped(Form::Press);
    if ring { shape.border_2().border_color(colour) } else { shape.bg(colour) }
}

/// The `!` in a disc: a bar over a point, 2 points wide.
fn bang(ink: gpui_kit::Hsla) -> gpui_kit::Div {
    div().flex().flex_col().items_center().gap(px(1.5)).child(div().w(px(2.0)).h(px(5.0)).bg(ink)).child(div().size(px(2.0)).bg(ink))
}

/// The mark and its dotted line, in a box the width of the gutter and as high as the verdict row: the mark is centred on the base's lane
/// (the column the lanes run in), and three points of its colour lie between it and the dot of the first commit, on his lane where the
/// newest commit is his and on the base's where it is not (none where there is no commit). Nothing here takes room from a row: the points
/// stand over the first row's top without moving it.
fn mark_gutter(plan: &Plan, mark: Mark, colour: gpui_kit::Hsla) -> gpui_kit::AnyElement {
    let ink = widgets::on_tint(colour);
    let disc = match mark {
        Mark::Ready => round(colour, MARK, false).child(glyph(assets::CHECK, controls::ICON_SMALL, ink)),
        Mark::Conflicts | Mark::Failing => round(colour, MARK, false).child(bang(ink)),
        Mark::Waiting | Mark::Quiet => round(colour, MARK, true),
    };
    let mut column = div()
        .relative()
        .flex_none()
        .w(px(GUTTER))
        .h(px(VERDICT))
        .child(probe::named(div().absolute().left(px(BASE_X - MARK / 2.0)).top(px((VERDICT - MARK) / 2.0)).child(disc), || "branch-mark".to_string()));
    if let Some(first) = plan.rows.first() {
        let (x0, y0) = (BASE_X, VERDICT / 2.0);
        let (x1, y1) = (if first.lane == gitops::Lane::Branch { HIS_X } else { BASE_X }, VERDICT + ROW / 2.0);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let length = (dx * dx + dy * dy).sqrt();
        // From just outside the disc to just short of the dot (7 points across), a point at the first, the third and the fifth sixth.
        let (from, to) = (MARK / 2.0 + 1.5, length - 3.5 - 1.5);
        for sixth in [1.0, 3.0, 5.0] {
            let at = from + (to - from) * sixth / 6.0;
            let (x, y) = (x0 + dx / length * at, y0 + dy / length * at);
            column = column.child(round(colour.opacity(0.7), 2.0, false).absolute().left(px(x - 1.0)).top(px(y - 1.0)));
        }
    }
    column.into_any_element()
}

/// One row's piece of the graph, as in the owner's picture: the line of each lane (`lanes`: his, then the base's) where it runs through the
/// row (from its newest commit down to the commit where the branch left the base, where his lane is bridged across to the base's), and the
/// dot of this commit on its own lane, in the colour it is given.
fn gutter(plan: &Plan, ix: usize, lanes: (gpui_kit::Hsla, gpui_kit::Hsla), dot: gpui_kit::Hsla) -> gpui_kit::AnyElement {
    let (his, base) = lanes;
    let rows = &plan.rows;
    let fork = rows.iter().position(|line| line.fork).unwrap_or(rows.len().saturating_sub(1));
    let run = |lane: gitops::Lane, x: f32, colour: gpui_kit::Hsla| {
        let first = rows.iter().position(|line| line.lane == lane)?;
        if ix < first || ix > fork {
            return None;
        }
        let top = if ix == first { ROW / 2.0 } else { 0.0 };
        let bottom = if ix == fork { ROW / 2.0 } else { ROW };
        (bottom > top).then(|| div().absolute().left(px(x - LANE_LINE / 2.0)).top(px(top)).w(px(LANE_LINE)).h(px(bottom - top)).bg(colour))
    };
    let own = rows[ix].lane == gitops::Lane::Branch;
    let x = if own { HIS_X } else { BASE_X };
    let bridge = ix == fork && rows.iter().any(|line| line.lane == gitops::Lane::Branch);
    div()
        .relative()
        .flex_none()
        .w(px(GUTTER))
        .h(px(ROW))
        .children(run(gitops::Lane::Base, BASE_X, base.opacity(0.5)))
        .children(run(gitops::Lane::Branch, HIS_X, his.opacity(0.55)))
        .when(bridge, |gutter| gutter.child(div().absolute().left(px(BASE_X)).top(px(ROW / 2.0 - LANE_LINE / 2.0)).w(px(HIS_X - BASE_X)).h(px(LANE_LINE)).bg(his.opacity(0.55))))
        .child(div().absolute().left(px(x - 3.5)).top(px((ROW - 7.0) / 2.0)).child(widgets::dot(dot, 7.0)))
        .into_any_element()
}

/// The small grey tag of the fork row: the base's name on a fill that is a step off the card's own towards the ink (lighter on a dark card,
/// darker on a light one), cut with an ellipsis where the name is long. A chip that holds words is a rectangle of the ladder.
fn base_tag(name: String, ground: gpui_kit::Hsla, theme: Theme) -> gpui_kit::Div {
    div()
        .flex_none()
        .max_w(px(TAG_MOST))
        .h(px(TAG_HIGH))
        .px(px(design::SM - 2.0))
        .truncate()
        .shaped(Form::Chip)
        .bg(crate::theme::mix(ground, theme.text, 0.08))
        .text_size(px(11.0))
        .line_height(px(TAG_HIGH))
        .text_color(theme.text_dim)
        .child(SharedString::from(name))
}

impl Workspace {
    /// The plan of the Branch view for a folder, as the window knows it now; none where there is nothing to show.
    pub(in crate::workspace) fn branch_plan_of(&self, root: &Path, cx: &gpui_kit::App) -> Option<Plan> {
        // The Board's sheet is the one place that merges, and it is for the folder of a Task.
        let merge_door = self.task_here(cx).is_some_and(|here| here.root == root);
        let facts = self.branch_facts_of(root, merge_door)?;
        let problem = match facts.pr {
            Some(Err(error)) => Some(ship::explain(error).0),
            _ => None,
        };
        let open = matches!(facts.pr, Some(Ok(Some(pr))) if pr.state == gitops::PrState::Open);
        let has_pr = matches!(facts.pr, Some(Ok(Some(_))));
        let mut plan = branch_view::plan(&facts, problem.as_deref())?;
        // Why each failing check failed, as GitHub holds it, where that was read (b3396).
        plan.failing = self.branch_notes_of(root);
        // The pull request that looks after itself: its switches are for an open pull request (and the squash is made on this computer); one
        // that is no longer open keeps the section only while the loop has a line to say of how it ended (`Merged`).
        if has_pr && let Some(view) = self.loop_view_of(root).filter(|view| open || view.line.is_some()) {
            plan.looking = Some(branch_view::loop_section(&view, open));
        }
        // A change of the draft that GitHub has not answered yet: its button says so and answers nothing (`branch_draft`).
        if let Some(row) = plan.draft.as_mut() {
            row.busy = self.files.card.ship.folders.get(root).is_some_and(|folder| folder.changing());
        }
        Some(plan)
    }

    /// One failing check under the line about the checks (b3396): its name, the first notes that GitHub holds for it (a file and a line, and the words; each is cut to the one line it has, and the whole
    /// of it stands in the tip when it is rested on) and `More on GitHub` where there are more, which opens the check's own page. Every row is as tall as the line about the checks, as `parts` counts.
    fn notes_block(&self, section: &branch_notes::Failing, fx: usize, edge: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let name = div()
            .flex_none()
            .h(px(LINE))
            .px(px(edge))
            .flex()
            .items_center()
            .text_size(px(11.5))
            .font_weight(crate::theme::medium())
            .text_color(theme.text_dim)
            .child(div().min_w_0().truncate().child(SharedString::from(section.name.clone())));
        let mut column = div().flex_none().flex().flex_col().child(probe::named(name, move || format!("branch-notes-{fx}")));
        for (ix, note) in section.notes.iter().enumerate() {
            let tip = (if note.place.is_empty() { section.name.clone() } else { note.place.clone() }, note.words.clone());
            let ink = if note.level == gitops::annotations::Level::Failure { theme.text_dim } else { theme.text_faint };
            let row = div()
                .id(("branch-note", fx * 100 + ix))
                .flex_none()
                .h(px(LINE))
                .px(px(edge))
                .flex()
                .items_center()
                .gap(px(design::XS))
                .text_size(px(11.5))
                .children((!note.place.is_empty()).then(|| div().flex_none().max_w(px(120.0)).truncate().text_color(theme.text_faint).child(SharedString::from(note.place.clone()))))
                .child(div().flex_1().min_w_0().truncate().text_color(ink).child(SharedString::from(note.words.clone())))
                .tooltip(widgets::tip_with(tip.0, tip.1, theme));
            column = column.child(probe::named(row, move || format!("branch-note-{fx}-{ix}")));
        }
        if let Some(address) = section.more.clone() {
            let more = div()
                .id(("branch-notes-more", fx))
                .flex_none()
                .h(px(LINE))
                .px(px(edge))
                .flex()
                .items_center()
                .text_size(px(11.5))
                .text_color(theme.text_dim)
                .cursor_pointer()
                .hover(move |row| row.text_color(theme.text))
                .child(SharedString::from(tr!("More on GitHub")))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ship_open_url(&address, cx)));
            column = column.child(probe::named(more, move || format!("branch-notes-more-{fx}")));
        }
        column.into_any_element()
    }

    /// The two switches of the loop and the one line under them (see `pr_loop`): each switch is a row with its name and the switch on one
    /// line and what it does under them, and the line has the dot of how the loop stands, in the colour of a dot and the words in the colour
    /// of words.
    fn loop_block(&self, section: &branch_view::LoopSection, root: &Path, edge: f32, in_card: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let switch_row = |row: &branch_view::LoopSwitch, cx: &mut Context<Self>| {
            let (which, at, on, enabled) = (row.which, root.to_path_buf(), row.on, row.enabled);
            let name = row.which.probe();
            let own = {
                let at = at.clone();
                cx.listener(move |this, flipped: &bool, _, cx| {
                    cx.stop_propagation();
                    this.loop_turn(&at, which, *flipped, cx);
                })
            };
            let around = cx.listener(move |this, _: &ClickEvent, _, cx| this.loop_turn(&at, which, !on, cx));
            // The box that the pointer finds the switch in is 24 points high round the 20 of the drawn control, as every switch of the window
            // has (`controls::hit_box`), and a press on the points that are only the box's turns the switch too. One that cannot be turned (the
            // pull request is over) is drawn as it was left and answers nothing.
            //
            // A press does not move the keyboard, and the switch is no stop of the Tab key (Tab belongs to the terminal): the Switch of the
            // library is a stop of its own that takes the keyboard when it is pressed, and drawn inert, as it is once the pull request is
            // merged, it gives the keyboard to nobody, so that no key of the window (a new tab, the palette) answered until the pointer had
            // pressed in a pane. The capture phase is the one that is before the Switch's own press, which is what takes the keyboard.
            let control = probe::named(
                controls::hit_box(name, SWITCH)
                    .capture_any_mouse_down(|_, window, _| window.prevent_default())
                    .when(enabled, |hit| hit.cursor_pointer().on_click(around))
                    .child(Switch::new(SharedString::from(format!("{name}-switch"))).small().tab_stop(false).checked(on).accessibility_label(row.label).disabled(!enabled).on_click(own)),
                move || name.to_string(),
            );
            // Its name and the switch on one line, and what it does under both, as wide as the block is: a name fits beside the (small)
            // switch at the panel's width, and the words that say the cap need the room under it (two lines at most, cut with an ellipsis).
            div()
                .flex_none()
                .h(px(branch_view::LOOP_ROW))
                .px(px(edge))
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(2.0))
                .child(
                    div()
                        .flex_none()
                        .h(px(LOOP_TOP_LINE))
                        .flex()
                        .items_center()
                        .gap(px(design::SM))
                        .child(div().flex_1().min_w_0().truncate().text_size(px(11.0)).text_color(theme.text).child(row.label))
                        .child(control),
                )
                .child(
                    div()
                        .flex_none()
                        .w_full()
                        .h(px(2.0 * LOOP_HINT_LINE))
                        .min_w_0()
                        .line_clamp(2)
                        .text_ellipsis()
                        .text_size(px(11.0))
                        .line_height(px(LOOP_HINT_LINE))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(row.hint.clone())),
                )
        };
        let mut column = div().flex_none().flex().flex_col();
        column = column.child(switch_row(&section.fix, cx)).child(switch_row(&section.merge, cx));
        if let Some(line) = section.line.as_ref() {
            // As many rows of 14 points between 4 and 4 as the words need, to three (a refusal says what GitHub said, and that is what the
            // person needs): the dot stands at the middle of the first row, and an ellipsis comes only after the last.
            column = column.child(probe::named(
                div()
                    .flex_none()
                    .h(px(branch_view::loop_line_height(&line.words, in_card)))
                    .px(px(edge))
                    .py(px(4.0))
                    .flex()
                    .items_start()
                    .gap(px(design::SM))
                    .child(div().flex_none().mt(px(3.5)).child(widgets::dot(branch_dot(line.tone, theme), 7.0)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .line_clamp(branch_view::LOOP_LINE_ROWS)
                            .text_ellipsis()
                            .text_size(px(11.5))
                            .line_height(px(LOOP_HINT_LINE))
                            .text_color(word_colour(line.tone, theme))
                            .child(SharedString::from(line.words.clone())),
                    ),
                || "branch-loop-line".to_string(),
            ));
        }
        probe::named(column, || "branch-loop".to_string()).into_any_element()
    }

    /// The block of the Branch view. `in_popover` is for the buttons (the sheet of a pull request stands over the panel and has no panel
    /// to stand over there) and for the names that scripts know the parts by. `conflicts` is what the hover on the count of conflicts tells.
    pub(in crate::workspace) fn branch_block(&self, plan: &Plan, root: &Path, in_popover: bool, conflicts: Option<(String, String)>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // The popover is a card (`in_popover`): the block has no room of its own at the sides, and the fill it stands on is the card's.
        let (room, ground) = if in_popover { (CARD_ROOM, theme.overlay) } else { (PANEL_ROOM, theme.raised) };
        let head = div()
            .flex_none()
            .h(px(HEAD))
            .px(px(room.edge))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(SharedString::from(plan.head.title.clone())),
            )
            .children(plan.head.number.clone().map(|number| div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(number))))
            .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_dim).child(plan.head.state))
            // The title and the description of a pull request that is open are changed in a sheet over the panel, which a popover has no panel for.
            .when(!in_popover && plan.draft.is_some(), |head| {
                head.child(probe::named(
                    controls::small_button("branch-edit", assets::PENCIL, theme)
                        .tooltip(widgets::tip_for_icon(tr!("Edit title and description"), None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_edit_pr(window, cx))),
                    || "branch-edit".to_string(),
                ))
            });
        let words = div()
            .min_w_0()
            .truncate()
            .text_size(px(12.0))
            .font_weight(crate::theme::medium())
            .text_color(word_colour(plan.verdict.tone, theme))
            .child(SharedString::from(plan.verdict.words.clone()));
        // The count of conflicts says, rested on, the two sides of each place (what the probe read of the files).
        let words = match conflicts {
            Some((title, body)) if plan.verdict.conflicts.is_some() => {
                probe::named(div().id("branch-conflicts").min_w_0().child(words).tooltip(widgets::tip_with(title, body, theme)), || "branch-conflicts".to_string()).into_any_element()
            }
            _ => words.into_any_element(),
        };
        // The mark has the colour the dot had: the token of the verdict's tone.
        let mark = branch_view::mark(&plan.verdict, &plan.base);
        // `Into main` is the door of the menu of the branches that the view can be compared with, for a branch that has no pull request (a pull request goes into GitHub's base).
        let into_words = SharedString::from(tr_f!("Into {base}", base = plan.base));
        let into = if plan.pick {
            let at = root.to_path_buf();
            probe::named(
                div()
                    .id("branch-base")
                    .min_w_0()
                    .h(px(20.0))
                    .px(px(design::XS))
                    .ml(px(-design::XS))
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .cursor_pointer()
                    .lit(&theme, Lit::Chip)
                    .tooltip(widgets::tip(tr!("Compare with another branch"), None, None, theme))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.branch_base_pick_menu(&at, event.position(), window, cx)))
                    .child(div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_dim).child(into_words))
                    .child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, theme.text_faint)),
                || "branch-base".to_string(),
            )
            .into_any_element()
        } else {
            div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_dim).child(into_words).into_any_element()
        };
        let verdict = div()
            .flex_none()
            .h(px(VERDICT))
            .pl(px(room.graph))
            .pr(px(room.edge))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(mark_gutter(plan, mark, branch_dot(plan.verdict.tone, theme)))
            .child(into)
            .when(plan.pick, |row| row.child(div().flex_1()))
            .child(words);
        // The panel's block keeps a gap below its last part; the card's room is there in the card.
        let below = if in_popover { 0.0 } else { 8.0 };
        let mut block = div().flex_none().w_full().flex().flex_col().pb(px(below)).child(probe::named(head, || "branch-head".to_string())).child(probe::named(verdict, || "branch-verdict".to_string()));
        // accent: own-colour — the dots of his own commits in the graph, his lane blue and the base's grey as in the owner's picture of the Branch view
        let his_lane = theme.accent;
        for (ix, line) in plan.rows.iter().enumerate() {
            let own = line.lane == gitops::Lane::Branch;
            let clash = line.clashes;
            let ink = if own || clash.is_some() { theme.text } else { theme.text_dim };
            // His commits are blue, a commit of the base that clashes with them is amber, and the rest of the base's are grey.
            let dot = if own {
                his_lane
            } else if clash.is_some() {
                branch_dot(Tone::Waiting, theme)
            } else {
                theme.text_faint
            };
            let (opened_root, opened_oid) = (root.to_path_buf(), line.oid.clone());
            let row = div()
                .id(("branch-row", ix))
                .flex_none()
                .h(px(ROW))
                .mx(px(room.row.0))
                .pl(px(room.row.1))
                .pr(px(room.row.2))
                .flex()
                .items_center()
                .gap(px(design::SM))
                .cursor_pointer()
                .lit(&theme, Lit::Chip)
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    // Command (Control on a PC) picks the commit to be compared with another; a plain press opens the commit, as it always did.
                    if crate::keymap::windows::secondary(&event.modifiers()) {
                        this.branch_compare_press(&opened_root, &opened_oid, window, cx);
                    } else {
                        this.branch_commit_open(&opened_root, &opened_oid, cx);
                    }
                }))
                .when(clash.is_some(), |row| row.bg(clash_tint(ground, theme)))
                .child(gutter(plan, ix, (his_lane, theme.text_faint), dot))
                .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(if line.fork { theme.text_faint } else { ink }).child(SharedString::from(line.subject.clone())))
                .children(clash.map(|count| {
                    div()
                        .flex_none()
                        .h(px(16.0))
                        .min_w(px(16.0))
                        .px(px(5.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .shaped(Form::Chip)
                        .bg(crate::theme::mix(ground, theme.warn, 0.28))
                        .text_size(px(11.0))
                        .text_color(theme.warn)
                        .child(SharedString::from(count.to_string()))
                }))
                // The commit that waits for the one it is compared with says so.
                .children((self.branch_compare_marked(root) == Some(line.oid.as_str())).then(|| probe::named(base_tag(tr!("From").to_string(), ground, theme), || "branch-compare-from".to_string())))
                // The card says more of each commit: the base's name where the branch left it, and how long ago each was written.
                .children(line.tag.clone().filter(|_| in_popover).map(|tag| probe::named(base_tag(tag, ground, theme), || "branch-tag".to_string())))
                .children(line.age.clone().filter(|_| in_popover).map(|age| {
                    probe::named(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(age)), move || format!("branch-age-{ix}"))
                }));
            block = block.child(probe::named(row, move || format!("branch-row-{ix}")));
        }
        if let Some(earlier) = plan.earlier.as_ref() {
            block = block.child(div().flex_none().h(px(LINE)).px(px(room.graph)).flex().items_center().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(earlier.clone())));
        }
        if let Some(checks) = plan.checks.as_ref() {
            block = block.child(probe::named(
                div().flex_none().h(px(LINE)).px(px(room.edge)).flex().items_center().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(checks.clone())),
                || "branch-checks".to_string(),
            ));
        }
        // Under it, why each failing check failed, as GitHub holds it (b3396).
        for (fx, section) in plan.failing.iter().enumerate() {
            block = block.child(self.notes_block(section, fx, room.edge, cx));
        }
        if let Some(section) = plan.looking.as_ref() {
            block = block.child(self.loop_block(section, root, room.edge, in_popover, cx));
        }
        if let Some(draft) = plan.draft.as_ref() {
            // What it is at the left and, quiet (words and a tone under the pointer, no fill: the foot's button is the one fill), what to make it at the right.
            let (button, busy) = (draft.button, draft.busy);
            let at = root.to_path_buf();
            let control = small_button(button.probe(), if busy { tr!("Working\u{2026}") } else { button.label() }, false, theme)
                .when(!busy, |control| control.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.branch_do(button, &at, in_popover, window, cx))));
            block = block.child(probe::named(
                div()
                    .flex_none()
                    .h(px(DRAFT))
                    .px(px(room.edge))
                    .flex()
                    .items_center()
                    .gap(px(design::SM))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(draft.words)))
                    .child(probe::named(control, move || button.probe().to_string())),
                || "branch-draft-row".to_string(),
            ));
        }
        if let Some(foot) = plan.foot.as_ref() {
            let button = foot.button.map(|button| {
                let root = root.to_path_buf();
                probe::named(
                    small_button(button.probe(), button.label(), true, theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.branch_do(button, &root, in_popover, window, cx))),
                    move || button.probe().to_string(),
                )
            });
            block = block.child(probe::named(
                div()
                    .flex_none()
                    .h(px(FOOT))
                    .px(px(room.edge))
                    .flex()
                    .items_center()
                    .gap(px(design::SM))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(word_colour(foot.tone, theme)).child(SharedString::from(foot.words.clone())))
                    .children(button),
                || "branch-foot".to_string(),
            ));
        }
        probe::named(block, || "branch-view".to_string()).into_any_element()
    }

    /// What the Branch view shows above the files of the panel's Branch scope, and the height it takes (the rows of the list under it are
    /// laid out by that).
    pub(in crate::workspace) fn branch_panel_block(&self, root: &Path, cx: &mut Context<Self>) -> Option<(gpui_kit::AnyElement, f32)> {
        let plan = self.branch_plan_of(root, cx)?;
        // Two commits that were picked to be compared stand in place of the view the same way, as one page of the files that differ between them (`compare_block`).
        if let Some(page) = self.compare_page_of(root, &plan, None) {
            return Some((self.compare_block(&page, root, false, cx), super::compare_page::height(&page)));
        }
        // A commit that a person opened stands in place of the view, as one page that lists every file it changed (`commit_block`).
        if let Some(page) = self.commit_page_of(root, &plan, None) {
            return Some((self.commit_block(&page, root, false, cx), commit_page::height(&page)));
        }
        let tip = self.branch_conflict_tip(root);
        Some((self.branch_block(&plan, root, false, tip, cx), branch_view::height(&plan)))
    }

    /// The words of the one line under the Branch view, where the panel's Branch scope is the view and that line: the view is there (it is
    /// what the line stands under) and the files that the branch changed are known. None otherwise, and the scope then keeps the list of
    /// the files that it always had (`ship_list`, and `ship_visual_rows` for the keys).
    pub(in crate::workspace) fn branch_line_of(&self) -> Option<String> {
        if self.files.card.changes_scope != ReviewScope::BranchVsBase {
            return None;
        }
        let root = self.files.tree.as_ref()?.root();
        // The same plan as the panel draws the view from: the door of the merge and the words of what is the matter change no more than
        // its foot, and the view is there or it is not.
        branch_view::plan(&self.branch_facts_of(root, false)?, None)?;
        let read = self.files.card.ship.read.as_ref().filter(|read| read.root == root)?;
        Some(branch_view::changed_line_of(read.branch_changes.as_ref()?))
    }

    /// The hairline and the one line under the view (`branch_line_of`) in `words`, dim, with the robot's menu at its right end: the one
    /// door of the list that the line does not drop (the review of the files that the branch changed is asked from it, as it was). The
    /// door is clear until the line is pointed at (`calm::when_pointed`, as the buttons of a row are) and lies over the end of the words
    /// then, on the panel's own ground with a short fade at its start: the words keep all the room that the panel has (at its usual
    /// 244 points a line of three digits would be cut short by a button that stood beside it), and nothing moves when the door comes.
    pub(in crate::workspace) fn branch_line_block(&self, words: String, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let group = SharedString::from("branch-line-row");
        let veil = gpui_kit::linear_gradient(
            90.0,
            gpui_kit::linear_color_stop(design::fade(theme.raised, 0.0), 0.0),
            gpui_kit::linear_color_stop(theme.raised, 1.0),
        );
        // Two doors lie over the end of the line when it is pointed at: the one of the sheet that cleans up branches (a quiet door of a thing
        // that is done now and then), and the robot's menu at the very end, where it always was.
        let clean = probe::named(
            controls::icon_button("branch-cleanup", assets::GIT_BRANCH, theme)
                .tooltip(widgets::tip(tr!("Clean up branches"), Some(tr!("Merged branches and those without an upstream")), None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_cleanup_branches(window, cx))),
            || "branch-cleanup".to_string(),
        );
        let door = calm::when_pointed(
            div()
                .absolute()
                .top_0()
                .right_0()
                .h_full()
                .flex()
                .items_center()
                .child(div().w(px(design::SM)).h_full().bg(veil))
                .child(div().h_full().flex().items_center().bg(theme.raised).child(clean).children(self.ask_agent_button(cx))),
            group.clone(),
        );
        div()
            .flex_none()
            .px(px(design::SM))
            .flex()
            .flex_col()
            .child(probe::named(design::divider(&theme, design::Tone::Raised), || "branch-rule".to_string()))
            .child(probe::named(
                div()
                    .group(group)
                    .relative()
                    .flex_none()
                    .h(px(BRANCH_LINE))
                    .flex()
                    .items_center()
                    .child(probe::named(
                        div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(words)),
                        || "branch-words".to_string(),
                    ))
                    .child(door),
                || "branch-line".to_string(),
            ))
            .into_any_element()
    }

    /// The Branch view as a popover over the field of a Thread, standing on the chip it opened from, where the panel has no room; under the chip where the chip is too high in the window to leave room
    /// over it. A click beside it, or Escape, puts it away.
    pub(in crate::workspace) fn render_branch_popover(&self, size: (f32, f32), cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let pop = self.files.card.ship.popover.as_ref()?;
        let root = self.branch_folder_of(pop.pane)?;
        let plan = self.branch_plan_of(&root, cx)?;
        let theme = self.theme;
        let width = (size.0 - 16.0).clamp(240.0, 340.0);
        // The chip says where it was drawn in real points; the window is laid out in design points.
        let left = crate::scale::design(f32::from(pop.from.left())).min(size.0 - width - 8.0).max(8.0);
        let chip = (crate::scale::design(f32::from(pop.from.top())), crate::scale::design(f32::from(pop.from.bottom())));
        let tip = self.branch_conflict_tip(&root);
        // The card has the page of a commit too, with the first files of it and how many it leaves out (`commit_page::MOST_IN_CARD`).
        let (block, high) = match (self.compare_page_of(&root, &plan, Some(commit_page::MOST_IN_CARD)), self.commit_page_of(&root, &plan, Some(commit_page::MOST_IN_CARD))) {
            (Some(page), _) => (self.compare_block(&page, &root, true, cx), super::compare_page::card_height(&page)),
            (None, Some(page)) => (self.commit_block(&page, &root, true, cx), commit_page::card_height(&page)),
            (None, None) => (self.branch_block(&plan, &root, true, tip, cx), branch_view::card_height(&plan)),
        };
        // A card of the anatomy (`design::card`): the corner of a panel, the floating tone and the edge, and 12 points of room all round. A
        // click on it is its own: it does not reach the layer that puts the popover away.
        let card = anatomy::frame(&theme, design::Tone::Floating)
            .absolute()
            .left(px(left))
            .w(px(width))
            // Every part of the block has one fixed height, so the card is as tall as the plan says and the same on every frame.
            .h(px(high))
            .p(px(anatomy::PAD))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .child(block);
        let card = match stand(chip, high, size.1) {
            Stand::Over(bottom) => card.bottom(px(bottom)),
            Stand::Under(top) => card.top(px(top)),
        };
        let card = probe::named(card, || "branch-card".to_string());
        let focus = self.files.card.ship.focus.clone();
        Some(
            div()
                .id("branch-popover-layer")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                // The chip that opened the popover is under the layer: a second press on it is the layer's, which puts the popover away, and
                // the chip does not hear it and open the popover again (b471). A wheel goes on to the Thread.
                .block_mouse_except_scroll()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| this.branch_close(window, cx)))
                .when_some(focus, |layer, focus| {
                    layer.track_focus(&focus).on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.ship_key(event, window, cx)))
                })
                .child(popover_kit::arrive(card, "branch-popover"))
                .into_any_element(),
        )
    }
}

/// Where the card of the popover stands against the chip that it opened from, in design points.
#[derive(Debug, PartialEq)]
pub(in crate::workspace) enum Stand {
    /// With its foot this far from the window's foot.
    Over(f32),
    /// With its top this far from the window's top.
    Under(f32),
}

/// Where a card `high` tall stands in a window `window` high, for a chip that was drawn from `chip.0` to `chip.1`. The card stands with its foot 6 points over the chip where the window has room for it
/// there. The chip in a pane's head is high in the window, and says only where it was pressed (a point, at the middle of the chip): a card stood over it would be drawn out of the window with its
/// controls out of reach, so it hangs under the chip instead, clear of the half of the chip below the press, and in the window as far as the window's height allows.
pub(in crate::workspace) fn stand(chip: (f32, f32), high: f32, window: f32) -> Stand {
    let (top, bottom) = chip;
    if top - 6.0 - high >= 8.0 {
        Stand::Over((window - top + 6.0).max(8.0))
    } else {
        Stand::Under((bottom + crate::controls::HIT / 2.0 + 6.0).min(window - high - 8.0).max(8.0))
    }
}

#[cfg(test)]
mod stand_tests {
    use super::*;

    /// A card of the height that a plan with a pull request has, and a window that it fits in.
    const HIGH: f32 = 278.0;
    const WINDOW: f32 = 700.0;

    #[test]
    fn the_card_stands_over_a_chip_that_leaves_room_over_it() {
        let Stand::Over(foot) = stand((600.0, 624.0), HIGH, WINDOW) else { panic!("a chip low in the window has room over it") };
        assert!(WINDOW - foot <= 600.0 && WINDOW - foot - HIGH >= 0.0, "the card ends over the chip and is in the window: its foot is {foot} from the window's");
    }

    #[test]
    fn the_card_hangs_under_a_chip_that_is_too_high_to_leave_room_over_it_and_stays_in_the_window() {
        // The chip in the head of a pane at the top: pressed at its middle, which is the whole box that it gives.
        let Stand::Under(top) = stand((65.0, 65.0), HIGH, WINDOW) else { panic!("a chip high in the window has no room over it") };
        assert!(top > 65.0 && top + HIGH <= WINDOW, "the card is under the press and ends in the window: its top is {top}");
        // In a window too short for the card under the chip, it is never put over the window's top.
        let Stand::Under(top) = stand((65.0, 65.0), HIGH, 280.0) else { panic!("a chip high in the window has no room over it") };
        assert!(top >= 0.0, "the card begins in the window: {top}");
    }
}
