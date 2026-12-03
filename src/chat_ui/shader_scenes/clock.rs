//! The clock of a scene program: how many seconds of its own time have gone, when its next frame is due and the step each frame is told. It holds no clock of its own: the window gives it the moment
//! (seconds from any steady clock, or the stepped one of a scripted run), so a test that gives it moments by hand sees what the window would.

/// The longest step a frame is told, in seconds: a window that was not drawn for a while does not make the creatures of a scene jump when it is drawn again.
pub const MOST_STEP: f32 = 0.1;

/// How early a frame may come and still count as on time, as a share of the period: a frame asked for at the period's end is drawn then, not a whole period later for being a hair early.
const EARLY: f32 = 0.1;

/// What a frame is told of the moment it is drawn at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// The scene's own seconds: 0 at its first frame, and only the time it was drawn in counts.
    pub time: f32,
    /// The seconds since the frame before, never more than `MOST_STEP`.
    pub dt: f32,
    /// How many frames were drawn before this one.
    pub frame: u32,
}

#[derive(Clone, Debug)]
pub struct Clock {
    period: f32,
    time: f64,
    frame: u32,
    last: Option<f64>,
    /// How many seconds of the scene's own time go in a second of the window's: 1 as the author made it, half for a calm scene.
    pace: f32,
}

impl Clock {
    /// A clock for a scene that is drawn `fps` times a second (1 to 60).
    pub fn new(fps: f32) -> Clock {
        Clock { period: 1.0 / fps.clamp(1.0, 60.0), time: 0.0, frame: 0, last: None, pace: 1.0 }
    }

    /// The frame that is due at `now` (seconds on the window's clock), if one is: the first at once, and then one when a period has gone. A frame that was drawn later than its period was due
    /// is told how long it was, up to `MOST_STEP`; the first one after a rest is told one period, as the time the scene did not run is not counted.
    pub fn tick(&mut self, now: f64) -> Option<Tick> {
        let Some(last) = self.last else {
            self.last = Some(now);
            return Some(self.advance(self.period));
        };
        let gap = (now - last) as f32;
        if gap < self.period * (1.0 - EARLY) {
            return None;
        }
        self.last = Some(now);
        Some(self.advance(gap.min(MOST_STEP)))
    }

    /// The pace the scene's own time goes at (`Pace::factor`): the frames come as often as before and each is told the smaller step, so a calm scene is slow and not a slide show.
    pub fn set_pace(&mut self, pace: f32) {
        self.pace = pace.clamp(0.0, 1.0);
    }

    fn advance(&mut self, dt: f32) -> Tick {
        let dt = dt * self.pace;
        if self.frame > 0 {
            self.time += f64::from(dt);
        }
        let tick = Tick { time: self.time as f32, dt, frame: self.frame };
        self.frame = self.frame.wrapping_add(1);
        tick
    }

    /// How long, in seconds, until the next frame is due (0 where one is due now or none was drawn yet): what the window waits before it asks to be drawn again.
    pub fn wait(&self, now: f64) -> f32 {
        self.last.map_or(0.0, |last| (self.period - (now - last) as f32).max(0.0))
    }

    /// The scene did not run (it was out of sight, or the window may not move): the time that goes before the next frame is not the scene's.
    pub fn rest(&mut self) {
        self.last = None;
    }

    /// The program's textures were made again, empty: its next frame is told it is the first, as a program that has just begun is, and the time goes on.
    pub fn begin_again(&mut self) {
        self.frame = 0;
    }
}

#[cfg(test)]
mod tests;
