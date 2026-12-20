//! The Sessions list in groups, as the window draws and keeps it: the layout of the rows and the heads over them, the head of a group (its word, how many
//! rows it has, a chevron that folds it and, where it has one, the button of its menu), the lines of the funnel that choose the way and the order, and the
//! words the harness says of it. What goes into a group and in which order is plain data (`session_groups`).
//!
//! The groups that a person makes himself live here too, where the window meets them: the line of a row's menu that makes one or moves the session into one,
//! the head's menu (Rename, Ungroup all, Move up and down), the name typed in the head, and a row let go over a head.

use super::session_drop::DraggedSession;
use super::session_groups::{self, Entry, GroupBy, Input, Kind, Layout, Mine, Phase, Row, Section, Where};
use super::session_marks::{Edit, GroupEdit, Standing};
use super::session_rows::{SessionDo, SessionMenu, SessionsCache, filter_line, funnel_caption, list_rest_shown, rest_shown};
use super::*;
use crate::design::Lit;

/// The word that the harness puts before the name of the group a session is in, in the line it says of the session: a word for the scripts, not one of the window.
pub(super) const DUMP_GROUP: &str = "group";
/// What a new group is called until the person types its name.
const NEW_GROUP: &str = tr_const!("New group");
/// The most groups that a row's menu offers a move to by name: the rest are reached by dragging the row onto the head.
const MOVE_LINES: usize = 8;

impl Card {
    /// Where a session ran, with its project and the kind of its folder read from the disk: read once for each folder and kept, for a row is drawn at every
    /// frame and only the ways `Project` and `Environment` ask.
    pub(super) fn place_of(&self, cwd: &Path, home: Option<&Path>) -> Where {
        if let Some(known) = self.places.borrow().get(cwd) {
            return known.clone();
        }
        let place = session_groups::place_of(cwd, home);
        let mut memo = self.places.borrow_mut();
        // A person's folders are a few dozen; a memo that grew past this has seen more folders than a list shows.
        if memo.len() >= 512 {
            memo.clear();
        }
        memo.insert(cwd.to_path_buf(), place.clone());
        place
    }
}

/// What the menu of the head of a group does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GroupDo {
    /// The group stands one place higher among its kind.
    Up,
    /// The group stands one place lower.
    Down,
    /// The person's group is called something else: its name is typed in the head.
    Rename,
    /// The person's group goes, and the sessions in it are in none.
    Ungroup,
}

impl GroupDo {
    fn word(self) -> &'static str {
        match self {
            Self::Up => tr_const!("Move up"),
            Self::Down => tr_const!("Move down"),
            Self::Rename => tr_const!("Rename\u{2026}"),
            Self::Ungroup => tr_const!("Ungroup all"),
        }
    }

    /// The picture of the line: a step up or down, the pencil that renames, and the minus of what takes the group away (`MoveOut`'s, in the menu of a session).
    fn icon(self) -> &'static str {
        match self {
            Self::Up => assets::CHEVRON_UP,
            Self::Down => assets::CHEVRON_DOWN,
            Self::Rename => assets::PENCIL,
            Self::Ungroup => assets::MINUS,
        }
    }

    /// What the probes call the line.
    fn key(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Rename => "rename",
            Self::Ungroup => "ungroup",
        }
    }

    fn step(self) -> isize {
        match self {
            Self::Up => -1,
            Self::Down => 1,
            Self::Rename | Self::Ungroup => 0,
        }
    }

    /// The lines of the menu of a head of this kind, top to bottom.
    fn lines_of(kind: Kind) -> &'static [GroupDo] {
        match kind {
            Kind::Mine => &[Self::Rename, Self::Up, Self::Down, Self::Ungroup],
            _ => &[Self::Up, Self::Down],
        }
    }
}

/// The id of a group of the person's own, from the id of its section in the layout.
fn mine_id(section: &str) -> Option<&str> {
    section.strip_prefix("mine:")
}

impl Workspace {
    /// How many of the others (not pinned, and in no group of the person's) the cut of the list leaves out: what `More sessions` counts.
    pub(super) fn hidden_rest(&self, cached: &SessionsCache) -> usize {
        self.earlier_layout(cached).hidden
    }

    /// What the list draws: the rows that are listed, in the order they are drawn, and the heads over them when the card is in groups. The past rows of the list of tabs are one run
    /// whatever the card's groups say (`sessions_are_rows`). The keys walk exactly these rows (`shown_earlier_rows`), so a folded group has no row to walk to.
    pub(super) fn earlier_layout(&self, cached: &SessionsCache) -> Layout {
        let card = &self.files.card;
        let (arranged, items) = (&cached.arranged, &cached.items);
        let view = &card.groups;
        // The past rows of the list of tabs list the first three of a project and all of them once its `More (N)` was pressed, each project by itself (`list_rest_shown`); the card of the strip lists a batch more with each press.
        let most = if self.sessions_are_rows() {
            list_rest_shown(self.sidebar.past_open.contains(&cached.root), &cached.filter, arranged.rest.len())
        } else {
            rest_shown(card.more, &cached.filter, arranged.rest.len())
        };
        let mine: Vec<Mine> = card.marks.groups().iter().map(|group| Mine { id: group.id.clone(), name: group.name.clone() }).collect();
        if (view.by == GroupBy::Off && mine.is_empty()) || self.sessions_are_rows() {
            // A list that is not in groups is the pinned rows and the first of the others, and needs nothing of what a row is.
            let rows: Vec<usize> = arranged.pinned.iter().chain(&arranged.rest[..most]).copied().collect();
            return Layout { entries: rows.iter().map(|&at| Entry::Row(at)).collect(), rows, hidden: arranged.rest.len() - most, sections: Vec::new() };
        }
        let home = crate::procinfo::home();
        let now = sessions::wall_now();
        let mine_of = |at: usize| card.marks.group_of(&items[at].key).map(|group| group.id.clone());
        // What a row is grouped under is read only for the rows that are listed: the ones the cut leaves out are counted and nothing more, but for the group of the
        // person's own, which lists its sessions whatever the cut says.
        let row = |&at: &usize| -> Row {
            let item = &items[at];
            let phase = match card.marks.standing(&item.key, item.at) {
                Standing::Archived => Phase::Archived,
                Standing::Back => Phase::Back,
                Standing::Listed => Phase::Earlier,
            };
            let place = if view.by.reads_places() {
                // What the head of a group of a project says is the name that the file gives the project (`Config::project_label`), put over the one that the memo of the card keeps for the
                // folder, so that a name that was just changed in Settings is the one drawn. The group of a folder says the folder's own name. Where the folder was made for one assistant alone,
                // both say what the assistant is called now (`folder_label`, `home_name_of`), put over the memo in the same way: the memo is kept by the folder, and a rename leaves the folder as it was.
                let mut place = card.place_of(&item.cwd, home.as_deref());
                place.project_name = self.folder_label(Path::new(&place.project));
                place
            } else {
                session_groups::folder_of_named(&item.cwd, self.home_name_of(&item.cwd))
            };
            Row { at, updated: item.at, agent: item.agent.clone(), phase, place, mine: mine_of(at) }
        };
        let pinned: Vec<Row> = arranged.pinned.iter().map(row).collect();
        let rest: Vec<Row> =
            arranged.rest.iter().enumerate().map(|(place, at)| if place < most { row(at) } else { Row { at: *at, mine: mine_of(*at), ..Row::default() } }).collect();
        let narrowed = cached.filter.narrows();
        let mut layout = session_groups::layout(&Input { pinned: &pinned, rest: &rest, most, view, now, offset: sessions::utc_offset(now), mine: &mine, narrowed });
        // Two heads of one name say where each folder is.
        session_groups::told_apart(view.by, &mut layout.sections, home.as_deref());
        layout
    }

    /// Whether the head of this group has a menu: the groups of the person's own always have one, and the groups of the way while their order is the person's.
    fn group_has_menu(&self, section: &Section) -> bool {
        section.kind == Kind::Mine || (section.kind == Kind::Auto && self.files.card.groups.by_hand)
    }

    /// The head over a group: its word, how many rows are under it, a chevron that says whether it is folded, and, where it has one, the button of its menu. A press on
    /// the head folds the group or opens it again. A group of the person's own shows the field its name is typed in while it is being renamed, and a row let go over
    /// it (or over `Ungrouped`, which takes it out of its group) is put in it.
    pub(super) fn group_head(&self, place: usize, section: &Section, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let folded = self.files.card.groups.folded.contains(&section.id);
        let menu_open = self.files.card.has_menu();
        let (fold_id, menu_id, kind) = (section.id.clone(), section.id.clone(), section.kind);
        let typing = mine_id(&section.id).and_then(|id| self.naming_field(&NameFor::Group(id.to_string()), cx));
        let naming = typing.is_some();
        let drop_into: Option<Option<String>> = match kind {
            Kind::Mine => Some(mine_id(&section.id).map(str::to_string)),
            Kind::Rest => Some(None),
            _ => None,
        };
        let chevron = glyph(if folded { assets::CHEVRON_RIGHT } else { assets::CHEVRON_DOWN }, controls::ICON_SMALL, theme.text_faint);
        let label = match typing {
            Some(field) => field,
            None => div().min_w_0().truncate().child(SharedString::from(section.label.clone())).into_any_element(),
        };
        let head = div()
            .id(("session-group-head", place))
            .w_full()
            .flex_none()
            .h(px(session_groups::HEAD_HEIGHT))
            .px(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::XS))
            .lit(&theme, Lit::Row)
            .text_size(px(12.0))
            .line_height(px(16.0))
            .font_weight(crate::theme::medium())
            .text_color(theme.text_dim)
            .child(label)
            .child(probe::named(div().flex_none().text_color(theme.text_faint).child(section.rows.len().to_string()), move || format!("session-group-count-{place}")))
            .child(chevron)
            .child(div().flex_1())
            .when(self.group_has_menu(section) && !naming, |head| {
                head.child(probe::named(
                    controls::icon_button(("session-group-menu", place), assets::MORE, theme)
                        .lifted()
                        .opens_list(menu_open)
                        .when(!menu_open, |button| button.tip(tr!("More"), None))
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            // The head folds its group on a press too: a press on the button is the button's alone.
                            cx.stop_propagation();
                            this.open_group_menu(menu_id.clone(), kind, event.position(), window, cx);
                        })),
                    move || format!("session-group-menu-{place}"),
                ))
            })
            // While the name is typed a press is the field's: it does not fold the group.
            .when(!naming, |head| head.cursor_pointer().on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_group(&fold_id, cx))))
            .when_some(drop_into, |head, into| {
                head.drag_over::<DraggedSession>(move |style, _, _, _| style.bg(design::drop_wash(&theme, design::DROP_BOX_WASH))).on_drop(cx.listener(
                    move |this, carried: &DraggedSession, _, cx| {
                        cx.stop_propagation();
                        this.drop_session_on_group(carried, into.clone(), cx);
                    },
                ))
            });
        probe::named(head, move || format!("session-group-head-{place}")).into_any_element()
    }

    /// Folds a group to its head, or opens it again. What is folded is kept with the layout.
    pub(super) fn toggle_group(&mut self, id: &str, cx: &mut Context<Self>) {
        self.files.card.groups.toggle_fold(id);
        self.touch(cx);
        cx.notify();
    }

    /// Puts the list in groups of this way, or back in one run (`GroupBy::Off`). The way is kept with the layout.
    pub(super) fn set_group_by(&mut self, way: GroupBy, cx: &mut Context<Self>) {
        let card = &mut self.files.card;
        if card.groups.by != way {
            card.groups.by = way;
            card.session_pick = 0;
            self.touch(cx);
        }
        cx.notify();
    }

    /// Orders the groups by what was written to last (`false`) or in the order the person gave them (`true`).
    pub(super) fn set_group_order(&mut self, by_hand: bool, cx: &mut Context<Self>) {
        if self.files.card.groups.by_hand != by_hand {
            self.files.card.groups.by_hand = by_hand;
            self.touch(cx);
        }
        cx.notify();
    }

    /// Opens the menu of the head of a group where it was asked for.
    pub(super) fn open_group_menu(&mut self, id: String, kind: Kind, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(176.0));
            for &what in GroupDo::lines_of(kind) {
                // What takes a group away stands apart from what only puts it somewhere else.
                if what == GroupDo::Ungroup {
                    menu = menu.separator();
                }
                let (this, id) = (this.clone(), id.clone());
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        probe::named(controls::menu_line(tr!(what.word()), controls::MenuLook { icon: Some(what.icon()), ..Default::default() }, true, theme), move || format!("session-group-do-{}", what.key()))
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.group_do(what, &id, window, cx)).ok();
                    }),
                );
            }
            menu
        });
        self.remember_menu_return_focus(window, cx);
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_session_menu(window, cx));
        let focus = popup.focus_handle(cx);
        // When the press is over: the panel takes the keyboard on a press that is on it, and the menu is to have it, for Esc and the arrows.
        Self::focus_popup_menu_first_item(&focus, window, cx);
        let card = &mut self.files.card;
        card.menu_focus = Some(focus);
        card.menu = Some(SessionMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.files_menu = None;
        cx.notify();
    }

    /// Does what was picked in the menu of a head, and closes the menu.
    fn group_do(&mut self, what: GroupDo, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.menu = None;
        self.focus_current(window, cx);
        match (what, mine_id(id)) {
            (GroupDo::Up | GroupDo::Down, Some(own)) => self.mark_all(vec![GroupEdit::Move { id: own.to_string(), step: what.step() }], Vec::new(), cx),
            (GroupDo::Up | GroupDo::Down, None) => self.move_group(id, what.step(), cx),
            (GroupDo::Rename, Some(own)) => {
                let current = self.files.card.marks.groups().iter().find(|group| group.id == own).map(|group| group.name.clone()).unwrap_or_default();
                self.start_naming(NameFor::Group(own.to_string()), &current, window, cx);
            }
            (GroupDo::Ungroup, Some(own)) => self.mark_all(vec![GroupEdit::Remove { id: own.to_string() }], Vec::new(), cx),
            (GroupDo::Rename | GroupDo::Ungroup, None) => {}
        }
        cx.notify();
    }

    /// Moves the group of the way one place up or down among the groups as the list has them now, and keeps that order.
    fn move_group(&mut self, id: &str, step: isize, cx: &mut Context<Self>) {
        let Some(root) = self.sessions_root() else { return };
        let Some(cached) = self.cached_sessions(&root, cx) else { return };
        let shown: Vec<String> = self.earlier_layout(&cached).sections.iter().filter(|section| section.kind == Kind::Auto).map(|section| section.id.clone()).collect();
        if self.files.card.groups.move_group(&shown, id, step) {
            self.touch(cx);
        }
    }

    // ---- the groups that a person makes -----------------------------------------------------------------------------------

    /// The lines of a session's menu that put it in a group of the person's own: `Move to` each group it is not in (the first few), a new group, and out of its group
    /// where it is in one. A line is named by the place of its group among them (`move-0`), the new group `move-new` and the way out `move-out`.
    pub(super) fn session_group_lines(&self, key: &str) -> Vec<(String, String, SessionDo)> {
        let marks = &self.files.card.marks;
        let current = marks.group_of(key).map(|group| group.id.as_str());
        let mut lines: Vec<(String, String, SessionDo)> = marks
            .groups()
            .iter()
            .enumerate()
            .take(MOVE_LINES)
            .filter(|(_, group)| Some(group.id.as_str()) != current)
            .map(|(n, group)| (tr_f!("Move to {name}", name = group.name), format!("move-{n}"), SessionDo::Move(n)))
            .collect();
        if !marks.groups_full() {
            lines.push((tr!("Move to new group\u{2026}").to_string(), "move-new".to_string(), SessionDo::MoveNew));
        }
        if current.is_some() {
            lines.push((tr!("Remove from group").to_string(), "move-out".to_string(), SessionDo::MoveOut));
        }
        lines
    }

    /// Puts the session in the group that stands at this place among the person's groups (the place the menu line was made for).
    pub(super) fn move_session_to_group(&mut self, key: &str, n: usize, cx: &mut Context<Self>) {
        if let Some(id) = self.files.card.marks.groups().get(n).map(|group| group.id.clone()) {
            self.mark_session(key, Edit::Group(Some(id)), cx);
        }
    }

    /// Makes a group with the session in it, called `New group` until the person types what it is called: the name is typed where the head of the group is.
    pub(super) fn move_session_to_new_group(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.new_group_id();
        let name = tr!(NEW_GROUP).to_string();
        self.mark_all(vec![GroupEdit::Make { id: id.clone(), name: name.clone() }], vec![(key.to_string(), Edit::Group(Some(id.clone())))], cx);
        // A group that was not made (there are as many as there can be) has nothing to name.
        if self.files.card.marks.groups().iter().any(|group| group.id == id) {
            self.start_naming(NameFor::Group(id), &name, window, cx);
        }
    }

    /// What a group made now is kept under: its moment, and a number after it where another was made in the same millisecond.
    fn new_group_id(&self) -> String {
        let marks = &self.files.card.marks;
        let base = format!("g{:x}", session_marks::now_ms());
        let mut id = base.clone();
        let mut again = 0;
        while marks.groups().iter().any(|group| group.id == id) {
            again += 1;
            id = format!("{base}-{again}");
        }
        id
    }

    /// The name that was typed in the head of a group: it is the group's name when there is something in it.
    pub(super) fn rename_group(&mut self, id: &str, typed: &str, cx: &mut Context<Self>) {
        self.mark_all(vec![GroupEdit::Rename { id: id.to_string(), name: typed.to_string() }], Vec::new(), cx);
    }

    /// A row let go over the head of a group of the person's: the session is in it. Over `Ungrouped` (`group` is none) it is in none.
    fn drop_session_on_group(&mut self, carried: &DraggedSession, group: Option<String>, cx: &mut Context<Self>) {
        self.files.card.carrying_session = false;
        self.files.card.session_over = None;
        self.mark_session(&carried.key(), Edit::Group(group), cx);
    }

    /// What the harness says of the groups: the way, and a line for each group with how many rows it has and whether it is folded.
    pub(super) fn describe_groups(&self, out: &mut String, layout: &Layout) {
        let view = &self.files.card.groups;
        if view.by != GroupBy::Off {
            out.push_str(&format!("sessions grouped: {}{}\n", view.by.key(), if view.by_hand { ", by hand" } else { "" }));
        }
        for (place, section) in layout.sections.iter().enumerate() {
            let state = if view.folded.contains(&section.id) { "folded" } else { "open" };
            out.push_str(&format!("sessions group {place}: {} \"{}\" {} rows, {state}\n", section.id, section.label, section.rows.len()));
        }
    }
}

/// The lines that the funnel's menu has for groups: the small word `Group by` and a line for each way, and, where the list is in groups, the small word
/// `Order groups by` with its two lines. They stand apart under the lines that narrow the list (`apart` says there are some). A press on a line chooses it and closes the menu.
pub(super) fn group_funnel(mut menu: PopupMenu, this: gpui_kit::WeakEntity<Workspace>, theme: Theme, by: GroupBy, by_hand: bool, apart: bool) -> PopupMenu {
    if apart {
        menu = menu.separator();
    }
    menu = menu.item(crate::controls::menu_item(move |_, _| probe::named(funnel_caption(tr!("Group by"), theme), || "sessions-funnel-group".to_string())).disabled(true));
    for way in GroupBy::WAYS {
        let this = this.clone();
        menu = menu.item(
            crate::controls::menu_item(move |_, _| probe::named(filter_line(tr!(way.label()), 0, by == way, theme), move || format!("session-group-by-{}", way.key()))).on_click(
                move |_, window, cx| {
                    this.update(cx, |this, cx| {
                        this.files.card.menu = None;
                        this.focus_current(window, cx);
                        this.set_group_by(way, cx);
                    })
                    .ok();
                },
            ),
        );
    }
    if by == GroupBy::Off {
        return menu;
    }
    menu = menu.item(crate::controls::menu_item(move |_, _| probe::named(funnel_caption(tr!("Order groups by"), theme), || "sessions-funnel-order".to_string())).disabled(true));
    for (hand, word, name) in [(false, tr!("Updated"), "session-group-order-updated"), (true, tr!("By hand"), "session-group-order-hand")] {
        let this = this.clone();
        menu = menu.item(
            crate::controls::menu_item(move |_, _| probe::named(filter_line(word, 0, by_hand == hand, theme), move || name.to_string())).on_click(move |_, window, cx| {
                this.update(cx, |this, cx| {
                    this.files.card.menu = None;
                    this.focus_current(window, cx);
                    this.set_group_order(hand, cx);
                })
                .ok();
            }),
        );
    }
    menu
}

/// How many rows are drawn among the first `upto` entries of a layout: where the row numbers of a window of entries begin.
pub(super) fn rows_before(entries: &[Entry], upto: usize) -> usize {
    entries[..upto.min(entries.len())].iter().filter(|entry| matches!(entry, Entry::Row(_))).count()
}
