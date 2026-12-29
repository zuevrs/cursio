//! A compaction that the agent runs and says nothing of: the Thread puts the live line itself and ends it with ONE note (`VendorAcpQuirks::compaction_without_frames`). A real Hermes Agent (`/compress`, 69
//! seconds) and a real Antigravity (`/compact`, 13 seconds), asked after ten turns of 150 words each (the real runs of 2026-12-09), sent no frame while they compacted: the Thread stood still, and Hermes then
//! said three sentences of its own where Antigravity said no word at all. The frames here are stand-ins that follow what those runs said, with the words of Hermes as it said them (no real agent is run).

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

/// The live line that the Thread says of a compaction, as every route says it.
const COMPACTING: &str = "Compacting context\u{2026}";
/// What Hermes Agent said of its `/compress`, as the real run said it (its three sentences).
const HERMES_SAID: &str = "Compressed: 20 \u{2192} 12 messages\nApprox request size: ~3,490 \u{2192} ~4,789 tokens\nNote: fewer messages can still raise this estimate when compression rewrites the transcript into denser summaries.";

/// A Thread of `vendor`, up, with nothing said.
fn thread_up(vendor: VendorId) -> Talk {
    let mut talk = Talk::new(thread_of(vendor));
    talk.up();
    talk.heard();
    talk
}

/// The person types `words` in the Thread: what a window was told.
fn types(talk: &mut Talk, words: &str) -> Vec<chat::Event> {
    talk.says(chat::Input::Say { text: words.into(), files: Vec::new() });
    talk.heard()
}

/// The turn that was last begun ends with `reason`: what a window was told.
fn ends(talk: &mut Talk, reason: &str) -> Vec<chat::Event> {
    let id = last_prompt(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": reason}}));
    talk.heard()
}

/// What the live line said last.
fn live_line(told: &[chat::Event]) -> Option<String> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Working { doing, .. } => Some(doing.clone()),
        _ => None,
    })?
}

/// The words of the notes that a window was told.
fn notes(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| if let chat::Event::Note { text, .. } = event { Some(text.clone()) } else { None }).collect()
}

/// The words that a window was told as the agent's own.
fn said_words(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| if let chat::Event::Said { text, .. } = event { Some(text.clone()) } else { None }).collect()
}

#[test]
fn hermes_compress_has_the_live_line_for_the_turns_length_and_ends_with_one_note_that_has_its_amount_and_none_of_its_three_sentences() {
    let mut talk = thread_up(VendorId::Hermes);
    let told = types(&mut talk, "/compress");
    assert_eq!(live_line(&told).as_deref(), Some(COMPACTING), "the line is put when the command is typed: {told:?}");
    // 69 seconds with no frame at all, and the line is still the one that was put.
    talk.later(Duration::from_secs(69));
    talk.ev(Ev::Tick);
    let still = talk.heard();
    assert!(live_line(&still).is_none_or(|line| line == COMPACTING), "nothing took the line away: {still:?}");
    assert!(said_words(&still).is_empty(), "nothing is said before the end: {still:?}");
    talk.update(said(HERMES_SAID));
    let told = ends(&mut talk, "end_turn");
    assert_eq!(notes(&told), ["Context compacted: 20 \u{2192} 12 messages"], "ONE note, with the amount that the agent said: {told:?}");
    assert!(said_words(&told).is_empty(), "its three sentences are not said as well: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { .. })), "the turn ended: {told:?}");
}

#[test]
fn antigravity_compact_has_the_live_line_and_ends_with_one_note_though_it_says_no_word() {
    let mut talk = thread_up(VendorId::Antigravity);
    let told = types(&mut talk, "/compact");
    assert_eq!(live_line(&told).as_deref(), Some(COMPACTING), "{told:?}");
    talk.later(Duration::from_secs(13));
    let told = ends(&mut talk, "end_turn");
    assert_eq!(notes(&told), ["Context compacted"], "the end is said though no word came: {told:?}");
    assert!(said_words(&told).is_empty(), "{told:?}");
}

/// The unified program, which Cursor Agent's card and Grok's both run (the real runs of 2026-12-11, `/compact` sent as a prompt: 20 seconds, then done, with a `checkpoint` of the files and no word, no status and no
/// figure; the ring read 28292 and then 0, and the next prompt went on). The frames here follow that: none while it compacts. No real agent is run.
#[test]
fn the_unified_program_has_the_live_line_and_ends_with_one_note_though_it_says_only_a_checkpoint() {
    for vendor in [VendorId::Cursor, VendorId::Grok] {
        let mut talk = thread_up(vendor);
        let told = types(&mut talk, "/compact");
        assert_eq!(live_line(&told).as_deref(), Some(COMPACTING), "{vendor:?}: the line is put when the command is typed: {told:?}");
        // 20 seconds with no frame, and the line is still the one that was put.
        talk.later(Duration::from_secs(20));
        talk.ev(Ev::Tick);
        let still = talk.heard();
        assert!(live_line(&still).is_none_or(|line| line == COMPACTING), "{vendor:?}: nothing took the line away: {still:?}");
        assert!(said_words(&still).is_empty(), "{vendor:?}: nothing is said before the end: {still:?}");
        let told = ends(&mut talk, "end_turn");
        assert_eq!(notes(&told), ["Context compacted"], "{vendor:?}: the end is said though no word came, and with no amount, for the program says none: {told:?}");
        assert!(said_words(&told).is_empty(), "{vendor:?}: {told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Done { .. })), "{vendor:?}: the turn ended: {told:?}");
        // The next prompt goes on as any turn does: the line of the compaction is not carried over to it.
        let told = types(&mut talk, "go on");
        assert_ne!(live_line(&told).as_deref(), Some(COMPACTING), "{vendor:?}: {told:?}");
    }
}

#[test]
fn a_compaction_that_was_stopped_is_not_said_to_be_done() {
    for (vendor, command) in [(VendorId::Hermes, "/compress"), (VendorId::Antigravity, "/compact"), (VendorId::Cursor, "/compact"), (VendorId::Grok, "/compact")] {
        let mut talk = thread_up(vendor);
        types(&mut talk, command);
        let told = ends(&mut talk, "cancelled");
        assert!(notes(&told).iter().all(|note| !note.contains("compacted")), "{vendor:?}: no note says that it was done: {told:?}");
    }
}

#[test]
fn hermes_words_that_say_no_amount_are_said_as_they_were_and_are_no_note_of_a_compaction() {
    let mut talk = thread_up(VendorId::Hermes);
    types(&mut talk, "/compress");
    let words = "Nothing to compress: the conversation is too short.";
    talk.update(said(words));
    let told = ends(&mut talk, "end_turn");
    assert_eq!(said_words(&told), [words], "{told:?}");
    assert!(notes(&told).iter().all(|note| !note.contains("compacted")), "a refusal is no compaction: {told:?}");
}

#[test]
fn only_the_card_s_own_command_has_the_line_and_no_other_word_or_card() {
    // Hermes has `/compress` and not `/compact`; a word that only begins with the command is another command; Gemini CLI says nothing of a compaction of its own.
    for (vendor, command) in [
        (VendorId::Hermes, "/compact"),
        (VendorId::Hermes, "/compressor now"),
        (VendorId::Hermes, "compress"),
        (VendorId::Antigravity, "/compress"),
        (VendorId::Gemini, "/compress"),
        (VendorId::Gemini, "/compact"),
        (VendorId::Cursor, "/compactor now"),
        (VendorId::Grok, "/compress"),
        (VendorId::Grok, "compact"),
    ] {
        let mut talk = thread_up(vendor);
        let told = types(&mut talk, command);
        assert_ne!(live_line(&told).as_deref(), Some(COMPACTING), "{vendor:?} {command}: no line is put for what is not the card's own command: {told:?}");
        talk.update(said("fine"));
        let told = ends(&mut talk, "end_turn");
        assert_eq!(said_words(&told), ["fine"], "{vendor:?} {command}: what the agent says is said: {told:?}");
        assert!(notes(&told).iter().all(|note| !note.contains("compacted")), "{vendor:?} {command}: {told:?}");
    }
}

#[test]
fn the_command_that_a_card_names_is_what_its_real_run_typed_and_no_other_card_names_one() {
    for vendor in VendorId::ALL {
        let named = vendor.spec().acp_quirks.compaction_without_frames();
        // Mended to the new fact: the unified program that Cursor Agent's card and Grok's both run says only a checkpoint while it compacts (the real runs of 2026-12-11), so both cards name `/compact` too.
        let wanted = match vendor {
            VendorId::Hermes => Some("compress"),
            VendorId::Antigravity | VendorId::Cursor | VendorId::Grok => Some("compact"),
            _ => None,
        };
        assert_eq!(named, wanted, "{vendor:?}");
    }
}

#[test]
fn the_amount_of_hermes_is_its_first_sentence_in_its_own_numbers_and_nothing_else_is_an_amount() {
    let card = VendorId::Hermes.spec().acp_quirks;
    let arrow = "20 \u{2192} 12 messages";
    assert_eq!(card.compaction_amount(HERMES_SAID).as_deref(), Some(arrow), "as it said it");
    assert_eq!(card.compaction_amount(&HERMES_SAID.replace('\n', " ")).as_deref(), Some(arrow), "its sentences run together");
    assert_eq!(card.compaction_amount("Compressed: 20 -> 12 messages.").as_deref(), Some(arrow), "the arrow of plain letters, and a full stop");
    assert_eq!(card.compaction_amount("  Compressed: 1 \u{2192} 1 message").as_deref(), Some("1 \u{2192} 1 message"));
    for words in ["", "Nothing to compress", "Compressed: many \u{2192} 12 messages", "Compressed: 20 \u{2192} 12 bytes", "Compressed: 20 12 messages", "compressed: 20 \u{2192} 12 messages", "Compressed:"] {
        assert_eq!(card.compaction_amount(words), None, "{words:?}");
    }
}
