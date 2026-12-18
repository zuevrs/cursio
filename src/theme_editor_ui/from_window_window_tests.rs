//! The sheet as a way to find a colour in the window under it (`from_window.rs`): a press beside the card picks the colour of the look that the part under it is drawn with and
//! reaches nothing there; the parts that are drawn with the same colour are counted; a part that is kept answers over what it lies on and over what lies on it, and says that it keeps its
//! colours. The window under the sheet is a set of boxes that say what they are drawn with, as the parts of the real window do, and count the presses that reach them.

use super::*;
use crate::theme::custom::spots::Owner;
use crate::theme::schemes;
use crate::window_spots;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;

/// Left, top, width, height and what each box is drawn with: two of the accent, one of the text, a question that asks for permission with a button in it that is the accent too.
const BOXES: [(f32, f32, f32, f32, Owner); 5] = [
    (20.0, 100.0, 120.0, 40.0, Owner::ACCENT),
    (20.0, 160.0, 120.0, 40.0, Owner::ACCENT),
    (20.0, 220.0, 120.0, 40.0, Owner::TEXT),
    (20.0, 280.0, 160.0, 90.0, Owner::Kept),
    (40.0, 300.0, 40.0, 20.0, Owner::ACCENT),
];

/// The window under the sheet.
struct Under {
    reached: Rc<Cell<usize>>,
    sheet: Entity<ThemeEditorView>,
}

impl Render for Under {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let reached = self.reached.clone();
        div()
            .size_full()
            .relative()
            .child(window_spots::named(div().absolute().top_0().left_0().size_full(), Owner::BACKGROUND))
            .children(BOXES.iter().map(move |&(x, y, w, h, owner)| {
                let reached = reached.clone();
                window_spots::named(
                    div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h)).on_mouse_down(MouseButton::Left, move |_, _, _| reached.set(reached.get() + 1)),
                    owner,
                )
            }))
            .child(self.sheet.clone())
    }
}

struct Opened {
    _guard: probe::WindowGuard,
    handle: AnyWindowHandle,
    sheet: Entity<ThemeEditorView>,
    reached: Rc<Cell<usize>>,
}

fn open(cx: &mut TestAppContext) -> Opened {
    let guard = probe::lock_window();
    let nord = schemes::find("nord").expect("Nord is built in");
    let (base, theme) = (*nord, Theme::from_scheme(nord));
    let reached = Rc::new(Cell::new(0));
    let counted = reached.clone();
    let (handle, under) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| {
            let sheet = cx.new(|cx| ThemeEditorView::new(base, false, theme, window, cx));
            cx.new(|_| Under { reached: counted, sheet })
        })
        .expect("a window")
    });
    let sheet = under.read_with(cx, |under, _| under.sheet.clone());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(1000.0), px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    Opened { _guard: guard, handle, sheet, reached }
}

fn at(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(px(x), px(y))
}

/// The pointer goes to the place, with no button down, and a frame is drawn.
fn wander(cx: &mut TestAppContext, o: &Opened, x: f32, y: f32) {
    cx.update_window(o.handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position: at(x, y), pressed_button: None, modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A press and a let-go of the left button at the place, and a frame.
fn tap(cx: &mut TestAppContext, o: &Opened, x: f32, y: f32) {
    cx.update_window(o.handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(gpui_kit::MouseUpEvent { button: MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

fn says(cx: &mut TestAppContext, o: &Opened) -> String {
    o.sheet.read_with(cx, |sheet, _| sheet.describe())
}

#[gpui_kit::test]
fn a_press_on_a_part_of_the_window_picks_its_colour_and_reaches_nothing_under_the_sheet(cx: &mut TestAppContext) {
    let o = open(cx);
    assert!(!says(cx, &o).contains("picked:"), "nothing is picked yet");
    tap(cx, &o, 40.0, 110.0);
    let said = says(cx, &o);
    assert!(said.contains("picked: accent"), "the part is drawn with the accent: {said}");
    tap(cx, &o, 60.0, 240.0);
    assert!(says(cx, &o).contains("picked: text"), "{}", says(cx, &o));
    // Beside every part is the ground of the window.
    tap(cx, &o, 400.0, 600.0);
    assert!(says(cx, &o).contains("picked: background"), "{}", says(cx, &o));
    assert_eq!(o.reached.get(), 0, "the boxes under the sheet were not pressed: the sheet took every press");
    assert!(says(cx, &o).contains("changed: no"), "choosing a colour to edit changes none");
}

#[gpui_kit::test]
fn the_pointer_over_a_part_counts_the_parts_that_share_its_colour_and_leaves_out_those_a_kept_part_holds(cx: &mut TestAppContext) {
    let o = open(cx);
    wander(cx, &o, 40.0, 110.0);
    let said = says(cx, &o);
    assert!(said.contains("window: over accent"), "{said}");
    // Two buttons are in the open; the third stands inside the question that asks for permission, and is not a place that the accent is changed.
    assert!(said.contains("window: 2 parts drawn with accent"), "{said}");
    wander(cx, &o, 60.0, 240.0);
    let said = says(cx, &o);
    assert!(said.contains("window: over text") && said.contains("window: 1 parts drawn with text"), "{said}");
    wander(cx, &o, 400.0, 600.0);
    assert!(says(cx, &o).contains("window: over background"), "{}", says(cx, &o));
}

#[gpui_kit::test]
fn a_part_that_is_kept_answers_over_a_smaller_part_in_it_and_says_it_keeps_its_colours(cx: &mut TestAppContext) {
    let o = open(cx);
    // The point is on the button that is the accent, inside the question: the question answers.
    tap(cx, &o, 50.0, 305.0);
    let said = says(cx, &o);
    assert!(said.contains("window: over kept"), "{said}");
    assert!(said.contains("window says: Warnings, permission questions and changes keep their own colors."), "{said}");
    assert!(!said.contains("picked:"), "no colour of the look is picked from a part that is kept: {said}");
    // Elsewhere in the question the same.
    tap(cx, &o, 150.0, 360.0);
    assert!(says(cx, &o).contains("window: over kept"), "{}", says(cx, &o));
    // A press on a colour of the look takes the words away again.
    tap(cx, &o, 40.0, 110.0);
    let said = says(cx, &o);
    assert!(said.contains("picked: accent") && !said.contains("window says:"), "{said}");
    assert_eq!(o.reached.get(), 0);
}

#[gpui_kit::test]
fn the_pointer_over_the_card_points_at_nothing_in_the_window(cx: &mut TestAppContext) {
    let o = open(cx);
    wander(cx, &o, 40.0, 110.0);
    assert!(says(cx, &o).contains("window: over accent"));
    // The card is at the right of the window: what is under it is not what the pointer is on.
    wander(cx, &o, 800.0, 300.0);
    assert!(says(cx, &o).contains("window: over nothing"), "{}", says(cx, &o));
    assert_eq!(o.reached.get(), 0);
}
