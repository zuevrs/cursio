use super::*;
use super::super::{Connection, Packet, http};
use super::super::super::destination::Destination;
use crate::voice::turns::{Call, ports::Quiet};
use std::io::{BufReader, Cursor, Read, Write};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

fn queued(id: SpeechId, wire: &[u8]) -> (Reply, Arc<Mutex<Connection>>) {
    let (send, receive) = mpsc::channel();
    let socket = Arc::new(Mutex::new(Connection::default()));
    let stream = BufReader::with_capacity(3, Cursor::new(wire));
    send.send(http::recording(stream).map_or_else(Packet::Error, Packet::Pcm)).unwrap();
    send.send(Packet::End).unwrap();
    let reply = Reply {
        id, destination: Destination::stable(), began: None, receive, socket: socket.clone(),
        until: Instant::now() + crate::testkit::slack_for(Duration::from_secs(3)), output: None, done: false,
    };
    (reply, socket)
}

fn chunks(bytes: &[u8]) -> Vec<u8> {
    let mut wire = b"HTTP/1.1 200 OK\r\nContent-Type: audio/pcm\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
    for part in bytes.chunks(7) {
        wire.extend(format!("{:x}\r\n", part.len()).bytes());
        wire.extend(part);
        wire.extend(b"\r\n");
    }
    wire.extend(b"0\r\n\r\n");
    wire
}

#[test]
fn queued_pcm_is_revoked_on_replacement_unplug_and_end() {
    let call = Call::next();
    let first = SpeechId::new(call, 1);
    let next = SpeechId::new(call, 2);
    let peer = SpeechId::new(Call::next(), 1);
    let mut pc = Pc::new(Box::new(Quiet::new(Duration::ZERO)));
    let mut other = Pc::new(Box::new(Quiet::new(Duration::ZERO)));
    let (independent, peer_socket) = queued(peer, &chunks(&[43; 28]));
    other.reply = Some(independent);
    assert!(other.poll().is_empty());
    let (audio, old) = queued(first, &chunks(&[37; 1024]));
    pc.reply = Some(audio);
    assert!(pc.poll().is_empty());
    let buffered = pc.reply.as_ref().unwrap().output.as_ref().unwrap().playing.clone();
    assert_eq!(pc.began()[0].0, first);
    assert!(pc.audible());
    pc.stop(peer);
    assert!(pc.busy());
    pc.speak(next, "Revised results", "en").unwrap();
    assert!(old.lock().unwrap().stopped && !buffered.get());
    assert!(!peer_socket.lock().unwrap().stopped && other.audible());
    assert_eq!(other.began()[0].0, peer);
    other.stop(peer);
    assert!(peer_socket.lock().unwrap().stopped);
    pc.stop(first);
    assert_eq!(pc.poll(), [(next, Spoke::Finished)]);
    assert!(pc.began().is_empty());

    let (audio, unplugged) = queued(next, &chunks(&[83; 64]));
    pc.reply = Some(audio);
    assert!(pc.poll().is_empty());
    let active = pc.reply.as_mut().unwrap();
    let playing = active.output.as_ref().unwrap().playing.clone();
    assert!(playing.get());
    active.destination = Destination::switched();
    assert_eq!(pc.poll(), [(next, Spoke::Cut)]);
    assert!(unplugged.lock().unwrap().stopped && !playing.get() && !pc.busy());
    assert!(pc.began().is_empty() && pc.poll().is_empty());

    let fresh = SpeechId::new(call, 3);
    let (audio, last) = queued(fresh, &chunks(&[21, 33, 54, 87]));
    pc.reply = Some(audio);
    assert!(pc.poll().is_empty());
    let output = pc.reply.as_ref().unwrap().output.as_ref().unwrap();
    assert_eq!(output.samples, [21, 33, 54, 87]);
    output.playing.set(false);
    assert_eq!(pc.poll(), [(fresh, Spoke::Finished)]);
    assert!(last.lock().unwrap().stopped && !pc.busy());
    assert!(pc.poll().is_empty());
}

#[test]
fn stalled_or_malformed_synthesis_cannot_resume_after_stop_or_timeout() {
    let mut pc = Pc::new(Box::new(Quiet::new(Duration::ZERO)));
    let call = Call::next();
    let wire = chunks(&[12, 31, 72, 4]);
    for body in [&wire[..wire.len()-2], &chunks(b"RIFFxx"), &chunks(&[1, 2, 3])] {
        let id = SpeechId::new(Call::next(), 1);
        pc.reply = Some(queued(id, body).0);
        assert!(matches!(pc.poll().as_slice(), [(ended, Spoke::Failed(_))] if *ended == id));
        assert!(pc.began().is_empty() && !pc.busy());
    }
    let id = SpeechId::new(call, 1);
    let (arrived, waiting) = mpsc::sync_channel(0);
    let (reader, mut writer) = std::io::pipe().unwrap();
    let (done, completed) = mpsc::channel();
    let split = wire.len() - 5;
    writer.write_all(&wire[..split]).unwrap();
    let stalled = Reply::launch(id, Destination::stable(), move |_, connection, send| {
        // The last HTTP chunk arrives after the person has already cut in.
        let mut delayed = BufReader::new(reader);
        let mut prefix = vec![0; split];
        delayed.read_exact(&mut prefix).unwrap();
        arrived.send(()).unwrap();
        let result = http::recording(BufReader::new(Cursor::new(prefix).chain(delayed)));
        done.send((connection.lock().unwrap().stopped, result.is_ok())).unwrap();
        Some(result.map(|bytes| { let _ = send.send(Packet::Pcm(bytes)); }))
    }).unwrap();
    pc.reply = Some(stalled);
    let limit = crate::testkit::slack_for(Duration::from_secs(3));
    waiting.recv_timeout(limit).unwrap();
    assert!(pc.poll().is_empty());
    pc.stop(id);
    pc.speak(SpeechId::new(call, 2), "Continue", "en").unwrap();
    writer.write_all(&wire[split..]).unwrap();
    drop(writer);
    assert_eq!(completed.recv_timeout(limit).unwrap(), (true, true));
    assert_eq!(pc.poll(), [(SpeechId::new(call, 2), Spoke::Finished)]);
    let (mut late, _) = queued(SpeechId::new(call, 3), &wire);
    late.until = Instant::now();
    pc.reply = Some(late);
    assert!(matches!(pc.poll().as_slice(), [(_, Spoke::Failed(_))]));
    assert!(pc.began().is_empty());
    pc.reply = Some(queued(SpeechId::new(call, 4), &wire).0);
    assert!(pc.poll().is_empty());
    pc.prepare();
    assert!(!pc.busy() && pc.poll().is_empty());
}

impl Pc {
    pub(in crate::voice::turns::speak) fn hold_for_refresh(&mut self) {
        self.system.prepare();
    }

    pub(in crate::voice::turns::speak) fn queue_recording(&mut self, id: SpeechId, pcm: &[u8]) {
        assert!(self.local_service() && self.reply.is_none() && self.installed.is_none());
        self.reply = Some(queued(id, &chunks(pcm)).0);
    }
}
