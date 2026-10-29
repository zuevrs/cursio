//! How many frames in a row the strip of tabs may ask for (fix139, b415; the strip's decisions are at the top of `Render for Workspace`).
//!
//! The strip is laid out by the room that the frame before found for it, and that room changes with what is laid out in it: the button that
//! lists the tabs is there or not, and its number is wider. So a frame that finds another room, another count of items or another "can be
//! moved" than the frame before asks for one frame more. Three things can change, each once, and then the layout and the room agree. A layout
//! that never agrees (a room that is just enough for two tabs without the button and not with it) asked again at every frame for ever: a window
//! at rest that is drawn sixty times a second, and a test whose stepped clock never returns (fix131 r4 found one: the room went 288.8, 240.8,
//! 288.8 in three frames). The strip's decisions no longer swing, but nothing stopped a loop of that kind if another one came, and nothing
//! counted the passes. Now the asks stop after `AT_MOST` in a row: the strip stays as the last frame laid it, one line of the log says so, and
//! the first frame that finds the layout as the frame before left it starts the count again.
//!
//! Thirty-two is far above what a layout that settles needs. It changes three things, each once, and the longest run of asks that was seen is
//! four over 132 jumps of the window's width (a window of two, seven and fifteen tabs, at 100, 125 and 200 per cent: `strip_passes_tests`),
//! nine over the twenty seeds of 300 random steps of the model's walk and ten over five seeds of 3,000 (`model_walk_tests`, which fails a walk
//! that lets a frame go).
//! A run ends at the first frame that finds the layout as the frame before left it, and a width that is dragged ends one at each step of the
//! drag, so a drag does not add its steps up. It is far under what a person would notice, too: thirty-two frames are about half a second.

/// The asks in a row that a layout may make before it is let go.
pub(super) const AT_MOST: u8 = 32;

/// What the strip has asked for and how.
#[derive(Debug, Default)]
pub(super) struct Passes {
    /// The frames in a row that asked for one more because the layout had moved.
    in_a_row: u8,
    /// How many frames found the layout moved and did not ask, because the run was at `AT_MOST`.
    gave_up: u32,
    /// The log was told that this run did not settle.
    told: bool,
    /// For a test: the longest run of asks so far.
    #[cfg(test)]
    longest: u8,
    /// For a test: the asks made in all.
    #[cfg(test)]
    asked: u32,
    /// For a test: the points added to the room in every other frame, to make a layout that never settles.
    #[cfg(test)]
    wobble: f32,
    /// For a test: the frames that went through the strip's decisions, so that the wobble can come and go.
    #[cfg(test)]
    frames: u32,
}

impl Passes {
    /// A frame found the layout moved (`seen` is its room, how many items it holds, and whether it can be moved): whether it may ask for
    /// one more frame.
    pub(super) fn may_ask_again(&mut self, seen: (f32, usize, bool)) -> bool {
        self.frame();
        if self.in_a_row >= AT_MOST {
            self.gave_up = self.gave_up.saturating_add(1);
            if !self.told {
                self.told = true;
                log::warn!(
                    "the strip of tabs asked for {AT_MOST} frames in a row and its layout still moves (room {:.1}, {} items, moved {}): it stays as it is laid",
                    seen.0,
                    seen.1,
                    seen.2
                );
            }
            return false;
        }
        self.in_a_row = self.in_a_row.saturating_add(1);
        #[cfg(test)]
        {
            self.longest = self.longest.max(self.in_a_row);
            self.asked += 1;
        }
        true
    }

    /// A frame found the layout as the frame before left it: the run is over.
    pub(super) fn settled(&mut self) {
        self.frame();
        self.in_a_row = 0;
        self.told = false;
    }

    /// The points that a test adds to the room that the strip judges by in this frame; none where a person is.
    pub(super) fn wobble_now(&self) -> f32 {
        #[cfg(test)]
        {
            if self.frames.is_multiple_of(2) { 0.0 } else { self.wobble }
        }
        #[cfg(not(test))]
        {
            0.0
        }
    }

    fn frame(&mut self) {
        #[cfg(test)]
        {
            self.frames += 1;
        }
    }

    /// A test makes a layout that never settles (the room moves by `points` in every other frame, the first frame that is drawn after this
    /// among them), or, with 0, lets it settle.
    #[cfg(test)]
    pub(super) fn wobble_by(&mut self, points: f32) {
        self.wobble = points;
        self.frames = 1;
    }

    /// The frames in a row that have asked just now.
    #[cfg(test)]
    pub(super) fn in_a_row(&self) -> u8 {
        self.in_a_row
    }

    /// The longest run of asks that the strip has made.
    #[cfg(test)]
    pub(super) fn longest(&self) -> u8 {
        self.longest
    }

    /// How many frames found the layout moved and were let go at the limit.
    #[cfg(test)]
    pub(super) fn gave_up(&self) -> u32 {
        self.gave_up
    }

    /// Starts the count of the longest run again.
    #[cfg(test)]
    pub(super) fn forget_longest(&mut self) {
        self.longest = 0;
    }

    /// The asks made in all.
    #[cfg(test)]
    pub(super) fn asked(&self) -> u32 {
        self.asked
    }
}
