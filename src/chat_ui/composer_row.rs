//! What a Thread keeps for the facts that the foot of its card tells: the value the mode had before the plan was switched
//! on from the access menu, so that switching it off gives the same back (`access`), the branch the Thread is on, which the line over the field compares with the folder's
//! (`branch_notice`), and when its agent last finished a turn, from which the prompt cache is told warm or expired (`cache_hint`). The rules of all three are plain data in their own files; this is only where the Thread holds what they need to remember between frames.

use super::branch_notice::{Moving, Record};
use super::cache_hint::Seen;

/// The memory of the foot of the card.
#[derive(Default)]
pub(super) struct Memory {
    /// The value the mode had when the plan was switched on from the access menu; none when nothing is to be given back.
    pub(super) before_plan: Option<String>,
    /// The branch the Thread is on, as it last looked at the folder.
    pub(super) branch: Record,
    /// Where a press of `Checkout {branch}` on the line over the field has got to (`branch_notice::Moving`): what the line shows and what the next press does.
    pub(super) checkout: Moving,
    /// When the agent last finished a turn that this Thread watched.
    pub(super) cache: Seen,
    /// What the chip of the access says of omp's approval mode, which omp does not tell as an option of the session (`omp_approval`).
    pub(super) approval: super::omp_approval::State,
    /// What the ring of the context shows while a turn runs, and since when (`ring_calm`).
    pub(super) ring: super::ring_calm::Held,
}
