//! What a pane tells the first Task's note of the room it has under the field of an empty Thread.
//!
//! What hangs from the foot of the block that the field is in takes no room of its own (`chat_ui::newroom`), so that the field does not move when it comes or goes. That is also why a
//! pane that is low would run it past its foot: nothing under the field scrolls, and what is cut by the card is a line that cannot be read. So the pane tells how much room there
//! is under the block (as much as there is over it) and how wide the line is, and the note of the first Task (`chat_ui::isolation`) is drawn only where it fits.
//!
//! Three starters (`Explain this project`, `Review uncommitted changes`, `Fix failing tests`) hung there too for an agent that told no commands, and gave way to the same rule. They
//! are gone (fix394): the empty Thread is the same for every agent, and nothing but the note hangs under its field.

use super::S2;

/// The air that what hangs keeps from the pane's foot, as the field keeps the same from it when it stands at the foot (`chat_ui` gives the composer `S2` under it).
pub(crate) const AIR_UNDER: f32 = S2;

/// What the pane tells what hangs under the field of the room it has, in points of the design.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// How much room there is under the block of the field, down to the foot of the pane.
    pub under: f32,
    /// How wide the line is that what hangs wraps in: the column that the field stands in, less what it keeps at each side.
    pub line: f32,
}
