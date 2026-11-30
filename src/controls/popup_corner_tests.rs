//! The corner of a menu of the library (`PopupCorner`): the library fills a menu with the theme's own `radius`, which `tune` makes a Control's, while the frame round it and every other card
//! that comes up beside what asked for it is a Popup's. A menu is laid out with a Popup's radius and the theme is given back as it was, so that nothing else the library draws is changed.

use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Context, Render, TestAppContext, WindowOptions};

/// A view that writes down the radius the library's theme had when it was drawn: what a `PopupMenu` is filled with is read from the same place in its own `render`.
struct Probe {
    seen: Rc<Cell<Option<Pixels>>>,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.seen.set(Some(gpui_kit::component::Theme::global(cx).radius));
        div().size(px(10.0))
    }
}

/// A window with the probe in a `PopupCorner`, and the probe read again beside it with no `PopupCorner` round it.
struct Host {
    framed: Entity<Probe>,
    bare: Entity<Probe>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(100.0)).h(px(100.0)).child(PopupCorner::new(self.framed.clone())).child(self.bare.clone())
    }
}

#[gpui_kit::test]
fn a_menu_of_the_library_is_drawn_with_the_corner_of_a_popup_and_the_theme_is_given_back(cx: &mut TestAppContext) {
    let (framed, bare) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(None)));
    let (handle, _host) = cx.update(|cx| {
        gpui_kit::init(cx);
        tune(cx);
        let (framed_view, bare_view) = (cx.new(|_| Probe { seen: framed.clone() }), cx.new(|_| Probe { seen: bare.clone() }));
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Host { framed: framed_view.clone(), bare: bare_view.clone() })).expect("a window")
    });
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert_eq!(framed.get(), Some(px(Form::Popup.corner().points())), "what is in a PopupCorner is laid out with the radius of a Popup");
    assert_eq!(bare.get(), Some(px(Form::Control.corner().points())), "what is beside it is a Control's, as it was: the corner is for the menu and nothing else in the frame");
    cx.update(|cx| {
        assert_eq!(gpui_kit::component::Theme::global(cx).radius, px(Form::Control.corner().points()), "and the theme has its radius back when the layout is over");
    });
}

#[test]
fn a_library_menu_is_laid_out_with_the_corner_of_the_frame_round_it() {
    // What `PopupCorner` lays a library menu out with is the same corner that the frame round it takes from the table (`pop_wrapper`): one source, never two numbers.
    assert_eq!(popup_radius(), px(design::POP.corner().points()));
}
