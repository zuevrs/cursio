//! The drop-down of a button, in the frame and the arrival of every other menu (his A994 on b1696; `build166_surfaces_halo_menus` "Seen 2", research39 s6 and s7). The library's
//! `dropdown_menu_with_anchor` shows its menu as the library draws it, with its own ring and two thin shadows and no arrival, and was the one family of menus that `pop_wrapper` and `mount`
//! had not taken in (the first menu of the model, the list beside it and `popup_layer` have both). This is that function with the menu stood in the wrapper and mounted as `popup_layer`
//! does it, and nothing else changed: the popover that holds the menu, the menu made once and made again after it is dismissed, the focus it takes and the dismissal it hears are the
//! library's own. What the library's `TriggerFocus` adds (the key contexts of the trigger, for the hints of shortcuts that a row of the library's own menu may say) is left out: the rows of
//! these menus are Cursio's own elements and say none.

use super::*;
use gpui_kit::component::Selectable;
use gpui_kit::component::popover::Popover;
use gpui_kit::{Anchor, Context, DismissEvent, Focusable as _};
use std::cell::Cell;

/// The name that a script and a test know the menu of a drop-down by: it stands inside the arrival, so that the fade can be read off it.
pub const DROPDOWN: &str = "dropdown-menu";

/// What the library's `DropdownMenu` is for a button, with the menu framed as every menu is: `dropdown_framed` where the library's `dropdown_menu_with_anchor` was.
pub trait DropdownFramed: Styled + Selectable + InteractiveElement + IntoElement + 'static {
    /// A drop-down with the given rows, hung from the given corner of the button.
    fn dropdown_framed(
        mut self,
        anchor: impl Into<Anchor>,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> FramedDropdown<Self> {
        let id = self.interactivity().element_id.clone();
        FramedDropdown {
            id: ElementId::from(SharedString::from(format!("dropdown-menu:{:?}", id.unwrap_or(0.into())))),
            anchor: anchor.into(),
            trigger: self,
            build: Rc::new(build),
            on_open_change: None,
            open_by: None,
            gap: None,
        }
    }
}

impl DropdownFramed for Button {}

/// What makes the rows of the menu: it is called each time the menu is made.
type BuildMenu = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;
/// What is told when the menu opens or shuts: whether it is open now.
type WhenOpened = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// The button and its drop-down: `DropdownFramed::dropdown_framed` makes it.
#[derive(IntoElement)]
pub struct FramedDropdown<T: Selectable + IntoElement + 'static> {
    id: ElementId,
    anchor: Anchor,
    trigger: T,
    build: BuildMenu,
    on_open_change: Option<WhenOpened>,
    open_by: Option<Rc<Cell<bool>>>,
    gap: Option<f32>,
}

impl<T: Selectable + IntoElement + 'static> FramedDropdown<T> {
    /// How far from the button the menu is held, in points, where it is not the library's own four: a button that stands inside a card whose edge the menu is to clear holds it
    /// that much farther (the model's chip, `chat_ui::newroom::model_menu_gap`).
    pub fn gap(mut self, gap: Option<f32>) -> Self {
        self.gap = gap;
        self
    }

    /// Tells when the menu opens or shuts: the new state of it, whether by a press on the button, a key or a click away from it.
    pub fn on_open_change(mut self, callback: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(callback));
        self
    }

    /// The menu opens in a frame whose `wish` is set, where it is not open already, and the window is told as a press tells it (`on_open_change`). The wish is the caller's to make for one
    /// frame only: it is read at every frame that the button is drawn in, and a menu that was dismissed is not opened again by one that is still set.
    pub fn opened_by(mut self, wish: Rc<Cell<bool>>) -> Self {
        self.open_by = Some(wish);
        self
    }
}

/// The menu that is open, kept while the button is drawn: it is made when it opens and made again after it is dismissed, so that its rows say what is true now.
#[derive(Default)]
struct Held {
    menu: Option<Entity<PopupMenu>>,
}

impl<T: Selectable + IntoElement + 'static> RenderOnce for FramedDropdown<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Held::default());
        let build = self.build;
        // A wish that the menu open is served where it is not open yet. What asks for it is being drawn now, so the window is told after the frame, as a press on the button tells it.
        let wished = self.open_by.as_ref().is_some_and(|wish| wish.get()) && state.read(cx).menu.is_none();
        if wished && let Some(announce) = self.on_open_change.clone() {
            window.defer(cx, move |window, cx| announce(&true, window, cx));
        }
        Popover::new(SharedString::from(format!("popover:{}", self.id)))
            .appearance(false)
            .overlay_closable(false)
            .trigger(self.trigger)
            .anchor(self.anchor)
            .when_some(self.gap, |this, gap| this.offset(crate::scale::px(gap)))
            .when(wished, |this| this.open(true))
            .when_some(self.on_open_change, |this, callback| this.on_open_change(move |open, window, cx| callback(open, window, cx)))
            .content(move |_, window, cx| {
                // The content is asked for on every frame: the menu is made once, and again after it was dismissed.
                let menu = match state.read(cx).menu.clone() {
                    Some(menu) => menu,
                    None => {
                        let build = build.clone();
                        let menu = PopupMenu::build(window, cx, move |menu, window, cx| build(menu, window, cx));
                        state.update(cx, |state, _| state.menu = Some(menu.clone()));
                        menu.focus_handle(cx).focus(window, cx);
                        // Weak handles: the listener lives as long as the menu, which the state owns, and a strong one would close a cycle.
                        let popover = cx.entity().downgrade();
                        let held = state.downgrade();
                        window
                            .subscribe(&menu, cx, move |_, _: &DismissEvent, window, cx| {
                                if let Some(popover) = popover.upgrade() {
                                    popover.update(cx, |popover, cx| popover.dismiss(window, cx));
                                }
                                held.update(cx, |state, _| state.menu = None).ok();
                            })
                            .detach();
                        menu
                    }
                };
                let library = gpui_kit::component::Theme::global(cx);
                let (dark, edge) = (library.mode.is_dark(), design::popover_edge(library.popover, library.popover_foreground));
                // The library draws its own ring and two thin shadows on its menu and cannot be told not to: the wrapper adds the corner and the three layers of step 1 (`pop_wrapper`).
                mount(pop_wrapper(dark, edge).child(crate::probe::named(div().child(PopupCorner::new(menu)), || DROPDOWN.to_string())), "dropdown-mount")
            })
    }
}
