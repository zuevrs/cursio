//! The Branch view drawn (the plan is `branch_view`): one block that the panel shows above the files of its Branch scope, and that a popover
//! shows from the chip over the field where the panel has no room. Every part has one fixed height and every line is cut with an ellipsis,
//! so `branch_view::height` is the height the block takes (the list of files under it is laid out by that), and the same block is drawn
//! in both places.
//!
//! The colours follow the calm rules: his own lane in the accent and the base's in the faint ink (the owner's picture has his lane blue and
//! the base's grey), the state dots in the tokens for dots (`waiting`, `done`, `danger`), the words that say a state in the pair that
//! reads as text (`warn`, `ok`), and the commits of the base that clash with the branch lie on a tint of `warn`. There is no line round
//! anything and the one button is the one fill.

use super::*;
use crate::chat_ui::branch_dot;
use crate::workspace::card::branch_view::{self, Plan, Tone};

const HEAD: f32 = 28.0;
const VERDICT: f32 = 24.0;
const ROW: f32 = 24.0;
const LINE: f32 = 22.0;
const FOOT: f32 = 36.0;

/// The colour of words that say how a thing stands: the pair that reads as text, and never the colour of a dot.
fn word_colour(tone: Tone, theme: Theme) -> gpui_kit::Hsla {
    match tone {
        Tone::Waiting => theme.warn,
        Tone::Done => theme.ok,
        Tone::Danger => theme.danger,
        Tone::Quiet => theme.text_dim,
    }
}

/// What a commit of the base that clashes with the branch lies on.
fn clash_tint(theme: Theme) -> gpui_kit::Hsla {
    crate::theme::mix(theme.raised, theme.warn, 0.14)
}

/// Where the lanes of the graph run: the base's at the left and his at the right of a narrow gutter, each a hairline 1.5 pt wide.
const GUTTER: f32 = 18.0;
const BASE_X: f32 = 5.0;
const HIS_X: f32 = 13.0;
const LANE_LINE: f32 = 1.5;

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
        branch_view::plan(&facts, problem.as_deref())
    }

    /// The block of the Branch view. `in_popover` is for the buttons (the sheet of a pull request stands over the panel and has no panel
    /// to stand over there) and for the names that scripts know the parts by. `conflicts` is what the hover on the count of conflicts tells.
    pub(in crate::workspace) fn branch_block(&self, plan: &Plan, root: &Path, in_popover: bool, conflicts: Option<(String, String)>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let head = div()
            .flex_none()
            .h(px(HEAD))
            .px(px(design::SM))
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
            .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_dim).child(plan.head.state));
        let words = div()
            .min_w_0()
            .truncate()
            .text_size(px(12.0))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_color(word_colour(plan.verdict.tone, theme))
            .child(SharedString::from(plan.verdict.words.clone()));
        // The count of conflicts says, rested on, the two sides of each place (what the probe read of the files).
        let words = match conflicts {
            Some((title, body)) if plan.verdict.conflicts.is_some() => {
                probe::named(div().id("branch-conflicts").min_w_0().child(words).tooltip(widgets::tip_with(title, body, theme)), || "branch-conflicts".to_string()).into_any_element()
            }
            _ => words.into_any_element(),
        };
        let verdict = div()
            .flex_none()
            .h(px(VERDICT))
            .px(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(widgets::dot(branch_dot(plan.verdict.tone, theme), 7.0))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(format!("Into {}", plan.base))))
            .child(words);
        let mut block = div().flex_none().w_full().flex().flex_col().pb(px(8.0)).child(probe::named(head, || "branch-head".to_string())).child(probe::named(verdict, || "branch-verdict".to_string()));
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
            let row = div()
                .id(("branch-row", ix))
                .flex_none()
                .h(px(ROW))
                .mx(px(design::XS))
                .px(px(design::SM))
                .flex()
                .items_center()
                .gap(px(design::SM))
                .rounded(px(design::R_SMALL))
                .when(clash.is_some(), |row| row.bg(clash_tint(theme)))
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
                        .rounded(px(design::R_SMALL))
                        .bg(crate::theme::mix(theme.raised, theme.warn, 0.28))
                        .text_size(px(11.0))
                        .text_color(theme.warn)
                        .child(SharedString::from(count.to_string()))
                }));
            block = block.child(probe::named(row, move || format!("branch-row-{ix}")));
        }
        if let Some(earlier) = plan.earlier.as_ref() {
            block = block.child(div().flex_none().h(px(LINE)).px(px(design::SM + design::XS)).flex().items_center().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(earlier.clone())));
        }
        if let Some(checks) = plan.checks.as_ref() {
            block = block.child(probe::named(
                div().flex_none().h(px(LINE)).px(px(design::SM)).flex().items_center().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(checks.clone())),
                || "branch-checks".to_string(),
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
                    .px(px(design::SM))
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
        let tip = self.branch_conflict_tip(root);
        Some((self.branch_block(&plan, root, false, tip, cx), branch_view::height(&plan)))
    }

    /// The Branch view as a popover over the field of a Thread, standing on the chip it opened from, where the panel has no room. A click
    /// beside it, or Escape, puts it away.
    pub(in crate::workspace) fn render_branch_popover(&self, size: (f32, f32), cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let pop = self.files.card.ship.popover.as_ref()?;
        let root = self.branch_folder_of(pop.pane)?;
        let plan = self.branch_plan_of(&root, cx)?;
        let theme = self.theme;
        let width = (size.0 - 16.0).clamp(240.0, 340.0);
        // The chip says where it was drawn in real points; the window is laid out in design points.
        let left = crate::scale::design(f32::from(pop.from.left())).min(size.0 - width - 8.0).max(8.0);
        let bottom = (size.1 - crate::scale::design(f32::from(pop.from.top())) + 6.0).max(8.0);
        let tip = self.branch_conflict_tip(&root);
        let block = self.branch_block(&plan, &root, true, tip, cx);
        let card = popover_kit::surface(theme)
            .absolute()
            .left(px(left))
            .bottom(px(bottom))
            .w(px(width))
            .p(px(0.0))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .child(block);
        let focus = self.files.card.ship.focus.clone();
        Some(
            div()
                .id("branch-popover-layer")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| this.branch_close(window, cx)))
                .when_some(focus, |layer, focus| {
                    layer.track_focus(&focus).on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.ship_key(event, window, cx)))
                })
                .child(popover_kit::arrive(card, "branch-popover"))
                .into_any_element(),
        )
    }
}
