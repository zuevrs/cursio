//! The name a person gives a pane (`Rename pane…`).
//!
//! It is the person's own word for the pane, and it wins wherever the pane is called: the title of its head, the lines of menus and notes that name a pane
//! (`Workspace::pane_name`), and the search, which finds the tab that holds the pane by it. A tab keeps its own name (`Tab::name`) and the name that a program
//! began its pane with (`Pane::own_name`) stays what it was; this one belongs to the window and is kept in the layout file by the number of the pane
//! (`State::pane_names`). A pane that was given none is called what it always was, and an empty name takes the person's away.

use super::*;
use std::collections::BTreeMap;

/// What the field of the card says while it is empty and the pane had no name of its own.
const NAME_ASKED: &str = tr_const!("Name this pane");

/// A pane's name being typed: the field is in a card under the head of the pane, and the keyboard is in it.
pub(super) struct PaneNaming {
    pane: PaneId,
    field: Entity<Field>,
}

impl Workspace {
    /// The name the person gave the pane, when it has one.
    pub(super) fn given_name(&self, id: PaneId) -> Option<&str> {
        tabs::non_empty(self.panes.get(&id)?.given_name.as_deref())
    }

    /// What the head of the pane shows as its title: the name the person gave it, else what the program or a switch left there (`head_name`).
    pub(super) fn head_title(&self, id: PaneId, cx: &gpui_kit::App) -> String {
        match self.given_name(id) {
            Some(name) => name.to_string(),
            None => self.head_name(id, cx),
        }
    }

    /// Whether the pane may be given a name: every pane but the page of a new tab, whose head says `New tab` until something is chosen on it.
    pub(super) fn can_rename_pane(&self, id: PaneId) -> bool {
        self.panes.get(&id).is_some_and(|pane| !pane.page)
    }

    /// Gives the pane the name that was typed, cut as a tab's name is (`tabs::clean_name`), or takes its name away when nothing was typed.
    pub(super) fn set_given_name(&mut self, id: PaneId, typed: &str, cx: &mut Context<Self>) {
        let name = tabs::clean_name(typed);
        let Some(pane) = self.panes.get_mut(&id) else {
            return;
        };
        if pane.given_name != name {
            pane.given_name = name;
            self.touch(cx);
            cx.notify();
        }
    }

    /// Puts a field in a card under the head of the pane, with its name selected so that typing replaces it. Enter keeps what was typed, Escape does not, and so does a
    /// press anywhere else (`tend_pane_naming`); an empty name gives the pane back the one it had before. The keyboard goes to the pane first, so that it is the pane
    /// in front that is named, and comes back to it when the card is gone.
    pub(super) fn start_pane_rename(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_rename_pane(id) {
            return;
        }
        // One name at a time: a tab's that is being typed is kept first, and so is another pane's.
        self.finish_rename(true, false, window, cx);
        self.finish_pane_rename(true, false, window, cx);
        self.focus_pane(id, window, cx);
        let current = self.given_name(id).unwrap_or_default().to_string();
        let theme = self.theme;
        // What an empty name does where there is one to take away: the pane is called by its own title again (the words a session's name has).
        let hint = if current.is_empty() { tr!(NAME_ASKED) } else { tr!(tabs::SESSION_NAME_CLEARED) };
        let field = cx.new(|cx| {
            let mut field = Field::new(hint, theme, 12.5, window, cx);
            field.preset(&current, window, cx);
            field
        });
        field.update(cx, |field, cx| field.select_all(window, cx));
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.pane_naming = Some(PaneNaming { pane: id, field });
        cx.notify();
    }

    /// Ends the naming, keeping what was typed or not. When it was ended with the keyboard the pane gets the keyboard back; when it was ended by a press elsewhere, that
    /// press has already decided where it is.
    pub(super) fn finish_pane_rename(&mut self, keep: bool, refocus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.pane_naming.take() else {
            return;
        };
        if keep {
            let typed = naming.field.read(cx).text().to_string();
            self.set_given_name(naming.pane, &typed, cx);
        }
        if refocus {
            self.focus_current(window, cx);
        }
        cx.notify();
    }

    /// Keeps the card honest from frame to frame: a pane that went away takes its card with it, and a field that lost the keyboard (a press elsewhere) ends the naming
    /// and keeps what was typed. (Asked of the frame, as a tab's is: a window that is not the active one is sent no focus event.)
    pub(super) fn tend_pane_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = &self.pane_naming else {
            return;
        };
        if !self.panes.contains_key(&naming.pane) {
            self.pane_naming = None;
        } else if !naming.field.read(cx).focus.is_focused(window) {
            self.finish_pane_rename(true, false, window, cx);
        }
    }

    /// What a test does with the keyboard: the words go into the card's field, as typing over the selected name does.
    #[cfg(test)]
    pub(super) fn type_into_pane_naming(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(naming) = &self.pane_naming {
            naming.field.update(cx, |field, cx| field.preset(text, window, cx));
        }
    }

    /// The pane whose name is being typed, when one is.
    #[cfg(test)]
    pub(super) fn pane_being_named(&self) -> Option<PaneId> {
        self.pane_naming.as_ref().map(|naming| naming.pane)
    }

    /// The card with the field that the pane's name is typed in, `top` points down from the top of the pane's card (where its head ends) and at the head's left; none for any
    /// other pane.
    pub(super) fn pane_naming_card(&self, id: PaneId, rect: Rect, top: f32, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let naming = self.pane_naming.as_ref().filter(|naming| naming.pane == id)?;
        let theme = self.theme;
        let head = crate::design::pane_head();
        let width = (rect.w - 2.0 * head.left).clamp(100.0, 300.0);
        let field = naming.field.clone();
        Some(
            probe::named(
                widgets::card_of(theme, crate::design::CARD)
                    .absolute()
                    .top(px(top))
                    .left(px(head.left))
                    .w(px(width))
                    .p(px(crate::design::SM))
                    // The field leaves Enter and Escape to whoever holds it.
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                        "enter" => {
                            cx.stop_propagation();
                            this.finish_pane_rename(true, true, window, cx);
                        }
                        "escape" => {
                            cx.stop_propagation();
                            this.finish_pane_rename(false, true, window, cx);
                        }
                        _ => {}
                    }))
                    // A press inside the card is not a press on the pane under it.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .h(px(30.0))
                            .px(px(10.0))
                            .flex()
                            .items_center()
                            .rounded(px(crate::design::R_SMALL))
                            .border_1()
                            // The keyboard is in this field for as long as the card stands, so its line is the keyed edge (his A1085c), as every field that has the keyboard.
                            .border_color(crate::design::keyed_edge(&theme, crate::theme::over(theme.chip, theme.overlay)))
                            .bg(theme.chip)
                            .child(field),
                    ),
                move || format!("pane-naming-{id}"),
            )
            .into_any_element(),
        )
    }

    /// The names the person gave the panes, by the number of the pane: what the layout file keeps (`State::pane_names`).
    pub(super) fn pane_names_saved(&self) -> BTreeMap<u32, String> {
        self.panes.iter().filter_map(|(id, pane)| Some((*id, tabs::non_empty(pane.given_name.as_deref())?.to_string()))).collect()
    }

    /// Gives the panes that were made again the names they had, each to the pane it is now: `made` says which pane each saved number became (the same pane,
    /// where the server carried on).
    pub(super) fn restore_pane_names(&mut self, saved: &BTreeMap<u32, String>, made: &HashMap<u32, PaneId>) {
        for (old, name) in saved {
            if let Some(pane) = made.get(old).and_then(|now| self.panes.get_mut(now)) {
                pane.given_name = tabs::clean_name(name);
            }
        }
    }
}
