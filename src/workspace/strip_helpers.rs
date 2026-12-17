//! The helpers of a Manager in the horizontal strip (`design38_helpers_fold`, plan T3, b1693). A strip is a row of chips and cannot nest, as the vertical list does (`nest_rows.rs`), so a
//! Manager whose helpers have tabs of its own is ONE group of chips: its own tab first, then the helpers that need a look (a smaller pill each, `strip_capsules::helper_pill`), then ONE chip at the end
//! that stands for the helpers that are folded away and opens a list of all of them. The group lies on one quiet plate (`strip_moves.rs`) and has no line inside it, so a helper is never taken for a
//! peer of its Manager's neighbours. The chip says only how many are folded (`+3`) and has no number for the ones that ask: those stand in the group as tabs of their own, so saying them twice was
//! the fault of the old chip (`strip_nest.rs` tells which stay; `tabs::family_runs`). A group with nothing folded has no chip unless the person opened the line, and then the chip is how it is
//! folded again. The fold is the list's and the Sessions panel's own memory (`family_open`): a press on the line of the list that folds or opens is seen in all three places.
//!
//! The window works out the nests once for a frame (`refresh_strip_nests`, before the strip is asked what it shows) and keeps them by the number of the tab, so that what the keys and the
//! notices ask (`tab_folded`) and what the strip draws (`strip_items`) are told by one answer without a window to ask.

use super::tab_words::state_word;
use super::*;
use crate::design::Tone;
use crate::strip_nest::{self, Nest};
use std::cell::Cell;
use std::rc::Rc;

/// The layer the list of helpers is drawn in, which is also its probe name (the one place that keeps a menu of the bar: `show_tab_menu`).
pub(super) const LAYER: &str = "strip-helpers-menu";
/// What the chip is besides its words: the room round them (`CAPSULE_ROOM` at each end), the gap and the chevron (`controls::chip`).
const CHIP_BESIDES: f32 = 2.0 * controls::CAPSULE_ROOM + controls::XS + controls::ICON_SMALL;
/// The list is never taller than this: more helpers than fit scroll. It is as wide as its widest line and no wider (his A1176c: 265 points for two lines).
const MENU_MOST: f32 = 424.0;
/// The room of the mark in a line of the list, which is the room of the picture in a line of every menu (`controls::menu_line`): the dot of a helper and the tick of the line that shows the quiet ones
/// stand in it, so the names and the words of that line begin at one place.
const MARK_ROOM: f32 = controls::ICON;
/// The most that the name of a helper is wide in the list: a longer one is let go by an ellipsis. The list is as wide as its longest line, and a name that was let run on made the list as wide as a
/// menu may be (500) or, past that, pushed the word of its line out of the row (the longest line stood a little beyond the others).
const NAME_MOST: f32 = 280.0;
/// How big the dot of a helper is in the list: the dot of a row of Cursor's list of agents (6 by 6, `components.tsv` rows 975 to 979), in the colour of how the helper stands.
const LINE_DOT: f32 = 6.0;

/// What a line of the list does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HelpersDo {
    /// Bring the helper's tab to the front.
    Go(u64),
    /// Fold the helpers that are quiet away from the strip, or show them all again.
    Fold,
}

/// What the chip says: how many helpers are folded behind it as `+3`, and no words when none are (the person opened the line, and the chip is the way to fold it again: a chevron alone).
fn chip_words(folded: usize) -> String {
    if folded == 0 { String::new() } else { format!("+{folded}") }
}

/// What the chip says, as one key. A chip that was drawn with this key has the width it was measured at (`StripMoves::chip_drawn`).
fn chip_key(folded: usize) -> String {
    chip_words(folded)
}

/// How much of the strip's room the chip that stands for `folded` helpers takes with the gap before it and the room that its group keeps past it: its words as wide as they are. A guess, for the first
/// frame and the one after the words change (a chip that was drawn is told by its width, `Workspace::helper_chips_room`): it is a point or two over the width of figures and under that of longer
/// ones, and the tabs share what is left, with the strip laid out by the room it really has.
fn chip_room(folded: usize) -> f32 {
    let words = unicode_width::UnicodeWidthStr::width(chip_words(folded).as_str()) as f32;
    words * 6.8 + CHIP_BESIDES - if folded == 0 { controls::XS } else { 0.0 } + strip_capsules::PLATE_GAP + tabs::GAP
}

/// A line of the list in the recipe of a line of a menu (`controls::menu_line`): `MENU_ROW` tall, the room of a picture first (`mark`; with none the room stays empty, so the words stand where they do
/// with one), then what the caller puts after it, in the gap and the size of a menu's words. The list of a family's helpers is made of lines of every other menu and not of a drawing of its own
/// (his A1176c: the list should read like the rows of a list).
fn list_line(mark: Option<gpui_kit::AnyElement>, ink: gpui_kit::Hsla) -> gpui_kit::Div {
    div()
        .w_full()
        .h(px(controls::MENU_ROW))
        .flex()
        .items_center()
        .gap(px(controls::SM))
        .text_size(px(12.5))
        .text_color(ink)
        .child(div().flex_none().w(px(MARK_ROOM)).flex().items_center().justify_center().children(mark))
}

/// The one word at the end of a helper's line: what its tab says of how it stands (`state_word`: `Working`, `Needs you`, `Failed`, `Limit`, `Done` for what finished and was not seen), and, for a
/// helper that has no such state, the word of the five that the rail, the Board and the Sessions panel say (`Look::word`): `Done` for one that finished and was seen, `Failed` for a failure that was
/// seen, `Idle` for one that has said nothing. Every helper has a word: a line with a dot and a name and nothing more (his A1176c) said nothing of whether the helper was quiet.
pub(super) fn helper_word(status: Option<mark::Status>, look: rail::Look) -> &'static str {
    match status {
        Some(status) => state_word(status),
        None => tr!(look.word()),
    }
}

/// One line of the list of helpers: whose tab it is, how it stands and the mark for that.
struct HelperLine {
    /// Where its tab is, which the probe of the line is named by (as the chip of a tab is).
    ix: usize,
    tab: u64,
    name: String,
    status: Option<mark::Status>,
    look: rail::Look,
}

impl Workspace {
    /// Works out which Managers have helpers with tabs in the strip, and which of those tabs stand behind their chip. The tabs along the top are the only place for this, and the strip that
    /// stands where a window is too narrow for the list: a list at the side nests the rows itself (`sidebar_nest`).
    pub(super) fn refresh_strip_nests(&mut self, window: &Window, cx: &gpui_kit::App) {
        let width = f32::from(crate::scale::viewport(window).width);
        let strip = self.side_width(width) == 0.0 && !self.list_hides(width);
        self.strip_nests = if strip { self.strip_nests_now(cx) } else { Vec::new() };
        // What was measured is of the chips that stand: a Manager that is gone leaves none. Where the strip is not drawn the memory is left as it is, for the strip that comes back.
        if strip {
            let heads: Vec<u64> = self.strip_nests.iter().map(|nest| nest.head).collect();
            self.strip_moves.keep_chips(&heads);
        }
    }

    fn strip_nests_now(&self, cx: &gpui_kit::App) -> Vec<Nest> {
        if self.tabs.len() < 2 {
            return Vec::new();
        }
        let parents: Vec<Option<crate::sidebar::Parent>> = self.tabs.iter().enumerate().map(|(ix, tab)| if tab.pinned { None } else { self.tab_parent_of(ix) }).collect();
        if parents.iter().all(Option::is_none) {
            return Vec::new();
        }
        let agents = self.agents(cx);
        let tabs: Vec<strip_nest::Tab> = self
            .tabs
            .iter()
            .zip(&parents)
            .map(|(tab, parent)| {
                let leaves = self.float.panes(tab);
                // How the tab stands is what its pane that most wants a look says, as the list's row says it.
                let look = self.badges_told_by_program(&leaves, &agents, cx).iter().map(|badge| badge.look).min_by_key(|look| look.urgency()).unwrap_or(rail::Look::Idle);
                strip_nest::Tab { id: tab.id, parent: parent.as_ref().map(|parent| (parent.tab, parent.pane)), look, pinned: tab.pinned }
            })
            .collect();
        let front = self.tabs.get(self.active).map_or(0, |tab| tab.id);
        strip_nest::nests(&self.machine, &tabs, front, |key| self.files.card.family_open.get(key).copied())
            .into_iter()
            // A Manager that is no tab of the strip (its project is folded into a chip, or the scope leaves it out) has no chip, and its helpers are not put away for it.
            .filter(|nest| self.tabs.iter().position(|tab| tab.id == nest.head).is_some_and(|ix| !self.tab_left_out(ix)))
            .collect()
    }

    /// The nest of the Manager whose tab is `head`, as the last frame found it.
    pub(super) fn strip_nest_of(&self, head: u64) -> Option<&Nest> {
        self.strip_nests.iter().find(|nest| nest.head == head)
    }

    /// The chips of helpers as `tabs::with_helper_chips` takes them: for each nest the place of the Manager's tab, the places of the tabs behind its chip and the places of all its helpers'
    /// tabs. The tab in front is never behind a chip, whatever the last frame found.
    pub(super) fn helper_chips(&self) -> Vec<tabs::HelperChip> {
        let place = |id: u64| self.tabs.iter().position(|tab| tab.id == id);
        self.strip_nests
            .iter()
            .filter_map(|nest| {
                let head = place(nest.head)?;
                let behind = nest.away.iter().filter_map(|id| place(*id)).filter(|ix| *ix != self.active).collect();
                let kids = nest.kids.iter().filter_map(|id| place(*id)).collect();
                Some(tabs::HelperChip { head, behind, kids, open: !nest.folded })
            })
            .collect()
    }

    /// Whether the tab at `ix` stands behind the chip of its Manager now: it is quiet, the line of helpers is folded and it is not the tab in front.
    pub(super) fn tab_behind_chip(&self, ix: usize) -> bool {
        ix != self.active && self.tabs.get(ix).is_some_and(|tab| !tab.pinned && self.strip_nests.iter().any(|nest| nest.away.contains(&tab.id)))
    }

    /// How much of the strip's room the ends of groups among `items` take, as laid out: what a chip takes with the gap before it and the room that its group keeps past it, the width it came out when it
    /// was last drawn with the words it has now, in design points, or the guess of `chip_room` for one that was not; a group with no chip takes only that room.
    pub(super) fn helper_chips_room(&self, items: &[tabs::Item]) -> f32 {
        items
            .iter()
            .filter_map(|item| match item {
                tabs::Item::Helpers { head, tabs: behind, chip, .. } => Some((self.tabs.get(*head)?.id, behind.len(), *chip)),
                _ => None,
            })
            .map(|(id, folded, chip)| {
                if !chip {
                    return strip_capsules::PLATE_GAP;
                }
                self.strip_moves.chip_width(id, &chip_key(folded)).map_or_else(|| chip_room(folded), |real| crate::scale::design(real) + strip_capsules::PLATE_GAP + tabs::GAP)
            })
            .sum()
    }

    /// Whether the list of the helpers of the Manager whose tab is `head` is open: its chip is filled while it is.
    pub(super) fn helpers_open(&self, head: usize) -> bool {
        let Some(id) = self.tabs.get(head).map(|tab| tab.id) else {
            return false;
        };
        self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == LAYER && menu.tab == Some(id))
    }

    /// The end of the group of the Manager whose tab is `head`, which stands last in it (`tabs::Item::Helpers`): the chip that says how many helpers are folded behind it (`folded`, as `+3`) when there
    /// is one (`chip`), in the pill of a helper, the Manager's chip less the room of its group's plate (`strip_capsules::helper_pill`). It has no tooltip: the words on it are all there is to say (his A1146c:
    /// a tip that says the chip again is a thing drawn twice), and the list under it says each helper once. A press opens the list of all the helpers under the chip; a right press is the Manager's
    /// tab's own menu. `behind` are the tabs of the helpers that are folded behind it, and `run` is the family it stands in, whose plate takes in the room kept past the end (`group_end`).
    pub(super) fn helpers_chip(&self, head: usize, behind: &[usize], chip: bool, chip_h: f32, run: Option<usize>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let folded = behind.len();
        let Some(id) = self.tabs.get(head).map(|tab| tab.id) else {
            return div().into_any_element();
        };
        if !chip {
            return self.group_end(run, chip_h, None);
        }
        let open = self.helpers_open(head);
        // Where the chip stands when it is drawn, so that the list hangs under its left edge and not where the press happened to land on it.
        let seen: Rc<Cell<Option<(f32, f32)>>> = Rc::new(Cell::new(None));
        let place = seen.clone();
        // How wide it comes out is kept for the strip's room (`helper_chips_room`).
        let (moves, key) = (self.strip_moves.clone(), chip_key(folded));
        let pill = probe::named(
            controls::chip(("strip-helpers", id), chip_words(folded), theme)
                .capsule(strip_capsules::helper_pill(chip_h))
                .px(px(controls::CAPSULE_ROOM))
                .on(Tone::Ground)
                .chevron()
                .selected(open)
                .when(folded == 0, |chip| chip.gap(px(0.0)))
                .child(
                    gpui_kit::canvas(
                        move |bounds, _, _| {
                            place.set(Some((f32::from(bounds.origin.x), f32::from(bounds.origin.y + bounds.size.height))));
                            moves.chip_drawn(id, &key, f32::from(bounds.size.width));
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                // A conversation that stands still in the Thread of a helper that is folded behind the chip, which the chip would hide: a press on its mark goes back to that Thread (`tab_call.rs`).
                .children(self.folded_call(behind, ("strip-helpers-call", id), format!("strip-helpers-call-{head}"), cx))
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    // Under the chip's left edge (what the canvas saw is in real points) and where every menu of the bar begins (`bar_menu_y`), not at the chip's foot, which is on the capsule's last rows.
                    let at = seen.get().map_or_else(|| event.position(), |(x, _)| gpui_kit::point(gpui_kit::px(x), this.bar_menu_y(window)));
                    this.toggle_helpers_menu(id, at, window, cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_tab_menu(id, event.position, window, cx);
                    }),
                ),
            move || format!("strip-helpers-{head}"),
        );
        self.group_end(run, chip_h, Some(pill.into_any_element()))
    }

    /// The end of a group: the room that the group's plate keeps past its last pill (`strip_capsules::PLATE_GAP`, so that the plate's end is concentric with the pill's), with the chip in it when there is
    /// one. It is as tall as the Manager's chip, so the plate that is laid from the boxes of its members is as tall as the Manager's chip too (`StripMoves::paint_groups`). With no chip it draws nothing and
    /// takes back the strip's gap before it (`tabs::GAP`), so that the last helper's tab stands where it would with no end at all.
    fn group_end(&self, run: Option<usize>, chip_h: f32, chip: Option<gpui_kit::AnyElement>) -> gpui_kit::AnyElement {
        div()
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .h(px(chip_h))
            .pr(px(strip_capsules::PLATE_GAP))
            .when(chip.is_none(), |end| end.ml(px(-tabs::GAP)))
            .children(chip)
            .when_some(run, |end, run| end.child(self.measure_member(run)))
            .into_any_element()
    }

    /// Opens the list under the chip of the Manager whose tab is `head`, or puts it away when it is open.
    pub(super) fn toggle_helpers_menu(&mut self, head: u64, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == LAYER && menu.tab == Some(head)) {
            self.close_tab_menu(window, cx);
        } else {
            self.open_helpers_menu(head, at, window, cx);
        }
    }

    /// The lines of the list: the helpers of the Manager in the order of need, what asks first, each with how its tab stands.
    fn helper_lines(&self, nest: &Nest, cx: &gpui_kit::App) -> Vec<HelperLine> {
        let agents = self.agents(cx);
        let mut lines: Vec<HelperLine> = nest
            .kids
            .iter()
            .filter_map(|id| {
                let ix = self.tabs.iter().position(|tab| tab.id == *id)?;
                let leaves = self.float.panes(&self.tabs[ix]);
                let badges = self.badges_told_by_program(&leaves, &agents, cx);
                let look = badges.iter().map(|badge| badge.look).min_by_key(|look| look.urgency()).unwrap_or(rail::Look::Idle);
                let status = mark::Status::most_pressing(badges.iter().map(|badge| badge.status()));
                Some(HelperLine { ix, tab: *id, name: self.tab_label_held(ix, cx).0, status, look })
            })
            .collect();
        // The sort is stable: helpers that stand alike keep the order of their tabs.
        lines.sort_by_key(|line| line.look.urgency());
        lines
    }

    fn open_helpers_menu(&mut self, head: u64, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(nest) = self.strip_nest_of(head).cloned() else {
            return;
        };
        let lines = self.helper_lines(&nest, cx);
        let front = self.tabs.get(self.active).map(|tab| tab.id);
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, Some(MENU_MOST), move |mut menu, _, _| {
            // As wide as its widest line and no wider: the library's own least width (8 rem) is the room of a line that has a name and a word, and a line of the strip's list has little more.
            menu = menu.min_w(px(0.0));
            for line in &lines {
                let (tab, at, line_this) = (line.tab, line.ix, this.clone());
                let (name, status, look) = (line.name.clone(), line.status, line.look);
                let in_front = front == Some(tab);
                // A helper that is done or at rest goes dim, as it does in the list and in the card of the eye (`nest_rows::helper_ink`), so that the ones that work and ask are read first.
                let quiet = !in_front && matches!(look, rail::Look::Done | rail::Look::Idle);
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        // The line of a helper in the recipe of a line of a menu (`controls::menu_line`): the room of a picture with the dot of how the helper stands in it, the name, and at the end one
                        // quiet word of what it does, the word that its tab and its row in the Sessions panel say (`state_word`).
                        let mark = match status {
                            Some(mark::Status::Working) => mark::alone(mark::Status::Working, theme, ("strip-helpers-dot", tab)),
                            Some(status) => widgets::dot(status.colour(theme), LINE_DOT).into_any_element(),
                            None => widgets::dot(theme.text.opacity(0.28), LINE_DOT).into_any_element(),
                        };
                        let word = helper_word(status, look);
                        let ink = if status == Some(mark::Status::Needs) { mark::Status::Needs.word_colour(theme) } else { theme.text_faint };
                        let name_ink = if quiet { theme.text_faint } else { theme.text };
                        probe::named(
                            list_line(Some(mark), name_ink)
                                .child(div().flex_1().min_w_0().max_w(px(NAME_MOST)).truncate().when(in_front, |name| name.font_weight(crate::theme::medium())).child(SharedString::from(name.clone())))
                                .child(controls::aside_over(word, ink)),
                            move || format!("strip-helpers-row-{at}"),
                        )
                    })
                    .on_click(move |_, window, cx| {
                        line_this.update(cx, |this, cx| this.helpers_do(HelpersDo::Go(tab), head, window, cx)).ok();
                    }),
                );
            }
            let line_this = this.clone();
            // The line that shows the quiet helpers in the strip is a CHECKED line, as a line of a menu is that is a setting: ticked while they are in the strip, with the same words either way. It was the
            // words and a chevron that turned over, which read as an open fold of the list above it when it is the very switch (his A1176c).
            let shown = !nest.folded;
            menu.separator().item(
                crate::controls::menu_item(move |_, _| {
                    let tick = shown.then(|| probe::named(div().flex_none().child(glyph(assets::CHECK, controls::ICON_SMALL, theme.text)), || "strip-helpers-tick".to_string()).into_any_element());
                    probe::named(list_line(tick, theme.text).child(div().flex_1().min_w_0().truncate().child(tr!("Show quiet workers in the strip"))), || "strip-helpers-fold".to_string())
                })
                .on_click(move |_, window, cx| {
                    line_this.update(cx, |this, cx| this.helpers_do(HelpersDo::Fold, head, window, cx)).ok();
                }),
            )
        });
        self.show_tab_menu(LAYER, Some(head), at, popup, window, cx);
    }

    /// Does what a line of the list said, and puts the list away.
    pub(super) fn helpers_do(&mut self, what: HelpersDo, head: u64, window: &mut Window, cx: &mut Context<Self>) {
        let nest = self.strip_nest_of(head).cloned();
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        match what {
            HelpersDo::Go(tab) => {
                if let Some(ix) = self.tabs.iter().position(|candidate| candidate.id == tab) {
                    self.select_tab_at(ix, window, cx);
                    self.scroll_to_tab(ix);
                }
            }
            HelpersDo::Fold => {
                if let Some(nest) = nest {
                    self.toggle_family(nest.key, nest.folded, cx);
                }
            }
        }
        cx.notify();
    }

    /// For a script: the chips of the strip and the helpers each stands for, in a line each, and whether the list is open. The words are English whatever the window speaks: a script reads them.
    pub(super) fn strip_helpers_report(&self, cx: &gpui_kit::App) -> String {
        let mut report = String::new();
        for nest in &self.strip_nests {
            let Some(ix) = self.tabs.iter().position(|tab| tab.id == nest.head) else { continue };
            let behind = nest.away.iter().filter_map(|id| self.tabs.iter().position(|tab| tab.id == *id)).filter(|at| self.tab_behind_chip(*at)).count();
            let (name, helpers) = (self.tab_label_held(ix, cx).0, nest.kids.len());
            report.push_str(&format!("strip helpers: {name} ({helpers} helpers, {} ask, folded {}, {behind} behind it)\n", nest.asking, nest.folded));
        }
        if self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == LAYER) {
            report.push_str("strip helpers menu: open\n");
        }
        report
    }
}
