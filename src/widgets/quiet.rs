//! What pulses slowly where it stands, for a window that was asked for less motion (b3406). Cursor's rule for reduced motion keeps what fades and takes away what travels: a card comes up
//! clear and does not rise, and a busy mark (the arc, the dots of a loader, the dot of a link that is being made) is a pulse of two seconds in its opacity alone, from whole to a little less than
//! half, with nothing that turns, steps or changes its place. `widgets::fades()` says whether that is wanted and `quiet` is the pulse.
//!
//! GPUI's own `with_animation` draws the still state of a loop when the app was asked for less motion (it is how the whole library stands still), so a pulse that must go on there asks for its
//! frames itself: by a timer, `QUIET_FPS` times a second and never at the rate of the display, one frame for each wait (the same kind of ask as the glyph field's rhythm, which
//! `frame_asks_tests` names). A run that steps the motion clock by hand draws its own frames and starts no timer.

use super::*;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

/// How long one pulse takes: Cursor's reduced-motion pulse is two seconds.
pub const QUIET_PERIOD: Duration = Duration::from_millis(2000);

/// How much of itself a mark keeps at the faintest of its pulse.
pub const QUIET_LOW: f32 = 0.4;

/// How many times a second a frame is asked for a pulse that goes on in a window of less motion: a change of opacity over two seconds needs no more, and the pace of the machine (`Motion::paced`)
/// takes it lower on a battery.
pub const QUIET_FPS: f32 = 12.0;

/// How far into its period a pulse is when `elapsed` has gone by since it began: 0 at the start, and never quite 1.
pub fn quiet_phase(elapsed: Duration) -> f32 {
    let period = QUIET_PERIOD.as_millis();
    (elapsed.as_millis() % period) as f32 / period as f32
}

/// How whole a quiet pulse is at `phase` of its period: all of it at the start, `QUIET_LOW` of it at the middle and all of it again at the end, along a cosine so that it turns without a corner.
pub fn quiet_opacity(phase: f32) -> f32 {
    let wave = 0.5 + 0.5 * (phase * std::f32::consts::TAU).cos();
    QUIET_LOW + (1.0 - QUIET_LOW) * wave
}

/// `dot` with its opacity going between whole and `QUIET_LOW` by the clock of the window, in `QUIET_PERIOD`, from the moment it is first drawn: the busy mark of a window that was asked for less motion.
/// Where `fades()` says no (a picture that is kept still, a run that shows no motion, the animation style Off) it is `dot` as it is. `id` tells it from the other pulses of the window.
pub fn quiet(dot: Div, id: impl Into<ElementId>) -> AnyElement {
    if !fades() {
        return dot.into_any_element();
    }
    Quiet { id: id.into(), dot: Some(dot), together: false }.into_any_element()
}

/// `quiet` for marks that tell one thing in many places, such as the sign of work in a tab, a head and the rail: the pulse takes its place in the period from the motion clock of the window and
/// not from the moment its own mark is first drawn, so that they are whole at one moment and faintest at one moment, as the signs that move are lit in one step. A mark that appears in the
/// middle of a period comes in where the others are.
pub fn quiet_together(dot: Div, id: impl Into<ElementId>) -> AnyElement {
    if !fades() {
        return dot.into_any_element();
    }
    Quiet { id: id.into(), dot: Some(dot), together: true }.into_any_element()
}

/// The pulse as an element: it reads the clock when it is laid out, gives the dot the opacity of that moment, and sets a timer for the next frame.
struct Quiet {
    id: ElementId,
    dot: Option<Div>,
    /// Whether the period is counted from the start of the window's motion clock (`quiet_together`) and not from the first draw of this pulse.
    together: bool,
}

impl IntoElement for Quiet {
    type Element = Quiet;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Quiet {
    type RequestLayoutState = (AnyElement, f32);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let elapsed = if self.together {
            clock_elapsed()
        } else {
            let now = now();
            let began = *window.use_keyed_state(self.id.clone(), cx, move |_, _| now).read(cx);
            now.saturating_duration_since(began)
        };
        let opacity = quiet_opacity(quiet_phase(elapsed));
        // A run that steps the clock by hand draws a frame at each step of its own, and a timer of the wall clock would be nobody's time there.
        if !step_mode() {
            ask_for_the_next(&self.id, window, cx);
        }
        let dot = self.dot.take().expect("a quiet pulse is laid out once");
        let mut child = dot.opacity(opacity).into_any_element();
        (child.request_layout(window, cx), (child, opacity))
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        (child, opacity): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let opacity = *opacity;
        crate::probe::with_motion(opacity, (0.0, 0.0), || child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        (child, opacity): &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let opacity = *opacity;
        crate::probe::with_motion(opacity, (0.0, 0.0), || child.paint(window, cx));
    }
}

/// Asks for the next draw of the view by a timer, once for each wait: it comes `1 / QUIET_FPS` of a second after this one and not at the next refresh of the display. The wait is kept in the pulse's
/// own state, so that a view that is drawn twice in one wait sets one timer.
fn ask_for_the_next(id: &ElementId, window: &mut Window, cx: &mut App) {
    let waiting = window.use_keyed_state(ElementId::NamedChild(Arc::new(id.clone()), "wait".into()), cx, |_, _| Rc::new(Cell::new(false))).read(cx).clone();
    if waiting.replace(true) {
        return;
    }
    let view = window.current_view();
    let wait = Duration::from_secs_f32(1.0 / Motion::paced(QUIET_FPS));
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(wait).await;
            waiting.set(false);
            cx.update(move |_, cx| cx.notify(view)).ok();
        })
        .detach();
}
