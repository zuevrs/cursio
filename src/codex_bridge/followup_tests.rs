//! Side requests share the connection, but not the adapter's request counter or its retry policy.
use super::*;

struct Exchange<'a> {
    sent: Vec<u8>,
    reply: &'a [u8],
}

impl Read for Exchange<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.reply.read(buf)
    }
}

impl Write for Exchange<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.sent.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn exchange(reply: &str) -> Value {
    let line = r#"{"id":7,"method":"turn/steer","params":{"input":[{"type":"text","text":"once"}]}}"#;
    let mut relay = Exchange { sent: vec![], reply: reply.as_bytes() };
    let answer = connected_steer(&mut relay, line, 7);
    assert_eq!(relay.sent, format!("{line}\n").as_bytes());
    let response: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(response["id"], 7);
    response
}

#[test]
fn a_lost_or_unrelated_answer_never_asks_the_adapter_to_try_again() {
    for reply in [
        "", "{", "null", r#"{"id":7}"#, r#"{"id":7,"result":{}}"#, r#"{"id":8,"result":{"turnId":"another"}}"#,
        r#"{"id":7,"method":"other","result":{"turnId":"mine"}}"#, r#"{"id":7,"error":{}}"#,
    ] {
        assert_eq!(exchange(reply)["error"]["code"], STEER_UNCONFIRMED, "{reply}");
    }
    assert_eq!(exchange(r#"{"id":7,"result":{"turnId":"mine"}}"#)["result"]["turnId"], "mine");
    assert_eq!(exchange(r#"{"id":7,"error":{"code":-32600,"message":"refused"}}"#)["error"]["code"], -32600);
}

#[cfg(unix)]
#[test]
fn the_answer_to_a_start_with_the_same_number_still_reaches_the_adapter() {
    let active = Mutex::new(ActiveTurn::default());
    let (writer, _reader) = UnixStream::pair().unwrap();
    let start = r#"{"id":7,"method":"turn/start","params":{"threadId":"owner"}}"#;
    assert_eq!(note_client_line(&active, start, None), start);
    let request = r#"{"id":7,"method":"turn/steer","params":{}}"#;
    let sent: Value = serde_json::from_str(&note_client_line(&active, request, Some(writer))).unwrap();
    assert_ne!(sent["id"], 7);
    assert!(note_server_line(&active, r#"{"id":7,"result":{"turn":{"id":"a"}}}"#).is_none());
    let ack = json!({"id": sent["id"], "result": {"turnId": "a"}});
    let (_, reply) = note_server_line(&active, &ack.to_string()).unwrap();
    assert_eq!(exchange(&reply)["result"]["turnId"], "a");
    assert_eq!(active.lock().unwrap().turn_id.as_deref(), Some("a"));
}

#[test]
fn events_from_other_threads_are_forwarded_without_retargeting_follow_ups() {
    let active = Mutex::new(ActiveTurn::default());
    note_client_line(&active, r#"{"id":6,"method":"thread/resume","params":{"threadId":"owner"}}"#, None);
    let steer = r#"{"id":7,"method":"turn/steer","params":{"expectedTurnId":"3"}}"#;
    for event in [
        json!({"method":"turn/started","params":{"threadId":"owner","turn":{"id":"a"}}}),
        json!({"method":"thread/started","params":{"thread":{"id":"other"}}}),
        json!({"method":"turn/started","params":{"threadId":"other","turn":{"id":"b"}}}),
        json!({"method":"thread/realtime/itemAdded","params":{"threadId":"other","item":{"type":"handoff_request"}}}),
        json!({"method":"thread/realtime/closed","params":{"threadId":"other"}}),
        json!({"method":"turn/completed","params":{"threadId":"other"}}),
    ] {
        assert!(note_server_line(&active, &event.to_string()).is_none());
        let next: Value = serde_json::from_str(&note_client_line(&active, steer, None)).unwrap();
        assert_eq!(next["params"]["threadId"], "owner");
        assert_eq!(next["params"]["expectedTurnId"], "a");
    }
    note_client_line(&active, r#"{"id":8,"method":"turn/start","params":{"threadId":"owner"}}"#, None);
    note_client_line(&active, r#"{"id":9,"method":"turn/start","params":{"threadId":"other"}}"#, None);
    assert!(note_server_line(&active, r#"{"id":8,"result":{"turn":{"id":"stale"}}}"#).is_none());
    let next: Value = serde_json::from_str(&note_client_line(&active, steer, None)).unwrap();
    assert_eq!(next["params"]["threadId"], "other");
    assert_eq!(next["params"]["expectedTurnId"], "3");
}
