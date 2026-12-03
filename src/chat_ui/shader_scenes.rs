//! The scenes that are drawn by the pixel, on the graphics card, as a program of the app runs them: a few passes a frame over small textures that the program keeps, and a last pass that draws the
//! picture. A scene of a plugin is still data (its still picture, its name, whether it is for a dark window, and the name of the program `shader`); the program is the app's, so nothing a plugin
//! ships runs, and a scene whose program is not carried, or cannot run on this computer, shows its still picture and nothing else, as a scene does for a window that asked for less motion.
//!
//! WHAT A FRAME COSTS. A frame is handed to the card and not waited for: the window's thread takes the frame that was handed over in the paint before (one copy of the pixels, which the card draws on
//! memory it shares with the processor) and hands over the next, so that it never stands still for the card. The picture is at most `Table::max_pixels` large (a program may ask for fewer): a
//! window with more pixels than that is drawn smaller and the picture is enlarged. A scene that is not shown has no runner, and a runner that is not asked for frames asks the card for nothing.
//! The scenes are asked for at most thirty frames a second (`MOST_FPS`): the window builds its Thread again for every frame of a scene.
//!
//! The runner is for the Mac (Metal), and so is this whole module: on any other system a scene that names a program shows its still picture and nothing here is built.

mod clock;
mod frame;
mod hand;
mod prog;
mod programs;
mod runner;
mod work;

pub use hand::{Contact, over_column};
pub use work::Work;
pub use programs::{Program, program};

use clock::Clock;
use gpui_kit::RenderImage;
use hand::Hand;
use work::Rows;
use log::info;
use std::sync::Arc;
use std::time::Instant;

/// The most frames a second a scene is asked for, whatever its table says: the window builds the whole Thread again for each.
pub const MOST_FPS: f32 = 30.0;

/// What a paint tells the runner of the moment.
pub struct Step<'a> {
    /// The window's clock (the stepped one of a scripted run).
    pub now: Instant,
    /// The picture's size in the window's own points, and how many pixels of the screen one point is.
    pub points: (f32, f32),
    pub density: f32,
    /// Whether the scene is for a dark window.
    pub dark: bool,
    /// The pointer, if it is in the room.
    pub contacts: &'a [Contact],
    /// The scene's still picture, which the programs may read.
    pub still: Option<&'a RenderImage>,
    /// The scene's own four rows of numbers (`Moment::params`): where the message box stands, as shares of the picture.
    pub params: [f32; 16],
    /// How fast the scene's own time goes against the window's (`Pace::factor`): 1 as its author made it, half for a calm scene.
    pub pace: f32,
    /// What the Thread behind the scene is doing: the programs that answer it read it from two rows of their numbers (`Work`).
    pub work: Work,
    /// Whether to wait for the card (a scripted run, whose picture of a moment must be the same every time).
    pub sync: bool,
}

/// What a program that runs is made of: its table, its clock and its hand, and the card's side of it.
pub struct Live {
    program: &'static Program,
    table: prog::Table,
    clock: Clock,
    hand: Hand,
    began: Instant,
    runner: runner::Runner,
    /// What the runner keeps of the Thread's states between frames (`Rows`).
    rows: Rows,
    /// Which still picture the programs were given (its id), so that it is given once.
    still: Option<usize>,
}

impl Live {
    /// Compiles the program and makes its runner, or says why this computer cannot run it.
    pub fn start(program: &'static Program, now: Instant) -> Result<Live, String> {
        let table = program.table()?;
        let runner = runner::Runner::new(&table, &program.source()).map_err(|why| format!("`{}`: {why}", program.name))?;
        info!("the scene program `{}` runs on {}", program.name, runner.card());
        Ok(Live { program, clock: Clock::new(table.fps.min(MOST_FPS)), table, hand: Hand::default(), began: now, runner, rows: Rows::default(), still: None })
    }

    /// The program this runs.
    pub fn program(&self) -> &'static Program {
        self.program
    }

    /// How long, in seconds, until the next frame is due: what the window waits before it asks to be drawn again.
    pub fn wait(&self, now: Instant) -> f32 {
        self.clock.wait(self.seconds(now))
    }

    fn seconds(&self, now: Instant) -> f64 {
        now.saturating_duration_since(self.began).as_secs_f64()
    }

    /// The scene did not run (it was out of sight): the time that goes before it runs again is not its own.
    pub fn rest(&mut self) {
        self.clock.rest();
    }

    /// One paint's turn: the frame that the card finished is taken out as a picture (none if there is none yet), and, if the next is due, it is handed to the card. A scripted run (`sync`) waits for it,
    /// so what it takes out is the frame of this very moment.
    pub fn step(&mut self, step: &Step<'_>) -> Result<Option<Arc<RenderImage>>, String> {
        self.give_still(step.still);
        self.clock.set_pace(step.pace);
        let pixels = frame::fit(step.points, step.density, self.table.max_pixels);
        if self.runner.fit(step.points, pixels)? {
            // Its textures are empty again, so its next frame is its first.
            self.clock.begin_again();
        }
        let mut taken = self.take(false)?;
        if !self.runner.in_flight() {
            let seconds = self.seconds(step.now);
            if let Some(tick) = self.clock.tick(seconds) {
                self.hand.step(tick.time, step.contacts);
                let (count, slots) = self.hand.slots(tick.time);
                let still = step.still.map_or((1.0, 1.0), |image| {
                    let size = image.size(0);
                    (usize::from(size.width) as f32, usize::from(size.height) as f32)
                });
                let mut params = step.params;
                self.rows.write(&step.work, tick.dt, &mut params);
                let moment = frame::Moment { points: step.points, px: step.points.0 / pixels.0 as f32, tick, dark: step.dark, count, slots: &slots, params: &params, still };
                self.runner.submit(&frame::pack(&moment));
                self.hand.after_frame();
                if step.sync {
                    taken = self.take(true)?;
                }
            }
        }
        Ok(taken)
    }

    /// Gives the programs the still picture of the scene, once for each picture.
    fn give_still(&mut self, still: Option<&RenderImage>) {
        let Some(image) = still else { return };
        if self.still == Some(image.id.0) {
            return;
        }
        let size = image.size(0);
        if let Some(bytes) = image.as_bytes(0) {
            self.runner.set_still(bytes, usize::from(size.width) as u32, usize::from(size.height) as u32);
            self.still = Some(image.id.0);
        }
    }

    /// The frame the card has finished, as a picture the window can paint.
    fn take(&mut self, wait: bool) -> Result<Option<Arc<RenderImage>>, String> {
        let Some(done) = self.runner.collect(wait) else { return Ok(None) };
        let bytes = done?;
        let (across, down) = self.runner.size();
        let buffer = image::RgbaImage::from_raw(across, down, bytes).ok_or_else(|| "the frame does not fit its size".to_string())?;
        Ok(Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]))))
    }
}

#[cfg(test)]
mod tests;
