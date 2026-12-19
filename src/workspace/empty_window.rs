//! The window with no tab (t4, `build65_tabs_park_splits_dnd`). Closing the last tab used to end the app. Now the window stays and says so:
//! a ring with the mark of what a new tab opens in it, `No tabs open`, and two buttons (since
//! `build77_thread_first`): New Thread, which is what Cmd-T does, filled, and New Terminal beside it, quiet, with its own key (Option and
//! Command and T; `new_tab = "terminal"` swaps the two). A third thing stands under them, quieter, a word with nothing round it: `Open
//! repository...` (b873), for a person who begins with an address. The palette opens either as well. Where motion is wanted the card rises into place
//! when the window comes to this, and two faint rings go out of the one about the mark, slowly, one half of a cycle after the other. Nothing
//! is kept for it: a window that is quit empty opens with a fresh first tab next time, an empty Thread or the shell of `new_tab = "terminal"`
//! (`restore` makes one when no tab was saved: `Workspace::open_first_tab`).
//!
//! Since `design32_new_tab_start_page` the window shows the new tab's PAGE (`chat_ui::start_page`) in place of that card wherever an agent can be chosen: the same tiles,
//! chips and keys as a new tab, with `empty-reopen` at its foot; the card above is what is left where no agent is installed to choose from.
//!
//! Since `build156_when_things_go_away` (D1 to D3) the window has a quiet button under the two that brings the closed tab back
//! (`empty-reopen`, drawn only while a closed tab is kept), and keeps its bar (Sessions, the plus, the search: `empty_window_bar.rs`), with the menu of the
//! plus and Customize View under it (`sidebar.menu` is drawn here too).

use super::*;
use crate::design::{Form, Shaped};

/// The ring about the terminal mark (the mark is `controls::ICON_LARGE`), and how far a ripple goes beyond the ring before it is gone.
const RING: f32 = 56.0;
pub(super) const RIPPLE_REACH: f32 = 28.0;
/// A ripple takes this long to leave the ring.
pub(super) const RIPPLE: Duration = Duration::from_millis(3000);
/// The animation of the ripples: one `RIPPLE` long, repeated, and drawn at the pace of the pulse (`widgets::Motion::PULSE_FPS`, 24 a second, and fewer on a
/// Mac that saves power: `widgets::Motion::paced`). GPUI's `repeat` alone asks for a frame at every refresh of the display, 60 or 120 a second, and each frame
/// is a redraw of the whole window, for as long as it has no tab; a ripple goes 28 points in 3 seconds, so a frame of 24 a second moves it by less than half a
/// point (fix104 g2).
pub(super) fn ripple_pace() -> Animation {
    Animation::new(RIPPLE).repeat().with_max_fps(widgets::Motion::paced(widgets::Motion::PULSE_FPS))
}
/// What the card does when the window comes to be empty: it rises this far in this long.
const RISE: Duration = Duration::from_millis(400);
const RISE_FROM: f32 = 12.0;

/// The keys that the two buttons of the empty window say, the first button's and then the other kind's: the key of New Tab, which the first one runs, and the key
/// of the command of the other kind (New Terminal where a new tab is a Thread, New Thread where `new_tab` says `terminal`). `keys_or` says the key of a command
/// as the system does (`keymap::live::keys_or`: the Mac's words as they were, and on a PC what the window binds there, or none for a command that has no key
/// there), and it is a parameter so that one test says which command each button asks for.
pub(super) fn empty_keys(
    thread_first: bool,
    keys_or: impl Fn(&'static str, &'static str) -> Option<&'static str>,
) -> (Option<&'static str>, Option<&'static str>) {
    let other = if thread_first { keys_or("new-terminal", "\u{2325}\u{2318}T") } else { keys_or("new-thread", "\u{2325}\u{2318}N") };
    (keys_or("new-tab", "\u{2318}T"), other)
}

/// How far a ripple has gone (0 at the ring, 1 where it is gone) and how strong it still is, `at` this moment of the cycle (0 to 1) for the
/// ripple that starts `late` of a cycle after the first. It fades as it goes, and by the end there is nothing left of it to see.
pub(super) fn ripple(at: f32, late: f32) -> (f32, f32) {
    let way = (at + late).fract();
    (way, (1.0 - way).powi(2) * 0.5)
}

/// The actions of the keys and the menus that the window with no tab does NOT hear, by the action's name, and why. Every other one that a key or
/// a menu line can send is heard: by `render_empty` (the handlers of the window with tabs, the same functions), or by the shell's own root
/// (`Shell::render`: Settings, Diagnostics, Welcome, Minimize, Zoom, Full Screen, Close Pane for a sheet and, with none over the window, for the window itself, Quit, the other computer), or is the application's
/// (`app::run`: Hide, About ...). `empty_window_keys_tests` asks the real window for each action that the key map and the menus offer, so an
/// action that is added later and is heard by neither shows up there as a choice: heard here, or named here with its reason. Only that test
/// reads the list, so it is not in the program that runs.
#[cfg(all(test, feature = "offscreen"))]
pub(super) const NOT_HEARD: &[(&str, &str)] = &[
    ("CloseTab", "there is no tab to close"),
    ("RenameTab", "there is no tab to rename"),
    ("PinTab", "there is no tab to pin"),
    ("SplitRight", "there is no pane to split"),
    ("SplitDown", "there is no pane to split"),
    ("SplitBestFit", "there is no pane to split"),
    ("SplitLeft", "there is no pane to split"),
    ("SplitUp", "there is no pane to split"),
    ("GoToRecentPane", "there is no pane to go back to"),
    ("GoToRecentPaneInTab", "there is no pane to go back to"),
    ("FocusBackInWindow", "there is no pane to go back to"),
    ("FocusBackInTab", "there is no pane to go back to"),
    ("NextTab", "there is no tab to go to"),
    ("PreviousTab", "there is no tab to go to"),
    ("OpenRecentAgents", "there is no agent to go to"),
    ("OpenLeastRecentAgents", "there is no agent to go to"),
    ("SelectTab", "there is no tab to go to"),
    ("ShowAllTabs", "there is no tab to put on the Board"),
    ("MoveTabLeft", "there is no tab to move"),
    ("MoveTabRight", "there is no tab to move"),
    ("MoveTabUp", "there is no tab to move"),
    ("MoveTabDown", "there is no tab to move"),
    ("ToggleTabList", "no list of tabs is drawn in this window"),
    ("OpenTabs", "its list is the open tabs, and none is open: an empty box that could not say so without a new word"),
    ("OpenNotices", "the list is drawn over the panes, as the list of newer versions is: this window draws neither, and the palette does not list it here"),
    ("FocusNextPane", "there is no pane to go to"),
    ("FocusPreviousPane", "there is no pane to go to"),
    ("EqualizePanes", "there is no pane to even out"),
    ("ParkPane", "there is no pane to put away"),
    ("ParkedPanes", "there is no pane, and no hand of parked panes is drawn in this window"),
    ("ZoomPane", "there is no pane to fill the tab"),
    ("ZenMode", "there is no pane to keep a view of"),
    ("NextAttention", "there is no pane here that asks for anything"),
    ("NextAgent", "there is no agent to go to: no tab is open (b3590)"),
    ("PreviousAgent", "there is no agent to go to: no tab is open (b3590)"),
    ("IncreaseFontSize", "the text of the terminals: there is no terminal to show it"),
    ("DecreaseFontSize", "the text of the terminals: there is no terminal to show it"),
    ("ResetFontSize", "the text of the terminals: there is no terminal to show it"),
    ("OpenFind", "there is no pane to search"),
    ("QuickLook", "there is no pane to read the links of"),
    ("OpenScreenLink", "there is no pane to read the links of"),
    ("FindNext", "there is no pane to search"),
    ("FindPrevious", "there is no pane to search"),
    ("ClearScreen", "a terminal's own action: there is no terminal"),
    ("OpenHistory", "the row that is picked is typed into the pane in front: there is none"),
    ("InsertRecentPath", "the path that is picked is typed into the pane in front: there is none"),
    ("AskAgent", "it asks about what is selected in a pane: there is none"),
    ("StopAgent", "there is no Thread to stop"),
    ("RunCommand", "a key that a person gave to a command of the palette that the table of keys writes no row for: what a command does with no tab to act on is the palette's to say there"),
    ("ToggleFiles", "the panel of the files and the changes of a pane's folder is not drawn in this window"),
    ("ToggleFilesFill", "the panel of the files and the changes is not drawn in this window"),
    ("FindFile", "it puts the keyboard in a search field of that panel, which is not drawn: Cmd-T would not be heard after it"),
    ("FocusFiles", "the panel of the files and the changes is not drawn in this window"),
    ("FocusChanges", "the panel of the files and the changes is not drawn in this window"),
    ("FocusSessions", "the sessions of a project are not drawn in this window (the bar's Sessions button opens the same sessions in the one search, as Shift-Cmd-S does)"),
    ("ToggleSessions", "the sessions of a project are not drawn in this window (the bar's Sessions button opens the same sessions in the one search, as Shift-Cmd-S does)"),
    ("ContextMenu", "nothing in this window has a menu of its own"),
    ("MovePaneLeft", "there is no pane to move"),
    ("MovePaneRight", "there is no pane to move"),
    ("MovePaneUp", "there is no pane to move"),
    ("MovePaneDown", "there is no pane to move"),
    ("ResizePaneLeft", "there is no divider to move"),
    ("ResizePaneRight", "there is no divider to move"),
    ("ResizePaneUp", "there is no divider to move"),
    ("ResizePaneDown", "there is no divider to move"),
    ("FocusPaneLeft", "there is no pane to go to"),
    ("FocusPaneRight", "there is no pane to go to"),
    ("FocusPaneUp", "there is no pane to go to"),
    ("FocusPaneDown", "there is no pane to go to"),
    ("PopOutPane", "there is no pane to pop out"),
    ("AskOnTheSide", "it asks beside the Thread in front (build48): there is none"),
    ("NextUnviewed", "it goes to the next file of a review, which is the Changes panel's and that panel is not drawn in this window (build49)"),
    ("GoBack", "there is no place to go back to: no tab is open (build99)"),
    ("GoForward", "there is no place to go forward to: no tab is open (build99)"),
    ("FocusNextArea", "there is no area to go to: no tab is open, and no list, panel or pane is drawn (build99)"),
    ("FocusPreviousArea", "there is no area to go to: no tab is open, and no list, panel or pane is drawn (build99)"),
    ("SwitchForm", "there is no pane to switch: no tab is open (build133)"),
    ("UndoArchive", "the Sessions list that an archive is made in is not drawn in this window, so no archive waits to be taken back (b3724)"),
    ("RedoArchive", "the Sessions list that an archive is made in is not drawn in this window, so no undo of an archive waits to be put away again (b3604)"),
    ("SearchInFiles", "it looks through the files of the folder that a pane is in: there is no pane, and no folder"),
    ("NextSearchResult", "it goes through the lines that a search of a pane's folder found: there is no pane, and nothing was searched"),
    ("PreviousSearchResult", "it goes through the lines that a search of a pane's folder found: there is no pane, and nothing was searched"),
    ("OpenGallery", "it lists the pictures of the Thread in front: there is no pane, and so no Thread"),
    ("ToggleActivityFilter", "it turns over the filter of the tab list, and the window with no tab has no tabs to filter (b2515)"),
    ("GlanceAtBar", "no list of tabs, strip of tabs or top buttons that hide is drawn in this window, so there is nothing to bring"),
    ("GlanceAtHeads", "there is no pane in this window, so there is no head to draw whole"),
    ("OpenBranchPicker", "the list of branches is the Changes panel's, and the panel is not drawn in this window"),
    ("MarkAsUnread", "there is no pane to mark as unread: no tab is open (b4146)"),
];

impl Workspace {
    /// Whether no tab is open: the window shows `render_empty` and nothing else.
    pub fn is_empty_window(&self) -> bool {
        self.tabs.is_empty()
    }

    /// The last tab was closed and the window stays. Nothing is in front now, so the keyboard goes to the window's own handle (it is where
    /// Cmd-T and the palette's key are heard), and the title is the app's.
    pub(crate) fn rest_empty(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active = 0;
        self.sidebar.menu = None;
        window.focus(&self.empty_focus, cx);
        self.sync_window_title(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// What the window says under its title, where the tab that it had is out in a window of its own (`move_pane_to_window`): that it is there and what brings it back. Left empty by
    /// that move, a window that said nothing was read as the agent being gone. A window whose tabs were all closed says nothing: its title says it, and its buttons say what to do.
    pub(super) fn empty_first_sentence(&self) -> Option<&'static str> {
        match self.moved.len() {
            0 => None,
            1 => Some(tr!("The tab is in a window of its own: closing that window brings it back.")),
            _ => Some(tr!("The tabs are in windows of their own: closing a window brings its tab back.")),
        }
    }

    /// What the window looks like with no tab: the mark, what happened, one thing to do, and the line at the foot where the window says what
    /// it just did (b341: `say_here` has no pane to speak in the corner of here, and it was silent).
    pub(super) fn render_empty(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        // No card is drawn here, and the line at the foot stands where it always stood over the ground of the window (`one_surface.rs`).
        self.surface.set(one_surface::Surface::GROUND);
        // The window's three buttons, where they are hidden at rest and come as a pill (`empty_window_bar.rs`): decided before the bar is made, which keeps clear of what they take.
        let chrome = self.empty_chrome(window, cx);
        let (viewport, bar_h) = (window.viewport_size(), self.bar_height());
        let area = Rect::new(
            INSET,
            bar_h,
            (f32::from(viewport.width) - 2.0 * INSET).max(0.0),
            (f32::from(viewport.height) - bar_h - INSET).max(0.0),
        );
        let notice = self.render_notice(area, cx);
        // The sheet that makes an assistant (`assistant_sheet.rs`), which the tile `New assistant…` of this window's page and the line of the menu of the plus open: over the page, as it is over
        // the panes of a window with tabs. Without it here the sheet would be open and nothing of it drawn.
        let sheet = self.render_assistant_sheet((f32::from(viewport.width), f32::from(viewport.height)), window, cx);
        // Where there is an agent to choose the window shows the new tab's PAGE (`start_page`, `start_tab`): the page is the whole of what the window has to say, with the
        // window's own keyboard handle. Where there is none (no agent is installed), where `new_tab` says a new tab is a Terminal and in the window of another computer (what
        // a new tab is made of there is not known from here) the card that it always had stays, with its two buttons.
        let asks_for_a_page = self.machine.is_none() && self.config.new_tab() == crate::config::NewTabOpens::Thread;
        let page = (asks_for_a_page && !crate::chat_ui::start_page::tiles(&self.start_list_for_new_tab(super::start_directory().as_deref())).is_empty()).then(|| self.empty_page_for(window, cx));
        let paged = page.is_some();
        let body = match page {
            Some(page) => self.empty_page_body(page, bar_h, cx),
            None => self.empty_card(bar_h, cx),
        };
        div()
            .size_full()
            .relative()
            .key_context("Workspace")
            .when(!paged, |root| root.track_focus(&self.empty_focus))
            .on_action(cx.listener(Self::on_new_tab))
            .on_action(cx.listener(Self::on_new_terminal))
            .on_action(cx.listener(Self::on_toggle_palette))
            // The page of the keys is the palette's own list, drawn by the same `self.palette` below (b3579 put the action in the key map and in the menu, and this window did not hear it).
            .on_action(cx.listener(Self::on_show_keyboard_shortcuts))
            // What else a key or a menu line can ask of a window with no tab, by the handlers of the window with tabs (`NOT_HEARD` has the
            // rest, with its reasons; Settings, Welcome, Minimize, Zoom and Full Screen are the shell's own and heard above this).
            .on_action(cx.listener(Self::on_toggle_appearance))
            .on_action(cx.listener(Self::on_reopen_closed_tab))
            .on_action(cx.listener(Self::on_zoom_interface_in))
            .on_action(cx.listener(Self::on_zoom_interface_out))
            .on_action(cx.listener(Self::on_zoom_interface_reset))
            .on_action(cx.listener(Self::on_open_projects))
            .on_action(cx.listener(Self::on_open_sessions))
            .on_action(cx.listener(Self::on_new_thread))
            .on_action(cx.listener(Self::on_new_thread_on_computer))
            .on_action(cx.listener(Self::on_customize_view))
            .on_action(cx.listener(Self::on_place_tabs))
            .on_action(cx.listener(Self::on_pick_scheme))
            .on_action(cx.listener(Self::on_style_panes))
            .on_action(cx.listener(Self::on_style_interface))
            // The update that waits is the window's own, tabs or none (`update_window.rs`, b3538).
            .on_action(cx.listener(Self::on_install_update_when_idle))
            // The ear of the pill (`chrome_pill.rs`): the pointer at the top right corner, a press, the pointer leaving; none unless the buttons are asked to show on hover, and none
            // on a Mac, whose buttons this window leaves where they are.
            .children(crate::caption::windows_window().then(|| self.chrome_ears(cx)).flatten())
            // The bar stays, with the buttons that have a door here, and its free part is where the window is taken by (`empty_window_bar.rs`).
            .child(self.empty_bar(bar_h, window, cx))
            .child(body)
            .children(notice)
            .children(sheet)
            // The window's buttons that came under the pointer: over the page and the bar, under every menu and sheet.
            .children(chrome.and_then(|frame| self.render_chrome_pill(frame, cx)))
            // The list of the closed tabs under the plus, and Customize View, are the menu of the bar as they are with tabs.
            .children(self.sidebar.menu.as_ref().map(|menu| self.render_tab_menu(menu, cx)))
            .children(self.palette.clone())
    }

    /// The page in the window with no tab: it fills the part under the bar, and the one quiet way back for the tab that was closed (`empty-reopen`, drawn only while a closed tab
    /// is kept) stands at its foot. The window's name for the whole is `empty-window`, as the card had it.
    fn empty_page_body(&self, page: Entity<crate::chat_ui::start_page::StartPage>, bar_h: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        probe::named(
            div()
                .absolute()
                .top(px(bar_h))
                .left_0()
                .right_0()
                .bottom_0()
                .flex()
                .flex_col()
                .items_center()
                .child(div().flex_1().min_h_0().w_full().child(page))
                .children(self.empty_reopen(cx).map(|reopen| div().flex_none().pb(px(16.0)).child(reopen))),
            || "empty-window".into(),
        )
        .into_any_element()
    }

    /// The card of the window with no tab where no agent is installed: the mark, what happened, one thing to do, two buttons and the way back for the closed tab.
    fn empty_card(&mut self, bar_h: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let animated = widgets::moves() && !widgets::step_mode();
        // The ripples go out of the ring and fade: two of them, the second half a cycle after the first.
        let ripples = div().absolute().top_0().left_0().size_full();
        let ripples = if animated {
            ripples
                .with_animation("empty-ripple", ripple_pace(), move |holder, at| {
                    holder.children([0.0, 0.5].map(|late| {
                        let (way, strength) = ripple(at, late);
                        let reach = way * RIPPLE_REACH;
                        div()
                            .absolute()
                            .left(px(-reach))
                            .top(px(-reach))
                            .size(px(RING + 2.0 * reach))
                            .shaped(Form::Round)
                            .border_1()
                            .border_color(theme.text_faint.opacity(strength))
                    }))
                })
                .into_any_element()
        } else {
            ripples.into_any_element()
        };
        // What the key of New Tab opens comes first, filled; the other kind stands beside it, quiet, with its own key. The first keeps the
        // name that the one button had (`empty-new-tab`), so that a script that clicks it still does; the other is named by its kind.
        let thread_first = self.config.new_tab() == crate::config::NewTabOpens::Thread;
        let (first_keys, other_keys) = empty_keys(thread_first, crate::keymap::live::keys_or);
        let (first, second) = if thread_first {
            ((tr!("New Thread"), first_keys), (tr!("New Terminal"), other_keys, "empty-new-terminal", Command::NewTerminal))
        } else {
            ((tr!("New Terminal"), first_keys), (tr!("New Thread"), other_keys, "empty-new-thread", Command::NewChat))
        };
        let mark = div()
            .relative()
            .size(px(RING))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(ripples)
            .child(div().absolute().top_0().left_0().size_full().shaped(Form::Round).border_1().border_color(theme.text_faint))
            .child(glyph(if thread_first { assets::CHAT } else { assets::TERMINAL }, controls::ICON_LARGE, theme.text_dim));
        let hint = |keys: Option<&'static str>| keys.map(|keys| div().ml(px(6.0)).opacity(0.7).child(keys));
        let first_button = probe::named(
            widgets::button("empty-new-tab", first.0, widgets::Kind::Primary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.run_command(Command::NewTab, window, cx)))
                .children(hint(first.1)),
            || "empty-new-tab".into(),
        );
        let (second_label, second_keys, second_name, second_command) = second;
        let second_button = probe::named(
            widgets::button(second_name, second_label, widgets::Kind::Secondary, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.run_command(second_command, window, cx)))
                .children(hint(second_keys)),
            || second_name.into(),
        );
        // The third thing, quieter than the two: a word with nothing round it until it is pointed at, for a person who begins with an address.
        let repository_button = probe::named(
            // words-allow: The owner's own words for the command (b873, R24), as the palette says them: the person begins with a repository's address
            widgets::button("empty-open-repository", tr!("Open repository\u{2026}"), widgets::Kind::Quiet, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.run_command(Command::OpenRepository, window, cx))),
            || "empty-open-repository".into(),
        );
        let card = probe::named(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .child(mark)
                .child(
                    div()
                        .mt(px(6.0))
                        .text_size(px(15.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child(tr!("No tabs open")),
                )
                // Where the tab went, when it is out in a window of its own: nothing else is said, the title and the buttons say the rest.
                .children(
                    self.empty_first_sentence().map(|sentence| div().max_w(px(440.0)).text_center().text_size(px(12.5)).text_color(theme.text_dim).child(sentence)),
                )
                .child(div().mt(px(8.0)).flex().items_center().gap(px(10.0)).child(first_button).child(second_button))
                // The way back for the tab that was closed, quiet under the two buttons that make a new one (there is none to give back: no button).
                .children(self.empty_reopen(cx))
                // Then the third thing, quieter than the two: a word with nothing round it until it is pointed at, for a person who begins with an address.
                .child(repository_button),
            || "empty-window".into(),
        );
        let card = widgets::eased(widgets::moves(), card, "empty-rise", RISE, |card: gpui_kit::Div, done| {
            let way = widgets::settle(done);
            card.opacity(way).mt(px((1.0 - way) * RISE_FROM))
        });
        div()
            .absolute()
            .top(px(bar_h))
            .left_0()
            .right_0()
            .bottom_0()
            .pb(px(bar_h / 2.0))
            .flex()
            .items_center()
            .justify_center()
            .child(card)
            .into_any_element()
    }
}
