//! What the Thread behind a scene is doing, as the programs that answer it read it: six slow states in two rows of the program's own numbers (`Moment::params`, rows 1 and 2; row 0 is where the message box
//! stands). The window already keeps them for every scene (`Session`); this is the plain copy that the runner takes, so that the runner knows nothing of the Thread. A program that does not read the rows is
//! told nothing it can see, and a program that does is as it always is while every row is zero.

/// The most that the pace and the helpers can say: as high as the window counts them.
pub const MOST_PACE: u8 = 4;
pub const MOST_HELPERS: u8 = 4;

/// Where the rows start in a program's numbers (`params[ROW]`): busy, pace, waiting and making in the first, trouble and helpers in the second.
const ROW: usize = 4;

/// How long, in seconds, a school of helpers takes to come to its whole and to go back to nothing: a helper that comes or leaves is seen to, and the count does not jump.
const HELPERS_UP: f32 = 1.2;
const HELPERS_DOWN: f32 = 3.0;

/// The states of the Thread behind a scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    /// A turn runs and the agent is not stopped for the person.
    pub busy: bool,
    /// How much goes on at once, 0 (nothing) to `MOST_PACE`.
    pub pace: u8,
    /// A question or a permission waits for the person.
    pub waiting: bool,
    /// A file is being written now.
    pub making: bool,
    /// The newest thing that ended failed, and nothing after it mended it.
    pub trouble: bool,
    /// How many helpers work, 0 to `MOST_HELPERS`.
    pub helpers: u8,
}

/// What the runner keeps of the Thread's states between frames: the helpers' count, the one thing of the rows that is eased, so that a school of fry comes in and goes out over a second or two. The
/// yes-or-no states are given as they are: a program that keeps a clock of its own for each (the seconds since a turn ended) needs them sharp.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rows {
    helpers: f32,
}

impl Rows {
    /// The helpers' count as the programs are told it now.
    #[cfg(test)]
    pub fn helpers(&self) -> f32 {
        self.helpers
    }

    /// Lets `seconds` go by with `work` as it stands, and writes its two rows into `params`. Nothing else of `params` is touched.
    pub fn write(&mut self, work: &Work, seconds: f32, params: &mut [f32; 16]) {
        let target = f32::from(work.helpers.min(MOST_HELPERS));
        let seconds = if seconds.is_finite() { seconds.clamp(0.0, 1.0) } else { 0.0 };
        self.helpers = if target > self.helpers { (self.helpers + seconds / HELPERS_UP).min(target) } else { (self.helpers - seconds / HELPERS_DOWN).max(target) };
        params[ROW] = f32::from(u8::from(work.busy));
        params[ROW + 1] = f32::from(work.pace.min(MOST_PACE));
        params[ROW + 2] = f32::from(u8::from(work.waiting));
        params[ROW + 3] = f32::from(u8::from(work.making));
        params[ROW + 4] = f32::from(u8::from(work.trouble));
        params[ROW + 5] = self.helpers;
    }
}

#[cfg(test)]
mod tests;
