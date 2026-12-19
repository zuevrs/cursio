//! The list at the side that a plugin gives, drawn (`plugin_list.rs` asks for it and keeps it).
//!
//! What the plugin's document says is the order, the groups with their names, a quieter line of its own words under a Thread's title, a short badge with a tone and the stacks; everything else on a
//! row is the window's: the mark and its dot, the title (the plugin's own where it gave one), the ink of the front row, the hover, the ring of the keyboard, the menu of the tab on a right press, a
//! double press that renames, the Tab key's one stop. The type, the heights, the paddings and the headings are the window's own list's (`sidebar.rs`), so that the two lists stand in one column and
//! a person cannot tell by the look which of them is drawn but by its order.
//!
//! The rows are laid out in one pass and drawn in a second, only the ones in sight and a little over (the list's windowing: a plugin's list of six hundred lines is as light as the window's own).
//! The scroll is the plugin list's own handle, so the window's list keeps the place it had.

use super::plugin_list::{Frame, Place, pane_of, tab_of, thread_id};
use super::plugin_list_slots::Slots;
use super::plugins::{chip_ink, look_of};
use super::sidebar::{FOOT_SIDE, HEAD_GAP, HEADING, HEADING_TOP, LIST_END, NO_AGENT_FILLS, NO_ROWS, SIDE, fade, row_height, row_in_view, title_ink};
use super::*;
use crate::design::{self, Form, Shaped, Tone};
use crate::plugin_list::document::{self, Doc, Line};
use crate::plugin_list::snapshot::Known;
use crate::plugin_proto::{PluginStatus, Tone as WordTone};
use crate::sidebar::{self as model, Row};

/// How far a line stands in for each level of groups it is in, in points; a stack of Threads stands in by `NEST_IN`, as the window's own helpers do.
pub(super) const GROUP_IN: f32 = 8.0;
/// How tall a line of the plugin's own words is: the height of a line of the strips at the foot.
pub(super) const TEXT_LINE: f32 = 24.0;
/// The size of the little words (the line of words, the badge and the count of a folded group): the list's quiet size.
pub(super) const SMALL: f32 = 11.0;
/// The gap between a heading's name and what stands at its end.
const HEAD_GAP_AFTER: f32 = 7.0;

/// The document as the window draws it: only the Threads that are in the window's list now and that what is typed in the foot keeps.
pub(super) fn shown_doc(doc: &Doc, frame: &Frame) -> Doc {
    doc.narrowed(&|thread| tab_of(thread).is_some_and(|tab| frame.kept.contains(&tab)), !frame.filtering)
}

/// The tabs that came into the list after the plugin was asked (and that what is typed keeps): drawn after the plugin's own rows until it has answered again, so that a Thread that was just opened is
/// never missing from the list.
pub(super) fn newcomers(known: &Known, frame: &Frame) -> Vec<u64> {
    frame.in_list.iter().copied().filter(|tab| frame.kept.contains(tab) && !known.has_thread(&thread_id(*tab))).collect()
}

/// One line of the list as it is laid out.
enum Item {
    Group { id: String, title: String, folded: bool, depth: u8, count: usize },
    Thread { line: Box<document::Row>, at: usize, depth: u8, stack: u8 },
    Text { text: String, tone: WordTone, depth: u8 },
    Empty { filtering: bool },
}

impl Item {
    /// How tall the line is, in design points.
    fn height(&self) -> f32 {
        match self {
            Item::Group { .. } => HEADING,
            Item::Thread { line, .. } => row_height(line.note.is_some(), false),
            Item::Text { .. } => TEXT_LINE,
            Item::Empty { .. } => NO_ROWS,
        }
    }
}

impl Workspace {
    /// The rows of the plugin's list, in the place of the window's own, as far as the window's list is drawn at all: none where the plugin has not answered, has failed or is not chosen. `view_height` is
    /// how tall the list's window is.
    pub(super) fn plugin_list_rows(&self, view_height: f32, window: &mut Window, cx: &mut Context<Self>) -> Option<Vec<gpui_kit::AnyElement>> {
        let place = self.plugin_side_place(cx)?;
        let standing = self.plugin_state.lists.providers.get(&place)?.active()?;
        let frame = self.plugin_frame(cx);
        let slots = self.plugin_list_slots(cx);
        let doc = shown_doc(&standing.doc, &frame);
        let mut items: Vec<Item> = Vec::new();
        for line in doc.lines(&|id, said| self.plugin_fold(&place, id, said)) {
            match line {
                Line::Group { id, title, folded, depth, count } => items.push(Item::Group { id: id.to_string(), title: title.to_string(), folded, depth, count }),
                Line::Thread { row, depth, stack } => {
                    if let Some(at) = tab_of(&row.thread).and_then(|tab| frame.by_tab.get(&tab)) {
                        items.push(Item::Thread { line: Box::new(document::Row { items: Vec::new(), ..row.clone() }), at: *at, depth, stack });
                    }
                }
                Line::Text { text, tone, depth } => items.push(Item::Text { text: text.to_string(), tone, depth }),
            }
        }
        for tab in newcomers(&standing.known, &frame) {
            if let Some(at) = frame.by_tab.get(&tab) {
                let line = document::Row { thread: thread_id(tab), pane: None, title: None, note: None, badge: None, tone: WordTone::Neutral, items: Vec::new() };
                items.push(Item::Thread { line: Box::new(line), at: *at, depth: 0, stack: 0 });
            }
        }
        let has_rows = items.iter().any(|item| matches!(item, Item::Thread { .. }));
        if !has_rows {
            match doc.empty.clone().filter(|_| !frame.filtering) {
                Some(text) => items.push(Item::Text { text, tone: WordTone::Neutral, depth: 0 }),
                None if !items.iter().any(|item| matches!(item, Item::Text { .. })) => items.push(Item::Empty { filtering: frame.filtering }),
                None => {}
            }
        }

        // Where each line stands: the list is counted by what this screen holds each length to (`laid`).
        let top_gap = if matches!(items.first(), Some(Item::Group { .. })) { 0.0 } else { crate::scale::laid(HEAD_GAP) };
        let heights: Vec<f32> = items.iter().map(|item| crate::scale::laid(item.height())).collect();
        let want = LIST_END + top_gap + heights.iter().sum::<f32>();
        let mut tops = Vec::with_capacity(items.len());
        let mut y = top_gap;
        for h in &heights {
            tops.push(y);
            y += h;
        }
        let at_of = |wanted: Option<u64>| {
            let wanted = wanted?;
            items.iter().enumerate().find_map(|(n, item)| match item {
                Item::Thread { at, .. } if frame.rows[*at].tab == wanted => Some((tops[n], heights[n])),
                _ => None,
            })
        };
        let front = frame.rows.iter().find(|row| row.front).map(|row| row.tab);
        let picked = self.rail_pick(window, cx);
        self.plugin_list_reveal(&self.plugin_state.lists.shown_front, front, at_of(front), view_height);
        self.plugin_list_reveal(&self.plugin_state.lists.shown_pick, picked, at_of(picked), view_height);

        let scroll = &self.plugin_state.lists.scroll;
        let max_scroll = (want - view_height).max(0.0);
        let view_top = (-crate::scale::design(f32::from(scroll.offset().y))).clamp(0.0, max_scroll);
        let fade = fade::Fade::of_scroll(scroll, view_height);
        // The one row that the Tab key stops at: the tab in front, or the first row when the plugin's list has left that one out.
        let stop = front.filter(|tab| at_of(Some(*tab)).is_some()).or_else(|| items.iter().find_map(|item| if let Item::Thread { at, .. } = item { Some(frame.rows[*at].tab) } else { None }));

        let mut list: Vec<gpui_kit::AnyElement> = Vec::new();
        let mut spacer = top_gap;
        let mut headings = 0;
        let flush = |list: &mut Vec<gpui_kit::AnyElement>, spacer: &mut f32| {
            if *spacer > 0.0 {
                list.push(div().w_full().h(px(std::mem::take(spacer))).flex_none().into_any_element());
            }
        };
        for (n, item) in items.iter().enumerate() {
            let (top, h) = (tops[n], heights[n]);
            if !row_in_view(top, h, view_top, view_height) {
                spacer += h;
                if matches!(item, Item::Group { .. }) {
                    headings += 1;
                }
                continue;
            }
            flush(&mut list, &mut spacer);
            let element = match item {
                Item::Group { id, title, folded, depth, count } => {
                    let heading = self.plugin_heading(&place, headings, id, title, *folded, *depth, *count, window, cx);
                    headings += 1;
                    heading
                }
                Item::Thread { line, at, depth, stack } => self.plugin_thread_row(&frame.rows[*at], line, *depth, *stack, stop == Some(frame.rows[*at].tab), &slots, window, cx),
                Item::Text { text, tone, depth } => self.plugin_text_line(n, text, *tone, *depth),
                Item::Empty { filtering } => self.plugin_empty_block(*filtering),
            };
            list.push(fade.wrap(top, h, element));
        }
        flush(&mut list, &mut spacer);
        Some(list)
    }

    /// Scrolls the plugin's list once, so that the row `at` (where it stands from the top of the list and how tall it is) is whole and clear of the fade at the edge, each time `key` changes: a person who
    /// scrolled away is left where they went until the tab in front, or the one that the keys picked, is another.
    fn plugin_list_reveal(&self, seen: &std::cell::Cell<Option<u64>>, key: Option<u64>, at: Option<(f32, f32)>, view: f32) {
        if seen.replace(key) == key {
            return;
        }
        let Some((top, height)) = at else { return };
        let scroll = &self.plugin_state.lists.scroll;
        let offset = scroll.offset();
        let current = crate::scale::design(f32::from(offset.y));
        if let Some(to) = fade::scroll_to_show(top + current, height, view, current) {
            scroll.set_offset(point(offset.x, crate::scale::px(to)));
        }
    }

    /// The heading of a group: its name in the type of the window's own headings, the hairline to the end of the line, and a chevron that folds it under the pointer (and, folded, how many Threads it
    /// holds). A press folds or opens it; what the person pressed is the window's memory, over what the plugin said.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plugin_heading(&self, place: &Place, at: usize, id: &str, title: &str, folded: bool, depth: u8, count: usize, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let pointed = window.use_keyed_state(("plugin-heading-pointed", at), cx, |_, _| false);
        let under_pointer = *pointed.read(cx);
        // Asked for in every frame so that a fold is seen when it is made (`fold_turn`), the chevron is drawn while the pointer is on the heading or the group is folded.
        let chevron = super::fold_turn::chevron(("plugin-fold-turn", at), folded, theme.text_faint, window, cx);
        let shown = under_pointer || folded;
        let (place, group) = (place.clone(), id.to_string());
        let heading = div()
            .id(("plugin-heading", at))
            .relative()
            .mx(px(SIDE))
            .pl(px(super::card::calm::ROW_INSET + f32::from(depth) * GROUP_IN))
            .pr(px(super::card::calm::ROW_INSET))
            .h(px(HEADING))
            .pt(px(HEADING_TOP))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(HEAD_GAP_AFTER))
            .text_size(px(12.0))
            .font_weight(crate::theme::medium())
            .text_color(theme.text_dim)
            .cursor_pointer()
            .active(move |style| style.text_color(theme.text))
            .child(div().min_w_0().truncate().child(SharedString::from(title.to_string())))
            .child(probe::named(div().flex_1().min_w(px(design::SM)).h(px(1.0)).bg(design::line(&theme, Tone::Ground)), move || format!("plugin-heading-line-{at}")))
            .when(folded, |heading| heading.child(div().flex_none().text_size(px(SMALL)).text_color(theme.text_faint).child(SharedString::from(count.to_string()))))
            .when(shown, |heading| heading.child(probe::named(div().flex_none().child(chevron), move || format!("plugin-fold-chevron-{at}"))))
            .on_hover(move |now, _, cx| {
                pointed.update(cx, |pointed, cx| {
                    if *pointed != *now {
                        *pointed = *now;
                        cx.notify();
                    }
                });
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.plugin_toggle_fold(&place, &group, folded, cx)));
        probe::named(heading, move || format!("plugin-heading-{at}")).into_any_element()
    }

    /// The row of a Thread: the window's own row of the tab at its place, with the plugin's words where it gave some, and at the end of the title's line the icons that the add-ons that the person chose put
    /// in the room that the list leaves (`slots`, `plugin_list_slots.rs`). `stop` says that the Tab key stops at this row.
    #[allow(clippy::too_many_arguments)]
    fn plugin_thread_row(&self, row: &Row, line: &document::Row, depth: u8, stack: u8, stop: bool, slots: &Slots, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (id, ix) = (row.tab, row.place);
        let surface = Tone::Ground;
        let (title_size, line_size) = self.list_text();
        let height = row_height(line.note.is_some(), false);
        let front = row.front;
        let selected = self.is_chosen(id);
        let field = self.renaming.as_ref().filter(|renaming| renaming.tab == id).map(|renaming| renaming.field.clone());
        let renaming = field.is_some();
        let status = model::status_of(row).or_else(|| row.idle.status());
        let menu_open = self.sidebar.menu.is_some() || self.mark_menu.is_some();
        let words = line.title.clone().unwrap_or_else(|| row.title.clone());
        let title = match field {
            Some(field) => div()
                .flex_1()
                .min_w_0()
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                    "enter" => {
                        cx.stop_propagation();
                        this.finish_rename(true, true, window, cx);
                    }
                    "escape" => {
                        cx.stop_propagation();
                        this.finish_rename(false, true, window, cx);
                    }
                    _ => {}
                }))
                .child(field)
                .into_any_element(),
            None => {
                let ink = title_ink(row, front || selected, theme);
                let weight = if front { crate::theme::medium() } else { gpui_kit::FontWeight::NORMAL };
                super::name_and_rest::name_and_rest(title_size, controls::SM, (SharedString::from(words.clone()), ink, weight), None, ("plugin-title", ix)).into_any_element()
            }
        };
        let note = line.note.clone().filter(|_| !renaming).map(|note| {
            let tone = if line.tone == WordTone::Neutral { super::sidebar::row_line_ink(row, status, theme) } else { chip_ink(look_of(Some(line.tone)), &theme) };
            probe::named(
                div().min_w_0().truncate().text_size(px(line_size)).line_height(px(model::morph::LINE)).text_color(tone).child(SharedString::from(note)),
                move || format!("plugin-note-{ix}"),
            )
        });
        let badge = line.badge.clone().filter(|_| !renaming).map(|badge| {
            let ink = if line.tone == WordTone::Neutral { theme.text_faint } else { chip_ink(look_of(Some(line.tone)), &theme) };
            probe::named(div().flex_none().text_size(px(SMALL)).text_color(ink).child(SharedString::from(badge)), move || format!("plugin-badge-{ix}"))
        });
        let mark = probe::named(mark::tile(20.0, row.tint, row.face.clone(), status, theme, ("plugin-mark", id)), move || format!("plugin-mark-{ix}"));
        let pin = row.pinned.then(|| div().flex_none().child(glyph(assets::PIN, controls::ICON_SMALL, theme.text_faint)));
        let tip = match &line.note {
            Some(note) => format!("{words}\n{note}"),
            None => words.clone(),
        };
        // The first level of groups is where the window's own rows stand under a project's heading; a stack stands in as the window's helpers do.
        let carried_in = f32::from(depth.saturating_sub(1)) * GROUP_IN + f32::from(stack) * super::nest_rows::NEST_IN;
        let pane = line.pane.as_deref().and_then(pane_of);
        // The icons of the add-ons run their command for the pane that the row names, else for the one in front of its tab.
        let icons = if renaming { Vec::new() } else { self.plugin_slot_icons(ix, pane.or_else(|| self.tabs.get(ix).map(|tab| tab.focused)), slots, cx) };
        let body = div()
            .id(("plugin-row", id))
            .relative()
            .w_full()
            .pl(px(super::card::calm::ROW_INSET + carried_in))
            .pr(px(super::card::calm::ROW_INSET))
            .h(px(height))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(model::fan::GAP))
            .rounded_by(design::row_corner(height))
            .cursor_pointer()
            .when(front || selected, |this| this.bg(design::selected_row(&theme, surface)));
        let body = controls::lit_on(body, ElementId::from(("plugin-row", id)), front || selected, design::row_corner(height), surface, &theme, window, cx);
        let body = body
            .when(!renaming, |this| {
                this.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    let keys = event.modifiers();
                    let plain_press = !(keys.platform || keys.shift || keys.control || keys.alt);
                    if let Some(pane) = pane.filter(|_| plain_press && event.click_count() < 2) {
                        // The exact jump: the Thread comes to the front and the pane that the plugin named has the keyboard.
                        this.chosen.clear();
                        this.select_tab_at(ix, window, cx);
                        this.focus_pane(pane, window, cx);
                    } else {
                        this.click_tab(ix, keys, event.click_count() >= 2, window, cx);
                    }
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_tab_menu(id, event.position, window, cx);
                    }),
                )
            })
            .when(!menu_open, |this| this.tooltip(widgets::tip_of(tip.clone(), None, theme)))
            .child(mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(div().flex().items_center().gap(px(controls::XS)).child(div().flex_1().min_w_0().child(title)).children(pin).children(badge).children(icons))
                    .children(note),
            );
        let body = probe::named(body, move || format!("plugin-row-{ix}"));
        // The row of the tab in front is the one stop of the Tab key that the list has, and the arrow keys are heard at it, as in the window's own list.
        let body = if stop && !renaming {
            let focus = self.card_stop_handle(&format!("side-tab-{ix}"), cx);
            self.rail_stop(body, &focus, ix, cx)
        } else {
            body
        };
        let body = body.when(!renaming && self.rail_ring_on(id, window, cx), |this| {
            this.child(probe::named(
                div().absolute().top_0().left_0().size_full().rounded_by(design::row_corner(height)).shadow(design::focus_ring(&theme)),
                move || format!("plugin-ring-{ix}"),
            ))
        });
        div().mx(px(SIDE)).flex_none().child(body).into_any_element()
    }

    /// A line of the plugin's own words that nothing opens: the quiet size of the list, in the ink of its tone.
    pub(super) fn plugin_text_line(&self, at: usize, text: &str, tone: WordTone, depth: u8) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ink = if tone == WordTone::Neutral { theme.text_faint } else { chip_ink(look_of(Some(tone)), &theme) };
        let line = div()
            .mx(px(SIDE))
            .pl(px(super::card::calm::ROW_INSET + f32::from(depth.saturating_sub(1)) * GROUP_IN))
            .pr(px(super::card::calm::ROW_INSET))
            .h(px(TEXT_LINE))
            .flex_none()
            .flex()
            .items_center()
            .text_size(px(SMALL))
            .text_color(ink)
            .child(div().min_w_0().truncate().child(SharedString::from(text.to_string())));
        probe::named(line, move || format!("plugin-text-{at}")).into_any_element()
    }

    /// The block that says nothing is left: the window's own words, as its own list says them.
    fn plugin_empty_block(&self, filtering: bool) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let block = if filtering {
            controls::state_block(controls::Phase::Empty, controls::Room::Panel, tr!("No tab matches"), &theme).icon(assets::SEARCH).hint(tr!("Try fewer words"))
        } else {
            controls::state_block(controls::Phase::Empty, controls::Room::Panel, tr!("No agent is running here"), &theme).icon(assets::BOT).hint(tr!(NO_AGENT_FILLS))
        };
        div().mx(px(SIDE)).child(block.named("side-empty")).into_any_element()
    }

    /// The strip under the rows that says why the plugin's list is not there, when the window's own is drawn because it failed (an error, a document that was refused, no answer in time) or its plugin is
    /// not running: the words, what the plugin said as the tip, `Try again` where trying again can help, and `Use the standard list`, which takes the choice out of the file. None while all is well, and
    /// for a plugin that was turned off (nothing failed then: the list is the window's, as the person left it).
    pub(super) fn plugin_list_strip(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        use super::list_limits::{LINE, TOP, WORDS};
        let chosen = self.plugin_side_chosen(cx)?;
        let plugin = self.plugins.iter().find(|plugin| plugin.id == chosen.plugin)?;
        let name = super::plugins::shown_name(plugin).to_string();
        let (words, why, again) = match &plugin.status {
            PluginStatus::Failed(reason) => (tr_f!("The Thread list from {name} is not running", name = name), reason.clone(), false),
            PluginStatus::Running => {
                let place = Place::Side { plugin: chosen.plugin.clone(), list: chosen.list.clone() };
                let fault = self.plugin_state.lists.providers.get(&place)?.fault()?;
                (tr_f!("The Thread list from {name} stopped", name = name), fault.why.clone(), true)
            }
            _ => return None,
        };
        let theme = self.theme;
        let line = |key: &'static str, label: String, tip: Option<String>, press: Option<Box<dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)>>| {
            let row = div()
                .id(key)
                .w_full()
                .h(px(LINE))
                .flex()
                .items_center()
                .gap(px(design::SM))
                .text_size(px(WORDS))
                .text_color(theme.text_dim)
                .when_some(tip, |this, tip| this.tooltip(widgets::tip_of(tip, None, theme)))
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(label)));
            let row = match press {
                Some(press) => row
                    .shaped(Form::Control)
                    .cursor_pointer()
                    .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Ground)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| press(this, window, cx))),
                None => row,
            };
            probe::named(row, move || key.to_string()).into_any_element()
        };
        let plugin_id = chosen.plugin.clone();
        let mut lines = vec![line("plugin-list-says", words, Some(why), None)];
        if again {
            lines.push(line("plugin-list-again", tr!("Try again").to_string(), None, Some(Box::new(|this, _, cx| this.plugin_list_try_again(cx)))));
        }
        lines.push(line("plugin-list-standard", tr!("Use the standard list").to_string(), None, Some(Box::new(move |this, _, cx| this.plugin_list_put_aside(&plugin_id, cx)))));
        let strip = div().flex_none().w_full().px(px(FOOT_SIDE)).pt(px(TOP)).flex().flex_col().children(lines);
        Some(probe::named(strip, || "plugin-list-strip".to_string()).into_any_element())
    }
}
