//! The sidebar of vertical tabs: every tab of the window as one list on its left, grouped by machine and project, with how
//! its agent is. The model (`crate::sidebar`) says what is in it and in what order; this draws it, and does what its
//! clicks, drags and menu ask.

use super::*;
use crate::sidebar as model;
use model::Row;

// How tall a row is, with the second line and with the title alone, is `scale::row_height` (it follows the density).
/// What a line of facts under the others adds to a row.
const ROW_FACTS: f32 = 15.0;
/// The heading of a project, and the heading of a machine.
const HEADING: f32 = 28.0;
const MACHINE: f32 = 32.0;
/// How big the mark of a tab is, and how much of the column is left clear on each side of the rows (Rex's, from the model).
const FACE: f32 = 22.0;
const SIDE: f32 = model::INSET;
/// How wide the edge is that is taken to make the column wider or narrower.
const EDGE: f32 = 6.0;
/// How often the ages are painted again while the window is in front.
const AGES_EVERY: Duration = Duration::from_secs(60);

/// The menu of a tab, open where it was asked for; or, with no tab, the list of the tabs that were closed lately (a right click on
/// a `+`), which is no tab's and so does not go when a tab does.
pub(super) struct TabMenu {
    tab: Option<u64>,
    /// Where, across the window and down it.
    at: (f32, f32),
    popup: Entity<PopupMenu>,
    _let_go: Subscription,
}

/// What the menu of a tab does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TabDo {
    Rename,
    Mark,
    /// Pin it to the start of the row, or let go of that.
    Pin,
    Unpin,
    Close,
    /// Keep it with the project it is grouped under, or let go of that.
    Keep,
    LetGo,
    CloseOthers,
    CloseAfter,
}

/// What the window keeps of the sidebar.
pub(super) struct SidebarState {
    /// How wide it was made, once its edge was taken.
    pub(super) width: Option<f32>,
    /// Only the tabs with an agent in them are listed, two lines each.
    pub(super) activity: bool,
    /// Its edge is being dragged.
    resizing: bool,
    /// The menu of a tab, while it is open.
    pub(super) menu: Option<TabMenu>,
    /// Where the keyboard was put while the menu was open, to be taken out of it if the menu goes without being closed.
    menu_focus: Option<FocusHandle>,
    scroll: ScrollHandle,
    /// Paints the ages again every little while, as long as the window is in front.
    ages: Option<Task<()>>,
    /// The last time it came or went: how the panes got from where they stood to where they are. It is kept after its
    /// moment is over, so that the animations of it are not made again, and goes with the next one.
    sway: Option<Sway>,
    /// How wide it was laid out in the frame before, which tells that it came or went.
    laid: Option<f32>,
    /// How many times it came or went, to tell the animations of one from those of the one before.
    swayed: u64,
    /// Asks for the last frame of a sway, which no animation would ask for once it is over.
    end: Option<Task<()>>,
    /// Which tabs ask for the user, so that a row lights once as its tab begins to. It is changed while the sidebar is
    /// drawn, which only reads the rest of the window.
    asking: std::cell::RefCell<Asking>,
}

/// Which tabs were asking for the user when the sidebar was last drawn, and since when: a row lights once as its tab begins
/// to ask, and is not lit again for as long as it goes on asking, nor by a frame in which nothing changed.
#[derive(Default)]
pub(super) struct Asking {
    /// Each tab that asks, and when it began; `None` for one that was asking when it was first looked at, which is not news.
    since: std::collections::HashMap<u64, Option<Instant>>,
    /// Whether it was looked at before.
    seen: bool,
}

impl Asking {
    /// Takes the tabs that ask now: the first time only to know them; after that a tab that was not asking and is has
    /// begun, and one that is not asking is forgotten, so that it lights again when it asks again.
    pub(super) fn look(&mut self, asking: &[u64], at: Instant) {
        if !self.seen {
            self.seen = true;
            self.since = asking.iter().map(|tab| (*tab, None)).collect();
            return;
        }
        self.since.retain(|tab, _| asking.contains(tab));
        for tab in asking {
            self.since.entry(*tab).or_insert(Some(at));
        }
    }

    /// How long ago the tab began to ask, if it is one that began since it was first looked at.
    pub(super) fn began(&self, tab: u64, at: Instant) -> Option<Duration> {
        self.since.get(&tab).copied().flatten().map(|since| at.saturating_duration_since(since))
    }
}

/// A sidebar that came or went: the width it had and has now (none is 0), and which time it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sway {
    from: f32,
    to: f32,
    serial: u64,
    since: Instant,
}

/// How far the contents of the sidebar slide as they come or go.
const SLIDE: f32 = 12.0;

/// How far to the right the panes are drawn from where they are laid out, when a sidebar has come or gone and `done` of
/// its time is done: the whole of its width at the start, none at the end. They are laid out at the end from the first
/// frame, so that no terminal is made another size more than once; what eases is where they are drawn.
pub(super) fn sway_offset(from: f32, to: f32, done: f32) -> f32 {
    (from - to) * (1.0 - widgets::settle_in_out(done))
}

/// How clear the contents of the sidebar are, and how far to the left of their place, when `done` of its time is done:
/// they fade and slide a little, in as it comes and out as it goes.
pub(super) fn sidebar_look(coming: bool, done: f32) -> (f32, f32) {
    let way = if coming { done } else { 1.0 - done };
    (widgets::settle(way), -SLIDE * (1.0 - widgets::settle_in_out(way)))
}

impl SidebarState {
    pub(super) fn new(width: Option<f32>, activity: bool) -> Self {
        SidebarState {
            width,
            activity,
            resizing: false,
            menu: None,
            menu_focus: None,
            scroll: ScrollHandle::new(),
            ages: None,
            sway: None,
            laid: None,
            swayed: 0,
            end: None,
            asking: Default::default(),
        }
    }
}

/// What the menu of a tab has, in the order it is shown: the label, the name the probes know it by, and what it does.
/// The picture before a line of the menu of a tab.
fn tab_menu_icon(what: TabDo) -> &'static str {
    match what {
        TabDo::Rename => assets::PENCIL,
        TabDo::Mark => assets::BOT,
        TabDo::Pin | TabDo::Unpin => assets::PIN,
        TabDo::Keep | TabDo::LetGo => assets::FOLDER,
        TabDo::Close | TabDo::CloseOthers | TabDo::CloseAfter => assets::CLOSE,
    }
}

/// How a line of the menu of a tab looks: its picture, and for the line that closes this tab the keys that do the same. No line
/// is in the red of what throws something away: closing a tab is what this menu is for, and a closed tab can be brought back
/// from the list of the closed ones, so the three lines of closing read as the rest of the menu does.
fn tab_menu_look(what: TabDo) -> controls::MenuLook {
    controls::MenuLook {
        icon: Some(tab_menu_icon(what)),
        keys: (what == TabDo::Close).then(|| "\u{21e7}\u{2318}W".into()),
        ..Default::default()
    }
}

/// The lines of the menu of a tab. `pinned` is a tab pinned to the start of the row; `kept` one that is kept with a
/// project (which it can be let go of even when its shell is in none); `in_project` one that has a project to be
/// kept with; `vertical` says which way "after" goes.
fn tab_menu_items(pinned: bool, kept: bool, in_project: bool, vertical: bool) -> Vec<(&'static str, &'static str, TabDo)> {
    let mut items = vec![("Rename Tab", "rename", TabDo::Rename), ("Mark Agent\u{2026}", "mark", TabDo::Mark)];
    items.push(if pinned { ("Unpin Tab", "unpin", TabDo::Unpin) } else { ("Pin Tab", "pin", TabDo::Pin) });
    if kept {
        items.push(("Let Go of Project", "let-go", TabDo::LetGo));
    } else if in_project {
        items.push(("Keep with Project", "keep", TabDo::Keep));
    }
    items.push((if pinned { "Close Pinned Tab\u{2026}" } else { "Close Tab" }, "close", TabDo::Close));
    items.push(("Close Other Tabs", "close-others", TabDo::CloseOthers));
    let after = if vertical { "Close Tabs Below" } else { "Close Tabs to the Right" };
    items.push((after, "close-after", TabDo::CloseAfter));
    items
}

/// What the list of the closed tabs says when there is none to bring back.
const NONE_CLOSED: &str = "No tab was closed lately";

/// A line of the list of the closed tabs: what the tab was called, and under it where it goes back to and how (`tabs::closed_line`).
fn closed_line(title: &str, detail: &str, theme: Theme) -> gpui_kit::Div {
    div()
        .w_full()
        .min_h(px(controls::MENU_ROW))
        .py(px(3.0))
        .flex()
        .flex_col()
        .justify_center()
        .child(div().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(title.to_string())))
        .child(div().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(detail.to_string())))
}

/// How high the row of a tab is: a line, or two when the list is of what the agents do, and the quiet line of what the tab
/// knows of itself makes it one line more.
fn row_height(two: bool, with_facts: bool) -> f32 {
    crate::scale::row_height(if two { crate::scale::Row::TabTwo } else { crate::scale::Row::Tab }) + if with_facts { ROW_FACTS } else { 0.0 }
}

impl Workspace {
    /// How high the row of this tab is in the list now.
    pub(super) fn side_row_height(&self, row: &Row, _cx: &gpui_kit::App) -> f32 {
        let room = super::tab_facts::room_for(self.sidebar.width.map_or(model::WIDTH, model::clamp_width));
        let with_facts = !crate::facts::line(&row.facts, self.config.tab_facts, room).is_empty();
        row_height(self.sidebar.activity, with_facts)
    }

    /// The picture of a tab that was closed a moment ago, as its row was: it narrows to nothing in height and fades, and
    /// the rows under it come up as it goes. It takes no click.
    pub(super) fn side_leaving(&self, ghost: &tab_ops::Leaving) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (height, serial, row) = (ghost.height, ghost.serial, &ghost.row);
        let lit = model::picked(&theme);
        // The row is its full height inside a box that shortens: a border would keep the box from reaching nothing.
        let inside = div()
            .mx(px(SIDE))
            .pl(px(10.0))
            .pr(px(6.0))
            .h(px(height))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.0))
            .rounded(px(model::ROW_RADIUS))
            .border_1()
            .border_color(if row.front { lit.line } else { gpui_kit::transparent_black() })
            .when(row.front, |this| this.bg(lit.fill))
            .child(self.side_face(row))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(row.title.clone())),
                    )
                    .when(self.sidebar.activity, |this| {
                        this.child(
                            div()
                                .truncate()
                                .text_size(px(11.5))
                                .line_height(px(15.0))
                                .text_color(theme.text_dim)
                                .child(SharedString::from(row.second.clone())),
                        )
                    }),
            );
        let outside = div().h(px(height)).flex_none().overflow_hidden().child(inside);
        widgets::eased(true, outside, ("side-leaves", serial), tabs::CLOSING, move |outside: gpui_kit::Div, done| {
            let (left, clear) = tabs::closing_look(done);
            outside.h(px(height * left)).opacity(clear)
        })
    }

    /// Whether the list of the sidebar has the tab in front: it has, unless the eye is on and nothing is going on in that
    /// tab. Only then are the rows looked at, which is what the sidebar does each frame anyway.
    pub(super) fn front_is_listed(&self, cx: &gpui_kit::App) -> bool {
        !self.sidebar.activity
            || self.sidebar_rows(cx).iter().find(|row| row.front).is_none_or(|row| model::is_listed(row, true))
    }

    /// Whether the tabs are asked to be in the sidebar.
    pub(super) fn vertical(&self) -> bool {
        self.config.tabs == crate::config::TabsLayout::Vertical
    }

    /// How wide the sidebar is in a window this wide: nothing where there is none, which is when the tabs are along the
    /// top, and when a panel has the room (a window that is narrow, with either panel open).
    pub(super) fn side_width(&self, window_width: f32) -> f32 {
        if !self.vertical() || !model::drawn(window_width, self.card_shown()) {
            return 0.0;
        }
        let most = (window_width * 0.5).max(model::LEAST);
        model::clamp_width(self.sidebar.width.unwrap_or(model::WIDTH)).min(most)
    }

    /// The places of the tabs as the sidebar lists them, top to bottom, while it is what the window shows of its tabs; none
    /// when they are along the top, or when a panel has the sidebar's room. The keys that go to the next tab, or to the
    /// third, count along this and not along the tabs, which the list has regrouped by project.
    pub(super) fn listed_tabs(&self, window: &Window, cx: &gpui_kit::App) -> Option<Vec<usize>> {
        if self.side_width(f32::from(crate::scale::viewport(window).width)) == 0.0 {
            return None;
        }
        let rows = self.sidebar_rows(cx);
        Some(model::top_to_bottom(&rows, &model::sections(&rows, self.sidebar.activity, &[])))
    }

    /// What the config says of the tabs was changed.
    pub(super) fn tabs_layout_changed(&mut self, _now: crate::config::TabsLayout) {
        self.sidebar.menu = None;
        // The strip comes back where it was left: what room it has is looked at again.
        self.strip_seen = (0.0, 0, false);
        self.strip_settling = true;
    }

    /// Looked at in each frame, with the width the sidebar has in it: whether it came or went since the frame before. If it
    /// did, the bar, the files and the panes slide for a moment from where they were, and are laid out where they end, so
    /// that each terminal is made its new size once. Only a sidebar that comes or goes moves things: the width of one that
    /// is dragged, or of a window that is made another size, goes with the pointer.
    pub(super) fn follow_sidebar(&mut self, width: f32, cx: &mut Context<Self>) {
        let Some(before) = self.sidebar.laid.replace(width) else {
            return;
        };
        if (before > 0.0) == (width > 0.0) || !widgets::moves() {
            return;
        }
        self.sidebar.swayed += 1;
        self.sidebar.sway = Some(Sway { from: before, to: width, serial: self.sidebar.swayed, since: Instant::now() });
        self.sidebar.end = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(widgets::MOTION + Duration::from_millis(40)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
    }

    /// How wide the sidebar was, while it is going: it is drawn for the moment it takes, over where it was.
    pub(super) fn sidebar_leaving(&self) -> Option<f32> {
        let sway = self.sidebar.sway.filter(|_| widgets::moves())?;
        (sway.to == 0.0 && sway.since.elapsed() < widgets::MOTION).then_some(sway.from)
    }

    /// The bar, the files and the panes as one layer, that slides when the sidebar has just come or gone (see
    /// `follow_sidebar`); otherwise they are the window's own children, with nothing round them.
    pub(super) fn slide_layer(&self, root: gpui_kit::Div, layer: Vec<gpui_kit::AnyElement>, viewport: (f32, f32)) -> gpui_kit::Div {
        let Some(sway) = self.sidebar.sway.filter(|_| widgets::moves()) else {
            return root.children(layer);
        };
        let whole = div().absolute().top_0().left_0().w(px(viewport.0)).h(px(viewport.1)).children(layer);
        root.child(widgets::eased(true, whole, ("sidebar-slides", sway.serial), widgets::MOTION, move |whole, done| {
            whole.left(px(sway_offset(sway.from, sway.to, done)))
        }))
    }

    /// The eye was clicked: only what the agents do, or every tab.
    pub(super) fn toggle_activity(&mut self, cx: &mut Context<Self>) {
        self.sidebar.activity = !self.sidebar.activity;
        self.touch(cx);
        cx.notify();
    }

    /// The edge of the sidebar is being taken along: it is as wide as the pointer is from the left of the window.
    pub(super) fn drag_sidebar(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.sidebar.resizing {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.sidebar.resizing = false;
            self.touch(cx);
            cx.notify();
            return;
        }
        self.sidebar.width = Some(model::clamp_width(crate::scale::design(f32::from(event.position.x))));
        cx.notify();
    }

    /// The button went up: the edge is let go.
    pub(super) fn let_go_of_sidebar_edge(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.sidebar.resizing) {
            self.touch(cx);
            cx.notify();
        }
    }

    /// While the window is in front and the tabs are in the sidebar, the ages in it are painted again once a minute. A
    /// window that is away has no timer at all (it paints when it is brought back, and that sets the timer going again),
    /// and a strip has no ages.
    pub(super) fn keep_ages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.vertical() || !window.is_window_active() {
            self.sidebar.ages = None;
            return;
        }
        if self.sidebar.ages.is_some() {
            return;
        }
        self.sidebar.ages = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(AGES_EVERY).await;
                let Ok(go_on) = this.update_in(cx, |this, window, cx| {
                    if !this.vertical() || !window.is_window_active() {
                        this.sidebar.ages = None;
                        return false;
                    }
                    cx.notify();
                    true
                }) else {
                    return;
                };
                if !go_on {
                    return;
                }
            }
        }));
    }

    /// The tabs as the rows of the sidebar: what each says, as the strip knows it.
    pub(super) fn sidebar_rows(&self, cx: &gpui_kit::App) -> Vec<Row> {
        let agents = self.agents(cx);
        self.tabs
            .iter()
            .enumerate()
            .map(|(ix, tab)| {
                let leaves = tab.root.leaves();
                let badges = self.badges(&leaves, &agents);
                let agent_of = |id: PaneId| agents.iter().find(|agent| agent.key == (self.machine.clone(), id));
                let wants = |id: &PaneId| {
                    self.panes.get(id).is_some_and(|pane| pane.attention || pane.seen == Some(Seen::Asking))
                };
                // The pane that speaks for the tab: what asks, then what failed, then what is done, then what works; of two
                // alike an agent's, then the one in front.
                let lead = badges.iter().min_by_key(|badge| {
                    (badge.look.urgency(), agent_of(badge.pane).is_none(), badge.pane != tab.focused)
                });
                let agent = lead.and_then(|badge| agent_of(badge.pane));
                let look = lead.map_or(rail::Look::Idle, |badge| badge.look);
                let (title, folder) = self.tab_label(ix, cx);
                let second = match agent {
                    Some(agent) => {
                        model::second_line(look, agent.message.as_deref(), agent.activity.as_deref(), agent.task.as_deref())
                    }
                    None => folder.clone().unwrap_or_else(|| title.clone()),
                };
                Row {
                    tab: tab.id,
                    place: ix,
                    second,
                    folder: folder.filter(|_| agent.is_none()),
                    face: lead.map_or(widgets::Face::Glyph(assets::PROMPT), |badge| badge.face.clone()),
                    tint: lead.map_or(SHELL_GREY.into(), |badge| badge.tint),
                    look,
                    agents: leaves.iter().filter(|id| agent_of(**id).is_some()).count(),
                    held: agent.map(|agent| agent.for_secs),
                    unread: leaves.iter().any(wants),
                    machine: self.machine.clone(),
                    project: self.tab_group(tab).map(Path::to_path_buf),
                    front: ix == self.active,
                    facts: self.tab_facts(ix, cx),
                    pinned: tab.pinned,
                    title,
                }
            })
            .collect()
    }

    /// The mark of a tab: its colour, with a ring when it works, asks or failed, and a dot when something is news.
    fn side_face(&self, row: &Row) -> gpui_kit::Div {
        let theme = self.theme;
        let ring = match row.look {
            rail::Look::Working => Some(theme.accent),
            rail::Look::Waiting => Some(theme.waiting),
            rail::Look::Error => Some(theme.danger),
            _ => None,
        };
        let is_agent = row.tint.rgb != SHELL_GREY;
        let brand: Hsla = gpui_kit::rgb(row.tint.rgb).into();
        let tile = widgets::disc(FACE, row.tint, row.face.clone(), ring, theme)
            .rounded(px(6.5))
            .when(is_agent && !row.tint.chosen, |d| {
                let base = widgets::quiet_tile(theme);
                d.bg(crate::theme::mix(base, brand, 0.22))
                    .when(ring.is_none(), |d| d.border_1().border_color(brand.opacity(0.42)))
            });
        div()
            .relative()
            .flex_none()
            // A square with round corners, as the marks of Rex are: a tab is a place, and not a person.
            .child(tile)
            .when(row.unread, |this| {
                this.child(
                    div()
                        .absolute()
                        .top(px(-3.0))
                        .right(px(-3.0))
                        .size(px(9.0))
                        .rounded_full()
                        .bg(theme.accent),
                )
            })
    }

    /// One tab: its mark, its title, and under it what the agent does; at the right the "..." button and how long ago.
    fn side_row(&self, row: &Row, two: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (id, ix, picked) = (row.tab, row.place, row.front);
        let group = SharedString::from(format!("side-row-{id}"));
        let field = self.renaming.as_ref().filter(|renaming| renaming.tab == id).map(|renaming| renaming.field.clone());
        let renaming = field.is_some();
        // What the tab says of itself goes under what the row says, as a quiet line, when there is something to say.
        let facts_pieces = if renaming {
            Vec::new()
        } else {
            crate::facts::line(&row.facts, self.config.tab_facts, super::tab_facts::room_for(self.sidebar.width.map_or(model::WIDTH, model::clamp_width)))
        };
        let with_facts = !facts_pieces.is_empty();
        let carried = DraggedTab { id, from: ix, label: SharedString::from(row.title.clone()) };
        let tone = match row.look {
            rail::Look::Waiting => theme.warn,
            rail::Look::Error => theme.danger,
            _ => theme.text_dim,
        };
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
            None => div()
                .flex()
                .items_baseline()
                .gap(px(7.0))
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .child(
                    div()
                        .min_w_0()
                        .flex_shrink(1.0)
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_size(px(13.5))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        // A tab that has an agent in it is what the list is for; a shell is a little further back.
                        .text_color(if picked || row.agents > 0 || row.look != rail::Look::Idle {
                            theme.text
                        } else {
                            theme.text_dim
                        })
                        .child(SharedString::from(row.title.clone())),
                )
                .when(!two, |this| {
                    this.when_some(row.folder.clone(), |this, folder| {
                        this.child(
                            div()
                                .min_w_0()
                                .flex_shrink(2.0)
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_size(px(11.5))
                                .text_color(theme.text_faint)
                                .child(SharedString::from(folder)),
                        )
                    })
                })
                .into_any_element(),
        };
        let more = probe::named(
            div()
                .id(("side-more", id))
                .size(px(22.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .opacity(0.0)
                .when(picked, |this| this.opacity(0.85))
                .group_hover(group.clone(), |style| style.opacity(0.85))
                .hover(|style| style.bg(theme.pill_hover).opacity(1.0))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_tab_menu(id, event.position, window, cx);
                    }),
                )
                .child(glyph(assets::MORE, controls::ICON, theme.text_dim)),
            move || format!("side-more-{ix}"),
        );
        let age = row.held.filter(|_| two).map(model::ago);
        // The title shares a line with the "...", and the second line with the age: each pair is level, and the right edges
        // of the two lines are one.
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .justify_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(div().flex_1().min_w_0().child(title))
                    // A pinned tab says so, where it can be seen without resting on it.
                    .children(row.pinned.then(|| {
                        probe::named(
                            div().flex_none().child(glyph(assets::PIN, 11.0, theme.text_faint)),
                            move || format!("side-pin-{ix}"),
                        )
                    }))
                    .child(more),
            )
            .when(two && !renaming, |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.5))
                                .line_height(px(15.0))
                                .text_color(tone)
                                .child(SharedString::from(row.second.clone())),
                        )
                        // Level with the dots of the button above it, which have a little room round them.
                        .child(
                            div()
                                .flex_none()
                                .mr(px(4.0))
                                .text_size(px(11.0))
                                .line_height(px(15.0))
                                .text_color(theme.text_faint)
                                .child(SharedString::from(age.unwrap_or_default())),
                        ),
                )
            })
            .when(with_facts, |this| this.child(super::tab_facts::facts_line(facts_pieces, theme, 11.0).mr(px(4.0))));
        // A title that is cut says what it is, and how the agent is, when it is rested on; a tab that knows something about
        // itself has a card for that instead, which has all of it.
        let card = (!renaming).then(|| self.facts_card(ix, row.title.clone(), Some(row.second.clone()), cx)).flatten();
        let tip = widgets::tip_with(row.title.clone(), row.second.clone(), theme);
        // The one in front is a faint lift with a hairline round it (Rex's); a press shows what the row is about to be.
        let lit = model::picked(&theme);
        let body = div()
            .id(("side-tab", id))
            .group(group)
            .relative()
            .mx(px(SIDE))
            .pl(px(10.0))
            .pr(px(6.0))
            .h(px(row_height(two, with_facts)))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.0))
            .rounded(px(model::ROW_RADIUS))
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .cursor_pointer()
            .when(picked, |this| this.bg(lit.fill).border_color(lit.line))
            .when(!picked, |this| this.hover(|style| style.bg(theme.pill_hover)).active(|style| style.bg(lit.fill)))
            .when(!renaming, |this| {
                this.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    if event.click_count() >= 2 {
                        this.start_rename(ix, window, cx);
                    } else {
                        this.select_tab_at(ix, window, cx);
                    }
                }))
                .on_drag(carried, move |carried, _, _, cx| cx.new(|_| TabGhost::new(carried.label.clone(), theme)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_tab_menu(id, event.position, window, cx);
                    }),
                )
                // A press of the wheel closes the tab, as it does in a browser.
                .on_mouse_up(
                    MouseButton::Middle,
                    cx.listener(move |this, event: &gpui_kit::MouseUpEvent, window, cx| {
                        cx.stop_propagation();
                        this.request_close_tab_with(ix, event.click_count > 1, window, cx);
                    }),
                )
            })
            // Where a carried tab would land: on this one, taking its project if it is of another.
            .drag_over::<DraggedTab>(move |style, carried, _, _| {
                if carried.from == ix { style } else { style.bg(theme.pill_hover).border_color(theme.accent) }
            })
            .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                cx.stop_propagation();
                this.drop_tab_on(carried.id, ix, cx);
            }))
            // A pane carried here goes into this tab, beside the one that has the keyboard there.
            .drag_over::<DraggedPane>(move |style, _, _, _| style.bg(theme.pill_hover).border_color(theme.accent))
            .on_drop(cx.listener(move |this, carried: &DraggedPane, window, cx| {
                cx.stop_propagation();
                this.drop_pane_on_tab(carried.id, ix, window, cx);
            }))
            .when(layout::keep_zoom(self.tabs[ix].zoomed, &self.tabs[ix].root).is_some(), |this| this.child(self.zoom_dot(ix)))
            .when(!renaming && card.is_none(), |this| this.tooltip(tip))
            .when_some(card, |this, card| this.hoverable_tooltip(card))
            // The row of a tab that has just begun to ask lights once and fades, as a pane does when the bell rings.
            .children(widgets::lit(
                widgets::moves(),
                self.sidebar.asking.borrow().began(id, Instant::now()),
                theme.accent.opacity(0.18),
                10.0,
                ("side-asks", id),
            ))
            .child(self.side_face(row))
            .child(words);
        let body = probe::named(body, move || format!("side-tab-{ix}"));
        let body = probe::named(body, move || format!("drop-tab-{ix}"));
        if widgets::moves() && self.arrived == Some(id) {
            body.with_animation(("side-arrives", id), Animation::new(widgets::FADE), |row, done| {
                row.opacity(widgets::settle(done))
            })
            .into_any_element()
        } else {
            body.into_any_element()
        }
    }

    /// The name of a machine, with its icon: the one that is in front is a heading, and the others are what to click to
    /// go there.
    fn side_machine(&self, ix: usize, first: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (chip, front) = {
            let machines = self.machines.read(cx);
            (machines.chips[ix].clone(), machines.active == ix)
        };
        let name = if chip.is_remote() { chip.name.to_string() } else { model::machine_name(None) };
        let marker = match (chip.status, chip.attention > 0 && !front) {
            (crate::machines::Status::Connecting, _) => Some(theme.accent),
            (crate::machines::Status::Failed | crate::machines::Status::Stuck(_), _) => Some(theme.danger),
            (crate::machines::Status::Reconnecting(_), _) => Some(theme.warn),
            (crate::machines::Status::Ready, true) => Some(theme.waiting),
            _ => None,
        };
        let machines = self.machines.clone();
        probe::named(
            div()
                .id(("side-machine", ix))
                .mx(px(SIDE))
                .mt(px(if first { 2.0 } else { 14.0 }))
                .px(px(10.0))
                .h(px(MACHINE))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(9.0))
                .rounded(px(model::ROW_RADIUS))
                .when(!front, |this| {
                    this.cursor_pointer()
                        .hover(|style| style.bg(theme.pill_hover))
                        .active(|style| style.bg(theme.pill_active))
                        .on_click(move |_: &ClickEvent, _, cx| machines.update(cx, |machines, cx| machines.select(ix, cx)))
                })
                .child(glyph(if chip.is_remote() { assets::SERVER } else { assets::LAPTOP }, controls::ICON, theme.text_dim))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(if front { theme.text } else { theme.text_dim })
                        .child(SharedString::from(name)),
                )
                .children(marker.map(|colour| widgets::dot(colour, 7.0))),
            move || format!("side-machine-{ix}"),
        )
        .into_any_element()
    }

    /// The name of a project over its tabs, small and quiet.
    fn side_heading(name: &str, theme: Theme, at: usize) -> gpui_kit::AnyElement {
        probe::named(
            div()
                .mx(px(SIDE))
                // One more than the rows' 10: their hairline is a point wide, and the name starts where their marks do.
                .px(px(11.0))
                .h(px(HEADING))
                .pt(px(8.0))
                .flex_none()
                .flex()
                .items_center()
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(theme.text_faint)
                .child(div().truncate().child(SharedString::from(name.to_string()))),
            move || format!("side-heading-{at}"),
        )
        .into_any_element()
    }

    /// The sidebar: the eye over a list of the machines and their tabs, and the way to a new tab under it. It takes the
    /// left of the window from top to bottom, so that the traffic lights are on it.
    pub(super) fn render_sidebar(&self, width: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let rows = self.sidebar_rows(cx);
        if widgets::moves() {
            let asking: Vec<u64> = rows.iter().filter(|row| row.look == rail::Look::Waiting).map(|row| row.tab).collect();
            self.sidebar.asking.borrow_mut().look(&asking, Instant::now());
        }
        let activity = self.sidebar.activity;
        let news = model::unread(&rows);
        let (count, front) = {
            let machines = self.machines.read(cx);
            (machines.chips.len(), machines.active)
        };

        let mut list: Vec<gpui_kit::AnyElement> = Vec::new();
        let mut heading = 0;
        for machine in 0..count {
            list.push(self.side_machine(machine, machine == 0, cx));
            if machine != front {
                continue;
            }
            let sections = model::sections(&rows, activity, &[]);
            if sections.is_empty() {
                list.push(
                    div()
                        .mx(px(SIDE))
                        .child(
                            controls::state_block(controls::Phase::Empty, controls::Room::Panel, "No agent is running here", &theme)
                                .icon(assets::BOT)
                                .named("side-empty"),
                        )
                        .into_any_element(),
                );
            }
            for section in &sections {
                for group in &section.groups {
                    if group.headed {
                        list.push(Self::side_heading(&group.name, theme, heading));
                        heading += 1;
                    }
                    // A picture of a tab that was just closed stands where its row was: under the row that was above it.
                    let here = (group.pinned, group.project.clone());
                    let pictures = |above: Option<u64>| -> Vec<gpui_kit::AnyElement> {
                        self.leaving
                            .iter()
                            .filter(|ghost| ghost.group == here && ghost.above == above)
                            .map(|ghost| self.side_leaving(ghost))
                            .collect()
                    };
                    list.extend(pictures(None));
                    for at in &group.rows {
                        list.push(self.side_row(&rows[*at], activity, cx));
                        list.extend(pictures(Some(rows[*at].tab)));
                    }
                }
            }
        }

        let eye = div()
            .relative()
            .flex_none()
            .child(probe::named(
                controls::icon_button("side-eye", assets::EYE, theme)
                    .selected(activity)
                    .tooltip(widgets::tip(
                        if activity { "Every tab" } else { "Only what the agents do" },
                        Some(if activity {
                            "Back to all the tabs, a line each"
                        } else {
                            "List only the tabs with an agent in them, and how each is"
                        }),
                        None,
                        theme,
                    ))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_activity(cx))),
                || "side-eye".to_string(),
            ))
            .when(news > 0, |this| {
                this.child(
                    div()
                        .absolute()
                        .top(px(1.0))
                        .right(px(1.0))
                        .size(px(8.0))
                        .rounded_full()
                        .bg(theme.accent),
                )
            });
        let top = div()
            .relative()
            .h(px(BAR_HEIGHT))
            .flex_none()
            .pl(px(BAR_LEFT))
            .pr(px(12.0))
            .flex()
            .items_center()
            .justify_between()
            // The window has no title bar of its own to drag it by: the empty part of this row does the job.
            .child(div().absolute().top_0().left_0().size_full().on_mouse_down(MouseButton::Left, drag_window))
            // Rex's first row: the button of the sessions at the left and the eye at the right, so that the bar over the
            // panes has neither.
            .child(self.sessions_toggle(cx))
            .child(eye);
        let foot = div().flex_none().h(px(46.0)).px(px(14.0)).flex().items_center().child(probe::named(
            controls::icon_button("new-tab", assets::PLUS, theme)
                .tooltip(widgets::tip("New tab", Some("Right click: the tabs closed lately"), Some("\u{2318}T".to_string()), theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    let cwd = this.current_directory(cx);
                    this.open_tab(cwd, None, window, cx);
                }))
                // The way back for a tab that was closed, with the mouse: the list of them, to pick one from.
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_closed_menu(event.position, window, cx);
                    }),
                )
                // Dropped here, a tab goes to the end.
                .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(controls::hover_fill(&theme)))
                .on_drop(cx.listener(|this, carried: &DraggedTab, _, cx| {
                    let last = this.tabs.len().saturating_sub(1);
                    this.move_tab(carried.id, last, cx);
                }))
                // A pane carried here has a tab of its own.
                .drag_over::<DraggedPane>(move |style, _, _, _| style.bg(controls::hover_fill(&theme)))
                .on_drop(cx.listener(|this, carried: &DraggedPane, window, cx| {
                    this.break_pane_out(carried.id, window, cx);
                })),
            || "new-tab".to_string(),
        ));
        let scrolling = div()
            .id("side-list")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.sidebar.scroll)
            .pb(px(6.0))
            .children(list);
        let edge_group = SharedString::from("side-edge");
        let edge = probe::named(
            div()
                .id("side-edge")
                .group(edge_group.clone())
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .w(px(EDGE))
                .flex()
                .justify_center()
                .cursor_col_resize()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.sidebar.resizing = true;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .w(px(2.0))
                        .h_full()
                        .rounded_full()
                        .bg(gpui_kit::transparent_black())
                        .group_hover(edge_group, |style| style.bg(theme.text_faint.opacity(0.5))),
                ),
            || "side-edge".to_string(),
        );
        let bar = probe::named(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w(px(width))
                .h_full()
                .flex()
                .flex_col()
                .child(top)
                .child(scrolling)
                .child(foot)
                .child(edge),
            || "sidebar".to_string(),
        );
        match self.sidebar.sway.filter(|_| widgets::moves()) {
            Some(sway) => widgets::eased(true, bar, ("sidebar-fades", sway.serial), widgets::MOTION, move |bar, done| {
                let (clear, shift) = sidebar_look(sway.to > 0.0, done);
                bar.opacity(clear).left(px(shift))
            }),
            None => bar.into_any_element(),
        }
    }

    /// The tab in front as the bar says it, at its left, where the strip would have been: its mark, its name, and where it
    /// is; and, where the sidebar was put away for a panel, a way to the other tabs.
    pub(super) fn render_front_tab(&self, with_list: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let rows = self.sidebar_rows(cx);
        let Some(row) = rows.iter().find(|row| row.front) else {
            return div().into_any_element();
        };
        let count = rows.len();
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    // Empty parts of the bar drag the window; so does the name of the tab.
                    .on_mouse_down(MouseButton::Left, drag_window)
                    .child(self.side_face_small(row))
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .items_baseline()
                            .gap(px(8.0))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(
                        div()
                            .min_w_0()
                            .flex_shrink(1.0)
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_size(px(12.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(row.title.clone())),
                    )
                            .when_some(row.folder.clone(), |this, folder| {
                                this.child(
                                    div()
                                        .min_w_0()
                                        .flex_shrink(2.0)
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .text_size(px(11.5))
                                        .text_color(theme.text_faint)
                                        .child(SharedString::from(folder)),
                                )
                            }),
                    ),
            )
            .when(with_list, |this| {
                this.child(probe::named(
                    div()
                        .id("tabs-all")
                        .h(px(tabs::HEIGHT))
                        .px(px(8.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .rounded(px(widgets::RADIUS))
                        .cursor_pointer()
                        .hover(|style| style.bg(theme.pill_hover))
                        .active(|style| style.bg(theme.pill_active))
                        .tooltip(widgets::tip("All tabs", Some("Go to a tab by its name"), None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_tabs(window, cx)))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(theme.text_dim)
                                .child(SharedString::from(count.to_string())),
                        )
                        .child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, theme.text_faint)),
                    || "tabs-all".to_string(),
                ))
            })
            .into_any_element()
    }

    /// The same mark, as small as the discs of the strip.
    pub(super) fn side_face_small(&self, row: &Row) -> gpui_kit::Div {
        let theme = self.theme;
        let ring = match row.look {
            rail::Look::Working => Some(theme.accent),
            rail::Look::Waiting => Some(theme.waiting),
            rail::Look::Error => Some(theme.danger),
            _ => None,
        };
        div().flex_none().child(widgets::disc(tabs::DISC, row.tint, row.face.clone(), ring, theme).rounded(px(5.0)))
    }

    // ---- the menu of a tab -------------------------------------------------

    /// Opens the menu of a tab where it was asked for. The keyboard goes to it, to be given back when it is closed.
    pub(super) fn open_tab_menu(
        &mut self,
        tab: u64,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ix) = self.tabs.iter().position(|candidate| candidate.id == tab) else {
            return;
        };
        let tab_now = &self.tabs[ix];
        let items = tab_menu_items(
            tab_now.pinned,
            tab_now.kept_with.is_some(),
            self.tab_group(tab_now).is_some(),
            self.vertical(),
        );
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(236.0));
            for (label, key, what) in items {
                if what == TabDo::Close {
                    menu = menu.separator();
                }
                let this = this.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        probe::named(controls::menu_line(label, tab_menu_look(what), true, theme), move || format!("tab-menu-{key}"))
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.tab_menu_do(what, tab, window, cx)).ok();
                    }),
                );
            }
            menu
        });
        self.show_tab_menu(Some(tab), at, popup, window, cx);
    }

    /// Opens the list of the tabs that were closed lately where it was asked for (a right click on a `+`, in the strip or in the
    /// sidebar): the same list the palette shows for "Reopen Closed Tab...", the latest first, and a click on a line brings that tab
    /// back. With none it says so, in a line that does nothing: a menu that does not open would look like a click that was lost.
    pub(super) fn open_closed_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let home = crate::procinfo::home();
        let lines: Vec<(String, String)> = self.closed.iter().map(|closed| tabs::closed_line(closed, home.as_deref())).collect();
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(236.0)).max_h(px(340.0)).scrollable(true);
            if lines.is_empty() {
                let none = PopupMenuItem::element(move |_, _| {
                    probe::named(controls::menu_line(NONE_CLOSED, controls::MenuLook::default(), false, theme), || "closed-menu-none".to_string())
                });
                return menu.item(none.disabled(true));
            }
            for (index, (title, detail)) in lines.iter().cloned().enumerate() {
                let this = this.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| probe::named(closed_line(&title, &detail, theme), move || format!("closed-menu-{index}")))
                        .on_click(move |_, window, cx| {
                            this.update(cx, |this, cx| this.closed_menu_do(index, window, cx)).ok();
                        }),
                );
            }
            menu
        });
        self.show_tab_menu(None, at, popup, window, cx);
    }

    /// Puts a menu that was made in the place of the menu of a tab: the keyboard goes to it, to be given back when it is closed, and
    /// no other menu of the window stays open beside it.
    fn show_tab_menu(&mut self, tab: Option<u64>, at: gpui_kit::Point<gpui_kit::Pixels>, popup: Entity<PopupMenu>, window: &mut Window, cx: &mut Context<Self>) {
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_tab_menu(window, cx));
        let focus = popup.focus_handle(cx);
        window.focus(&focus, cx);
        self.sidebar.menu_focus = Some(focus);
        self.sidebar.menu = Some(TabMenu { tab, at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.pane_menu = None;
        self.files_menu = None;
        self.mark_menu = None;
        cx.notify();
    }

    /// A line of the list of the closed tabs was picked: the menu goes, and the tab comes back.
    fn closed_menu_do(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        self.reopen_closed_tab(index, window, cx);
        cx.notify();
    }

    pub(super) fn close_tab_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar.menu.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// Does what was picked in the menu of a tab, and closes the menu.
    fn tab_menu_do(&mut self, what: TabDo, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        let asked_at = self.sidebar.menu.as_ref().map(|menu| menu.at.0);
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        let Some(ix) = self.tabs.iter().position(|candidate| candidate.id == tab) else {
            return;
        };
        match what {
            TabDo::Rename => self.start_rename(ix, window, cx),
            TabDo::Mark => {
                let pane = self.tabs[ix].focused;
                // Beside the list in the sidebar; where the menu itself was asked for in the strip.
                let at = match asked_at {
                    Some(x) if !self.vertical() => crate::scale::design(x),
                    _ => self.side_width(f32::from(crate::scale::viewport(window).width)) + 24.0,
                };
                self.open_mark_menu(pane, at, window, cx);
            }
            TabDo::Pin => self.set_pinned(tab, true, cx),
            TabDo::Unpin => self.set_pinned(tab, false, cx),
            TabDo::Keep => {
                if let Some(root) = self.tab_root_at(ix) {
                    self.set_kept_with(tab, Some(root), cx);
                }
            }
            TabDo::LetGo => self.set_kept_with(tab, None, cx),
            TabDo::Close => self.request_close_tab(ix, window, cx),
            TabDo::CloseOthers => self.close_tabs_but(tab, false, window, cx),
            TabDo::CloseAfter => self.close_tabs_but(tab, true, window, cx),
        }
        cx.notify();
    }

    /// The menu of a tab, open where it was asked for.
    pub(super) fn render_tab_menu(&self, menu: &TabMenu, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let this = cx.entity();
        let away: widgets::MenuDismiss = Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_tab_menu(window, cx));
        });
        controls::popup_layer(if menu.tab.is_some() { "tab-menu" } else { "closed-menu" }, &menu.popup, menu.at, away)
    }

    /// Takes the keyboard out of the menu when it is not there any more, and drops what the tabs that are gone had.
    pub(super) fn keep_sidebar_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar.menu.as_ref().is_some_and(|menu| menu.tab.is_some_and(|id| !self.tabs.iter().any(|tab| tab.id == id))) {
            self.sidebar.menu = None;
        }
        if self.sidebar.menu.is_none() && self.sidebar.menu_focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
            self.focus_current(window, cx);
        }
    }

    // ---- for a scripted run --------------------------------------------------

    /// What the sidebar says, as text: how it is, and each machine with its groups and rows.
    pub(super) fn describe_sidebar(&self, cx: &gpui_kit::App) -> String {
        // A window with the tabs along the top says nothing of it: what it said before is what it says.
        if !self.vertical() {
            return String::new();
        }
        let rows = self.sidebar_rows(cx);
        let mut out = format!(
            "sidebar: {:.0} wide{}, {} unread\n",
            self.sidebar.width.unwrap_or(model::WIDTH),
            if self.sidebar.activity { ", activity" } else { "" },
            model::unread(&rows)
        );
        let machines = self.machines.read(cx);
        for (ix, chip) in machines.chips.iter().enumerate() {
            let front = ix == machines.active;
            let name = if chip.is_remote() { chip.name.to_string() } else { model::machine_name(None) };
            out.push_str(&format!("  machine {name}{}\n", if front { " (front)" } else { "" }));
            if !front {
                continue;
            }
            for section in model::sections(&rows, self.sidebar.activity, &[]) {
                for group in &section.groups {
                    if group.headed {
                        out.push_str(&format!("    heading {}\n", group.name));
                    }
                    for at in &group.rows {
                        let row = &rows[*at];
                        out.push_str(&format!(
                            "      row {} tab {}: {} | {} | {}{}{}{}\n",
                            row.place,
                            row.tab,
                            row.title,
                            row.second,
                            row.look.word(),
                            row.held.map(|secs| format!(" | {}", model::ago(secs))).unwrap_or_default(),
                            if row.unread { " | unread" } else { "" },
                            if row.front { " | picked" } else { "" },
                        ));
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_of_a_tab_offers_the_pin_and_the_project_line_that_fit() {
        let keys = |pinned, kept, in_project| -> Vec<&'static str> {
            tab_menu_items(pinned, kept, in_project, false).into_iter().map(|(_, key, _)| key).collect()
        };
        let tail = ["close", "close-others", "close-after"];
        let with = |head: &[&'static str]| -> Vec<&'static str> { head.iter().chain(tail.iter()).copied().collect() };
        // A tab can be pinned, and kept with the project it is in.
        assert_eq!(keys(false, false, true), with(&["rename", "mark", "pin", "keep"]));
        // Pinned, it can be unpinned; kept with a project, let go of it, even when its shell is in none.
        assert_eq!(keys(true, true, true), with(&["rename", "mark", "unpin", "let-go"]));
        assert_eq!(keys(false, true, false), with(&["rename", "mark", "pin", "let-go"]));
        // No project, nothing to keep it with; the pin is there all the same.
        assert_eq!(keys(false, false, false), with(&["rename", "mark", "pin"]));
        // The words say which way "after" goes, and that closing a pinned tab asks.
        let words = |pinned, vertical| -> Vec<&'static str> {
            tab_menu_items(pinned, false, false, vertical).into_iter().map(|(label, _, _)| label).collect()
        };
        assert_eq!(words(false, true).last(), Some(&"Close Tabs Below"));
        assert_eq!(words(false, false).last(), Some(&"Close Tabs to the Right"));
        assert!(words(true, false).contains(&"Close Pinned Tab\u{2026}"));
        assert!(words(false, false).contains(&"Close Tab"));
    }

    #[test]
    fn no_line_of_the_menu_of_a_tab_is_in_the_red_of_what_throws_something_away() {
        let mut seen = Vec::new();
        for (pinned, kept, in_project, vertical) in (0..16).map(|bits| (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0)) {
            for (label, key, what) in tab_menu_items(pinned, kept, in_project, vertical) {
                let look = tab_menu_look(what);
                assert!(!look.destructive, "{label} is in red");
                assert_eq!(look.icon, Some(tab_menu_icon(what)), "{label}");
                // Only the line that closes this tab says the keys that do the same.
                assert_eq!(look.keys.as_deref(), (what == TabDo::Close).then_some("\u{21e7}\u{2318}W"), "{label}");
                if !seen.contains(&key) {
                    seen.push(key);
                }
            }
        }
        // The three lines of closing are among what was looked at, in the same colours as the others.
        for closing in ["close", "close-others", "close-after"] {
            assert!(seen.contains(&closing), "{closing}");
        }
    }

    #[test]
    fn a_row_lights_when_its_tab_begins_to_ask_and_not_again_while_it_goes_on() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut asking = Asking::default();
        // What was asking when it was first looked at is not news: tab 7 does not light.
        asking.look(&[7], at(0));
        assert_eq!(asking.began(7, at(10)), None);
        // Tab 9 begins to ask: it lights, and says how long ago.
        asking.look(&[7, 9], at(100));
        assert_eq!(asking.began(9, at(150)), Some(Duration::from_millis(50)));
        assert_eq!(asking.began(7, at(150)), None);
        // A frame in which nothing changed does not begin it again.
        asking.look(&[7, 9], at(400));
        asking.look(&[7, 9], at(900));
        assert_eq!(asking.began(9, at(900)), Some(Duration::from_millis(800)));
        // It stops asking, and asks again: that is a new beginning.
        asking.look(&[7], at(1000));
        assert_eq!(asking.began(9, at(1000)), None);
        asking.look(&[7, 9], at(2000));
        assert_eq!(asking.began(9, at(2100)), Some(Duration::from_millis(100)));
        // A tab nobody knows has not begun.
        assert_eq!(asking.began(42, at(2100)), None);
    }

    #[test]
    fn panes_slide_from_where_they_stood_to_where_they_are_laid_out() {
        // A sidebar of 240 comes: the panes were 240 to the left of where they end, and the slide ends with no offset.
        assert_eq!(sway_offset(0.0, 240.0, 0.0), -240.0);
        assert_eq!(sway_offset(0.0, 240.0, 1.0), 0.0);
        // One that goes: the panes were 240 to the right of where they end.
        assert_eq!(sway_offset(240.0, 0.0, 0.0), 240.0);
        assert_eq!(sway_offset(240.0, 0.0, 1.0), 0.0);
        // It never goes back, either way, and is at the middle of it at the middle of the time.
        for (from, to) in [(0.0, 240.0), (240.0, 0.0)] {
            let mut last = f32::MAX;
            for step in 0..=40 {
                let off = sway_offset(from, to, step as f32 / 40.0).abs();
                assert!(off <= last, "{from} to {to} at {step}");
                last = off;
            }
            assert!((sway_offset(from, to, 0.5).abs() - 120.0).abs() < 1e-3);
        }
    }

    #[test]
    fn the_contents_of_a_sidebar_fade_and_slide_twelve_points_in_and_out() {
        assert_eq!(sidebar_look(true, 0.0), (0.0, -12.0));
        assert_eq!(sidebar_look(true, 1.0), (1.0, 0.0));
        // Going is coming turned round.
        assert_eq!(sidebar_look(false, 0.0), (1.0, 0.0));
        assert_eq!(sidebar_look(false, 1.0), (0.0, -12.0));
        for step in 0..=20 {
            let done = step as f32 / 20.0;
            let (clear, shift) = sidebar_look(true, done);
            let (clear_out, shift_out) = sidebar_look(false, 1.0 - done);
            assert!((clear - clear_out).abs() < 1e-5 && (shift - shift_out).abs() < 1e-4, "{done}");
            assert!((0.0..=1.0).contains(&clear) && (-SLIDE..=0.0).contains(&shift), "{done}");
        }
    }
}
