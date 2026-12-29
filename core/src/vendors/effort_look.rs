//! How the effort card of the model's menu looks for one agent (`design16_effort_slider`, the owner's words of 2026-10-24 23:30: "хочу такое
//! сделать. можно для разного агента по своему"). The card is the same engine for every agent (`chat_ui::effort_card`); what is the agent's own is
//! here, in its card of the table of vendors: the WORD that names its top stop where the agent has one of its own, the KIND of show that the
//! cells of the track play, and the SHAPE of the handle (the agent's own mark stands on it, so every agent has a glyph of its own without a drawing of ours).
//! The colour is not the agent's: one accent of the theme draws every card.
//!
//! This is plain data, with no window in it, because the headless build reads the table of vendors too.

/// What the cells of the track are made of. The engine (`chat_ui::effort_card::engine`) draws each kind from a seed and a time, and one kind is
/// one agent's, so that no two agents play the same show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Show {
    /// A trail of bright cells that runs to the handle and ends in a glowing head.
    Comet,
    /// Little pixel creatures that crawl to the handle on their legs.
    Critters,
    /// Cells that light up and fade like stars, with a sparkle at the handle.
    Starfall,
    /// Slow waves of cells that swell towards the handle.
    Wave,
    /// Cells that stream into the handle and are pulled faster as they come near.
    Orbit,
    /// Small strokes, as a program writes, that run to the handle (and a pi among them).
    Glyphs,
    /// Rings of light that spread from the handle.
    Pulse,
    /// A block that sweeps the track and leaves a fading wake, as a cursor does.
    Scan,
    /// Columns that rise and fall, taller towards the handle.
    Bars,
    /// A messenger that races along the track, leaving a line of light behind it, and lands a letter at the handle.
    Courier,
}

impl Show {
    /// Every kind, so that a test can say each is somebody's.
    pub const ALL: [Show; 10] = [Show::Comet, Show::Critters, Show::Starfall, Show::Wave, Show::Orbit, Show::Glyphs, Show::Pulse, Show::Scan, Show::Bars, Show::Courier];
}

/// A picture drawn in square cells, as data (`build86_effort_like_the_video`, e1): the handle of an agent whose own mark IS a figure of cells. `body` and
/// `eyes` are rows of bits from the top, the leftmost cell the highest of sixteen; the eyes are the cells of `body` that are drawn in a dark colour of
/// their own. The painter (`chat_ui::effort_card::sprite`) puts every cell on a whole pixel of the screen, so that the figure is crisp at 1x and at 2x.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sprite {
    /// How many cells wide the picture is, at most sixteen.
    pub cols: u8,
    /// The set cells of each row, top to bottom.
    pub body: &'static [u16],
    /// The cells of each row that are an eye: a part of `body`.
    pub eyes: &'static [u16],
}

/// Claude's creature: the little pixel figure of the post's video that is the handle of Claude's slider (the owner's "давай зверьком", 2026-10-27), drawn
/// to the likeness of the figure that Claude Code's own start screen shows. Sixteen cells across and ten high: a body of twelve by eight, an arm that sticks
/// out two cells at each side over two rows, two eyes of one cell by two and four single legs (read from the frames of the video, `hi_30fps`).
pub const CREATURE: Sprite = Sprite {
    cols: 16,
    body: &[0x3FFC, 0x3FFC, 0x3FFC, 0x3FFC, 0xFFFF, 0xFFFF, 0x3FFC, 0x3FFC, 0x1428, 0x1428],
    eyes: &[0, 0, 0x0810, 0x0810, 0, 0, 0, 0, 0, 0],
};

/// What the handle is: a round knob, a rounded square, or a picture of cells. The agent's own mark stands on a knob or a square at the top stop; a
/// picture is the whole handle, with no plate under it and no mark on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Disc,
    Square,
    /// A figure of cells (`Sprite`): Claude's creature, which the crawling creatures of its show are too, smaller.
    Sprite(&'static Sprite),
}

/// One agent's look of the effort card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffortLook {
    /// The word that names the top stop in place of the level's own name, where the agent has a word of its own for it (Claude Code's
    /// `ultrathink`). None: the level keeps the name that the agent gives it, and only the blur that brings it in is the card's.
    pub word: Option<&'static str>,
    pub show: Show,
    pub handle: Handle,
}

/// What an agent that has no row of its own in the table takes (a command line that no card knows): a calm comet on a plain knob.
pub const DEFAULT_EFFORT_LOOK: EffortLook = EffortLook { word: None, show: Show::Comet, handle: Handle::Disc };
