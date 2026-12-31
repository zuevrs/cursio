use super::overview::Alerts;
use super::assistant_strip::{creation_menu, room_badge, room_count, room_unread, suggestions::{Inboxes, inbox_button}};
use super::assistant_room_host::SidebarRoom;
use crate::assistants::{id::AssistantId, lines::{Line as BotLine, Pulse}};
use super::*;
use crate::chrome_buttons::{self, Hidden, Slot};
use crate::keymap::live::tip_keys;
use crate::widgets::TipBeside as _;
use crate::design::{self, Lit, Surface, Tone};
use crate::design::Form;

const BOTS_MENU: &str = "bar-bots-menu";

/// The popup keeps its row order while the bar updates activity on each frame.
type BotActivity = HashMap<AssistantId, (Pulse, usize, usize)>;

struct BotSummary<'a> {
    current: Option<&'a SidebarRoom>,
    unread: u64,
    unseen: usize,
}

fn bot_summary(rooms: &[SidebarRoom], unseen: usize) -> BotSummary<'_> {
    BotSummary { current: rooms.iter().find(|room| room.focused.is_some()), unread: room_unread(rooms), unseen }
}

fn room_faces(faces: &[AssistantId], size: f32, theme: Theme) -> gpui_kit::Div {
    let mut stack = div().relative().flex_none().w(px(size * 1.5)).h(px(size * 1.25));
    for (n, member) in faces.iter().take(2).enumerate() {
        stack = stack.child(div().absolute().left(px(size * 0.5 * n as f32)).top(px(size * 0.25 * n as f32))
            .child(assistant_identity::still_avatar(member, size, theme)));
    }
    if faces.is_empty() { stack = stack.child(glyph(assets::CHAT, size, theme.text_dim)); }
    stack
}

fn child_thread(key: String, title: String, pinned: bool, selected: bool, unread: u64, theme: Theme) -> PopupMenuItem {
    controls::menu_item(move |_, _| {
        let icon = if pinned { assets::PINNED } else { assets::CHAT };
        let row = div().w_full().h(px(28.0)).pl(px(24.0)).shaped(Form::Card).flex().items_center().gap(px(design::XS))
            .when(selected, |row| row.bg(design::picked_tab(&theme)))
            .child(glyph(icon, controls::ICON_SMALL, theme.text_dim))
            .child(div().min_w_0().flex_1().truncate().text_size(px(12.5))
                .text_color(if selected || unread > 0 { theme.text } else { theme.text_dim }).child(title.clone()))
            .when(unread > 0, |row| row.child(room_badge(unread, theme)));
        probe::named(row, || key.clone())
    })
}

fn strip_pulse(pulses: impl IntoIterator<Item = Pulse>) -> Pulse {
    let mut result = Pulse::Quiet;
    for pulse in pulses {
        match pulse {
            Pulse::Waiting => return Pulse::Waiting,
            Pulse::Working => result = Pulse::Working,
            _ => {}
        }
    }
    result
}

fn bot_face(id: &AssistantId, pulse: Pulse, size: f32, theme: Theme) -> gpui_kit::Div {
    use assistant_identity::BloubState;
    let state = match pulse {
        Pulse::Working => BloubState::Work,
        Pulse::Waiting => BloubState::Listen,
        _ => BloubState::Idle,
    };
    assistant_identity::live_avatar(id, state, size, theme)
}

fn bot_dot(pulse: Pulse, theme: Theme) -> Option<gpui_kit::Div> {
    let ink = match pulse {
        Pulse::Waiting => theme.waiting,
        Pulse::Working => theme.working(),
        Pulse::Done => theme.done,
        Pulse::Failed => theme.failed_mark(),
        Pulse::Quiet => return None,
    };
    Some(widgets::dot(ink, 6.0))
}

fn unseen_bulb(count: usize, theme: Theme) -> gpui_kit::Div {
    div().flex_none().text_size(px(11.0)).text_color(theme.text_dim)
        .font_features(controls::card_kit::tabular()).child(format!("\u{1f4a1} {count}"))
}

#[derive(Clone, Copy)]
enum BotPick { Home, NewThread, Settings, Suggestions, Inbox }

impl Workspace {
    fn bar_bots(&self, lines: &[BotLine], width: f32, window: &mut Window, cx: &mut Context<Self>)
        -> (gpui_kit::AnyElement, f32)
    {
        let theme = self.theme;
        let rooms = self.room_summaries(cx);
        let inboxes = window.use_keyed_state("bar-bot-inboxes", cx, |_, _| Inboxes::default());
        let active = if lines.is_empty() { None } else {
            let people = self.assistants_seen().snapshot;
            Inboxes::follow(&inboxes, &people, cx);
            self.tabs.get(self.active).and_then(|tab| self.sidebar_bot_owner(tab.focused, &people, cx))
        };
        let current = lines.iter().find(|line| Some(&line.id) == active.as_ref());
        let pulse = strip_pulse(lines.iter().map(|line| line.pulse));
        let open = self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == BOTS_MENU);
        let activity = window.use_keyed_state("bar-bot-activity", cx, |_, _| BotActivity::new());
        let unseen = if open {
            activity.update(cx, |rows, cx| {
                rows.clear();
                let inboxes = inboxes.read(cx);
                rows.extend(lines.iter().map(|line| (line.id.clone(),
                    (line.pulse, self.unseen_up_next_count(&line.id), inboxes.pending(&line.id)))));
                rows.values().map(|(_, count, _)| count).sum::<usize>()
            })
        } else {
            lines.iter().map(|line| self.unseen_up_next_count(&line.id)).sum()
        };
        let BotSummary { current: focused_room, unread, unseen } = bot_summary(&rooms, unseen);
        let title = focused_room.map(|room| room.title.as_str())
            .or_else(|| current.filter(|_| width >= 980.0).map(|line| line.name.as_str())).unwrap_or(tr!("Bots"));
        let mut label = tr!("Bots").to_owned();
        if let Some(room) = focused_room { label.push_str(&format!(" · {}", room.title)); }
        if unread > 0 { label.push_str(&format!(" · {} · {unread}", tr!("Unread Room messages"))); }
        let words = width >= 620.0;
        let height = self.capsule_height();
        let capsules = self.strip_in_capsules();
        let inner = if capsules { strip_capsules::whole_chip(height) } else { height };
        let mut room = 2.0 * controls::CAPSULE_ROOM + if focused_room.is_some() { 18.0 } else { 16.0 };
        if unread > 0 { room += text_width(window, &room_count(unread), 11.0, false) + 3.0 * design::XS; }
        if words {
            room += text_width(window, title, 12.5, true).min(100.0) + design::XS;
        }
        if width >= 480.0 { room += controls::ICON_SMALL + design::XS; }
        if pulse != Pulse::Quiet { room += 6.0 + design::XS; }
        if unseen > 0 { room += text_width(window, &format!("\u{1f4a1} {unseen}"), 11.0, false) + design::XS; }
        let left = Rc::new(Cell::new(gpui_kit::px(0.0)));
        let anchor = left.clone();
        let face = match (focused_room, current) {
            (Some(room), _) => room_faces(&room.faces, 12.0, theme),
            (_, Some(line)) => bot_face(&line.id, line.pulse, 16.0, theme),
            _ => div().size(px(16.0)).flex().items_center().justify_center().child(glyph(assets::BOT, 14.0, theme.chrome_rest)),
        };
        let chip = div().id("bar-bots").relative().flex_none().flex().items_center().gap(px(design::XS))
            .h(px(inner)).w(px(room)).px(px(controls::CAPSULE_ROOM)).shaped(Form::Press)
            .role(gpui_kit::Role::Button).aria_label(SharedString::from(label.clone())).cursor_pointer()
            .when(open, |chip| chip.bg(design::picked_tab(&theme))).lit_shaped(&theme, Lit::Row)
            .child(canvas(move |bounds, _, _| anchor.set(bounds.origin.x), |_, _, _, _| {}).absolute().inset_0())
            .child(face.flex_none())
            .when(words, |chip| chip.child(div().flex_1().min_w_0().truncate().text_size(px(12.5))
                .font_weight(crate::theme::medium()).text_color(theme.text_dim).child(title.to_owned())))
            .children(bot_dot(pulse, theme))
            .when(unread > 0, |chip| chip.child(room_badge(unread, theme)))
            .when(unseen > 0, |chip| chip.child(unseen_bulb(unseen, theme)))
            .when(width >= 480.0, |chip| chip.child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, theme.text_faint)))
            .tooltip(widgets::tip_of(label, None, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if this.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == BOTS_MENU) {
                    this.close_tab_menu(window, cx);
                } else {
                    this.show_bar_bots(left.get(), activity.clone(), window, cx);
                }
            }));
        let chip = probe::named(chip, || "bar-bots".into());
        let chip = if capsules {
            strip_capsules::capsule(&theme, height, inner, self.row_edge()).flex_none().child(chip).into_any_element()
        } else { chip.into_any_element() };
        (chip, room + height - inner + design::rhythm::BETWEEN_THINGS)
    }

    /// The Room host only materializes children for disclosed Rooms. Request
    /// them for this menu snapshot without changing the saved sidebar tree.
    fn bar_rooms(&mut self, cx: &gpui_kit::App) -> Vec<SidebarRoom> {
        let rooms = self.room_summaries(cx);
        if rooms.iter().all(|room| !room.threads.is_empty()) { return rooms }
        let expanded = std::mem::replace(&mut self.assistants.branches.rooms,
            rooms.iter().map(|room| room.id.as_str().to_owned()).collect());
        let rooms = self.room_summaries(cx);
        self.assistants.branches.rooms = expanded;
        rooms
    }

    fn show_bar_bots(&mut self, left: gpui_kit::Pixels, activity: Entity<BotActivity>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.assistants_can_be_made() { return }
        let theme = self.theme;
        let owner = cx.weak_entity();
        let at = point(left, self.bar_menu_y(window));
        let bots = self.assistant_lines(cx);
        let rooms = self.bar_rooms(cx);
        let search = owner.clone();
        let menu = controls::build_menu(window, cx, None, |menu, _, cx| {
            let mut menu = menu.min_w(px(320.0)).max_w(px(320.0));
            menu = menu.item(controls::menu_item(move |_, _| {
                let look = controls::MenuLook { icon: Some(assets::SEARCH), ..Default::default() };
                probe::named(controls::menu_line(format!("{}…", tr!("Search bots")), look, true, theme), || "bar-bots-search".into())
            }).on_click(move |_, window, cx| {
                search.update(cx, |this, cx| {
                    this.close_tab_menu(window, cx);
                    this.open_assistant_search(at, window, cx);
                }).ok();
            })).separator();
            let have_bots = !bots.is_empty();
            for bot in bots {
                let threads = self.bar_threads(&bot, cx);
                let bot_key = format!("bar-bot-{}", bot.id.as_str());
                let (ws, id) = (owner.clone(), bot.id.clone());
                let action = move |pick, window: &mut Window, cx: &mut gpui_kit::App| {
                    ws.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        this.pick_bar_bot(&id, pick, window, cx);
                    }).ok();
                };
                let home = action.clone();
                let activity = activity.clone();
                menu = menu.item(controls::menu_item(move |_, cx| {
                    let (pulse, unseen, pending) = activity.read(cx).get(&bot.id).copied().unwrap_or((bot.pulse, 0, 0));
                    let key = format!("bar-bot-{}", bot.id.as_str());
                    let quick = |pick, suffix: &str, icon, tip| {
                        let name = format!("{key}-{suffix}");
                        let action = action.clone();
                        let button = controls::small_button(SharedString::from(name.clone()), icon, theme).on(Tone::Floating)
                            .tooltip(widgets::tip(tip, None, None, theme))
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                action(pick, window, cx);
                            });
                        probe::named(button, || name)
                    };
                    let title = if bot.twin {
                        format!("{} · {}", bot.name, assistants::whose_words(bot.reach, &bot.place))
                    } else { bot.name.clone() };
                    let row = div().w_full().h(px(30.0)).shaped(Form::Card).flex().items_center().gap(px(design::XS))
                        .child(bot_face(&bot.id, pulse, 20.0, theme))
                        .child(div().min_w_0().flex_1().truncate().text_size(px(12.5)).text_color(theme.text).child(title))
                        .children(bot_dot(pulse, theme))
                        .when(pending > 0, |row| {
                            let name = format!("{key}-inbox");
                            let action = action.clone();
                            let inbox = inbox_button(name.clone(), &bot.name, pending, theme)
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    action(BotPick::Inbox, window, cx);
                                });
                            row.child(probe::named(inbox, || name))
                        })
                        .when(unseen > 0, |row| {
                            let name = format!("{key}-suggestions");
                            let action = action.clone();
                            let bulb = unseen_bulb(unseen, theme).id(SharedString::from(name.clone())).cursor_pointer()
                                .tooltip(widgets::tip(tr!("Up next"), None, None, theme))
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    action(BotPick::Suggestions, window, cx);
                                });
                            row.child(probe::named(bulb, || name))
                        })
                        .child(quick(BotPick::NewThread, "new", assets::PLUS, tr!("New Thread")))
                        .child(quick(BotPick::Settings, "settings", assets::MORE, tr!("Settings")));
                    probe::named(row, || key)
                }).on_click(move |_, window, cx| home(BotPick::Home, window, cx)));
                for thread in threads {
                    let ws = owner.clone();
                    let key = format!("{bot_key}-thread-{}", thread.key);
                    let row = child_thread(key, thread.title().to_owned(), thread.pinned, false, 0, theme);
                    menu = menu.item(row.on_click(move |_, window, cx| {
                        ws.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            thread.visit(this, window, cx);
                        }).ok();
                    }));
                }
            }
            if have_bots && !rooms.is_empty() { menu = menu.separator(); }
            let has_rows = have_bots || !rooms.is_empty();
            for SidebarRoom { id, title, unread, faces, archived, focused, threads, .. } in rooms {
                let key = format!("bar-room-{}", id.as_str());
                let ws = owner.clone();
                let open = id.clone();
                let selected = focused.is_some();
                menu = menu.item(controls::menu_item(move |_, _| {
                    let row = div().w_full().h(px(30.0)).shaped(Form::Card).flex().items_center().gap(px(design::XS))
                        .when(selected, |row| row.bg(design::picked_tab(&theme)))
                        .child(room_faces(&faces, 16.0, theme))
                        .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(title.clone()))
                        .when(archived, |row| row.child(div().flex_none().text_size(px(11.0)).text_color(theme.text_dim).child(tr!("Archived"))))
                        .when(unread > 0, |row| row.child(room_badge(unread, theme)));
                    probe::named(row, || key.clone())
                }).on_click(move |_, window, cx| {
                    ws.update(cx, |this, cx| {
                        this.close_tab_menu(window, cx);
                        this.open_room(Some(open.clone()), window, cx);
                    }).ok();
                }));
                if threads.len() < 2 { continue }
                for thread in threads {
                    let key = format!("bar-room-{}-thread-{}", id.as_str(), thread.id.as_str());
                    let selected = focused.as_ref() == Some(&thread.id);
                    let title = if thread.title.is_empty() { tr!("New Thread").to_owned() } else { thread.title };
                    let row = child_thread(key, title, false, selected, thread.unread, theme);
                    let room = id.clone();
                    let ws = owner.clone();
                    menu = menu.item(row.on_click(move |_, window, cx| {
                        ws.update(cx, |this, cx| {
                            this.close_tab_menu(window, cx);
                            this.visit_room_thread(&room, Some(&thread.id), window, cx);
                        }).ok();
                    }));
                }
            }
            if has_rows { menu = menu.separator(); }
            creation_menu(menu, owner, None, theme)
        });
        self.show_tab_menu(BOTS_MENU, None, at, menu, window, cx);
    }

    fn pick_bar_bot(&mut self, id: &AssistantId, pick: BotPick, window: &mut Window, cx: &mut Context<Self>) {
        match pick {
            BotPick::Settings => self.open_assistant_sheet(Some(id.clone()), window, cx),
            BotPick::Inbox => self.open_bot_inbox(id, window, cx),
            BotPick::Suggestions => self.open_up_next(id, window, cx),
            BotPick::Home => self.rail_home(id, window.mouse_position(), window, cx),
            BotPick::NewThread => self.new_sidebar_thread(id, window.mouse_position(), window, cx),
        }
    }
}

/// A name for each tab of the strip, and what follows it when something does (the folder of the tab, or where it is).
type Names = Vec<(String, Option<String>)>;

/// The room before the mark in a tab's chip of `chip` points: the mark is `tabs::DISC`, so the chip has `(chip - DISC) / 2` above and under the mark (7 in the comfortable look, 6 in the
/// compact look, along the top and at the foot alike), and the room at its left is the same: the gap round the mark is even. The picture of a tab that is closing (`chip_leaving`) has the same room, or the chip
/// would jump when it is swapped for it.
pub(super) fn mark_room_in(chip: f32) -> f32 {
    (chip - tabs::DISC) / 2.0
}
/// How wide the chip of a tab is at least, and at most, while its name is being typed. `tabs_fill` leaves the most out of what the other tabs
/// fill, so that a name that grows never pushes the last tab out of the strip.
const RENAMING_LEAST: f32 = 200.0;
const RENAMING_MOST: f32 = 260.0;
/// The x of a tab stands right after its title, whatever the title is (`build129`, t2, b507: it was 5 points from the last letter of a long title
/// and 19 or 35 from a short one, whose chip is wider than its words): the room from the end of the title to the face of the x, and the room after
/// the face. The face is 16 points with a 12-point picture in it, and the cross is the middle half of the picture, so the cross stands 5 points inside
/// the face: with a gap of 1 it is 6 from the last letter. The face stands where a plate that lights it is concentric with the end of the chip: its middle is half the chip's height from the end (15 in the
/// comfortable look, 14 in the compact one, along the top and at the foot alike), as the middle of the mark's tile is at the other end, and the room after the face (`close_after_in`) is what that makes (his A1151b: it stood 13 from the end of a chip
/// of 34 and the lit disc of a pointed-at x was not round the chip's end). A chip with no x keeps the same room for its words.
pub(super) const CLOSE_GAP: f32 = 1.0;
pub(super) fn close_after_in(chip: f32) -> f32 {
    chip / 2.0 - controls::ICON_BUTTON_SMALL / 2.0
}

/// How far the strip's box reaches past its first and its last tab while the tabs fit (design points). The strip clips what it holds to its box, and the
/// picked tab's pill casts a shadow that falls 2 points and blurs 7 (`design::picked_look`): with the box hugging the tabs that shadow was cut off hard at
/// the first and the last chip. The room is the sum of the two and a point more, and no more than the gap beside the strip (`BETWEEN_THINGS`, 8) by much.
/// A strip that scrolls has none (`shadow_room`), and the plate's shadow is let through at the end where no tab is out of sight by the plate's own clip (`strip_moves::plate_clip`).
pub(super) const SHADOW_ROOM: f32 = 10.0;

/// How far in from the left of a chip the thin edge in the colour of its project stands: the chip is a pill (`design::capsule_corner`), and the edge, which keeps 9 points from the top
/// and from the bottom of the row, has its ends outside of the curve at the chip's left by up to 2 points (30 high; less on the lower chips).
const EDGE_IN: f32 = 2.0;

#[cfg(test)]
std::thread_local! {
    static STRIP_CHIPS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(super) fn strip_chips_built() -> usize {
    STRIP_CHIPS_BUILT.with(std::cell::Cell::get)
}

/// Whether the horizontal tab strip is built and drawn: not when the tabs are in the vertical sidebar, and not when a
/// full-screen sheet covers the bar.
pub(super) fn strip_is_drawn(vertical: bool, covered: bool) -> bool {
    !vertical && !covered
}

/// Whether the close of a tab is drawn while the pointer is not on it (`build96`, t2): on the tab in front it is, so the tab that the person is
/// on says how it is closed; on the others it comes with the pointer, as it did. The one that is the whole of its capsule (`alone`, a strip that floats with one tab in it) is not either: Rex's bar draws no
/// x at rest on its one tab, and the capsule says which is open. The strip and the list of tabs both ask.
pub(super) fn close_at_rest(front: bool, alone: bool) -> bool {
    front && !alone
}

/// Whether the pin of a pinned tab is drawn while the pointer is not on its chip (`build133`, t2): on the tab in front only. A pinned tab is the compact chip, its mark and
/// nothing else, and its pin (the way to unpin it, where the close of another tab stands) comes with the pointer, as the close of a tab that is not in front
/// does. A pin drawn all the time stood between the tabs as a bare sign (his picture 01 of 2026-11-04). The tab in front is a fill, and a fill that held the mark and a blank place
/// for a pin that was not drawn looked like a pill with half of it empty (the bar pack, his A1146): there the pin stands inside the fill as the x of a tab in front does (`close_at_rest`).
pub(super) fn pin_at_rest(front: bool) -> bool {
    front
}

/// Whether the rows of the vertical sidebar are built and drawn: only when the sidebar is on screen and no full-screen
/// overview or sheet covers the area under the bar.
pub(super) fn sidebar_rows_drawn(vertical: bool, overview_open: bool, covered: bool) -> bool {
    vertical && !overview_open && !covered
}

/// What the bar's right side keeps when the room for it runs out, with nothing hidden: the rule as it was before a person could hide a
/// button, which `bar_draws` has to give again for every room (`bar_draws_with_nothing_hidden_is_the_old_rule` says so).
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Keeps {
    /// The project's chip: the panes' own heads and the Sessions panel say where a tab is, and the palette goes to another project.
    pub(super) project: bool,
    /// The door to the agents' overview: the palette, its key and `Show the Board` reach it.
    pub(super) board: bool,
    /// The button of the panel of files and changes: its key (⌘B) and the palette open it.
    pub(super) files: bool,
}

/// What the bar's right side needs, a part at a time, in points: the search, the gap between the two groups, the one menu and the bar's
/// right margin always; then the files' button and its gap; then the door (a button and a gap, with the room of
/// the number the door says); then the project's chip, with its gap: 94 and 8 for `alpha main`, and 2 over (the real least window, 560 points with the
/// tabs in the column, has the bar 296 points of room, which is what the buttons at 28 points and this chip need, and keeps the project in it: the 6
/// points that the taller buttons took came out of the 8 that were over, `build133` t3).
const KEEPS_TAIL: f32 = design::rhythm::CONTROL + design::rhythm::BETWEEN_GROUPS + design::rhythm::CONTROL + INSET;
/// What the right side keeps always when the list's column holds the search and the one menu (`chrome_buttons::plan`, his A858): the gap between the groups and the margin, with
/// no button of the two in it (`KEEPS_TAIL` less 56).
const KEEPS_RIM: f32 = design::rhythm::BETWEEN_GROUPS + INSET;
const KEEPS_FILES: f32 = design::rhythm::CONTROL + design::rhythm::BETWEEN_BUTTONS;
/// The eye of the tabs along the top (b3344): a button and its gap.
const KEEPS_ACTIVITY: f32 = design::rhythm::CONTROL + design::rhythm::BETWEEN_BUTTONS;
const KEEPS_BOARD: f32 = design::rhythm::CONTROL + design::rhythm::BETWEEN_BUTTONS + 16.0;
const KEEPS_PROJECT: f32 = 104.0;
/// What the capsules of a strip that floats take of the row besides what they hold (`strip_capsules.rs`): the rim of the project's capsule and of the tabs' on each side, and the gap between the two.
/// Their chips fill them to the rim, so the ends have no room of their own.
const CAPSULES_ROOM: f32 = 4.0 * design::rhythm::RIM + design::rhythm::BETWEEN_THINGS;

/// What the right side keeps in the bar's row for what it draws, in points: the search, the gap between the groups, the one menu and the margin always (the gap and the margin
/// only, where the column of the list `carried` the search and the menu), and the slot of each of the rest that is drawn. The heads that stand in the row (`head_row.rs`) are
/// laid to this until the frame that draws the buttons has measured where they begin.
pub(super) fn keeps_room(carried: bool, files: bool, board: bool, project: bool) -> f32 {
    (if carried { KEEPS_RIM } else { KEEPS_TAIL })
        + if files { KEEPS_FILES } else { 0.0 }
        + if board { KEEPS_BOARD } else { 0.0 }
        + if project { KEEPS_PROJECT } else { 0.0 }
}

/// The old closed rule, as one call: the project goes first, then the door, then the files; the search and the one menu
/// are never taken away. A button that did not fit was cut off at the window's edge, under the pointer's reach, and was said by nothing.
#[cfg(test)]
pub(super) fn bar_keeps(room: f32) -> Keeps {
    Keeps {
        files: room >= KEEPS_TAIL + KEEPS_FILES,
        board: room >= KEEPS_TAIL + KEEPS_FILES + KEEPS_BOARD,
        project: room >= KEEPS_TAIL + KEEPS_FILES + KEEPS_BOARD + KEEPS_PROJECT,
    }
}

/// What the right side of the bar draws, and what it leaves to the one menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BarDraws {
    pub(super) palette: bool,
    pub(super) board: bool,
    pub(super) files: bool,
    pub(super) project: bool,
    /// The eye of the tabs along the top (b3344), first of the buttons: where it was asked for (`bar_draws_for`) and there was room for it.
    pub(super) activity: bool,
    /// The column of the list holds the search and the one menu (`chrome_buttons::plan`, his A858): the bar draws neither, keeps no room for them, and a search that the person
    /// hid is still a line of the menu.
    pub(super) carried: bool,
    /// The buttons of this side that are not drawn, whether a person hid them or the room took them: the one menu has a line for each.
    pub(super) away: Vec<&'static str>,
    /// Of those, the ones that the room took and not the person's hiding: the badge on the menu's button counts them, so that a person who never hid anything sees there is more behind it.
    pub(super) took: Vec<&'static str>,
}

/// `bar_draws_with` for a bar that holds the search and the one menu itself: the old rule, which `bar_keeps` says for every room with nothing hidden.
#[cfg(test)]
pub(super) fn bar_draws(room: f32, hidden: &Hidden, waits: bool, project_asked: bool) -> BarDraws {
    bar_draws_with(false, room, hidden, waits, project_asked)
}

/// What the right side of the bar draws when `room` points are left for it (the bar's width less the traffic lights' room, the button that brings
/// the list back, the strip's chip, and the tabs' least: the list of them and the plus), the buttons that `hidden` has taken away, and the board back while
/// something `waits` for the person. Under the room each goes in the order of `chrome_buttons::BAR_ORDER`, which is the old rule's:
/// the project first, then the door, then the files. The search and the one menu are never taken away, and with
/// nothing hidden every room gives what `bar_keeps` gave. `project_asked` is false where the sessions' panel tells the project already.
/// `carried` is true while the column of the list holds the search and the one menu (`chrome_buttons::plan`): the bar draws neither and does not count their room, and the rest
/// is judged in the room that this leaves (a search that was hidden is still said as a line of the menu). The bar itself asks `bar_draws_at`, which says where the files' button stands; this
/// is the same with that button at the right, as the tests that were written before the panel could be at the left ask it.
#[cfg(test)]
pub(super) fn bar_draws_with(carried: bool, room: f32, hidden: &Hidden, waits: bool, project_asked: bool) -> BarDraws {
    bar_draws_at(false, carried, room, hidden, waits, project_asked)
}

/// The sign of the button of the files and changes (and of its line in the one menu): the panel at the edge of the window the panel stands at, as `panel_sign` is the list's own for the
/// edge the list stands at. A panel at the left of the panes (the list is at the right, `tabs_side::FilesAt`) is the left panel's sign.
pub(super) fn files_sign(at_left: bool) -> &'static str {
    if at_left { assets::PANEL_LEFT } else { assets::PANEL_RIGHT }
}

/// What the tip of the Files and Changes button says, wherever it is drawn (`files_button`, and the door to it in the first head of a window in one row, `one_row::files_door`): the panel's name
/// where it stands at the right of the panes, and what a press does where it stands at the left, as the list's buttons say it.
pub(super) fn files_tip(at_left: bool, open: bool) -> &'static str {
    if !at_left {
        tr!("Files and changes")
    } else if open {
        tr!("Hide Files and Changes")
    } else {
        tr!("Show Files and Changes")
    }
}

/// `bar_draws_with` for a bar whose button of the files and changes stands at the LEFT end, after the traffic lights (`files_left`: the panel is at the left of the panes while the list is at the
/// right, `tabs_side::FilesAt`, build314): that button is no part of the right side. It takes none of its room, never gives way there (the left side counts what it takes before the right side
/// is judged, `render_bar`), and a person who hid it is not told here: its line of the menu is asked for where the button would stand, as the plus's is.
#[cfg(test)]
pub(super) fn bar_draws_at(files_left: bool, carried: bool, room: f32, hidden: &Hidden, waits: bool, project_asked: bool) -> BarDraws {
    bar_draws_for(false, files_left, carried, room, hidden, waits, project_asked)
}

/// `bar_draws_at` for a bar that may have the eye of the tabs along the top (`activity`, b3344: the strip is the layout and there is a tab for the card to speak of): the eye takes a button's
/// room and its gap, gives way after the project's chip and before the Board and the files (`chrome_buttons::BAR_ORDER`, so the room those need is what it was), and is a line of the one
/// menu where the person hid it or the room took it. `bar_draws_at` is the same with no eye, which every window with its tabs in the list has.
pub(super) fn bar_draws_for(activity: bool, files_left: bool, carried: bool, room: f32, hidden: &Hidden, waits: bool, project_asked: bool) -> BarDraws {
    let hidden = hidden.board_back_when(waits);
    // The search keeps its slot so that a hidden one is told apart (`Split::hidden`), at no width where the column draws it.
    let slots = [
        Slot { id: "palette", width: if carried { 0.0 } else { design::rhythm::CONTROL } },
        Slot { id: "files", width: KEEPS_FILES },
        Slot { id: "bar-board", width: KEEPS_BOARD },
        Slot { id: "projects-chip", width: KEEPS_PROJECT },
    ];
    let slots = &slots[..if project_asked { slots.len() } else { slots.len() - 1 }];
    let mut slots: Vec<Slot> = slots.iter().copied().filter(|slot| !(files_left && slot.id == "files")).collect();
    // The eye stands first of the buttons after the search: the slot after the search's.
    if activity {
        slots.insert(1, Slot { id: "bar-activity", width: KEEPS_ACTIVITY });
    }
    let slots = slots.as_slice();
    // What the one menu, the gap between the groups and the right margin take is counted before the buttons are judged.
    let tail = if carried { KEEPS_RIM } else { KEEPS_TAIL - design::rhythm::CONTROL };
    let split = chrome_buttons::visible(room - tail, slots, &hidden, chrome_buttons::BAR_ORDER);
    let away = chrome_buttons::buttons(chrome_buttons::Place::Bar).map(|button| button.id).filter(|id| split.undrawn(id)).collect();
    let took = chrome_buttons::buttons(chrome_buttons::Place::Bar).map(|button| button.id).filter(|id| split.overflow.iter().any(|gone| gone == id)).collect();
    BarDraws {
        palette: split.draws("palette") && !carried,
        board: split.draws("bar-board"),
        files: split.draws("files"),
        project: split.draws("projects-chip"),
        activity: split.draws("bar-activity"),
        carried,
        away,
        took,
    }
}

/// What a chip of a computer in the bar is made of (`machines::chips_in`): the size of the words of its name and the most of room they take, the dot that tells how the computer stands, the
/// words that a computer which is not well says and the size of the button that offers another try (its room at each side, and the size of its word), and the gap between one chip and the next.
const COMPUTER_NAME_SIZE: f32 = 12.5;
const COMPUTER_NAME_MOST: f32 = 180.0;
const COMPUTER_DOT: f32 = 7.0;
const COMPUTER_SAID_SIZE: f32 = 11.5;
const COMPUTER_AGAIN_SIZE: f32 = 11.0;
const COMPUTER_AGAIN_SIDE: f32 = 9.0;
const COMPUTER_GAP: f32 = 2.0;

/// How wide the box of `text` on one line at `size` points in the window's own text is (`medium` for the weight of a loud word), in design points: GPUI lays a text out as wide as its line, up
/// to the next whole point of the window, and a chip that holds it is as wide as that.
pub(super) fn text_width(window: &Window, text: &str, size: f32, medium: bool) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let mut run = window.text_style().to_run(text.len());
    if medium {
        run.font.weight = crate::theme::medium();
    }
    let line = window.text_system().shape_line(SharedString::from(text.to_string()), crate::scale::px(size), &[run], None);
    crate::scale::design(f32::from(line.width).ceil())
}

impl Workspace {
    /// What the chips of the computers take of the bar's row where there are several (`machines::chips_in`, which stand before the strip of tabs, with no gap of their own to it): each
    /// is a picture, its name (as wide as the words are, up to a most), a dot where there is something to tell of how the computer stands, and the way out of one that is over ssh,
    /// `XS` apart inside the chip's padding. Where `words` is on (a window as wide as `machines::WORDS_FROM`) a computer that is not well says so in words and offers another try in a
    /// button, and the dot of one that does not answer is not there; between the chips is a gap, and after them the button that adds one where there is another to add. The chips do not
    /// give way, so the right side keeps what is left after them. The words are the ones that `chips_in` says, and the test of this room says so when they are not.
    pub(super) fn computers_room(&self, window: &Window, cx: &gpui_kit::App, words: bool) -> f32 {
        let model = self.machines.read(cx);
        if model.chips.len() < 2 {
            return 0.0;
        }
        let this_mac = self.this_mac_label();
        let chips: f32 = model
            .chips
            .iter()
            .enumerate()
            .map(|(ix, chip)| {
                let remote = chip.is_remote();
                let quiet = model.is_quiet(chip.name.as_ref());
                let name = text_width(window, &chip.shown(&this_mac), COMPUTER_NAME_SIZE, false).min(COMPUTER_NAME_MOST);
                let dot = match chip.status {
                    machines::Status::Ready => (chip.attention > 0 && ix != model.active) || (!words && quiet),
                    _ => true,
                };
                let (said, again) = match chip.status {
                    machines::Status::Reconnecting(tries) => (Some(tr_f!("Reconnecting (try {tries})", tries = tries)), Some(super::computer_menu::ComputerRow::Again.words(chip.status))),
                    machines::Status::Stuck(short) => (Some(short.to_string()), Some(super::computer_menu::ComputerRow::Again.words(chip.status))),
                    machines::Status::Ready if quiet => (Some(tr!(machines::NO_ANSWER_CHIP).to_string()), Some(tr!(machines::RETRY_NOW))),
                    _ => (None, None),
                };
                let said = said.filter(|_| words).map(|said| text_width(window, &said, COMPUTER_SAID_SIZE, false));
                let again = again.filter(|_| words && remote).map(|word| 2.0 * COMPUTER_AGAIN_SIDE + text_width(window, word, COMPUTER_AGAIN_SIZE, true));
                let parts = [Some(controls::ICON), Some(name), dot.then_some(COMPUTER_DOT), said, again, remote.then_some(controls::ICON_BUTTON_SMALL)];
                let (count, width) = parts.iter().flatten().fold((0usize, 0.0_f32), |(count, width), part| (count + 1, width + part));
                2.0 * controls::SM + width + count.saturating_sub(1) as f32 * controls::XS
            })
            .sum();
        let between = (model.chips.len() - 1) as f32 * COMPUTER_GAP;
        let add = if model.unopened().next().is_some() { COMPUTER_GAP + controls::ICON_BUTTON } else { 0.0 };
        chips + between + add
    }

    /// The list as the chrome's doors see it in a window this wide (`chrome_buttons::plan`): the column that draws its head and foot asks it, and the bar asks the same of its own
    /// frame (`render_bar`), so a door is never drawn twice or in neither.
    pub(super) fn door_column(&self, window_width: f32) -> chrome_buttons::Column {
        let listed = self.list_edges(window_width).list() > 0.0;
        chrome_buttons::Column::of(self.vertical(), listed, self.list_put_away(window_width) || self.list_hides(window_width))
    }

    /// The column as this frame DRAWS its doors, given what the layout says of it (`layout`: `door_column`, or what `render_bar` has of its own edges). While the drawer of the list is
    /// drawn, up or on its way in or out, it is the list's own column laid over the panes (`side_column`) and holds the doors that the column holds, so the bar reads the column as shown
    /// and draws none of them (a door is never drawn twice), and has them again in the frame after the drawer is gone. Only the doors read this: where the layout puts the Sessions
    /// (`sessions_door`) is the layout's reading, which the drawer does not change (the drawer is the list's column, so it holds the group `Earlier` too).
    pub(super) fn drawn_column(&self, layout: chrome_buttons::Column) -> chrome_buttons::Column {
        if self.drawer_is_drawn() { chrome_buttons::Column::Shown } else { layout }
    }

    /// What the clock of the Sessions takes at the left of the strip's bar in a window this wide: the button and the gap after it where the plan gives it to the bar (the tabs are along
    /// the top and the person did not hide it), nothing elsewhere. The chip of the scope stands that far from the lights, and the menu that hangs from it begins there.
    pub(super) fn sessions_clock_room(&self, window_width: f32) -> f32 {
        let hidden = self.config.bar_buttons();
        let doors = chrome_buttons::plan(chrome_buttons::Facts { column: self.door_column(window_width), hidden: &hidden, update: false, waits: false });
        if doors.sessions == chrome_buttons::Home::Bar { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { 0.0 }
    }

    /// What the one control of the tabs takes at the left of the strip's bar (`tabs_control`): the button and the gap after it where the tabs stand along the top or the foot, nothing where they are in a
    /// list (the window's strip for want of room has no control: there is no list to put away). The chip of the scope stands that far from the lights, and the menu that hangs from it begins there.
    pub(super) fn strip_control_room(&self) -> f32 {
        if self.vertical() { 0.0 } else { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS }
    }

    /// The picture of a tab that was closed a moment ago, narrowing to nothing where its chip was; the tabs after it come to
    /// the gap as it goes. It is a picture and nothing else: it takes no click.
    pub(super) fn chip_leaving(&self, ghost: &tab_ops::Leaving) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (width, serial, row) = (ghost.width, ghost.serial, &ghost.row);
        let chip = self.chip_height();
        let own_pill = row.front && !ghost.plated;
        // The chip is its full size inside a box that narrows: a padding would keep the box from reaching nothing.
        let inside = div()
            .w(px(width))
            .h(px(chip))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .pl(px(mark_room_in(chip)))
            .shaped(Form::Press)
            .when(own_pill, |this| if self.strip_in_capsules() { this.picked_pill_in_plate(&theme) } else { this.picked_pill_at(&theme, self.row_edge()) })
            .when(own_pill, |this| this.child(probe::named(div().absolute().size(px(0.0)), move || format!("tab-leaves-pill-{serial}"))))
            .child(self.side_face_small(row))
            .when(!row.pinned, |this| {
                this.child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(px(13.0))
                        .font_weight(crate::theme::medium())
                        .text_color(if row.front { theme.text } else { theme.text_dim })
                        .child(SharedString::from(row.title.clone())),
                )
            });
        let inside = probe::named(inside, move || format!("tab-leaves-{serial}"));
        let outside = div().h(px(chip)).w(px(width)).flex_none().overflow_hidden().child(inside);
        widgets::eased(true, outside, ("tab-leaves", serial), tabs::CLOSING, move |outside: gpui_kit::Div, done| {
            let (left, _) = tabs::closing_look(done);
            // The gap before the next chip goes with it, so that nothing jumps when the picture is taken away. It is taken back from the box's own left edge and not from its right margin: the strip's
            // scroll is measured from where its children's boxes end, margins left out, and a box that ends one gap past the last chip (a margin on its right) made a row that fits scroll by that gap.
            outside.w(px(width * left)).ml(px(-tabs::GAP * (1.0 - left)))
        })
    }

    /// One chip for the tabs of a project that is folded: its name, how many tabs it stands for, and the one mark of how they
    /// stand (what asks of the user, what failed, what is at work). A click puts the tabs back.
    fn folded_chip(&self, root: &Path, members: &[usize], cell: Option<f32>, divider: Option<gpui_kit::Div>, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let named = self.config.project_label(root);
        let (label, _) = tabs::label_of(&named);
        let first = members.first().copied().unwrap_or(0);
        let id = self.tabs.get(first).map_or(0, |tab| tab.id);
        let wants = |pane: &PaneId| {
            self.panes.get(pane).is_some_and(|pane| pane.attention || pane.seen == Some(Seen::Asking))
        };
        let asking: usize = members
            .iter()
            .filter_map(|ix| self.tabs.get(*ix))
            .map(|tab| self.float.panes(tab).iter().filter(|pane| wants(pane)).count())
            .sum();
        // What the agents in the tabs do, that the chip would otherwise hide: one at work, one that stopped with an error.
        let (mut working, mut failed) = (0, 0);
        for pane in members.iter().filter_map(|ix| self.tabs.get(*ix)).flat_map(|tab| self.float.panes(tab)) {
            let state = self.panes.get(&pane).and_then(|pane| pane.terminal.read(cx).status.as_ref().map(|status| status.state));
            match state {
                Some(AgentState::Working) => working += 1,
                Some(AgentState::Error) => failed += 1,
                _ => {}
            }
        }
        let names: Vec<String> = members.iter().map(|ix| self.tab_label(*ix, cx).0).collect();
        let tip = tabs::fold_tip(&names, asking, working, failed);
        let status = mark::Status::most_pressing([
            (asking > 0).then_some(mark::Status::Needs),
            (failed > 0).then_some(mark::Status::Failed),
            (working > 0).then_some(mark::Status::Working),
        ].map(crate::notify::marks::keep_on_tab));
        let root = root.to_path_buf();
        let join = root.clone();
        let height = self.chip_height();
        let chip = div()
            .id(("tab-folded", id))
            .h(px(height))
            .pl(px(controls::MD))
            .pr(px(controls::MD))
            .max_w(px(220.0))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .cursor_pointer()
            .lit(&theme, Lit::Tab)
            .when_some(cell, |this, cell| this.w(px(cell)).min_w(px(cell)).max_w(px(cell)))
            .flex_none()
            .tooltip(widgets::tip_with(tr_f!("Unfold {named}", named = named), tip, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.unfold_project(&root, cx);
            }))
            // A tab carried here joins the project, pinned to it.
            .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(design::selected(&theme, Tone::Ground)))
            .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                cx.stop_propagation();
                this.drop_tab_on_project(carried.id, &join, cx);
            }))
            .child(glyph(assets::FOLDER, controls::ICON, theme.text_dim))
            .child(
                div()
                    .min_w_0()
                    .flex_shrink(1.0)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.0))
                    .font_weight(crate::theme::medium())
                    .text_color(theme.text_dim)
                    .child(SharedString::from(label)),
            )
            .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(members.len().to_string())))
            .children(status.map(|status| mark::alone(status, theme, ("tab-folded-busy", id))))
            // A conversation that stands still in a Thread of one of the tabs, which the chip would hide: a press goes back to it (`tab_call.rs`).
            .children(self.folded_call(members, ("tab-folded-call", id), format!("tab-folded-call-{first}"), cx))
            .children(divider);
        probe::named(chip, move || format!("tab-folded-{first}")).into_any_element()
    }

    /// The clock that opens the sessions: the first button of the strip's bar after the traffic lights, before the chip of the scope (`build_horizontal_sessions_door`, his A983b and
    /// A983c: with the tabs along the top this is the door to the older sessions; `build311_horizontal_project_chip` had taken it out and left a line of a menu only). The sessions are a card
    /// that hangs from it (`sessions_door.rs`, his A1089a: they had a panel at the left of the panes until then). It is lit while the card is up, a press opens the card and a second press
    /// puts it away (`toggle_sessions`), and a right press offers to hide it. The tip says what a press does now, with the keys (the key opens the card and gives it the keyboard; the second
    /// press is the button's). ⇧⌘S, the palette and a line of the `...` menu are the other ways to the sessions.
    pub(super) fn sessions_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let open = self.sessions_card_open();
        probe::named(
            controls::bar_button("sessions", assets::HISTORY, self.theme)
                .disc(design::rhythm::CONTROL)
                .selected(open)
                // Its card opens under it, so its tip keeps out of the card's way (`IconButton::opens_list`).
                .opens_list(open)
                .tooltip(widgets::tip(
                    if open { tr!("Hide Sessions") } else { tr!("Show Sessions") },
                    None,
                    tip_keys("focus-sessions", "\u{2325}\u{2318}S"),
                    self.theme,
                ))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_sessions(window, cx)))
                .on_mouse_down(MouseButton::Right, self.hide_on_right_press("sessions", cx))
                .child(self.clock_marker()),
            || "sessions".to_string(),
        )
    }

    /// The new tab's plus in the capsule beside the traffic lights, where the Sessions button stood (`build311_horizontal_project_chip`, his A914c): the strip's plus without the drag
    /// and drop of the strip, with the same name for a script, the same words and the same way back (a right press lists the tabs that were closed). A new tab opens a Thread or
    /// a Terminal as `⌘T` says (`open_new_tab`); there is only ever one plus on the screen (`capsule_plus`). It is a disc where it stands in the plate of the pill
    /// (`in_plate`, `one_row.rs`) and the bar's own button where it does not.
    pub(super) fn capsule_new_tab(&self, in_plate: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            controls::bar_button("new-tab", assets::PLUS, theme)
                .disc(design::rhythm::CONTROL)
                .in_plate(in_plate)
                .when(self.sidebar.menu.is_none() && self.mark_menu.is_none(), |button| {
                    button.tooltip(widgets::tip(tr!("New tab"), Some(tr!("Right click: closed tabs")), tip_keys("new-tab", "\u{2318}T"), theme))
                })
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_new_tab(window, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_closed_menu(event.position, window, cx);
                    }),
                ),
            || "new-tab".to_string(),
        )
        .into_any_element()
    }

    /// The new tab's plus of the strip. Along the top it is the last button of the bar's right group (`bar-capsule-actions`: the eye, the search, the plus) and stays where it is whatever the
    /// tabs do, as Rex Beta's plus does (b3931), at the foot as along the top. `fade` is how far the strip has come while it hides (`strip_hide.rs`): the plus comes and goes
    /// with it, as the tabs do. A tab, a pane or folders carried onto it go to the end of the strip, as they do on the free space after the tabs.
    pub(super) fn strip_plus(&self, in_plate: bool, fade: Option<f32>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let count = self.tabs.len();
        let stood = self.strip_hold.plus.clone();
        probe::named(
            controls::bar_button("new-tab", assets::PLUS, theme)
                .disc(design::rhythm::CONTROL)
                .in_plate(in_plate)
                .when_some(fade, |button, out| button.relative().top(px(-design::STRIP_SLIDE * (1.0 - out))).opacity(out))
                .when(self.sidebar.menu.is_none() && self.mark_menu.is_none(), |btn| {
                    btn.tooltip(widgets::tip(tr!("New tab"), Some(tr!("Right click: closed tabs")), tip_keys("new-tab", "\u{2318}T"), theme))
                })
                // A Thread, or a plain shell where `new_tab` says so (`agent_switch.rs`): what the key of New Tab does.
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_new_tab(window, cx)))
                // The way back for a tab that was closed, with the mouse: the list of them, to pick one from.
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_closed_menu(event.position, window, cx);
                    }),
                )
                // Dropped past the last tab, a tab goes to the end, and the gap of the row is there while it is over the plus. The plus
                // is lit only for a tab that is not the last already.
                .drag_over::<DraggedTab>(move |style, carried, _, _| {
                    if carried.from + 1 < count { tab_drop::lit_for_carried(style, &theme) } else { style }
                })
                .on_drag_move::<DraggedTab>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<DraggedTab>, window, cx| {
                    this.strip_over_end(event, window, cx);
                }))
                .on_drop(cx.listener(|this, carried: &DraggedTab, _, cx| {
                    let last = this.tabs.len().saturating_sub(1);
                    this.move_tab(carried.id, last, cx);
                }))
                // A pane carried here has a tab of its own, unless it is alone in its own: then nothing would happen and nothing lights. The tab stands after the last (`pane_place.rs`).
                .drag_over::<DraggedPane>({
                    let lights = self.pane_would_break_out();
                    move |style, _, _, _| if lights { tab_drop::lit_for_carried(style, &theme) } else { style }
                })
                .on_drop(cx.listener(|this, carried: &DraggedPane, window, cx| {
                    this.drop_pane_on_plus(carried.id, window, cx);
                }))
                // Folders carried from Finder open a tab for each.
                .drag_over::<ExternalPaths>(move |style, dropped, _, _| tab_drop::style_strip_drop(style, dropped, &theme))
                .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                    cx.stop_propagation();
                    this.drop_paths_on_strip(dropped.paths(), window, cx);
                }))
                // Takes no room: the plus is in the row of the strip, as the free space after the tabs is, so a pointer that goes from the tabs onto it does not let the tabs settle (`in_strip_row`).
                .child(
                    canvas(move |bounds, _, _| stood.set(Some((f32::from(bounds.origin.x), f32::from(bounds.origin.x + bounds.size.width)))), |_, _, _, _| {})
                        .absolute()
                        .size_full(),
                ),
            || "new-tab".to_string(),
        )
        .into_any_element()
    }

    /// The bar over the panes, from `edges.left` (where a sidebar at the left ends: nothing without one) to `edges.right` short of the right edge of the
    /// window (where a sidebar at the right begins: `tabs_side`). The traffic lights are at its left end whenever no list stands there.
    pub(super) fn render_bar(&self, edges: crate::sidebar::Edges, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        #[cfg(test)]
        STRIP_CHIPS_BUILT.with(|count| count.set(0));
        let theme = self.theme;
        let left = edges.left;
        // Whether a list is on the screen beside the bar, at either edge.
        let listed = edges.list() > 0.0;
        // What the person hid of the bar's buttons (`chrome_buttons`): the bar asks it for each button and decides nothing of its own.
        let bar_hidden = self.config.bar_buttons();
        // With the tabs in the sidebar the strip is not drawn. A sidebar that is on screen has the button of the sessions in
        // its first row, and the bar names the tab in front only when its list does not (the eye lists what is going on,
        // and a shell is not that): what the bar keeps is the project, the files, the search and the settings.
        // A window too narrow for the column has none (`sidebar::WINDOW_LEAST`): the tabs are along the top then, as when the setting says so.
        let window_width = f32::from(crate::scale::viewport(window).width);
        // A list that hides itself (`tabs_hide`) is not at the left, but the tabs are not in the strip either: the bar names the tab in front
        // where the list was, and has the button that brings the drawer (`list_toggle`) where the strip has the layout button. A Mac's window with the list at the LEFT draws no bar for it
        // (one row, `list_put_away`): this is the bar of a window of Windows.
        let hides = self.list_hides(window_width);
        // A list that was put away (its button, the palette's command or a swipe: `SidebarState::away`) is, as far as the bar goes, a list that is not at
        // the left: the tabs are not in the strip, the bar names the tab in front, and its first button brings the list back (`show_toggle`, where the
        // head's hide button was). A window under 480 points has the strip, put away or not. A list that hides is not in this: `list_put_away` says so of it too (the window's top is one row
        // on a Mac then), and the bar that is drawn for it here (a window of Windows) has the list button of its own and the tab in front named, as it always had.
        let put_away = self.list_put_away(window_width) && !hides;
        let vertical = self.vertical() && (listed || hides || put_away);
        let draw_strip = strip_is_drawn(vertical, self.gallery);
        // The whole bar stands at the window's foot where `strip_at = "bottom"` says so (`strip_bottom.rs`: the same row, the same pieces in the same order, put on the last edge), and a strip that hides
        // (`tabs_hide = "auto"`, `strip_hide.rs`) is not made while it is down: its pieces are built here, once, only while the strip is drawn at all. A window under 480 points that was asked for the list has its strip
        // in the bar along the top as ever: `bar_at_foot` asks the setting of the tabs and not what is drawn, so it is false for it.
        let at_foot = self.bar_at_foot();
        let build_strip = draw_strip && self.strip_shown();
        // Whether the bar names the tab in front, because the list does not (it is away, or its list leaves that tab out).
        // A strip that hides is not in the bar while it is down: the bar names the tab in front where it stood, as it does where the list is away.
        let front_in_bar = crate::sidebar::front_in_bar(vertical, listed, self.front_is_listed(cx)) || (draw_strip && !build_strip);
        // With the list at the left the heads of the panes at the top stand in this row (`head_row.rs`): the bar draws its buttons at the right end of it, and the tab in front is
        // named by the head of its pane. A list at the right is not that (`heads_in_the_bar`): its heads stay in their cards and the bar names the tab as it always did.
        let merged = self.heads_are_in_the_bar();
        let front = (front_in_bar && !merged).then(|| self.render_front_tab(!listed, cx));

        let new_tab_drawn = draw_strip && !bar_hidden.has("new-tab");
        // The plus of the capsule at the left, in the place of the Sessions button (his A914c): the bar whose list is put away has the button that brings the list back and then the
        // new tab's plus. There is ONE plus on the screen at any time: the strip has its own, the list's foot has one, and the drawer of a list that hides itself has it in the drawer.
        let capsule_plus = put_away && !draw_strip && !bar_hidden.has("new-tab");
        let list_toggle = hides.then(|| self.list_toggle(cx));
        let show_toggle = put_away.then(|| self.show_toggle(false, cx));
        let capsule_plus_button = capsule_plus.then(|| self.capsule_new_tab(false, cx));
        // The button of the files and changes follows its panel (build314, his A914e): where the panel stands at the left of the panes, because the list is at the right, the button stands at
        // the left end of the bar, after the lights and the capsule, and wears the sign of a panel at the left. A person who hid it has its line in the one menu (`away` below).
        let files_left = self.files.at.get().left();
        let files_at_left = (files_left && !bar_hidden.has("files")).then(|| self.files_button(true, cx));
        let agents = self.agents(cx);
        // The chip at the left of the strip: the project whose tabs the strip shows, or `All projects` (`strip_scope.rs`). A bar with no strip has none, and keeps the project's chip at the right.
        let scope_chip = draw_strip.then(|| self.scope_chip(window_width, &agents, cx));
        let bots = (draw_strip && self.assistants_can_be_made()).then(|| self.assistant_lines(cx));
        let people = bots.as_ref().filter(|lines| !lines.is_empty()).map(|_| self.assistants_seen().snapshot);
        let (bots_chip, bots_room) = match bots.as_deref().filter(|_| window_width >= 360.0) {
            Some(lines) => {
                let (chip, room) = self.bar_bots(lines, window_width, window, cx);
                (Some(chip), room)
            }
            None => (None, 0.0),
        };
        // A strip that floats (`tabs_hide`) lays the row of the tabs, the chip of the project and the buttons each in a capsule: the project's and the buttons' as thick as the row's capsules, the tabs' as
        // thick as its chips (`strip_capsules.rs`, b3314).
        let capsules = draw_strip && self.strip_in_capsules();
        let capsule_h = self.capsule_height();
        let scope_chip = scope_chip.map(|chip| {
            if !capsules {
                return chip;
            }
            probe::named(strip_capsules::capsule(&theme, capsule_h, strip_capsules::whole_chip(capsule_h), self.row_edge()).flex_none().child(chip), || "strip-capsule-picker".to_string()).into_any_element()
        });
        let (host, pinned_row, strip_row, has_pins, no_room, hidden, more_before, more_after, lone_tab, beyond) = if build_strip {
            // No chip wears the plate of the picked tab until one says so as it is made (`strip_moves.rs`).
            self.strip_moves.begin();
            // The machines are told apart only when there is more than one: with this Mac alone a chip would say its name to nobody.
            let host = (self.machines.read(cx).chips.len() > 1)
                .then(|| machines::chips_in(&self.machines, theme, window_width >= machines::WORDS_FROM, &self.this_mac_label(), cx));
            // When there are more tabs than the strip shows, they are of one width, so that it shows whole tabs, and not a piece of
            // one at its edge.
            let room = self.strip_room();
            // What the strip has: the tabs, a chip for each project whose tabs are folded, and a chip after the tab of each Manager whose helpers have tabs.
            let items = self.strip_items();
            // A Manager, the helpers that stand with it and the chip of the ones that are folded are ONE run of chips (`tabs::family_runs`): a quiet plate is laid under it (`strip_moves.rs`), and no
            // line stands inside it or between it and the chips beside it.
            let runs = tabs::family_runs(&items);
            let run_of = |at: usize| runs.iter().position(|(first, last)| (*first..=*last).contains(&at));
            // The end of a group takes room of its own and no cell of a tab: the tabs share what is left.
            let helper_chips = items.iter().filter(|item| matches!(item, tabs::Item::Helpers { .. })).count();
            let room = (room - self.helper_chips_room(&items)).max(0.0);
            // The pinned tabs are small and stand before the strip that moves: its room is for the others.
            let pinned_items = items.iter().filter(|item| matches!(item, tabs::Item::Tab(ix) if self.tabs[*ix].pinned)).count();
            // A tab that was just closed still has its room while it narrows: the others keep their width until it is gone, and
            // the row does not run over for that moment.
            let going = self.leaving.iter().filter(|ghost| !ghost.row.pinned && tabs::is_closing(ghost.age())).count();
            // The list of all tabs takes room from the strip while it stands, and what the strip does with that room must not depend on
            // whether it stood in the last frame: `strip_cell` judges by the room the strip has without the list.
            let chip = self.chip_room();
            // What each tab says, and from it how wide a tab of this crowd is at least: nine letters of a name where any title is long, and what the longest of them needs where all of them are short.
            let (labels, words) = self.strip_tab_words(&agents, cx);
            let crowd_least = self.crowd_least(window, &items, &words);
            let cell = tabs::strip_cell_for(room, if self.strip_listed.get() { chip } else { 0.0 }, chip, items.len() - pinned_items - helper_chips + going, crowd_least);
            // With `tabs_fill` the tabs that fit stretch to share the room, all of one width (`tabs::fill_width`); a tab that is being renamed is as
            // wide as a name needs, and what it takes is not the others' to fill. Tabs that do not fit are in cells as ever.
            let fill = (self.config.tabs_fill && cell.is_none())
                .then(|| {
                    let count = items.len() - pinned_items - helper_chips + going;
                    let renamed = self.renaming.as_ref().is_some_and(|renaming| self.tabs.iter().any(|tab| tab.id == renaming.tab && !tab.pinned));
                    if renamed { tabs::fill_width(room - RENAMING_MOST - tabs::GAP, count - 1) } else { tabs::fill_width(room, count) }
                })
                .flatten();
            let cell = cell.or(fill);
            // After a tab was closed by its x with the mouse the tabs keep the width they had until the pointer leaves the strip, so the next x is where the pointer is (`strip_hold`).
            let cell = self.strip_hold.width(cell, self.tabs.len(), self.tabs.get(self.active).map_or(0, |tab| tab.id), room);
            // The gap of a carried tab is as wide as the tabs are while the strip fills, so it follows them as the window is made wider or narrower.
            let live_gap = self.tab_gap.clone().map(|mut gap| {
                if let Some(width) = fill {
                    let count = gap.block.len() as f32;
                    gap.room = width * count + tabs::GAP * (count - 1.0);
                }
                gap
            });
            // The tab that slid into the place of one that was closed with the mouse keeps the width that one had, so that its x is where the pointer is (`strip_hold`).
            let slid = self.strip_hold.slid(self.tabs.len(), self.tabs.get(self.active).map_or(0, |tab| tab.id), room, self.strip_order());
            // The tab that stands alone in the strip asks the strip for room for its name whole (`lone_tab.rs`), and where the strip floats in a capsule it wears no plate: the capsule that holds
            // only it says it is the open one (his A1151b and A1158a).
            let lone_tab = self.lone_tab_least(window, &items, &words);
            // While Cmd is held the tabs that a key goes to wear its number at the corner of their tile (`tab_numbers`); none otherwise.
            let numbers = self.tab_numbers_for(|| self.strip_key_order(), window);
            let press = self.sidebar.numbers.press();
            // A beat that is in the air asks for the next frame, and one that waits for the next asks for a timer (`tab_bounce`).
            self.keep_beating(window, cx);
            self.keep_springing(window);
            self.keep_titles(window);
            // How tall a chip is where the strip stands: the row's own (`design::top_row`), not a button's, and where the strip floats the plate that lies in its capsule with the gap of
            // `strip_capsules::plate_in` round it (a tab that stands alone in it wears no plate, `lone_tab`: its capsule is its plate).
            let chip_h = self.chip_height();

            // The lines between the tabs are not drawn while one is carried: the gap it opens says where it goes.
            let carrying = self.tab_gap.is_some() || self.sidebar.carry.is_some();
            // A pane that is carried over the strip would have a tab of its own: the line of its place stands in the gap before the chip that says it, or after the last (`pane_place.rs`).
            self.forget_pane_place();
            let place_line = self.pane_place.strip_line();
            // A chip is at rest unless it is the tab in front, a tab that was chosen with others, or a chip whose list is open: those are filled, and a line beside a fill is a second edge to it.
            let at_rest = |at: usize| match &items[at] {
                tabs::Item::Tab(ix) => *ix != self.active && !self.is_chosen(self.tabs[*ix].id),
                tabs::Item::Folded { .. } => true,
                tabs::Item::Helpers { head, .. } => !self.helpers_open(*head),
            };
            // The line in the gap before the chip at `at` (`tab_divider`): between two chips at rest of one row (the pinned tabs and the others are two rows) that stand in no family: a family is a plate of its
            // own, and a line inside it or at its edge would be a second edge. Never beside a fill, and none while a tab is carried (the gap it opens says where it goes).
            let divider_at = |at: usize| -> Option<gpui_kit::Div> {
                let prior = at.checked_sub(1)?;
                let pinned = |item: &tabs::Item| matches!(item, tabs::Item::Tab(ix) if self.tabs[*ix].pinned);
                (!carrying && at_rest(prior) && at_rest(at) && pinned(&items[prior]) == pinned(&items[at]) && run_of(prior).is_none() && run_of(at).is_none()).then(|| tab_divider(&theme, chip_h))
            };
            let built: Vec<gpui_kit::AnyElement> = items.iter().enumerate().map(|(at, item)| {
                #[cfg(test)]
                STRIP_CHIPS_BUILT.with(|count| count.set(count.get() + 1));
                let ix = match item {
                    tabs::Item::Tab(ix) => *ix,
                    tabs::Item::Folded { root, tabs: members } => {
                        return self.folded_chip(root, members, cell, divider_at(at), cx);
                    }
                    tabs::Item::Helpers { head, tabs: behind, chip, .. } => {
                        return self.helpers_chip(*head, behind, *chip, chip_h, run_of(at), cx);
                    }
                };
                let tab = &self.tabs[ix];
                let active = ix == self.active;
                // A helper of a Manager stands in the quiet plate of its group, a step in from it as the chip stands in the capsule: its pill is smaller than a tab's of its own (`strip_capsules::helper_pill`).
                let own_h = if run_of(at).is_some_and(|run| runs[run].0 != at) { strip_capsules::helper_pill(chip_h) } else { chip_h };
                // The only tab of a strip that floats in a capsule is the whole of that capsule: it wears no plate (the capsule says it is the open one, his A1158a), it is as wide as Rex's one tab (`LONE_WIDTH`) whether or not
                // the strip fills, with its mark and name at its left, and its x comes with the pointer and is not drawn at rest (his picture of Rex's bar, b4430).
                let held_alone = capsules && lone_tab.is_some_and(|(lone, _, _)| lone == ix);
                let cell = cell.filter(|_| !held_alone);
                let cell = slid.filter(|(place, _)| *place == at && !tab.pinned && !held_alone).map(|(_, width)| width).or(cell);
                // The card and the tooltip tell the whole name and the folder; the chip says what `strip_words` chose, which may be less.
                let (label, folder) = labels[ix].clone();
                let (name, suffix) = words[ix].clone();
                let field = self
                    .renaming
                    .as_ref()
                    .filter(|renaming| renaming.tab == tab.id)
                    .map(|renaming| renaming.field.clone());
                let renaming = field.is_some();
                // A pinned tab is small: its tile and a pin, with its name in the tooltip. Renamed, it is as wide as a name needs.
                let compact = tab.pinned && !renaming;
                let sleep = self.tab_sleep(tab, cx).filter(|_| !renaming);
                let carried = DraggedTab {
                    id: tab.id,
                    from: ix,
                    label: self.carried_label(tab.id, &name),
                };
                let leaves = self.float.panes(tab);
                // Each pane has a card, which says what it is. The strip draws a stack of them for the tab, the card of the pane in front first and as many
                // behind it as `tab_icon_count` says less one (three cards unless the file says another number, one card for a tab of one pane), and says how many panes
                // more than the cards the tab holds as a quiet `+N` after it (`mark::stack::more_words`). The panes are the rows of the card that comes when the chip is rested on, and a press on a row brings its
                // pane in front (`facts_card`); the chip of a pinned tab is as wide as its stack (`tabs::pinned_width`), so the pin does not spill out of the fill.
                let mut badges = self.badges_told_by_program(&leaves, &agents, cx);
                // The card in front is the pane that names the tab (`naming_pane`, as it is for the row of the vertical list and the Go-to row, b1373): the pane that has the keyboard,
                // unless that is a page beside a Thread or a Terminal, which names nothing and would show its neutral plus there (b1444).
                let naming = self.naming_pane(tab);
                badges.sort_by_key(|badge| badge.pane != naming);
                // The pane that has a state that wants the person is brought in front of the card of the pane that names the tab (`tab_stack::promote`, b3329).
                super::tab_stack::promote(&mut badges);
                // The tab has one mark for how it stands, the pane's that most wants a look, and it is on the card in front.
                let status = mark::Status::most_pressing(badges.iter().map(|badge| badge.status()));
                let group = SharedString::from(format!("tab-{}", tab.id));
                let discs = !badges.is_empty();
                // A compact chip (a pinned tab) is the mark and nothing else: the card says the rest. Every look draws up to as many cards for the panes as
                // `tab_icon_count` says (`tab_stack.rs`, one card for a tab of one pane) and says `+N` for the panes that have no card.
                let panes_in_tab = badges.len();
                let more = mark::stack::more_words(mark::stack::STRIP, panes_in_tab).filter(|_| !compact);
                // The width that a pinned tab's chip needs for its marks.
                let pinned_width = tabs::pinned_width(mark::stack::width(mark::stack::STRIP, panes_in_tab));
                // The icon of a tab behind whose agent just ended its turn or asked is up a little while it hops (`tab_bounce`).
                let lift = self.tab_lift(tab.id);
                // The line that a tab behind says, in the place of its title, when its agent just started to wait for the person (`tab_words`, `tab_announce.rs`).
                let announced = (!active && !compact && !renaming).then(|| self.tab_announcement(tab.id)).flatten();
                // The word of how the tab stands, after its title (`tab_words`, `tab_words.rs`): not on a tab that says a line in the place of its title, which says it already, nor where it has no room.
                let capsule = (!compact && !renaming && announced.is_none())
                    .then(|| {
                        // The room is the width that the title takes as it is set, and not a count of its letters: a wide letter (CJK, an emoji) is one letter and takes the room of two.
                        let title = super::tab_words::title_width(window, &name, suffix.as_deref());
                        self.tab_capsule(tab, status, super::tab_words::has_room(cell, title))
                    })
                    .flatten()
                    .map(|capsule| super::tab_words::capsule_of(&capsule, ix, tab.id, theme));
                let number = numbers.get(&ix).copied();
                // The `+N` after the marks: quiet, and a probe of its own.
                let more_label = move |more: String| probe::named(super::tab_stack::more_label(more, theme), move || format!("tab-more-{ix}"));
                // A menu, or the question that closing asks, is up: no card or tip of a chip comes over it, and one that was up when it opened goes (GPUI drops a tooltip whose builder is gone).
                let menu_open = self.sidebar.menu.is_some() || self.mark_menu.is_some() || self.close_ask_tab().is_some();
                // A tab that was chosen with others wears the fill of the one in front (`tab_select.rs`).
                let selected = self.is_chosen(tab.id);
                // The pill of the tab in front is the plate that lies under the chips and glides from tab to tab (`strip_moves.rs`, b3313): the chip in the scrolling row that is
                // picked alone wears it. A pinned chip is in a row that does not move, and a chip that was chosen with others each has a pill of its own.
                let plated = super::strip_moves::wears_the_plate(active, tab.pinned, selected) && !held_alone;
                if plated {
                    self.strip_moves.wear(tab.id);
                }
                // In a capsule the tile of the mark stands on the capsule's fill, or on the plate that lights the chip (`strip_capsules::disc_ground`): the one rule for every chip of the row.
                let ground = capsules.then(|| strip_capsules::disc_ground(&theme, (selected || active) && !held_alone));
                // A stack of cards, the pane in front first (`tab_stack.rs`).
                let stack = (!badges.is_empty()).then(|| {
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(controls::XS))
                        .child(self.strip_stack(ix, tab.id, &badges, people.as_deref(), status, lift, number, press, menu_open, ground, sleep.filter(|_| compact), compact, cx))
                        .when_some(more, |this, more| this.child(more_label(more)))
                });
                // The line in the gap before the chip, where `divider_at` says there is one.
                let divider = divider_at(at);
                // The line of the place stands where the divider would, and takes its place.
                let place = place_line.filter(|(item, _)| *item == at).map(|(_, after)| after);
                let divider = divider.filter(|_| place != Some(false));
                // A tab that is muted wears a crossed bell after its tile (`tab_mute.rs`).
                let muted = self.muted.is(tab.id);
                // A tab that sleeps wears a crescent after its title, in the group at the end of the row, and its title is the quietest of the strip (`tab_rest.rs`); a compact chip has no room for
                // it and wears the crescent at the corner of its tile instead (`strip_stack`).
                let moon = sleep.filter(|_| !compact).map(|sleep| super::tab_rest::moon_mark(sleep, ("tab-moon", tab.id), format!("tab-moon-{ix}"), !menu_open, theme));
                // A conversation that stands still in a Thread of the tab that is out of sight is said in the same group, and a press on it goes back to the Thread (`tab_call.rs`): a compact chip
                // wears it at the corner of its tile instead (`strip_stack`).
                let call = (!compact && !renaming).then(|| self.tab_call_mark(ix, ("tab-call", tab.id), format!("tab-call-{ix}"), !menu_open, cx)).flatten();
                // The close shows on the tab that is pointed at, in the room that it keeps after the title; a pinned tab has none.
                let close = (!renaming && !tab.pinned).then(|| {
                    // The picked pill is lit one step above the capsule or the bar and the one under the pointer is lit already: the close's own states are the wash and the press laid over whichever is under
                    // it, so a step further than either. A solid step of a tone (`lifted`) came to the plate's own colour on a dark look, and pointing at the x lit nothing.
                    let tab_agents = leaves.iter().filter(|id| agents.iter().any(|agent| agent.key == (self.machine.clone(), **id))).count();
                    let close = controls::tab_close(("tab-close", tab.id), theme, chip_h).tip_said(tr!(crate::row_verbs::CLOSE_TAB), self.cross_tip(&agents, ix, tab_agents, cx)).disc_face();
                    // The tab in front has its close drawn at rest (`close_at_rest`); the others, and the one that stands alone in its capsule, have it when the pointer is on them.
                    let close = if close_at_rest(active, held_alone) { close } else { close.shown_with(group.clone()) };
                    probe::named(
                        close.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.close_by_mouse(ix, window, cx);
                        })),
                        move || format!("tab-close-{ix}"),
                    )
                });
                // Flat on the bar at rest, a tone when pointed at, and the pane's own tone, raised, when it is the one in front: no line
                // goes round it and nothing marks its edge.
                let chip = div()
                    .id(("tab", tab.id))
                    .group(group.clone())
                    .relative()
                    .h(px(own_h))
                    .pl(px(if discs { mark_room_in(own_h) } else { controls::MD }))
                    // The room that the x is in, after the title: the tab does not grow for it when it is pointed at. Where there is no x (the
                    // name is being typed) the room is kept as it was.
                    .pr(px(if close.is_some() { close_after_in(own_h) } else { CLOSE_GAP + controls::ICON_BUTTON_SMALL + close_after_in(own_h) }))
                    // When there are more tabs than fit, they all give way a little, down
                    // to a width at which a name can still be read; past that the strip scrolls,
                    // by whole tabs (`cell`).
                    .min_w(px(if renaming {
                        RENAMING_LEAST
                    } else {
                        lone_tab.filter(|(lone, _, _)| *lone == ix).map_or(tabs::MIN_WIDTH, |(_, need, _)| need.max(tabs::MIN_WIDTH))
                    }))
                    .max_w(px(if renaming {
                        RENAMING_MOST
                    } else {
                        lone_tab.filter(|_| held_alone).map_or(200.0, |(_, need, _)| tabs::LONE_WIDTH.max(need))
                    }))
                    // The room that the strip gives it is taken as it comes: it is as wide as Rex's one tab where the strip has that much and gives up the rest down to what its name needs (`min_w`).
                    .when(held_alone, |this| this.w(px(tabs::LONE_WIDTH)))
                    .flex_shrink(1.0)
                    .when_some(cell.filter(|_| !renaming && !tab.pinned), |this, cell| {
                        this.w(px(cell)).min_w(px(cell)).max_w(px(cell)).flex_none()
                    })
                    // The compact chip is SM before the tile, XS after it, the pin's place of 16 and XS after that (`tabs::PINNED_WIDTH`): the middle of the chip,
                    // where a script or a hand presses it, is on the tile, and the pin's box (24 found, 16 drawn) begins where the tile ends.
                    .when(compact, |this| {
                        this.w(px(pinned_width)).min_w(px(pinned_width)).max_w(px(pinned_width)).flex_none().pl(px(controls::SM)).pr(px(controls::XS))
                    })
                    .flex()
                    .items_center()
                    // A tab that hugs its title (no cell: the strip is not full and `tabs_fill` gave it no width) is at least `tabs::MIN_WIDTH` wide, and where its mark, title
                    // and x take less they stand as one group in the middle of the chip, so the room before the mark and the room after the x are alike. A tab of a cell keeps
                    // its x at its edge (the title's row below).
                    .when(cell.is_none() && !compact && !held_alone, |this| this.justify_center())
                    .gap(px(if compact { controls::XS } else { controls::SM }))
                    // A pill, half the chip's height (15 on the row's chip of 30, 14 on the compact look's 28, along the top and at the foot alike): the reference window's tab surface is a pill too, 16.5 on its 34.
                    .shaped(Form::Press)
                    .cursor_pointer()
                    .when((selected || (active && !plated)) && !held_alone, |this| if capsules { this.picked_pill_in_plate(&theme) } else { this.picked_pill_at(&theme, self.row_edge()) })
                    // The tab that the question of a close is about stands back while the card is up (`close_ask`, b3322).
                    .when(self.close_ask_dims() == Some(tab.id), |this| this.opacity(super::close_ask::DIM))
                    // The colour the person gave the tab lies over the whole pill, under what is in it (`tab_wash`): the first child.
                    .when_some(self.tab_wash(tab), |this, rgb| this.child(super::tab_wash::wash(rgb, Form::Press.corner())));
                // What is pointed at is lit, and fades where motion is wanted: the one fill of the frame. The chip that the plate is still on its way to keeps the look of one
                // that is pointed at until the plate has come (as a row of the list does). The tab that is the whole of its capsule wears no plate, so it is not lit already: it takes the wash and the press.
                let chip = controls::lit_on(
                    chip,
                    ElementId::from(("tab", tab.id)),
                    (selected || (active && !(plated && self.strip_moves.flying()))) && !held_alone,
                    Form::Press.corner(),
                    Tone::Ground,
                    &theme,
                    window,
                    cx,
                );
                // It says where it stands while the frame is laid out, for the plate to lie there, and for the quiet plate of the family that it stands in.
                let chip = chip.when(plated, |this| this.child(self.measure_picked())).when_some(run_of(at), |this, run| this.child(self.measure_member(run)));
                // What the tab says of itself is on a card that comes when the chip is rested on, and stays for a link to be clicked (never
                // while a menu of the tabs is open: the menu and the card are never up together).
                // The first real title of a tab comes in clear of nothing (`title_hold.rs`): where motion is wanted, and only once.
                let title_clear = self.title_clear(tab.id);
                // The card hangs from the chip and not from the pointer (`strip_card.rs`); a pinned chip is in the row that does not scroll, which has no slot among the chips of the strip's.
                let slot = (!tab.pinned).then(|| at.checked_sub(pinned_items)).flatten();
                // The pointer on the stack of a tab of several panes is for its tray (`tab_tray.rs`): the chip says nothing else while it rests there.
                let card = (!renaming && !menu_open && !self.tray_wants(tab.id))
                    .then(|| self.facts_card(ix, label.clone(), folder.clone(), cx))
                    .flatten()
                    .map(|card| super::strip_card::hung(self.tab_scroll.clone(), card, slot, !self.bar_at_foot(), self.bar_card_edge(window)));
                // A compact chip has no name to read: it says it when it is rested on, unless it has a card that says more.
                let says = (compact && !menu_open && !self.tray_wants(tab.id)).then(|| {
                    widgets::tip_with(label.clone(), folder.clone().unwrap_or_else(|| if muted { tr!("Pinned tab, muted") } else { tr!("Pinned tab") }.to_string()), theme)
                });
                let chip = chip
                    .when_some(says.filter(|_| card.is_none()), |this, tip| this.tooltip(tip))
                    .when_some(card, |this, card| this.hoverable_tooltip(card))
                    .when(!renaming, |this| {
                        this.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            this.click_tab(ix, event.modifiers(), event.click_count() >= 2, window, cx);
                        }))
                        .on_drag(carried, {
                            // What the chip is held with is the strip's box as the last frame drew it, asked again in every frame of the drag (`tabs::band`, b3337).
                            let (moves, strip, tears) = (self.strip_moves.clone(), self.tab_scroll.clone(), self.tear_flag.clone());
                            move |carried, grab, _, cx| {
                                let (moves, strip, tears) = (moves.clone(), strip.clone(), tears.clone());
                                tears.set(false);
                                cx.new(|_| TabGhost::new(carried.label.clone(), theme).of_chip(own_h).held_in(move || moves.reach(&strip), grab).tearing(tears))
                            }
                        })
                    })
                    // Where a carried tab would land is the gap that the row opens (`tab_gap`), and the chips are not tinted for it. Every chip
                    // hears every move of the drag: the one that holds the pointer says where the gap goes.
                    .on_drag_move::<DraggedTab>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<DraggedTab>, window, cx| {
                        this.strip_over(event, ix, window, cx);
                    }))
                    .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                        cx.stop_propagation();
                        this.drop_tab_on(carried.id, ix, cx);
                    }))
                    // A pane carried here goes into this tab, beside the one that has the keyboard there.
                    // It is lit only if the drop would do something: not its own tab.
                    .drag_over::<DraggedPane>({
                        let joins = self.pane_would_join(ix);
                        move |style, _, _, _| if joins { tab_drop::lit_for_carried(style, &theme) } else { style }
                    })
                    .on_drop(cx.listener(move |this, carried: &DraggedPane, window, cx| {
                        cx.stop_propagation();
                        this.drop_pane_on_tab(carried.id, ix, window, cx);
                    }))
                    // Files carried from a file manager go onto the message of this tab's Thread when the tab holds one pane (`tab_draft.rs`); in a stack the cards are the targets, and files that
                    // rest anywhere on its chip open its tray, so that the choice is shown before a drop on the chip has to refuse.
                    .map(|this| self.files_target(this, tab_draft::Aim::tab(tab.id), cx))
                    .when(self.float.panes(tab).len() > 1, |this| {
                        let tab_id = tab.id;
                        this.on_drag_move::<ExternalPaths>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<ExternalPaths>, _, cx| {
                            this.tray_over_files(tab_id, tab_tray::Spot::Stack, event.bounds.contains(&event.event.position), cx);
                        }))
                    })
                    // A pane held on the chip opens its tab after a short rest, and the chip blinks twice first (`spring_load.rs`). Every chip hears every move of the drag.
                    .on_drag_move::<DraggedPane>({
                        let tab_id = tab.id;
                        cx.listener(move |this, event: &gpui_kit::DragMoveEvent<DraggedPane>, window, cx| {
                            this.spring_over(tab_id, event.bounds.contains(&event.event.position), window, cx);
                        })
                    })
                    .children(self.spring_layer(tab.id, format!("tab-spring-{ix}"), Form::Press.corner()))
                    .when(layout::keep_zoom(tab.zoomed, &tab.root).is_some(), |this| this.child(self.zoom_dot(ix)))
                    // What a script reads of the choice: a mark with no size, in the chip of each chosen tab.
                    .when(selected, |this| this.child(probe::named(div().absolute().size(px(0.0)), move || format!("tab-select-{ix}"))))
                    // The thin edge at its left in the colour of its project, when the person gave it one (`project_colour.rs`). The chip is a pill, so the edge stands in from
                    // its curve: at the left of the chip it would have its two ends outside of it.
                    .when_some(self.project_edge(tab, format!("tab-colour-{ix}")), |this, edge| {
                        this.child(div().absolute().top_0().bottom_0().left(px(EDGE_IN)).w(px(0.0)).child(edge))
                    })
                    .when_some(divider, |this, line| this.child(line))
                    .when_some(place, |this, after| this.child(Self::place_line(&theme, chip_h, after)))
                    // A right click opens the menu of the tab (the tile in it still marks its pane at once).
                    .when(!renaming, |this| {
                        let id = tab.id;
                        this.on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                this.open_tab_menu(id, event.position, window, cx);
                            }),
                        )
                    })
                    .when_some(stack, |this, stack| this.child(stack))
                    // A pinned tab says so with its pin, after its tile where the close of another tab stands, while the pointer is on the chip: a press on it
                    // unpins the tab (`pin_at_rest`).
                    .when(compact, |this| {
                        let id = tab.id;
                        let pin = controls::small_button(("tab-unpin", tab.id), assets::PIN, theme).disc_face();
                        let pin = if pin_at_rest(active) { pin } else { pin.shown_with(group.clone()) };
                        this.child(probe::named(
                            pin.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.set_pinned(id, false, cx);
                            })),
                            move || format!("tab-pin-{ix}"),
                        ))
                    })
                    // A muted tab says so with a crossed bell, as a pinned one does with its pin; a compact chip has no room for it, and its tip says it.
                    .when(muted && !compact, |this| {
                        this.child(probe::named(
                            div()
                                .id(("tab-bell", tab.id))
                                .flex_none()
                                .flex()
                                .items_center()
                                .when(!menu_open, |this| this.tooltip(widgets::tip_of(tr!(super::tab_mute::MUTED_TIP).to_string(), None, theme)))
                                .child(glyph(assets::BELL_OFF, controls::ICON_SMALL, theme.text_faint)),
                            move || format!("tab-mute-{ix}"),
                        ))
                    })
                    .when(!compact, |this| this.child(match field {
                        Some(field) => div()
                            .flex_1()
                            .min_w_0()
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                                match event.keystroke.key.as_str() {
                                    "enter" => {
                                        cx.stop_propagation();
                                        this.finish_rename(true, true, window, cx);
                                    }
                                    "escape" => {
                                        cx.stop_propagation();
                                        this.finish_rename(false, true, window, cx);
                                    }
                                    _ => {}
                                }
                            }))
                            .child(field)
                            .into_any_element(),
                        // The name and the folder after it are one line in one size (`tab_title`, as `name_and_rest`): the folder was 11.5 points beside a
                        // name of 13 and stood half a point off it. The x follows the line (`CLOSE_GAP`), so it is as far from the last
                        // letter of a short name as of a long one; a tab of a fixed width (a cell, or a strip that fills) has it at its edge,
                        // and a name that is cut fades out before it. A tab that hugs has a row as wide as its words and its x, which the chip
                        // holds in its middle (`justify_center` above); the row still shrinks, so a long name fades out before the x.
                        None => div()
                            .min_w_0()
                            .flex_shrink(1.0)
                            .flex()
                            .items_center()
                            .gap(px(CLOSE_GAP))
                            .when(cell.is_some() || held_alone, |this| this.flex_1().justify_between())
                            .child(match announced {
                                Some(told) => super::tab_announce::title_of(&told, ix, theme),
                                None => {
                                    // A Thread's name changes in front of the eye when its agent names the session: the new words come in and the old go out together (`tab_title::crossing`).
                                    let thread = self.panes.get(&naming).is_some_and(|pane| pane.chat.is_some()).then_some(tab.id);
                                    // The tab in front reads whatever it does; one behind that sleeps is quieter than the others behind it.
                                    let ink = (if active {
                                        theme.text
                                    } else if sleep.is_some_and(mark::Sleep::quiets_the_name) {
                                        theme.text_faint
                                    } else {
                                        theme.text_dim
                                    })
                                    .opacity(title_clear);
                                    super::tab_title::crossing("tabs-title", thread, &SharedString::from(name.clone()), ix, |words, with_rest| {
                                        super::tab_title::title(
                                            super::tab_title::SIZE,
                                            super::tab_title::GAP,
                                            (words, ink, crate::theme::medium()),
                                            suffix.clone().filter(|_| with_rest).map(|folder| (SharedString::from(folder), theme.text_faint.opacity(title_clear))),
                                            ("tabs-title", ix),
                                        )
                                        .flex_shrink(1.0)
                                    })
                                }
                            })
                            // The x is in a box of its own: the button has a negative margin all round (its hit box is wider than its face), and a
                            // negative margin straight in the row makes the row measure the x as nothing, so the tab was as narrow as its least
                            // width and the title was cut for the x.
                            .children(if moon.is_none() && call.is_none() && capsule.is_none() {
                                close.map(|close| div().flex_none().child(close).into_any_element())
                            } else {
                                // The crescent, the word and the x are one group at the end of the row, one `CLOSE_GAP` apart.
                                Some(
                                    div()
                                        .flex_none()
                                        .flex()
                                        .items_center()
                                        .gap(px(CLOSE_GAP))
                                        .children(moon)
                                        .children(call)
                                        .children(capsule)
                                        .children(close.map(|close| div().flex_none().child(close)))
                                        .into_any_element(),
                                )
                            })
                            .into_any_element(),
                    }));
                let chip = probe::named(chip, move || format!("tab-{ix}"));
                let chip = if active && !renaming {
                    let focus = self.card_stop_handle(&format!("tab-{ix}"), cx);
                    controls::key_stop(chip, &focus, SharedString::from(format!("tab-{ix}")), &theme)
                } else {
                    chip
                };
                let chip = probe::named(chip, move || format!("drop-tab-{ix}"));
                // A pane that was let go on the strip comes down into the place of its tab as a plate (`strip_landing.rs`): the chip holds that place, undrawn, until the plate is down.
                if self.landing_holds(tab.id) {
                    return chip.opacity(0.0).into_any_element();
                }
                // A tab that the gap of a carried tab just passed slides to its place (`tab_gap`); where motion is not wanted it is there.
                let slide = live_gap
                    .as_ref()
                    .filter(|gap| widgets::moves() && !gap.has(tab.id) && gap.sliding(widgets::now()))
                    .map(|gap| (gap.offset(ix, tabs::GAP), u64::from(gap.changes)));
                if let Some((offset, changes)) = slide.filter(|(offset, _)| *offset != 0.0) {
                    return tab_gap::slides(chip, offset, ("tab-slides", tab.id + (changes << 40)));
                }
                // A tab that came from somewhere (a pane moved out, a new one) comes into view: the one motion that says where it is.
                if widgets::moves() && self.arrived == Some(tab.id) {
                    chip.with_animation(("tab-arrives", tab.id), Animation::new(widgets::FADE), |chip, done| {
                        chip.opacity(widgets::settle(done))
                    })
                    .into_any_element()
                } else {
                    chip.into_any_element()
                }
            }).collect();

            // The pinned tabs stand in a row of their own before the strip, which is the one that moves. A picture of a tab that
            // was just closed goes where its chip was: before the chip of the tab that came after it, or at the end of the row it
            // was in; one whose place is gone from the strip (folded away) is not drawn.
            let first_of = |item: &tabs::Item| -> (u64, bool) {
                match item {
                    tabs::Item::Tab(ix) => (self.tabs[*ix].id, self.tabs[*ix].pinned),
                    tabs::Item::Folded { tabs: members, .. } => (self.tabs[members[0]].id, false),
                    tabs::Item::Helpers { head, .. } => (self.tabs[*head].id, false),
                }
            };
            let mut pinned_row: Vec<gpui_kit::AnyElement> = Vec::new();
            let mut strip_row: Vec<gpui_kit::AnyElement> = Vec::new();
            let mut strip_items_vec: Vec<tabs::Item> = Vec::new();
            let mut placed = vec![false; self.leaving.len()];
            // While a tab is carried over the row it is not in it (its ghost follows the pointer); a gap of its width stands where a drop
            // would put it, which `spacer_at` finds: the row and the place in it.
            let gap = live_gap.clone().filter(|gap| self.tabs.get(gap.from).is_some_and(|tab| tab.id == gap.carried));
            let mut spacer_at: Option<(bool, usize)> = None;
            // Where the chips of the strip stand among its children, for the pointer of a carried pane to be told from (`pane_place.rs`).
            let mut strip_chips: Vec<pane_place::Chip> = Vec::new();
            for (at, (item, chip)) in items.iter().zip(built).enumerate() {
                let (first, pinned) = first_of(item);
                let row = if pinned { &mut pinned_row } else { &mut strip_row };
                if let (tabs::Item::Tab(ix), Some(gap)) = (item, &gap)
                    && !gap.closing
                {
                    if gap.carries_place(*ix) {
                        continue;
                    }
                    if spacer_at.is_none() && gap.among_others(*ix) == gap.at {
                        spacer_at = Some((pinned, row.len()));
                    }
                }
                for (at, ghost) in self.leaving.iter().enumerate() {
                    if !placed[at] && ghost.next == Some(first) && ghost.row.pinned == pinned {
                        placed[at] = true;
                        row.push(self.chip_leaving(ghost));
                    }
                }
                if !pinned {
                    strip_items_vec.push(item.clone());
                    // The chip of a Manager's helpers is no tab: a pane that is carried over it has no tab to stand before.
                    let tab = match item {
                        tabs::Item::Tab(ix) => Some(*ix),
                        tabs::Item::Folded { tabs: members, .. } => Some(members[0]),
                        tabs::Item::Helpers { .. } => None,
                    };
                    if let Some(tab) = tab {
                        strip_chips.push(pane_place::Chip { slot: row.len(), item: at, tab });
                    }
                }
                row.push(chip);
            }
            // When a tab in the strip is kept with a project and the strip is too narrow to show them all, the unpinned tabs
            // fold away into the overflow chip first (last first) so the kept tab stays in view.
            let mut folded_out = false;
            if self.leaving.is_empty()
                && strip_items_vec
                    .iter()
                    .any(|item| matches!(item, tabs::Item::Tab(ix) if self.tabs[*ix].kept_with.is_some()))
            {
                let pins: Vec<bool> = strip_items_vec
                    .iter()
                    .map(|item| matches!(item, tabs::Item::Tab(ix) if self.tabs[*ix].kept_with.is_some()))
                    .collect();
                let front = strip_items_vec
                    .iter()
                    .position(|item| match item {
                        tabs::Item::Tab(ix) => *ix == self.active,
                        tabs::Item::Folded { tabs: members, .. } => members.contains(&self.active),
                        tabs::Item::Helpers { .. } => false,
                    })
                    .unwrap_or(0);
                let shown = tabs::shown_in_strip_for(&pins, front, room, 1.0, crowd_least);
                if shown.len() < strip_row.len() {
                    folded_out = true;
                    strip_row = strip_row
                        .into_iter()
                        .enumerate()
                        .filter_map(|(at, chip)| shown.contains(&at).then_some(chip))
                        .collect();
                }
            }
            for (at, ghost) in self.leaving.iter().enumerate() {
                if !placed[at] && (ghost.next.is_none() || ghost.row.pinned) {
                    let row = if ghost.row.pinned { &mut pinned_row } else { &mut strip_row };
                    row.push(self.chip_leaving(ghost));
                }
            }
            if let Some(gap) = gap.as_ref().filter(|gap| !gap.closing && !folded_out) {
                // At the end of the others when no chip is after it: among the pinned if the tab is pinned and nothing else is.
                let (pinned, at) = spacer_at.unwrap_or_else(|| {
                    let pinned = gap.pinned && strip_row.is_empty();
                    (pinned, if pinned { pinned_row.len() } else { strip_row.len() })
                });
                let row = if pinned { &mut pinned_row } else { &mut strip_row };
                row.insert(at.min(row.len()), self.gap_spacer(gap, cx));
            }
            // Where the view at the strip's end would begin inside a chip (the cells are made with the room of a Manager's helpers kept back, and a view past them has it to spare), the room that is
            // missing is left free after the last chip, so that the end of the strip is a whole tab. The negative margin takes back the gap that the row puts before it (`strip_rest.rs`).
            let free_end = self.strip_free_end();
            self.strip_rest.drawn(strip_row.len());
            if free_end > 0.0 {
                strip_row.push(div().w(gpui_kit::px(free_end)).h(px(1.0)).flex_none().ml(px(-tabs::GAP)).into_any_element());
            }
            // A row that was cut short or has a gap in it has its chips at other places than the ones noted: it tells nothing of a carried pane (a tab that is carried has the gap).
            if folded_out || gap.is_some() {
                strip_chips.clear();
            }
            self.pane_place.note_chips(strip_chips);
            let has_pins = !pinned_row.is_empty();
            // The row of the pinned chips measures itself where it is drawn, and a frame with none has no box to be held with (`strip_moves.rs`).
            if !has_pins {
                self.strip_moves.no_pins();
            }

            // A strip with no room for a tab that keeps about nine letters of its name draws none: what it could show is a pill that says
            // `Clau...` (a lone tab at 520 points) or a piece of the picked tab's pill, cut off at its edge (a half disc and a seam of
            // tone, at 560 points beside a plugin chip). It is not drawn and is folded to no width, and the room is still the strip and
            // the free space together; the list of all tabs, below, is the way to them and stands next to the sessions' toggle with no
            // hole between. A strip that is folded takes a gap back and a lone tab's chip takes its room, and the room that was measured
            // then is not the one the strip would have: `strip_is_folded` takes both out, so that what the strip draws never changes
            // what it is judged by (it stood and folded on every other frame, for ever, when it did).
            let lone = strip_items_vec.len() == 1;
            let least = lone_tab.map_or(crowd_least, |(_, _, least)| least);
            let no_room = tabs::strip_is_folded(least, self.strip_folded.get(), lone, self.strip_room_real(), crate::scale::factor(), crate::scale::lens(controls::SM), self.chip_room_real());
            self.strip_folded.set(no_room);
            // More tabs than the strip shows: a way to all of them, by name. A strip with tabs and no room for one says them by the chip as
            // well; a lone tab has no scroll of its own to ask (what its chip made of the room would keep the chip there).
            let hidden = folded_out || (no_room && !strip_items_vec.is_empty()) || (!lone && self.tab_scroll.max_offset().x > px(tabs::rest::SCROLLS));
            // The next frame measures the room with the list in it, or without, as this one is drawn.
            self.strip_listed.set(hidden);
            // Where the strip goes on past its edge there is a fade into the bar on that side (where the ground covers: `fades`): more tabs, and no button to say so.
            let (more_before, more_after) = {
                let seen = -f32::from(self.tab_scroll.offset().x);
                (seen > 2.0, seen < f32::from(self.tab_scroll.max_offset().x) - 2.0)
            };
            // How many tabs lie out of sight past each end, as the last frame drew the strip: the chip of all the tabs says it when it is rested on. A row that was cut short or has a gap in it
            // has chips that are no item's, and a tab that is leaving still has its chip: they tell nothing (`strip_beyond`).
            let beyond = if hidden && !folded_out && gap.is_none() && self.leaving.is_empty() { self.strip_beyond(&strip_items_vec) } else { Default::default() };
            (host, pinned_row, strip_row, has_pins, no_room, hidden, more_before, more_after, lone_tab, beyond)
        } else {
            self.strip_listed.set(false);
            self.strip_rest.none();
            self.pane_place.note_chips(Vec::new());
            (None, Vec::new(), Vec::new(), false, false, false, false, false, None, Default::default())
        };
        let count = self.tabs.len();
        // The strip is always the compact row. A gallery of live thumbnails used to open here behind an eye button, and nobody could
        // tell what the eye was for; it is gone, and every tab at once is the Board (⇧⌘\).
        let bar_height = strip_bar_height(false, self.row_of_the_bar());
        let alerts = self.board_alerts(&agents, cx);
        // Where the search, the one menu, the mark of an update and the Board's count stand in this frame (`chrome_buttons::plan`, his A858): in the column of the list while the list
        // is in the layout (its head and its foot draw them, `side_column`), at the right end of this bar everywhere else.
        // While the drawer of the list is drawn it holds these doors in its own column, and this bar draws none of them (`drawn_column`).
        let column = self.drawn_column(chrome_buttons::Column::of(self.vertical(), listed, hides || put_away));
        // The eye (b3344) is the door of the tabs along the top: it is drawn where the strip is the layout and while there is a tab for the card to speak of.
        let in_the_strip = column == chrome_buttons::Column::Strip && !self.tabs.is_empty();
        let doors = chrome_buttons::plan(chrome_buttons::Facts {
            column,
            hidden: &bar_hidden,
            update: self.update_mark_count() > 0,
            waits: alerts.total() > 0,
        });
        let carried = doors.more == chrome_buttons::Home::Foot;
        // The right end's two groups stand in a capsule each unless the bar's buttons are over the heads (`bar_capsules.rs`, b3302) or the strip hides, where the buttons are one capsule (b3314).
        let in_capsules = self.right_buttons_in_capsules() && !capsules;
        // A button that stands in a capsule is lit as a disc that runs round in it (`IconButton::in_plate`), in the capsule of its group and in the one capsule of a strip that hides alike: `in_capsules`
        // says only whether the groups draw a capsule of their own, so what the buttons are told is this one (his A1151b: in the strip's capsule every one of them was lit as a rounded square).
        let in_plate = in_capsules || capsules;
        // The clock of the Sessions panel is the strip's button (`build_horizontal_sessions_door`, his A983c): the plan gives it to the bar where the tabs are along the top, first after the
        // traffic lights, unless the person hid it (then it is a line of the one menu, `away` below). A window whose list is away has the plus and the way back in its capsule instead
        // (his A914c), and the list's own group `Earlier` is the door while the list stands in the layout, so the plan gives the bar none there.
        let sessions_drawn = doors.sessions == chrome_buttons::Home::Bar;
        let sessions_button = sessions_drawn.then(|| self.sessions_toggle(cx));
        // The one control of the tabs (`tabs_control`, `strip_hide.rs`, his A1212c) is the first button of the bar of the tabs along the top or the foot, before the clock, as the list's head has its first
        // button before the clock: it puts the bar away, lays it back, or holds it out, by the same sign and the same words as the list's.
        // A window under 480 points whose setting says "list" has the strip too, and no list to put away (the setting that put the tabs in a list says nothing of a strip that stands for want of room): it has no control.
        let strip_control = (draw_strip && !self.vertical()).then(|| self.tabs_control(self.strip_hides(), cx)).flatten();
        // The capsule of Back and Forward (`nav_buttons.rs`, b4145; off until the file or Settings turns it on) stands after the clock, in the row of the strip: where the list does not stand beside it at the
        // left (the tabs along the top, a list that is put away or hides itself, a list at the right edge, where the lights are still at the left). Where the list stands at the left its head holds
        // the capsule (`side_column`), and in the row of the heads (`merged`) the bar is not drawn from the left and the capsule has no place.
        let nav = (!merged && (!listed || self.list_at_right())).then(|| self.nav_capsule(cx)).flatten();
        // The mark of a newer Cursio or agent stands in the foot of the list while the list is in the layout (`update_notice::foot_dot`, `side_column`): the bar has none then and
        // keeps no room for it.
        let mark_in_the_foot = doors.update == Some(chrome_buttons::Home::Foot);
        // What waits for the person is a count by the funnel in the foot while the list is in the layout and the Board's button is hidden (`funnel_count`, `side_column`): the bar does
        // not bring its button back for it then, and a window that has no column has the button come back as it always did.
        let waits_in_the_bar = alerts.total() > 0 && doors.board != Some(chrome_buttons::Home::Funnel);
        let ground = strip_ground(&theme, self.header_ground());
        // A fade ends in the colour of the ground and hides what goes under it only where that colour covers. The Glass lays a see-through ground at the root of the window and the bar
        // paints nothing of its own, so a fade of that ground over it is a second layer of the same tint on the first: each end of the strip had a band of another tone (b1891). There the
        // strip has no fade, and the list of all tabs (`tabs-all`) is what says that there are more. (The tabs in a capsule are laid on the capsule's own solid fill: `fade_ends` below.)
        let fades = ground.a >= 0.999;
        // What the fade ends in is what lies behind that end of the strip: the bar's ground, or, where the tabs stand in a capsule, the capsule's own fill (a band of the ground's tone at each end of it was
        // paler than the capsule on a Light look and darker on a Dark one).
        let fade_into = if capsules { strip_capsules::capsule_fill(&theme) } else { ground };
        // In a capsule the fade lies on the capsule's own fill, which is solid on every look, so it is no second layer of a see-through tint and the Glass has it too. In the capsule AND in the flat
        // strip it is drawn only where a chip is really cut by that end (`strip_cut`): a chip brought into view stands whole against the edge and a fade over it would blur the tab that was asked for
        // (a strip with one chip in view and the rest behind the list of all tabs had its fade over that chip and its x, b4535), while a chip that is cut with no fade was a hard edge inside a round
        // end (the chip and a speck of its badge stood in the corner). Its outer corners are the capsule's end, so it is not a block that stands out of it (`edge_fade`).
        let fade_ends = strip_cut::faded_ends((more_before, more_after), (self.strip_cut(true), self.strip_cut(false)), capsules || fades);
        // The fade has round outer corners only at an end of the capsule: with the list of all tabs after the strip, or the pinned tabs and the machines before it, the strip is cut square in the middle of it.
        let round_fades = strip_cut::round_ends(capsules, has_pins || host.is_some(), hidden && build_strip);
        // A plate of a family that the strip cuts at such an end follows the capsule's arc (`strip_moves::run_outline`).
        self.strip_moves.ends(round_fades);

        // Where the bar lays its pieces in capsules the window's own buttons have one too, as thick as the row's and as Rex lays it (`lights_capsule.rs`): the first piece stands clear of it.
        let lights_cap = lights_capsule::lights_capsule_of(capsules, at_foot, crate::caption::windows_window(), window.is_fullscreen(), left, capsule_h, self.sidebar.one_row.lights_size());
        let pad_left = if at_foot {
            // The foot has no window buttons to keep clear of: the room that the look keeps before the first piece (`design::TopRow::foot_lead`).
            design::top_row().foot_lead
        } else if left > 0.0 {
            controls::LG
        } else {
            lights_capsule::lights_lead(left_room(window.is_fullscreen(), crate::scale::factor()), lights_cap)
        };
        // The three buttons of a Windows window stand at the right end of this row, over it (`caption.rs`): the bar is the caption, and what it draws keeps clear of them. A list at
        // the right holds that corner (its head keeps clear: `side_column`), and the bar ends short of it.
        let caption = bar_caption_room(edges.right, crate::caption::room(window));
        // The mark that a newer Cursio or agent is out (`update_notice`): the marks and the word `Update (3)`, the marks and the count where the window is under `WORD_FROM` points, or the first mark alone in a window
        // under 480 points and over a head that has no room for the chip.
        let mark_shown = self.update_mark_shown(window_width, edges.list(), left, caption, merged);
        let mark_room = if mark_in_the_foot { 0.0 } else { update_notice::mark_room_of(self.update_mark_count(), mark_shown) };
        // What stands to the left of the right side and does not give way: the traffic lights' room, the button that brings the list back (and the new tab's plus that stands after
        // it, `capsule_plus`), the clock of the Sessions where the strip has it (a button and the gap after it), the scope's chip, the least of the tabs (the list of them) and the room of the plus (the last button of the right
        // group along the top, `strip_plus`, which the other buttons may not take), and the gap that the free space between them and the right side has on its far side (it has none of its own when there is no room, but the bar's gap is there on both
        // sides of it); the right side then keeps what the rest is wide enough for.
        let taken = pad_left
            + if put_away { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { 0.0 }
            + if capsule_plus { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { 0.0 }
            + if hides { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { 0.0 }
            + if files_at_left.is_some() { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { 0.0 }
            + if strip_control.is_some() { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { 0.0 }
            + if sessions_drawn { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { 0.0 }
            + if nav.is_some() { super::nav_buttons::room() + design::rhythm::BETWEEN_THINGS } else { 0.0 }
            + if draw_strip { self.scope_room(window_width) + bots_room } else { 0.0 }
            + if draw_strip {
                // A lone tab keeps the room its name asks of the strip, so the buttons at the right give way before the name is cut (b4345); folded to the chip of the tabs it asks no more than that chip.
                lone_tab.filter(|_| !no_room).map_or(tabs::ALL_TABS_ROOM, |(_, _, least)| least.max(tabs::ALL_TABS_ROOM))
            } else {
                0.0
            }
            + if capsules { CAPSULES_ROOM } else { 0.0 }
            + if new_tab_drawn { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { 0.0 }
            + mark_room
            + controls::SM
            + caption;
        // The heads that stand in this row take what the strip's tabs take along the top: the cards before the last head and its least (`head_row::HEAD_LEAST`), so that the buttons at
        // the right give way before that head does.
        let taken = if merged {
            self.heads_take(left) + mark_room + controls::SM + caption + self.room_the_card_edge_takes()
        } else {
            taken
        };
        // The chips of the computers stand in this row before the strip of tabs, where there are several and the strip is in this row, and they do not give way: the right side keeps what is left
        // after them (`computers_room`), with the words that they say of a computer that is not well where the window has the room for those (`machines::WORDS_FROM`).
        let taken = taken + if host.is_some() { self.computers_room(window, cx, window_width >= machines::WORDS_FROM) } else { 0.0 };
        // The chip that names the project is drawn where there is a name to say (`build130_tab_list_one_list`, his A556 «projects хз зачем в шапке»): a pane in
        // no project made it the word `Projects`, which names nothing. The doors to the projects stay: the search and ⌘O, the View menu's `Go to a Project…`,
        // and a line of the one menu (a button that is not drawn has its line there, as one that the person hid).
        let bar_hidden_now = if self.bar_project().is_none() { bar_hidden.with("projects-chip", true) } else { bar_hidden.clone() };
        let room = window_width - edges.list() - taken;
        // The plus is the last button that the strip keeps, and it goes to the one menu when the strip is folded to its chip of the tabs and the right side still does not fit: a capsule is not cut by the
        // window's edge while a button stands that the menu says as well (b4346, 300 points: the capsule of the menu was cut at the edge).
        let plus_given_up = new_tab_drawn && no_room && room < if carried { KEEPS_RIM } else { KEEPS_TAIL };
        let room = if plus_given_up { room + design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { room };
        // And the search after it, where even that is not enough: the one menu is the last button of the row and is never taken away, and the search is a line of it.
        let search_given_up = !carried && draw_strip && no_room && room < KEEPS_TAIL;
        // The project's chip is the bar's only where the list does not stand in the layout (its headings are the projects there), and where
        // the strip's chip is not drawn: that one names the project of the strip and is the chip of the row (`strip_scope.rs`, `build311_horizontal_project_chip`: one chip, not two).
        let project_asked = !matches!(doors.projects, chrome_buttons::Home::Rows | chrome_buttons::Home::Chip);
        // The Thread already reserved its own Files slot beside Close. Exclude
        // it from the bar's slots as for a button carried by the left corner.
        let in_head = self.thread_files_head().is_some();
        let room = if in_head { room - super::one_row::END_DOOR_ROOM } else { room };
        let mut draws = bar_draws_for(in_the_strip, files_left || in_head, carried, room, &bar_hidden_now, waits_in_the_bar, project_asked);
        // Over a head that cannot spare the room for the search (a narrow card of Files, a narrow window with the list beside it) the search is a line of the one menu, as it is where a person
        // hid it, and the menu's own button stays: the buttons never lie over what a head needs, and the way to put a card away is never covered. (Where the column holds the search
        // there is nothing of it to take away, and the bar keeps only what is left of its tail, so this is the bar that has no column.)
        let mut took = draws.took.len();
        if !carried && (search_given_up || (self.bar_over_the_heads() && room < KEEPS_TAIL)) {
            draws.palette = false;
            if !draws.away.contains(&"palette") {
                draws.away.push("palette");
                // It was not a person's hiding that took it (that one is in `away` already), so it is one of the lines the badge counts.
                took += 1;
            }
        }
        // The plus that went to the one menu for want of room is counted too, and nothing else of what the doors' plan or a person's hiding leaves out: the badge says what did not fit.
        self.bar_took.set(took + usize::from(plus_given_up));
        // The last head of the row stops short of where the buttons begin: the place the last frame measured, or until there is one what their slots say (`head_row.rs`).
        if merged {
            self.note_group_left(window_width, &draws, mark_room + caption);
        }
        // What is not drawn is a line of the one menu: the right side's, and what the person hid on the left (where the button would stand).
        let away: Vec<&'static str> = chrome_buttons::buttons(chrome_buttons::Place::Bar)
            .map(|button| button.id)
            .filter(|id| {
                // The filter of the list is no choice (design36): its funnel is in the foot of the list whenever the list is drawn, and a list that is not shown has no filter to switch, so the
                // menu has no line for it (a list that is put away has the drawer's foot for it, and the tabs along the top have no list).
                if *id == "side-eye" {
                    return false;
                }
                // The clock of the Sessions is the bar's button in the strip, so its line is in the menu where the person hid it. In a window whose list is away the capsule has no clock and
                // the menu has no line either: the list is brought by its edge, its door and its key, and while it is drawn its own rows are the door (`chrome_buttons::plan`).
                if *id == "sessions" {
                    return doors.sessions == chrome_buttons::Home::Menu;
                }
                // The eye of the strip (b3344) is the strip's door: a line of the menu where the person hid it or the room took it, and only where an eye could stand at all. A window that has
                // no strip (the list is in the layout) or no tab has no line for it, whatever an older file says of it.
                if *id == "bar-activity" {
                    return in_the_strip && (bar_hidden.has(id) || draws.away.contains(id));
                }
                // The list's head asks the same table (`side_column`): a layout button that the person hid, or that the calm set hides, is a line here
                // while the list stands at the left (`left > 0`). A list that is put away has no layout button anywhere.
                // The plus is a line where it is hidden in the strip and in the capsule beside the lights (`capsule_plus`).
                let hid_here = bar_hidden.has(id)
                    && match *id {
                        "new-tab" => draw_strip || put_away,
                        // The files' button that the person hid, where it would stand at the left end (its panel is at the left of the panes).
                        "files" => files_left,
                        _ => false,
                    };
                hid_here || draws.away.contains(id) || (*id == "new-tab" && plus_given_up)
            })
            .collect();
        self.bar_away.replace(away);
        // The Glass of a Mac has no row here: the buttons stand over the right end of the head of the card at the window's right edge, as tall as that head, with the head's own
        // room at their right end (the gutter that the card leaves, its line, its padding), so that the last of them stands where the last button of a head would (`head_row.rs`).
        let over = self.bar_over_the_heads();
        let seen = self.surface.get();
        // A bar whose tabs hide along the top comes and goes as ONE row (`bar_row_hides`, his A1144d): the lights, the clock, the chip of the project, the tabs and the buttons fade together and slide `STRIP_SLIDE` points toward
        // the window's top edge for what is missing. It is the host of its row (`fullscreen_host.rs`): it comes over the panes, and in full screen its row stands under the menu bar's place.
        let whole = self.bar_row_hides();
        // A window whose list is shown at the left conceals its row at rest too (`top_room.rs`): the buttons over the heads come with the window's own buttons, fade and come down the same `reveal::lift`.
        let out = if over { self.bar_over_the_heads_out(f32::from(crate::scale::viewport(window).width)) } else if whole { self.strip_out() } else { 1.0 };
        let (row_top, row_height, row_right, pad_right) = if over {
            (
                seen.panes.y + super::one_row::PANE_EDGE + if out < 1.0 { crate::sidebar::reveal::lift(out) } else { 0.0 },
                design::pane_head().height,
                edges.right + seen.margins.right,
                design::pane_head().right + super::one_row::PANE_EDGE + caption,
            )
        } else {
            (self.host_lowered(), if at_foot { foot_row() } else { bar_height }, edges.right, INSET + caption)
        };
        let shadow_room = self.shadow_room(strip_row.is_empty());
        // The pieces of the strip, made once and put in the bar's row, wherever the bar stands (`at_foot`, for the one thing that differs: the strip's free end takes the window by it only in a bar along the top).
        let strip_parts = move |this: gpui_kit::Div, cx: &mut Context<Self>| -> gpui_kit::Div {
            // The tabs' part of the strip, which is all of it but its free end: it goes in the capsule of the tabs while the strip floats, and straight into the row otherwise.
            let tabs_part = move |this: gpui_kit::Div, cx: &mut Context<Self>| -> gpui_kit::Div {
            this
                // The machines, only when there is more than one to tell apart.
                .when(build_strip, |this| {
                    this.children(host)
                        .children(has_pins.then(|| {
                            div()
                                .id("tab-pins")
                                .flex_none()
                                .h_full()
                                .flex()
                                .items_center()
                                .gap(px(tabs::GAP))
                                .shaped(Form::Chip)
                                .hover(|style| style)
                                .drag_over::<ExternalPaths>(move |style, dropped, _, _| tab_drop::style_strip_drop(style, dropped, &theme))
                                .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                                    cx.stop_propagation();
                                    this.drop_paths_on_strip(dropped.paths(), window, cx);
                                }))
                                .children(pinned_row)
                                .child(self.measure_pins())
                        }))
                        // The strip, over the whole height of the bar so that what a raised tab casts is not cut, with a fade at each end that
                        // has more beyond it.
                        .child(
                            div()
                                .relative()
                                .h_full()
                                .min_w_0()
                                .flex()
                                // A strip of no width is still a child of the bar and has a gap on each side of it: one of them is taken back, so that the
                                // list of tabs stands one gap from the sessions' toggle, as it stands from the plus.
                                .when(no_room, |this| this.invisible().w(px(0.0)).ml(px(-controls::SM)).overflow_hidden())
                                // The plate of the tab in front lies under the chips: the first child, so every chip is drawn over it.
                                .child(self.strip_plate(capsules))
                                .child(
                                    div()
                                        .id("tab-strip")
                                        .h_full()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .gap(px(tabs::GAP))
                                        // The box reaches `shadow_room` past the tabs on each side, and the margin takes the same back: the strip is as wide in the bar as it was
                                        // and its tabs stand where they stood; only what it clips to is wider (`SHADOW_ROOM`). Everything that reads the strip's width for room
                                        // takes the room out again (`strip_room_real`).
                                        .px(px(shadow_room))
                                        .mx(px(-shadow_room))
                                        .shaped(Form::Chip)
                                        // The wheel scrolls it, and so does a tab that is carried to either end of it (`tab_gap::pull_strip`).
                                        .overflow_x_scroll()
                                        .track_scroll(&self.tab_scroll)
                                        .when(tab_drop::script_drag_over_strip(), |el| el.bg(design::selected(&theme, Tone::Ground)))
                                        .hover(|style| style)
                                        // The pointer going out of the strip's row ends what a close by the mouse holds (`strip_hold`).
                                        .on_hover(cx.listener(|this, hovered: &bool, window, cx| this.strip_hovered(*hovered, window, cx)))
                                        .drag_over::<ExternalPaths>(move |style, dropped, _, _| tab_drop::style_strip_drop(style, dropped, &theme))
                                        .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                                            cx.stop_propagation();
                                            this.drop_paths_on_strip(dropped.paths(), window, cx);
                                        }))
                                        // A pane let go between two chips (the chips take it into their tabs) has a tab of its own where the line stands (`pane_place.rs`).
                                        .on_drop(cx.listener(|this, carried: &DraggedPane, window, cx| this.drop_pane_between(carried.id, window, cx)))
                                        .children(strip_row)
                                        // The name of the strip is at the strip's own place, inside the room: a mark that filled the whole box would be a child as wide as the box, and
                                        // the scroll counts a box's padding again on top of the extent of its children (it would say the strip scrolls by the room).
                                        .children(probe::mark(|| "tab-strip".to_string()).map(|mark| {
                                            div().absolute().top_0().bottom_0().left(px(shadow_room)).right(px(shadow_room)).child(mark)
                                        })),
                                )
                                .when(fade_ends.0, |this| this.child(edge_fade(fade_into, true, round_fades.0)))
                                .when(fade_ends.1, |this| this.child(edge_fade(fade_into, false, round_fades.1))),
                        )
                })
                .when(hidden && build_strip, |this| {
                    // How wide it is is what it takes of the strip (`chip_room`): with ten tabs its words are a digit wider than with nine.
                    let chip_width = self.chip_width.clone();
                    let all_tabs = controls::chip("tabs-all", count.to_string(), theme)
                        // Where no tab has room the chip of them all is the only thing in the capsule of the tabs: a chip of the tabs' own height (`chip_height`).
                        .capsule(self.chip_height())
                        .on(Tone::Ground)
                        .chevron();
                    // Rested on, it says how many tabs lie out of sight at each end of the strip, which its own number (all of them) does not.
                    let said = beyond_words(beyond);
                    let all_tabs = if said.is_empty() {
                        all_tabs.tooltip(widgets::tip(tr!("All tabs"), None, None, theme))
                    } else {
                        all_tabs.tooltip(widgets::tip_stack_of(vec![(SharedString::from(tr!("All tabs")), None)], said, None, theme))
                    };
                    this.child(probe::named(
                        all_tabs
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_tabs(window, cx)))
                            // Takes no room: it is how wide the chip is.
                            .child(canvas(move |bounds, _, _| chip_width.set(f32::from(bounds.size.width)), |_, _, _, _| {}).absolute().size_full()),
                        || "tabs-all".to_string(),
                    ))
                })
            };
            // The capsule of the tabs holds what the strip has but its free end, which stays outside it: the place to take the window by, and where a tab carried past the last goes.
            let this = if capsules && build_strip {
                let tabs = tabs_part(strip_capsules::tabs_capsule(&theme, capsule_h, self.chip_height(), self.row_edge()).gap(px(design::rhythm::BETWEEN_THINGS)), cx);
                this.child(probe::named(tabs, || "strip-capsule-tabs".to_string()))
            } else {
                tabs_part(this, cx)
            };
            this
                .when(build_strip, |this| {
                    this.child({
                        let spare = self.spare.clone();
                        let row_end = self.strip_hold.right.clone();
                        probe::named(
                            div()
                                .id("strip-free")
                                .flex_1()
                                .h_full()
                                .shaped(Form::Chip)
                                .when(tab_drop::script_drag_over_strip(), |el| el.bg(design::selected(&theme, Tone::Ground)))
                                .hover(|style| style)
                                // The free end of a strip in the bar along the top is a place to take the window by; one at the window's foot has nothing to take it by.
                                .when(!at_foot, crate::caption::drags_the_window)
                                // The free part of the bar is where the window is dressed: a right press opens Customize View.
                                .on_mouse_down(MouseButton::Right, self.customize_on_right_press(cx))
                                // A tab carried to the free space of the strip goes to the end, as on the plus, and the gap of the row is there.
                                .on_drag_move::<DraggedTab>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<DraggedTab>, window, cx| {
                                    this.strip_over_end(event, window, cx);
                                }))
                                .on_drop(cx.listener(|this, carried: &DraggedTab, _, cx| {
                                    let last = this.tabs.len().saturating_sub(1);
                                    this.move_tab(carried.id, last, cx);
                                }))
                                // A pane carried to the free space of the strip has a tab of its own, as on the plus, after the last.
                                .drag_over::<DraggedPane>({
                                    let lights = self.pane_would_break_out();
                                    move |style, _, _, _| if lights { tab_drop::lit_for_carried(style, &theme) } else { style }
                                })
                                .on_drop(cx.listener(|this, carried: &DraggedPane, window, cx| {
                                    this.drop_pane_on_plus(carried.id, window, cx);
                                }))
                                // Folders carried from Finder to the free space of the strip open a tab for each.
                                .drag_over::<ExternalPaths>(move |style, dropped, _, _| tab_drop::style_strip_drop(style, dropped, &theme))
                                .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                                    cx.stop_propagation();
                                    this.drop_paths_on_strip(dropped.paths(), window, cx);
                                }))
                                // Takes no room: it is how wide the free space is, and where it ends (the end of the strip's row).
                                .child(
                                    canvas(
                                        move |bounds, _, _| {
                                            spare.set(f32::from(bounds.size.width));
                                            row_end.set(f32::from(bounds.origin.x + bounds.size.width));
                                        },
                                        |_, _, _, _| {},
                                    )
                                    .absolute()
                                    .size_full(),
                                ),
                            || "strip-free".to_string(),
                        )
                    })
                })
        };
        let bar = div()
            .absolute()
            .map(|this| {
                if at_foot {
                    // The whole bar is the last row of the window, standing on its foot, and a little below it for what is missing while it comes (`foot_slide`).
                    this.left_0().right_0().bottom(px(-Self::foot_slide(self.strip_out()))).h(px(row_height))
                } else {
                    this.top(px(row_top)).left(px(left + if over { seen.margins.left } else { 0.0 })).right(px(row_right)).h(px(row_height))
                }
            })
            .when((whole || over) && out < 1.0, |this| this.opacity(out))
            .pl(px(pad_left))
            .pr(px(pad_right))
            .flex()
            .items_center()
            .gap(px(design::rhythm::BETWEEN_THINGS))
            // The capsule behind the window's buttons: it takes no room, and the bar's first piece keeps clear of it (`pad_left`).
            .when_some(lights_cap, |this, cap| this.child(probe::named(lights_capsule::capsule_element(&theme, cap, row_height), || "strip-capsule-lights".to_string())))
            // The heads of the panes stand in the row's left part (drawn with the panes, over this bar): its own buttons keep to the right end.
            .when(merged, |this| this.justify_end())
            // Over the heads the gutter above the cards is a place to take the window by, as the list's first row is: the buttons are below it.
            .when(over && row_top > 0.0, |this| {
                this.child(probe::named(
                    crate::caption::drags_the_window(div().absolute().top(px(-row_top)).left_0().right_0().h(px(row_top))),
                    || "bar-drag-gutter".to_string(),
                ))
            })
            // The buttons that lie over a head come with that head while the panel of files is closed (his A949f): this box over the head's strip says whether the pointer is on it.
            .when_some(if over { self.head_sensor(left + seen.margins.left, row_top, cx) } else { None }, |this, sensor| this.child(sensor))
            // The window has no title bar of its own to drag it by, so the
            // empty parts of this one do the job. (With a sidebar, the traffic lights are on that.)
            .when(left == 0.0 && !window.is_fullscreen() && !at_foot, |this| {
                this.child(probe::named(
                    crate::caption::drags_the_window(div().absolute().top_0().left_0().w(px(pad_left - 8.0)).h_full()),
                    || "bar-drag-lights".to_string(),
                ))
            })
            // The one control of the tabs stands first in the bar of the tabs along the top or the foot, where the head of the list has its own (`tabs_control`).
            .children(strip_control)
            // The way back for a list that was put away stands first, where the head of the list had the button that put it away.
            .children(show_toggle)
            .children(capsule_plus_button)
            .children(list_toggle)
            // Where the panel of the files and changes is at the left of the panes the button that opens it is the next after the lights (and the capsule): it stands at its panel's edge.
            .children(files_at_left)
            // The clock that opens the Sessions panel is the first button of the strip's bar after the lights, before the chip of the scope (`sessions_toggle`).
            .children(sessions_button)
            // The capsule of Back and Forward, when the switch is on (`nav_buttons.rs`): after the clock, before the chip of the scope.
            .children(nav)
            // The chip that names the strip's project (`strip_scope.rs`) is the first thing of the strip, before the machines: its menu is where a person picks the project whose tabs
            // the strip shows.
            .children(scope_chip)
            .children(bots_chip)
            // The strip's pieces stand here, in the bar's row, unless the strip is hidden and has not come.
            .map(|this| {
                if !build_strip {
                    this
                } else if self.strip_hides() {
                    // A strip that hides comes and goes as a fade (`strip_hide.rs`): its pieces stand in one box that takes the room they took in the row, with the row's gap. Where the whole row goes with it (`whole`)
                    // the row carries the fade and the slide and the box adds nothing; else (a window of Windows) the box carries the fade and the slide of `STRIP_SLIDE` points down from the window's top edge for
                    // what is missing. At rest (out is 1) the box adds nothing.
                    let out = self.strip_out();
                    this.child(
                        strip_parts(div().flex_1().min_w_0().h_full().flex().items_center().gap(px(design::rhythm::BETWEEN_THINGS)), cx)
                            .when(out < 1.0 && !whole, |held| held.relative().top(px(-design::STRIP_SLIDE * (1.0 - out))).opacity(out)),
                    )
                } else {
                    strip_parts(this, cx)
                }
            })
            .children(front)
            // With nothing named here the free part of the bar is a place to take the window by, as the strip's free end is.
            .when(vertical && !front_in_bar && !merged, |this| {
                this.child(probe::named(
                    crate::caption::drags_the_window(div().flex_1().h_full())
                        .on_mouse_down(MouseButton::Right, self.customize_on_right_press(cx)),
                    || "bar-drag-free".to_string(),
                ))
            })
            .map(|this| {
                let plugins = self.render_plugin_chips(window_width, cx);
                let update = if mark_in_the_foot { None } else { self.render_update_mark(mark_shown, true, window, cx) };
                let mode = self.render_key_mode_chip(window, cx);
                // A group with nothing in it (the search and the eye hidden, and no new task or board) is not there, with its gap. Each group stands in a capsule of its own (`bar_capsules.rs`, b3302),
                // unless the whole right end is one capsule already (a strip that hides, `capsules`, b3314).
                let actions = self.bar_group(
                    "bar-capsule-actions",
                    super::bar_capsules::Holding::of(in_capsules, capsules),
                    [
                        draws.activity.then(|| self.activity_button(in_plate, cx).into_any_element()),
                        draws.palette.then(|| self.search_button_in("palette", in_plate, cx).into_any_element()),
                        draws.board.then(|| self.cockpit_strip(alerts, in_plate, window, cx).into_any_element()),
                        // The strip's plus is the last button of the right group, as in Rex Beta's bar (the eye, the command, the plus), and stays where it is as the tabs come and go (b3931).
                        // It comes and goes with a strip that hides, as the tabs do.
                        (build_strip && new_tab_drawn && !plus_given_up).then(|| {
                            let fade = (self.strip_hides() && !whole).then(|| self.strip_out()).filter(|out| *out < 1.0);
                            self.strip_plus(in_plate, fade, cx)
                        }),
                    ],
                );
                // The panel of files and changes and the one menu. The menu is in the foot of the list while the list stands in the layout (`carried`), and a group with neither
                // is not there, with its gap.
                let window_group = self.bar_group(
                    "bar-capsule-window",
                    super::bar_capsules::Holding::of(in_capsules, capsules),
                    [
                        draws.files.then(|| self.files_button_in(false, in_plate, cx).into_any_element()),
                        (!carried).then(|| self.more_button_in("bar-more", in_plate, cx).into_any_element()),
                    ],
                );
                // A marker in front of an empty group would reserve the bar's trailing padding and a gap.
                // Keep the Thread's Files button under the pointer when the row appears or a split closes.
                if merged && in_head && plugins.is_none() && !draws.project && update.is_none() && mode.is_none()
                    && actions.is_none() && window_group.is_none()
                {
                    self.sidebar.one_row.group_left.set(window_width);
                    self.sidebar.one_row.measured.set(0.0);
                    return this;
                }
                let this = this.when(merged, |this| this.child(self.group_marker()))
                    .children(plugins)
                    .when(draws.project, |this| this.child(self.render_project_chip(cx)))
                    .children(update)
                    .children(mode);
                let groups = div()
                    .flex()
                    .items_center()
                    // In the one capsule of a strip that floats the two groups stand as buttons of one, discs that touch; in a capsule each they are as far apart as two capsules of a row of the strip
                    // are (`rhythm::BETWEEN_CAPSULES`); bare on the bar they are a group's gap apart.
                    .gap(px(if capsules {
                        0.0
                    } else if in_capsules {
                        design::rhythm::BETWEEN_CAPSULES
                    } else {
                        design::rhythm::BETWEEN_GROUPS
                    }));
                // Two capsules that stand side by side keep whichever of them fit and drop the other WHOLE, never cut by the window's edge (b4649, the pictures of a bar in a window under the
                // least: the capsule of the menu stood half out of the window). The row is one line tall and clips, and wraps: what does not fit goes to a second line that is out of sight. It is
                // laid out from the right, so that the capsule that has the one menu is the first that stays (the menu is never taken away) and the search and the plus go before it. A row that
                // fits is laid out as it was.
                let groups = if in_capsules {
                    // It gives up room only after everything else in the bar has given up what it can: a shrink factor near nothing, where a plain one shared the loss with the tabs and wrapped a
                    // row that has room (the two capsules at 700 points with two tabs). Near nothing is still something, and a line breaks when its items are a hair wider than the row, so the
                    // last item of the row is a box of no size that is never seen: it is the one that goes to the second line, and the gap before it is the room that a hair of shrink takes
                    // from. The margin at the left takes that room back from the bar's own count, so that the row stands where a row with no such box stood.
                    let some = window_group.is_some() || actions.is_some();
                    // The row is the bar's row and not the capsule's height: each capsule keeps the room above and below it that the row has (`capsule_room`), and the last keeps it at its right, so that the row's
                    // clip does not cut the shadow of a capsule at its own edge. The room at the right is taken back by a negative margin, so that nothing else in the bar moves.
                    let room = self.capsule_room();
                    let mut row = groups
                        .flex_row_reverse()
                        .flex_wrap()
                        .content_start()
                        .h(px(self.capsule_height() + 2.0 * room))
                        .pr(px(room))
                        .mr(px(-room))
                        .min_w(px(0.0))
                        .overflow_hidden()
                        .children(window_group)
                        .children(actions)
                        .when(some, |row| row.ml(px(-design::rhythm::BETWEEN_CAPSULES)).child(div().flex_none().w(px(0.0)).h(px(0.0))));
                    row.style().flex_shrink = Some(0.001);
                    row
                } else {
                    groups.flex_none().children(actions).children(window_group)
                };
                this.child(if capsules {
                    probe::named(strip_capsules::capsule(&theme, capsule_h, design::rhythm::PLATE_DISC, self.row_edge()).flex_none().child(groups), || "strip-capsule-buttons".to_string()).into_any_element()
                } else {
                    groups.into_any_element()
                })
            });
        // The bar at the window's foot is the same bar, put on the foot with what is the foot's own (`strip_bottom.rs`).
        if at_foot { self.bar_on_the_foot(bar) } else { bar.into_any_element() }
    }

    /// The search: the one button that opens the palette. It is the last button of the head of the list while the list stands in the layout and the bar's own at its right end
    /// everywhere else (`chrome_buttons::plan`, his A858); `name` is its probe name in the place that draws it (`palette` in the bar, `side-search` in the head). A right press
    /// offers to hide it, as it always did.
    pub(super) fn search_button(&self, name: &'static str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        self.search_button_in(name, false, cx)
    }

    /// `search_button`, and whether it stands in a capsule of the bar's right end (`bar_capsules.rs`), where its corner is the plate's less the room.
    pub(super) fn search_button_in(&self, name: &'static str, in_plate: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        probe::named(
            controls::bar_button(name, assets::SEARCH, self.theme)
                .in_plate(in_plate)
                // Where the bar's own search lies over a head it comes with that head, as the Files button does (`reveal_over_the_head`); the list's `side-search` never lies over one.
                .when_some(self.reveal_over_the_head().filter(|_| name == "palette"), |btn, group| btn.shown_with(group))
                .tooltip(widgets::tip(tr!("Search"), None, tip_keys("command-palette", "\u{2318}P"), self.theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.toggle_palette(window, cx);
                }))
                .on_mouse_down(MouseButton::Right, self.hide_on_right_press("palette", cx)),
            move || name.to_string(),
        )
    }

    /// The button of the panel of files and changes: at the right end of the bar while the panel stands at the right of the panes, and at the LEFT end, after the lights and the capsule, while it
    /// stands at the left of them (the list is at the right, `tabs_side::FilesAt`, build314, his A914e). It follows its panel and wears the sign of a panel at that edge, as the list's own buttons
    /// do (`panel_sign`); its probe name, its key, its right press and its line of the one menu are the same at either end. At the left its tip says what a press does, as the list's do.
    pub(super) fn files_button(&self, at_left: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        self.files_button_in(at_left, false, cx)
    }

    /// The window's Files toggle stays visible across focus changes in a split with a Thread.
    pub(super) fn tab_shows_thread(&self) -> bool {
        self.tabs.get(self.active).is_some_and(|tab| {
            let shows_thread = |id: &PaneId| self.panes.get(id).is_some_and(Pane::shows_chat);
            shows_thread(&tab.focused) || self.float.panes(tab).iter().any(shows_thread)
        })
    }

    fn thread_uses_files(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(Pane::shows_chat) && self.space_tie(id, cx).is_none()
    }

    /// Keep scripts targeting a Thread inspector on the shared Files button. Bots own their probe.
    #[cfg(feature = "offscreen")]
    pub(super) fn files_probes<E: gpui_kit::ParentElement>(&self, mut button: E, cx: &gpui_kit::App) -> E {
        if let Some(tab) = self.tabs.get(self.active) {
            for id in self.float.panes(tab) {
                if self.thread_uses_files(id, cx) {
                    button = probe::named(button, || format!("pane-inspector-{id}"));
                }
            }
        }
        button
    }

    /// `files_button`, and whether it stands in a capsule of the bar's right end (`bar_capsules.rs`).
    pub(super) fn files_button_in(&self, at_left: bool, in_plate: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let open = self.files.open;
        let mut tips = vec![(files_tip(at_left, open).into(), tip_keys("toggle-files", "\u{2318}B").map(Into::into))];
        if self.tabs.get(self.active).is_some_and(|tab| self.thread_uses_files(tab.focused, cx)) {
            let key = crate::keymap::live::chord_or("⌘I", "ctrl-i");
            tips.push((tr!("Inspector").into(), Some(key.into())));
        }
        // Over the head of the open panel it is the panel's own toggle and stands there as a plain icon, with no plate lit round it: the head says the panel is open (design65, his A949j).
        let over_the_head = !at_left && self.head_under_the_buttons().is_some();
        let button = probe::named(
            controls::bar_button("files", files_sign(at_left), theme)
                .in_plate(in_plate)
                .selected(open && !over_the_head)
                .when_some(self.reveal_over_the_head().filter(|_| !at_left && !self.tab_shows_thread()), |btn, group| btn.shown_with(group))
                .tooltip(widgets::tip_rows_of(tips, None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.files_from_bar(window, cx)))
                .on_mouse_down(MouseButton::Right, self.hide_on_right_press("files", cx)),
            || "files".to_string(),
        );
        #[cfg(feature = "offscreen")]
        let button = self.files_probes(button, cx);
        button
    }

    /// What the bar keeps for the person's own flows, next to the search: the door to the agents' overview, the Board, with the number of what waits for the person said on it in words and in the
    /// colour of what it is, and no fill. The key `Show the Board` and its palette line open the same Board. The browser, the
    /// schedules and the rest are in the bar's one menu (`bar_menu.rs`). A new task has no button here
    /// (fix417, his A852): its key, the palette's row and the Tasks door open it.
    fn cockpit_strip(&self, alerts: Alerts, in_plate: bool, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        // In a capsule of the bar's right end the button's states run round as a disc does (`IconButton::in_plate`, which the other buttons of the capsule take).
        let radius = if in_plate { design::in_plate() } else { Form::Control.corner() };
        let open = self.overview.is_some();
        let count = alerts.badge().map(|text| {
            probe::named(
                div()
                    .flex_none()
                    .text_size(px(11.5))
                    .font_weight(crate::theme::medium())
                    .text_color(if alerts.urgent() { theme.warn } else { theme.text_dim })
                    .child(SharedString::from(text)),
                || "bar-board-badge".to_string(),
            )
        });
        // The same button as the others are (a disc of the plate where it stands in one), which grows by the width of its number when it has one: with no number it has no room of its own at its
        // sides, or it would stand wider than the discs beside it and push them off their pitch.
        let side = if in_plate { design::rhythm::PLATE_DISC } else { design::rhythm::CONTROL };
        let board = div()
            .id("bar-board")
            .group("bar-board-box")
            .h(px(side))
            .min_w(px(side))
            .px(px(if count.is_some() { 5.0 } else { 0.0 }))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(controls::XS))
            .rounded_by(radius)
            .cursor_pointer()
            .when(open, |this| this.selected_tone(&theme, Tone::Ground));
        let board = controls::lit_on(board, ElementId::from("bar-board"), open, radius, Tone::Ground, &theme, window, cx);
        let board = probe::named(
            board
                .child(controls::chrome_picture("bar-board", BOARD_ICON, open, "bar-board-box", &theme))
                .children(count)
                .tip_beside(door_tip(alerts, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_overview(window, cx)))
                .on_mouse_down(MouseButton::Right, self.hide_on_right_press("bar-board", cx)),
            || "bar-board".to_string(),
        );
        div().flex_none().flex().items_center().gap(px(design::rhythm::BETWEEN_BUTTONS)).child(board)
    }

    /// The count opens the Board independently of the filter. A dot marks urgent tabs.
    pub(super) fn funnel_count(&self, alerts: Alerts, window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let text = alerts.badge()?;
        let theme = self.theme;
        let open = self.overview.is_some();
        let count = div()
            .id("side-eye-badge")
            .h(px(design::rhythm::CONTROL))
            .min_w(px(super::sidebar::FUNNEL_COUNT_LEAST))
            .px(px(5.0))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .shaped(Form::Control)
            .cursor_pointer()
            .font_features(controls::card_kit::tabular())
            .text_size(px(12.0))
            .font_weight(crate::theme::medium())
            .text_color(theme.text_dim)
            .gap(px(design::XS))
            .when(open, |this| this.selected_tone(&theme, Tone::Ground));
        let count = controls::lit_on(count, ElementId::from("side-eye-badge"), open, Form::Control.corner(), Tone::Ground, &theme, window, cx);
        Some(
            probe::named(
                count
                    .when(alerts.urgent(), |count| count.child(widgets::dot(theme.waiting, 6.0)))
                    .child(SharedString::from(text))
                    .tip_beside(door_tip(alerts, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_overview(window, cx))),
                || "side-eye-badge".to_string(),
            )
            .into_any_element(),
        )
    }

    /// The project a tab is in: that of the pane that names it (`naming_pane`: the pane in front, unless that is a page beside a Thread or a Terminal), or else of any pane it has.
    /// A page is a pane with a folder of its own (it is made in the folder of the pane that had the keyboard at the split, and follows its own shell's after that), so a page
    /// that has the keyboard must not give the tab a group other than the one the Thread beside it, which the row and the title go by, is in (b1444).
    pub(super) fn tab_project(&self, tab: &Tab) -> Option<&Found> {
        let of = |id: &PaneId| self.panes.get(id).and_then(|pane| pane.project.as_ref());
        of(&self.naming_pane(tab)).or_else(|| self.float.panes(tab).iter().find_map(of))
    }

    /// The folder of the project a tab is grouped under: the one it was kept with, or else the one it is in.
    pub(super) fn tab_group<'a>(&'a self, tab: &'a Tab) -> Option<&'a Path> {
        tabs::group_of(tab.kept_with.as_deref(), self.tab_project(tab).map(|found| found.root.as_path()))
    }

    /// The folder of the project the tab at `ix` is grouped under, when it is in one.
    pub(super) fn tab_root_at(&self, ix: usize) -> Option<PathBuf> {
        let tab = self.tabs.get(ix)?;
        self.tab_group(tab).map(Path::to_path_buf)
    }

    /// Whether the tab at `ix` is out of the strip: its project is folded, or the strip's scope is another project (`strip_scope.rs`), or it is a helper that is quiet and stands behind its
    /// Manager's chip (`strip_helpers.rs`), and it is not the one in front and not pinned. The keys that count the tabs of the strip (⌘1 to ⌘9, the next and the one before) and the notices that
    /// bring a tab ask this one question.
    pub(super) fn tab_folded(&self, ix: usize) -> bool {
        self.tab_left_out(ix) || self.tab_behind_chip(ix)
    }

    /// Whether the project of the tab at `ix` is folded, or the strip's scope is another project's, and it is not the one in front and not pinned.
    pub(super) fn tab_left_out(&self, ix: usize) -> bool {
        ix != self.active
            && !self.tabs.get(ix).is_some_and(|tab| tab.pinned)
            && match &self.strip_scope {
                Some(scope) => self.tab_root_at(ix).as_deref() != Some(scope.as_path()),
                None => self.tab_root_at(ix).is_some_and(|root| self.folded.contains(&root)),
            }
    }

    /// What the strip shows: each tab, or one chip for the tabs of a folded project that stand together; with a scope, the tabs of that project alone (a pinned tab stays and the tab
    /// in front is always shown).
    pub(super) fn strip_items(&self) -> Vec<tabs::Item> {
        // A pinned tab is never folded into a chip: it is small already, and stands where it was pinned.
        let roots: Vec<Option<&Path>> =
            self.tabs.iter().map(|tab| if tab.pinned { None } else { self.tab_group(tab) }).collect();
        let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let items = tabs::strip_items_in(self.strip_scope.as_deref(), &roots, &pinned, self.active, |root| self.folded.contains(root));
        tabs::with_helper_chips(items, &self.helper_chips())
    }

    /// Whether a chip of the strip is cut by its left (`at_start`) or its right edge as the last frame drew it: a chip that runs past the edge, not one that stands whole against it (the
    /// scroll that brings a chip into view leaves it flush with the edge). The boxes of the chips are where the layout put them, without the scroll, which is added here.
    pub(super) fn strip_cut(&self, at_start: bool) -> bool {
        let view = self.tab_scroll.bounds();
        let (left, right) = (f32::from(view.origin.x), f32::from(view.origin.x + view.size.width));
        let moved = f32::from(self.tab_scroll.offset().x);
        (0..).map_while(|ix| self.tab_scroll.bounds_for_item(ix)).any(|chip| {
            let (from, to) = (f32::from(chip.origin.x) + moved, f32::from(chip.origin.x + chip.size.width) + moved);
            strip_cut::cut_by((left, right), (from, to), at_start)
        })
    }

    /// What is out of sight past each end of the strip as the last frame drew it, `(start, end)`: how many tabs, and the chip nearest to the edge (`strip_cut::out_of_sight`). `items` are what
    /// the strip's row holds, in order, with the pinned tabs left out: they stand in a row of their own. The boxes of the chips are where the layout put them, without the scroll, which is
    /// added here, as `strip_cut` does.
    fn strip_beyond(&self, items: &[tabs::Item]) -> (strip_cut::Beyond, strip_cut::Beyond) {
        let view = self.tab_scroll.bounds();
        let (left, right) = (f32::from(view.origin.x), f32::from(view.origin.x + view.size.width));
        let moved = f32::from(self.tab_scroll.offset().x);
        let chips: Vec<strip_cut::Chip> = items
            .iter()
            .enumerate()
            .map_while(|(slot, item)| {
                let chip = self.tab_scroll.bounds_for_item(slot)?;
                let tabs = match item {
                    tabs::Item::Tab(_) => 1,
                    tabs::Item::Folded { tabs, .. } | tabs::Item::Helpers { tabs, .. } => tabs.len(),
                };
                Some(strip_cut::Chip { from: f32::from(chip.origin.x) + moved, to: f32::from(chip.origin.x + chip.size.width) + moved, tabs })
            })
            .collect();
        strip_cut::out_of_sight((left, right), &chips, crate::scale::lens(EDGE_FADE))
    }

    /// Brings the chip of the tab at `ix` into view in the strip (the chip that stands for it, if it is folded). A tab the scope leaves out is nowhere in it.
    pub(super) fn scroll_to_tab(&self, ix: usize) {
        // The chips of the pinned tabs are in a row of their own, so the place in the strip is among the others.
        let pinned = self.tabs.iter().take_while(|tab| tab.pinned).count();
        let items = self.strip_items();
        let Some(at) = tabs::slot_of(&items, ix) else {
            return;
        };
        if let Some(slot) = at.checked_sub(pinned) {
            // The last chip is brought in with the room the strip leaves free after it, so that the strip comes to rest on a whole tab (`strip_rest.rs`).
            self.tab_scroll.scroll_to_item(self.strip_target(slot, at + 1 == items.len()));
        }
    }

    /// Folds the tabs of a project into one chip. The tab in front goes to another project's tab first,
    /// the next one on, or else the one before: the keyboard is never in a tab that is folded away.
    /// Whether it was done; when there is no tab of another project to stay at, it says so.
    pub(super) fn fold_project(&mut self, root: &Path, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let of_it = |this: &Self, ix: usize| this.tab_root_at(ix).as_deref() == Some(root);
        if !(0..self.tabs.len()).any(|ix| of_it(self, ix)) {
            return false;
        }
        if self.tabs.iter().enumerate().all(|(ix, _)| of_it(self, ix)) {
            self.say_here(tr!("Nothing to fold it into: all the tabs are of this project").to_string(), true, cx);
            return false;
        }
        if of_it(self, self.active) {
            let after = (self.active + 1..self.tabs.len()).find(|ix| !of_it(self, *ix));
            let before = (0..self.active).rev().find(|ix| !of_it(self, *ix));
            if let Some(ix) = after.or(before) {
                self.select_tab_at(ix, window, cx);
            }
        }
        self.folded.insert(root.to_path_buf());
        self.touch(cx);
        cx.notify();
        true
    }

    /// Puts the tabs of a folded project back in the strip.
    fn unfold_project(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.folded.remove(root) {
            self.touch(cx);
            cx.notify();
        }
    }

    /// Folds the project of the tab in front.
    pub(super) fn fold_front_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.tab_root_at(self.active) {
            Some(root) => {
                self.fold_project(&root, window, cx);
            }
            None => self.say_here(tr!("This tab is not in a project: there is nothing to fold it with").to_string(), true, cx),
        }
    }

    /// The projects that `fold_all_projects` folds: each one that has a tab and is not the project of the tab in front, and is not folded already, in the order the tabs have them. The palette lists
    /// `Fold other projects` only where there is one (`palette_goes_somewhere.rs`).
    pub(super) fn projects_to_fold(&self) -> Vec<PathBuf> {
        let front = self.tab_root_at(self.active);
        let mut others: Vec<PathBuf> = Vec::new();
        for ix in 0..self.tabs.len() {
            let Some(root) = self.tab_root_at(ix) else { continue };
            if Some(&root) != front.as_ref() && !self.folded.contains(&root) && !others.contains(&root) {
                others.push(root);
            }
        }
        others
    }

    /// Folds the tabs of every project but the one the tab in front is of, each into its one chip (`build96`, t4). The project of the tab in
    /// front stays open wherever that tab stands, so the keyboard is never in a tab that is folded away and none has to be moved to; a tab that
    /// is in no project has no chip to be folded into. With no other project to fold it says so.
    pub(super) fn fold_all_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let others = self.projects_to_fold();
        if others.is_empty() {
            self.say_plain_here(tr!("There is no other project to fold").to_string(), cx);
            return;
        }
        for root in others {
            self.fold_project(&root, window, cx);
        }
    }

    /// Every project's tabs back in the strip.
    pub(super) fn unfold_all(&mut self, cx: &mut Context<Self>) {
        if !self.folded.is_empty() {
            self.folded.clear();
            self.touch(cx);
            cx.notify();
        }
    }

    /// The room the tabs have, as the last frame found it: what the strip is, and
    /// the free space after it.
    pub(super) fn strip_room(&self) -> f32 {
        crate::scale::design(self.strip_room_real())
    }

    /// The same room in the window's own points, which is what the gap a folded strip takes back and a chip's room are made of. The strip's box is wider than its place
    /// by the room it clips shadows with, on both sides (`strip_shadow_room_real`): that is not room for a tab, and it is taken out, so that what is laid out reads the
    /// room it read before there was any.
    fn strip_room_real(&self) -> f32 {
        f32::from(self.tab_scroll.bounds().size.width) - 2.0 * self.strip_shadow_room_real() + self.spare.get()
    }

    /// How far the strip's box reaches past its tabs just now (`SHADOW_ROOM`), in design points: while they fit. A strip that scrolls has tabs out of sight at its edge, and the
    /// room would show them there past the fade (and `scroll_to_item` would stand a tab it brings into view in it); a strip with no tab has nothing that casts a shadow.
    /// Whether the tabs fit is read where the strip's own scroll puts it, which does not depend on the room.
    fn shadow_room(&self, no_tabs: bool) -> f32 {
        if no_tabs || self.tab_scroll.max_offset().x > px(tabs::rest::SCROLLS) { 0.0 } else { SHADOW_ROOM }
    }

    /// How far the strip's box reached past its tabs in the frame that was drawn last, in the window's own points: from the box's edge to where the first tab stands. It is
    /// measured and not asked of `shadow_room`, because the box that `bounds` gives is the one of the last frame, and the room it was drawn with is the one that was asked then.
    pub(super) fn strip_shadow_room_real(&self) -> f32 {
        let edge = self.tab_scroll.bounds().origin.x;
        let most = crate::scale::lens(SHADOW_ROOM);
        self.tab_scroll.bounds_for_item(0).map_or(0.0, |first| f32::from(first.origin.x - edge).clamp(0.0, most))
    }

    /// What the list of all tabs takes of the strip's room while it stands, in the window's own points: the gap before it and its width
    /// as it was last drawn (`ALL_TABS_ROOM` at the scale, which is that for one digit, until it has been).
    pub(super) fn chip_room_real(&self) -> f32 {
        match self.chip_width.get() {
            width if width > 0.0 => width + crate::scale::lens(controls::SM),
            _ => crate::scale::lens(tabs::ALL_TABS_ROOM),
        }
    }

    /// The same in design points, which is what the cells of the strip are made in (`tabs::strip_cell_for`).
    fn chip_room(&self) -> f32 {
        crate::scale::design(self.chip_room_real())
    }

    /// What each tab is called (`tab_label`: its whole name and its folder) and what the strip says of it. A tab with no twin says
    /// its name, and that is all. Tabs of one name are told apart by what each is for (the task its agent was asked), else by where
    /// each is, and by that only when it is not the same for them all (`tabs::strip_words`). The Board names a
    /// tab by the title it says here (`tab_titles`), so that one tab has one name wherever it is told.
    pub(super) fn strip_tab_words(&self, agents: &[rail::Agent], cx: &gpui_kit::App) -> (Names, Names) {
        let labels: Names = (0..self.tabs.len()).map(|ix| self.tab_label_held(ix, cx)).collect();
        let tasks: Vec<Option<String>> = (0..self.tabs.len()).map(|ix| self.tab_task(ix, agents)).collect();
        let words = {
            let wordings: Vec<tabs::Wording> = (0..self.tabs.len())
                .map(|ix| tabs::Wording {
                    title: &labels[ix].0,
                    named: tabs::non_empty(self.tabs[ix].name.as_deref()).is_some(),
                    folder: labels[ix].1.as_deref(),
                    task: tasks[ix].as_deref(),
                })
                .collect();
            tabs::strip_words(&wordings)
        };
        (labels, words)
    }

    /// For a script: what the strip says for the tabs that share a name, one line each (the others say their name, which `describe`
    /// has already), and nothing when no two tabs are alike.
    pub(super) fn describe_strip_words(&self, cx: &gpui_kit::App) -> String {
        let (labels, words) = self.strip_tab_words(&self.agents(cx), cx);
        let names: Vec<&str> = labels.iter().map(|(name, _)| name.as_str()).collect();
        let twins = tabs::shared_names(&names);
        words
            .iter()
            .enumerate()
            .filter(|(ix, _)| twins[*ix])
            .map(|(ix, (title, place))| format!("strip tab {ix}: {title}{}\n", place.as_ref().map(|place| format!(" | {place}")).unwrap_or_default()))
            .collect()
    }

    /// What the agent of the tab at `ix` was asked to do, for the strip to tell tabs of one name apart: the agent in the pane in
    /// front first, else the first pane of the tab whose agent has said.
    fn tab_task(&self, ix: usize, agents: &[rail::Agent]) -> Option<String> {
        let tab = self.tabs.get(ix)?;
        let task_of = |id: PaneId| {
            let agent = agents.iter().find(|agent| agent.key == (self.machine.clone(), id))?;
            tabs::non_empty(agent.task.as_deref())
        };
        std::iter::once(tab.focused).chain(self.float.panes(tab)).find_map(task_of).map(str::to_string)
    }

    /// The colour (an index into `mark::TINTS`) of the project each tab is in.
    /// There is none while one project or none is open: a colour that tells
    /// nothing is left out.
    pub(super) fn tab_tints(&self) -> Vec<Option<usize>> {
        let roots: Vec<Option<&Path>> =
            self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
        let mut distinct: Vec<&Path> = roots.iter().flatten().copied().collect();
        distinct.sort();
        distinct.dedup();
        if distinct.len() < 2 {
            return vec![None; roots.len()];
        }
        let tints = tabs::project_tints(&distinct);
        roots.iter().map(|root| root.and_then(|root| tints.get(root).copied())).collect()
    }

    /// The project that the pane in front is in, when it is in one.
    pub(super) fn bar_project(&self) -> Option<Found> {
        self.tabs
            .get(self.active)
            .and_then(|tab| self.panes.get(&tab.focused))
            .and_then(|pane| pane.project.clone())
    }

    /// The project the pane in front is in, in the bar: its name and its branch. The bar draws it only for a pane that is in a project
    /// (`build130_tab_list_one_list`); the word `Projects` is what a caller that asks for it with none would get.
    /// A click on it lists the projects (what ⌘O does), so that the way to
    /// another project is on the screen, and not only under a key.
    fn render_project_chip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let found = self.bar_project();
        let known = found.is_some();
        let root = found.as_ref().map(|found| found.root.clone());
        let locked = root.as_deref().is_some_and(|root| self.is_project_locked(root));
        // The colour the person gave the project is a small mark after its name (`project_colour.rs`).
        let colour = self.project_mark(root.as_deref(), "projects-chip-colour".to_string());
        let (name, branch) = match found {
            Some(found) => (self.config.project_label(&found.root), found.branch),
            None => (tr!("Projects").to_string(), None),
        };
        probe::named(
            controls::chip("projects-chip", name, theme)
                .boxed(design::rhythm::CONTROL)
                .icon(assets::FOLDER)
                .bright(known)
                .max_w(px(240.0))
                .children(colour)
                // A locked project has a small padlock beside its name (`project_lock.rs`), before the branch.
                .when(locked, |chip| {
                    chip.child(probe::named(
                        div().flex_none().child(glyph(assets::LOCK, controls::ICON_SMALL, theme.text_faint)),
                        || "projects-chip-lock".to_string(),
                    ))
                })
                .when_some(branch, |chip, branch| {
                    chip.child(
                        div()
                            .min_w_0()
                            .max_w(px(110.0))
                            .truncate()
                            .text_size(px(11.0))
                            .text_color(theme.text_faint)
                            .child(SharedString::from(branch)),
                    )
                })
                .tooltip(widgets::tip(
                    tr!("Projects"),
                    Some(tr!("Go to another project")),
                    tip_keys("go-to-project", "\u{2318}O"),
                    theme,
                ))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx)))
                // A right click opens the menu of the project the chip names: the one row that locks or unlocks its tabs.
                .when_some(root, |chip, root| {
                    chip.on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_project_menu(root.clone(), event.position, window, cx);
                        }),
                    )
                }),
            || "projects-chip".to_string(),
        )
    }

    /// Height of the top bar: the row of its place (`row_of_the_bar`), or `116pt` when the horizontal thumbnail strip is expanded.
    pub(super) fn bar_height(&self) -> f32 {
        bar::strip_bar_height(!self.vertical() && self.strip_expanded, self.row_of_the_bar())
    }

    /// The row of the bar at the top of this window, which is as tall as what stands in it asks (`design::top_row`): the strip of the tabs along the top has a row taller than its chips
    /// (`strip`: 46, or 40 in the compact look), and a bar with no strip in it (the list of the vertical tabs is beside it) or none at the top (it stands at the foot, `bar_at_foot`, and the top is the
    /// first head's row) is the title row (`title`, 42), which is the list's first row too. A window under 480 points that was asked for the list shows its strip in the bar and keeps the title row, as the bar is laid out without knowing the width.
    pub(super) fn row_of_the_bar(&self) -> f32 {
        if self.vertical() || self.bar_at_foot() { bar_row() } else { strip_row() }
    }

    /// How tall a tab's chip is where the strip of this window stands: the row's one thickness (`design::top_row().strip.capsule`, the capsules' too, along the top and at the foot alike), which in a
    /// strip that floats is the capsule's thickness less the plate's gap at each side (`strip_capsules::plate_in`), so that the chip that lights lies inside the capsule's rim with that gap all round.
    /// Everything else pressed in a row, a button or the project's chip, stays a control's height (`rhythm::CONTROL`) or a disc's in a plate (`rhythm::PLATE_DISC`), and stands on the same centre line as the chips.
    pub(super) fn chip_height(&self) -> f32 {
        if self.strip_in_capsules() {
            return strip_capsules::plate_in(self.capsule_height()).thick;
        }
        design::top_row().strip.capsule
    }
}

/// The picture of the Board button: columns of cards in a frame (the kit embeds only its default set, which has no kanban glyph, so
/// it is drawn in `assets`).
const BOARD_ICON: &str = assets::KANBAN;

/// What the door's tip says under the name of the Board: what waits for the person when something does, or else what the Board is. The number
/// is on the glyph as well.
fn door_line(alerts: Alerts) -> String {
    if alerts.total() == 0 { tr!("Agents by state").to_string() } else { alerts.words() }
}

/// The tip of the door.
fn door_tip(alerts: Alerts, theme: Theme) -> impl Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static {
    let line = door_line(alerts);
    move |window, cx| widgets::tip_with(tr!("Board").to_string(), line.clone(), theme)(window, cx)
}

/// What the strip of tabs lies on, which is the colour its edge fades must end in. The bar paints nothing of its own, so the strip lies on what the window is laid on, which is `header`
/// (`Workspace::header_ground`): the sidebar's tone (`Theme::window_ground`), and the Board's own solid ground while the Board is open on the Glass (fix441). A fade of the ground tone, which in
/// a dark look is a good step darker than the sidebar's, was a dark band at the end of the strip. The Classic look of a window of Windows lays no ground of its own (its backdrop is `caption::under`, the ground
/// tone, or the Mica that shows through), so the ground tone is what lies under the strip there; its Glass lays the window's ground as a Mac's does (build324), and the strip lies on `header`.
fn strip_ground(theme: &Theme, header: Hsla) -> Hsla {
    if crate::caption::windows_window() && !theme.glass { design::fill(theme, Tone::Ground) } else { header }
}

/// The line that stands in the gap before a chip of the strip (`design::tab_divider`): `design::TAB_DIVIDER` high and one point wide, in the middle of the chip's height and of the gap. It is a
/// child of the chip that stands outside its left edge and takes no room, so the gap between two chips stays what `tabs::GAP` makes it.
fn tab_divider(theme: &Theme, chip: f32) -> gpui_kit::Div {
    div()
        .absolute()
        .left(px(-(tabs::GAP + 1.0) / 2.0))
        .top(px((chip - design::TAB_DIVIDER) / 2.0))
        .w(px(1.0))
        .h(px(design::TAB_DIVIDER))
        .bg(design::tab_divider(theme))
}

/// How wide the fade is where the strip of tabs goes on past its edge.
pub(super) const EDGE_FADE: f32 = 28.0;

/// What the chip of all the tabs says under its name when the strip goes on past an end: a line for each end that has tabs out of sight, how many, and no line where all of them are in view.
fn beyond_words((start, end): (strip_cut::Beyond, strip_cut::Beyond)) -> Vec<String> {
    [
        start.told().then(|| tr_n!(start.tabs, "{n} tab out of sight on the left", "{n} tabs out of sight on the left")),
        end.told().then(|| tr_n!(end.tabs, "{n} tab out of sight on the right", "{n} tabs out of sight on the right")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The fade at one end of the strip, from the colour of the bar to nothing: what is beyond the edge goes into the bar and is not cut off. At the end of a capsule (`round`) its outer corners
/// are round too (`Form::Press`, all the way, which the box clamps to half its height), so that its square corners do not stand out of the capsule's round end onto the bar.
fn edge_fade(ground: Hsla, at_start: bool, round: bool) -> gpui_kit::Div {
    let clear = Hsla { a: 0.0, ..ground };
    let (from, to) = if at_start { (ground, clear) } else { (clear, ground) };
    let fade = div().absolute().top_0().bottom_0().w(px(EDGE_FADE)).bg(gpui_kit::linear_gradient(
        90.0,
        gpui_kit::linear_color_stop(from, 0.0),
        gpui_kit::linear_color_stop(to, 1.0),
    ));
    let fade = match (round, at_start) {
        (true, true) => fade.shaped_left(design::Form::Press),
        (true, false) => fade.shaped_right(design::Form::Press),
        (false, _) => fade,
    };
    if at_start { fade.left_0() } else { fade.right_0() }
}

/// Height of the expanded Rex-style horizontal thumbnail gallery strip (`116pt`).
pub const STRIP_EXPANDED_HEIGHT: f32 = 116.0;
/// Width of each live thumbnail card in the expanded horizontal strip (`168pt`).
#[cfg(test)]
pub const STRIP_THUMB_WIDTH: f32 = 168.0;
/// Height of each live thumbnail card in the expanded horizontal strip (`96pt`).
#[cfg(test)]
pub const STRIP_THUMB_HEIGHT: f32 = 96.0;

/// Maximum number of live thumbnail cards computed in the expanded horizontal tab strip per frame.
#[cfg(test)]
pub const MAX_STRIP_THUMB_CARDS: usize = 16;

/// Returns the height of the top bar: `row` at rest (`Workspace::row_of_the_bar`: 46 with the strip in it, 42 without, 40 and 42 in the compact look (`design::top_row`)), `116pt` when expanded.
pub fn strip_bar_height(expanded: bool, row: f32) -> f32 {
    if expanded { STRIP_EXPANDED_HEIGHT } else { row }
}

/// How much of the bar's right end the window's three buttons take (`caption::room`, in design points), given how far a list at the right of the window holds the corner
/// (`edges_right`, nothing without one): a list that stands at the right edge has the buttons over its own head (`side_column` keeps that clear), and the bar ends short
/// of it, so the bar keeps nothing of its own clear there.
pub(super) fn bar_caption_room(edges_right: f32, caption: f32) -> f32 {
    if edges_right > 0.0 { 0.0 } else { caption }
}

/// Builds up to `MAX_STRIP_THUMB_CARDS` (`168x96pt`) live thumbnail cards around `active` for the horizontal tab strip
/// ONLY while `expanded` is true. When `expanded` is false, `build_one` is never invoked (the rule of the window: when closed, nothing runs).
#[cfg(test)]
pub(super) fn build_strip_thumbnail_cards<F>(
    expanded: bool,
    count: usize,
    active: usize,
    mut build_one: F,
) -> Vec<StripThumbCard>
where
    F: FnMut(usize) -> (String, Option<String>, rail::Look, Vec<overview::Art>),
{
    if !expanded || count == 0 {
        return Vec::new();
    }
    let window = count.min(MAX_STRIP_THUMB_CARDS);
    let half = window / 2;
    let start = active.saturating_sub(half).min(count - window);
    let end = start + window;
    (start..end)
        .map(|ix| {
            let (title, branch, look, arts) = build_one(ix);
            StripThumbCard {
                index: ix,
                title,
                branch,
                look,
                active: ix == active,
                width: STRIP_THUMB_WIDTH,
                height: STRIP_THUMB_HEIGHT,
                arts,
            }
        })
        .collect()
}

/// Descriptor for a single live thumbnail card in the expanded horizontal tab strip.
#[cfg(test)]
pub(super) struct StripThumbCard {
    pub index: usize,
    pub title: String,
    pub branch: Option<String>,
    pub look: rail::Look,
    pub active: bool,
    pub width: f32,
    pub height: f32,
    pub arts: Vec<overview::Art>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::AssetSource;

    #[test]
    fn room_receipts_change_only_the_room_total_and_keep_the_focused_identity() {
        use crate::assistant_rooms::{record::RoomId, threads::RoomThreadId};
        let room = |unread, focused| SidebarRoom {
            id: RoomId::fresh().unwrap(), title: String::new(), count: 2, faces: Vec::new(), preview: String::new(),
            age: String::new(), unread, archived: false, threads: Vec::new(), focused,
        };
        let mut rooms = [room(4, None), room(3, Some(RoomThreadId::Main))];
        let before = bot_summary(&rooms, 2);
        assert_eq!((before.unread, before.unseen), (7, 2));
        assert_eq!(before.current.unwrap().id, rooms[1].id);
        rooms[1].unread = 0;
        let after = bot_summary(&rooms, 2);
        assert_eq!((after.unread, after.unseen), (4, 2));
        assert_eq!(after.current.unwrap().id, rooms[1].id);
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn horizontal_room_children_do_not_expand_the_sidebar(cx: &mut gpui_kit::TestAppContext) {
        use crate::assistant_rooms::{record::{Room, RoomId}, store::RoomStore, threads::RoomThreadId};
        use crate::workspace::assistants_tests::{scene, with};
        let id = RoomId::fresh().unwrap();
        let bot = AssistantId::fresh(|_| false).unwrap();
        let room = Room::new(id.clone(), "Design", Room::home_project().clone(), vec![bot]);
        let path = RoomStore::folder(&crate::config::data_dir(), Room::home_project()).join(id.as_str()).with_extension("json");
        let mut store = RoomStore::create(path, room).unwrap();
        let child = RoomThreadId::fresh().unwrap();
        store.create_thread(store.room().revision, child.clone()).unwrap();
        let ((_guard, handle, ws, _clock), _) = scene(cx, "bar-room-children", &[(78968, "outside")]);
        with(cx, handle, &ws, |ws, _, cx| {
            let disclosure = ws.assistants.branches.rooms.clone();
            let room = ws.bar_rooms(cx).into_iter().find(|room| room.id == id).unwrap();
            assert_eq!(room.threads.into_iter().map(|t| t.id).collect::<Vec<_>>(), [RoomThreadId::Main, child]);
            assert_eq!(ws.assistants.branches.rooms, disclosure);
        });
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn threads_share_the_files_button_when_the_dock_opens_and_closes(cx: &mut gpui_kit::TestAppContext) {
        use crate::workspace::asleep_watch_tests::{a_thread, hear, thread_window};
        for ids in [&[19732][..], &[19733, 19734]] {
            let (_guard, handle, ws) = thread_window(cx, ids);
            for &id in ids {
                hear(cx, &ws, id, &a_thread(id));
            }
            for open in [false, true] {
                assert_eq!(cx.update(|cx| ws.read(cx).files.open), open);
                controls::forget_pictures();
                let drawn = popover_kit::spots(cx, handle, "");
                let pictures = controls::pictures_drawn();
                for id in ids {
                    let name = format!("pane-inspector-{id}");
                    assert_eq!(drawn[&name], drawn["files"]);
                    assert!(!pictures.contains_key(&name));
                }
                popover_kit::click(cx, handle, "", "files");
            }
            assert!(!cx.update(|cx| ws.read(cx).files.open));
        }
    }

    #[test]
    fn the_cockpit_buttons_have_their_pictures_in_the_kits_set() {
        let icons = [BOARD_ICON];
        for path in icons {
            let svg = crate::assets::Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not in the kit's set"));
            let svg = std::str::from_utf8(&svg).unwrap();
            assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{path}");
        }
        assert_eq!(BOARD_ICON, assets::KANBAN, "the Board has its own glyph, not the kit's four panels");
        let distinct: HashSet<&str> = icons.into_iter().collect();
        assert_eq!(distinct.len(), icons.len(), "no two of the buttons share a picture");
    }

    #[test]
    fn the_door_says_what_waits_for_the_person_or_else_what_the_board_is() {
        let (none, two, three) = (Alerts::default(), Alerts { asking: 2, review: 0 }, Alerts { asking: 0, review: 3 });
        assert_eq!(door_line(none), "Agents by state");
        assert_eq!(door_line(two), "2 tabs need you");
        assert_eq!(door_line(three), "3 to review");
    }

    #[test]
    fn strip_thumbnails_toggle_computes_live_thumbnails_only_when_expanded_and_bounds_window() {
        let mut expanded = false;
        let mut computed = 0usize;
        let collapsed_cards = build_strip_thumbnail_cards(expanded, 3, 1, |ix| {
            computed += 1;
            (format!("tab-{ix}"), Some("main".to_string()), rail::Look::Idle, Vec::new())
        });
        assert!(collapsed_cards.is_empty());
        assert_eq!(computed, 0, "when strip is collapsed, zero thumbnails may be computed");

        // Toggle strip-thumbnails-toggle state to expanded.
        expanded = true;
        assert_eq!(strip_bar_height(expanded, 46.0), 116.0);

        let expanded_cards = build_strip_thumbnail_cards(expanded, 3, 1, |ix| {
            computed += 1;
            let look = if ix == 1 { rail::Look::Working } else { rail::Look::Idle };
            (
                format!("tab-{}", ix + 1),
                Some("par/r8b_rex_tabs_rail".to_string()),
                look,
                Vec::new(),
            )
        });
        assert_eq!(computed, 3);
        assert_eq!(expanded_cards.len(), 3);
        assert!(!expanded_cards[0].active);
        assert!(expanded_cards[1].active);
        assert_eq!(expanded_cards[1].title, "tab-2");
        assert!(expanded_cards[1].arts.is_empty());
        assert_eq!(expanded_cards[1].look, rail::Look::Working);
        assert_eq!(expanded_cards[1].branch.as_deref(), Some("par/r8b_rex_tabs_rail"));
        assert_eq!((expanded_cards[1].width, expanded_cards[1].height), (168.0, 96.0));

        // With 40 tabs, at most MAX_STRIP_THUMB_CARDS around active are computed.
        computed = 0;
        let bounded = build_strip_thumbnail_cards(expanded, 40, 20, |ix| {
            computed += 1;
            (format!("tab-{ix}"), None, rail::Look::Idle, Vec::new())
        });
        assert_eq!(computed, MAX_STRIP_THUMB_CARDS);
        assert_eq!(bounded.len(), MAX_STRIP_THUMB_CARDS);
        assert!(bounded.iter().any(|card| card.index == 20 && card.active));

        // Collapsing again stops thumbnail computation immediately.
        expanded = false;
        computed = 0;
        let after_collapse = build_strip_thumbnail_cards(expanded, 3, 1, |_| {
            computed += 1;
            (String::new(), None, rail::Look::Idle, Vec::new())
        });
        assert!(after_collapse.is_empty());
        assert_eq!(computed, 0);
    }
}

#[cfg(test)]
#[path = "bar_perf_tests.rs"]
mod perf_tests;


#[cfg(test)]
#[path = "bar_narrow_tests.rs"]
mod narrow_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "bar_bots_tests.rs"]
mod bar_bots_tests;
