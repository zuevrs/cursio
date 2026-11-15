//! What a Thread keeps for the three facts that the foot of its card tells (`design50a_composer_row_where_access_context`): the value the mode had before the plan was switched
//! on from the access menu, so that switching it off gives the same back (`access`), and the branch the Thread is on, which the line over the field compares with the folder's
//! (`branch_notice`). The rules of both are plain data in their own files; this is only where the Thread holds what they need to remember between frames.

use super::branch_notice::Record;

/// The memory of the foot of the card.
#[derive(Default)]
pub(super) struct Memory {
    /// The value the mode had when the plan was switched on from the access menu; none when nothing is to be given back.
    pub(super) before_plan: Option<String>,
    /// The branch the Thread is on, as it last looked at the folder.
    pub(super) branch: Record,
}
