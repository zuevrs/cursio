//! The assistants, once, at the top of the sidebar above the rows of the tabs: the heading `Assistants` with a plus that opens the sheet that makes one, and ONE row of two lines for each assistant that is in
//! use (`Line`): its picture, its name, and under the name how it stands and what it is for. A press opens the assistant's own space (`talk_to_assistant`), where its conversation is one press away, or brings
//! back the one that is open; the row of the assistant whose space or Thread is in front is the one that is picked, as the tab in front is. A right press opens its menu (`Edit...`, `Put away`).
//!
//! HOW IT STANDS is what every row of the window says with the same marks (`rail::Look`): a ring that turns while its agent works, a dot that asks for the person, a dot that says it finished and a red one
//! that says it failed; an assistant with nothing to say has the faint dot of a row that is quiet. Where its agent cannot be used the line under the name says the one thing to do about it (`Sign in`,
//! `Install it`) in the ink of a warning, and a press does that thing.
//!
//! WHEN IT IS THERE: in every window of this Mac, never in the window of another Computer (the assistants are this Mac's). With none made it is the heading alone, the word and the plus that makes the first
//! one, so that the way in is where the person looks for it and no room is kept for rows that are not there. Groups expand in place, keeping questions and active owners visible. The compact ungrouped list has one overflow line
//! that opens the list. The section is as tall as what is drawn in it (`height`). No other place of the sidebar draws the assistants again.

use super::assistants::{look_of, next_words};
use super::list_limits::{LINE, TOP, WORDS};
use super::sidebar::FOOT_SIDE;
use super::*;
use crate::assistants::id::AssistantId;
use crate::assistants::lines::{Line, Pulse};
use crate::design::{self, Form, Tone};
use crate::rail_ui;

/// How many assistants the section names: including the current assistant. A person who has more finds the rest in the list that the last line opens.
pub(super) const MOST: usize = 4;

/// How tall the row of one assistant is: its picture, and two lines.
pub(super) const ROW: f32 = 44.0;
/// How tall the heading is.
const HEAD: f32 = 28.0;
/// The air under the last row, between the assistants and the tabs.
const AFTER: f32 = 6.0;
/// How large the picture of an assistant is in its row.
const TILE: f32 = 30.0;
/// The size of the name, which is the size of the name of a tab.
const NAME: f32 = 13.0;
/// How wide the mark at the left of the second line is: where the ring that turns and the dots stand in the same box, so that nothing moves when a row changes.
const MARK: f32 = 12.0;
/// How large the dot of a row that is quiet, asks, finished or failed is.
const DOT: f32 = 7.0;
/// Width of the settings button at the end of each assistant row.
const MORE: f32 = 20.0;

/// Whether the section is drawn for `lines` assistants: where there are some, and where there are none in a window in which one can be made (`can_make`), as the heading alone.
fn shown(lines: usize, can_make: bool) -> bool {
    lines > 0 || can_make
}

/// How tall the section is for `lines` assistants: nothing where it is not drawn, else the heading, a row for each of the first `MOST` and one line that opens the list for the rest.
pub(super) fn height(lines: usize, can_make: bool) -> f32 {
    if !shown(lines, can_make) {
        return 0.0;
    }
    TOP + HEAD + lines.min(MOST) as f32 * ROW + if lines > MOST { LINE } else { 0.0 } + AFTER
}

mod conversations;
mod repair;
pub(super) use conversations::Branches;
use conversations::RECENT;
mod group_menu;
mod groups;
mod priority;

fn can_begin(pulse: Pulse) -> bool {
    !matches!(pulse, Pulse::Working | Pulse::Waiting)
}

impl Workspace {
    /// The section above the tabs: the heading and a row for each of `lines`, named `side-assistants` and, for each, `side-assistant-NAME`. With no line it is the heading alone where an assistant can be made
    /// (`assistants_can_be_made`), and None in the window of another Computer, where no name is left behind.
    pub(super) fn assistant_strip(&self, lines: &[Line], cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        self.assistant_strip_with(lines, cx, &mut |_, _| None)
    }

    pub(super) fn assistant_strip_with(
        &self, lines: &[Line], cx: &mut Context<Self>, live_row: &mut LiveRow<'_>,
    ) -> Option<gpui_kit::AnyElement> {
        // The look that these lines were made from is what finds out that another window, or the command line, wrote the file of the assistants: the lines under the results of helpers follow it, after this frame.
        self.delegate_follow_people(cx);
        if !shown(lines.len(), self.assistants_can_be_made()) {
            return None;
        }
        let front = self.assistant_in_front(cx);
        let mut rows: Vec<gpui_kit::AnyElement> = vec![self.assistant_head(cx)];
        let mut drawn = TOP + HEAD + AFTER;
        let rooms = self.room_rows(cx);
        for (row, unread) in rooms.into_iter().zip(self.room_unread(cx)) {
            drawn += LINE;
            if unread == 0 {
                rows.push(row);
                continue;
            }
            let badge = div().flex_none().rounded(px(design::SM)).px(px(design::XS))
                .text_size(px(WORDS)).font_weight(crate::theme::medium())
                .bg(self.theme.accent).text_color(self.theme.on_fill)
                .child(if unread > 99 { "99+".to_owned() } else { unread.to_string() });
            rows.push(div().flex().flex_none().items_center().pr(px(design::SM))
                .child(div().flex_1().min_w_0().child(row)).child(badge).into_any_element());
        }
        let mut reveal: Option<(String, usize)> = None;
        let groups = std::rc::Rc::new(group_menu::snapshot());
        let input: Vec<_> = lines.iter().map(|line| (line.id.as_str(), line.pulse)).collect();
        let selected = lines.iter().position(|line| front.as_ref() == Some(&line.id));
        let (ordered, hidden) = priority::tree(&groups, &input, selected);
        let active = std::rc::Rc::new(
            input.iter().map(|&(id, _)| id.to_owned()).collect::<std::collections::BTreeSet<_>>(),
        );
        for entry in ordered {
            let index = match entry {
                priority::Row::Header(n, depth, counts) => {
                    rows.push(self.group_header(groups.clone(), active.clone(), n, depth, counts, cx));
                    drawn += LINE;
                    continue;
                }
                priority::Row::Member(index) => index,
            };
            let line = &lines[index];
            drawn += ROW;
            let current = selected == Some(index);
            let mut children = Vec::new();
            let (extra, selected) = self.branch_rows(line, current, &mut children, live_row, cx);
            drawn += extra;
            let picked = current && selected.is_none();
            if let Some((key, offset)) = selected {
                reveal = Some((key, rows.len() + 1 + offset));
            }
            if picked {
                reveal = Some((line.id.as_str().to_owned(), rows.len()));
            }
            rows.push(self.assistant_row(line, groups.group(line.id.as_str()), picked, current, cx));
            rows.extend(children);
        }
        if let Some(pulse) = hidden {
            drawn += LINE;
            rows.push(self.assistant_more_row(lines.len(), pulse, cx));
        }
        let branches = &self.assistants.branches;
        if branches.queued.replace(false) {
            let owner = cx.weak_entity();
            cx.defer(move |cx| {
                owner.update(cx, |this, cx| this.save_disclosure(cx)).ok();
            });
        }
        branches.drawn.set(drawn.min(branches.limit.get().unwrap_or(drawn)));
        // Reveal a newly focused Thread once. Repainting for attention or a
        // spinner must never pull a person back from browsing older history.
        if *branches.revealed.borrow() != reveal {
            if let Some(index) = conversations::reveal_index(branches.revealed.borrow().as_ref(), reveal.as_ref()) {
                branches.scroll.scroll_to_item(index);
            }
            branches.revealed.replace(reveal);
        }
        let strip = div()
            .id("side-assistant-tree")
            .h(px(branches.drawn.get()))
            .overflow_y_scroll()
            .flex_none()
            .w_full()
            .px(px(FOOT_SIDE))
            .pt(px(TOP))
            .pb(px(AFTER))
            .flex()
            .flex_col()
            .children(rows);
        let strip = strip.track_scroll(&branches.scroll);
        Some(probe::named(strip, || "side-assistants".to_string()).into_any_element())
    }

    fn group_header(
        &self,
        groups: std::rc::Rc<groups::Groups>,
        active: std::rc::Rc<std::collections::BTreeSet<String>>,
        n: u64,
        depth: usize,
        counts: [usize; 5],
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let key = format!("assistant-folder-{n}");
        let closed = groups.closed(n);
        let icon = if closed { assets::CHEVRON_RIGHT } else { assets::CHEVRON_DOWN };
        let action = if closed { tr!("Expand") } else { tr!("Show less") };
        let mut details = vec![action.to_string()];
        let mut row = div()
            .id(SharedString::from(key.clone()))
            .w_full()
            .flex_none()
            .h(px(LINE))
            .flex()
            .items_center()
            .pl(px(design::SM * (1 + depth.min(4)) as f32)).pr(px(design::SM))
            .shaped(Form::Control)
            .cursor_pointer()
            .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Ground)))
            .child(glyph(icon, controls::ICON_SMALL, theme.text_faint))
            .child(div().flex_1().min_w_0().truncate().text_size(px(WORDS)).text_color(theme.text)
                .child(SharedString::from(groups.title(n, tr!("Group")))));
        for (pulse, count) in priority::STATES.into_iter().zip(counts) {
            if count > 0 && pulse != Pulse::Quiet {
                let state = crate::activity::state_word(look_of(pulse).state());
                details.push(format!("{state} · {count}"));
                let badge = div().flex_none().flex().items_center().text_size(px(WORDS)).text_color(theme.text)
                    .child(self.assistant_mark(pulse, &key))
                    .child(SharedString::from(count.to_string()));
                row = row.child(probe::named(badge, || format!("{key}-{pulse:?}-{count}").to_lowercase()));
            }
        }
        let row = row.tooltip(widgets::tip_with(groups.path(n, tr!("Group")), details.join(" · "), theme));
        let row = row.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.toggle_assistant_group(&groups, n, &active, cx);
        }));
        let handle = self.assistants.stop_of(&key, cx);
        let row = controls::key_stop(row, &handle, key.clone(), &theme);
        let row = probe::named(row, || format!("{key}-{}", if closed { "closed" } else { "open" }));
        probe::named(row, move || key).into_any_element()
    }

    /// The heading: its word at the left and, at the right, the plus that opens the sheet that makes an assistant, over the plus (`open_assistant_sheet_at`). Nothing is made until the sheet is saved.
    fn assistant_head(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let search = controls::small_button("side-assistants-search", assets::SEARCH, theme)
            .on(Tone::Ground)
            .tip_said(tr!("Search assistants"), None)
            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.open_assistant_search(event.position(), window, cx);
            }));
        let plus = controls::small_button("side-assistants-new", assets::PLUS, theme)
            .on(Tone::Ground)
            .tip_said(tr!("New assistant"), None)
            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.open_assistant_sheet_at(None, Some(event.position()), window, cx);
            }));
        let room = controls::chip("side-new-room", tr!("Room"), theme).icon(assets::PLUS).on(Tone::Ground)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.open_room(None, window, cx);
            }));
        let held = div().flex_none().h(px(HEAD)).flex().items_center().justify_end()
            .child(probe::named(room, || "side-new-room".into()))
            .child(probe::named(search, || "side-assistants-search".to_string()))
            .child(probe::named(plus, || "side-assistants-new".to_string()));
        div()
            .w_full()
            .flex_none()
            .h(px(HEAD))
            .flex()
            .items_center()
            .justify_between()
            .px(px(design::SM))
            .child(div().min_w_0().truncate().text_size(px(WORDS)).text_color(theme.text_dim).font_weight(crate::theme::medium()).child(tr!("Assistants")))
            .child(held)
            .into_any_element()
    }

    /// The mark in front of the second line: a ring that turns while the assistant's Thread is at work, a dot that asks for the person, is done or failed, and the faint dot of one that is quiet.
    fn assistant_mark(&self, pulse: Pulse, stem: &str) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let look = look_of(pulse);
        let inside = match pulse {
            Pulse::Quiet => widgets::dot(theme.text_faint, DOT).into_any_element(),
            Pulse::Working => widgets::spinner(MARK - 1.0, rail_ui::tone(look, &theme), SharedString::from(format!("{stem}-working"))),
            Pulse::Waiting | Pulse::Done | Pulse::Failed => widgets::dot(rail_ui::tone(look, &theme), DOT).into_any_element(),
        };
        div().flex_none().w(px(MARK)).h(px(MARK)).flex().items_center().justify_center().child(inside).into_any_element()
    }

    /// One row. `front` is that the Thread or the space of this assistant has the keyboard: it is the picked row, filled as the tab in front is.
    fn assistant_row(&self, line: &Line, group: Option<u64>, front: bool, current: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let stem = format!("side-assistant-{}", line.id.as_str());
        // A repair changes what a press does. Otherwise show the same state as the Thread,
        // keeping the role or agent for quiet conversations.
        let (second, ink) = match &line.repair {
            Some(blocked) => (next_words(blocked.next).to_string(), theme.warn),
            None => match look_of(line.pulse).state() {
                Some(state) => {
                    // A long role used to squeeze even a short assistant name down to an ellipsis.
                    let status = crate::activity::state_word(Some(state));
                    let role = line.role.trim();
                    let detail = if role.is_empty() { status.to_string() } else { format!("{status} · {role}") };
                    (detail, theme.text_dim)
                }
                None if !line.role.is_empty() => (line.role.clone(), theme.text_dim),
                None => (line.agent.clone(), theme.text_faint),
            },
        };
        // Two assistants of one name are told apart by whose they are.
        let whose = line.twin.then(|| super::assistants::whose_words(line.reach, &line.place));
        let title = match &whose {
            Some(whose) => format!("{} \u{b7} {whose}", line.name),
            None => line.name.clone(),
        };
        // What a script presses it by: the name, with whose it is where two share one.
        let named = format!("side-assistant-{}", probe::slug(&title, || "assistant".to_string()));
        let tip = {
            let mut said = vec![line.agent.clone()];
            if !line.role.is_empty() {
                said.push(line.role.clone());
            }
            if let Some(blocked) = &line.repair {
                said.insert(0, super::assistants::why_words(&blocked.why, &line.agent));
            }
            said.join(". ")
        };
        let id = line.id.clone();
        let key_id = line.id.clone();
        let (menu_id, revision) = (line.id.clone(), line.revision);
        // Keep settings reachable without hovering or secondary clicking.
        let more = {
            let (more_id, button) = (line.id.clone(), SharedString::from(format!("{stem}-more")));
            let button = controls::small_button(button, assets::SETTINGS, theme)
                .on(Tone::Ground)
                .tip_said(tr!("Settings"), None)
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_assistant_menu(more_id.clone(), revision, event.position(), window, cx);
                }));
            let held = div()
                .flex_none()
                .w(px(MORE))
                .h(px(LINE))
                .flex()
                .items_center()
                .justify_end()
                .child(button);
            let slug = probe::slug(&title, || "assistant".to_string());
            probe::named(held, move || format!("assistant-more-{slug}"))
        };
        let picture = widgets::tile_painted(
            TILE,
            widgets::Painted { on: theme.text, ..widgets::Painted::muted(theme) },
            super::assistant_identity::face(super::assistant_identity::avatar(line.id.as_str()).unwrap_or_default(), &line.name),
            None,
        );
        // Where two share one name, what tells them apart is the last thing a narrow row gives up: the name is cut at its end and whose it is stays whole.
        let name = match group {
            Some(number) => format!("{} · {}", line.name, group_menu::label(number)),
            None => line.name.clone(),
        };
        let first_line = div()
            .min_w_0()
            .flex()
            .overflow_hidden()
            .text_size(px(NAME))
            .text_color(theme.text)
            .font_weight(crate::theme::medium())
            .child(div().min_w_0().truncate().child(SharedString::from(name)))
            .children(whose.map(|whose| div().flex_none().whitespace_nowrap().child(SharedString::from(format!(" \u{b7} {whose}")))));
        let second_line = div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(design::XS))
            .child(self.assistant_mark(line.pulse, &stem))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(WORDS))
                    .text_color(ink)
                    .child(SharedString::from(second)),
            );
        let row = div()
            .id(SharedString::from(stem.clone()))
            .group(stem.clone())
            .w_full()
            .flex_none()
            .h(px(ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .px(px(design::SM))
            .shaped(Form::Control)
            .cursor_pointer()
            .map(|row| if front { row.bg(design::picked_tab(&theme)) } else { crate::controls::fade_fill(row, design::hover(&theme, Tone::Ground)) })
            .child(self.branch_toggle(line, cx))
            .child(picture)
            .child(div().flex_1().min_w_0().flex().flex_col().justify_center().child(first_line).child(second_line))
            .child(more)
            .tooltip(widgets::tip_with(title, tip, theme))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "left" | "right") && !event.keystroke.modifiers.shift {
                    cx.stop_propagation();
                    let key = key_id.as_str();
                    if this.assistants.branches.open.contains(key) != (event.keystroke.key == "right") {
                        this.assistants.branches.toggle_open(key);
                        this.save_disclosure(cx);
                        cx.notify();
                    } else if event.keystroke.key == "right" {
                        let home = this.assistants.stop_of(&format!("branch-{key}-home"), cx);
                        window.focus(&home, cx);
                    }
                } else if event.keystroke.key == "contextmenu" || (event.keystroke.key == "f10" && event.keystroke.modifiers.shift) {
                    cx.stop_propagation();
                    this.open_assistant_menu(key_id.clone(), revision, window.mouse_position(), window, cx);
                }
            }))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.rail_home(&id, event.position(), window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_assistant_menu(menu_id.clone(), revision, event.position, window, cx);
                }),
            );
        // A stop of the Tab key, pressed by Return and Space as by a click: the rows of the assistants are reached and opened from the keyboard.
        let handle = self.assistants.stop_of(line.id.as_str(), cx);
        let row = probe::named(row, move || format!("owner-{stem}"));
        let row = if current { probe::named(row, || "assistant-current-root".to_string()) } else { row };
        let row = controls::key_stop(row, &handle, named.clone(), &theme);
        probe::named(row, move || named).into_any_element()
    }

    /// The last line, where there are more assistants than the section names: it opens the list of all of them.
    fn assistant_more_row(&self, total: usize, hidden: Pulse, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let words = format!("{} · {}", tr!("Show all"), total);
        let row = div()
            .id("side-assistants-more")
            .w_full()
            .flex_none()
            .h(px(LINE))
            .flex()
            .items_center()
            .px(px(design::SM))
            .shaped(Form::Control)
            .cursor_pointer()
            .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Ground)))
            .child(div().flex_1().min_w_0().truncate().text_size(px(WORDS)).text_color(theme.text_faint).child(SharedString::from(words)))
            .children(matches!(hidden, Pulse::Waiting | Pulse::Done).then(|| self.assistant_mark(hidden, "side-assistants-more")))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.open_assistant_list(window, cx);
            }));
        let handle = self.assistants.stop_of("more", cx);
        let row = controls::key_stop(row, &handle, "side-assistants-more", &theme);
        probe::named(row, || "side-assistants-more".to_string()).into_any_element()
    }

    fn strip_thread(&self, id: &AssistantId, cx: &gpui_kit::App) -> Option<PaneId> {
        let pane = self.tabs.get(self.active)?.focused;
        let held = self.panes.get(&pane)?;
        held.chat.as_ref()?;
        if self.assistant_in_front(cx).as_ref() != Some(id) {
            return None;
        }
        let line = self.assistant_lines(cx).into_iter().find(|line| &line.id == id)?;
        (line.repair.is_none() && can_begin(line.pulse)).then_some(pane)
    }

    pub(super) fn begin_conversation(&mut self, pane: PaneId, id: &AssistantId, window: &mut Window, cx: &mut Context<Self>) {
        // A pending pane has a composer but no parent binding for a sibling.
        // Recheck the focused owner even if the menu was opened before a retry.
        if self.strip_thread(id, cx) != Some(pane)
            || !self.tie_of_pane(pane, &self.assistants.store.read(), cx)
                .is_some_and(|tie| &tie.assistant == id && tie.binding.is_some())
        {
            self.say_here(tr!("Wait until the assistant is idle and try again.").to_string(), true, cx);
            return;
        }
        self.assistant_add_chat(pane, id, window, cx);
    }

    /// The menu of a row: change it, make another like it, or put it away. `revision` is what it was when the row was drawn: a change from somewhere else meanwhile is refused and said.
    pub(super) fn open_assistant_menu(&mut self, id: AssistantId, revision: u64, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let (organize, source) = (this.clone(), id.clone());
        let current = self.strip_thread(&id, cx);
        let parent = current.and_then(|pane| self.space_tie(pane, cx)).and_then(|tie| tie.binding);
        let popup = crate::controls::build_menu(window, cx, Some(240.0), move |menu, _, _| {
            let (notes, notes_id) = (this.clone(), id.clone());
            let (edit, like, put) = (this.clone(), this.clone(), this.clone());
            let (edit_id, like_id, put_id) = (id.clone(), id.clone(), id.clone());
            let (identity, identity_id) = (this.clone(), id.clone());
            let menu = menu.min_w(px(180.0));
            let menu = if let Some(pane) = current {
                let source_for_share = id.clone();
                let share = this.clone();
                let menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(tr!("Share template…"), Default::default(), true, theme), || "assistant-menu-share".to_string())
                }).on_click(move |_, window, cx| {
                    share.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        if this.space_tie(pane, cx).is_some_and(|tie| tie.assistant == source_for_share) {
                            this.assistant_share(pane, window, cx);
                        }
                    }).ok();
                }));
                let (owner, assistant) = (this.clone(), id.clone());
                let parent = parent.clone();
                let ready = parent.is_some();
                menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::CHAT), ..Default::default() };
                        probe::named(controls::menu_line(tr!("New Thread"), look, ready, theme), || "assistant-menu-new-thread".to_string())
                    })
                    .disabled(!ready)
                    .on_click(move |_, window, cx| {
                        owner.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            // A retry can rebind the same pane while the menu is up.
                            if parent.is_none() || this.space_tie(pane, cx).and_then(|tie| tie.binding) != parent {
                                return this.notice_error(tr!("Search assistants again"), cx);
                            }
                            this.begin_conversation(pane, &assistant, window, cx);
                        })
                        .ok();
                    }),
                )
            } else {
                menu
            };
            menu
                .item(controls::menu_item(move |_, _| {
                    let look = controls::MenuLook { icon: Some(assets::BOT), ..Default::default() };
                    probe::named(controls::menu_line(tr!("Change avatar"), look, true, theme), || "assistant-menu-avatar".to_string())
                }).on_click(move |_, window, cx| {
                    identity.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        this.pick_avatar(identity_id.clone(), revision, window, cx);
                    }).ok();
                }))
                .item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::PENCIL), ..Default::default() };
                        probe::named(controls::menu_line(tr!("Edit\u{2026}"), look, true, theme), || "assistant-menu-edit".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        edit.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            this.open_assistant_sheet(Some(edit_id.clone()), window, cx);
                        })
                        .ok();
                    }),
                )
                .item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::BOOK), ..Default::default() };
                        probe::named(controls::menu_line(tr!("Decisions"), look, true, theme), || "assistant-menu-decisions".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        notes.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            this.open_assistant_notes(notes_id.clone(), super::assistant_notes::View::Decisions, window, cx);
                        })
                        .ok();
                    }),
                )
                .item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::PLUS), ..Default::default() };
                        probe::named(controls::menu_line(tr!("Make another like it\u{2026}"), look, true, theme), || "assistant-menu-like".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        like.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            this.open_assistant_sheet_like(like_id.clone(), window, cx);
                        })
                        .ok();
                    }),
                )
                .item(
                    controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::FOLDER), ..Default::default() };
                        probe::named(controls::menu_line(tr!("Move to group\u{2026}"), look, true, theme), || "assistant-menu-group".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        organize.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            this.group_from_row(&source, at, window, cx);
                        })
                        .ok();
                    }),
                )
                .item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::ARCHIVE), ..Default::default() };
                        probe::named(controls::menu_line(tr!("Put away"), look, true, theme), || "assistant-menu-put-away".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        put.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            this.archive_assistant(&put_id, revision, cx);
                        })
                        .ok();
                    }),
                )
        });
        self.show_tab_menu("assistant-menu", None, at, popup, window, cx);
    }
}

use crate::assistants::agent::Part;
use crate::assistants::id::ProjectId;
use std::time::UNIX_EPOCH;

fn branch_slug(line: &Line) -> String {
    let title = if line.twin {
        format!("{} · {}", line.name, super::assistants::whose_words(line.reach, &line.place))
    } else {
        line.name.clone()
    };
    probe::slug(&title, || line.id.as_str().to_owned())
}

pub(super) mod work;

enum Action {
    Home,
    Work(ProjectId, work::Target),
    Pending(ProjectId, PaneId),
    Thread(ProjectId, String),
    More,
}

pub(super) struct LiveThread {
    pub pane: PaneId,
    pub visible: bool,
    pub assistant: AssistantId,
    pub selected: bool,
    pub title: String,
    pub project: ProjectId,
    pub binding: Option<String>,
}

impl LiveThread {
    pub fn open(&self, workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
        if let Some(binding) = &self.binding {
            workspace.open_bound_thread(&self.assistant, &self.project, binding, window, cx);
        } else {
            workspace.visit_pending(&self.assistant, &self.project, self.pane, window, cx);
        }
    }
}

type LiveRow<'a> = dyn FnMut(LiveThread, &mut Context<Workspace>) -> Option<(gpui_kit::AnyElement, f32)> + 'a;

struct Item {
    number: Option<usize>,
    pinned: bool,
    visible: bool,
    live: Option<PaneId>,
    key: String,
    title: String,
    detail: String,
    selected: bool,
    unread: bool,
    action: Action,
}

impl Workspace {
    fn save_disclosure(&mut self, cx: &mut Context<Self>) {
        if self.assistants.branches.save().is_err() {
            self.say_here_error(tr!("Assistant list changes could not be saved").to_string(), cx);
        }
    }

    /// Home is a page, not a request to resume the default Thread. A restored
    /// child may already host it while the default has no usable resume row.
    fn rail_home(&mut self, id: &AssistantId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        use super::assistants::Act;
        let snapshot = self.assistants.store.read();
        let Some(one) = snapshot.get(id).filter(|one| one.is_active() && self.machine.is_none()) else { return };
        if self.repair_from_sidebar(one, window, cx) {
            return;
        }
        // A worker can be restored without its original tab index. Only the
        // verified task and its caller may override the Project picker.
        if let Some(worker) = self.tabs.get(self.active).map(|tab| tab.focused)
            && self.is_a_task_thread(worker)
            && let Some(terminal) = self.panes.get(&worker).map(|pane| pane.terminal.read(cx))
            && let (Some(agent), Some(session)) = (Self::assistant_provider(terminal), terminal.session())
        {
            let book = self.delegate.stores.tasks.read();
            if let Some(task) = book.child_of_thread("", agent, session).filter(|task| &task.owner == id)
                && self.assistant_task_destination(task, false, cx) == Some(worker)
            {
                if let Some(parent) = self.assistant_task_destination(task, true, cx) {
                    self.go_to_pane(parent, window, cx);
                    self.focus_pane(parent, window, cx);
                    if !self.space_brought_back(cx) && let Some(chat) = self.panes.get(&parent).and_then(|held| held.chat.as_ref())
                        && !chat.read(cx).space_is_up() {
                        self.space_show(parent, cx);
                    }
                    return;
                }
                if let Some(binding) = work::conversation(&book, task) {
                    return self.select_assistant_page(id, &task.project, &binding, super::assistant_space::Destination::Restore, window, cx);
                }
            }
        }
        if let [grant] = one.allowed.as_slice() {
            let focused = self.tabs.get(self.active).map(|tab| tab.focused);
            let panes = focused.into_iter().chain(self.panes.keys().copied().filter(|pane| Some(*pane) != focused));
            let hosts = panes.filter_map(|pane| {
                let held = self.panes.get(&pane)?;
                held.terminal.read(cx).chat()?;
                if self.stopped_before_session(pane, cx) {
                    return None;
                }
                let tie = self.tie_of_pane(pane, &snapshot, cx)?;
                if self.tab_of_pane(pane).is_none() { return None }
                if tie.binding.is_none() && (Some(pane) != focused || !self.pending_folder_matches(pane, one, &grant.project, cx)) {
                    return None;
                }
                Some((pane, tie.assistant, tie.project, tie.binding))
            });
            let recent = one.bindings.iter().rev().map(|binding| &binding.id);
            if let Some(pane) = search::home_host(id, &grant.project, focused, hosts, recent) {
                if Some(pane) != focused {
                    self.go_to_pane(pane, window, cx);
                    self.focus_pane(pane, window, cx);
                }
                if self.tabs.get(self.active).is_none_or(|tab| tab.focused != pane) || !self.show_current_home(id, window, cx) {
                    return;
                }
                if let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.as_ref())
                    && chat.read(cx).space_is_up()
                {
                    let focus = chat.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }
                return;
            }
            return self.project_home(one, &grant.project, at, window, cx);
        }
        let act = self.assistant_act(id.as_str(), cx);
        let theme = self.theme;
        let owner = cx.entity().downgrade();
        let id = id.clone();
        let folders: Vec<_> = one.allowed.iter().map(|place| (place.clone(), self.assistant_folder_choice(one, &place.root))).collect();
        let title = format!("{} · {}", one.name, tr!("Home"));
        let start = matches!(act, Act::Allow(_));
        let repair = folders.is_empty() && matches!(act, Act::Repair { .. });
        let project = match &act {
            Act::Begin { cleared, .. } => self.folder_label(&cleared.folder),
            _ => String::new(),
        };
        let popup = controls::build_menu(window, cx, Some(260.0), move |menu, _, _| {
            let menu = menu.item(controls::menu_item(move |_, _| {
                controls::menu_line(title.clone(), Default::default(), false, theme)
            }));
            let edit = owner.clone();
            let edit_id = id.clone();
            let menu = menu.item(controls::menu_item(move |_, _| {
                probe::named(controls::menu_line(tr!("Settings"), Default::default(), true, theme), || "assistant-home-settings".to_string())
            }).on_click(move |_, window, cx| {
                edit.update(cx, |this, cx| {
                    this.close_tab_menu(window, cx);
                    this.open_assistant_sheet(Some(edit_id.clone()), window, cx);
                }).ok();
            }));
            let mut menu = menu;
            if folders.len() > 1 {
                for (index, (grant, label)) in folders.iter().cloned().enumerate() {
                    let target = id.clone();
                    let open = owner.clone();
                    menu = menu.item(controls::menu_item(move |_, _| {
                        probe::named(controls::menu_line(label.clone(), Default::default(), true, theme), || format!("assistant-home-folder-{index}"))
                    }).on_click(move |_, window, cx| {
                        open.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            let snapshot = this.assistants.store.read();
                            if let Some(one) = snapshot.get(&target).filter(|one| one.allowed.contains(&grant)) {
                                this.project_home(one, &grant.project, at, window, cx);
                            } else {
                                this.rail_home(&target, at, window, cx);
                            }
                        }).ok();
                    }));
                }
            }
            let menu = if start || repair {
                let target = id.clone();
                let create = owner.clone();
                let label = match &act {
                    Act::Repair { next, .. } => next_words(*next).to_string(),
                    _ if project.is_empty() => tr!("New Thread").to_string(),
                    _ => format!("{} · {project}", tr!("New Thread")),
                };
                menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label.clone(), Default::default(), true, theme), || "assistant-home-start".to_string())
                }).on_click(move |_, window, cx| {
                    create.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        let next = this.assistant_act(target.as_str(), cx);
                        if matches!((&act, &next), (Act::Allow(_), Act::Allow(_)) | (Act::Repair { .. }, Act::Repair { .. }))
                            || matches!((&act, &next), (Act::Begin { cleared: old, .. }, Act::Begin { cleared: new, .. }) if old.project == new.project)
                        {
                            this.assistant_do(next, window, cx);
                        } else {
                            this.rail_home(&target, at, window, cx);
                        }
                    }).ok();
                }))
            } else { menu };
            if folders.len() > 1 { return menu }
            menu.item(controls::menu_item(move |_, _| {
                probe::named(controls::menu_line(tr!("History"), Default::default(), true, theme), || "assistant-home-history".to_string())
            }).on_click(move |_, window, cx| {
                owner.update(cx, |this, cx| {
                    this.close_tab_menu(window, cx);
                    this.open_assistant_notes(id.clone(), super::assistant_notes::View::History, window, cx);
                }).ok();
            }))
        });
        self.show_tab_menu("assistant-home", None, at, popup, window, cx);
    }

    pub(in crate::workspace) fn reserve_branches(&self, available: f32) {
        let state = &self.assistants.branches;
        state.limit.set(Some(conversations::budget(available, height(1, true))));
        state.drawn.set(0.0);
    }

    fn branch_toggle(&self, line: &Line, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let key = line.id.as_str().to_string();
        let open = self.assistants.branches.open.contains(&key);
        let icon = if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT };
        let name = format!("assistant-toggle-{}", branch_slug(line));
        let stable = format!("assistant-toggle-{key}");
        let button = controls::small_button(SharedString::from(format!("assistant-toggle-{key}")), icon, self.theme)
            .on(Tone::Ground)
            .tip_said(if open { tr!("Show less") } else { tr!("Expand") }, None)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.assistants.branches.toggle_open(&key);
                this.save_disclosure(cx);
                cx.notify();
            }));
        let toggle = div().flex_none().w(px(MORE)).flex().items_center().child(button);
        let toggle = probe::named(toggle, move || stable);
        probe::named(toggle, move || name).into_any_element()
    }

    // Before a session exists the launch record still names the original
    // Project. Check the actual composer folder before showing or visiting it.
    fn pending_folder_matches(
        &self, pane: PaneId, one: &crate::assistants::record::Assistant, project: &ProjectId, cx: &gpui_kit::App,
    ) -> bool {
        self.panes.get(&pane).and_then(|held| held.terminal.read(cx).chat()?.folder())
            .is_some_and(|folder| one.check_use("", &folder).is_ok_and(|clear| &clear.project == project))
    }

    fn visit_pending(&mut self, id: &AssistantId, project: &ProjectId, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        // The first reply can commit the conversation between painting and pressing.
        let snapshot = self.assistants.store.read();
        if let Some(owner) = self.tie_of_pane(pane, &snapshot, cx)
            && search::same_place(id, project, &owner.assistant, &owner.project)
            && (owner.binding.is_some() || snapshot.get(id).is_some_and(|one| self.pending_folder_matches(pane, one, project, cx)))
            && let Some(place) = self.tab_of_pane(pane)
        {
            if let Some(binding) = owner.binding {
                // A just-committed pane must also become the restart destination.
                // Keep this a pane visit even if the saved row is still loading.
                self.assistant_visited(id, &binding, cx);
            }
            self.select_tab_at(place, window, cx);
            self.space_conversation(pane, id, cx);
            self.focus_pane(pane, window, cx);
        } else {
            self.notice_error(tr!("Search assistants again"), cx);
        }
    }

    fn strip_holder(
        &self, binding: &crate::assistants::binding::Binding, session: &str, root: &str, cx: &gpui_kit::App,
    ) -> Result<Option<(PaneId, bool)>, ()> {
        // A stopped Thread is still a tab. Keep it under its assistant without
        // making it eligible for sending or claiming that its agent is running.
        search::display_holder(self.panes.iter().filter_map(|(id, pane)| {
            let terminal = pane.terminal.read(cx);
            if terminal.session().map(str::trim) != Some(session) { return None }
            let matches = !self.assistant_waits_for_tie(*id) && Self::assistant_agent_matches(terminal, &binding.who.agent)
                && terminal.chat().and_then(|chat| chat.folder()).is_some_and(|path| path == std::path::Path::new(root));
            let running = Self::session_at_work(terminal).is_some();
            Some(((*id, running), matches, running))
        }))
    }

    fn thread_items(&self, line: &Line, cx: &gpui_kit::App) -> Vec<Item> {
        self.assistant_items(line, false, cx)
    }

    fn assistant_items(&self, line: &Line, searching: bool, cx: &gpui_kit::App) -> Vec<Item> {
        let state = &self.assistants.branches;
        let open = searching || state.open.contains(line.id.as_str());
        let snapshot = self.assistants_seen().snapshot;
        let Some(one) = snapshot.get(&line.id) else { return Vec::new() };
        let focused = self.tabs.get(self.active).map(|tab| tab.focused);
        let home = self.assistant_in_front(cx).as_ref() == Some(&line.id)
            && focused.and_then(|id| self.panes.get(&id)?.chat.as_ref()).is_some_and(|chat| chat.read(cx).space_is_up());
        let mut rows = vec![Item {
            number: None, pinned: false, visible: open, live: None, key: "home".into(), title: tr!("Home").to_string(), detail: String::new(),
            selected: home, unread: false, action: Action::Home,
        }];
        let now = crate::sessions::wall_now();
        // Session ids can collide across providers. Don't label a row with another owner's history.
        let mut sessions = std::collections::HashSet::new();
        let mut conflicts = std::collections::HashSet::new();
        for session in snapshot.active().flat_map(|owner| &owner.bindings).filter(|b| b.is_active()).filter_map(|b| b.conversation.as_deref()) {
            if !sessions.insert(session) {
                conflicts.insert(session);
            }
        }
        let mut threads = Vec::new();
        // A newly created Thread already has an owner before its provider
        // issues a session. Never infer that owner from a title or a folder.
        for &pane in self.panes.keys() {
            if !self.assistant_waits_for_tie(pane) || self.tab_of_pane(pane).is_none() { continue }
            let Some(owner) = self.tie_of_pane(pane, &snapshot, cx) else { continue };
            if owner.assistant != line.id || owner.binding.is_some()
                || !self.pending_folder_matches(pane, one, &owner.project, cx)
            {
                continue;
            }
            let Some(held) = self.panes.get(&pane) else { continue };
            threads.push(Item {
                number: None, pinned: false, visible: true, live: Some(pane), key: format!("pending-{pane}"),
                title: held.terminal.read(cx).chat().and_then(|chat| chat.title.as_deref())
                    .map(str::trim).filter(|title| !title.is_empty()).unwrap_or(tr!("New Thread")).to_owned(),
                detail: String::new(),
                selected: !home && focused == Some(pane), unread: held.attention,
                action: Action::Pending(owner.project, pane),
            });
        }
        let pending = threads.len();
        for binding in one.bindings.iter().rev().filter(|b| matches!(b.part, Part::Talks)) {
            let Some(session) = binding.conversation.as_deref().filter(|s| !s.is_empty()) else { continue };
            let Some(folder) = one.allowed.iter().find(|folder| folder.project == binding.project) else { continue };
            if !binding.who.host.is_empty() || binding.who.host != one.host || !binding.who.account.is_empty()
                || binding.who.agent != one.talks.agent || conflicts.contains(session)
                || snapshot.sole_holder_of(session).is_some_and(|(_, held)| held.id != binding.id)
                || binding.retired.is_some_and(|end| !matches!(end.why, crate::assistants::binding::Ended::Closed))
            {
                continue;
            }
            let Ok(past) = self.assistant_resume_row(&binding.who.agent, session) else { continue };
            if past.is_some_and(|row| row.archived) || !crate::assistants::reopen::eligible(&snapshot, &line.id, binding) {
                continue;
            }
            if past.is_some_and(|row| row.cwd != std::path::Path::new(&folder.root)) {
                continue;
            }
            let Ok(holder) = self.strip_holder(binding, session, &folder.root, cx) else { continue };
            let live = holder.and_then(|(id, _)| self.panes.get_key_value(&id));
            let (mark, archived) = self.thread_marks(&binding.who.agent, session, past.map(|p| p.at));
            if archived && !searching {
                // Leave an open pane in its Project, with its draft intact.
                continue;
            }
            let title = self.session_given(&mark).or_else(|| {
                live.and_then(|(_, pane)| pane.terminal.read(cx).chat()?.title.as_deref())
                    .map(str::trim).filter(|s| !s.is_empty())
                    .or_else(|| past.map(|p| p.title.trim()).filter(|s| !s.is_empty()))
                    .map(str::to_owned)
            }).unwrap_or_else(|| format!("{} {}", tr!("Thread"), binding.generation));
            let made = UNIX_EPOCH.checked_add(std::time::Duration::from_secs(binding.made)).unwrap_or(UNIX_EPOCH);
            let at = past.map_or(made, |p| p.at.max(made));
            let mut detail = if at > UNIX_EPOCH { crate::elapsed::ago_at(now, at) } else { String::new() };
            if searching || one.allowed.len() > 1 {
                let path = std::path::Path::new(&folder.root);
                let label = self.folder_label(path);
                let project = if one.allowed.iter().any(|other| other.project != folder.project
                    && self.folder_label(std::path::Path::new(&other.root)) == label) {
                    folder.root.clone()
                } else { label };
                detail = if one.allowed.len() == 1 { project } else { format!("{project} · {detail}") };
            }
            // Opening uses the last visited active binding per Project. Pins,
            // pending launches and display order are independent of that choice.
            if snapshot.binding_of(&line.id, Part::Talks, &binding.project).is_some_and(|b| b.id == binding.id) {
                detail = if detail.is_empty() {
                    tr!("Default Thread").to_owned()
                } else {
                    format!("{} · {detail}", tr!("Default Thread"))
                };
            }
            threads.push(Item {
                number: None, pinned: self.thread_pinned(&mark), visible: true, live: live.filter(|_| binding.is_active()).map(|(pane, _)| *pane),
                key: binding.id.as_str().to_owned(), title, detail,
                selected: !home && live.is_some_and(|(id, _)| Some(*id) == focused),
                unread: live.is_some_and(|(_, pane)| pane.attention),
                action: Action::Thread(binding.project.clone(), binding.id.as_str().to_owned()),
            });
        }
        // Count before folding, otherwise scrolling or closing the branch
        // changes which of two identically named drafts a number refers to.
        if !searching {
            let mut numbers = crate::assistant_space::messages::sibling_numbers(threads.iter().map(|item| {
                (item.key.as_str(), item.title.as_str())
            }));
            for item in &mut threads {
                item.number = numbers.remove(&item.key);
            }
        }
        let all = searching || state.all.contains(line.id.as_str());
        let indices = if searching {
            (0..threads.len()).collect()
        } else {
            let mut lists = state.lists.borrow_mut();
            let list = lists.entry(line.id.as_str().to_owned()).or_default();
            for item in &threads[pending..] {
                if let Some(pane) = item.live {
                    list.bind(pane, &item.key);
                }
            }
            let saved = one.bindings.iter().filter(|b| b.part == Part::Talks && b.conversation.is_some())
                .map(|b| (b.made, b.generation, b.id.as_str().to_owned())).collect();
            let waiting: Vec<_> = threads[..pending].iter().map(|item| item.key.clone()).collect();
            list.update(saved, &waiting);
            state.remember(line.id.as_str(), list);
            threads.sort_by_key(|item| list.display_rank(&item.key, item.pinned));
            let keys: Vec<_> = threads.iter().map(|item| item.key.as_str()).collect();
            list.sync_pins(&keys[..threads.partition_point(|item| item.pinned)]);
            list.indices(&keys, open, all,
                threads.iter().position(|item| item.selected),
                conversations::next_unread(threads.iter().map(|item| (item.selected, item.unread))))
        };
        let overflow = threads.len() > RECENT;
        let unread = open && !all && threads.iter().enumerate().any(|(i, item)| item.unread && !indices.contains(&i));
        // Claim live tabs independently of disclosure. Only saved conversations
        // can be discarded before consulting the sidebar's ownership check.
        for (i, mut item) in threads.into_iter().enumerate() {
            item.visible = (open && all) || indices.contains(&i);
            if item.visible || item.live.is_some() {
                rows.push(item);
            }
        }
        if open && overflow && !searching {
            rows.push(Item {
                number: None, pinned: false, visible: true, live: None, key: "more".into(), title: if all { tr!("Show less") } else { tr!("Show all") }.to_string(),
                detail: String::new(), selected: false, unread, action: Action::More,
            });
        }
        if open && !searching { self.group_work(one, &mut rows, cx) }
        rows
    }

    fn branch_rows(&self, line: &Line, current: bool, rows: &mut Vec<gpui_kit::AnyElement>, live_row: &mut LiveRow<'_>, cx: &mut Context<Self>) -> (f32, Option<(String, usize)>) {
        let mut selected = None;
        let mut drawn = 0.0;
        let mut index = 0;
        let theme = self.theme;
        let slug = branch_slug(line);
        let items = self.thread_items(line, cx);
        for item in items {
            let id = line.id.clone();
            let title = match item.number {
                Some(number) => crate::assistant_space::messages::numbered_title(number, &item.title),
                None => item.title.clone(),
            };
            let native = match (&item.action, item.live) {
                (Action::Thread(project, _), Some(pane)) | (Action::Pending(project, _), Some(pane)) => {
                    let binding = match &item.action {
                        Action::Thread(_, key) => Some(key.clone()),
                        _ => None,
                    };
                    let tab = live_row(LiveThread {
                        pane, assistant: id.clone(), project: project.clone(), binding,
                        visible: item.visible, selected: item.selected, title: title.clone(),
                    }, cx);
                    // A split, pin or stale claim still has its original project controls.
                    if tab.is_none() && !(item.visible
                        && self.tab_of_pane(pane).is_some_and(|place| self.tabs[place].pinned))
                    {
                        continue;
                    }
                    tab
                }
                _ => None,
            };
            if !item.visible && native.is_none() { continue }
            if item.selected {
                selected = Some((format!("{}-{}", id.as_str(), item.key), index));
            }
            let position = index;
            index += 1;
            let key = format!("branch-{}-{}", id.as_str(), item.key);
            let hint = item.detail.clone();
            let name = match &item.action {
                Action::Thread(..) | Action::Pending(..) => format!("assistant-{slug}-thread-{position}"),
                _ => format!("assistant-{slug}-{}", item.key),
            };
            let parent = line.id.clone();
            let handle = self.assistants.stop_of(&key, cx);
            let stop = div().id(SharedString::from(key.clone())).w_full().flex_none()
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "left" {
                        cx.stop_propagation();
                        let handle = this.assistants.stop_of(parent.as_str(), cx);
                        window.focus(&handle, cx);
                    }
                }));
            let stop = probe::named(stop, move || key);
            let stop = match &item.action {
                Action::Home if current => probe::named(stop, || "assistant-current-home".to_string()),
                Action::Thread(..) if item.selected => probe::named(stop, || "assistant-current-thread".to_string()),
                _ => stop,
            };
            let stop = if let Action::Thread(_, binding) = &item.action {
                self.thread_controls(stop, line, binding, &item.title, cx)
            } else { stop };
            if let Some((tab, stack_height)) = native {
                drawn += stack_height;
                let live_name = format!("{name}-live");
                let tab = probe::named(div().w_full().child(tab), move || live_name);
                let inset = if position == 1 { design::SM } else { design::SM * 2.0 };
                let child = stop.pl(px(inset)).child(tab).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    match &item.action {
                        Action::Thread(project, binding) => this.open_bound_thread(&id, project, binding, window, cx),
                        Action::Pending(project, pane) => this.visit_pending(&id, project, *pane, window, cx),
                        _ => {}
                    }
                }));
                let child = controls::key_stop(child, &handle, name.clone(), &theme);
                rows.push(probe::named(child, move || name).into_any_element());
                continue;
            }
            drawn += LINE;
            let action = item.action;
            let inset = if matches!(action, Action::Work(..)) { TILE + design::SM * 2.0 }
                else if position == 1 { TILE } else { TILE + design::SM };
            let row = stop.h(px(LINE)).flex().items_center()
                .pl(px(inset)).pr(px(design::SM)).gap(px(design::XS))
                .shaped(Form::Control).cursor_pointer()
                .map(|row| if item.selected { row.bg(design::picked_tab(&theme)) } else { controls::fade_fill(row, design::hover(&theme, Tone::Ground)) })
                .child(div().w(px(MARK)).flex_none().flex().justify_center().children(item.unread.then(|| widgets::dot(theme.accent, DOT))))
                .child(div().flex_1().min_w_0().truncate().text_size(px(NAME)).text_color(theme.text).child(SharedString::from(title.clone())))
                .tooltip(widgets::tip_with(title, hint, theme))
                .child(div().max_w(px(68.0)).truncate().text_size(px(WORDS)).text_color(theme.text_dim).child(SharedString::from(item.detail)))
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    match &action {
                        Action::Work(project, target) => this.visit_work(&id, project, target, window, cx),
                        Action::More => {
                            this.assistants.branches.toggle_all(id.as_str());
                            this.save_disclosure(cx);
                        }
                        Action::Pending(project, pane) => this.visit_pending(&id, project, *pane, window, cx),
                        Action::Home => this.rail_home(&id, event.position(), window, cx),
                        Action::Thread(project, binding) => {
                            this.open_bound_thread(&id, project, binding, window, cx);
                        }
                    }
                    cx.notify();
                }));
            let row = controls::key_stop(row, &handle, name.clone(), &theme);
            rows.push(probe::named(row, move || name).into_any_element());
        }
        (drawn, selected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui_kit::test]
    fn home_reuses_a_restored_child_even_when_the_default_is_elsewhere(cx: &mut gpui_kit::TestAppContext) {
        use crate::assistants::binding::Identity;
        use crate::assistants::record::Draft;
        use crate::testkit::assistants::{of_project, seat};
        use crate::wire::AgentState;
        use crate::workspace::assistants_tests::{boxes, changed, claude_thread, counts, found_agents, project_folder, scene, tie, with};

        let (opened, store) = scene(cx, "child-host", &[(71203, "outside"), (71204, "child")]);
        let (_guard, handle, ws, _clock) = opened;
        found_agents(cx, &ws, &["claude"]);
        let root = project_folder("rail-child-host");
        let make = |name| store.create(Draft { talks: seat("claude"), ..of_project(name, &root.to_string_lossy()) }).unwrap();
        let owner = make("River");
        let other = make("Lake");
        tie(&store, &owner, &root, "claude", "upstream");
        let snapshot = store.read();
        let one = snapshot.get(&owner).unwrap();
        let clear = one.check_use("", &root).unwrap();
        let who = Identity { host: String::new(), agent: "claude".into(), account: String::new() };
        for session in ["downstream", "elsewhere"] {
            crate::assistants::opening::save_session(&store, &owner, &clear, &who, session, Some(&one.bindings[0].id)).unwrap();
        }
        tie(&store, &other, &root, "claude", "unrelated");
        claude_thread(cx, &ws, 71204, &root, "downstream", AgentState::Done);
        claude_thread(cx, &ws, 71203, &root, "unrelated", AgentState::Done);
        with(cx, handle, &ws, |ws, window, cx| {
            ws.chat_changed(71204, window, cx);
            ws.chat_changed(71203, window, cx);
        });
        changed(cx, &ws);
        let before = counts(cx, &ws);
        let revision = store.read().revision();
        with(cx, handle, &ws, |ws, window, cx| {
            ws.select_tab_at(0, window, cx);
            let rows = ws.assistant_destinations(cx);
            let home = rows.iter().find(|row| row.home && row.assistant == owner).unwrap();
            assert!(home.thread.is_none());
            ws.visit_destination(home, window, cx);
            assert_eq!(ws.tabs[ws.active].focused, 71204);
            assert_eq!(ws.assistant_in_front(cx), Some(owner.clone()));
        });
        boxes(cx, handle, &ws);
        with(cx, handle, &ws, |ws, window, cx| {
            assert!(ws.panes[&71204].chat.as_ref().unwrap().read(cx).space_is_up());
            ws.space_conversation(71204, &owner, cx);
            ws.rail_home(&owner, window.mouse_position(), window, cx);
            assert_eq!(ws.tabs[ws.active].focused, 71204);
            assert!(ws.panes[&71204].chat.as_ref().unwrap().read(cx).space_is_up());
        });
        assert_eq!(counts(cx, &ws), before);
        assert_eq!(store.read().revision(), revision);
    }

    #[gpui_kit::test]
    fn repair_before_folder_choice_keeps_the_open_draft_until_cancel(cx: &mut gpui_kit::TestAppContext) {
        use crate::testkit::assistants::{personal, seat};
        use crate::assistants::record::Draft;
        use crate::workspace::assistants_tests::{changed, counts, scene, with};
        use crate::workspace::profile_tab::NoProgramsOnPath;

        let _no_path = NoProgramsOnPath::new();
        let (opened, store) = scene(cx, "rail-repair", &[(182301, "one")]);
        let (_guard, handle, ws, _clock) = opened;
        let make = |name| store.create(Draft { talks: seat("retired-card"), ..personal(name) }).unwrap();
        let first = make("Ada");
        let second = make("Kit");
        changed(cx, &ws);
        let before = counts(cx, &ws);
        with(cx, handle, &ws, |ws, window, cx| {
            let press = |ws: &mut Workspace, id: &AssistantId, window: &mut Window, cx: &mut Context<Workspace>| {
                ws.rail_home(id, window.mouse_position(), window, cx);
                ws.assistants.sheet.as_ref().unwrap().name.entity_id()
            };
            let draft = press(ws, &first, window, cx);
            assert_eq!(press(ws, &first, window, cx), draft);
            assert_eq!(press(ws, &second, window, cx), draft);
            ws.leave_assistant_sheet(window, cx);
            assert_ne!(press(ws, &second, window, cx), draft);
        });
        assert_eq!(counts(cx, &ws), before);
    }

    #[test]
    fn a_new_conversation_cannot_interrupt_work_or_a_question() {
        assert!(!can_begin(Pulse::Working));
        assert!(!can_begin(Pulse::Waiting));
        assert!(can_begin(Pulse::Quiet));
        assert!(can_begin(Pulse::Done));
        assert!(can_begin(Pulse::Failed));
    }

    /// Mended to the new fact: the strip that stood at the foot of the sidebar counted its own rows and the line of the rest, and this section (a title with a plus, the rows, the line of the rest) now stands
    /// above the list. What the window sets aside for it is still the sum of what is drawn in it. Mended again: where nobody has made an assistant it used to take no room in any window, and it is now the
    /// heading alone in a window of this Mac (the way to make the first), still nothing in the window of another Computer.
    #[test]
    fn the_section_is_as_tall_as_what_is_drawn_in_it_and_only_its_heading_where_there_are_no_rows() {
        assert_eq!(height(0, false), 0.0, "the window of another Computer has no section");
        assert_eq!(height(0, true), TOP + HEAD + AFTER, "where none is made the heading alone is left, with no room kept for rows");
        assert_eq!(height(1, true), TOP + HEAD + ROW + AFTER);
        assert_eq!(height(MOST, true), TOP + HEAD + MOST as f32 * ROW + AFTER);
        assert_eq!(height(MOST + 1, true), TOP + HEAD + MOST as f32 * ROW + LINE + AFTER, "the rest are one line that opens the list");
        assert_eq!(height(MOST + 40, true), height(MOST + 1, true), "the section does not grow with the number of assistants");
        assert_eq!(height(1, false), height(1, true), "an assistant that is there is drawn whatever else is said");
    }
}

pub(super) fn group_for_picker(id: &AssistantId) -> Option<(u64, String)> {
    group_menu::snapshot().group(id.as_str()).map(|n| (n, group_menu::label(n)))
}

mod search;
mod thread_menu;

struct Destination {
    assistant: AssistantId,
    revision: u64,
    thread: Option<crate::assistants::binding::Binding>,
    pending: Option<(ProjectId, PaneId)>,
    home: bool,
    archived: bool,
    title: String,
    context: String,
    index: String,
}

impl Workspace {
    fn assistant_destinations(&self, cx: &gpui_kit::App) -> Vec<Destination> {
        let snapshot = self.assistants_seen().snapshot;
        let mut results = Vec::new();
        let mut folded = Vec::new();
        for line in self.assistant_lines(cx) {
            let Some(one) = snapshot.get(&line.id).filter(|one| one.is_active()) else { continue };
            let mut threads = Vec::new();
            for item in self.assistant_items(&line, true, cx) {
                if let Action::Pending(project, pane) = item.action {
                    let Some(folder) = one.allowed.iter().find(|f| f.project == project) else { continue };
                    let label = self.folder_label(std::path::Path::new(&folder.root));
                    let place = if one.allowed.len() == 1 { label } else { folder.root.clone() };
                    let context = format!("{} · {}", line.name, place);
                    threads.push(Destination {
                        assistant: line.id.clone(), revision: one.revision, thread: None,
                        pending: Some((project, pane)), home: false, archived: false,
                        index: search::index(&[&line.name, &line.role, &item.title, &context]),
                        title: item.title, context,
                    });
                    continue;
                }
                let Action::Thread(project, key) = item.action else { continue };
                let Some(binding) = one.bindings.iter().find(|b| b.id.as_str() == key && b.project == project) else { continue };
                let context = format!("#{} · {} · {}", binding.generation, line.name, item.detail);
                let Some(session) = binding.conversation.as_deref() else { continue };
                let Ok(past) = self.assistant_resume_row(&binding.who.agent, session) else { continue };
                let (_, archived) = self.thread_marks(&binding.who.agent, session, past.map(|p| p.at));
                let context = if archived { format!("{} · {context}", tr!("Archived")) } else { context };
                let list = if archived { &mut folded } else { &mut threads };
                list.push(Destination {
                    archived,
                    assistant: line.id.clone(), revision: one.revision, thread: Some(binding.clone()), pending: None, home: false,
                    index: search::index(&[&line.name, &line.role, &item.title, &context]),
                    title: item.title, context,
                });
            }
            // Home names the assistant. A search result must not capture a
            // conversation that can change before the person presses Return.
            let home = !threads.is_empty() || one.bindings.iter().any(|tie| {
                tie.part == Part::Talks && tie.is_active() && tie.conversation.is_some()
            });
            let title = format!("{} · {}", line.name, if home { tr!("Home") } else { tr!("Settings") });
            let context = [&line.place, &line.role, &line.agent].into_iter().map(String::as_str)
                .filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            results.push(Destination {
                assistant: line.id.clone(), revision: one.revision, thread: None, pending: None, home, archived: false,
                index: search::index(&[&title, &context]), title, context,
            });
            if let Some(list) = self.assistants.branches.lists.borrow().get(line.id.as_str()) {
                threads.sort_by_cached_key(|row| row.thread.as_ref().map(|binding| {
                    let pinned = binding.conversation.as_deref().is_some_and(|session| {
                        let (key, _) = self.thread_marks(&binding.who.agent, session, None);
                        self.thread_pinned(&key)
                    });
                    list.display_rank(binding.id.as_str(), pinned)
                }));
            }
            results.extend(threads);
        }
        results.extend(folded);
        results
    }

    fn visit_destination(&mut self, row: &Destination, window: &mut Window, cx: &mut Context<Self>) {
        if row.archived {
            let at = window.mouse_position();
            if let Some(target) = row.target() { self.thread_menu(target, at, window, cx); }
            return;
        }
        let snapshot = self.assistants.store.read();
        let current = snapshot.get(&row.assistant).filter(|one| one.is_active()).map(|one| one.revision);
        if self.machine.is_some() || row.target().is_some_and(|target| self.checked_mark(&target, cx).is_none())
            || !search::current(row.revision, current, row.thread.as_ref(), |binding| {
                crate::assistants::reopen::eligible(&snapshot, &row.assistant, binding)
            })
        {
            self.notice_error(tr!("Search assistants again"), cx);
            return;
        }
        if let Some((project, pane)) = &row.pending {
            return self.visit_pending(&row.assistant, project, *pane, window, cx);
        }
        if row.home {
            return self.rail_home(&row.assistant, window.mouse_position(), window, cx);
        }
        if let Some(binding) = &row.thread {
            self.open_bound_thread(&row.assistant, &binding.project, binding.id.as_str(), window, cx);
        } else {
            self.open_assistant_sheet(Some(row.assistant.clone()), window, cx);
        }
    }

    fn open_assistant_search(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let results = Rc::new(self.assistant_destinations(cx));
        let (theme, this) = (self.theme, cx.entity().downgrade());
        // The field is made here, so that the window can hold it while the menu is up: a script's `type` is given to it (`Workspace::type_text`).
        let field = cx.new(|cx| Field::new(tr!("Search assistants"), theme, 12.5, window, cx));
        let held = field.clone();
        let popup = crate::controls::build_menu(window, cx, Some(424.0), move |menu, window, cx| {
            let menu = menu.min_w(px(320.0));
            let focus = field.read(cx).focus.clone();
            // The field is given to what makes the rows each time, not kept by it: what the field's listener holds lives as long as the field, and a field that held itself would
            // never be let go of when its menu is shut.
            let build = Rc::new({
                let results = results.clone();
                move |menu: PopupMenu, query: &str, field: &Entity<Field>| assistant_results(menu.item(assistant_field(field, theme)), &results, query, &this, theme)
            });
            {
                let build = build.clone();
                cx.subscribe_in(&field, window, move |menu: &mut PopupMenu, field, _: &FieldEvent, window, cx| {
                    let query = field.read(cx).text().to_string();
                    menu.rebuild(window, cx, |menu, _, _| build(menu, &query, field));
                    let presses = if query.trim().is_empty() { 1 } else { 2 };
                    window.defer(cx, move |window, cx| assistant_down(presses, window, cx));
                })
                .detach();
            }
            // The window gives the keyboard to the first row of a menu when it has put it up, one turn after this: the field takes it after that, so that what is typed is what is
            // searched for, and the first press of the arrow down begins at the first row.
            window.defer(cx, move |window, cx| {
                window.defer(cx, move |window, cx| {
                    focus.focus(window, cx);
                    assistant_down(1, window, cx);
                });
            });
            build(menu, "", &field)
        });

        self.show_tab_menu("assistant-search", None, at, popup, window, cx);
        if let Some(menu) = self.sidebar.menu.as_mut() {
            menu.field = Some(held);
        }
    }
}

fn assistant_field(field: &Entity<Field>, theme: Theme) -> PopupMenuItem {
    let field = field.clone();
    crate::controls::menu_item(move |_, _| {
        let row = div()
            .w_full()
            .h(px(28.0))
            .mb(px(controls::XS))
            .px(px(controls::SM))
            .flex()
            .items_center()
            .gap(px(controls::SM - 2.0))
            .border_b_1()
            .border_color(design::row_rule(&theme, Tone::Floating))
            .child(glyph(assets::SEARCH, controls::ICON, theme.text_faint))
            .child(div().flex_1().min_w_0().child(field.clone()));
        probe::named(row, || "assistant-search-filter".to_string())
    })
    .disabled(true)
}

/// What a query that nothing matches says: one quiet row that cannot be chosen.
fn assistant_empty(theme: Theme) -> PopupMenuItem {
    crate::controls::menu_item(move |_, _| {
        probe::named(
            div().w_full().h(px(controls::MENU_ROW)).flex().items_center().px(px(controls::XS)).text_size(px(12.5)).text_color(theme.text_faint).child(tr!("No matches")),
            || "assistant-search-nothing".to_string(),
        )
    })
    .disabled(true)
}

fn assistant_down(times: usize, window: &mut Window, cx: &mut gpui_kit::App) {
    for _ in 0..times {
        window.dispatch_action(Box::new(gpui_kit::base::actions::SelectDown), cx);
    }
}

fn assistant_results(
    mut menu: PopupMenu, results: &Rc<Vec<Destination>>, query: &str,
    owner: &gpui_kit::WeakEntity<Workspace>, theme: Theme,
) -> PopupMenu {
    let folded = query.to_lowercase();
    let words = folded.split_whitespace().collect::<Vec<_>>();
    let mut count = 0;
    for (index, row) in results.iter().enumerate().filter(|(_, row)| search::matches(&row.index, &words)) {
        let name = format!("assistant-result-{count}");
        count += 1;
        let title = row.title.clone();
        let context = row.context.clone();
        let owner = owner.clone();
        let rows = results.clone();
        let actions = owner.clone();
        let target = row.target();
        menu = menu.item(controls::menu_item(move |_, _| {
            let labels = div().flex_1().min_w_0().flex().flex_col()
                .child(div().truncate().text_size(px(13.0)).text_color(theme.text).child(title.clone()))
                .child(div().truncate().text_size(px(12.0)).text_color(theme.text_dim).child(context.clone()));
            let item = div().w_full().min_w_0().flex().items_center().py(px(controls::XS)).px(px(controls::SM)).child(labels);
            let item = if let Some(target) = target.clone() {
                let actions = actions.clone();
                let more = format!("{name}-actions");
                let button = controls::small_button(SharedString::from(more.clone()), assets::MORE, theme)
                    .on(Tone::Floating)
                    .tip_said(tr!("Thread actions"), None)
                    .on_click(move |event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        actions.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            this.thread_menu(target.clone(), event.position(), window, cx);
                        }).ok();
                    });
                item.child(probe::named(button, move || more.clone()))
            } else { item };
            probe::named(item, || name.clone())
        }).on_click(move |_, window, cx| {
            owner.update(cx, |this, cx| {
                this.close_tab_menu(window, cx);
                this.visit_destination(&rows[index], window, cx);
            }).ok();
        }));
    }
    if count == 0 { menu.item(assistant_empty(theme)) } else { menu }
}
