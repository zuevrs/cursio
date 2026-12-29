use super::*;
use super::super::super::Call;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::thread;

fn listener() -> (TcpListener, Source) {
    let server = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let source = Source {
        port: server.local_addr().unwrap().port(),
        model: "local-tts".into(),
        voice: "alto".into(),
    };
    (server, source)
}

fn accept(server: &TcpListener) -> (TcpStream, String) {
    server.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
    let (stream, peer) = loop {
        match server.accept() {
            Ok(pair) => break pair,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(2));
            }
            Err(error) => panic!("missing local request: {error}"),
        }
    };
    stream.set_nonblocking(false).unwrap();
    assert!(peer.ip().is_loopback());
    stream.set_read_timeout(Some(crate::testkit::slack_for(Duration::from_secs(3)))).unwrap();
    let mut reader = BufReader::new(stream);
    let mut headers = String::new();
    while !headers.ends_with("\r\n\r\n") {
        assert_ne!(reader.read_line(&mut headers).unwrap(), 0);
    }
    assert!(headers.starts_with("POST /v1/audio/speech HTTP/1.1\r\n"));
    let length = headers.lines().find_map(|s| s.strip_prefix("Content-Length: ")).unwrap().parse().unwrap();
    assert!(!headers.to_lowercase().contains("authorization"));
    assert!(!headers.to_lowercase().contains("cookie"));
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    (reader.into_inner(), String::from_utf8(body).unwrap())
}

fn finish(reply: &mut Reply) -> Spoke {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
    loop {
        if let Some(result) = reply.poll() { return result; }
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn opt_in_requires_all_fields_and_one_bounded_utterance() {
    let mut config = crate::config::VoiceConfig::default();
    config.speech_service_port = 9001;
    config.speech_service_model = "synth".into();
    config.speech_service_voice = "soprano".into();
    assert!(Source::selected(&config).is_none());
    config.speech_service_enabled = true;
    let mut selected = Source::selected(&config).unwrap();
    for bad in ["", "  ", "https://example.invalid", "../voice", "x\r\nHost: elsewhere", &"x".repeat(257)] {
        selected.voice = bad.into();
        assert!(selected.request("spoken", Pace::Slow).is_none());
    }
    for path in [r"C:\voice", " W:/pack", "/tmp/pack", "~/cache", "foo//bar"] {
        selected.voice = path.into();
        assert!(selected.request("private", Pace::Normal).is_none());
        selected.voice = "tenor".into();
        selected.model = path.into();
        assert!(selected.request("private", Pace::Normal).is_none());
        selected.model = "studio/synth".into();
        assert!(selected.request("retry", Pace::Normal).is_some());
    }
    for text in [" ", "\0", &"x".repeat(8193)] {
        assert!(selected.request(text, Pace::Fast).is_none());
    }
    selected.port = 0;
    assert!(selected.request("spoken", Pace::Normal).is_none());
    selected.port = 9001;
    selected.model.clear();
    assert!(selected.request("spoken", Pace::Normal).is_none());
}

#[test]
fn one_failure_then_a_new_call_only_sends_its_own_text() {
    let (server, source) = listener();
    let worker = thread::spawn(move || {
        let (mut first, body) = accept(&server);
        assert!(body.contains("previous"));
        first.write_all(b"HTTP/1.1 503 Busy\r\nContent-Type: text/plain\r\nContent-Length: 8\r\n\r\nprevious").unwrap();
        drop(first);
        let (mut second, body) = accept(&server);
        assert!(!body.contains("previous"));
        let request: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(request, serde_json::json!({
            "input": "新 \"word\"\n\\", "response_format": "pcm", "voice": "alto",
            "model": "local-tts", "speed": 1.25
        }));
        second.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/pcm\r\nTransfer-Encoding: chunked\r\n\r\n1\r\n\x01\r\n3\r\n\x80\xff\x7f\r\n0\r\n\r\n").unwrap();
    });
    let mut first = source.clone().start(SpeechId::new(Call::next(), 1), "previous", Pace::Normal).unwrap();
    let Spoke::Failed(NoVoice::Failed(message)) = finish(&mut first) else { panic!() };
    assert!(!message.contains("previous"));
    assert!(first.began.is_none());
    drop(first);
    let id = SpeechId::new(Call::next(), 1);
    let second = source.start(id, "新 \"word\"\n\\", Pace::Fast).unwrap();
    assert_eq!(second.id, id);
    assert_eq!(samples(&second), [1, 128, 255, 127]);
    worker.join().unwrap();
}

#[test]
fn stopping_during_an_unfinished_recording_closes_the_socket() {
    let (server, source) = listener();
    let reply = source.start(SpeechId::new(Call::next(), 2), "cut", Pace::Normal).unwrap();
    let (mut socket, _) = accept(&server);
    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/pcm\r\nContent-Length: 200\r\n\r\n\x01").unwrap();
    drop(reply);
    let mut byte = [0];
    match socket.read(&mut byte) {
        Ok(0) => {}
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => {}
        other => panic!("socket still live: {other:?}"),
    }
}

#[test]
fn bad_framing_redirects_and_oversize_responses_never_play() {
    for headers in [
        "307 Temporary Redirect\r\nLocation: /again\r\nContent-Length: 2",
        "200 OK\r\nContent-Length: 3",
        "200 OK\r\nContent-Length: 4",
        "200 OK\r\nContent-Length: 2\r\nContent-Length: 2",
        "200 OK\r\nContent-Length: 2\r\nTransfer-Encoding: chunked",
        "200 OK\r\nContent-Length: 18446744073709551615",
        "200 OK\r\nContent-Type: application/json\r\nContent-Length: 2",
        "200 OK\r\nTransfer-Encoding: chunked",
        "200 OK\r\nContent-Encoding: gzip\r\nContent-Length: 2",
        &format!("200 OK\r\nX-Long: {}\r\nContent-Length: 2", "b".repeat(17000)),
    ] {
        let wire = format!("HTTP/1.1 {headers}\r\nContent-Type: audio/pcm\r\n\r\nabc");
        assert!(http::recording(wire.as_bytes()).is_err());
    }
    for bytes in [b"".as_slice(), b"\0\0", b"RIFF", b"OggS", b"abc"] {
        let mut wire = format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\r\n", bytes.len()).into_bytes();
        wire.extend_from_slice(bytes);
        assert!(http::recording(wire.as_slice()).is_err());
    }
}

#[test]
fn fixed_and_chunked_pcm_preserve_the_same_samples() {
    let pcm: Vec<u8> = [i16::MIN, -413, 0, 3, 1844, i16::MAX].into_iter().flat_map(i16::to_le_bytes).collect();
    let prefix = "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\n";
    let mut fixed = format!("{prefix}Content-Length: {}\r\n\r\n", pcm.len()).into_bytes();
    fixed.extend_from_slice(&pcm);
    assert_eq!(http::recording(fixed.as_slice()).unwrap(), pcm.clone());
    let mut chunks = format!("{prefix}Transfer-Encoding: chunked\r\n\r\n").into_bytes();
    for part in pcm.chunks(5) {
        chunks.extend_from_slice(format!("{:x}\r\n", part.len()).as_bytes());
        chunks.extend_from_slice(part);
        chunks.extend_from_slice(b"\r\n");
    }
    assert!(http::recording(chunks.as_slice()).is_err());
    chunks.extend_from_slice(b"0\r\n\r\n");
    assert_eq!(http::recording(chunks.as_slice()).unwrap(), pcm);
}

#[test]
fn dropping_a_queued_reply_revokes_the_worker_before_it_can_write() {
    let (server, source) = listener();
    let socket = Mutex::new(Connection { stopped: true, stream: None });
    assert!(http::post(source.port, "discarded".into(), Instant::now() + crate::testkit::slack_for(Duration::from_secs(1)), &socket, &mpsc::sync_channel(1).0).is_none());
    server.set_nonblocking(true).unwrap();
    assert_eq!(server.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
}

#[test]
fn two_calls_keep_separate_sockets_and_cancellation() {
    let (a, left) = listener();
    let (b, mut right) = listener();
    right.voice = "baritone".into();
    let earlier = left.start(SpeechId::new(Call::next(), 1), "north", Pace::Normal).unwrap();
    let later = right.start(SpeechId::new(Call::next(), 1), "south", Pace::Slow).unwrap();
    assert_ne!(earlier.id.call(), later.id.call());
    let (_held, first) = accept(&a);
    let (mut second, body) = accept(&b);
    assert!(first.contains("north") && !first.contains("south"));
    assert!(body.contains("south") && !body.contains("north") && body.contains("baritone"));
    drop(earlier);
    second.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/pcm\r\nContent-Length: 4\r\n\r\n\x02\x01\xff\xff").unwrap();
    assert_eq!(samples(&later), [2, 1, 255, 255]);
}

#[test]
fn the_call_owns_its_route_until_revoked_and_never_redirects_a_sample() {
    let (server, source) = listener();
    use crate::voice::turns::{Speaker, ports::Quiet};
    let mut config = crate::config::VoiceConfig {
        speech_service_enabled: true,
        speech_service_port: source.port,
        speech_service_model: source.model,
        speech_service_voice: source.voice,
        ..Default::default()
    };
    let mut call = pc::Pc::new(Box::new(Quiet::new(Duration::ZERO)));
    let mut reader = pc::Pc::new(Box::new(Quiet::new(Duration::ZERO)));
    let a = SpeechId::new(Call::next(), 1);
    let b = SpeechId::new(Call::next(), 1);
    call.call_voice(&config);
    assert!(call.local_service());
    assert!(!reader.local_service());
    reader.speak(b, "passage", "en").unwrap();
    assert!(matches!(reader.poll().as_slice(), [(_, Spoke::Finished)]));
    let saved = super::super::preferences();
    super::super::set_preferences(super::super::Prefs { anywhere: true, ..saved.clone() });
    let preview = call.speak(a, "sample", "en");
    super::super::set_preferences(saved);
    assert!(preview.is_err());
    config.speech_service_port = 0;
    call.call_voice(&config);
    assert!(call.speak(a, "invalid", "en").is_err());
    assert!(!call.busy());
    config.speech_service_port = source.port;
    call.call_voice(&config);
    call.speak(a, "delta", "en").unwrap();
    let (mut peer, body) = accept(&server);
    assert_eq!(serde_json::from_str::<serde_json::Value>(&body).unwrap()["input"], "delta");
    peer.write_all(b"HTTP/1.1 302 Found\r\nLocation: https://example.invalid/\r\n\r\n").unwrap();
    let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
    loop {
        let ended = call.poll();
        if !ended.is_empty() {
            assert!(matches!(ended.as_slice(), [(id, Spoke::Failed(_))] if *id == a));
            break;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(2));
    }
    assert!(call.poll().is_empty());
    call.speak(b, "echo", "en").unwrap();
    let (mut pending, body) = accept(&server);
    assert_eq!(serde_json::from_str::<serde_json::Value>(&body).unwrap()["input"], "echo");
    call.stop(a);
    assert!(call.busy() && call.audible());
    config.speech_service_enabled = false;
    call.call_voice(&config);
    assert!(!call.busy() && !call.audible());
    assert!(call.poll().is_empty());
    let mut byte = [0];
    match pending.read(&mut byte) {
        Ok(0) => {}
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => {}
        other => panic!("request still live: {other:?}"),
    }
    call.speak(a, "restored", "en").unwrap();
    assert!(matches!(call.poll().as_slice(), [(_, Spoke::Finished)]));
}

#[test]
fn mislabeled_audio_fails_before_output_and_a_fresh_reply_has_its_own_samples() {
    // Simulate the worker boundary. No service, audio device or installed voice.
    let queued = |payload: &[u8]| {
        let mut wire = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\r\n", payload.len()
        ).into_bytes();
        wire.extend_from_slice(payload);
        let (send, receive) = mpsc::channel();
        send.send(http::recording(wire.as_slice()).map_or_else(Packet::Error, Packet::Pcm)).unwrap();
        Reply {
            destination: super::super::destination::Destination::stable(),
            id: SpeechId::new(Call::next(), 1), began: None, receive, socket: Arc::default(),
            until: Instant::now() + crate::testkit::slack_for(Duration::from_secs(3)), output: None, done: false,
        }
    };
    let mut broken = queued(b"fLaC\x00\x00\x00\x22");
    let later = queued(&[17, 93, 0, 0, 4, 231]);
    assert!(matches!(broken.poll(), Some(Spoke::Failed(NoVoice::Failed(_)))));
    assert!(broken.began.is_none() && broken.output.is_none());
    drop(broken);
    assert!(!later.socket.lock().unwrap().stopped);
    assert_eq!(samples(&later), [17, 93, 0, 0, 4, 231]);
}

// Hold the driver's queue until the test returns it or the speaker drops it.
pub(in crate::voice::turns::speak::service) struct Output {
    pub(super) samples: Vec<u8>,
    pub(super) playing: std::rc::Rc<std::cell::Cell<bool>>,
}

impl Output {
    pub(super) fn at_rate(_: u32) -> Option<Self> {
        Some(Self { samples: Vec::new(), playing: Default::default() })
    }

    pub(super) fn push(&mut self, pcm: &[u8]) -> bool {
        self.samples.extend_from_slice(pcm);
        self.playing.set(true);
        true
    }

    pub(super) fn stop_with_progress(self) -> Option<(u64, u32)> { None }
    pub(super) fn has_room(&self) -> bool { true }
    pub(super) fn busy(&self) -> bool { self.playing.get() }
    pub(super) fn failed(&self) -> bool { false }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.playing.set(false);
    }
}

fn samples(reply: &Reply) -> Vec<u8> {
    let Packet::Pcm(bytes) = reply.receive.recv_timeout(crate::testkit::slack_for(Duration::from_secs(3))).unwrap()
        else { panic!("no samples") };
    bytes
}

fn until_playing(reply: &mut Reply, count: usize) {
    let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
    while reply.output.as_ref().is_none_or(|out| out.samples.len() < count) {
        assert!(reply.poll().is_none());
        assert!(Instant::now() < deadline);
        thread::yield_now();
    }
}

fn slow_reply() -> (Reply, TcpStream) {
    let (server, source) = listener();
    let mut reply = source.start(SpeechId::new(Call::next(), 1), "stream", Pace::Normal).unwrap();
    reply.destination = super::super::destination::Destination::stable();
    let (mut socket, _) = accept(&server);
    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: audio/pcm\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nabcde\r\n").unwrap();
    // The peer cannot send the last chunk until the first frames reach Output.
    until_playing(&mut reply, 4);
    assert_eq!(reply.output.as_ref().unwrap().samples, b"abcd");
    assert!(reply.began.take().is_some());
    (reply, socket)
}

#[test]
fn an_underrun_is_not_eof_and_the_last_chunk_must_drain() {
    let (mut reply, mut socket) = slow_reply();
    reply.output.as_ref().unwrap().playing.set(false);
    assert!(reply.poll().is_none());
    socket.write_all(b"3\r\nfgh\r\n0\r\n\r\n").unwrap();
    until_playing(&mut reply, 8);
    assert!(reply.began.is_none());
    let out = reply.output.as_ref().unwrap();
    assert_eq!(out.samples, b"abcdefgh");
    assert!(out.busy());
    out.playing.set(false);
    assert_eq!(finish(&mut reply), Spoke::Finished);
}

#[test]
fn mid_stream_cancel_interrupts_the_device_and_blocked_socket() {
    let (reply, mut socket) = slow_reply();
    let playing = reply.output.as_ref().unwrap().playing.clone();
    drop(reply);
    assert!(!playing.get());
    match socket.read(&mut [0]) {
        Ok(0) => {}
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => {}
        other => panic!("socket still live: {other:?}"),
    }
}

#[test]
fn a_truncated_sample_after_playback_fails_without_restarting() {
    let (mut reply, mut socket) = slow_reply();
    socket.write_all(b"0\r\n\r\n").unwrap();
    assert!(matches!(finish(&mut reply), Spoke::Failed(_)));
    assert_eq!(reply.output.as_ref().unwrap().samples, b"abcd");
    assert!(reply.began.is_none());
}
