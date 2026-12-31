//! Both ingress paths accept only external message fields. Never log the
//! request, the supplied credential, or a parser error containing either.
use crate::assistants::{channels::{self, Admission, ChannelConfig, ChannelKind}, file, id::AssistantId,
    inbox::{BODY_LIMIT, Inbox}, opening, store::Store};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

const MAX_JSON: usize = 64 * 1024;
const MAX_HEAD: usize = 8192;
const TIMEOUT: Duration = Duration::from_secs(5);

enum Mode<'a> { Receive(Option<&'a str>), Listen(u16) }

struct Receiver<'a> {
    data: &'a Path,
    owner: AssistantId,
    channel: &'a str,
    lookup: fn(&str) -> Option<String>,
}

fn parse<'a>(words: &'a [String], data: &'a Path) -> Option<(Receiver<'a>, Mode<'a>)> {
    let (verb, rest) = words.split_first()?;
    let (mut owner, mut channel, mut header, mut port) = (None, None, None, None);
    let mut args = rest.iter();
    while let Some(flag) = args.next() {
        let value = args.next()?.as_str();
        match flag.as_str() {
            "--assistant" if owner.is_none() => owner = Some(AssistantId::parse(value)?),
            "--channel" if channel.is_none() && !value.is_empty() => channel = Some(value),
            "--header" if header.is_none() => header = Some(value),
            "--port" if port.is_none() => port = Some(value.parse::<u16>().ok()?),
            _ => return None,
        }
    }
    let mode = match (verb.as_str(), header, port) {
        ("receive", value, None) => Mode::Receive(value),
        ("listen", None, Some(n)) if n != 0 => Mode::Listen(n),
        _ => return None,
    };
    Some((Receiver { data, owner: owner?, channel: channel?, lookup: |name| std::env::var(name).ok() }, mode))
}

#[derive(Debug, PartialEq, Eq)]
enum Reject { Invalid, Denied, Large, Busy }

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct WebhookMessage {
    external_id: String,
    sender: String,
    chat_id: String,
    text: String,
}

fn authenticated(expected: &str, supplied: &str) -> bool {
    use sha2::{Digest, Sha256};
    if supplied.is_empty() || supplied.len() > 512 { return false }
    let a = Sha256::digest(expected.as_bytes());
    let b = Sha256::digest(supplied.as_bytes());
    let mut diff = 0u8;
    for (&left, &right) in a.iter().zip(b.iter()) {
        diff |= std::hint::black_box(left ^ right);
    }
    diff == 0
}

impl Receiver<'_> {
    fn live(&self) -> Result<(ChannelConfig, String), Reject> {
        let people = Store::at(file::place_in(self.data)).inspect();
        if !opening::readable(&people) || crate::assistant_availability::activation(
            &self.data.join("assistant_availability"), self.owner.as_str()).is_err() { return Err(Reject::Denied) }
        let one = people.get(&self.owner).filter(|one| one.is_active() && one.host.is_empty()).ok_or(Reject::Denied)?;
        let channel = channels::read(one).map_err(|_| Reject::Denied)?.into_iter()
            .find(|row| row.id == self.channel && row.enabled && row.kind == ChannelKind::Webhook).ok_or(Reject::Denied)?;
        let name = channel.token_env_var.as_deref().ok_or(Reject::Denied)?;
        let secret = (self.lookup)(name).filter(|s| channels::valid_channel_token(s)).ok_or(Reject::Denied)?;
        Ok((channel, secret))
    }

    fn verify_and_enqueue_webhook(&self, header: &str, body: &[u8]) -> Result<bool, Reject> {
        if body.len() > MAX_JSON { return Err(Reject::Large) }
        // Take the same turn as channel changes, archive and pause, only
        // after all network/stdin reads. Keep it through the inbox write.
        let turn = crate::install::hold(&file::place_in(self.data));
        if turn.gave_up() { return Err(Reject::Busy) }
        let (channel, secret) = self.live()?;
        if !authenticated(&secret, header) { return Err(Reject::Denied) }
        let mut message: WebhookMessage = serde_json::from_slice(body).map_err(|_| Reject::Invalid)?;
        if message.text.len() > BODY_LIMIT { return Err(Reject::Large) }
        if message.text.trim().is_empty() || !channels::identifier(&message.external_id)
            || [&message.external_id, &message.sender, &message.chat_id]
            .iter().any(|id| id.contains(&secret)) { return Err(Reject::Invalid) }
        if channel.who_can_ask.admit(&message.sender, &message.chat_id) == Admission::Denied { return Err(Reject::Denied) }
        message.text = message.text.replace(&secret, crate::report::GONE);
        let result = Inbox::at(self.data, &self.owner).enqueue(&channel, &message.external_id, &message.sender,
            &message.chat_id, &message.text).map_err(|_| Reject::Busy)?;
        Ok(result.is_some())
    }

    fn receive(&self, header: Option<&str>, stdin: impl Read) -> Result<bool, Reject> {
        let supplied = header.map(str::to_owned).or_else(|| (self.lookup)(channels::WEBHOOK_HEADER_ENV)).ok_or(Reject::Denied)?;
        let mut body = Vec::new();
        stdin.take(MAX_JSON as u64 + 1).read_to_end(&mut body).map_err(|_| Reject::Invalid)?;
        self.verify_and_enqueue_webhook(&supplied, &body)
    }

    fn post(&self, socket: &mut TcpStream) -> Result<bool, Reject> {
        let deadline = Instant::now() + TIMEOUT;
        let mut bytes = Vec::new();
        let mut chunk = [0; 4096];
        let mut read = |bytes: &mut Vec<u8>, limit: usize| {
            let left = deadline.checked_duration_since(Instant::now()).ok_or(Reject::Invalid)?;
            socket.set_read_timeout(Some(left)).map_err(|_| Reject::Invalid)?;
            let max = limit.min(chunk.len());
            let n = socket.read(&mut chunk[..max]).map_err(|_| Reject::Invalid)?;
            if n == 0 { return Err(Reject::Invalid) }
            bytes.extend_from_slice(&chunk[..n]);
            Ok(())
        };
        let start = loop {
            let len = bytes.len();
            if len == MAX_HEAD { return Err(Reject::Large) }
            read(&mut bytes, MAX_HEAD - len)?;
            let from = len.saturating_sub(3);
            if let Some(i) = bytes[from..].windows(4).position(|w| w == b"\r\n\r\n") { break from + i + 4 }
        };
        let (header, length) = headers(&bytes[..start - 4])?;
        let end = start + length;
        if bytes.len() > end { return Err(Reject::Invalid) }
        while bytes.len() < end {
            let remaining = end - bytes.len();
            read(&mut bytes, remaining)?;
        }
        self.verify_and_enqueue_webhook(&header, &bytes[start..])
    }

    fn serve(&self, mut socket: TcpStream) {
        if socket.set_write_timeout(Some(TIMEOUT)).is_err() { return }
        let status = match self.post(&mut socket) {
            Ok(_) => "204 No Content",
            Err(Reject::Denied) => "403 Forbidden",
            Err(Reject::Large) => "413 Content Too Large",
            Err(Reject::Invalid) => "400 Bad Request",
            Err(Reject::Busy) => "503 Service Unavailable",
        };
        let _ = write!(socket, "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n");
    }
}

// One request per connection. Never interpret a second framing convention,
// folded header or conflicting credential on the same connection.
fn headers(bytes: &[u8]) -> Result<(String, usize), Reject> {
    let mut lines = std::str::from_utf8(bytes).map_err(|_| Reject::Invalid)?.split("\r\n");
    if lines.next() != Some("POST / HTTP/1.1") { return Err(Reject::Invalid) }
    let (mut host, mut secret, mut length) = (false, None, None);
    for line in lines {
        let (name, value) = line.split_once(':').ok_or(Reject::Invalid)?;
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || value.chars().any(char::is_control) { return Err(Reject::Invalid) }
        let value = value.trim_matches(' ');
        match name.to_ascii_lowercase().as_str() {
            "host" if !host && !value.is_empty() => host = true,
            "x-cursio-secret" if secret.is_none() => secret = Some(value),
            "content-length" if length.is_none() && value.bytes().all(|b| b.is_ascii_digit()) => {
                let n = value.parse::<usize>().map_err(|_| Reject::Invalid)?;
                if n > MAX_JSON { return Err(Reject::Large) }
                length = Some(n);
            }
            "host" | "x-cursio-secret" | "content-length" | "transfer-encoding" | "content-encoding" | "expect" =>
                return Err(Reject::Invalid),
            _ => {}
        }
    }
    if !host { return Err(Reject::Invalid) }
    Ok((secret.ok_or(Reject::Denied)?.to_owned(), length.ok_or(Reject::Invalid)?))
}

pub(super) fn command(words: &[String]) -> i32 {
    let data = crate::config::data_dir();
    let Some((receiver, mode)) = parse(words, &data) else {
        eprintln!("cursio assistant webhook: see --help for receive and listen options");
        return 2;
    };
    match mode {
        Mode::Receive(header) => match receiver.receive(header, std::io::stdin().lock()) {
            Ok(true) => println!("accepted"),
            Ok(false) => println!("duplicate"),
            Err(_) => {
                eprintln!("cursio assistant webhook: message refused");
                return crate::control::EXIT_REFUSED;
            }
        },
        Mode::Listen(port) => {
            if receiver.live().is_err() {
                eprintln!("cursio assistant webhook: check the channel, assistant and secret variable");
                return crate::control::EXIT_REFUSED;
            }
            let Ok(listener) = TcpListener::bind((Ipv4Addr::LOCALHOST, port)) else {
                eprintln!("cursio assistant webhook: cannot listen on 127.0.0.1:{port}");
                return 1;
            };
            eprintln!("cursio assistant webhook: POST http://127.0.0.1:{port}/");
            for socket in listener.incoming() {
                match socket {
                    Ok(socket) => receiver.serve(socket),
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => return 1,
                }
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::{channels::WhoCanAsk, fixtures::personal};

    const BODY: &[u8] = br#"{"external_id":"a","sender":"7","chat_id":"80","text":"fake-shared token=canary"}"#;

    fn fixture(data: &Path) -> (Store, AssistantId, ChannelConfig) {
        let store = Store::at(file::place_in(data));
        let owner = store.create(personal("Blue")).unwrap();
        let row = ChannelConfig { id: "local".into(), kind: ChannelKind::Webhook, enabled: true, label: "Office".into(),
            endpoint_url: None, token_env_var: Some("INBOUND".into()), who_can_ask: WhoCanAsk {
                allow_senders: vec!["7".into()], allow_chats: vec!["80".into()], ..Default::default()
            } };
        channels::save(&store, store.inspect().get(&owner).unwrap(), std::slice::from_ref(&row)).unwrap();
        (store, owner, row)
    }

    fn lookup(name: &str) -> Option<String> { (name == "INBOUND").then(|| "fake-shared".into()) }

    fn words(line: &str) -> Vec<String> { line.split_whitespace().map(str::to_owned).collect() }

    #[test]
    fn receive_checks_the_entire_header_and_replays_survive_a_new_invocation() {
        let data = crate::testkit::scratch::fresh("webhook-receive");
        let (_, owner, _) = fixture(&data);
        let inbox = Inbox::at(&data, &owner);
        let args = format!("receive --assistant {owner} --channel local");
        let run = |tail: &str, body: &[u8]| {
            let words = words(&format!("{args} {tail}"));
            let (mut receiver, Mode::Receive(header)) = parse(&words, &data).unwrap() else { panic!() };
            receiver.lookup = lookup;
            receiver.receive(header, body)
        };
        let good = "--header fake-shared";
        for bad in ["", "--header fake-share", "--header Fake-shared", "--header fake-shareD"] {
            assert_eq!(run(bad, BODY), Err(Reject::Denied));
        }
        assert!(parse(&words(&format!("{args} {good} {good}")), &data).is_none());
        let mut oversized = BODY.to_vec();
        oversized.resize(MAX_JSON + 1, b' ');
        assert_eq!(run(good, &oversized), Err(Reject::Large));
        assert_eq!(run(good, br#"{"external_id":"a","sender":"7","chat_id":"80","text":"hi","status":"Replied"}"#), Err(Reject::Invalid));
        assert_eq!(run(good, br#"{"external_id":"fake-shared","sender":"7","chat_id":"80","text":"hi"}"#), Err(Reject::Invalid));
        for (sender, chat) in [("8", "80"), ("7", "81")] {
            let payload = serde_json::json!({"external_id":"a", "sender":sender, "chat_id":chat, "text":"question"});
            assert_eq!(run(good, payload.to_string().as_bytes()), Err(Reject::Denied));
        }
        assert_eq!(inbox.pending_count().unwrap(), 0);
        assert_eq!(run(good, &oversized[..MAX_JSON]), Ok(true));
        assert_eq!(run(good, BODY), Ok(false));
        let item = inbox.read().unwrap().remove(0);
        assert!(!item.text.contains("canary") && !item.text.contains("fake-shared"));
        inbox.dismiss(&item.id).unwrap();
        assert_eq!(run(good, BODY), Ok(false));
        assert_eq!(inbox.pending_count().unwrap(), 0);
    }

    #[test]
    fn an_open_receiver_honors_pause_disable_revoke_and_archive() {
        let data = crate::testkit::scratch::fresh("webhook-revoke");
        let (store, owner, mut row) = fixture(&data);
        let mut receiver = Receiver { data: &data, owner: owner.clone(), channel: "local", lookup };
        let update = |row: &ChannelConfig| channels::save(&store, store.inspect().get(&owner).unwrap(),
            std::slice::from_ref(row)).unwrap();
        let pause = |on| crate::assistant_availability::save(&data.join("assistant_availability"), owner.as_str(), on).unwrap();
        receiver.live().unwrap();
        pause(true);
        assert_eq!(receiver.receive(Some("fake-shared"), BODY), Err(Reject::Denied));
        pause(false);
        row.enabled = false;
        update(&row);
        assert_eq!(receiver.receive(Some("fake-shared"), BODY), Err(Reject::Denied));
        row.enabled = true;
        row.who_can_ask.allow_chats.clear();
        update(&row);
        assert_eq!(receiver.receive(Some("fake-shared"), BODY), Err(Reject::Denied));
        row.who_can_ask.allow_chats.push("80".into());
        update(&row);
        receiver.lookup = |_| None;
        assert_eq!(receiver.receive(Some("fake-shared"), BODY), Err(Reject::Denied));
        receiver.lookup = |name| (name == channels::WEBHOOK_HEADER_ENV || name == "INBOUND").then(|| "fake-shared".into());
        assert_eq!(receiver.receive(None, BODY), Ok(true));
        store.archive(&owner, store.inspect().get(&owner).unwrap().revision).unwrap();
        assert_eq!(receiver.receive(Some("fake-shared"), BODY), Err(Reject::Denied));
        assert_eq!(Inbox::at(&data, &owner).pending_count().unwrap(), 1);
    }

    #[test]
    fn loopback_posts_share_the_cli_inbox_and_reject_ambiguous_framing() {
        let data = crate::testkit::scratch::fresh("webhook-loopback");
        let (store, owner, mut row) = fixture(&data);
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let args = format!("listen --assistant {owner} --channel local --port {}", addr.port());
        let words = words(&args);
        let (mut receiver, Mode::Listen(port)) = parse(&words, &data).unwrap() else { panic!() };
        assert_eq!(port, addr.port());
        receiver.lookup = lookup;
        let post = |extra: &str, length: usize, body: &[u8]| {
            let mut client = TcpStream::connect(addr).unwrap();
            client.set_read_timeout(Some(TIMEOUT)).unwrap();
            let (server, _) = listener.accept().unwrap();
            write!(client, "POST / HTTP/1.1\r\nHost: {addr}\r\n{extra}Content-Length: {length}\r\n\r\n").unwrap();
            client.write_all(body).unwrap();
            client.shutdown(std::net::Shutdown::Write).unwrap();
            receiver.serve(server);
            let mut response = String::new();
            client.read_to_string(&mut response).unwrap();
            assert!(!response.contains("fake-shared"));
            response.split_whitespace().nth(1).unwrap().parse::<u16>().unwrap()
        };
        let auth = "X-Cursio-Secret: fake-shared\r\n";
        assert_eq!(post("", BODY.len(), BODY), 403);
        assert_eq!(post("x-cursio-secret: wrong\r\n", BODY.len(), BODY), 403);
        assert_eq!(post(auth, MAX_JSON + 1, &[]), 413);
        assert_eq!(post(auth, BODY.len() + 1, BODY), 400);
        for extra in [auth, "Transfer-Encoding: chunked\r\n", "Content-Length: 1\r\n"] {
            assert_eq!(post(&format!("{auth}{extra}"), BODY.len(), BODY), 400);
        }
        assert!(headers(b"GET / HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\nX-Cursio-Secret: x").is_err());
        assert_eq!(Inbox::at(&data, &owner).pending_count().unwrap(), 0);
        let mut large = BODY.to_vec();
        large.resize(MAX_HEAD + 1, b' ');
        assert_eq!(post(auth, large.len(), &large), 204);
        assert_eq!(post(auth, BODY.len(), BODY), 204);
        assert_eq!(receiver.receive(Some("fake-shared"), BODY), Ok(false));
        row.enabled = false;
        channels::save(&store, store.inspect().get(&owner).unwrap(), &[row]).unwrap();
        assert_eq!(post(auth, BODY.len(), BODY), 403);
        assert_eq!(Inbox::at(&data, &owner).pending_count().unwrap(), 1);
    }
}
