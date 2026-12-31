//! A bot owns its conversations, including pending panes and split tabs.
//! Navigation and disclosure are separate actions.

use super::assistant_identity::{BloubState, live_avatar};
use super::assistants::{look_of, next_words};
use super::list_limits::{LINE, TOP, WORDS};
use super::*;
use crate::assistants::id::AssistantId;
use crate::assistants::lines::{Line, Pulse};
use crate::design::{self, Form, Lit, Shaped, Tone, Surface};
use super::sidebar::{HEAD_BUTTON, HEADING, HEADING_TOP, head_button};

/// How many assistants the section names: including the current assistant. A person who has more finds the rest in the list that the last line opens.
pub(super) const MOST: usize = 4;

/// The air under the last row, between the assistants and the tabs.
const AFTER: f32 = 17.0;
const CARD: f32 = 46.0;
const THREAD: f32 = 28.0;
const CARD_GAP: f32 = 2.0;
const AVATAR_COLUMN: f32 = design::XS + 1.0 + 32.0;

fn avatar_column() -> f32 { if compact() { AVATAR_COLUMN - design::XS } else { AVATAR_COLUMN } }
fn tree_slot() -> gpui_kit::Div {
    div().flex_none().w(px(avatar_column())).pl(px(design::XS + 1.0)).flex().items_center().justify_center()
}

fn compact() -> bool { crate::scale::density() == crate::config::Density::Compact }
fn card() -> f32 { if compact() { 40.0 } else { CARD } }
fn tile() -> f32 { avatar_column() - (design::XS + 1.0) }
/// How large the picture of an assistant is in its row.
const TILE: f32 = crate::sidebar::fan::MARK;
/// The size of the name, which is the size of the name of a tab.
const NAME: f32 = 13.0;
const DOT: f32 = 6.0;

/// Whether the section is drawn for `lines` assistants: where there are some, and where there are none in a window in which one can be made (`can_make`), as the heading alone.
fn shown(lines: usize, can_make: bool) -> bool {
    lines > 0 || can_make
}

/// How tall the section is for `lines` assistants: nothing where it is not drawn, else the heading, a row for each of the first `MOST` and one line that opens the list for the rest.
pub(super) fn height(lines: usize, can_make: bool) -> f32 {
    if !shown(lines, can_make) {
        return 0.0;
    }
    TOP + HEADING + lines.min(MOST) as f32 * (card() + CARD_GAP) + if lines > MOST { LINE } else { 0.0 } + AFTER
}

mod conversations;
mod repair;
pub(super) use conversations::Branches;
mod group_menu;
mod groups;
mod priority;
mod preview;
mod thread_rows;
#[cfg(all(test, feature = "offscreen"))]
mod stability_tests;
pub(super) mod suggestions;

fn can_begin(pulse: Pulse) -> bool {
    !matches!(pulse, Pulse::Working | Pulse::Waiting)
}

/// Keep the same tint and chosen picture in the bot row and its Room portraits.
fn bot_avatar(id: &str, name: &str, theme: Theme) -> gpui_kit::Div {
    match AssistantId::parse(id) {
        Some(id) => Workspace::bot_picture(&id, name, TILE, theme),
        None => portrait(id, name, None, TILE, 10.5, theme),
    }
}

fn portrait(id: &str, name: &str, icon: Option<&'static str>, size: f32, letters: f32, theme: Theme) -> gpui_kit::Div {
    let colour = AssistantId::parse(id).map_or_else(|| mark::auto_rgb(name), |id| super::assistant_sheet::bot_colour(&id, name));
    let tint = gpui_kit::rgb(colour).into();
    let fill = crate::theme::mix(theme.ground, tint, 0.20);
    let ink = crate::theme::readable(crate::theme::mix(tint, theme.text, 0.45), fill, 4.5);
    let circle = div().relative().flex_none().size(px(size)).shaped(Form::Round)
        .flex().items_center().justify_center().bg(fill);
    if let Some(icon) = icon {
        circle.child(glyph(icon, size * 0.6, ink))
    } else {
        let initial = crate::graphemes::head(name.trim_start(), 1).to_uppercase();
        circle.text_size(px(letters)).line_height(px(size)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(ink)
            .child(crate::graphemes::head(&initial, 1).to_owned())
    }
}

fn assistant_mark(pulse: Pulse, stem: &str, theme: &Theme) -> Option<gpui_kit::AnyElement> {
    let colour = match pulse {
        Pulse::Quiet => return None,
        Pulse::Working => return Some(widgets::breathing(widgets::dot(theme.working(), DOT), SharedString::from(format!("{stem}-working")))),
        Pulse::Waiting => theme.waiting,
        Pulse::Done => theme.done,
        Pulse::Failed => theme.failed_mark(),
    };
    Some(widgets::dot(colour, DOT).into_any_element())
}

pub(super) struct Heading {
    inboxes: Entity<suggestions::Inboxes>,
    pointed: gpui_kit::Entity<bool>,
    shown: f32,
}

/// Keep the same destinations and the original automation keys in both layouts.
pub(super) fn creation_menu(mut menu: PopupMenu, owner: gpui_kit::WeakEntity<Workspace>,
    anchor: Option<gpui_kit::Point<gpui_kit::Pixels>>, theme: Theme) -> PopupMenu
{
    #[derive(Clone, Copy)]
    enum Create { Bot, Template, Room }
    for (pick, side, bar, label, icon) in [
        (Create::Bot, "side-assistants-new", "bar-new-bot", tr!("New bot"), assets::BOT),
        (Create::Template, "side-assistants-template", "bar-bot-template", tr!("From template / Import…"), assets::FILE_PLUS),
        (Create::Room, "side-new-room", "bar-new-room", tr!("New room"), assets::CHAT),
    ] {
        let key = if anchor.is_some() { side } else { bar };
        let owner = owner.clone();
        menu = menu.item(controls::menu_item(move |_, _| {
            let look = controls::MenuLook { icon: Some(icon), ..Default::default() };
            probe::named(controls::menu_line(label, look, true, theme), || key.to_owned())
        }).on_click(move |_, window, cx| {
            owner.update(cx, |this, cx| {
                this.close_tab_menu(window, cx);
                match pick {
                    Create::Bot => this.open_assistant_sheet_at(None, anchor, window, cx),
                    Create::Template => this.bot_template_choices(anchor, window, cx),
                    Create::Room => this.open_room(None, window, cx),
                }
            }).ok();
        }));
    }
    menu
}

pub(super) fn room_count(unread: u64) -> String {
    if unread > 99 { "99+".to_owned() } else { unread.to_string() }
}

pub(super) fn room_badge(unread: u64, theme: Theme) -> gpui_kit::Div {
    div().flex_none().px(px(design::XS)).shaped(Form::Press).bg(theme.accent).text_color(theme.on_fill)
        .font_features(controls::card_kit::tabular()).text_size(px(11.0)).child(room_count(unread))
}

pub(super) fn room_unread(rooms: &[super::assistant_room_host::SidebarRoom]) -> u64 {
    rooms.iter().fold(0u64, |sum, room| sum.saturating_add(room.unread))
}

/// Resolve ownership once for both the bot row and the list of ordinary tabs.
#[derive(Default)]
pub(super) struct BotTabs {
    pub(super) owned: HashSet<u64>,
    owners: HashSet<AssistantId>,
    splits: HashMap<AssistantId, usize>,
    front: Option<AssistantId>,
}

impl Workspace {
    pub(super) fn bot_tabs(&self, lines: &[Line], cx: &gpui_kit::App) -> BotTabs {
        let mut tabs = BotTabs::default();
        let seen = self.assistants_seen().snapshot;
        for (index, tab) in self.tabs.iter().enumerate() {
            // A new Terminal takes focus when a bot is split on either side.
            let panes = tab.root.leaves();
            // Internal Room speaker tabs are managed by the Room host and never belong in `No project`.
            if panes.iter().any(|pane| {
                self.panes.get(pane).is_some_and(|held| crate::chat_ui::assistant_room::room_scope(held.terminal.read(cx).draft_scope()))
            }) {
                tabs.owned.insert(tab.id);
                continue;
            }
            if lines.is_empty() { continue }
            let owner = self.sidebar_bot_owner(tab.focused, &seen, cx).or_else(|| {
                panes.iter().copied().filter(|&pane| pane != tab.focused)
                    .find_map(|pane| self.sidebar_bot_owner(pane, &seen, cx))
            });
            let Some(owner) = owner else { continue };
            tabs.owners.insert(owner.clone());
            tabs.owned.insert(tab.id);
            if panes.len() > 1 {
                // A bot can have more than one live conversation. Prefer the visible split.
                if index == self.active {
                    tabs.splits.insert(owner.clone(), panes.len());
                } else {
                    tabs.splits.entry(owner.clone()).or_insert(panes.len());
                }
            }
            if index == self.active { tabs.front = Some(owner); }
        }
        tabs
    }

    /// The section above the tabs: the heading and a row for each of `lines`, named `side-assistants` and, for each, `side-assistant-NAME`. With no line it is the heading alone where an assistant can be made
    /// (`assistants_can_be_made`), and None in the window of another Computer, where no name is left behind.
    #[cfg(test)]
    pub(super) fn assistant_strip(&self, lines: &[Line], cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        self.assistant_strip_with(lines, &self.bot_tabs(lines, cx), None, cx, &mut |_, _, _| None)
    }

    /// Resolve the hover before the live Thread rows borrow the window for their own controls.
    pub(super) fn bot_strip_heading(&self, window: &mut Window, cx: &mut Context<Self>) -> Heading {
        let handle = self.assistants.stop_of("side-assistants-toggle", cx);
        let pointed = window.use_keyed_state("side-assistants-pointed", cx, |_, _| false);
        let brought = super::quiet::brought(*pointed.read(cx), handle.is_focused(window) && window.last_input_was_keyboard(), false);
        let inboxes = window.use_keyed_state("side-bot-inboxes", cx, |_, _| suggestions::Inboxes::default());
        Heading { inboxes, pointed, shown: super::quiet::reveal(("side-assistants-shown", 0), brought, window, cx) }
    }

    pub(super) fn assistant_strip_with(
        &self, lines: &[Line], tabs: &BotTabs, visibility: Option<Heading>, cx: &mut Context<Self>, live_row: &mut LiveRow<'_>,
    ) -> Option<gpui_kit::AnyElement> {
        // The look that these lines were made from is what finds out that another window, or the command line, wrote the file of the assistants: the lines under the results of helpers follow it, after this frame.
        self.delegate_follow_people(cx);
        if !shown(lines.len(), self.assistants_can_be_made()) {
            return None;
        }
        let branches = &self.assistants.branches;
        let collapsed = branches.collapsed;
        branches.previews.borrow_mut().retain(|pane, _| self.panes.contains_key(pane));
        let mut rows = Vec::new();
        let mut previews = Vec::new();
        let mut drawn = TOP + HEADING + AFTER;
        let mut reveal: Option<(String, usize)> = None;
        let groups = std::rc::Rc::new(group_menu::snapshot());
        let input: Vec<_> = lines.iter().map(|line| (line.id.as_str(), line.pulse)).collect();
        let selected = lines.iter().position(|line| tabs.front.as_ref() == Some(&line.id));
        let (ordered, hidden) = if collapsed {
            ((0..lines.len()).map(priority::Row::Member).collect(), None)
        } else {
            priority::tree_with(&groups, &input, selected, |index| {
                tabs.owners.contains(&lines[index].id) || branches.open.contains(lines[index].id.as_str())
            })
        };
        let active = std::rc::Rc::new(
            input.iter().map(|&(id, _)| id.to_owned()).collect::<std::collections::BTreeSet<_>>(),
        );
        let people = self.assistants_seen().snapshot;
        let inboxes = visibility.as_ref().map(|head| &head.inboxes);
        if let Some(cache) = inboxes { suggestions::Inboxes::follow(cache, &people, cx); }
        for entry in ordered {
            let index = match entry {
                priority::Row::Header(n, depth, counts) => {
                    rows.push((LINE, self.group_header(groups.clone(), active.clone(), n, depth, counts, cx)));
                    drawn += LINE;
                    continue;
                }
                priority::Row::Member(index) => index,
            };
            let line = &lines[index];
            let current = selected == Some(index);
            let mut branch = self.branch_rows(line, live_row, cx);
            if collapsed {
                let pulse = branch.pulse(line.pulse);
                previews.push((line, pulse, branch.unread || line.pulse == Pulse::Done, branch.bloub(pulse)));
                continue;
            }
            drawn += card() + CARD_GAP;
            branch.split = tabs.splits.get(&line.id).copied();
            drawn += branch.height;
            if let Some((key, offset)) = &branch.selected {
                reveal = Some((key.clone(), rows.len() + 1 + offset));
            } else if current {
                reveal = Some((line.id.as_str().to_owned(), rows.len()));
            }
            let remote = people.get(&line.id).and_then(|one| self.remote_summary(one, cx));
            let pending = inboxes.map_or(0, |cache| cache.read(cx).pending(&line.id));
            rows.push((card() + CARD_GAP, self.assistant_row(line, groups.group(line.id.as_str()), current, &branch, remote, pending, cx)));
            rows.extend(branch.rows);
        }
        if let Some(pulse) = hidden {
            drawn += LINE;
            rows.push((LINE, self.assistant_more_row(lines.len(), pulse, cx)));
        }
        if !collapsed {
            for (height, row, selected) in self.room_rows(cx) {
                if let Some(key) = selected { reveal = Some((key, rows.len())); }
                drawn += height;
                rows.push((height, row));
            }
        }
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
        let mut top = TOP + HEADING + crate::scale::design(f32::from(branches.scroll.offset().y));
        let content = rows.into_iter().map(|(h, row)| {
            let item = self.bot_fade(top, h, true, row);
            top += h;
            item
        });
        let strip = div().id("side-assistant-tree").overflow_y_scroll().track_scroll(&branches.scroll)
            .flex_1().min_h_0().w_full().flex().flex_col().children(content);
        let head = self.bot_fade(TOP, HEADING, false, self.assistant_head(previews, visibility, cx));
        let spacer = div().flex_none().h(px(AFTER));
        let section = div().h(px(branches.drawn.get())).flex_none().w_full().px(px(design::XS))
            .pt(px(TOP)).flex().flex_col().child(head).child(strip).child(spacer);
        Some(probe::named(section, || "side-assistants".to_string()).into_any_element())
    }

    fn bot_fade(&self, top: f32, height: f32, scrolls: bool, row: gpui_kit::AnyElement) -> gpui_kit::AnyElement {
        let branches = &self.assistants.branches;
        let mut opacity = branches.cover.get().opacity(top + height / 2.0);
        if self.theme.glass && top < TOP + HEADING && scrolls {
            opacity *= ((top + height / 2.0 - TOP - HEADING) / 18.0).clamp(0.0, 1.0);
        }
        if opacity >= 1.0 { return row }
        div().flex_none().flex().flex_col().w_full().opacity(opacity).child(row).into_any_element()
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
            .lit_shaped(&theme, Lit::Row)
            .child(glyph(icon, controls::ICON_SMALL, theme.text_faint))
            .child(div().flex_1().min_w_0().truncate().text_size(px(WORDS)).text_color(theme.text)
                .child(SharedString::from(groups.title(n, tr!("Group")))));
        for (pulse, count) in priority::STATES.into_iter().zip(counts) {
            if count > 0 && pulse != Pulse::Quiet {
                let state = crate::activity::state_word(look_of(pulse).state());
                details.push(format!("{state} · {count}"));
                let badge = div().flex_none().flex().items_center().text_size(px(WORDS)).text_color(theme.text)
                    .gap(px(design::XS)).children(assistant_mark(pulse, &key, &theme))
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

    fn bot_template_choices(&mut self, anchor: Option<gpui_kit::Point<gpui_kit::Pixels>>, window: &mut Window, cx: &mut Context<Self>) {
        let owner = cx.weak_entity();
        let theme = self.theme;
        let at = anchor.unwrap_or_else(|| window.mouse_position());
        let popup = controls::build_menu(window, cx, None, move |mut menu, _, _| {
            for (import, key, label) in [(false, "bot-create-template", tr!("Start from a template")), (true, "bot-create-import", tr!("Import…"))] {
                let owner = owner.clone();
                menu = menu.item(controls::menu_item(move |_, _| {
                    probe::named(controls::menu_line(label, Default::default(), true, theme), || key.to_owned())
                }).on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        // The new sheet owns both the starter templates and the import preview.
                        this.open_assistant_sheet_at(None, anchor, window, cx);
                        if import && this.assistants.sheet.as_ref().is_some_and(|sheet| sheet.package_owner() == Some(None)) {
                            this.bot_package(false, window, cx);
                        }
                    }).ok();
                }));
            }
            menu
        });
        self.show_tab_menu("bot-template-choices", None, at, popup, window, cx);
    }

    fn assistant_head(&self, mut previews: Vec<(&Line, Pulse, bool, BloubState)>, visibility: Option<Heading>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let search = head_button("side-assistants-search", assets::SEARCH, theme)
            .tooltip(widgets::tip(tr!("Search bots"), None, None, theme))
            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.open_assistant_search(event.position(), window, cx);
            }));
        let plus = head_button("side-assistants-add", assets::PLUS, theme)
            .tooltip(widgets::tip(tr!("Create"), None, None, theme))
            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                let at = event.position();
                let theme = this.theme;
                let owner = cx.weak_entity();
                let popup = controls::build_menu(window, cx, Some(210.0), move |menu, _, _| {
                    creation_menu(menu, owner, Some(at), theme)
                });
                this.show_tab_menu("assistant-create", None, at, popup, window, cx);
            }));
        let closed = self.assistants.branches.collapsed;
        let key = "side-assistants-toggle";
        let handle = self.assistants.stop_of(key, cx);
        let mut heading = div().id("side-assistants-heading").w_full().flex_none().h(px(HEADING)).pt(px(HEADING_TOP))
            .flex().items_center().justify_between().px(px(sidebar::SIDE + design::SM - design::XS));
        let shown = if let Some(Heading { pointed, shown, .. }) = visibility {
            heading = heading.on_hover(move |now, _, cx| {
                pointed.update(cx, |pointed, cx| {
                    if *pointed != *now {
                        *pointed = *now;
                        cx.notify();
                    }
                });
            });
            shown
        } else { 0.0 };
        let toggle = div().id(key).flex().items_center().gap(px(design::XS)).h_full().cursor_pointer()
            .text_size(px(12.0)).text_color(theme.text_dim).font_weight(crate::theme::medium()).child(tr!("Bots"))
            .child(div().when(!closed, |el| el.opacity(shown))
                .child(glyph(if closed { assets::CHEVRON_RIGHT } else { assets::CHEVRON_DOWN }, controls::ICON_SMALL, theme.text_dim)))
            .tooltip(widgets::tip_with(tr!("Bots").into(), if closed { tr!("Expand") } else { tr!("Show less") }.into(), theme))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.toggle_bot_section(cx);
            }));
        let toggle = controls::key_stop(toggle, &handle, key, &theme);
        let mut end = div().flex_none().flex().items_center().gap(px(design::SM));
        if closed {
            previews.sort_by_key(|(_, pulse, unread, _)| preview::rank(*pulse == Pulse::Waiting, *unread, *pulse == Pulse::Working));
            let count = previews.len();
            let rooms = self.room_summaries(cx);
            let unread = room_unread(&rooms);
            let current = rooms.iter().find(|room| room.focused.is_some());
            let mut available = self.assistants.branches.width.get() - 92.0;
            end = end.gap(px(preview::GAP));
            if unread > 0 {
                available -= 2.0 * design::XS + 8.0 * room_count(unread).len() as f32 + preview::GAP;
            }
            if let Some(room) = current {
                let width = (available - 36.0).clamp(0.0, 100.0);
                available -= width + preview::GAP;
                let title = room.title.clone();
                let identity = div().id("assistant-preview-room").flex().items_center().gap(px(design::XS))
                    .max_w(px(width)).min_w_0().text_size(px(WORDS)).text_color(theme.text_dim).cursor_pointer()
                    .child(glyph(assets::CHAT, controls::ICON_SMALL, theme.text_dim))
                    .child(div().min_w_0().truncate().child(title.clone()))
                    .tooltip(widgets::tip_with(tr!("Room").into(), title, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.toggle_bot_section(cx);
                    }));
                end = end.child(probe::named(identity, || "assistant-preview-room".into()));
            }
            if unread > 0 {
                let badge = room_badge(unread, theme).id("assistant-preview-room-unread").cursor_pointer()
                    .tooltip(widgets::tip_of(format!("{} · {unread}", tr!("Unread Room messages")), None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.toggle_bot_section(cx);
                    }));
                end = end.child(probe::named(badge, || "assistant-preview-room-unread".into()));
            }
            let shown = preview::fit(count, available);
            for (line, pulse, _, state) in previews.into_iter().take(shown) {
                let key = format!("assistant-preview-{}", line.id.as_str());
                let id = line.id.clone();
                let face = div().id(SharedString::from(key.clone())).relative().size(px(preview::FACE)).flex_none().cursor_pointer()
                    .child(live_avatar(&id, state, preview::FACE, theme))
                    .children(assistant_mark(pulse, &key, &theme).map(|dot| {
                        div().absolute().bottom_0().right_0().size(px(DOT)).child(sidebar::cutout_ring(DOT, theme)).child(dot)
                    }))
                    .tooltip(widgets::tip_with(line.name.clone(), line.agent.clone(), theme))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.sidebar_conversation(&id, event.position(), window, cx);
                    }));
                let handle = self.assistants.stop_of(&key, cx);
                end = end.child(probe::named(controls::key_stop(face, &handle, key.clone(), &theme), move || key));
            }
            if shown < count {
                let key = "assistant-preview-more";
                let more = div().id(key).cursor_pointer().text_color(theme.text_dim).text_size(px(WORDS))
                    .child(format!("+{}", count - shown))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.toggle_bot_section(cx);
                    }));
                let handle = self.assistants.stop_of(key, cx);
                end = end.child(probe::named(controls::key_stop(more, &handle, key, &theme), || key.to_owned()));
            }
        } else if shown > 0.0 {
            end = end.opacity(shown).child(probe::named(search, || "side-assistants-search".to_string()))
                .child(probe::named(plus, || "side-assistants-add".to_string()));
        }
        heading
            .child(probe::named(toggle, || key.to_owned())).child(end).into_any_element()
    }

    fn toggle_bot_section(&mut self, cx: &mut Context<Self>) {
        self.assistants.branches.toggle_section();
        self.save_disclosure(cx);
        cx.notify();
    }

    fn assistant_row(&self, line: &Line, group: Option<u64>, current: bool, branch: &Branch,
        remote: Option<super::assistant_computer::RemoteSummary<'_>>, pending: usize, cx: &mut Context<Self>) -> gpui_kit::AnyElement
    {
        let theme = self.theme;
        let stem = format!("side-assistant-{}", line.id.as_str());
        let front = current && branch.selected.is_none() && self.focused_room(cx).is_none();
        let expanded = self.assistants.branches.open.contains(line.id.as_str());
        let first = branch.first.clone();
        // Two assistants of one name are told apart by whose they are.
        let whose = line.twin.then(|| super::assistants::whose_words(line.reach, &line.place));
        let title = match &whose {
            Some(whose) => format!("{} \u{b7} {whose}", line.name),
            None => line.name.clone(),
        };
        // What a script presses it by: the name, with whose it is where two share one.
        let named = format!("side-assistant-{}", probe::slug(&title, || "assistant".to_string()));
        let remote = remote.map(|summary| {
            use crate::machines::Status;
            let name = crate::report::redact(summary.name);
            let status = match (summary.status, summary.folder) {
                (_, Err(fault)) => fault.to_string(),
                (Some(Status::Ready), Ok(_)) => tr!("Ready").to_string(),
                (Some(Status::Connecting), _) => tr!("Connecting").to_string(),
                (Some(Status::Reconnecting(_)), _) => tr!("Reconnecting").to_string(),
                _ => tr!("Offline").to_string(),
            };
            (format!("{name} · {status}"), summary.status == Some(Status::Ready) && summary.folder.is_ok())
        });
        let tip = {
            let mut said = vec![line.agent.clone()];
            if !line.role.is_empty() {
                said.push(line.role.clone());
            }
            if let Some((computer, _)) = &remote {
                said.insert(0, computer.clone());
            } else if let Some(blocked) = &line.repair {
                said.insert(0, super::assistants::why_words(&blocked.why, &line.agent));
            }
            said.join(". ")
        };
        let id = line.id.clone();
        let key_id = line.id.clone();
        let (menu_id, revision) = (line.id.clone(), line.revision);
        let more_id = id.clone();
        let more = head_button(SharedString::from(format!("{stem}-more")), assets::MORE, theme)
            .tooltip(widgets::tip(tr!("Settings"), None, None, theme))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.open_assistant_menu(more_id.clone(), revision, event.position(), window, cx);
            }));
        let new_id = id.clone();
        let plus = head_button(SharedString::from(format!("{stem}-new")), assets::PLUS, theme)
            .tooltip(widgets::tip(tr!("New Thread"), None, None, theme))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.new_sidebar_thread(&new_id, event.position(), window, cx);
            }));
        let slug = branch_slug(line);
        let actions = div().absolute().right_0().top_0().flex().items_center().gap(px(design::XS)).opacity(0.0)
            .group_hover(stem.clone(), |style| style.opacity(1.0))
            .child(self.branch_toggle(line, cx))
            .child(probe::named(plus, || format!("assistant-new-thread-{}", line.id.as_str())))
            .child(probe::named(more, move || format!("assistant-more-{slug}")));
        let pulse = branch.pulse(line.pulse);
        let avatar_id = line.id.clone();
        let avatar_key = format!("{stem}-avatar");
        let side = if self.list_at_right() { widgets::TipSide::Left } else { widgets::TipSide::Right };
        let anchor = widgets::Anchor::default().beside(side);
        let mut picture = div().relative().flex_none().size(px(tile()))
            .child(live_avatar(&line.id, branch.bloub(pulse), tile(), theme))
            .id(SharedString::from(avatar_key.clone()))
            .role(gpui_kit::Role::Button)
            .aria_label(tr!("Change avatar"))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.pick_avatar(avatar_id.clone(), revision, window, cx);
            }));
        anchor.hang(picture.interactivity(), widgets::tip_with(tr!("Change avatar").to_owned(), line.name.clone(), theme));
        let avatar_handle = self.assistants.stop_of(&avatar_key, cx);
        let picture = controls::key_stop(picture, &avatar_handle, avatar_key.clone(), &theme);
        let picture = probe::named(picture, move || avatar_key);
        let picture = if current { probe::named(picture, || "assistant-menu-avatar".into()) } else { picture };
        // Where two share one name, what tells them apart is the last thing a narrow row gives up: the name is cut at its end and whose it is stays whole.
        let name = match group {
            Some(number) => format!("{} · {}", line.name, group_menu::label(number)),
            None => line.name.clone(),
        };
        let unread = branch.unread || line.pulse == Pulse::Done;
        let first_line = div().relative().w_full().h(px(20.0)).flex().items_center()
            .text_size(px(NAME)).line_height(px(20.0)).text_color(theme.text)
            .font_weight(if unread { gpui_kit::FontWeight::SEMIBOLD } else { crate::theme::medium() })
            .child(div().min_w_0().flex_1().flex().overflow_hidden()
                .child(div().min_w_0().truncate().child(SharedString::from(name)))
                .children(whose.map(|whose| div().flex_none().whitespace_nowrap().child(format!(" · {whose}")))))
            .child(div().flex_none().min_w(px(3.0 * HEAD_BUTTON + 2.0 * design::XS)).justify_end().flex().items_center().gap(px(design::XS))
                .font_features(controls::card_kit::tabular()).text_size(px(10.5)).text_color(theme.text_faint)
                .group_hover(stem.clone(), |s| s.opacity(0.0))
                .children(branch.split.map(|panes| {
                    div().flex().items_center().child(glyph(assets::SPLIT_RIGHT, controls::ICON_SMALL, theme.text_dim)).child(panes.to_string())
                }))
                .children(assistant_mark(pulse, &stem, &theme))
                .children(branch.age.map(crate::elapsed::short)))
            .child(actions);
        let (words, ink) = if let Some((computer, ready)) = remote {
            (computer, if ready { theme.text_dim } else { theme.warn })
        } else if let Some(blocked) = &line.repair {
            (next_words(blocked.next).to_owned(), theme.warn)
        } else if pulse == Pulse::Waiting {
            let why = branch.activity_text.as_deref().unwrap_or(tr!("Waiting for approval"));
            (format!("{}: {why}", tr!("Needs you")), theme.warn)
        } else if pulse == Pulse::Working {
            (branch.activity_text.clone().unwrap_or_else(|| tr!("Working").to_owned()), theme.text_dim)
        } else {
            (branch.preview.clone().unwrap_or_else(|| if line.role.is_empty() { line.agent.clone() } else { line.role.clone() }), theme.text_dim)
        };
        let second = div().w_full().h(px(16.0)).flex().items_center().gap(px(design::XS))
            .text_size(px(12.0)).line_height(px(16.0)).text_color(ink)
            .child(div().flex_1().min_w_0().truncate().child(crate::graphemes::on_one_line(&words).into_owned()))
            .children(self.inbox_badge(line, pending, cx))
            .children(self.suggestion_badge(line, cx));
        let mut row = div().id(SharedString::from(stem.clone())).relative().group(stem.clone())
            .w_full().flex_none().h(px(card())).mb(px(CARD_GAP)).flex().items_center().gap(px(design::SM))
            .pl(px(design::XS + 1.0)).pr(px(design::SM)).rounded_by(design::row_corner(card())).cursor_pointer()
            .when(front, |row| row.bg(design::picked_tab(&theme)))
            .lit_shaped(&theme, Lit::Row)
            .child(anchor.mark())
            .child(picture)
            .child(div().flex_1().min_w_0().flex().flex_col().child(first_line).child(second))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "left" | "right") && !event.keystroke.modifiers.shift {
                    cx.stop_propagation();
                    let key = key_id.as_str();
                    if expanded != (event.keystroke.key == "right") {
                        this.toggle_threads(key, cx);
                    } else if event.keystroke.key == "right" && let Some(first) = &first {
                        let child = this.assistants.stop_of(first, cx);
                        window.focus(&child, cx);
                    }
                } else if event.keystroke.key == "contextmenu" || (event.keystroke.key == "f10" && event.keystroke.modifiers.shift) {
                    cx.stop_propagation();
                    this.open_assistant_menu(key_id.clone(), revision, window.mouse_position(), window, cx);
                }
            }))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.sidebar_conversation(&id, event.position(), window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_assistant_menu(menu_id.clone(), revision, event.position, window, cx);
                }),
            );
        anchor.hang(row.interactivity(), widgets::tip_with(title, tip, theme));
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
            .lit_shaped(&theme, Lit::Row)
            .child(div().flex_1().min_w_0().truncate().text_size(px(WORDS)).text_color(theme.text_faint).child(SharedString::from(words)))
            .children(assistant_mark(hidden, "side-assistants-more", &theme))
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
            self.say_here(tr!("Wait until the bot is idle and try again.").to_string(), true, cx);
            return;
        }
        self.assistant_add_chat(pane, id, window, cx);
    }

    /// Keep the same actions for every bot. Recheck the focused Thread when sharing
    /// and the revision drawn in the row when putting a bot away.
    pub(super) fn open_assistant_menu(&mut self, id: AssistantId, revision: u64, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        #[derive(Clone, Copy)]
        enum Pick { New, Search, Edit, Memory, Duplicate, Share, Group, Archive }
        let theme = self.theme;
        let owner = cx.weak_entity();
        let popup = controls::build_menu(window, cx, None, move |menu, _, _| {
            let mut menu = menu.min_w(px(200.0)).scrollable(false);
            for (pick, key, title, icon) in [
                (Pick::New, "assistant-menu-new-thread", tr!("New Thread"), assets::PLUS),
                (Pick::Search, "assistant-menu-search", tr!("Search"), assets::SEARCH),
                (Pick::Edit, "assistant-menu-edit", tr!("Edit…"), assets::PENCIL),
                (Pick::Memory, "assistant-menu-decisions", tr!("Memory"), assets::BOOK),
                (Pick::Duplicate, "assistant-menu-like", tr!("Duplicate…"), assets::COPY),
                (Pick::Share, "assistant-menu-share", tr!("Share template…"), assets::LINK),
                (Pick::Group, "assistant-menu-group", tr!("Move to group…"), assets::FOLDER),
                (Pick::Archive, "assistant-menu-put-away", tr!("Put away"), assets::ARCHIVE),
            ] {
                if matches!(pick, Pick::Duplicate | Pick::Archive) {
                    menu = menu.separator();
                }
                let (owner, id) = (owner.clone(), id.clone());
                menu = menu.item(controls::menu_item(move |_, _| {
                    let look = controls::MenuLook { icon: Some(icon), ..Default::default() };
                    probe::named(controls::menu_line(title, look, true, theme).h(px(26.0)), || key.to_owned())
                }).on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        match pick {
                            Pick::New => this.new_sidebar_thread(&id, at, window, cx),
                            Pick::Search => this.search_for_bot(&id, at, window, cx),
                            Pick::Edit => this.open_assistant_sheet(Some(id.clone()), window, cx),
                            Pick::Memory => this.open_assistant_notes(id.clone(), super::assistant_notes::View::Decisions, window, cx),
                            Pick::Duplicate => this.open_assistant_sheet_like(id.clone(), window, cx),
                            Pick::Share => {
                                // Sharing is bound to the focused personal bot. Never export another row's template.
                                if let Some(pane) = this.strip_thread(&id, cx)
                                    && this.space_tie(pane, cx).is_some_and(|tie| tie.assistant == id)
                                {
                                    this.assistant_share(pane, window, cx);
                                } else {
                                    this.say_here(tr!("Open an idle personal bot to share a template").to_owned(), true, cx);
                                }
                            }
                            Pick::Group => this.group_from_row(&id, at, window, cx),
                            Pick::Archive => this.archive_assistant(&id, revision, cx),
                        }
                    }).ok();
                }));
            }
            menu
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
    Pending(ProjectId, PaneId),
    // A verified pane can outlive its index entry. Only the exact pane is
    // reachable here, without granting permission to edit or resume it.
    Held(ProjectId, PaneId, Option<crate::assistants::id::BindingId>),
    Thread(ProjectId, String),
}

/// Matching a live tab only claims its place in Projects. It never opens a session.
pub(super) enum Claim {
    Conversation { pane: PaneId, assistant: AssistantId, project: ProjectId, binding: Option<String> },
    Worker(PaneId),
}

type LiveRow<'a> = dyn FnMut(Claim, &mut Branch, &mut Context<Workspace>) -> Option<()> + 'a;

struct Item {
    live: Option<PaneId>,
    key: String,
    title: String,
    detail: String,
    order: thread_rows::Order,
    action: Action,
}

#[derive(Default)]
pub(super) struct Branch {
    rows: Vec<(f32, gpui_kit::AnyElement)>,
    height: f32,
    active: usize,
    unread: bool,
    activity_text: Option<String>,
    expression: Option<BloubState>,
    preview: Option<String>,
    questions: HashSet<String>,
    busy: HashSet<String>,
    worker_parent: Option<String>,
    parents: Vec<Option<String>>,
    ready: usize,
    first: Option<String>,
    selected: Option<(String, usize)>,
    waiting: bool,
    age: Option<u64>,
    split: Option<usize>,
    open: bool,
    pub tasks: std::collections::HashSet<PaneId>,
}

impl Branch {
    fn bloub(&self, pulse: Pulse) -> BloubState {
        match pulse {
            Pulse::Waiting => BloubState::Listen,
            Pulse::Working => self.expression.unwrap_or(BloubState::Work),
            Pulse::Quiet if self.age.is_some() && !Self::recent(self.age) => BloubState::Sleep,
            Pulse::Quiet | Pulse::Done | Pulse::Failed => BloubState::Idle,
        }
    }

    fn pulse(&self, own: Pulse) -> Pulse {
        if self.waiting || own == Pulse::Waiting {
            Pulse::Waiting
        } else if own == Pulse::Working || self.active > 0 {
            Pulse::Working
        } else {
            own
        }
    }

    pub fn activity(&mut self, age: Option<u64>) {
        self.age = self.age.into_iter().chain(age).min();
    }

    fn recent(age: Option<u64>) -> bool {
        age.is_some_and(|age| age < 86_400)
    }

    pub fn completed(&mut self, age: Option<u64>) {
        if Self::recent(age) { self.ready += 1 }
    }

    pub fn worker(&mut self, waiting: bool, selected: bool, key: String, height: f32, row: gpui_kit::AnyElement) {
        self.active += 1;
        self.waiting |= waiting;
        if !self.open { return }
        if selected { self.selected = Some((key.clone(), self.rows.len())); }
        self.first.get_or_insert(key);
        self.height += height;
        self.parents.push(self.worker_parent.clone());
        self.rows.push((height, row));
    }
}

impl Workspace {
    fn save_disclosure(&mut self, cx: &mut Context<Self>) {
        if self.assistants.branches.save().is_err() {
            self.say_here_error(tr!("The bot list did not save").to_string(), cx);
        }
    }

    pub(super) fn new_sidebar_thread(&mut self, id: &AssistantId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.assistants.store.read().get(id).is_some_and(|one| !one.host.is_empty()) {
            let _ = self.open_remote_bot(id, cx);
        } else {
            self.new_bot_thread(id, None, at, window, cx);
        }
    }

    /// Repeated presses must neither navigate back nor start another Thread.
    /// The general assistant action may queue Overview before the chat mounts.
    fn sidebar_conversation(&mut self, id: &AssistantId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        use super::assistants::Act;
        let snapshot = self.assistants.store.read();
        let Some(one) = snapshot.get(id).filter(|one| one.is_active() && self.machine.is_none()) else { return };
        if !one.host.is_empty() {
            let _ = self.open_remote_bot(id, cx);
            return;
        }
        if self.repair_from_sidebar(one, window, cx) { return }
        let act = self.assistant_act(id.as_str(), cx);
        // An expanded owner is also a way back from a child to the anchored
        // conversation. A draft without a saved session keeps its focus.
        if self.assistants.branches.open.contains(id.as_str()) {
            let focused = self.tabs.get(self.active).map(|tab| tab.focused);
            let held = focused.and_then(|pane| self.tie_of_pane(pane, &snapshot, cx))
                .filter(|tie| &tie.assistant == id);
            let project = held.as_ref().and_then(|tie| tie.binding.as_ref().map(|_| &tie.project))
                .or_else(|| match &act {
                    Act::Resume { binding, .. } => one.bindings.iter().find(|b| &b.id == binding).map(|b| &b.project),
                    _ => None,
                });
            if let Some(home) = project.and_then(|project| self.sidebar_home(one, project))
                && held.as_ref().and_then(|tie| tie.binding.as_ref()) != Some(&home.id)
                && crate::assistants::reopen::eligible(&snapshot, id, home)
            {
                if self.focused_room(cx).is_some() {
                    self.room_action(crate::chat_ui::assistant_room::Action::Close, window, cx);
                }
                return self.open_bound_thread(id, &home.project, home.id.as_str(), window, cx);
            }
        }
        if matches!(act, Act::Refuse(_)) && one.allowed.len() > 1 {
            return self.rail_home(id, at, window, cx);
        }
        self.show_sidebar_conversation(id, act, at, window, cx);
    }

    fn show_sidebar_conversation(&mut self, id: &AssistantId, act: super::assistants::Act,
        at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        use super::assistants::Act;
        use crate::open_door::Said;
        let pane = match act {
            Act::Back => self.tabs.get(self.active).map(|tab| tab.focused),
            act => {
                if matches!(act, Act::Allow(_)) { self.assistants.asked_at = Some(at); }
                let target = match &act { Act::Front(pane) => Some(*pane), _ => None };
                if !matches!(self.assistant_do(act, window, cx), Said::Went | Said::Opened) { return }
                target.or_else(|| self.tabs.get(self.active).map(|tab| tab.focused))
            }
        };
        if let Some(pane) = pane {
            if self.focused_room(cx).is_some() {
                self.room_action(crate::chat_ui::assistant_room::Action::Close, window, cx);
            }
            self.space_conversation(pane, id, cx);
            self.focus_pane(pane, window, cx);
        }
    }

    /// Home is a page, not a request to resume the default Thread. A restored
    /// child may already host it while the default has no usable resume row.
    pub(in crate::workspace) fn rail_home(&mut self, id: &AssistantId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        use super::assistants::Act;
        let snapshot = self.assistants.store.read();
        let Some(one) = snapshot.get(id).filter(|one| one.is_active() && self.machine.is_none()) else { return };
        if !one.host.is_empty() {
            let _ = self.open_remote_bot(id, cx);
            return;
        }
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
                            if snapshot.get(&target).is_some_and(|one| one.is_active() && one.allowed.contains(&grant)) {
                                let act = this.assistant_act_in(target.as_str(), Some(&grant.project), cx);
                                this.show_sidebar_conversation(&target, act, at, window, cx);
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

    fn toggle_threads(&mut self, key: &str, cx: &mut Context<Self>) {
        self.assistants.branches.toggle_open(key);
        self.save_disclosure(cx);
        cx.notify();
    }

    fn branch_toggle(&self, line: &Line, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let key = line.id.as_str().to_string();
        let open = self.assistants.branches.open.contains(&key);
        let icon = if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT };
        let name = format!("assistant-toggle-{}", branch_slug(line));
        let stable = format!("assistant-toggle-{key}");
        let button = head_button(SharedString::from(stable.clone()), icon, self.theme)
            .tooltip(widgets::tip(if open { tr!("Show less") } else { tr!("Expand") }, None, None, self.theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.toggle_threads(&key, cx);
            }));
        let toggle = div().flex_none().w(px(HEAD_BUTTON)).flex().items_center().child(button);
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
            self.notice_error(tr!("Search bots again"), cx);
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

    fn sidebar_home<'a>(&self, one: &'a crate::assistants::record::Assistant, project: &ProjectId)
        -> Option<&'a crate::assistants::binding::Binding>
    {
        one.home_binding(project, |binding| {
            let Some(session) = binding.conversation.as_deref() else { return false };
            let agent = &binding.who.agent;
            let past = self.assistant_resume_row(agent, session).ok().flatten();
            past.is_some_and(|p| p.archived) || self.thread_marks(agent, session, past.map(|p| p.at)).1
        })
    }

    // Search and disclosure share the same eligibility checks. Only search
    // needs every Project label, and closed branches need only live panes.
    fn assistant_items(&self, line: &Line, mut branch: Option<&mut Branch>, cx: &gpui_kit::App) -> Vec<Item> {
        let searching = branch.is_none();
        let state = &self.assistants.branches;
        let snapshot = self.assistants_seen().snapshot;
        let Some(one) = snapshot.get(&line.id) else { return Vec::new() };
        let now = crate::sessions::wall_now();
        // Session ids can collide across providers. Don't label a row with another owner's history.
        let mut cached = state.conflicts.borrow_mut();
        if cached.as_ref().is_none_or(|(rev, _)| *rev != snapshot.revision()) {
            let mut sessions = HashSet::new();
            let conflicts = snapshot.active().flat_map(|owner| &owner.bindings).filter(|b| b.is_active())
                .filter_map(|b| b.conversation.as_deref()).filter(|&session| !sessions.insert(session))
                .map(str::to_owned).collect();
            *cached = Some((snapshot.revision(), conflicts));
        }
        let conflicts = &cached.as_ref().unwrap().1;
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
                live: Some(pane), key: format!("pending-{pane}"),
                title: held.terminal.read(cx).chat().and_then(|chat| chat.title.as_deref())
                    .map(str::trim).filter(|title| !title.is_empty()).unwrap_or(tr!("New Thread")).to_owned(),
                detail: String::new(),
                order: thread_rows::Order { active: true, ..Default::default() },
                action: Action::Pending(owner.project, pane),
            });
        }
        let pending = threads.len();
        let homes: HashSet<_> = one.allowed.iter().filter_map(|folder|
            self.sidebar_home(one, &folder.project).map(|tie| &tie.id)).collect();
        for binding in one.bindings.iter().rev().filter(|b| matches!(b.part, Part::Talks)) {
            let Some(session) = binding.conversation.as_deref().filter(|s| !s.is_empty()) else { continue };
            let Some(folder) = one.allowed.iter().find(|folder| folder.project == binding.project) else { continue };
            let agent_changed = (binding.who.agent != one.talks.agent && one.thread_seat(binding).is_none())
                || binding.retired.is_some_and(|end| matches!(end.why, crate::assistants::binding::Ended::AgentChanged));
            if !binding.who.host.is_empty() || binding.who.host != one.host || !binding.who.account.is_empty()
                || conflicts.contains(session)
                || snapshot.sole_holder_of(session).is_some_and(|(_, held)| held.id != binding.id)
                || binding.retired.is_some_and(|end| !matches!(
                    end.why,
                    crate::assistants::binding::Ended::Closed | crate::assistants::binding::Ended::AgentChanged
                ))
            {
                continue;
            }
            let Ok(past) = self.assistant_resume_row(&binding.who.agent, session) else { continue };
            if past.is_some_and(|row| row.archived) {
                continue;
            }
            if !agent_changed && !crate::assistants::reopen::eligible(&snapshot, &line.id, binding) {
                continue;
            }
            if past.is_some_and(|row| row.cwd != std::path::Path::new(&folder.root)) {
                continue;
            }
            let Ok(holder) = self.strip_holder(binding, session, &folder.root, cx) else { continue };
            let live = holder.and_then(|(id, _)| self.panes.get_key_value(&id));
            if agent_changed && live.is_none() && past.is_none() {
                continue;
            }
            let (mark, archived) = self.thread_marks(&binding.who.agent, session, past.map(|p| p.at));

            let made = UNIX_EPOCH.checked_add(std::time::Duration::from_secs(binding.made)).unwrap_or(UNIX_EPOCH);
            let at = past.map_or(made, |p| p.at.max(made));
            let mut age = now.duration_since(at).unwrap_or_default().as_secs();
            if let Some((_, held)) = live {
                let terminal = held.terminal.read(cx);
                let last = terminal.chat().and_then(|chat| chat.told_time(chat.items.len().checked_sub(1)?));
                if let Some(last) = last {
                    age = age.min(now.duration_since(last).unwrap_or_default().as_secs());
                }
                if super::assistants::pulse_of(held, terminal) != Pulse::Quiet {
                    age = age.min(terminal.silent_for().as_secs());
                }
            }
            let home = homes.contains(&binding.id);
            let order = thread_rows::Order { age, archived, home, pinned: self.thread_pinned(&mark), ..Default::default() };
            if let Some(branch) = branch.as_deref_mut() {
                if !archived && at > UNIX_EPOCH { branch.activity(Some(age)); }
                if !branch.open {
                    if let Some((pane, _)) = live.filter(|_| binding.is_active()) {
                        threads.push(Item {
                            live: Some(*pane), key: binding.id.as_str().to_owned(), title: String::new(), detail: String::new(), order,
                            action: Action::Thread(binding.project.clone(), binding.id.as_str().to_owned()),
                        });
                    }
                    continue;
                }
            }
            let title = self.session_given(&mark).or_else(|| {
                live.and_then(|(_, pane)| pane.terminal.read(cx).chat()?.title.as_deref())
                    .map(str::trim).filter(|s| !s.is_empty())
                    .or_else(|| past.map(|p| p.title.trim()).filter(|s| !s.is_empty()))
                    .map(str::to_owned)
            }).unwrap_or_else(|| format!("{} {}", tr!("Thread"), binding.generation));
            let mut detail = if searching && at > UNIX_EPOCH { crate::elapsed::ago_at(now, at) } else { String::new() };
            if searching || one.allowed.len() > 1 {
                let path = std::path::Path::new(&folder.root);
                let label = self.folder_label(path);
                let project = if one.allowed.iter().any(|other| other.project != folder.project
                    && self.folder_label(std::path::Path::new(&other.root)) == label) {
                    folder.root.clone()
                } else { label };
                detail = if one.allowed.len() == 1 || detail.is_empty() { project } else { format!("{project} · {detail}") };
            }
            if home && searching {
                detail = if detail.is_empty() {
                    tr!("Default Thread").to_owned()
                } else {
                    format!("{} · {detail}", tr!("Default Thread"))
                };
            }
            let action = if agent_changed {
                if let Some((pane, _)) = live {
                    Action::Held(binding.project.clone(), *pane, Some(binding.id.clone()))
                } else {
                    Action::Thread(binding.project.clone(), binding.id.as_str().to_owned())
                }
            } else {
                Action::Thread(binding.project.clone(), binding.id.as_str().to_owned())
            };
            threads.push(Item {
                live: live.filter(|_| binding.is_active() || agent_changed).map(|(pane, _)| *pane),
                key: binding.id.as_str().to_owned(), title, detail, order, action,
            });
        }
        if !searching {
            let mut lists = state.lists.borrow_mut();
            let list = lists.entry(line.id.as_str().to_owned()).or_default();
            for item in &threads[pending..] {
                if let Some(pane) = item.live { list.bind(pane, &item.key); }
            }
            let saved = one.bindings.iter().filter(|b| b.part == Part::Talks && b.conversation.is_some())
                .map(|b| (b.made, b.generation, b.id.as_str().to_owned())).collect();
            let waiting: Vec<_> = threads[..pending].iter().map(|item| item.key.clone()).collect();
            list.update(saved, &waiting);
            state.remember(line.id.as_str(), list);
        }
        if branch.is_some_and(|branch| branch.open) {
            for tab in &self.tabs {
                let mut panes = tab.root.leaves();
                panes.sort_unstable();
                for pane in panes {
                    if threads.iter().any(|item| item.live == Some(pane)) { continue }
                    let Some(tie) = self.tie_of_pane(pane, &snapshot, cx).filter(|tie| tie.assistant == line.id) else { continue };
                    let Some(held) = self.panes.get(&pane) else { continue };
                    let terminal = held.terminal.read(cx);
                    let title = terminal.chat().and_then(|chat| chat.title.clone()).unwrap_or_else(|| tr!("Thread").to_string());
                    threads.push(Item {
                        live: Some(pane), key: format!("held-{pane}"), title, detail: tr!("Open Thread").to_owned(),
                        order: thread_rows::Order { age: terminal.silent_for().as_secs(), ..Default::default() },
                        action: Action::Held(tie.project, pane, tie.binding),
                    });
                }
            }
        }
        threads
    }

    fn branch_rows(&self, line: &Line, live_row: &mut LiveRow<'_>, cx: &mut Context<Self>) -> Branch {
        let state = &self.assistants.branches;
        let mut branch = Branch { open: !state.collapsed && state.open.contains(line.id.as_str()), ..Default::default() };
        let snapshot = self.assistants_seen().snapshot;
        let Some(one) = snapshot.get(&line.id) else { return branch };
        let now = crate::sessions::wall_now();
        let age = |then| now.duration_since(then).unwrap_or_default().as_secs();
        if let Some(at) = UNIX_EPOCH.checked_add(std::time::Duration::from_secs(one.made)).filter(|_| one.made > 0) {
            branch.activity(Some(age(at)));
        }
        self.group_work(one, line, &mut branch, live_row, cx);
        let items = self.assistant_items(line, Some(&mut branch), cx);
        let mut latest = u64::MAX;
        if items.iter().any(|item| matches!(item.action, Action::Pending(..))) { branch.activity(Some(0)); }
        for item in &items {
            let Some(pane) = item.live else { continue };
            if let Some(held) = self.panes.get(&pane) {
                let terminal = held.terminal.read(cx);
                let pulse = super::assistants::pulse_of(held, terminal);
                branch.unread |= pulse == Pulse::Done;
                if let Some(chat) = terminal.chat() {
                    if pulse == Pulse::Working && branch.expression != Some(BloubState::Speak) {
                        branch.expression = Some(if chat.writing_item().is_some() {
                            BloubState::Speak
                        } else if matches!(chat.doing().now, Some(crate::activity::Now::Thinking)) {
                            BloubState::Think
                        } else {
                            BloubState::Work
                        });
                    }
                    let activity = match pulse {
                        Pulse::Waiting => chat.asked().map(|ask| ask.title.as_str()),
                        Pulse::Working if !branch.waiting && line.pulse != Pulse::Waiting =>
                            chat.working.as_ref().and_then(|work| work.doing.as_deref()),
                        _ => None,
                    };
                    if let Some(words) = activity.filter(|words| !words.is_empty()) {
                        branch.activity_text = Some(crate::graphemes::head(words, 160).to_owned());
                    }
                    if !state.collapsed && !item.order.archived && item.order.age < latest {
                        let mark = chat.items.mark();
                        let mut previews = state.previews.borrow_mut();
                        if previews.get(&pane).is_none_or(|(seen, _)| *seen != mark) {
                            let text = chat.items.last_said().map(|said| crate::graphemes::head(said.trim(), 160).to_owned());
                            previews.insert(pane, (mark, text));
                        }
                        if let Some((_, Some(said))) = previews.get(&pane) {
                            branch.preview = Some(said.clone());
                            latest = item.order.age;
                        }
                    }
                }
            }
            let (project, binding) = match &item.action {
                Action::Thread(project, key) => (project.clone(), Some(key.clone())),
                Action::Pending(project, _) => (project.clone(), None),
                Action::Held(..) => continue,
            };
            branch.worker_parent = binding.clone();
            let claim = Claim::Conversation { pane, assistant: line.id.clone(), project, binding };
            live_row(claim, &mut branch, cx);
            branch.worker_parent = None;
        }
        if !branch.open { return branch }
        self.thread_tree(line, items, &mut branch, cx);
        if branch.ready > 0 {
            let theme = self.theme;
            let name = format!("assistant-{}-ready", branch_slug(line));
            let id = line.id.clone();
            let row = div().id(SharedString::from(name.clone())).flex_none().h(px(LINE)).flex().items_center()
                .pl(px(avatar_column() + design::SM)).text_size(px(WORDS)).text_color(theme.text_faint)
                .rounded_by(design::row_corner(LINE)).cursor_pointer().lit_shaped(&theme, Lit::Row)
                .child(tr_f!("{count} ready", count = branch.ready))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_assistant_notes(id.clone(), super::assistant_notes::View::History, window, cx);
                }));
            let handle = self.assistants.stop_of(&name, cx);
            let row = controls::key_stop(row, &handle, name.clone(), &theme);
            // The creation action remains the final row.
            branch.rows.insert(branch.rows.len() - 1, (LINE, probe::named(row, move || name).into_any_element()));
            branch.height += LINE;
        }
        branch
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_threads_keep_pins_ahead_of_recent_history_and_omit_archived_rows() {
        let project = ProjectId::of("", Path::new("/project"));
        let item = |age: u64, pinned, archived| Item {
            live: None, key: age.to_string(), title: String::new(), detail: String::new(),
            action: Action::Thread(project.clone(), age.to_string()),
            order: thread_rows::Order { age, pinned, archived, ..Default::default() },
        };
        let mut rows = vec![item(1, true, true), item(7, false, false), item(100, true, false), item(2, false, false)];
        recent_threads(&mut rows);
        assert_eq!(rows.iter().map(|r| r.order.age).collect::<Vec<_>>(), [100, 2, 7]);
    }

    #[gpui_kit::test]
    fn the_split_count_follows_the_bot_through_focus_changes_and_close(cx: &mut gpui_kit::TestAppContext) {
        use crate::testkit::assistants::of_project;
        use crate::wire::AgentState;
        use crate::workspace::assistants_tests::{changed, claude_thread, found_agents, project_folder, scene, tie, with};

        let (opened, store) = scene(cx, "bot-pane-count", &[(71291, "bot"), (71292, "outside")]);
        let (_guard, handle, ws, _clock) = opened;
        found_agents(cx, &ws, &["claude"]);
        let root = project_folder("bot-pane-count");
        let owner = store.create(of_project("River", &root.to_string_lossy())).unwrap();
        tie(&store, &owner, &root, "claude", "bot-pane-count");
        claude_thread(cx, &ws, 71291, &root, "bot-pane-count", AgentState::Done);
        with(cx, handle, &ws, |ws, window, cx| {
            ws.chat_changed(71291, window, cx);
            ws.select_tab_at(0, window, cx);
        });
        changed(cx, &ws);
        with(cx, handle, &ws, |ws, window, cx| {
            let lines = ws.assistant_lines(cx);
            assert!(ws.bot_tabs(&lines, cx).splits.is_empty());
            ws.split(Axis::Columns, window, cx);
            let extra = ws.tabs[0].focused;
            ws.session.unregister(extra);
            let tabs = ws.bot_tabs(&lines, cx);
            assert_eq!(tabs.front.as_ref(), Some(&owner));
            assert_eq!(tabs.splits.get(&owner), Some(&2));
            assert!(tabs.owned.contains(&ws.tabs[0].id));
            assert!(!tabs.owned.contains(&ws.tabs[1].id));
            ws.select_tab_at(1, window, cx);
            assert_eq!(ws.bot_tabs(&lines, cx).splits.get(&owner), Some(&2));
            ws.select_tab_at(0, window, cx);
            ws.close_pane_by_id(extra, window, cx);
            assert!(ws.bot_tabs(&lines, cx).splits.is_empty());
        });
    }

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
            // Home now leaves the conversation visible. The old Overview was removed
            // with the inspector, and only a task result can cover the Thread.
            assert!(!ws.panes[&71204].chat.as_ref().unwrap().read(cx).space_is_up());
            assert_eq!(ws.panes[&71204].terminal.read(cx).session(), Some("downstream"));
            for _ in 0..2 {
                ws.sidebar_conversation(&owner, window.mouse_position(), window, cx);
                assert_eq!(ws.tabs[ws.active].focused, 71204);
                assert!(!ws.panes[&71204].chat.as_ref().unwrap().read(cx).space_is_up());
            }
            ws.rail_home(&owner, window.mouse_position(), window, cx);
            assert_eq!(ws.tabs[ws.active].focused, 71204);
            assert!(!ws.panes[&71204].chat.as_ref().unwrap().read(cx).space_is_up());
            assert_eq!(ws.panes[&71204].terminal.read(cx).session(), Some("downstream"));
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
                ws.sidebar_conversation(id, window.mouse_position(), window, cx);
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
    fn only_recent_completions_contribute_to_the_summary() {
        let mut branch = Branch::default();
        for age in [None, Some(0), Some(86_399), Some(86_400), Some(u64::MAX)] {
            branch.completed(age);
        }
        assert_eq!(branch.ready, 2);
        assert_eq!(branch.active, 0);
        branch.activity(Some(601));
        branch.activity(None);
        branch.activity(Some(30));
        branch.activity(Some(400));
        assert_eq!(branch.age, Some(30));
    }

    #[test]
    fn a_worker_can_request_attention_while_the_bot_is_busy() {
        let mut branch = Branch::default();
        assert_eq!(branch.pulse(Pulse::Failed), Pulse::Failed);
        branch.active = 1;
        assert_eq!(branch.pulse(Pulse::Quiet), Pulse::Working);
        assert_eq!(branch.pulse(Pulse::Waiting), Pulse::Waiting);
        branch.waiting = true;
        assert_eq!(branch.pulse(Pulse::Working), Pulse::Waiting);
    }

    #[test]
    fn a_new_conversation_cannot_interrupt_work_or_a_question() {
        assert!(!can_begin(Pulse::Working));
        assert!(!can_begin(Pulse::Waiting));
        assert!(can_begin(Pulse::Quiet));
        assert!(can_begin(Pulse::Done));
        assert!(can_begin(Pulse::Failed));
    }

    #[test]
    fn quiet_rows_draw_no_mark() {
        let theme = Theme::new(crate::theme::Appearance::Dark);
        assert!(assistant_mark(Pulse::Quiet, "quiet", &theme).is_none());
    }

    #[test]
    fn pulse_maps_to_bloub_state() {
        let mut branch = Branch::default();
        for (pulse, expected) in [(Pulse::Quiet, BloubState::Idle), (Pulse::Working, BloubState::Work),
            (Pulse::Waiting, BloubState::Listen), (Pulse::Done, BloubState::Idle), (Pulse::Failed, BloubState::Idle)] {
            assert_eq!(branch.bloub(pulse), expected);
        }
        branch.expression = Some(BloubState::Think);
        assert_eq!(branch.bloub(Pulse::Working), BloubState::Think);
        branch.expression = Some(BloubState::Speak);
        assert_eq!(branch.bloub(Pulse::Working), BloubState::Speak);
        branch.age = Some(86_400);
        assert_eq!(branch.bloub(Pulse::Quiet), BloubState::Sleep);
    }

    /// The Bots heading now shares the Project heading's height, including its top inset.
    /// Mended to the new fact: the strip that stood at the foot of the sidebar counted its own rows and the line of the rest, and this section (a title with a plus, the rows, the line of the rest) now stands
    /// above the list. What the window sets aside for it is still the sum of what is drawn in it. Mended again: where nobody has made an assistant it used to take no room in any window, and it is now the
    /// heading alone in a window of this Mac (the way to make the first), still nothing in the window of another Computer.
    #[test]
    fn the_section_is_as_tall_as_what_is_drawn_in_it_and_only_its_heading_where_there_are_no_rows() {
        assert_eq!(height(0, false), 0.0, "the window of another Computer has no section");
        assert_eq!(height(0, true), TOP + HEADING + AFTER, "where none is made the heading alone is left, with no room kept for rows");
        assert_eq!(height(1, true), TOP + HEADING + card() + CARD_GAP + AFTER);
        assert_eq!(height(MOST, true), TOP + HEADING + MOST as f32 * (card() + CARD_GAP) + AFTER);
        assert_eq!(height(MOST + 1, true), TOP + HEADING + MOST as f32 * (card() + CARD_GAP) + LINE + AFTER, "the rest are one line that opens the list");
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
    work: Option<(String, ProjectId, work::Target)>,
    home: bool,
    archived: bool,
    title: String,
    context: String,
    index: String,
}

/// Keep the same owner and revision checks as search, even if a pane is
/// reassigned while the menu is open.
pub(super) struct BarThread {
    pub key: String,
    pub pinned: bool,
    destination: Destination,
}

impl BarThread {
    pub(super) fn title(&self) -> &str { &self.destination.title }

    pub(super) fn visit(&self, ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
        ws.visit_destination(&self.destination, window, cx);
    }
}

fn recent_threads(items: &mut Vec<Item>) {
    items.retain(|item| !item.order.archived && !matches!(item.action, Action::Held(..)));
    items.sort_by_key(|item| (!item.order.pinned, item.order.age));
    let pinned = items.iter().take_while(|item| item.order.pinned).count();
    items.truncate(pinned + MOST);
}

impl Workspace {
    pub(super) fn bar_threads(&self, line: &Line, cx: &gpui_kit::App) -> Vec<BarThread> {
        let snapshot = self.assistants_seen().snapshot;
        let Some(one) = snapshot.get(&line.id).filter(|one| one.is_active()) else { return Vec::new() };
        let mut items = self.assistant_items(line, None, cx);
        for item in &mut items {
            if let Action::Pending(_, pane) = &item.action {
                if let Some(name) = self.given_name(*pane) { item.title = name.to_owned(); }
                item.order.pinned = self.tab_of_pane(*pane).is_some_and(|ix| self.tabs[ix].pinned);
            }
        }
        recent_threads(&mut items);
        items.into_iter().filter_map(|item| {
            let key = item.key.clone();
            let pinned = item.order.pinned;
            let destination = self.thread_destination(line, one, item)?;
            Some(BarThread { key, pinned, destination })
        }).collect()
    }

    fn thread_destination(&self, line: &Line, one: &crate::assistants::record::Assistant, item: Item) -> Option<Destination> {
        let (thread, pending, context) = match item.action {
            Action::Pending(project, pane) => {
                let folder = one.allowed.iter().find(|f| f.project == project)?;
                let place = if one.allowed.len() == 1 { self.folder_label(Path::new(&folder.root)) } else { folder.root.clone() };
                (None, Some((project, pane)), format!("{} · {}", line.name, place))
            }
            Action::Thread(project, key) => {
                let binding = one.bindings.iter().find(|b| b.id.as_str() == key && b.project == project)?;
                let context = format!("#{} · {} · {}", binding.generation, line.name, item.detail);
                let context = if item.order.archived { format!("{} · {context}", tr!("Archived")) } else { context };
                (Some(binding.clone()), None, context)
            }
            Action::Held(..) => return None,
        };
        Some(Destination {
            assistant: line.id.clone(), revision: one.revision, thread, pending, work: None, home: false, archived: item.order.archived,
            index: search::index(&[&line.name, &line.role, &item.title, &context]), title: item.title, context,
        })
    }

    fn assistant_destinations(&self, cx: &gpui_kit::App) -> Vec<Destination> {
        self.search_destinations(None, cx)
    }

    fn search_destinations(&self, scope: Option<&AssistantId>, cx: &gpui_kit::App) -> Vec<Destination> {
        let snapshot = self.assistants_seen().snapshot;
        let mut results = Vec::new();
        let mut folded = Vec::new();
        for line in self.assistant_lines(cx) {
            if !search::in_scope(scope, &line.id) { continue }
            let Some(one) = snapshot.get(&line.id).filter(|one| one.is_active()) else { continue };
            let mut threads = Vec::new();
            for item in self.assistant_items(&line, None, cx) {
                let Some(row) = self.thread_destination(&line, one, item) else { continue };
                if row.archived { folded.push(row); } else { threads.push(row); }
            }
            if let Some(list) = self.assistants.branches.lists.borrow().get(line.id.as_str()) {
                threads.sort_by_cached_key(|row| row.thread.as_ref().map(|binding| {
                    let pinned = binding.conversation.as_deref().is_some_and(|session| {
                        let (key, _) = self.thread_marks(&binding.who.agent, session, None);
                        self.thread_pinned(&key)
                    });
                    list.display_rank(binding.id.as_str(), pinned)
                }));
            }
            if scope.is_some() {
                results.extend(threads);
                continue;
            }
            // Home names the assistant. A search result must not capture a
            // conversation that can change before the person presses Return.
            let home = !threads.is_empty() || one.bindings.iter().any(|tie| {
                tie.part == Part::Talks && tie.is_active() && tie.conversation.is_some()
            });
            let title = if home { line.name.clone() } else { format!("{} · {}", line.name, tr!("Settings")) };
            let context = [&line.place, &line.role, &line.agent].into_iter().map(String::as_str)
                .filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
            results.push(Destination {
                assistant: line.id.clone(), revision: one.revision, thread: None, pending: None, work: None, home, archived: false,
                index: search::index(&[&title, &context]), title, context,
            });
            // Pending work stays searchable without growing the row menu.
            let slug = branch_slug(&line);
            for (key, title, project, target) in self.work_choices(&line.id) {
                let context = format!("{} · {}", line.name, crate::activity::state_word(look_of(Pulse::Waiting).state()));
                results.push(Destination {
                    assistant: line.id.clone(), revision: one.revision, thread: None, pending: None,
                    work: Some((format!("assistant-{slug}-{key}"), project, target)), home: false, archived: false,
                    index: search::index(&[&title, &context]), title, context,
                });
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
            self.notice_error(tr!("Search bots again"), cx);
            return;
        }
        if let Some((_, project, target)) = &row.work {
            return self.visit_work(&row.assistant, project, target, window, cx);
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

    pub(super) fn open_assistant_search(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.bot_search(None, at, window, cx);
    }

    fn search_for_bot(&mut self, id: &AssistantId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.bot_search(Some(id.clone()), at, window, cx);
    }

    fn bot_search(&mut self, scope: Option<AssistantId>, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = if let Some(id) = &scope {
            let people = self.assistants.store.read();
            let Some(one) = people.get(id).filter(|one| one.is_active() && self.machine.is_none()) else {
                return self.notice_error(tr!("Search bots again"), cx);
            };
            format!("{} · {}", tr!("Search"), one.name)
        } else { tr!("Search bots").to_owned() };
        let results = Rc::new(self.search_destinations(scope.as_ref(), cx));
        let (theme, this) = (self.theme, cx.entity().downgrade());
        // The field is made here, so that the window can hold it while the menu is up: a script's `type` is given to it (`Workspace::type_text`).
        let field = cx.new(|cx| Field::new(prompt, theme, 12.5, window, cx));
        let held = field.clone();
        let popup = crate::controls::build_menu(window, cx, Some(424.0), move |menu, window, cx| {
            let menu = menu.min_w(px(320.0));
            let focus = field.read(cx).focus.clone();
            search::listen(&field, results.clone(), scope.clone(), this.clone(), theme, window, cx);
            // The window gives the keyboard to the first row of a menu when it has put it up, one turn after this: the field takes it after that, so that what is typed is what is
            // searched for, and the first press of the arrow down begins at the first row.
            window.defer(cx, move |window, cx| {
                window.defer(cx, move |window, cx| {
                    focus.focus(window, cx);
                    assistant_down(1, window, cx);
                });
            });
            let (menu, count) = assistant_results(menu.item(assistant_field(&field, theme)), &results, "", &this, theme);
            if count == 0 { menu.item(assistant_status(theme, tr!("No matches"), "assistant-search-nothing")) } else { menu }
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

/// Status lines cannot take the keyboard away from a result.
fn assistant_status(theme: Theme, text: &'static str, name: &'static str) -> PopupMenuItem {
    crate::controls::menu_item(move |_, _| {
        probe::named(
            div().w_full().h(px(controls::MENU_ROW)).flex().items_center().px(px(controls::XS)).text_size(px(12.5)).text_color(theme.text_faint).child(text),
            || name.to_string(),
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
) -> (PopupMenu, usize) {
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
        let work_key = row.work.as_ref().map(|(key, ..)| key.clone());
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
            let item = if let Some(key) = &work_key { probe::named(item, || key.clone()) } else { item };
            probe::named(item, || name.clone())
        }).on_click(move |_, window, cx| {
            owner.update(cx, |this, cx| {
                this.close_tab_menu(window, cx);
                this.visit_destination(&rows[index], window, cx);
            }).ok();
        }));
    }
    (menu, count)
}
