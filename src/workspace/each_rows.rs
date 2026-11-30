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
//!
//! The same lines are the well of the panes of a tab, in either list: a tab of two panes or more has a chevron at the end of its row (under the pointer, and
//! for as long as the well is open) that unfurls a line for every pane of it, a pane at rest too, in the order of the layout. A press on a line
//! picks the pane, the x that a line has under the pointer closes that pane (as the key does), and resting on a line opens the card of the tab's panes.

use super::sidebar::{SIDE, card_may_show, row_height, second_line_ink};
use super::*;
use crate::design::{Surface, Tone};
use crate::sidebar::morph::Parts;
use crate::sidebar::{self as model, Each, Row};
use crate::design::{Form, Shaped};

/// Where the lines start, from the left edge of the row: under the title, after the room that the mark of the row has.
const INDENT: f32 = super::card::calm::ROW_INSET + tabs::DISC + super::card::calm::ROW_GAP;
/// The dot's own room, in which the ring that turns and the quiet dot both stand, so that the titles line up.
const MARK_BOX: f32 = 12.0;
/// The room of the x at the end of a line under the pointer, as the room of the x of a row is.
const LINE_CLOSE: f32 = 32.0;

/// Whether a tab of `panes` panes has the chevron that unfurls them, now: it has two or more, and the pointer is on its row or the well is open.
pub(super) fn has_chevron(panes: usize, pointed: bool, open: bool) -> bool {
    panes >= model::EACH_LEAST && (pointed || open)
}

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

    /// The lines under the row of a tab, one for each pane in the order of the layout. For the list of what goes on (the switch and the eye both on)
    /// they are the busy panes, and only when more than one is busy (`model::each_of` takes the rest away). A tab that was unfurled (`toggle_unfurl`,
    /// in either list) has a line for every one of its panes: a busy pane says what it does, and a pane at rest what the card of the tab's panes says of it.
    pub(super) fn tab_each(&self, focused: PaneId, unfurled: bool, leaves: &[PaneId], badges: &[Badge], agents: &[rail::Agent], cx: &gpui_kit::App) -> Vec<Each> {
        let busy_only = self.config.activity_each_process && self.sidebar.activity;
        if leaves.len() < model::EACH_LEAST || !(unfurled || busy_only) {
            return Vec::new();
        }
        let now = widgets::now();
        // The panes as the card of the tab says them, for the lines of the panes that are at rest.
        let at_rest = if unfurled {
            let lines: Vec<_> = leaves.iter().filter_map(|id| self.program_line(*id, true, agents, cx)).collect();
            crate::facts::pane_rows(&lines, leaves)
        } else {
            Vec::new()
        };
        leaves
            .iter()
            .filter_map(|id| {
                self.busy_line(focused, *id, badges, agents, now).or_else(|| {
                    let row = at_rest.iter().find(|row| row.pane == *id)?;
                    let words = row.word.clone().or_else(|| row.folder.clone()).unwrap_or_default();
                    Some(Each { pane: *id, title: row.name.clone(), words, status: None, focused: focused == *id })
                })
            })
            .collect()
    }

    /// The line of a pane that is busy: an agent in it, a program the list was asked to keep, or a shell that rang. None for a pane at rest.
    fn busy_line(&self, focused: PaneId, id: PaneId, badges: &[Badge], agents: &[rail::Agent], now: Instant) -> Option<Each> {
        let badge = badges.iter().find(|badge| badge.pane == id);
        let look = badge.map_or(rail::Look::Idle, |badge| badge.look);
        let wants = self.panes.get(&id).is_some_and(|pane| pane.attention || pane.seen == Some(Seen::Asking));
        let status = mark::Status::of_stop(look, wants, badge.is_some_and(|badge| badge.limit));
        let agent = agents.iter().find(|agent| agent.key == (self.machine.clone(), id));
        let line = |title: String, words: String, status| Each { pane: id, title, words, status, focused: focused == id };
        if let Some(agent) = agent {
            let reason = self.reason_of_pane(id).filter(|_| look == rail::Look::Waiting);
            let said = agent.say_with(look, agent.message.as_deref(), |view| view.line());
            let mut words = crate::reason::told_waiting(&model::second_line(look, &said, agent.task.as_deref()), reason, 160);
            // A failure that is a limit says so, and when it is over (`limit_mark`).
            if badge.is_some_and(|badge| badge.limit) {
                words = agent.message.as_deref().and_then(|said| super::limit_mark::words(said, crate::limits::now())).unwrap_or(words);
            }
            return Some(line(agent.title().to_string(), words, status));
        }
        // A pane with no agent: a program the list was asked to keep (`activity_idle`), else a shell that rang.
        let (idle, _) = self.pane_idle(id, now);
        if let (Some(name), Some(word)) = (idle.name(), idle.state_word()) {
            return Some(line(name.to_string(), word.to_string(), status.or(idle.status())));
        }
        if look != rail::Look::Idle {
            let reason = self.reason_of_pane(id).filter(|_| look == rail::Look::Waiting);
            return Some(line(tr!("Shell").to_string(), crate::reason::told(look.word(), reason, 160), status));
        }
        None
    }

    /// The chevron at the end of the row of a tab of several panes that unfurls them: drawn under the pointer, and for as long as the well is open (so that a person
    /// sees that the lines under the row are the tab's own and puts them away). None for any other tab.
    pub(super) fn side_unfurl(&self, row: &Row, pointed: bool, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let open = self.sidebar.unfurled.contains(&row.tab);
        if !has_chevron(row.panes, pointed, open) {
            return None;
        }
        let (theme, ix, id) = (self.theme, row.place, row.tab);
        let chevron = div()
            .id(("side-unfurl", id))
            .flex_none()
            .size(px(controls::ICON))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, controls::ICON_SMALL, theme.text_faint))
            .tooltip(widgets::tip(if open { tr!("Put the panes away") } else { tr!("Show the panes") }, None, None, theme))
            // The press is the chevron's: the row under it is not pressed as well.
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.toggle_unfurl(id, cx);
            }));
        Some(probe::named(chevron, move || format!("side-unfurl-{ix}")).into_any_element())
    }

    /// A press on the chevron of a tab: the well of its panes opens when it was shut, and shuts when it was open.
    pub(super) fn toggle_unfurl(&mut self, tab: u64, cx: &mut Context<Self>) {
        if !self.sidebar.unfurled.remove(&tab) {
            self.sidebar.unfurled.insert(tab);
        }
        cx.notify();
    }

    /// The tabs that are not there any more, and the tabs that have one pane again, have no well: it is shut for the next time they have panes to list.
    pub(super) fn forget_gone_wells(&mut self) {
        if !self.sidebar.unfurled.is_empty() {
            let kept: Vec<u64> = self.tabs.iter().filter(|tab| self.float.panes(tab).len() >= model::EACH_LEAST).map(|tab| tab.id).collect();
            self.sidebar.unfurled.retain(|id| kept.contains(id));
        }
    }

    /// The group of lines under the row of a tab: a column of quiet lines, indented to where the row's title starts, one for each busy pane. A group that is going (the panes
    /// stopped, so the row no longer has lines) is drawn from the lines the list kept of it, for as long as it has any clearness (`MorphMemory::lines_of`). While the group is
    /// on its way in or out it is a box as tall as `parts` says and as clear, cut at its end: the lines come out from under the name, and the rows after it slide.
    pub(super) fn side_each(&self, row: &Row, parts: &Parts, beside: bool, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let ix = row.place;
        let kept;
        let shown: &[Each] = if model::each_of(row).is_empty() {
            kept = self.sidebar.morph.lines_of(row.tab);
            kept.as_slice()
        } else {
            model::each_of(row)
        };
        let lines: Vec<gpui_kit::AnyElement> = shown.iter().enumerate().map(|(n, each)| self.side_each_line(row, n, each, beside, window, cx)).collect();
        let group = div().w_full().flex_none().flex().flex_col().children(lines);
        let group = if parts.moving { group.h(px(parts.each_height)).overflow_hidden().opacity(parts.each_clear) } else { group };
        probe::named(group, move || format!("side-each-{ix}")).into_any_element()
    }

    /// One line of the group: the dot, what the pane is, how it stands. A press picks the tab and gives the pane the keyboard; a tab carried over
    /// the line is told to the list as it is over the row of its tab (below its middle, so that a drop is after the tab). `beside` is what `side_row` says of it: the card of a line of the list
    /// stands beside the list.
    fn side_each_line(&self, row: &Row, n: usize, each: &Each, beside: bool, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (ix, id, pane) = (row.place, row.tab, each.pane);
        // Whether the pointer is on the line: the x of a line is built for as long as it is, and not before, as the x of a row is.
        let pointed = window.use_keyed_state(("side-each-pointed", u64::from(pane)), cx, |_, _| false);
        let under_pointer = *pointed.read(cx);
        let close = under_pointer.then(|| {
            div().relative().flex_none().w(px(LINE_CLOSE)).h_full().child(div().absolute().inset_0().flex().items_center().justify_end().child(probe::named(
                controls::small_button(("side-well-close", u64::from(pane)), assets::CLOSE, theme).on(Tone::Ground).lifted().tip(tr!("Close pane"), None).on_click(
                    cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.request_close_pane(pane, false, window, cx);
                    }),
                ),
                move || format!("side-well-close-{ix}-{n}"),
            )))
        });
        // What the tab knows of its panes is the card that opens when a line is rested on, as it is for the row (never while a menu of the tabs is open, nor while a tab is carried).
        let menu_open = self.sidebar.menu.is_some() || self.mark_menu.is_some();
        let card = card_may_show(false, menu_open, cx.has_active_drag()).then(|| self.facts_card(ix, each.title.clone(), Some(each.words.clone()), cx)).flatten().map(|build| self.counted_card(build));
        let (card, listed) = if beside { (None, card.map(|build| Rc::new(build) as beside_card::Build)) } else { (card, None) };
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
            .shaped(Form::Control)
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
            }))
            .children(close)
            .when_some(card, |this, card| this.hoverable_tooltip(card));
        // The pointer is told by the box that holds the line, which is the line's own: the line itself keeps the tone that it takes when it is pointed at. The same box tells the window
        // where the pointer rests, for the card that stands beside the list (`beside_card.rs`).
        self.beside_box(
            div().id(("side-each-pointer", u64::from(pane))).w_full().flex_none().flex().flex_col(),
            beside_card::Key::Line(u64::from(pane)),
            pointed,
            listed,
            cx,
        )
        .child(probe::named(line, move || format!("side-each-{ix}-{n}")))
        .into_any_element()
    }

    /// The palette command: the other of the two, saved like the switch of Settings, Appearance.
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
