//! Three things that are all called voice, and are three things: words that are dictated into the field (`Action::Dictation`), a conversation in which the person speaks and the Thread's reply is
//! read aloud (`Action::Conversation`), and a native call in which the agent itself listens and speaks (`Action::NativeCall`).
//!
//! The first two are Cursio's own and need nothing of the agent but its text: dictation puts words in the field and sends nothing; a conversation hands what it heard to the Thread as a typed
//! message does. The third is the agent's, and today nothing confirms it: no agent says it in an answer that this program reads, and no driver here places such a call. It is NEVER taken from
//! an audio block that the agent takes in a message (`promptCapabilities.audio` is about a file), from the agent's name or brand, or from a method that a generated list of its protocol has (a
//! name in a list is not a promise that anything answers it). So the answer is `Unsupported` for the agents that were looked at and `Unknown` for the rest, and a reader that places a call only
//! on a confirmed answer places none.

use super::{Ability, Block, Evidence};
use crate::vendors::VendorId;

/// Whether a spoken conversation can be held with this agent: its last visible reply of a turn is told apart from what it says on the way (`voice::turns::Agent`). The others are refused at the
/// start and not pretended to be supported. The lookup of the conversation (`chat_ui::voice_agent_of`) is held to this by a test.
pub fn tells_its_reply_apart(card: VendorId) -> bool {
    matches!(card, VendorId::Omp | VendorId::Codex | VendorId::Claude)
}

/// The standing of the native call of this session. What was recorded of the three agents that were looked at: Claude Code's adapter ignores an audio block, Codex's adapter ignores the
/// realtime methods of its server (2.13.0 and 2.16.0), and omp's `live_*` commands are not spoken by its bridge. A recorded refusal is not a word of the agent in this run, so it is `Recorded`.
/// For any other agent nothing is known, and an unknown call is no call.
pub(super) fn native_call(card: Option<VendorId>) -> Ability {
    match card {
        Some(VendorId::Claude | VendorId::Codex | VendorId::Omp) => Ability::Unsupported(Evidence::Recorded),
        _ => Ability::Unknown,
    }
}

/// The text conversation: Cursio's own, for an agent whose reply is told apart, while the Thread takes text (`stops` is what stops it now, if anything). An agent that no card names is not
/// known to be one of them.
pub(super) fn text_conversation(card: Option<VendorId>, stops: Option<Block>) -> Ability {
    match card {
        None => Ability::Unknown,
        Some(card) if !tells_its_reply_apart(card) => Ability::Unsupported(Evidence::Ours),
        Some(_) => stops.map_or(Ability::Confirmed(Evidence::Ours), |block| Ability::Blocked(block, Evidence::Ours)),
    }
}
