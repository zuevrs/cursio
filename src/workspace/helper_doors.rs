//! The doors between a helper and its Manager's tab (`design38_helpers_fold`, Form B). A helper that has a tab of its own says whose it is in its head, by the chip
//! `<arrow> <Manager>`, and a press goes to the Manager's pane; a helper that stands beside its Manager, in the Manager's tab, has the button `To tab` in its head,
//! which takes it out into a tab of its own (`break_pane_out`); and the menu of a helper's tab has the line `Show beside <Manager>` (`bring_beside`, in `move_pane.rs`).
//! What the head has of them is told to its width arithmetic as two numbers (`HeaderChips::parent_chars`, `to_tab`), and drawn here.

use super::*;
use crate::{design, family};
use crate::design::Shaped;

/// The most letters of a Manager's name that the chip counts: a longer name is cut by the chip.
pub(super) const PARENT_LETTERS: usize = 14;
/// What the chip takes besides the letters of the name: its padding at both ends, the arrow and the gap after it.
pub(super) const PARENT_BASE: f32 = 30.0;
/// What the button `To tab` takes: its padding at both ends, the picture, the gap and the two words.
pub(super) const TO_TAB_WIDTH: f32 = 68.0;
/// The words of the button, and of the line of the pane's menu that takes its place.
pub(super) const TO_TAB_WORDS: &str = tr_const!("To tab");

/// What the head of a pane has for the pane that began it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Doors {
    /// The Manager stands in another tab: the head says whose helper the pane is, and a press goes to the Manager's pane.
    Parent { manager: PaneId, name: String },
    /// The pane stands in the tab of its Manager, beside it: the head has the way back to a tab of its own.
    ToTab,
}

impl Workspace {
    /// The pane of this window that began the pane `id`: its Manager. None for a pane that nobody here began, or whose Manager is gone.
    pub(super) fn manager_of_pane(&self, id: PaneId) -> Option<PaneId> {
        self.session.parent_pane(id).filter(|parent| *parent != id && self.panes.contains_key(parent) && self.tab_of_pane(*parent).is_some())
    }

    /// The door that the pane `helper` has between its tab and its Manager's: `Beside` while it has a tab of its own and the Manager stands in another, `ToTab` while it stands in
    /// the Manager's tab with other panes. None for a pane that nobody here began and for a lone pane in the Manager's tab. The head of the pane, the roster of its Manager (in the
    /// head of a Terminal Manager and over the field of a Thread) and the lines of the family's menu all read this one answer.
    pub(super) fn helper_door(&self, helper: PaneId) -> Option<family::Door> {
        let manager = self.manager_of_pane(helper)?;
        let (mine, theirs) = (self.tab_of_pane(helper)?, self.tab_of_pane(manager)?);
        if mine != theirs {
            return Some(family::Door::Beside);
        }
        (self.float.panes(&self.tabs[mine]).len() > 1).then_some(family::Door::ToTab)
    }

    /// What the head of the pane `id` has of its Manager (see `Doors`).
    pub(super) fn head_doors(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Doors> {
        match self.helper_door(id)? {
            family::Door::Beside => {
                let manager = self.manager_of_pane(id)?;
                Some(Doors::Parent { manager, name: self.pane_name(manager, cx) })
            }
            family::Door::ToTab => Some(Doors::ToTab),
        }
    }

    /// The pane that a press on the chip goes to: the Manager's tab comes to the front, and its pane has the keyboard.
    pub(super) fn go_to_manager(&mut self, manager: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = self.tab_of_pane(manager) {
            if ix != self.active {
                self.select_tab_at(ix, window, cx);
            }
            self.focus_pane(manager, window, cx);
        }
    }

    /// The chip in the head of a helper that has a tab of its own: an arrow that points up, and the name of its Manager. A press goes to the Manager.
    pub(super) fn parent_chip(&self, id: PaneId, manager: PaneId, name: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let quiet = design::quiet(&theme);
        probe::named(
            div()
                .id(("pane-parent", id))
                .flex_none()
                .h(px(18.0))
                .px(px(7.0))
                .flex()
                .items_center()
                .gap(px(4.0))
                .shaped(crate::design::Form::Chip)
                .cursor_pointer()
                .bg(quiet.fill)
                .map(|chip| crate::controls::fade_fill_with_press(chip, quiet.hover))
                .active(move |style| style.bg(quiet.pressed))
                .text_size(px(11.0))
                .text_color(theme.text_dim)
                .tooltip(widgets::tip_of(tr_f!("Began by {name}", name = name), Some(tr!("A press goes to it")), theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.go_to_manager(manager, window, cx);
                }))
                .child(glyph(assets::ARROW_DOWN, controls::ICON_SMALL, theme.text_dim).with_transformation(gpui_kit::Transformation::rotate(gpui_kit::percentage(0.5))))
                .child(div().max_w(px(PARENT_LETTERS as f32 * 5.8)).truncate().child(SharedString::from(name.to_string()))),
            move || format!("pane-parent-{id}"),
        )
        .into_any_element()
    }

    /// The button in the head of a helper that stands beside its Manager: it takes the pane out into a tab of its own, which the list then has under the Manager's row.
    pub(super) fn to_tab_button(&self, id: PaneId, menu_open: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let quiet = design::quiet(&theme);
        probe::named(
            div()
                .id(("pane-to-tab", id))
                .flex_none()
                .h(px(20.0))
                .px(px(8.0))
                .flex()
                .items_center()
                .gap(px(4.0))
                .shaped(crate::design::Form::Chip)
                .cursor_pointer()
                .bg(quiet.fill)
                .map(|chip| crate::controls::fade_fill_with_press(chip, quiet.hover))
                .active(move |style| style.bg(quiet.pressed))
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(theme.text_dim)
                .when(!menu_open, |button| button.tooltip(widgets::tip(tr!("Break pane out to a tab"), Some(tr!("It is listed under its Manager's row")), None, theme)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.break_pane_out(id, window, cx);
                }))
                .child(glyph(assets::OPEN, controls::ICON_SMALL, theme.text_dim))
                .child(tr!(TO_TAB_WORDS)),
            move || format!("pane-to-tab-{id}"),
        )
        .into_any_element()
    }
}
