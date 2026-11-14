//! The lines of what each busy pane of a tab is doing, under the tab's name (`activity_each_process`, `build117` t2).
//!
//! The eye of the vertical tabs lists a tab once and says on its second line how the pane that speaks for it stands. With the switch on, a tab
//! where more than one pane is busy (an agent in it, a pane that rang, and with `activity_idle` a program that runs or ended unseen) is its
//! name on one line and, under it, one quiet line for each busy pane: the dot of how it stands, what the pane is (the agent's name, or the
//! program), and how it stands in the words of the second line. A tab with one busy pane, or with none, is the row it always was, and so is
//! every tab of the full list: the lines are for the list of what goes on only, where a row is already two lines.
//!
//! The lines are no rows of the model's list: `sidebar::Each` is data on a row, the group under the row is one element of the list with the
//! height of its lines (`side_each_height`), and a press on a line asks the window for the tab and then for that pane.

use super::sidebar::{SIDE, row_height, second_line_ink};
use super::*;
use crate::design::{self, Surface, Tone};
use crate::sidebar::{self as model, Each, Row};

/// Where the lines start, from the left edge of the row: under the title, after the room that the mark of the row has.
const INDENT: f32 = controls::MD + tabs::DISC + 10.0;
/// The dot's own room, in which the ring that turns and the quiet dot both stand, so that the titles line up.
const MARK_BOX: f32 = 12.0;

/// How high a group of `count` lines is, each `line` high.
pub(super) fn group_height(count: usize, line: f32) -> f32 {
    count as f32 * line
}

impl Workspace {
    /// How high one line of a group is: a row of one line of the list, whatever the density is.
    pub(super) fn each_line_height() -> f32 {
        row_height(false, false)
    }

    /// How high the group under this row is: none for a row that has no lines.
    pub(super) fn side_each_height(&self, row: &Row) -> f32 {
        group_height(model::each_of(row).len(), Self::each_line_height())
    }

    /// The busy panes of a tab, one line each in the order of the layout, for the list of what goes on: none unless the switch and the eye are
    /// both on and more than one pane is busy (`model::each_of` takes the rest away).
    pub(super) fn tab_each(&self, focused: PaneId, leaves: &[PaneId], badges: &[Badge], agents: &[rail::Agent]) -> Vec<Each> {
        if !self.config.activity_each_process || !self.sidebar.activity || leaves.len() < model::EACH_LEAST {
            return Vec::new();
        }
        let now = widgets::now();
        leaves
            .iter()
            .filter_map(|id| {
                let badge = badges.iter().find(|badge| badge.pane == *id);
                let look = badge.map_or(rail::Look::Idle, |badge| badge.look);
                let wants = self.panes.get(id).is_some_and(|pane| pane.attention || pane.seen == Some(Seen::Asking));
                let status = mark::Status::of_stop(look, wants, badge.is_some_and(|badge| badge.limit));
                let agent = agents.iter().find(|agent| agent.key == (self.machine.clone(), *id));
                let line = |title: String, words: String, status| Each { pane: *id, title, words, status, focused: focused == *id };
                if let Some(agent) = agent {
                    let reason = self.reason_of_pane(*id).filter(|_| look == rail::Look::Waiting);
                    let said = agent.say_with(look, agent.message.as_deref(), |view| view.line());
                    let mut words = crate::reason::told_waiting(&model::second_line(look, &said, agent.task.as_deref()), reason, 160);
                    // A failure that is a limit says so, and when it is over (`limit_mark`).
                    if badge.is_some_and(|badge| badge.limit) {
                        words = agent.message.as_deref().and_then(|said| super::limit_mark::words(said, crate::limits::now())).unwrap_or(words);
                    }
                    return Some(line(agent.title().to_string(), words, status));
                }
                // A pane with no agent: a program the list was asked to keep (`activity_idle`), else a shell that rang.
                let (idle, _) = self.pane_idle(*id, now);
                if let (Some(name), Some(word)) = (idle.name(), idle.state_word()) {
                    return Some(line(name.to_string(), word.to_string(), status.or(idle.status())));
                }
                if look != rail::Look::Idle {
                    let reason = self.reason_of_pane(*id).filter(|_| look == rail::Look::Waiting);
                    return Some(line("Shell".to_string(), crate::reason::told(look.word(), reason, 160), status));
                }
                None
            })
            .collect()
    }

    /// The group of lines under the row of a tab: a column of quiet lines, indented to where the row's title starts, one for each busy pane.
    pub(super) fn side_each(&self, row: &Row, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let ix = row.place;
        let lines: Vec<gpui_kit::AnyElement> =
            model::each_of(row).iter().enumerate().map(|(n, each)| self.side_each_line(row, n, each, window, cx)).collect();
        probe::named(div().w_full().flex_none().flex().flex_col().children(lines), move || format!("side-each-{ix}")).into_any_element()
    }

    /// One line of the group: the dot, what the pane is, how it stands. A press picks the tab and gives the pane the keyboard; a tab carried over
    /// the line is told to the list as it is over the row of its tab (below its middle, so that a drop is after the tab).
    fn side_each_line(&self, row: &Row, n: usize, each: &Each, _window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (ix, id, pane) = (row.place, row.tab, each.pane);
        // The line of a pane that stands in the tab in front, whose Thread has its live line up, is told by that line: its loader stands still (A829).
        let mark = match each.status {
            Some(status) => mark::alone_in(status, row.front && self.pane_line_up(pane, cx), theme, ("side-each-mark", u64::from(pane) as usize)),
            None => widgets::dot(theme.text_faint, 5.0).into_any_element(),
        };
        let ink = if each.focused && row.front { theme.text } else { theme.text_dim };
        let weight = if each.focused && row.front { gpui_kit::FontWeight::MEDIUM } else { gpui_kit::FontWeight::NORMAL };
        let line = div()
            .id(("side-each", u64::from(pane)))
            .mx(px(SIDE))
            .pl(px(INDENT - MARK_BOX - controls::SM))
            .pr(px(controls::SM))
            .h(px(Self::each_line_height()))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .rounded(px(design::R_CONTROL))
            .cursor_pointer()
            .hover_tone(&theme, Tone::Ground)
            .pressed_tone(&theme, Tone::Ground)
            .child(div().flex_none().size(px(MARK_BOX)).flex().items_center().justify_center().child(mark))
            .child(
                div()
                    .min_w_0()
                    .flex_shrink(1.0)
                    .max_w_1_2()
                    .truncate()
                    .text_size(px(12.5))
                    .font_weight(weight)
                    .text_color(ink)
                    .child(SharedString::from(each.title.clone())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.5))
                    .line_height(px(15.0))
                    .text_color(second_line_ink(each.status, theme))
                    .child(SharedString::from(each.words.clone())),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_each(ix, pane, event.modifiers(), window, cx);
            }))
            .on_drag_move::<DraggedTab>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<DraggedTab>, _, cx| {
                let inside = event.bounds.contains(&event.event.position);
                let carried = event.drag(cx).id;
                this.hook_over(carried, id, ix, inside, 1.0, cx);
            }))
            .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                cx.stop_propagation();
                this.hook_drop(carried, ix, cx);
            }));
        probe::named(line, move || format!("side-each-{ix}-{n}")).into_any_element()
    }

    /// The palette command: the other of the two, saved like the switch of Settings, Rail.
    pub(super) fn toggle_each_process(&mut self, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::Setting(Pick::ActivityEachProcess(!self.config.activity_each_process)));
    }

    /// A line of a group was pressed: the tab it is under comes to the front as a press on its row does, and the pane has the keyboard.
    pub(super) fn click_each(&mut self, ix: usize, pane: PaneId, modifiers: gpui_kit::Modifiers, window: &mut Window, cx: &mut Context<Self>) {
        self.click_tab(ix, modifiers, false, window, cx);
        if self.tabs.get(self.active).is_some_and(|tab| self.float.holds(tab, pane)) {
            self.focus_pane(pane, window, cx);
        }
    }
}
