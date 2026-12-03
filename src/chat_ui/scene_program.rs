//! Where the painter of a scene meets a program that draws it by the pixel (`shader_scenes`): which program a scene has, when it is started and given up, what it is told of the hand, and how the frame it
//! made takes the place of the scene's first layer in a frame of the painter. Everything else of the frame (the veil, the plate, the tones, the fade, the calm behind a conversation) is the painter's own and
//! is worked from the scene's still picture, so a scene that is drawn by a program is held to what the words need as any other is.
//!
//! The scene runs behind a conversation as it does in the empty room (`runs`: the window in front, the pane with the keyboard, the scene not on its way out); it stops where a scene of layers would: a window
//! that asked for less motion, a scripted run that does not step by hand, a pane that may not move. A program that cannot be started (no card, no such program) is tried once for each scene and then
//! left: the still picture shows, and a line says why in the log.

use super::{COLUMN, Input, Output, State, answer};
use crate::chat_ui::shader_scenes::{self, Contact, Live, Program, Step, Work};
use crate::layout::Rect;
use crate::picture_cache::Picture;
use crate::plugin_scenes::{Pace, SceneData};
use crate::scale;
use crate::widgets;
use gpui_kit::{App, RenderImage, Window};
use log::warn;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// How soon, in seconds, a frame that is due is looked for again while the card is still at work on the one before it.
const RECHECK: f32 = 1.0 / 120.0;

/// The frame of a program that the window's atlas holds, with the key of the scene it was drawn for: it is given up when the scene changes, or when the scene has no program.
pub(super) struct Taken {
    scene: String,
    image: Arc<RenderImage>,
}

/// The program that a scene names, where the window carries one of that name, may move (`still` is false) and the person has not turned the scene's motion off: a scene at rest is its still picture.
pub(super) fn program_of(scene: &SceneData, still: bool) -> Option<&'static Program> {
    if still || scene.answers.pace == Pace::Off {
        return None;
    }
    scene.shader.as_deref().and_then(shader_scenes::program)
}

/// Where the message box stands, as the programs' first row of their own numbers has it: the shares of the picture that it spans (its left and its right across, its top up from the picture's lower edge). The
/// box is as wide as the Thread's column, in the middle of the room, and stands `foot` points up from the room's lower edge. While the field stands in the middle of an empty Thread there is no box at the
/// foot, and the row is all zeros: the programs then keep to the layout they have for a box nobody has measured.
fn message_box(room: (f32, f32), card: Rect, foot: Option<f32>) -> [f32; 16] {
    let mut params = [0.0; 16];
    let Some(foot) = foot.filter(|foot| *foot > 0.0 && card.w > 0.0 && card.h > 0.0) else { return params };
    let column = COLUMN.min(room.0);
    let left = (room.0 - column) / 2.0 - card.x;
    params[0] = (left / card.w).clamp(0.0, 1.0);
    params[2] = ((left + column) / card.w).clamp(0.0, 1.0);
    params[3] = ((card.y + card.h - (room.1 - foot)) / card.h).clamp(0.0, 1.0);
    params
}

/// What the Thread behind the scene is doing, as the runner takes it: the six states that the window keeps of the session for every scene (`answer::Session`), as they are.
fn work_of(session: &answer::Session) -> Work {
    Work { busy: session.busy, pace: session.pace, waiting: session.waiting, making: session.making, trouble: session.trouble, helpers: session.helpers }
}

/// One paint's turn of the program of a scene, given the frame the painter made: a scene that has a program shows what the program drew in place of its first picture, and one that has none
/// gives up what a program of an earlier scene left in the atlas. Where the painter had no frame (the scene is hidden) there is nothing to put the picture in, and the program is left as it is.
pub(super) fn drive(state: &Rc<RefCell<State>>, shader: Option<&'static Program>, input: &Input<'_>, output: Option<Output>, window: &mut Window, cx: &mut App) -> Option<Output> {
    let mut output = output;
    match (shader, output.as_mut()) {
        (Some(shader), Some(output)) => state.borrow_mut().run_program(shader, input, output, window, cx),
        (None, _) => state.borrow_mut().release_program(window, cx),
        (Some(_), None) => {}
    }
    output
}

impl State {
    /// One frame of a scene that has a program: the program is started when it is first asked for, and, while the scene runs, is told of the moment and of the hand (`Step`); the frame that the card finished
    /// takes the place of the scene's first layer, where that lies, and the time until the next frame is due is put to what the frame waits for. Where the scene does not run the last frame stands, and
    /// where the program cannot be made or stops, the still picture is what shows.
    fn run_program(&mut self, program: &'static Program, input: &Input<'_>, output: &mut Output, window: &mut Window, cx: &mut App) {
        let key = input.scene.key();
        // What was drawn for another scene is not this one's.
        if self.shader_held.as_ref().is_some_and(|taken| taken.scene != key) {
            self.give_up_frame(window, cx);
        }
        if self.shader.as_ref().is_some_and(|live| live.program().name != program.name) {
            self.shader = None;
        }
        if self.shader.is_none() && input.runs && self.shader_failed != Some(program.name) {
            match Live::start(program, input.now) {
                Ok(live) => self.shader = Some(live),
                Err(why) => {
                    warn!("the scene program `{}` does not run: {why}", program.name);
                    self.shader_failed = Some(program.name);
                }
            }
        }
        let mut fresh = None;
        let mut failed = false;
        let mut due = None;
        if let Some(live) = self.shader.as_mut() {
            if input.runs {
                let contact = input.pointer.map(|(x, y)| Contact {
                    id: 0,
                    at: [x - input.card.x, y - input.card.y],
                    down: self.touches.borrow().is_down(),
                    over: shader_scenes::over_column(x, input.room.0, COLUMN),
                });
                let still = input.pictures.first().and_then(|picture| match picture {
                    Picture::Ready(image) => Some(image.as_ref()),
                    Picture::Reading | Picture::Unreadable => None,
                });
                let step = Step {
                    now: input.now,
                    points: (input.card.w, input.card.h),
                    density: input.pixels * scale::factor(),
                    dark: input.scene.dark.unwrap_or(false),
                    contacts: contact.as_slice(),
                    still,
                    params: message_box(input.room, input.card, input.foot),
                    pace: input.scene.answers.pace.factor(),
                    work: work_of(&self.session),
                    sync: widgets::step_mode(),
                };
                match live.step(&step) {
                    Ok(image) => fresh = image,
                    Err(why) => {
                        warn!("the scene program `{}` stopped: {why}", program.name);
                        failed = true;
                    }
                }
                due = Some(live.wait(input.now).max(RECHECK));
            } else {
                live.rest();
            }
        }
        if failed {
            self.shader = None;
            self.shader_failed = Some(program.name);
            self.give_up_frame(window, cx);
            return;
        }
        if let Some(image) = fresh
            && let Some(old) = self.shader_held.replace(Taken { scene: key, image })
        {
            cx.drop_image(old.image, Some(window));
        }
        if let (Some(taken), Some(first)) = (&self.shader_held, output.placed.iter_mut().find(|placed| placed.index == 0)) {
            first.image = taken.image.clone();
            first.at = input.card;
        }
        if let Some(wait) = due {
            output.wait = Some(output.wait.map_or(wait, |least| least.min(wait)));
        }
    }

    /// A scene that has no program: whatever a program of an earlier one left is given up, to the window's atlas too.
    fn release_program(&mut self, window: &mut Window, cx: &mut App) {
        self.shader = None;
        self.shader_failed = None;
        self.give_up_frame(window, cx);
    }

    fn give_up_frame(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(taken) = self.shader_held.take() {
            cx.drop_image(taken.image, Some(window));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_box_is_the_column_in_the_middle_of_the_room_and_as_high_as_the_foot_says_and_none_in_an_empty_thread() {
        let card = Rect::new(0.0, 0.0, 1600.0, 900.0);
        assert_eq!(message_box((1600.0, 900.0), card, None), [0.0; 16], "no foot: no box");
        let [left, bottom, right, top, ..] = message_box((1600.0, 900.0), card, Some(180.0));
        assert!((left - 0.2562).abs() < 1e-3 && (right - 0.7437).abs() < 1e-3, "the column's 780 points in the middle: {left} {right}");
        assert_eq!((bottom, top), (0.0, 0.2), "its top is 180 of the 900 points up");
        let wide = Rect::new(-40.0, -10.0, 1680.0, 940.0);
        let [left, _, right, top, ..] = message_box((1600.0, 900.0), wide, Some(180.0));
        assert!(left > 0.2 && right < 0.8 && right > left, "a card that reaches past the room is measured from its own corner");
        assert!((top - 210.0 / 940.0).abs() < 1e-4, "and from its own foot, which lies 30 points below the room's: {top}");
        let narrow = message_box((500.0, 900.0), Rect::new(0.0, 0.0, 500.0, 900.0), Some(100.0));
        assert_eq!((narrow[0], narrow[2]), (0.0, 1.0), "a room narrower than the column is all box");
    }

    #[test]
    fn the_six_states_of_the_session_reach_the_runner_as_they_are() {
        assert_eq!(work_of(&answer::Session::default()), Work::default(), "a quiet Thread tells nothing");
        let session = answer::Session { busy: true, pace: 3, waiting: true, making: true, trouble: true, helpers: 2 };
        assert_eq!(work_of(&session), Work { busy: true, pace: 3, waiting: true, making: true, trouble: true, helpers: 2 });
    }

    #[test]
    fn a_scene_has_a_program_only_where_it_names_one_the_app_carries_and_the_window_may_move() {
        let mut scene = SceneData::sample("plugin", "scene", "Scene");
        assert!(program_of(&scene, false).is_none(), "a scene that names none has none");
        scene.shader = Some("semicolony".to_string());
        assert_eq!(program_of(&scene, false).map(|program| program.name), Some("semicolony"));
        assert!(program_of(&scene, true).is_none(), "a window that asked for less motion, and a scripted run, draw the still picture");
        scene.answers.pace = Pace::Off;
        assert!(program_of(&scene, false).is_none(), "a scene whose motion the person turned off is its still picture");
        scene.answers.pace = Pace::Calm;
        assert!(program_of(&scene, false).is_some(), "and a calm one runs, slower");
        scene.shader = Some("no-such-scene".to_string());
        assert!(program_of(&scene, false).is_none(), "a name the app does not carry leaves the still picture");
    }
}
