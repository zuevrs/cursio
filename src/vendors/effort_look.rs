//! How the effort card of the model's menu looks for one agent (`design16_effort_slider`, the owner's words of 2026-10-24 23:30: "хочу такое
//! сделать. можно для разного агента по своему"). The card is the same engine for every agent (`chat_ui::effort_card`); what is the agent's own is
//! here, in its card of the table of vendors: the WORD that names its top stop where the agent has one of its own, the KIND of show that the
//! track plays at the top stop, a PALETTE for the Dark schemes and another for the Light ones, and the SHAPE of the handle (the agent's own mark
//! stands on it at the top stop, so every agent has a glyph of its own without a drawing of ours).
//!
//! This is plain data, with no window in it, because the headless build reads the table of vendors too. The colours are ART of the card's
//! own and not the vendor's: where an agent's mark has a colour (`VendorSpec::mark`: Claude's orange, dsh's blue) the palette starts from it,
//! and where the mark is black and white or was never sampled (omp, pi, Cursor, OpenCode, Gemini, Grok) the palette is a choice of this
//! table and claims nothing about the vendor. A Light palette is drawn for white paper and is not the Dark one turned over.

/// What the top stop's show is made of. The engine (`chat_ui::effort_card::engine`) draws each kind from a seed and a time, and one kind is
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
}

impl Show {
    /// Every kind, so that a test can say each is somebody's.
    pub const ALL: [Show; 9] = [Show::Comet, Show::Critters, Show::Starfall, Show::Wave, Show::Orbit, Show::Glyphs, Show::Pulse, Show::Scan, Show::Bars];
}

/// The two colours of a look on one kind of ground, `0xRRGGBB`: the one that the fill of the track and the dim cells are made of, and the lit
/// one that the head of the show, the glow and the name are made of (the name is moved only as far as it takes to be read on the card).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hue {
    pub base: u32,
    pub glow: u32,
}

/// What the handle is: a round knob or a rounded square. The agent's own mark stands on it at the top stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Disc,
    Square,
}

/// One agent's look of the effort card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffortLook {
    /// The word that names the top stop in place of the level's own name, where the agent has a word of its own for it (Claude Code's
    /// `ultrathink`). None: the level keeps the name that the agent gives it, and only the blur that brings it in is the card's.
    pub word: Option<&'static str>,
    /// Whether that word is drawn as a moving rainbow, as Claude Code's own `ultrathink` is on its screen (`build64_effort_show_details`, s3): the top
    /// words of the others take the look's colour. Only a card that has a word of its own has one.
    pub rainbow: bool,
    pub show: Show,
    pub handle: Handle,
    /// The colours on a dark ground and on a light one.
    pub dark: Hue,
    pub light: Hue,
}

/// What an agent that has no row of its own in the table takes (a command line that no card knows): a calm comet in slate, which no card of the
/// nine has.
pub const DEFAULT_EFFORT_LOOK: EffortLook = EffortLook {
    word: None,
    rainbow: false,
    show: Show::Comet,
    handle: Handle::Disc,
    dark: Hue { base: 0x8B93A7, glow: 0xE6E9F2 },
    light: Hue { base: 0x4A5368, glow: 0x7C86A0 },
};
