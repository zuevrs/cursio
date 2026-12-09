//! What a REAL Gemini CLI 0.68.0 (2026-11-21) said of its sessions, against the card: its handshake lists none and its chat files fill the asked list (`gemini_sessions`), and what it replayed on a
//! `session/load`. The wires are `acp::tests::gemini_real_wires`'s and `acp::tests::gemini_real_list`'s; this is the card's side.

use super::*;
use crate::sessions::Product;

// Mended to the new fact (the Sessions panel of Gemini CLI, b5529): the name said that its files are not read, and they are, for the folder that is asked about, to fill the asked list in place of the
// answer that its handshake cannot give. The three claims below are as they were: no reader of its own (`sessions`), no files kept in the way that makes it never asked, and an asked store.
#[test]
fn gemini_is_a_product_through_its_asked_store_and_its_chat_files_fill_that_list_and_are_no_store_of_their_own() {
    let card = VendorId::Gemini.spec();
    // Its sessions are files, and the format was seen (JSONL under `~/.gemini/tmp/<folder>/chats/`): `gemini_sessions` reads them into the asked list, so `sessions` is None and the card
    // does not say that it keeps files (an agent that does is never asked: `asked::askers`). Its handshake has no `sessionCapabilities`, so what the asked store was given by the program is nothing. The store is
    // what `Product::Gemini` is made of (`sessions.rs`: a card is a product where it has a reader or an asked store): without it the line that starts Gemini CLI again in a session (`lineage::way_back`,
    // `Product::resume_pane`) would be gone for it, and a trial window of 2026-11-21 went back into a Thread's session with that line.
    assert!(card.sessions.is_none() && !card.keeps_local_session_files);
    assert!(card.asked_sessions.is_some());
    assert!(Product::try_from(VendorId::Gemini).is_ok(), "an agent with neither a reader nor an asked store is no product");
    assert_eq!(Product::Gemini.binary(), "gemini");
}

// Mended to the new fact (a real go-back of 2026-12-09, Gemini CLI 0.73.0): the test said `Never` because no turn after a load was seen. One was: in a second process `session/load` told the old answer again and the next
// answer held the word that only the first turn had been given (`traces/gemini/gemini_resume.jsonl`, read by `wake_traces_tests`), so the card wakes a Thread by loading it.
#[test]
fn the_wake_of_gemini_is_load_since_a_turn_after_a_load_was_seen() {
    assert!(matches!(VendorId::Gemini.spec().wake, super::wake::Wake::Load));
}
