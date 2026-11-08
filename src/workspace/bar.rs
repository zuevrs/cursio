use super::overview::{Alerts, Door};
use super::*;
use crate::chrome_buttons::{self, Hidden, Slot};
use crate::keymap::live::tip_keys;
use crate::widgets::TipBeside as _;
use crate::design::{self, Surface, Tone};

/// A name for each tab of the strip, and what follows it when something does (the folder of the tab, or where it is).
type Names = Vec<(String, Option<String>)>;

/// The room before the mark in a tab's chip: the chip is `tabs::HEIGHT` and the mark `tabs::DISC`, so the chip has `(HEIGHT - DISC) / 2`,
/// 6, above and under the mark, and the room at its left is the same: the gap round the mark is even. The picture of a tab that is
/// closing (`chip_leaving`) has the same room, or the chip would jump when it is swapped for it.
const MARK_ROOM: f32 = (tabs::HEIGHT - tabs::DISC) / 2.0;
/// How wide the chip of a tab is at least, and at most, while its name is being typed. `tabs_fill` leaves the most out of what the other tabs
/// fill, so that a name that grows never pushes the last tab out of the strip.
const RENAMING_LEAST: f32 = 200.0;
const RENAMING_MOST: f32 = 260.0;
/// The x of a tab stands right after its title, whatever the title is (`build129`, t2, b507: it was 5 points from the last letter of a long title
/// and 19 or 35 from a short one, whose chip is wider than its words): the room from the end of the title to the face of the x, and the room after
/// the face. The face is 16 points with a 12-point picture in it, and the cross is the middle half of the picture, so the cross stands 5 points inside
/// the face: with a gap of 1 it is 6 from the last letter. The two rooms and the face are the 20 points that the chip kept for the x before, so no chip
/// changed its width for this.
const CLOSE_GAP: f32 = 1.0;
const CLOSE_AFTER: f32 = 3.0;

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
/// on says how it is closed; on the others it comes with the pointer, as it did. The strip and the list of tabs both ask.
pub(super) fn close_at_rest(front: bool) -> bool {
    front
}

/// Whether the pin of a pinned tab is drawn while the pointer is not on its chip (`build133`, t2): never. A pinned tab is the compact chip, its mark and
/// nothing else, and its pin (the way to unpin it, where the close of another tab stands) comes with the pointer, as the close of a tab that is not in front
/// does. A pin drawn all the time stood between the tabs as a bare sign (his picture 01 of 2026-11-04).
pub(super) fn pin_at_rest() -> bool {
    false
}

/// Whether the strip has the layout button (`Workspace::layout_toggle`) in a window this wide: only where the list that it leads to could
/// be drawn (`sidebar::WINDOW_LEAST`). A narrower window has the strip whatever `tabs` says, so the button would be pressed and nothing
/// would change that the person could see. The list's first row is drawn only that wide already, so it asks nothing.
pub(super) fn layout_button_drawn(window_width: f32) -> bool {
    window_width >= crate::sidebar::WINDOW_LEAST
}

/// The picture and the words of the layout button while the tabs are in the list (`vertical`) or along the top. Both say where the button
/// takes them, in the words of the palette's commands: a list in the strip, a window with a band across its top in the list, and
/// "Vertical tabs" or "Horizontal tabs".
pub(super) fn layout_button_face(vertical: bool) -> (&'static str, &'static str) {
    if vertical { (assets::PANEL_TOP, "Horizontal tabs") } else { (assets::LIST, "Vertical tabs") }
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
    /// A new task and the door to the agents' overview: the palette, their keys and `Show All Tabs` reach them.
    pub(super) tasks: bool,
    /// The button of the panel of files and changes: its key (⌘B) and the palette open it.
    pub(super) files: bool,
}

/// What the bar's right side needs, a part at a time, in points: the search, the gap between the two groups, the one menu and the bar's
/// right margin always; then the files' button and its gap; then a new task and the door (each a button and a gap, with the room of
/// the number the door says); then the project's chip, with its gap: 94 and 8 for `alpha main`, and 2 over (the real least window, 560 points with the
/// tabs in the column, has the bar 296 points of room, which is what the buttons at 28 points and this chip need, and keeps the project in it: the 6
/// points that the taller buttons took came out of the 8 that were over, `build133` t3).
const KEEPS_TAIL: f32 = design::rhythm::CONTROL + design::rhythm::BETWEEN_GROUPS + design::rhythm::CONTROL + INSET;
const KEEPS_FILES: f32 = design::rhythm::CONTROL + design::rhythm::BETWEEN_BUTTONS;
const KEEPS_TASKS: f32 = 2.0 * (design::rhythm::CONTROL + design::rhythm::BETWEEN_BUTTONS) + 16.0;
const KEEPS_PROJECT: f32 = 104.0;

/// What the right side keeps in the bar's row for what it draws, in points: the search, the gap between the groups, the one menu and the margin always, and the slot of each of
/// the rest that is drawn. The heads that stand in the row (`head_row.rs`) are laid to this until the frame that draws the buttons has measured where they begin.
pub(super) fn keeps_room(files: bool, tasks: bool, project: bool) -> f32 {
    KEEPS_TAIL + if files { KEEPS_FILES } else { 0.0 } + if tasks { KEEPS_TASKS } else { 0.0 } + if project { KEEPS_PROJECT } else { 0.0 }
}

/// The old closed rule, as one call: the project goes first, then the new task and the door, then the files; the search and the one menu
/// are never taken away. A button that did not fit was cut off at the window's edge, under the pointer's reach, and was said by nothing.
#[cfg(test)]
pub(super) fn bar_keeps(room: f32) -> Keeps {
    Keeps {
        files: room >= KEEPS_TAIL + KEEPS_FILES,
        tasks: room >= KEEPS_TAIL + KEEPS_FILES + KEEPS_TASKS,
        project: room >= KEEPS_TAIL + KEEPS_FILES + KEEPS_TASKS + KEEPS_PROJECT,
    }
}

/// What the right side of the bar draws, and what it leaves to the one menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BarDraws {
    pub(super) palette: bool,
    pub(super) new_task: bool,
    pub(super) board: bool,
    pub(super) files: bool,
    pub(super) project: bool,
    /// The buttons of this side that are not drawn, whether a person hid them or the room took them: the one menu has a line for each.
    pub(super) away: Vec<&'static str>,
}

/// What the right side of the bar draws when `room` points are left for it (the bar's width less the traffic lights' room, the sessions'
/// toggle, and the tabs' least: the list of them and the plus), the buttons that `hidden` has taken away, and the board back while
/// something `waits` for the person. Under the room each goes in the order of `chrome_buttons::BAR_ORDER`, which is the old rule's:
/// the project first, then the new task and the door together, then the files. The search and the one menu are never taken away, and with
/// nothing hidden every room gives what `bar_keeps` gave. `project_asked` is false where the sessions' panel tells the project already.
pub(super) fn bar_draws(room: f32, hidden: &Hidden, waits: bool, project_asked: bool) -> BarDraws {
    let hidden = hidden.board_back_when(waits);
    let slots = [
        Slot { id: "palette", width: design::rhythm::CONTROL },
        Slot { id: "files", width: KEEPS_FILES },
        Slot { id: "bar-new-task", width: design::rhythm::CONTROL + design::rhythm::BETWEEN_BUTTONS },
        Slot { id: "bar-board", width: KEEPS_TASKS - (design::rhythm::CONTROL + design::rhythm::BETWEEN_BUTTONS) },
        Slot { id: "projects-chip", width: KEEPS_PROJECT },
    ];
    let slots = &slots[..if project_asked { slots.len() } else { slots.len() - 1 }];
    // What the one menu, the gap between the groups and the right margin take is counted before the buttons are judged.
    let split = chrome_buttons::visible(room - (KEEPS_TAIL - design::rhythm::CONTROL), slots, &hidden, chrome_buttons::BAR_ORDER);
    let away = chrome_buttons::buttons(chrome_buttons::Place::Bar).map(|button| button.id).filter(|id| split.undrawn(id)).collect();
    BarDraws {
        palette: split.draws("palette"),
        new_task: split.draws("bar-new-task"),
        board: split.draws("bar-board"),
        files: split.draws("files"),
        project: split.draws("projects-chip"),
        away,
    }
}

impl Workspace {
    /// The picture of a tab that was closed a moment ago, narrowing to nothing where its chip was; the tabs after it come to
    /// the gap as it goes. It is a picture and nothing else: it takes no click.
    pub(super) fn chip_leaving(&self, ghost: &tab_ops::Leaving) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (width, serial, row) = (ghost.width, ghost.serial, &ghost.row);
        // The chip is its full size inside a box that narrows: a padding would keep the box from reaching nothing.
        let inside = div()
            .w(px(width))
            .h(px(tabs::HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .pl(px(MARK_ROOM))
            .rounded(px(design::R_CONTROL))
            .when(row.front, |this| this.picked_pill(&theme))
            .child(self.side_face_small(row))
            .when(!row.pinned, |this| {
                this.child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(px(13.0))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(if row.front { theme.text } else { theme.text_dim })
                        .child(SharedString::from(row.title.clone())),
                )
            });
        let outside = div().h(px(tabs::HEIGHT)).w(px(width)).flex_none().overflow_hidden().child(inside);
        widgets::eased(true, outside, ("tab-leaves", serial), tabs::CLOSING, move |outside: gpui_kit::Div, done| {
            let (left, _) = tabs::closing_look(done);
            // The gap before the next chip goes with it, so that nothing jumps when the picture is taken away.
            outside.w(px(width * left)).mr(px(-tabs::GAP * (1.0 - left)))
        })
    }

    /// One chip for the tabs of a project that is folded: its name, how many tabs it stands for, and the one mark of how they
    /// stand (what asks of the user, what failed, what is at work). A click puts the tabs back.
    fn folded_chip(&self, root: &Path, members: &[usize], cell: Option<f32>, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let named = projects::name_of(root);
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
        ].map(crate::notify::marks::keep));
        let root = root.to_path_buf();
        let join = root.clone();
        let chip = div()
            .id(("tab-folded", id))
            .h(px(tabs::HEIGHT))
            .pl(px(controls::MD))
            .pr(px(controls::MD))
            .max_w(px(220.0))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .rounded(px(design::R_CONTROL))
            .cursor_pointer()
            .hover_tone(&theme, Tone::Ground)
            .pressed_tone(&theme, Tone::Ground)
            .when_some(cell, |this, cell| this.w(px(cell)).min_w(px(cell)).max_w(px(cell)))
            .flex_none()
            .tooltip(widgets::tip_with(format!("Unfold {named}"), tip, theme))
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
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text_dim)
                    .child(SharedString::from(label)),
            )
            .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(members.len().to_string())))
            .children(status.map(|status| mark::alone(status, theme, ("tab-folded-busy", id))));
        probe::named(chip, move || format!("tab-folded-{first}")).into_any_element()
    }

    /// The button that opens the sessions of the project, at the left of the panes. It wears the clock (`assets::HISTORY`): the panel at the left edge
    /// is the button that puts the whole list of tabs away (`hide_toggle`, `build130_tab_list_one_list`). With the tabs along the top it is the first
    /// thing in the bar; with the tabs in the sidebar it is in the sidebar's first row after the hide button (a column too narrow for four buttons drops
    /// it, `head_has_sessions`), and the bar has it while the list is away or a panel has taken the sidebar's room.
    pub(super) fn sessions_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        probe::named(
            controls::bar_button("sessions", assets::HISTORY, self.theme)
                .selected(self.files.sessions.open)
                .tooltip(widgets::tip(
                    "Sessions",
                    None,
                    None,
                    self.theme,
                ))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_sessions(window, cx)))
                .on_mouse_down(MouseButton::Right, self.hide_on_right_press("sessions", cx)),
            || "sessions".to_string(),
        )
    }

    /// The button that takes the tabs from the strip to the list at the left, and from the list back to the strip. It stands right after the
    /// Sessions button in both places, and says where it goes: the list from the strip, the strip from the list. It is one more door to
    /// what the View menu's item and the palette do (`on_toggle_tab_layout`: the `tabs` setting is flipped by that one handler and
    /// the shell's save, and this button has no rule of its own). It has no key: the menu's item has none. The strip's window draws it
    /// only where the list could be drawn (`layout_button_drawn`); the list is drawn only there already.
    pub(super) fn layout_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // A list that a swipe put away is not the layout now: the tabs are in the strip, and the button says the list and brings it back.
        let (icon, words) = layout_button_face(self.vertical() && !self.sidebar.away);
        probe::named(
            controls::bar_button("tabs-layout", icon, self.theme)
                .tooltip(widgets::tip(words, None, None, self.theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.on_toggle_tab_layout(&ToggleTabLayout, window, cx)))
                .on_mouse_down(MouseButton::Right, self.hide_on_right_press("tabs-layout", cx)),
            || "tabs-layout".to_string(),
        )
    }

    /// The bar over the panes, from `edges.left` (where a sidebar at the left ends: nothing without one) to `edges.right` short of the right edge of the
    /// window (where a sidebar at the right begins: `tabs_side`). The traffic lights are at its left end whenever no list stands there.
    pub(super) fn render_bar(&self, edges: crate::sidebar::Edges, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
        // where the list was, and has the button that brings the drawer (`list_toggle`) where the strip has the layout button.
        let hides = self.list_hides(window_width);
        // A list that was put away (its button, the palette's command or a swipe: `SidebarState::away`) is, as far as the bar goes, a list that is not at
        // the left: the tabs are not in the strip, the bar names the tab in front, and its first button brings the list back (`show_toggle`, where the
        // head's hide button was). A window under 480 points has the strip, put away or not.
        let put_away = self.list_put_away(window_width);
        let vertical = self.vertical() && (listed || hides || put_away);
        let draw_strip = strip_is_drawn(vertical, self.gallery);
        // A list at the right has no Sessions button in its head (the panel opens at the left): it stays in the bar, after the lights (`top_on`).
        let top = crate::sidebar::top_on(self.tabs_side(), vertical, listed, self.front_is_listed(cx));
        // With the list at the left the heads of the panes at the top stand in this row (`head_row.rs`): the bar draws its buttons at the right end of it, and the tab in front is
        // named by the head of its pane. A list at the right is not that (`heads_in_the_bar`): its heads stay in their cards and the bar names the tab as it always did.
        let merged = self.heads_are_in_the_bar();
        let front = (top.front_in_bar && !merged).then(|| self.render_front_tab(!listed, cx));

        let sessions_toggle = self.sessions_toggle(cx);
        // The strip has the layout button, after the sessions' toggle, in a window that the list could be drawn in.
        let layout_button = draw_strip && layout_button_drawn(window_width) && !bar_hidden.has("tabs-layout");
        let sessions_drawn = !top.sessions_in_sidebar && !bar_hidden.has("sessions");
        let new_tab_drawn = draw_strip && !bar_hidden.has("new-tab");
        let layout_toggle = layout_button.then(|| self.layout_toggle(cx));
        let list_toggle = hides.then(|| self.list_toggle(cx));
        let show_toggle = put_away.then(|| self.show_toggle(cx));
        let agents = self.agents(cx);
        let (host, pinned_row, strip_row, has_pins, no_room, hidden, more_before, more_after) = if draw_strip {
            // The machines are told apart only when there is more than one: with this Mac alone a chip would say its name to nobody.
            let host = (self.machines.read(cx).chips.len() > 1)
                .then(|| machines::chips_in(&self.machines, theme, window_width >= machines::WORDS_FROM, &self.this_mac_label(), cx));
            // When there are more tabs than the strip shows, they are of one width, so that it shows whole tabs, and not a piece of
            // one at its edge.
            let room = self.strip_room();
            // What the strip has: the tabs, and a chip for each project whose tabs are folded.
            let items = self.strip_items();
            // The pinned tabs are small and stand before the strip that moves: its room is for the others.
            let pinned_items = items.iter().filter(|item| matches!(item, tabs::Item::Tab(ix) if self.tabs[*ix].pinned)).count();
            // A tab that was just closed still has its room while it narrows: the others keep their width until it is gone, and
            // the row does not run over for that moment.
            let going = self.leaving.iter().filter(|ghost| !ghost.row.pinned && tabs::is_closing(ghost.age())).count();
            // The list of all tabs takes room from the strip while it stands, and what the strip does with that room must not depend on
            // whether it stood in the last frame: `strip_cell` judges by the room the strip has without the list.
            let chip = self.chip_room();
            let cell = tabs::strip_cell(room, if self.strip_listed.get() { chip } else { 0.0 }, chip, items.len() - pinned_items + going);
            // With `tabs_fill` the tabs that fit stretch to share the room, all of one width (`tabs::fill_width`); a tab that is being renamed is as
            // wide as a name needs, and what it takes is not the others' to fill. Tabs that do not fit are in cells as ever.
            let fill = (self.config.tabs_fill && cell.is_none())
                .then(|| {
                    let count = items.len() - pinned_items + going;
                    let renamed = self.renaming.as_ref().is_some_and(|renaming| self.tabs.iter().any(|tab| tab.id == renaming.tab && !tab.pinned));
                    if renamed { tabs::fill_width(room - RENAMING_MOST - tabs::GAP, count - 1) } else { tabs::fill_width(room, count) }
                })
                .flatten();
            let cell = cell.or(fill);
            // The gap of a carried tab is as wide as the tabs are while the strip fills, so it follows them as the window is made wider or narrower.
            let live_gap = self.tab_gap.clone().map(|mut gap| {
                if let Some(width) = fill {
                    gap.room = width;
                }
                gap
            });
            let (labels, words) = self.strip_tab_words(&agents, cx);
            // While Cmd is held the tabs that a key goes to wear its number at the corner of their tile (`tab_numbers`); none otherwise.
            let numbers = self.tab_numbers_for(|| self.strip_key_order(), window);
            let press = self.sidebar.numbers.press();
            // A hop that is in the air asks for the next frame (`tab_bounce`), and so does a shuffle of the cards of a stack (`tab_shuffle`).
            self.keep_hopping(window);
            self.sidebar.shuffles.sweep(self.tabs.iter().map(|tab| tab.id));

            let built: Vec<gpui_kit::AnyElement> = items.iter().map(|item| {
                #[cfg(test)]
                STRIP_CHIPS_BUILT.with(|count| count.set(count.get() + 1));
                let ix = match item {
                    tabs::Item::Tab(ix) => *ix,
                    tabs::Item::Folded { root, tabs: members } => {
                        return self.folded_chip(root, members, cell, cx);
                    }
                };
                let tab = &self.tabs[ix];
                let active = ix == self.active;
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
                let carried = DraggedTab {
                    id: tab.id,
                    from: ix,
                    label: SharedString::from(name.clone()),
                };
                let leaves = self.float.panes(tab);
                let started_by = self.tab_started_by(ix, cx);
                // Each pane has a tile, which says what it is. The strip draws ONE for the tab, the tile of the pane in front, and says how many
                // panes more the tab holds as a quiet `+N` after it (`tabs::more_words`). The other panes are the rows of the card that comes when
                // the chip is rested on, and a press on a row brings its pane in front (`facts_card`). A fan of up to three tiles was cut by the
                // narrow chip of a pinned tab, and the pin spilled out of the fill (the owner's picture 01 of 2026-11-04, build133).
                let mut badges = self.badges_told_by_program(&leaves, &agents, cx);
                badges.sort_by_key(|badge| badge.pane != tab.focused);
                // The tab has one mark for how it stands, the pane's that most wants a look, and it is on the tile.
                let status = mark::Status::most_pressing(badges.iter().map(|badge| badge.status()));
                let group = SharedString::from(format!("tab-{}", tab.id));
                let discs = !badges.is_empty();
                // A compact chip (a pinned tab) is the mark and nothing else: the card says the rest. The tile look draws up to three cards for the panes
                // (`tab_stack.rs`) and says `+N` for the panes more than three; the other looks draw one tile and count the rest.
                let stacked = mark::stacked();
                let panes_in_tab = badges.len();
                let more = if stacked { mark::stack::more_words(panes_in_tab) } else { tabs::more_words(panes_in_tab) }.filter(|_| !compact);
                // The width that a pinned tab's chip needs for its marks.
                let pinned_width = if stacked { tabs::pinned_width(mark::stack::width(mark::stack::STRIP, panes_in_tab)) } else { tabs::PINNED_WIDTH };
                // The icon of a tab behind whose agent just ended its turn or asked is up a little while it hops (`tab_bounce`).
                let lift = self.tab_lift(tab.id);
                let number = numbers.get(&ix).copied();
                // The `+N` after the marks: quiet, and a probe of its own.
                let more_label = move |more: String| probe::named(super::tab_stack::more_label(more, theme), move || format!("tab-more-{ix}"));
                let menu_open = self.sidebar.menu.is_some() || self.mark_menu.is_some();
                let stack = if stacked {
                    // The tile look: a stack of cards, the pane in front first (`tab_stack.rs`).
                    (!badges.is_empty()).then(|| {
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(controls::XS))
                            .child(self.strip_stack(ix, tab.id, &badges, status, lift, number, press, menu_open, cx))
                            .when_some(more, |this, more| this.child(more_label(more)))
                    })
                } else {
                    badges.into_iter().next().map(|badge| {
                        const DISC: f32 = tabs::DISC;
                        let pane = badge.pane;
                        let said = badge.said.clone();
                        let tile = tab_pulse::tile(DISC, badge.tint, badge.face, status, theme, ("tab-mark", tab.id), ix, self.tab_in_colour(ix, true))
                            .when_some(number, |tile, number| tile.child(tab_numbers::chip(ix, number, press, theme)));
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(controls::XS))
                            .child(probe::named(
                                div()
                                    .id(("tab-disc", tab.id * 4))
                                    .relative()
                                    .flex_none()
                                    .flex()
                                    .size(px(DISC))
                                    .when(lift > 0.0, |tile| tile.top(px(-lift)))
                                    .cursor_pointer()
                                    .when(!menu_open, |this| this.tip_beside(widgets::tip_of(said, Some("Right click marks it"), theme)))
                                    // A click on the tile is a click on the pane in front.
                                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                        cx.stop_propagation();
                                        this.select_tab_at(ix, window, cx);
                                        this.focus_pane(pane, window, cx);
                                    }))
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                            cx.stop_propagation();
                                            this.open_mark_menu(pane, crate::scale::design(f32::from(event.position.x)), window, cx);
                                        }),
                                    )
                                    .child(tile),
                                move || format!("tab-disc-{ix}-0"),
                            ))
                            .when_some(more, |this, more| this.child(more_label(more)))
                    })
                };
                // A tab that was chosen with others wears the fill of the one in front (`tab_select.rs`).
                let selected = self.is_chosen(tab.id);
                // A tab that is muted wears a crossed bell after its tile (`tab_mute.rs`).
                let muted = self.muted.is(tab.id);
                // The close shows on the tab that is pointed at, in the room that it keeps after the title; a pinned tab has none.
                let close = (!renaming && !tab.pinned).then(|| {
                    // The picked pill is lit one step above the pane's and the one under the pointer is lit already: the close's own
                    // states are a step further than either.
                    let on = if active || selected { Tone::Floating } else { Tone::Ground };
                    let close = controls::small_button(("tab-close", tab.id), assets::CLOSE, theme).on(on).lifted();
                    // The tab in front has its close drawn at rest (`close_at_rest`); the others have it when the pointer is on them.
                    let close = if close_at_rest(active) { close } else { close.shown_with(group.clone()) };
                    probe::named(
                        close.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.close_by_x(ix, window, cx);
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
                    .h(px(tabs::HEIGHT))
                    .pl(px(if discs { MARK_ROOM } else { controls::MD }))
                    // The room that the x is in, after the title: the tab does not grow for it when it is pointed at. Where there is no x (the
                    // name is being typed) the room is kept as it was.
                    .pr(px(if close.is_some() { CLOSE_AFTER } else { 20.0 }))
                    // When there are more tabs than fit, they all give way a little, down
                    // to a width at which a name can still be read; past that the strip scrolls,
                    // by whole tabs (`cell`).
                    .min_w(px(if renaming { RENAMING_LEAST } else { tabs::MIN_WIDTH }))
                    .max_w(px(if renaming { RENAMING_MOST } else { 200.0 }))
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
                    .gap(px(if compact { controls::XS } else { controls::SM }))
                    .rounded(px(design::R_CONTROL))
                    .cursor_pointer()
                    .when(active || selected, |this| this.picked_pill(&theme));
                // What is pointed at is lit, and fades where motion is wanted: the one fill of the frame.
                let chip = controls::lit_on(chip, ElementId::from(("tab", tab.id)), active || selected, design::R_CONTROL, Tone::Ground, &theme, window, cx);
                // What the tab says of itself is on a card that comes when the chip is rested on, and stays for a link to be clicked (never
                // while a menu of the tabs is open: the menu and the card are never up together).
                let card = (!renaming && !menu_open).then(|| self.facts_card(ix, label.clone(), folder.clone(), cx)).flatten();
                // A compact chip has no name to read: it says it when it is rested on, unless it has a card that says more.
                let says = (compact && !menu_open).then(|| {
                    widgets::tip_with(label.clone(), folder.clone().unwrap_or_else(|| if muted { "Pinned tab, muted" } else { "Pinned tab" }.to_string()), theme)
                });
                let chip = chip
                    .when_some(says.filter(|_| card.is_none()), |this, tip| this.tooltip(tip))
                    .when_some(card, |this, card| this.hoverable_tooltip(card))
                    .when(!renaming, |this| {
                        this.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            this.click_tab(ix, event.modifiers(), event.click_count() >= 2, window, cx);
                        }))
                        .on_drag(carried, move |carried, _, _, cx| {
                            cx.new(|_| TabGhost::new(carried.label.clone(), theme))
                        })
                    })
                    // Where a carried tab would land is the gap that the row opens (`tab_gap`), and the chips are not tinted for it. Every chip
                    // hears every move of the drag: the one that holds the pointer says where the gap goes.
                    .on_drag_move::<DraggedTab>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<DraggedTab>, _, cx| {
                        let inside = event.bounds.contains(&event.event.position);
                        this.strip_over(event.drag(cx).id, ix, inside, f32::from(event.bounds.size.width), cx);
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
                    .when(layout::keep_zoom(tab.zoomed, &tab.root).is_some(), |this| this.child(self.zoom_dot(ix)))
                    // What a script reads of the choice: a mark with no size, in the chip of each chosen tab.
                    .when(selected, |this| this.child(probe::named(div().absolute().size(px(0.0)), move || format!("tab-select-{ix}"))))
                    // The thin edge at its left in the colour of its project, when the person gave it one (`project_colour.rs`).
                    .when_some(self.project_edge(tab, format!("tab-colour-{ix}")), |this, edge| this.child(edge))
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
                        let on = if active || selected { Tone::Floating } else { Tone::Ground };
                        let pin = controls::small_button(("tab-unpin", tab.id), assets::PIN, theme).on(on).lifted();
                        let pin = if pin_at_rest() { pin } else { pin.shown_with(group.clone()) };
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
                                .when(!menu_open, |this| this.tooltip(widgets::tip_of(super::tab_mute::MUTED_TIP.to_string(), None, theme)))
                                .child(glyph(assets::BELL_OFF, controls::ICON_SMALL, theme.text_faint)),
                            move || format!("tab-mute-{ix}"),
                        ))
                    })
                    // A tab that another pane began (an agent started it) says so with a branch before its name, and whose it is when it is rested on.
                    .when_some(started_by.filter(|_| !compact), |this, who| {
                        this.child(probe::named(
                            div()
                                .id(("tab-kid", tab.id))
                                .flex_none()
                                .flex()
                                .items_center()
                                .when(!menu_open, |this| this.tooltip(widgets::tip_of(format!("Started by {who}"), None, theme)))
                                .child(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_faint)),
                            move || format!("tab-kid-{ix}"),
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
                        // The name and the folder after it are one line in one size (`name_and_rest`): the folder was 11.5 points beside a
                        // name of 13 and stood half a point off it. The x follows the line (`CLOSE_GAP`), so it is as far from the last
                        // letter of a short name as of a long one; a tab of a fixed width (a cell, or a strip that fills) has it at its edge,
                        // and a name that is cut is cut before it.
                        None => div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(CLOSE_GAP))
                            .when(cell.is_some(), |this| this.justify_between())
                            .child(
                                super::name_and_rest::name_and_rest(
                                    13.0,
                                    6.0,
                                    (SharedString::from(name), if active { theme.text } else { theme.text_dim }, gpui_kit::FontWeight::MEDIUM),
                                    suffix.map(|folder| (SharedString::from(folder), theme.text_faint)),
                                    ("tabs-title", ix),
                                )
                                .flex_shrink(1.0),
                            )
                            // The x is in a box of its own: the button has a negative margin all round (its hit box is wider than its face), and a
                            // negative margin straight in the row makes the row measure the x as nothing, so the tab was as narrow as its least
                            // width and the title was cut for the x.
                            .children(close.map(|close| div().flex_none().child(close)))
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
                // A tab that the gap of a carried tab just passed slides to its place (`tab_gap`); where motion is not wanted it is there.
                let slide = live_gap
                    .as_ref()
                    .filter(|gap| widgets::moves() && gap.carried != tab.id && gap.sliding(widgets::now()))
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
            // A shuffle begins while its chip is built (`tab_shuffle`), so the next frame is asked for here, once they all are.
            self.keep_shuffling(window);

            // The pinned tabs stand in a row of their own before the strip, which is the one that moves. A picture of a tab that
            // was just closed goes where its chip was: before the chip of the tab that came after it, or at the end of the row it
            // was in; one whose place is gone from the strip (folded away) is not drawn.
            let first_of = |item: &tabs::Item| -> (u64, bool) {
                match item {
                    tabs::Item::Tab(ix) => (self.tabs[*ix].id, self.tabs[*ix].pinned),
                    tabs::Item::Folded { tabs: members, .. } => (self.tabs[members[0]].id, false),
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
            for (item, chip) in items.iter().zip(built) {
                let (first, pinned) = first_of(item);
                let row = if pinned { &mut pinned_row } else { &mut strip_row };
                if let (tabs::Item::Tab(ix), Some(gap)) = (item, &gap)
                    && !gap.closing
                {
                    if *ix == gap.from {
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
                    })
                    .unwrap_or(0);
                let shown = tabs::shown_in_strip(&pins, front, room, 1.0);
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
            let has_pins = !pinned_row.is_empty();

            // A strip with no room for a tab that keeps about nine letters of its name draws none: what it could show is a pill that says
            // `Clau...` (a lone tab at 520 points) or a piece of the picked tab's pill, cut off at its edge (a half disc and a seam of
            // tone, at 560 points beside a plugin chip). It is not drawn and is folded to no width, and the room is still the strip and
            // the free space together; the list of all tabs, below, is the way to them and stands next to the sessions' toggle with no
            // hole between. A strip that is folded takes a gap back and a lone tab's chip takes its room, and the room that was measured
            // then is not the one the strip would have: `strip_is_folded` takes both out, so that what the strip draws never changes
            // what it is judged by (it stood and folded on every other frame, for ever, when it did).
            let lone = strip_items_vec.len() == 1;
            let no_room = tabs::strip_is_folded(self.strip_folded.get(), lone, self.strip_room_real(), crate::scale::factor(), crate::scale::lens(controls::SM), self.chip_room_real());
            self.strip_folded.set(no_room);
            // More tabs than the strip shows: a way to all of them, by name. A strip with tabs and no room for one says them by the chip as
            // well; a lone tab has no scroll of its own to ask (what its chip made of the room would keep the chip there).
            let hidden = folded_out || (no_room && !strip_items_vec.is_empty()) || (!lone && self.tab_scroll.max_offset().x > px(2.0));
            // The next frame measures the room with the list in it, or without, as this one is drawn.
            self.strip_listed.set(hidden);
            // Where the strip goes on past its edge there is a fade into the bar on that side: more tabs, and no button to say so.
            let (more_before, more_after) = {
                let seen = -f32::from(self.tab_scroll.offset().x);
                (seen > 2.0, seen < f32::from(self.tab_scroll.max_offset().x) - 2.0)
            };
            (host, pinned_row, strip_row, has_pins, no_room, hidden, more_before, more_after)
        } else {
            self.strip_listed.set(false);
            (None, Vec::new(), Vec::new(), false, false, false, false, false)
        };
        let count = self.tabs.len();
        // The strip is always the compact row. A gallery of live thumbnails used to open here behind an eye button, and nobody could
        // tell what the eye was for; the thumbnail of every tab is "Show All Tabs" (⇧⌘\), which makes them only while it is open.
        let bar_height = strip_bar_height(false);
        let alerts = self.board_alerts(&agents, cx);
        let ground = design::fill(&theme, Tone::Ground);
        let news = self.run_news();
        let menu_open = self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == "bar-menu");
        // What the schedules have to say is one quiet dot on the menu's button: the menu has the number.
        let news_dot = (!news.is_empty()).then(|| {
            widgets::dot(schedules_view::news_fill(theme, news), 6.0).absolute().top(px(3.0)).right(px(3.0))
        });

        let pad_left = if left > 0.0 {
            controls::LG
        } else {
            left_room(window.is_fullscreen(), crate::scale::factor())
        };
        // The three buttons of a Windows window stand at the right end of this row, over it (`caption.rs`): the bar is the caption, and what it draws keeps clear of them. A list at
        // the right holds that corner (its head keeps clear: `side_column`), and the bar ends short of it.
        let caption = bar_caption_room(edges.right, crate::caption::room(window));
        // What stands to the left of the right side and does not give way: the traffic lights' room, the sessions' toggle, the layout
        // button (where the strip has it), the least of the tabs (the list of them and the plus), and the gap that the free space between
        // them and the right side has on its far side (it has none of its own when there is no room, but the bar's gap is there on both
        // sides of it); the right side then keeps what the rest is wide enough for.
        let taken = pad_left
            + if put_away { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { 0.0 }
            + if sessions_drawn { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { 0.0 }
            + if layout_button || hides { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { 0.0 }
            + if draw_strip { tabs::ALL_TABS_ROOM } else { 0.0 }
            + if new_tab_drawn { design::rhythm::CONTROL + design::rhythm::BETWEEN_THINGS } else { 0.0 }
            // The mark that a newer Cursio or agent is out (`update_notice`): a dot and a word, or the dot alone in a window under 480 points.
            + update_notice::mark_room(self.update_mark_count(), window_width)
            + controls::SM
            + caption;
        // The heads that stand in this row take what the strip's tabs take along the top: the cards before the last head and its least (`head_row::HEAD_LEAST`), so that the buttons at
        // the right give way before that head does.
        let taken = if merged {
            self.heads_take(left) + update_notice::mark_room(self.update_mark_count(), window_width) + controls::SM + caption
        } else {
            taken
        };
        // The chip that names the project is drawn where there is a name to say (`build130_tab_list_one_list`, his A556 «projects хз зачем в шапке»): a pane in
        // no project made it the word `Projects`, which names nothing. The doors to the projects stay: the search and ⌘O, the View menu's `Go to a Project…`,
        // and a line of the one menu (a button that is not drawn has its line there, as one that the person hid).
        let bar_hidden_now = if self.bar_project().is_none() { bar_hidden.with("projects-chip", true) } else { bar_hidden.clone() };
        let draws = bar_draws(window_width - edges.list() - taken, &bar_hidden_now, alerts.total() > 0, !self.dock_drawn(files_panel::Side::Left, window));
        // The last head of the row stops short of where the buttons begin: the place the last frame measured, or until there is one what their slots say (`head_row.rs`).
        if merged {
            self.note_group_left(window_width, &draws, update_notice::mark_room(self.update_mark_count(), window_width) + caption);
        }
        // What is not drawn is a line of the one menu: the right side's, and what the person hid on the left (where the button would stand).
        let away: Vec<&'static str> = chrome_buttons::buttons(chrome_buttons::Place::Bar)
            .map(|button| button.id)
            .filter(|id| {
                // The list's head asks the same table (`side_column`): a layout button or an eye that the person hid, or that the calm set hides, is a line here
                // while the list stands at the left (`left > 0`); the eye is in the drawer's head too. A list that is put away has neither button anywhere.
                let hid_here = bar_hidden.has(id)
                    && match *id {
                        "sessions" => !top.sessions_in_sidebar,
                        "tabs-layout" => (draw_strip && layout_button_drawn(window_width)) || listed,
                        "side-eye" => listed || hides,
                        "new-tab" => draw_strip,
                        _ => false,
                    };
                hid_here || draws.away.contains(id)
            })
            .collect();
        self.bar_away.replace(away);
        div()
            .absolute()
            .top_0()
            .left(px(left))
            .right(px(edges.right))
            .h(px(bar_height))
            .pl(px(pad_left))
            .pr(px(INSET + caption))
            .flex()
            .items_center()
            .gap(px(design::rhythm::BETWEEN_THINGS))
            // The heads of the panes stand in the row's left part (drawn with the panes, over this bar): its own buttons keep to the right end.
            .when(merged, |this| this.justify_end())
            // The window has no title bar of its own to drag it by, so the
            // empty parts of this one do the job. (With a sidebar, the traffic lights are on that.)
            .when(left == 0.0 && !window.is_fullscreen(), |this| {
                this.child(crate::caption::drags_the_window(div().absolute().top_0().left_0().w(px(pad_left - 8.0)).h_full()))
            })
            // The way back for a list that was put away stands first, where the head of the list had the button that put it away.
            .children(show_toggle)
            .when(sessions_drawn, |this| this.child(sessions_toggle))
            .children(layout_toggle)
            .children(list_toggle)
            // The machines, only when there is more than one to tell apart.
            .when(draw_strip, |this| {
                this.children(host)
                    .children(has_pins.then(|| {
                        div()
                            .id("tab-pins")
                            .flex_none()
                            .h_full()
                            .flex()
                            .items_center()
                            .gap(px(tabs::GAP))
                            .rounded(px(design::R_SMALL))
                            .hover(|style| style)
                            .drag_over::<ExternalPaths>(move |style, dropped, _, _| tab_drop::style_strip_drop(style, dropped, &theme))
                            .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                                cx.stop_propagation();
                                this.drop_paths_on_strip(dropped.paths(), window, cx);
                            }))
                            .children(pinned_row)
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
                            .child(probe::named(
                                div()
                                    .id("tab-strip")
                                    .h_full()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(tabs::GAP))
                                    .rounded(px(design::R_SMALL))
                                    .overflow_x_scroll()
                                    .track_scroll(&self.tab_scroll)
                                    .when(tab_drop::script_drag_over_strip(), |el| el.bg(design::selected(&theme, Tone::Ground)))
                                    .hover(|style| style)
                                    .drag_over::<ExternalPaths>(move |style, dropped, _, _| tab_drop::style_strip_drop(style, dropped, &theme))
                                    .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                                        cx.stop_propagation();
                                        this.drop_paths_on_strip(dropped.paths(), window, cx);
                                    }))
                                    .children(strip_row),
                                || "tab-strip".to_string(),
                            ))
                            .when(more_before, |this| this.child(edge_fade(ground, true)))
                            .when(more_after, |this| this.child(edge_fade(ground, false))),
                    )
            })
            .children(front)
            // With nothing named here the free part of the bar is a place to take the window by, as the strip's free end is.
            .when(vertical && !top.front_in_bar && !merged, |this| {
                this.child(
                    crate::caption::drags_the_window(div().flex_1().h_full())
                        .on_mouse_down(MouseButton::Right, self.customize_on_right_press(cx)),
                )
            })
            .when(hidden && draw_strip, |this| {
                // How wide it is is what it takes of the strip (`chip_room`): with ten tabs its words are a digit wider than with nine.
                let chip_width = self.chip_width.clone();
                this.child(probe::named(
                    controls::chip("tabs-all", count.to_string(), theme)
                        .boxed(design::rhythm::CONTROL)
                        .on(Tone::Ground)
                        .chevron()
                        .tooltip(widgets::tip("All tabs", None, None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_tabs(window, cx)))
                        // Takes no room: it is how wide the chip is.
                        .child(canvas(move |bounds, _, _| chip_width.set(f32::from(bounds.size.width)), |_, _, _, _| {}).absolute().size_full()),
                    || "tabs-all".to_string(),
                ))
            })
            .when(draw_strip, |this| {
                this.when(new_tab_drawn, |this| this.child(probe::named(
                    controls::bar_button("new-tab", assets::PLUS, theme)
                        .when(self.sidebar.menu.is_none() && self.mark_menu.is_none(), |btn| {
                            btn.tooltip(widgets::tip("New tab", Some("Right click: closed tabs"), tip_keys("new-tab", "\u{2318}T"), theme))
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
                        .on_drag_move::<DraggedTab>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<DraggedTab>, _, cx| {
                            let inside = event.bounds.contains(&event.event.position);
                            this.strip_over_end(event.drag(cx).id, inside, cx);
                        }))
                        .on_drop(cx.listener(|this, carried: &DraggedTab, _, cx| {
                            let last = this.tabs.len().saturating_sub(1);
                            this.move_tab(carried.id, last, cx);
                        }))
                        // A pane carried here has a tab of its own, unless it is alone in its own: then nothing would happen and nothing lights.
                        .drag_over::<DraggedPane>({
                            let lights = self.pane_would_break_out();
                            move |style, _, _, _| if lights { tab_drop::lit_for_carried(style, &theme) } else { style }
                        })
                        .on_drop(cx.listener(|this, carried: &DraggedPane, window, cx| {
                            this.break_pane_out(carried.id, window, cx);
                        }))
                        // Folders carried from Finder open a tab for each.
                        .drag_over::<ExternalPaths>(move |style, dropped, _, _| tab_drop::style_strip_drop(style, dropped, &theme))
                        .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                            cx.stop_propagation();
                            this.drop_paths_on_strip(dropped.paths(), window, cx);
                        })),
                    || "new-tab".to_string(),
                )))
                .child({
                    let spare = self.spare.clone();
                    probe::named(
                        div()
                            .id("strip-free")
                            .flex_1()
                            .h_full()
                            .rounded(px(design::R_SMALL))
                            .when(tab_drop::script_drag_over_strip(), |el| el.bg(design::selected(&theme, Tone::Ground)))
                            .hover(|style| style)
                            .map(crate::caption::drags_the_window)
                            // The free part of the bar is where the window is dressed: a right press opens Customize View.
                            .on_mouse_down(MouseButton::Right, self.customize_on_right_press(cx))
                            // A tab carried to the free space of the strip goes to the end, as on the plus, and the gap of the row is there.
                            .on_drag_move::<DraggedTab>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<DraggedTab>, _, cx| {
                                let inside = event.bounds.contains(&event.event.position);
                                this.strip_over_end(event.drag(cx).id, inside, cx);
                            }))
                            .on_drop(cx.listener(|this, carried: &DraggedTab, _, cx| {
                                let last = this.tabs.len().saturating_sub(1);
                                this.move_tab(carried.id, last, cx);
                            }))
                            // A pane carried to the free space of the strip has a tab of its own, as on the plus.
                            .drag_over::<DraggedPane>({
                                let lights = self.pane_would_break_out();
                                move |style, _, _, _| if lights { tab_drop::lit_for_carried(style, &theme) } else { style }
                            })
                            .on_drop(cx.listener(|this, carried: &DraggedPane, window, cx| {
                                this.break_pane_out(carried.id, window, cx);
                            }))
                            // Folders carried from Finder to the free space of the strip open a tab for each.
                            .drag_over::<ExternalPaths>(move |style, dropped, _, _| tab_drop::style_strip_drop(style, dropped, &theme))
                            .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                                cx.stop_propagation();
                                this.drop_paths_on_strip(dropped.paths(), window, cx);
                            }))
                            // Takes no room: it is how wide the free space is.
                            .child(
                                canvas(move |bounds, _, _| spare.set(f32::from(bounds.size.width)), |_, _, _, _| {})
                                    .absolute()
                                    .size_full(),
                            ),
                        || "strip-free".to_string(),
                    )
                })
            })
            // In the row with the heads: a mark that takes no room and says where the buttons begin, so that the last head stops short of them (`head_row.rs`).
            .when(merged, |this| this.child(self.group_marker()))
            // The chips of the plugins that are running stand at the right end of the strip, before the project: they are the first
            // thing to fold away behind one chip when the window is narrow.
            .children(self.render_plugin_chips(f32::from(crate::scale::viewport(window).width), cx))
            // With the sessions beside the panes, the project is told there, at the head of their panel.
            .when(draws.project, |this| this.child(self.render_project_chip(cx)))
            // A newer Cursio is out: its mark stands before the buttons, at the right end of the bar.
            .children(self.render_update_mark(window_width, window, cx))
            // A key mode is on (`keymap::modes`): its name stands there too, quietly, and a press on it turns the mode off.
            .children(self.render_key_mode_chip(window, cx))
            // The buttons, in two groups with the room of a gap between them and no line: what is done at once (the search, a new task,
            // the board of the agents), then the panel of files and changes and the one menu that has the rest.
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(design::rhythm::BETWEEN_GROUPS))
                    // A group with nothing in it (the search hidden, and no new task or board) is not there, with its gap.
                    .when(draws.palette || draws.new_task || draws.board, |this| {
                        this.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(design::rhythm::BETWEEN_BUTTONS))
                                .when(draws.palette, |this| {
                                    this.child(probe::named(
                                        controls::bar_button("palette", assets::SEARCH, theme)
                                            .tooltip(widgets::tip("Search", None, tip_keys("command-palette", "\u{2318}P"), theme))
                                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                                this.toggle_palette(window, cx);
                                            }))
                                            .on_mouse_down(MouseButton::Right, self.hide_on_right_press("palette", cx)),
                                        || "palette".to_string(),
                                    ))
                                })
                                .when(draws.new_task || draws.board, |this| this.child(self.cockpit_strip(alerts, draws.new_task, draws.board, window, cx))),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(design::rhythm::BETWEEN_BUTTONS))
                            .when(draws.files, |this| {
                                this.child(probe::named(
                                    controls::bar_button("files", assets::PANEL_RIGHT, theme)
                                        .selected(self.files.open)
                                        .tooltip(widgets::tip("Files and changes", None, tip_keys("toggle-files", "\u{2318}B"), theme))
                                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_files(window, cx)))
                                        .on_mouse_down(MouseButton::Right, self.hide_on_right_press("files", cx)),
                                    || "files".to_string(),
                                ))
                            })
                            .child(
                                div()
                                    .relative()
                                    .flex_none()
                                    .child(probe::named(
                                        controls::bar_button("bar-more", assets::MORE, theme)
                                            .selected(menu_open)
                                            .opens_list(menu_open)
                                            .tooltip(widgets::tip("More", None, None, theme))
                                            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                                                this.open_more_menu(event.position(), window, cx);
                                            })),
                                        || "bar-more".to_string(),
                                    ))
                                    .children(news_dot),
                            ),
                    ),
            )
    }

    /// What the bar keeps for the person's own flows, next to the search: a new task (a worktree of its own, and an agent started in
    /// it), and ONE door to the agents' overview, which opens the form that was used last (the Board the first time) with the number of
    /// what waits for the person said on it in words and in the colour of what it is, and no fill. The Grid is one of the four forms
    /// (the switch inside the overview), and the key `Show All Tabs` and its palette line still open it. The browser, the
    /// schedules and the rest are in the bar's one menu (`bar_menu.rs`). `new_task_on` and `board_on` say which of the two is drawn: a
    /// person may hide either (`chrome_buttons`), and the room may take them away.
    fn cockpit_strip(&self, alerts: Alerts, new_task_on: bool, board_on: bool, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let remote = self.machine.is_some();
        let open = self.door_is_open(Door::Board);
        let ink = controls::ink(if open { controls::State::Active } else { controls::State::Rest }, &theme);
        let count = alerts.badge().map(|text| {
            probe::named(
                div()
                    .flex_none()
                    .text_size(px(11.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(if alerts.urgent() { theme.warn } else { theme.text_dim })
                    .child(SharedString::from(text)),
                || "bar-board-badge".to_string(),
            )
        });
        // The same button as the others are, which grows by the width of its number when it has one.
        let board = div()
            .id("bar-board")
            .h(px(design::rhythm::CONTROL))
            .min_w(px(design::rhythm::CONTROL))
            .px(px(5.0))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(controls::XS))
            .rounded(px(design::R_CONTROL))
            .cursor_pointer()
            .when(open, |this| this.selected_tone(&theme, Tone::Ground));
        let board = controls::lit_on(board, ElementId::from("bar-board"), open, design::R_CONTROL, Tone::Ground, &theme, window, cx);
        let board = probe::named(
            board
                .child(glyph(BOARD_ICON, controls::ICON, ink))
                .children(count)
                .tip_beside(door_tip(self.overview_last, alerts, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_board(window, cx)))
                .on_mouse_down(MouseButton::Right, self.hide_on_right_press("bar-board", cx)),
            || "bar-board".to_string(),
        );
        let new_task = controls::bar_button("bar-new-task", NEW_TASK_ICON, theme)
            // The click says why when it is on another computer: a task is made on this Mac.
            .disabled(remote)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open_new_task(window, cx)))
            .on_mouse_down(MouseButton::Right, self.hide_on_right_press("bar-new-task", cx));
        let new_task = if remote {
            new_task.tooltip(widgets::tip("New task", Some("Tasks are made on this Mac"), None, theme))
        } else {
            new_task.tooltip(widgets::tip_for_icon("New task", None, theme))
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::rhythm::BETWEEN_BUTTONS))
            .children(new_task_on.then(|| probe::named(new_task, || "bar-new-task".to_string())))
            .children(board_on.then_some(board))
    }

    /// The project a tab is in: that of the pane in front of it, or else of
    /// any pane it has.
    pub(super) fn tab_project(&self, tab: &Tab) -> Option<&Found> {
        let of = |id: &PaneId| self.panes.get(id).and_then(|pane| pane.project.as_ref());
        of(&self.float.lead(tab)).or_else(|| self.float.panes(tab).iter().find_map(of))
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

    /// Whether the tab at `ix` is folded away: its project is folded, and it is not the one in front.
    pub(super) fn tab_folded(&self, ix: usize) -> bool {
        ix != self.active
            && !self.tabs.get(ix).is_some_and(|tab| tab.pinned)
            && self.tab_root_at(ix).is_some_and(|root| self.folded.contains(&root))
    }

    /// What the strip shows: each tab, or one chip for the tabs of a folded project that stand together.
    pub(super) fn strip_items(&self) -> Vec<tabs::Item> {
        // A pinned tab is never folded into a chip: it is small already, and stands where it was pinned.
        let roots: Vec<Option<&Path>> =
            self.tabs.iter().map(|tab| if tab.pinned { None } else { self.tab_group(tab) }).collect();
        tabs::strip_items(&roots, self.active, |root| self.folded.contains(root))
    }

    /// Brings the chip of the tab at `ix` into view in the strip (the chip that stands for it, if it is folded).
    pub(super) fn scroll_to_tab(&self, ix: usize) {
        // The chips of the pinned tabs are in a row of their own, so the place in the strip is among the others.
        let pinned = self.tabs.iter().take_while(|tab| tab.pinned).count();
        let slot = tabs::slot_of(&self.strip_items(), ix).unwrap_or(ix);
        if let Some(slot) = slot.checked_sub(pinned) {
            self.tab_scroll.scroll_to_item(slot);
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
            self.say_here("Nothing to fold it into: all the tabs are of this project".to_string(), true, cx);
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
            None => self.say_here("This tab is not in a project: there is nothing to fold it with".to_string(), true, cx),
        }
    }

    /// Folds the tabs of every project but the one the tab in front is of, each into its one chip (`build96`, t4). The project of the tab in
    /// front stays open wherever that tab stands, so the keyboard is never in a tab that is folded away and none has to be moved to; a tab that
    /// is in no project has no chip to be folded into. With no other project to fold it says so.
    pub(super) fn fold_all_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let front = self.tab_root_at(self.active);
        let mut others: Vec<PathBuf> = Vec::new();
        for ix in 0..self.tabs.len() {
            let Some(root) = self.tab_root_at(ix) else { continue };
            if Some(&root) != front.as_ref() && !self.folded.contains(&root) && !others.contains(&root) {
                others.push(root);
            }
        }
        if others.is_empty() {
            self.say_here("There is no other project to fold".to_string(), false, cx);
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

    /// The same room in the window's own points, which is what the gap a folded strip takes back and a chip's room are made of.
    fn strip_room_real(&self) -> f32 {
        f32::from(self.tab_scroll.bounds().size.width) + self.spare.get()
    }

    /// What the list of all tabs takes of the strip's room while it stands, in the window's own points: the gap before it and its width
    /// as it was last drawn (`ALL_TABS_ROOM` at the scale, which is that for one digit, until it has been).
    pub(super) fn chip_room_real(&self) -> f32 {
        match self.chip_width.get() {
            width if width > 0.0 => width + crate::scale::lens(controls::SM),
            _ => crate::scale::lens(tabs::ALL_TABS_ROOM),
        }
    }

    /// The same in design points, which is what the cells of the strip are made in (`tabs::strip_cell`).
    fn chip_room(&self) -> f32 {
        crate::scale::design(self.chip_room_real())
    }

    /// What each tab is called (`tab_label`: its whole name and its folder) and what the strip says of it. A tab with no twin says
    /// its name, and that is all. Tabs of one name are told apart by what each is for (the task its agent was asked), else by where
    /// each is, and by that only when it is not the same for them all (`tabs::strip_words`). The Board, the List and the Timeline name a
    /// tab by the title it says here (`tab_titles`), so that one tab has one name wherever it is told.
    pub(super) fn strip_tab_words(&self, agents: &[rail::Agent], cx: &gpui_kit::App) -> (Names, Names) {
        let labels: Names = (0..self.tabs.len()).map(|ix| self.tab_label(ix, cx)).collect();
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
            Some(found) => (projects::name_of(&found.root), found.branch),
            None => ("Projects".to_string(), None),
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
                    "Projects",
                    Some("Go to another project"),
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

    /// Height of the top bar (`44pt` when compact or in vertical sidebar mode, `116pt` when the horizontal thumbnail strip is expanded).
    pub(super) fn bar_height(&self) -> f32 {
        bar::strip_bar_height(!self.vertical() && self.strip_expanded)
    }
}

/// The picture of the Board button: columns of cards in a frame (the kit embeds only its default set, which has no kanban glyph, so
/// it is drawn in `assets`).
const BOARD_ICON: &str = assets::KANBAN;
/// A new task is written to an agent: the pen on a square. The branch is the picture of a branch.
const NEW_TASK_ICON: &str = assets::SQUARE_PEN;

/// The line under the Grid's name in the door's tip. It does not change with what waits for the person (the number is on the glyph),
/// because the Grid's tip is the one that carries a key, and a tip with a key cap takes its words as they are written.
const GRID_LINE: &str = "Live pictures of every tab";

/// What the door's tip says: the name of the form that the press opens, the line under it, and the key that does the same (the Grid's:
/// Show All Tabs; the other forms have none, and say none).
#[derive(Debug, PartialEq)]
struct DoorWords {
    form: &'static str,
    line: String,
    key: Option<&'static str>,
}

/// The words of the door for `form`, the one that a press opens (`Workspace.overview_last`): under the name, what waits for the person
/// when something does, or else what the form is.
fn door_words(form: overview::ViewMode, alerts: Alerts) -> DoorWords {
    use overview::ViewMode;
    let said = |plain: &str| if alerts.total() == 0 { plain.to_string() } else { alerts.words() };
    let line = match form {
        ViewMode::Board => said("Agents by state"),
        ViewMode::List => said("Agents by state, as rows"),
        ViewMode::Timeline => said("Each agent's work over time"),
        ViewMode::Grid => GRID_LINE.to_string(),
    };
    let key = if form == ViewMode::Grid { Command::ShowAllTabs.shortcut() } else { None };
    DoorWords { form: form.title(), line, key }
}

/// The tip of the door for `form`. The Grid's has the key of Show All Tabs as a cap beside its name; the other forms have no key of their
/// own and show none (a key that went to another form than the press would be a lie).
fn door_tip(form: overview::ViewMode, alerts: Alerts, theme: Theme) -> impl Fn(&mut Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static {
    let words = door_words(form, alerts);
    move |window, cx| match words.key {
        Some(key) => widgets::tip(words.form, Some(GRID_LINE), Some(key.to_string()), theme)(window, cx),
        None => widgets::tip_with(words.form.to_string(), words.line.clone(), theme)(window, cx),
    }
}

/// How wide the fade is where the strip of tabs goes on past its edge.
const EDGE_FADE: f32 = 28.0;

/// The fade at one end of the strip, from the colour of the bar to nothing: what is beyond the edge goes into the bar and is not cut off.
fn edge_fade(ground: Hsla, at_start: bool) -> gpui_kit::Div {
    let clear = Hsla { a: 0.0, ..ground };
    let (from, to) = if at_start { (ground, clear) } else { (clear, ground) };
    let fade = div().absolute().top_0().bottom_0().w(px(EDGE_FADE)).bg(gpui_kit::linear_gradient(
        90.0,
        gpui_kit::linear_color_stop(from, 0.0),
        gpui_kit::linear_color_stop(to, 1.0),
    ));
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

/// Returns the height of the horizontal top bar (`44pt` at rest, `38pt` in the compact look (`design::top_row`), `116pt` when expanded).
pub fn strip_bar_height(expanded: bool) -> f32 {
    if expanded { STRIP_EXPANDED_HEIGHT } else { bar_row() }
}

/// How much of the bar's right end the window's three buttons take (`caption::room`, in design points), given how far a list at the right of the window holds the corner
/// (`edges_right`, nothing without one): a list that stands at the right edge has the buttons over its own head (`side_column` keeps that clear), and the bar ends short
/// of it, so the bar keeps nothing of its own clear there.
pub(super) fn bar_caption_room(edges_right: f32, caption: f32) -> f32 {
    if edges_right > 0.0 { 0.0 } else { caption }
}

/// Builds up to `MAX_STRIP_THUMB_CARDS` (`168x96pt`) live thumbnail cards around `active` for the horizontal tab strip
/// ONLY while `expanded` is true. When `expanded` is false, `build_one` is never invoked (`AGENTS.md`: when closed, nothing runs).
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
    fn the_cockpit_buttons_have_their_pictures_in_the_kits_set() {
        let icons = [BOARD_ICON, NEW_TASK_ICON];
        for path in icons {
            let svg = crate::assets::Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not in the kit's set"));
            let svg = std::str::from_utf8(&svg).unwrap();
            assert!(svg.contains("stroke=\"currentColor\"") && svg.contains("viewBox=\"0 0 24 24\""), "{path}");
        }
        assert_eq!(BOARD_ICON, assets::KANBAN, "the Board has its own glyph, not the kit's four panels");
        assert_eq!(NEW_TASK_ICON, assets::SQUARE_PEN, "a new task has the pen on a square, not the branch");
        let distinct: HashSet<&str> = icons.into_iter().collect();
        assert_eq!(distinct.len(), icons.len(), "no two of the buttons share a picture");
    }

    #[test]
    fn the_new_task_button_has_a_picture_that_is_not_a_branch_a_plus_or_a_pencil() {
        for other in [assets::GIT_BRANCH, assets::PLUS, assets::PENCIL, assets::KANBAN] {
            assert_ne!(NEW_TASK_ICON, other, "a new task has its own picture, not {other}");
        }
        assert!(NEW_TASK_ICON.starts_with("cursio/"), "{NEW_TASK_ICON} is drawn here");
    }

    #[test]
    fn the_door_says_what_waits_for_the_person_or_else_what_the_form_is() {
        use overview::ViewMode::{Board, Grid, List, Timeline};
        let (none, two, three) = (Alerts::default(), Alerts { asking: 2, review: 0 }, Alerts { asking: 0, review: 3 });
        assert_eq!(door_words(Board, none).line, "Agents by state");
        assert_eq!(door_words(Board, two).line, "2 tabs need you");
        assert_eq!(door_words(Board, three).line, "3 to review");
        assert_eq!(door_words(List, none).line, "Agents by state, as rows");
        assert_eq!(door_words(List, two).line, "2 tabs need you");
        assert_eq!(door_words(Timeline, none).line, "Each agent's work over time");
        assert_eq!(door_words(Timeline, three).line, "3 to review");
        // The Grid's tip has a key cap, and takes its line as it is written: the number is on the glyph.
        assert_eq!((door_words(Grid, none).line, door_words(Grid, two).line), (GRID_LINE.to_string(), GRID_LINE.to_string()));
    }

    #[test]
    fn the_door_names_the_form_a_press_opens_and_only_the_grid_has_a_key_to_say() {
        use overview::ViewMode::{Board, Grid, List, Timeline};
        let none = Alerts::default();
        for (form, name) in [(Board, "Board"), (List, "List"), (Timeline, "Timeline"), (Grid, "Grid")] {
            assert_eq!(door_words(form, none).form, name, "the tip names the form, in the window's own word for it");
        }
        // The key of Show All Tabs goes to the Grid from any form, so it is said where the press does the same and nowhere else.
        assert_eq!(door_words(Grid, none).key, Command::ShowAllTabs.shortcut());
        assert_eq!(door_words(Grid, none).key, Some("⇧⌘\\"));
        for form in [Board, List, Timeline] {
            assert_eq!(door_words(form, none).key, None, "{form:?} has no key of its own");
        }
    }

    #[test]
    fn strip_bar_height_expands_from_44pt_compact_to_116pt_gallery_of_168x96_cards() {
        assert_eq!(strip_bar_height(false), 44.0);
        assert_eq!(strip_bar_height(true), 116.0);
        assert_eq!((STRIP_THUMB_WIDTH, STRIP_THUMB_HEIGHT), (168.0, 96.0));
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
        assert_eq!(strip_bar_height(expanded), 116.0);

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
