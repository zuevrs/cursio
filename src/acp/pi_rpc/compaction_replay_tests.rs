//! A compaction that pi made earlier in a session, in the session that is loaded again: the Thread has the note that a compaction ends with while it watches one (`compaction_update`, completed,
//! with the size that it began from), in the place where pi keeps the summary. The shape of the message is the one of pi's pages (`compactionSummary`, `summary`, `tokensBefore`).

use super::stand_in::*;
use super::*;

const SESSION: &str = "11111111-2222-3333-4444-555555555555";

#[test]
fn a_session_that_pi_compacted_is_loaded_again_with_the_note_of_the_compaction_and_not_its_summary() {
    let mut wire = Wire::started_in(SESSION);
    wire.pi.history = vec![
        json!({"role": "compactionSummary", "summary": "The person asked for a parser, and a long page follows.", "tokensBefore": 123456, "timestamp": 1}),
        json!({"role": "user", "content": "go on"}),
        json!({"role": "compactionSummary", "summary": "A page of an older pi, with no size."}),
    ];
    wire.asks(1, "session/load", json!({"sessionId": SESSION, "cwd": "/work", "mcpServers": []}));
    let told = updates(&wire.kept);
    let order: Vec<&str> = told.iter().map(|update| update["sessionUpdate"].as_str().unwrap_or("?")).collect();
    assert_eq!(order[..3], ["compaction_update", "user_message_chunk", "compaction_update"], "each is where pi keeps it: {told:?}");
    assert_eq!((told[0]["status"].as_str(), told[0]["tokensBefore"].as_u64()), (Some("completed"), Some(123456)));
    assert!(told[2]["tokensBefore"].is_null(), "a compaction with no size says none: {told:?}");
    assert!(told.iter().all(|update| update.get("summary").is_none()), "the page of the summary is not in the note: {told:?}");
}
