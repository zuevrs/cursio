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

#[test]
fn the_wake_of_gemini_stays_never_and_says_what_was_seen_of_its_load_and_what_was_not() {
    // `session/load` was answered and replayed the history (0.68.0), so a handshake that says `loadSession` is not a claim only. No turn was run after a load, so a go-back that
    // WORKS is not seen, and the card does not wake a Thread by loading it.
    let card = VendorId::Gemini.spec();
    let super::wake::Wake::Never(why) = &card.wake else { panic!("no turn after a load was seen: the Thread is not woken by one") };
    for named in ["session/load", "0.68.0", "replay"] {
        assert!(why.contains(named), "the reason names {named}: {why}");
    }
    assert!(!why.contains("traces"), "{why}");
}
