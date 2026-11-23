//! omp's protocol 2 and the history of a session in pages (b1524). In protocol 1 omp sends no frame over 1 MiB: the messages of a long session come back as
//! `success: false` ("RPC response exceeded the transport limit", `omp_replay_failed.rs`), and so does the file of a long helper. omp offers protocol 2 in its `ready`
//! frame (`supportedProtocolVersions`, `maxFrameBytes`, `maxReassembledFrameBytes`): once the bridge has asked for it (`negotiate_protocol`) a frame over 1 MiB comes as
//! pieces (`rpc_chunk`: at most 256 KiB of the frame's bytes as base64, with `chunkId`, `index`, `count` and `byteLength`; up to 64 MiB put together), and
//! `get_messages_page` gives the messages a page at a time (at most 256 of them, some 768 KiB; `nextCursor`, `totalMessages`). The frames here are made as `rpc-frame.ts`
//! and `rpc-messages.ts` of omp 18.18.6 make them (read, not run: no real agent runs here), and the bridge is played with them a line at a time, as the program writes them.

use super::*;
use crate::acp::omp_rpc::{MAX_RPC_LINE_BYTES, OmpRpcBridge, parse_stdout_frame};
use crate::acp::wire::Message;

/// The `ready` frame of omp as the recorded wire of 18.13.3 has it (`omp-18.13.3-rpc-pong`, line 6): protocol 1 until it is asked, and 2 on offer.
const READY: &str = r#"{"type":"ready","protocolVersion":1,"supportedProtocolVersions":[1,2],"maxFrameBytes":1048576,"maxReassembledFrameBytes":67108864}"#;

/// The most bytes of a frame that one piece holds (`RPC_CHUNK_PAYLOAD_BYTES` of omp).
const PIECE: usize = 256 * 1024;

/// What `Buffer.toString("base64")` makes of `bytes`: the standard alphabet, with its padding.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let bits = group.iter().enumerate().fold(0u32, |bits, (at, byte)| bits | (u32::from(*byte) << (16 - 8 * at)));
        for at in 0..4 {
            out.push(if at <= group.len() { char::from(ALPHABET[((bits >> (18 - 6 * at)) & 63) as usize]) } else { '=' });
        }
    }
    out
}

/// A frame as omp writes it when it is over 1 MiB in protocol 2 (`encodeChunkedRpcFrames`): the bytes of its JSON cut in pieces of at most `piece` bytes, one line for each.
fn cut_in_pieces(frame: &str, chunk_id: &str, piece: usize) -> Vec<String> {
    let count = frame.len().div_ceil(piece);
    frame
        .as_bytes()
        .chunks(piece)
        .enumerate()
        .map(|(index, bytes)| json!({"type": "rpc_chunk", "chunkId": chunk_id, "index": index, "count": count, "byteLength": frame.len(), "data": base64(bytes)}).to_string())
        .collect()
}

/// The commands that the bridge wrote to omp, as JSON.
fn written(lines: &[String]) -> Vec<Value> {
    lines.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).collect()
}

fn kinds(lines: &[String]) -> Vec<String> {
    written(lines).iter().filter_map(|command| command["type"].as_str().map(str::to_string)).collect()
}

/// The first command of `kind` among what was written.
fn command_of(lines: &[String], kind: &str) -> Option<Value> {
    written(lines).into_iter().find(|command| command["type"] == kind)
}

fn id_of(command: &Value) -> String {
    command["id"].as_str().unwrap_or_default().to_string()
}

/// The answer of omp that says it could not, as `error()` of `rpc-mode.ts` writes it (`code` only where omp has one).
fn omp_failure(id: &str, command: &str, error: &str, code: Option<&str>) -> String {
    let mut frame = json!({"id": id, "type": "response", "command": command, "success": false, "error": error});
    if let Some(code) = code {
        frame["code"] = json!(code);
    }
    frame.to_string()
}

fn omp_success(id: &str, command: &str, data: Value) -> String {
    json!({"id": id, "type": "response", "command": command, "success": true, "data": data}).to_string()
}

/// The words that omp says when a frame would be over what protocol 1 sends.
const LIMIT: &str = "RPC response exceeded the transport limit";

/// A bridge whose omp said it was ready and agreed to protocol 2, as omp does (its answer to `negotiate_protocol` is written in protocol 1).
fn agreed() -> OmpRpcBridge {
    let mut bridge = OmpRpcBridge::new();
    let (sent, _) = bridge.from_rpc(READY);
    let asked = command_of(&sent, "negotiate_protocol").expect("the bridge asks for protocol 2 when omp offers it");
    bridge.from_rpc(&omp_success(&id_of(&asked), "negotiate_protocol", json!({"protocolVersion": 2})));
    bridge
}

/// What the bridge writes when the window loads the session that omp is in: the ids of the questions it puts, `get_messages` and then `get_state`.
fn loads(bridge: &mut OmpRpcBridge) -> (String, String) {
    let request = json!({"jsonrpc": "2.0", "id": 7, "method": "session/load", "params": {"sessionId": "omp-rpc-1", "cwd": "/w", "mcpServers": []}});
    let (sent, _) = bridge.from_engine(&request.to_string());
    let asked = |kind: &str| id_of(&command_of(&sent, kind).unwrap_or_else(|| panic!("{kind} in {sent:?}")));
    (asked("get_messages"), asked("get_state"))
}

/// The messages of a long session: `count` of them, the person's and the agent's by turns, each a text of some `size` bytes that begins with its number.
fn long_session(count: usize, size: usize) -> Vec<Value> {
    let pad = "x".repeat(size);
    (0..count).map(|at| json!({"role": if at % 2 == 0 { "user" } else { "assistant" }, "content": format!("{at}:{pad}")})).collect()
}

/// Who said each message that the Thread is told as the session's own, and its number, in the order told.
fn rows_of(told: &[Message]) -> Vec<(String, String)> {
    told.iter()
        .filter_map(|message| {
            let Message::Notice { params, .. } = message else { return None };
            let update = &params["update"];
            let who = match update["sessionUpdate"].as_str()? {
                "user_message_chunk" => "user",
                "agent_message_chunk" => "agent",
                _ => return None,
            };
            let text = update["content"]["text"].as_str()?;
            Some((who.to_string(), text.split(':').next().unwrap_or_default().to_string()))
        })
        .collect()
}

fn row(who: &str, number: usize) -> (String, String) {
    (who.to_string(), number.to_string())
}

/// The words of the updates of one kind, under `key`, in the order told.
fn said_by(told: &[Message], kind: &str, key: &str) -> Vec<String> {
    told.iter()
        .filter_map(|message| match message {
            Message::Notice { params, .. } if params["update"]["sessionUpdate"] == kind => params["update"][key].as_str().map(str::to_string),
            _ => None,
        })
        .collect()
}

/// What the Thread is told of a frame in pieces that were not put together: one quiet warning that says so.
fn pieces_left_out(told: &[Message]) -> Vec<String> {
    said_by(told, "notice", "message").into_iter().filter(|words| words.contains("pieces")).collect()
}

/// What a Thread that loads the session is told of the open: the answer to the load, if it came.
fn opened(told: &[Message]) -> Option<Value> {
    told.iter().find_map(|message| match message {
        Message::Response { id, result: Ok(opened) } if id == &json!(7) => Some(opened.clone()),
        _ => None,
    })
}

#[test]
fn an_omp_that_offers_protocol_two_is_asked_to_speak_it_as_soon_as_it_is_ready() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, _) = bridge.from_rpc(READY);
    assert_eq!(kinds(&sent), ["negotiate_protocol", "set_ask_dialog", "set_event_filter"], "protocol 2 is asked for first, and what was written at ready is written still: {sent:?}");
    let asked = command_of(&sent, "negotiate_protocol").expect("asked");
    assert_eq!(asked["protocolVersion"], 2, "{asked}");
}

#[test]
fn an_omp_that_does_not_offer_what_the_bridge_reads_of_protocol_two_is_left_in_protocol_one() {
    let frames = [
        ("no protocol is offered", r#"{"type":"ready","protocolVersion":1}"#),
        ("protocol 1 only", r#"{"type":"ready","protocolVersion":1,"supportedProtocolVersions":[1],"maxFrameBytes":1048576,"maxReassembledFrameBytes":67108864}"#),
        ("no bound of a frame", r#"{"type":"ready","protocolVersion":1,"supportedProtocolVersions":[1,2],"maxReassembledFrameBytes":67108864}"#),
        ("another bound of a frame", r#"{"type":"ready","protocolVersion":1,"supportedProtocolVersions":[1,2],"maxFrameBytes":2097152,"maxReassembledFrameBytes":67108864}"#),
        ("another bound of what is put together", r#"{"type":"ready","protocolVersion":1,"supportedProtocolVersions":[1,2],"maxFrameBytes":1048576,"maxReassembledFrameBytes":134217728}"#),
        ("protocols that are no numbers", r#"{"type":"ready","protocolVersion":1,"supportedProtocolVersions":["2"],"maxFrameBytes":1048576,"maxReassembledFrameBytes":67108864}"#),
    ];
    for (why, frame) in frames {
        let mut bridge = OmpRpcBridge::new();
        let (sent, _) = bridge.from_rpc(frame);
        assert_eq!(kinds(&sent), ["set_ask_dialog", "set_event_filter"], "{why}: omp is asked for nothing it did not offer: {sent:?}");
    }
}

#[test]
fn a_long_answer_in_pieces_is_told_as_the_session_s_own_rows_when_the_last_piece_has_come() {
    let mut bridge = OmpRpcBridge::new();
    let (messages, state) = loads(&mut bridge);
    let long = long_session(6, 250_000);
    let whole = omp_success(&messages, "get_messages", json!({"messages": long}));
    assert!(whole.len() > (1 << 20) && whole.len() < MAX_RPC_LINE_BYTES, "the answer is over what protocol 1 sends and under what a line may be: {}", whole.len());
    let pieces = cut_in_pieces(&whole, "rpc-1", PIECE);
    assert!(pieces.len() >= 6, "{}", pieces.len());
    let (last, before) = pieces.split_last().expect("pieces");
    for piece in before {
        let (sent, told) = bridge.from_rpc(piece);
        assert!(sent.is_empty() && told.is_empty(), "a piece that is not the last tells nothing: {sent:?} {told:?}");
    }
    let (sent, told) = bridge.from_rpc(last);
    assert!(sent.is_empty(), "{sent:?}");
    assert_eq!(rows_of(&told), [row("user", 0), row("agent", 1), row("user", 2), row("agent", 3), row("user", 4), row("agent", 5)], "the six messages, in order");
    // They are what the same answer says when it comes whole (a line of this size is under the bound of a line).
    let mut plain = OmpRpcBridge::new();
    let (plain_messages, _) = loads(&mut plain);
    let (_, told_whole) = plain.from_rpc(&omp_success(&plain_messages, "get_messages", json!({"messages": long})));
    assert_eq!(told, told_whole);
    // The state that follows opens the session, as it did.
    let (_, told) = bridge.from_rpc(&omp_success(&state, "get_state", json!({"sessionId": "omp-rpc-1"})));
    assert_eq!(opened(&told).map(|opened| opened["sessionId"].clone()), Some(json!("omp-rpc-1")), "{told:?}");
}

#[test]
fn a_character_that_is_cut_between_two_pieces_is_whole_again() {
    let mut bridge = OmpRpcBridge::new();
    let (messages, _) = loads(&mut bridge);
    let text = format!("0:{}", "\u{e9}".repeat(600_000));
    let whole = omp_success(&messages, "get_messages", json!({"messages": [{"role": "user", "content": text}]}));
    assert!(whole.len() > (1 << 20), "{}", whole.len());
    // A piece of an odd size ends in the middle of a letter of two bytes now and then, as omp's pieces do: they are cut by bytes.
    let pieces = cut_in_pieces(&whole, "rpc-3", 100_001);
    let mut told = Vec::new();
    for piece in &pieces {
        told.extend(bridge.from_rpc(piece).1);
    }
    let texts: Vec<String> = told
        .iter()
        .filter_map(|message| match message {
            Message::Notice { params, .. } => params["update"]["content"]["text"].as_str().map(str::to_string),
            _ => None,
        })
        .collect();
    assert_eq!(texts, [text], "the letters are all there and none is broken");
}

#[test]
fn an_event_over_1_mib_in_pieces_is_read_like_any_event() {
    let mut bridge = OmpRpcBridge::new();
    let frame = json!({
        "type": "message_end",
        "message": {
            "role": "assistant",
            "content": [{"type": "text", "text": "y".repeat(1_100_000)}],
            "usage": {"input": 12000, "output": 2400, "cacheRead": 5600, "cacheWrite": 0, "totalTokens": 20000, "cost": {"total": 0.042}},
        },
    })
    .to_string();
    let mut told = Vec::new();
    for piece in cut_in_pieces(&frame, "rpc-9", PIECE) {
        told.extend(bridge.from_rpc(&piece).1);
    }
    let used: Vec<u64> = told
        .iter()
        .filter_map(|message| match message {
            Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "usage_update" => params["update"]["used"].as_u64(),
            _ => None,
        })
        .collect();
    assert_eq!(used, [20_000], "{told:?}");
}

#[test]
fn pieces_that_do_not_fit_together_are_left_out_with_one_word_and_the_next_frame_is_read() {
    let mut bridge = OmpRpcBridge::new();
    let (messages, _) = loads(&mut bridge);
    let broken = cut_in_pieces(&omp_success(&messages, "get_messages", json!({"messages": long_session(4, 300_000)})), "rpc-1", PIECE);
    assert!(broken.len() >= 5, "{}", broken.len());
    // The second piece never comes: the third is not the one that follows the first.
    assert!(bridge.from_rpc(&broken[0]).1.is_empty());
    let (_, told) = bridge.from_rpc(&broken[2]);
    assert_eq!(pieces_left_out(&told).len(), 1, "the frame is left out and the Thread is told once: {told:?}");
    assert!(rows_of(&told).is_empty(), "{told:?}");
    // What is left of it is let go of without another word, and none of it is told as the session's.
    let mut later = Vec::new();
    for piece in &broken[3..] {
        later.extend(bridge.from_rpc(piece).1);
    }
    assert!(later.is_empty(), "{later:?}");
    // A whole frame in pieces that follows is read as it should be.
    let good = cut_in_pieces(&omp_success(&messages, "get_messages", json!({"messages": long_session(4, 300_000)})), "rpc-2", PIECE);
    let mut told = Vec::new();
    for piece in &good {
        told.extend(bridge.from_rpc(piece).1);
    }
    assert_eq!(rows_of(&told), [row("user", 0), row("agent", 1), row("user", 2), row("agent", 3)], "{told:?}");
    assert!(pieces_left_out(&told).is_empty(), "{told:?}");
    // Another broken one says nothing more: it is the omp that is wrong, and once is enough.
    let (_, told) = bridge.from_rpc(&broken[1]);
    assert!(told.is_empty(), "{told:?}");
}

#[test]
fn a_piece_that_omps_own_decoder_would_refuse_is_refused() {
    let template = || json!({"type": "rpc_chunk", "chunkId": "rpc-1", "index": 0, "count": 6, "byteLength": 1_500_000, "data": base64(&[b'x'; 1000])});
    let with = |key: &str, value: Value| {
        let mut piece = template();
        piece[key] = value;
        piece
    };
    // The first piece of a frame of 1.5 MB, as omp writes it, is held for the rest and tells nothing.
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_rpc(&template().to_string());
    assert!(sent.is_empty() && told.is_empty(), "{sent:?} {told:?}");
    let refused = [
        ("data that is no base64", with("data", json!("!!!!"))),
        ("data of a length that padding does not make a multiple of four", with("data", json!("QUJD="))),
        ("data with bits left over that the padding does not hold", with("data", json!("QR=="))),
        ("data that is empty", with("data", json!(""))),
        ("a frame under 1 MiB", with("byteLength", json!(1000))),
        ("a frame over 64 MiB", with("byteLength", json!(67_108_865_u64))),
        ("one piece in all", with("count", json!(1))),
        ("more pieces than 64 MiB makes", with("count", json!(257))),
        ("an index that is not under the count", with("index", json!(6))),
        ("a first piece that is not the one at 0", with("index", json!(2))),
        ("no name", with("chunkId", json!(""))),
        ("a name of more than 128 letters", with("chunkId", json!("r".repeat(129)))),
        ("more than 256 KiB in a piece", with("data", json!(base64(&[b'x'; PIECE + 1])))),
    ];
    for (why, piece) in refused {
        let mut bridge = OmpRpcBridge::new();
        let (sent, told) = bridge.from_rpc(&piece.to_string());
        assert!(sent.is_empty(), "{why}: {sent:?}");
        assert_eq!(pieces_left_out(&told).len(), 1, "{why}: the piece is refused, and the Thread is told: {told:?}");
    }
}

#[test]
fn a_frame_that_comes_between_pieces_cuts_the_frame_off_and_is_read_all_the_same() {
    let mut bridge = OmpRpcBridge::new();
    let frame = omp_success("rpc_1", "get_state", json!({"pad": "x".repeat(1_100_000)}));
    let pieces = cut_in_pieces(&frame, "rpc-1", PIECE);
    assert!(bridge.from_rpc(&pieces[0]).1.is_empty());
    assert!(!bridge.streaming);
    let (_, told) = bridge.from_rpc(r#"{"type":"agent_start"}"#);
    assert!(bridge.streaming, "the frame that came between is no piece, and it is read");
    assert_eq!(pieces_left_out(&told).len(), 1, "{told:?}");
    let mut later = Vec::new();
    for piece in &pieces[1..] {
        later.extend(bridge.from_rpc(piece).1);
    }
    assert!(later.is_empty(), "what is left of the frame is not read: {later:?}");
}

#[test]
fn a_piece_gets_through_the_reader_and_a_line_over_two_mib_does_not() {
    let frame = omp_success("rpc_1", "get_state", json!({"pad": "x".repeat(1_100_000)}));
    let pieces = cut_in_pieces(&frame, "rpc-1", PIECE);
    assert!(pieces[0].len() < MAX_RPC_LINE_BYTES, "{}", pieces[0].len());
    assert!(parse_stdout_frame(&pieces[0]).is_some(), "the reader lets a piece through to the bridge: it is no noise");
    let over = omp_success("rpc_1", "get_state", json!({"pad": "x".repeat(MAX_RPC_LINE_BYTES)}));
    assert!(parse_stdout_frame(&over).is_none(), "a line over 2 MiB is not read, protocol 2 or not");
    let mut bridge = agreed();
    let (sent, told) = bridge.from_rpc(&over);
    assert!(sent.is_empty() && told.is_empty(), "{sent:?} {told:?}");
}

#[test]
fn a_replay_that_is_over_the_limit_is_read_in_pages_and_the_open_comes_after_them() {
    let mut bridge = OmpRpcBridge::new();
    let (messages, state) = loads(&mut bridge);
    // omp could not send the whole: the first page is asked for before a word is said of failing.
    let (sent, told) = bridge.from_rpc(&omp_failure(&messages, "get_messages", LIMIT, None));
    assert!(told.is_empty(), "{told:?}");
    let first = command_of(&sent, "get_messages_page").unwrap_or_else(|| panic!("the first page is asked for: {sent:?}"));
    assert_eq!(first["limit"], 256, "{first}");
    assert!(first.get("cursor").is_none(), "{first}");
    // The state comes before the pages: the open waits for them, or the Thread would be told the session open while its rows were still to come.
    let (_, told) = bridge.from_rpc(&omp_success(&state, "get_state", json!({"sessionId": "omp-rpc-1"})));
    assert!(opened(&told).is_none(), "the open is not answered while pages are to come: {told:?}");
    let all = long_session(5, 10);
    let (sent, told) = bridge.from_rpc(&omp_success(&id_of(&first), "get_messages_page", json!({"messages": &all[..2], "nextCursor": "c2", "totalMessages": 5})));
    assert_eq!(rows_of(&told), [row("user", 0), row("agent", 1)], "{told:?}");
    let second = command_of(&sent, "get_messages_page").unwrap_or_else(|| panic!("the next page is asked for: {sent:?}"));
    assert_eq!((second["cursor"].as_str(), second["limit"].as_u64()), (Some("c2"), Some(256)), "{second}");
    let (sent, told) = bridge.from_rpc(&omp_success(&id_of(&second), "get_messages_page", json!({"messages": &all[2..4], "nextCursor": "c4", "totalMessages": 5})));
    assert_eq!(rows_of(&told), [row("user", 2), row("agent", 3)], "{told:?}");
    let third = command_of(&sent, "get_messages_page").expect("the next page");
    assert_eq!(third["cursor"], "c4", "{third}");
    // The last page has no cursor: its rows come first, and the open is answered after them.
    let (sent, told) = bridge.from_rpc(&omp_success(&id_of(&third), "get_messages_page", json!({"messages": &all[4..], "totalMessages": 5})));
    assert!(sent.is_empty(), "no page is asked for after the last: {sent:?}");
    assert_eq!(rows_of(&told), [row("user", 4)], "{told:?}");
    assert!(matches!(told.last(), Some(Message::Response { id, result: Ok(_) }) if id == &json!(7)), "the open ends what is told: {told:?}");
    assert!(said_by(&told, "omp_replay_failed", "why").is_empty(), "nothing failed: {told:?}");
}

#[test]
fn a_page_that_omp_will_not_send_says_why_and_the_open_is_answered_all_the_same() {
    // What omp answers to the first page (`PAGE` stands for the id of the question), and the words that the Thread is to have for it.
    let over_the_limit = "omp could not send the earlier messages of this session: they are over the 1 MiB that omp sends in one answer. omp remembers them, and this Thread goes on from them";
    let cases = [
        (
            "omp is busy",
            omp_failure("PAGE", "get_messages_page", "Cannot page messages while the session is changing", Some("session_busy")),
            "omp could not send the earlier messages of this session: Cannot page messages while the session is changing",
        ),
        ("an omp that has no pages (its words for a command it does not know)", omp_failure("PAGE", "get_messages_page", "Unknown command: get_messages_page", None), over_the_limit),
        ("a page that is no page", omp_success("PAGE", "get_messages_page", json!({})), over_the_limit),
    ];
    for (why, answer, words) in cases {
        let mut bridge = OmpRpcBridge::new();
        let (messages, state) = loads(&mut bridge);
        let (sent, _) = bridge.from_rpc(&omp_failure(&messages, "get_messages", LIMIT, None));
        let first = command_of(&sent, "get_messages_page").unwrap_or_else(|| panic!("{why}: {sent:?}"));
        bridge.from_rpc(&omp_success(&state, "get_state", json!({"sessionId": "omp-rpc-1"})));
        let (_, told) = bridge.from_rpc(&answer.replace("PAGE", &id_of(&first)));
        assert_eq!(said_by(&told, "omp_replay_failed", "why"), [words], "{why}: {told:?}");
        assert!(opened(&told).is_some(), "{why}: the open is answered, with the Thread as it is: {told:?}");
    }
}

#[test]
fn a_cursor_that_has_gone_stale_ends_the_replay_with_the_rows_that_were_read() {
    let mut bridge = OmpRpcBridge::new();
    let (messages, state) = loads(&mut bridge);
    let (sent, _) = bridge.from_rpc(&omp_failure(&messages, "get_messages", LIMIT, None));
    bridge.from_rpc(&omp_success(&state, "get_state", json!({"sessionId": "omp-rpc-1"})));
    let first = command_of(&sent, "get_messages_page").expect("first page");
    let all = long_session(4, 10);
    let (sent, told) = bridge.from_rpc(&omp_success(&id_of(&first), "get_messages_page", json!({"messages": &all[..2], "nextCursor": "c2", "totalMessages": 4})));
    assert_eq!(rows_of(&told).len(), 2);
    let second = command_of(&sent, "get_messages_page").expect("second page");
    let (sent, told) = bridge.from_rpc(&omp_failure(&id_of(&second), "get_messages_page", "RPC message cursor is stale", Some("stale_cursor")));
    assert!(sent.is_empty(), "{sent:?}");
    assert_eq!(said_by(&told, "omp_replay_failed", "why"), ["omp could not send the earlier messages of this session: RPC message cursor is stale"], "{told:?}");
    assert!(opened(&told).is_some(), "{told:?}");
}

#[test]
fn a_replay_that_failed_for_another_reason_is_not_asked_for_again_in_pages() {
    let mut bridge = OmpRpcBridge::new();
    let (messages, _) = loads(&mut bridge);
    let (sent, told) = bridge.from_rpc(&omp_failure(&messages, "get_messages", "session file is busy", None));
    assert!(command_of(&sent, "get_messages_page").is_none(), "{sent:?}");
    assert_eq!(said_by(&told, "omp_replay_failed", "why").len(), 1, "{told:?}");
}

#[test]
fn the_limit_that_a_replay_names_is_the_one_in_force() {
    let mut bridge = agreed();
    let (messages, _) = loads(&mut bridge);
    let (sent, _) = bridge.from_rpc(&omp_failure(&messages, "get_messages", LIMIT, None));
    let first = command_of(&sent, "get_messages_page").expect("first page");
    let (_, told) = bridge.from_rpc(&omp_failure(&id_of(&first), "get_messages_page", "Unknown command: get_messages_page", None));
    let why = said_by(&told, "omp_replay_failed", "why");
    assert_eq!(why.len(), 1, "{told:?}");
    assert!(why[0].contains("64 MiB") && !why[0].contains("1 MiB"), "after protocol 2 the limit is 64 MiB: {}", why[0]);
}
