//! The double press on a bare place of a head: on the head of the Files and Changes panel it does what the Fill button does, and on the head of a Thread or a Terminal it does what Zoom pane
//! does (`files_fill::toggle_files_fill`, `zoom::toggle_zoom`: the press only calls them, so the key, the button, the palette and the press can never disagree).
//!
//! A head is full of controls and a press on one of them is that control's. So the press is hung only on the elements of a head that have nothing else to do (the stretch between the
//! switch and the tools of the panel; the tile, the name that is not a door and the free line of a pane's head), and never on the head as a whole: what a button does with its own press,
//! or fails to stop, cannot reach a place that is not an ancestor of it.

use super::*;

/// How far, in points, the pointer may go between the press and the release of one click and still be a press: a hand is never quite still, and a release that is further off is the end of
/// a drag, which is no double press.
const STILL: f32 = 4.0;

/// What a click on a head said of itself, without the element it came from: the plain facts that the rule reads, so that the rule is a function and a table can pin it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Press {
    /// Where the press stands in its run of quick presses as the system counts them (`ClickEvent::click_count`): 1 for the first, 2 for the second, 3 for a third.
    pub(super) count: usize,
    /// The left button went down and came up: not the right one, which opens the menu of a head, and not the middle one.
    pub(super) left: bool,
    /// A key was held at the release (⌘, ⌥, ⇧, ⌃ or fn): that press is another gesture's.
    pub(super) key_held: bool,
    /// How far the pointer went between the press and the release, in points.
    pub(super) travelled: f32,
    /// A pane, a tab or a file was being carried when the button came up.
    pub(super) carrying: bool,
}

impl Press {
    /// What a click is, as the rule reads it. A click that came from a key (Enter on a head that has the keyboard) or from a touch is no press of a hand on a head, and says it is the first.
    pub(super) fn of(click: &ClickEvent, carrying: bool) -> Press {
        match click {
            ClickEvent::Mouse(mouse) => {
                let (dx, dy) = (f32::from(mouse.up.position.x - mouse.down.position.x), f32::from(mouse.up.position.y - mouse.down.position.y));
                Press {
                    count: mouse.up.click_count,
                    left: mouse.down.button == MouseButton::Left && mouse.up.button == MouseButton::Left,
                    key_held: mouse.up.modifiers.modified(),
                    travelled: dx.hypot(dy),
                    carrying,
                }
            }
            _ => Press { count: 1, left: false, key_held: false, travelled: 0.0, carrying },
        }
    }

    /// Whether it is the double press that a bare place of a head takes: the second press of a run (a third, which a quick hand makes next, is not another go: it would put the head back
    /// as it was), made with the left button and no key held, where the pointer stayed (a release far from the press is the end of a drag), and with nothing being carried.
    pub(super) fn is_double(self) -> bool {
        self.count == 2 && self.left && !self.key_held && self.travelled <= STILL && !self.carrying
    }
}

/// Makes `bare`, an element of a head that has nothing else to do, take the double press: `act` is what the press asks for, and it is a function that a button or a key already calls.
/// The press that is taken stops there, so that a place of the window that lies round the head does not take it too.
pub(super) fn double_press<E: StatefulInteractiveElement>(
    bare: E,
    cx: &mut Context<Workspace>,
    act: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) -> E {
    bare.on_click(cx.listener(move |this, click: &ClickEvent, window, cx| {
        if Press::of(click, cx.has_active_drag()).is_double() {
            cx.stop_propagation();
            act(this, window, cx);
        }
    }))
}

impl Workspace {
    /// A double press on the bare stretch of the head of the Files and Changes panel: what the Fill button does, where the button is offered. A window in one row has no Fill, and the line that
    /// says why is for a person who asked for it by the key or the menu, not for a press that may have been a slip.
    pub(super) fn files_head_double_press(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.fills || !self.one_row(f32::from(crate::scale::viewport(window).width)) {
            self.toggle_files_fill(window, cx);
        }
    }

    /// A double press on a bare place of the head of the pane `id`: what Zoom pane does, where the pane has it (`zoom_state`: not alone in its tab, and not in Zen mode, which holds the zoom
    /// for the window). Where it has none the press does nothing, and says nothing.
    pub(super) fn pane_head_double_press(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if self.zoom_state(id).is_some() {
            self.toggle_zoom(id, window, cx);
        }
    }

    /// `double_press` for a bare element of the head of the pane `id`.
    pub(super) fn zooms_on_double_press<E: StatefulInteractiveElement>(bare: E, id: PaneId, cx: &mut Context<Self>) -> E {
        double_press(bare, cx, move |this, window, cx| this.pane_head_double_press(id, window, cx))
    }

    /// `double_press` for the bare stretch of the head of the panel.
    pub(super) fn fills_on_double_press<E: StatefulInteractiveElement>(bare: E, cx: &mut Context<Self>) -> E {
        double_press(bare, cx, |this, window, cx| this.files_head_double_press(window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A press that is the second of a run, by the left button, with no key, that did not move and was not carrying anything: the one that counts.
    fn second() -> Press {
        Press { count: 2, left: true, key_held: false, travelled: 0.0, carrying: false }
    }

    #[test]
    fn the_second_press_of_a_run_that_stayed_where_it_was_is_the_double_press() {
        assert!(second().is_double());
        // A hand is not quite still.
        assert!(Press { travelled: STILL, ..second() }.is_double());
    }

    #[test]
    fn only_the_second_press_of_a_run_counts_so_a_quick_third_does_not_put_it_back() {
        for count in [0, 1, 3, 4] {
            assert!(!Press { count, ..second() }.is_double(), "press {count} of a run");
        }
    }

    #[test]
    fn a_press_of_another_button_or_with_a_key_held_or_at_the_end_of_a_drag_is_no_double_press() {
        assert!(!Press { left: false, ..second() }.is_double(), "the right and the middle button");
        assert!(!Press { key_held: true, ..second() }.is_double(), "a key held");
        assert!(!Press { travelled: STILL + 0.5, ..second() }.is_double(), "a release away from the press");
        assert!(!Press { carrying: true, ..second() }.is_double(), "something was being carried");
    }

    fn mouse(count: usize, button: MouseButton, from: (f32, f32), to: (f32, f32), modifiers: gpui_kit::Modifiers) -> ClickEvent {
        let at = |(x, y): (f32, f32)| gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        ClickEvent::Mouse(gpui_kit::MouseClickEvent {
            down: gpui_kit::MouseDownEvent { button, position: at(from), modifiers, click_count: count, first_mouse: false },
            up: gpui_kit::MouseUpEvent { button, position: at(to), modifiers, click_count: count },
        })
    }

    #[test]
    fn a_click_is_read_from_its_count_its_button_its_keys_and_how_far_it_went() {
        let none = gpui_kit::Modifiers::default();
        let shift = gpui_kit::Modifiers { shift: true, ..none };
        assert!(Press::of(&mouse(2, MouseButton::Left, (40.0, 10.0), (41.0, 10.0), none), false).is_double());
        assert!(!Press::of(&mouse(1, MouseButton::Left, (40.0, 10.0), (40.0, 10.0), none), false).is_double(), "the first press");
        assert!(!Press::of(&mouse(2, MouseButton::Right, (40.0, 10.0), (40.0, 10.0), none), false).is_double(), "the right button");
        assert!(!Press::of(&mouse(2, MouseButton::Left, (40.0, 10.0), (40.0, 10.0), shift), false).is_double(), "shift held");
        assert!(!Press::of(&mouse(2, MouseButton::Left, (40.0, 10.0), (52.0, 10.0), none), false).is_double(), "dragged along the head");
        assert!(!Press::of(&mouse(2, MouseButton::Left, (40.0, 10.0), (40.0, 30.0), none), false).is_double(), "dragged across it");
        assert!(!Press::of(&mouse(2, MouseButton::Left, (40.0, 10.0), (40.0, 10.0), none), true).is_double(), "while something is carried");
        // A key that clicks a focused head is not a hand's press.
        assert!(!Press::of(&ClickEvent::Keyboard(Default::default()), false).is_double());
    }
}
