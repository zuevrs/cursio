//! The word of each agent's own screen that goes back to an earlier message in the agent's REAL history, for the six agents of the third parity study (b5532). A Thread cannot do it: ACP has no
//! call that cuts a session at a message (`session/fork` copies the whole session and takes no anchor; Droid and Hermes say `fork` at the handshake, and Hermes' recorded fork answers only
//! the lineage of the copy, `_meta.hermes.sessionProvenance`; Gemini CLI, Grok, Devin and Antigravity say no `fork` at all), so what the Thread owes is to say where the screen is, and never to
//! send the word to the model as words. The words are from the agents' own pages (`.par/runs/study_thread_parity_group_c_1205/docs/`): Droid's `/rewind-conversation`, Hermes' and Grok's
//! and Antigravity's `/rewind`, Gemini CLI's `/rewind` and `/restore`, and Devin's `/steps`, which lists the steps that its `/fork [step]` and `/revert [step]` take (those two are the window's own
//! in every Thread: `Builtin::Fork` and `Builtin::Undo`).

use super::screen_lists_tests::{ADVERTISED, thread_of, typed_forms};
use super::*;
use crate::vendors::VendorId;

/// Each agent and the commands of its screen that go back, or list where to go back to, in its real history.
const WORDS: [(VendorId, &[&str]); 6] = [
    (VendorId::Droid, &["rewind-conversation"]),
    (VendorId::Hermes, &["rewind"]),
    (VendorId::Gemini, &["rewind", "restore"]),
    (VendorId::Grok, &["rewind"]),
    (VendorId::Devin, &["steps"]),
    (VendorId::Antigravity, &["rewind"]),
];

#[test]
fn the_word_of_each_screen_that_goes_back_in_its_real_history_is_said_where_it_is_and_never_sent_to_the_model() {
    for (id, names) in WORDS {
        let card = id.spec();
        let talk = thread_of(card, &ADVERTISED);
        for &name in names {
            for text in typed_forms(name) {
                assert_eq!(said(&talk, &[], &text), Said::Away(name), "{}: {text:?} is a command of its screen, and the Thread cannot go back in the agent's history", card.display_name);
            }
        }
    }
}
