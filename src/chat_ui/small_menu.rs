//! The small menu of lines that the Thread opens where the right button is let go on something it can act on: a link (`link_menu`) or a
//! picture (`picture_menu`). It is made as the menu of a message is (`stops.rs`) and its lines are the one look of every menu
//! (`controls::menu_line`). It opens over the same full-window layer that takes the next click as "anywhere else", so only one menu of
//! the Thread is open at a time: opening this one puts the message's own away, and the keyboard goes back to where it was when the
//! menu goes.

use super::*;
use std::rc::Rc;

/// What a line of the menu does when it is picked.
type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// One line of the menu: its words, the end of the name that a script presses it by (`{menu}-{name}`) and what it does. The words and the name are written in the code, or made when the menu opens
/// (the lines that a plugin's file viewers add, `viewer_lines`).
pub(super) struct Line {
    pub(super) label: SharedString,
    pub(super) name: SharedString,
    pub(super) run: Run,
}

impl Line {
    pub(super) fn new(label: impl Into<SharedString>, name: impl Into<SharedString>, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Line { label: label.into(), name: name.into(), run: Rc::new(run) }
    }
}

/// The menu while it is open: its name (the one a script knows the panel by), where it stands, the library's menu and the ear for its
/// being let go, and where the keyboard was.
pub(super) struct Shown {
    id: &'static str,
    at: (f32, f32),
    /// The corner of the menu that stands at `at`: the upper left one hangs the menu from the point, a lower one stands it on the point and lets it rise (`controls::popup_layer_from`).
    corner: gpui_kit::Anchor,
    popup: Entity<PopupMenu>,
    back_to: Option<FocusHandle>,
    /// That a key opened the menu and its first line is not lit yet: `small_menu_layer` lights it once the menu has stood in a frame that was drawn, as the menu of a message does.
    light_first: std::cell::Cell<bool>,
    _let_go: Subscription,
}

impl Shown {
    /// Whether this is the menu that is called `id`.
    pub(super) fn is(&self, id: &str) -> bool {
        self.id == id
    }
}

impl ChatView {
    /// Opens the menu `id` at `at` with these lines, in place of any menu of the Thread that is open. Nothing opens for no lines.
    pub(super) fn open_small_menu(&mut self, id: &'static str, at: gpui_kit::Point<gpui_kit::Pixels>, lines: Vec<Line>, window: &mut Window, cx: &mut Context<Self>) {
        if lines.is_empty() {
            return;
        }
        self.open_popup(
            id,
            at,
            move |mut menu, view, theme| {
                menu = menu.min_w(px(196.0));
                for line in lines {
                    let (label, name, run, on) = (line.label, line.name, line.run, view.clone());
                    menu = menu.item(
                        crate::controls::menu_item(move |_, _| {
                            let name = name.clone();
                            named(crate::controls::menu_line(label.clone(), crate::controls::MenuLook::default(), true, theme), move || format!("{id}-{name}"))
                        })
                        .on_click(move |_, window, cx| {
                            on.update(cx, |this, cx| this.close_small_menu(window, cx)).ok();
                            run(window, cx);
                        }),
                    );
                }
                menu
            },
            window,
            cx,
        );
    }

    /// Opens the menu `id` at `at` whose items the caller makes: `fill` is given the library's empty menu, a handle on this Thread (a pick puts the menu
    /// away with `close_small_menu` before it does its work) and the Thread's colours. The menu is the one small menu of the Thread, as `open_small_menu`'s is:
    /// it takes the place of a message's menu or of another small menu, and the keyboard comes back to where it was when it goes.
    pub(super) fn open_popup(
        &mut self,
        id: &'static str,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        fill: impl FnOnce(PopupMenu, WeakEntity<ChatView>, Theme) -> PopupMenu + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_popup_from(id, at, gpui_kit::Anchor::TopLeft, fill, window, cx);
    }

    /// `open_popup` for a menu whose `corner` stands at `at`: a menu of a button at the foot of the window stands on the button's top and rises, as the other menus of the field do.
    pub(super) fn open_popup_from(
        &mut self,
        id: &'static str,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        corner: gpui_kit::Anchor,
        fill: impl FnOnce(PopupMenu, WeakEntity<ChatView>, Theme) -> PopupMenu + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_popup_with(id, at, corner, move |menu, view, theme, _, _| fill(menu, view, theme), window, cx);
    }

    /// `open_popup_from` for a menu whose rows need the window and the menu's own context to be made, as a row that opens a list of its own does (`PopupMenu::submenu`).
    pub(super) fn open_popup_with(
        &mut self,
        id: &'static str,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        corner: gpui_kit::Anchor,
        fill: impl FnOnce(PopupMenu, WeakEntity<ChatView>, Theme, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_msg_menu(window, cx);
        // The keyboard comes back to where it was before the first menu, also when this one is opened over another of its kind.
        let back_to = match self.small_menu.take() {
            Some(old) => old.back_to,
            None => window.focused(cx),
        };
        let (theme, view) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, None, move |menu, window, cx| fill(menu, view, theme, window, cx));
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &gpui_kit::DismissEvent, window, cx| {
            this.close_small_menu(window, cx);
        });
        let focus = gpui_kit::Focusable::focus_handle(&popup, cx);
        window.focus(&focus, cx);
        window.defer(cx, {
            let focus = focus.clone();
            move |window, cx| {
                if !focus.is_focused(window) {
                    window.focus(&focus, cx);
                }
            }
        });
        // A key that opened the menu lights its first line, so that Enter takes a line and the arrow keys go on from it; a pointer that opened it lights none until it is over one. A key that is sent
        // now goes to the node that had the keyboard in the frame that is on the screen, and the menu is in none (it used to be sent here twice, and lit nothing).
        let light_first = std::cell::Cell::new(window.last_input_was_keyboard());
        self.small_menu = Some(Shown { id, at: (f32::from(at.x), f32::from(at.y)), corner, popup, back_to, light_first, _let_go: let_go });
        cx.notify();
    }

    /// Puts the menu away and gives the keyboard back to where it was.
    pub(super) fn close_small_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = self.small_menu.take() {
            match menu.back_to {
                Some(focus) => window.focus(&focus, cx),
                None => window.focus(&self.focus, cx),
            }
            cx.notify();
        }
    }

    /// The menu, as a layer over the whole window, when one is open.
    pub(super) fn small_menu_layer(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.small_menu.as_ref()?;
        // The popup takes a key only once it stands in a frame that was drawn, so the first line is lit by one key that is sent when this frame is over (`msg_menu_layer`).
        if menu.light_first.replace(false) {
            let focus = gpui_kit::Focusable::focus_handle(&menu.popup, cx);
            window.defer(cx, move |window, cx| {
                if focus.is_focused(window) {
                    window.dispatch_action(Box::new(gpui_kit::base::actions::SelectDown), cx);
                }
            });
        }
        let this = cx.entity();
        let away: widgets::MenuDismiss = Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_small_menu(window, cx));
        });
        Some(crate::controls::popup_layer_from(menu.id, &menu.popup, menu.at, menu.corner, away))
    }

    /// Says the menu of the Thread's small things is let go when the look changes: its rows are made in the old inks (as the message's).
    pub(super) fn small_menu_retheme(&mut self, cx: &mut Context<Self>) {
        if let Some(menu) = &self.small_menu {
            menu.popup.update(cx, |_, cx| cx.emit(gpui_kit::DismissEvent));
        }
    }
}
