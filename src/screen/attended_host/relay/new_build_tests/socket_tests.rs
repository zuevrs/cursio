//! A replay across two builds, including the actual socket and its end-of-call boundary.
use super::*;
use crate::screen::attended_host::relay_system::{Spoke, call, speak_until, write_until};
use crate::testkit::scratch::Scratch;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Deliver the entire JSON, then withdraw the request before the sender can finish the line.
struct Withdraw<'a>(&'a mut UnixStream, &'a AtomicBool);

impl Write for Withdraw<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write_all(bytes)?;
        self.1.store(true, Ordering::SeqCst);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[test]
fn a_replayed_step_withdrawn_after_its_json_never_reaches_the_replacement_window() {
    let fx = fixture();
    fx.thread(THREAD);
    fx.station.select(Some(THREAD));
    let pane = Arc::new(Panes::new(fx.station.clone(), Arc::new(|n| (n == 11).then(std::process::id))));
    let relay = Relay::new(fx.station.clone(), Arc::new(Tree(HashMap::new())), pane);
    let scratch = Scratch::new("replay");
    let path = scratch.create().join("r");
    let listener = crate::peer::bind_private(&path).unwrap();
    let send = |value: Value| {
        std::thread::scope(|scope| {
            scope.spawn(|| call(&relay, listener.accept().unwrap().0));
            let answer = speak_until(&path, &value.to_string(), Duration::from_secs(10), &AtomicBool::new(false)).unwrap();
            let (body, failed) = told(&answer);
            assert!(!failed, "{body}");
            body
        })
    };
    fx.go(THREAD, window_of(7));
    fx.work(window_of(7));
    let first = send(preview());
    send(json!({"op":"act", "frame":first["tree"]["frame"], "selector":{"role":"AXButton","name":"Export"}, "action":{"kind":"press"}}));
    let recipe = send(replay());
    let step = &recipe["evidence"]["recipe"]["steps"][0];
    assert_eq!(fx.screen.pressed(), ["w-a Export"]);
    fx.screen.quits("w-a");
    assert_eq!(code(&fx.say(IN_THREAD, preview()).0), "window_gone");
    fx.settle();
    fx.go(THREAD, window_of(9));
    fx.work(window_of(9));
    let next = send(preview());
    assert_eq!(next["tree"]["window"], "w-b");
    let act = json!({"op":"act", "frame":next["tree"]["frame"], "selector":step["selector"], "action":step["action"]});

    let mut client = UnixStream::connect(&path).unwrap();
    let server = listener.accept().unwrap().0;
    let cancelled = AtomicBool::new(false);
    let result = write_until(&mut Withdraw(&mut client, &cancelled), &act.to_string(), &cancelled);
    assert!(matches!(result, Err(Spoke::NotSent(error)) if error.kind() == io::ErrorKind::Interrupted));
    client.shutdown(std::net::Shutdown::Write).unwrap();
    let before = fx.screen.asked.locked().len();
    call(&relay, server);
    assert_eq!(client.read(&mut [0]).unwrap(), 0);
    assert_eq!(fx.screen.asked.locked().len(), before);
    assert_eq!(fx.screen.pressed(), ["w-a Export"]);

    // The identical request with its final newline is valid under the new grant, with the new frame.
    let done = send(act);
    assert_eq!(done["evidence"]["result"]["target"]["name"], "Export");
    assert_eq!(fx.screen.pressed(), ["w-a Export", "w-b Export"]);
}
