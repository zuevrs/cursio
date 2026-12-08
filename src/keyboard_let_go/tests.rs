//! The keyboard of a window when the view that held a field is let go (`keyboard_let_go`): a line of text that went with the keyboard in it is no longer what the window counts as the place
//! of the keyboard, nor is the text area of an owner that uses the helper, a line that goes while the keyboard is in another one leaves it there, and a window that cannot be asked who has
//! the keyboard (no `Root`, or a `Root` made before the library was set up) is left alone and never panics. The library keeps the field that last had the keyboard (`WindowExt::focused_input`)
//! until another one takes it, so what is looked at is what it says after the field went and the window drew a few frames; a Thread's own field is `closed_pane_lets_go_tests`.

use super::*;
use crate::field::Field;
use crate::testkit::steps::settle;
use crate::theme::{Appearance, Theme};
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, IntoElement, ParentElement as _, Render, TestAppContext, WindowOptions, div};

/// What the owner of a text area does, as the prompt bar of a pane and the cards of a side question do: the window is told to forget the area when the owner goes.
struct Owner {
    area: Entity<TextareaState>,
}

impl Owner {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let area = cx.new(|cx| TextareaState::new(window, cx));
        forget_when_let_go(window, cx, |owner: &Owner, window, cx| gpui_kit::Focusable::focus_handle(&owner.area, cx).is_focused(window));
        Owner { area }
    }
}

impl Render for Owner {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(Textarea::new(&self.area))
    }
}

/// The one view of a window: some lines of text and the owner of a text area, each of which can be taken away.
#[derive(Default)]
struct Holder {
    lines: Vec<Entity<Field>>,
    owner: Option<Entity<Owner>>,
}

impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().children(self.lines.clone()).children(self.owner.clone())
    }
}

/// A window with a `Holder`, made the way the app makes its own: the library set up, and a `Root` over the view.
fn holder_window(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Holder>) {
    let guard = crate::probe::lock_window();
    let (handle, holder) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Holder::default())).expect("a window")
    });
    (guard, handle, holder)
}

/// Runs `run` on the holder, with its window.
fn on_holder<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, holder: &Entity<Holder>, run: impl FnOnce(&mut Holder, &mut Window, &mut Context<Holder>) -> R) -> R {
    handle.update(cx, |_, window, cx| holder.update(cx, |holder, cx| run(holder, window, cx))).expect("the window is open")
}

/// A line of text in the window, with the keyboard if `focused`.
fn add_line(cx: &mut TestAppContext, handle: AnyWindowHandle, holder: &Entity<Holder>, focused: bool) -> Entity<Field> {
    on_holder(cx, handle, holder, |holder, window, cx| {
        let line = cx.new(|cx| Field::new("Find", Theme::new(Appearance::Dark), 13.0, window, cx));
        if focused {
            let focus = line.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
        holder.lines.push(line.clone());
        cx.notify();
        line
    })
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle, count: usize) {
    for _ in 0..count {
        settle(cx, handle);
    }
}

/// Whether the window counts some field as having the keyboard, as the library answers it.
fn a_field_is_kept(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    cx.update_window(handle, |_, window, cx| window.focused_input(cx).is_some()).expect("the window is open")
}

#[gpui_kit::test]
fn a_line_that_is_let_go_while_it_has_the_keyboard_is_not_kept_by_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, holder) = holder_window(cx);
    add_line(cx, handle, &holder, true);
    frames(cx, handle, 2);
    assert!(a_field_is_kept(cx, handle), "while the line has the keyboard the window counts it as the place of the keyboard");
    on_holder(cx, handle, &holder, |holder, _, cx| {
        holder.lines.clear();
        cx.notify();
    });
    frames(cx, handle, 3);
    assert!(!a_field_is_kept(cx, handle), "the line went with the keyboard in it and the window still counts it as the place of the keyboard");
}

#[gpui_kit::test]
fn a_line_that_is_let_go_while_the_keyboard_is_in_another_one_leaves_the_keyboard_there(cx: &mut TestAppContext) {
    let (_guard, handle, holder) = holder_window(cx);
    let kept = add_line(cx, handle, &holder, true);
    add_line(cx, handle, &holder, false);
    frames(cx, handle, 2);
    on_holder(cx, handle, &holder, |holder, _, cx| {
        holder.lines.pop();
        cx.notify();
    });
    frames(cx, handle, 3);
    assert!(a_field_is_kept(cx, handle), "the line that has the keyboard stays the place of it when another one goes");
    let focused = cx.update_window(handle, |_, window, cx| kept.read(cx).focus.is_focused(window)).expect("the window is open");
    assert!(focused, "and it still has the keyboard: a line that went without it takes nothing from it");
}

#[gpui_kit::test]
fn the_text_area_of_an_owner_that_is_let_go_while_it_has_the_keyboard_is_not_kept_by_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, holder) = holder_window(cx);
    on_holder(cx, handle, &holder, |holder, window, cx| {
        let owner = cx.new(|cx| Owner::new(window, cx));
        let area = gpui_kit::Focusable::focus_handle(&owner.read(cx).area, cx);
        window.focus(&area, cx);
        holder.owner = Some(owner);
        cx.notify();
    });
    frames(cx, handle, 2);
    assert!(a_field_is_kept(cx, handle), "while the text area has the keyboard the window counts it as the place of the keyboard");
    on_holder(cx, handle, &holder, |holder, _, cx| {
        holder.owner = None;
        cx.notify();
    });
    frames(cx, handle, 3);
    assert!(!a_field_is_kept(cx, handle), "the owner went with the keyboard in its text area and the window still counts it as the place of the keyboard");
}

/// What `keyboard_let_go` says of the window and what its release does there: the question, and that the release ended (it would have panicked).
fn asked_of(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    cx.update_window(handle, |_, window, cx| {
        let asked = can_be_asked(window, cx);
        let_go(true, window, cx);
        asked
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_window_that_was_made_the_way_the_app_makes_its_own_is_asked_who_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, _holder) = holder_window(cx);
    assert!(asked_of(cx, handle), "a `Root` made after the library was set up has what the question reads");
    assert!(!a_field_is_kept(cx, handle), "and nobody has the keyboard in it");
}

#[gpui_kit::test]
fn a_window_with_no_root_is_not_asked_who_has_the_keyboard(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let handle: AnyWindowHandle = cx.update(|cx| {
        gpui_kit::init(cx);
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Holder::default())).expect("a window").into()
    });
    assert!(!asked_of(cx, handle), "a window with no `Root` has no window state to read: the library's question panics there");
}

#[gpui_kit::test]
fn a_window_whose_root_was_made_before_the_library_was_set_up_is_not_asked_who_has_the_keyboard(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    // No `gpui_kit::init`: the `Root` is there, and the plugin that holds the window state is not, so the library's own question panics (`ROOT_MISSING`).
    let (handle, _holder) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Holder::default())).expect("a window"));
    assert!(!asked_of(cx, handle), "a `Root` with no window state in it is not asked");
}
