//! What the look at the agents and the feeds start and ask (`fix102_security_inbound`, s7). The programs are stand-ins that the test stages
//! in a folder of its own, and the one server is a listener of the test's own on the loopback: no real agent and no network.

use super::agents::{self};
#[cfg(unix)]
use super::agents::AgentLook;
#[cfg(unix)]
use super::Record;
#[cfg(unix)]
use crate::testkit::relative_way::from_here;
#[cfg(unix)]
use crate::testkit::{scratch::Scratch, stage};
use crate::vendors::update_feed::Feed;
use std::ffi::OsStr;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
const NOW: u64 = 1_800_000_000;

#[cfg(unix)]
#[test]
fn the_look_at_the_agents_starts_a_program_in_a_folder_named_from_the_root_and_never_one_named_from_where_the_process_is() {
    let scratch = Scratch::new("feed-doors-probe");
    let dir = scratch.create().to_path_buf();
    let here = dir.display();
    // Each stand-in is run once with no word at all before the look: the system holds back the first run of a program that it has not seen, one at a time
    // over the whole Mac, and a gate that runs its shards together has that line seconds deep, so a program written a moment ago was still waiting in it
    // when the five seconds that the read of a version is given were out, and the look found no agent at all. The agent does nothing when it is run with no
    // word (that is no call of an agent: it writes nothing down), and the look is paid here, in the time of the test.
    let claude = stage::executable(&dir.join("claude"), format!("#!/bin/sh\n[ \"$#\" -gt 0 ] || exit 0\nprintf 'claude %s\\n' \"$*\" >> '{here}/started'\necho '2.1.2 (Claude Code)'\n"));
    stage::first_run(&claude);
    let curl = stage::executable(&dir.join("curl"), "#!/bin/sh\necho 2.1.9\n");
    stage::first_run(&curl);
    let marker = dir.join("started");
    let near = from_here(&dir);
    assert!(near.join("claude").is_file(), "the way {near:?} must reach the stand-in");
    // A folder named from where the process stands is whatever project the window was started in: its `claude` is not an installed agent,
    // is not asked for its version, and no feed is asked for it.
    let none = agents::check(curl.as_os_str(), &[near], Record::default(), NOW, Duration::ZERO);
    assert!(none.agents.is_empty(), "{:?}", none.agents);
    assert!(!marker.exists(), "a program in a folder named from the current one was started");
    // The same folder named from the root: found, asked for its version once and for nothing else, and its feed is asked.
    let found = agents::check(curl.as_os_str(), std::slice::from_ref(&dir), Record::default(), NOW, Duration::ZERO);
    assert_eq!(found.agents, [AgentLook { key: "claude".into(), installed: "2.1.2".into(), newest: "2.1.9".into() }]);
    assert_eq!(std::fs::read_to_string(&marker).unwrap(), "claude --version\n");
}

#[test]
fn a_feed_at_a_plain_http_address_is_never_asked_by_the_real_curl() {
    let curl = Path::new("/usr/bin/curl");
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
        eprintln!("no loopback listener here: the real curl is not tried");
        return;
    };
    if !curl.is_file() {
        eprintln!("no /usr/bin/curl here: the real curl is not tried");
        return;
    }
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(AtomicUsize::new(0));
    let count = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            count.fetch_add(1, Ordering::SeqCst);
            let mut request = [0u8; 2048];
            let _ = stream.read(&mut request);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\n2.1.9\n");
        }
    });
    let address = format!("http://127.0.0.1:{port}/latest");
    // The control: curl as it comes, with none of the words of the check, reaches the server. Without it "no connection" would say nothing
    // (a sandbox that shuts the loopback says it too).
    let control = std::process::Command::new(curl).args(["--silent", "--max-time", "5", &address]).output().unwrap();
    if seen.load(Ordering::SeqCst) != 1 || control.stdout != b"2.1.9\n" {
        eprintln!("the loopback does not answer here: the real curl is not tried");
        return;
    }
    // The feed of a card is a `&'static str`; this one is the test's own.
    let feed = Feed::Text(Box::leak(address.into_boxed_str()));
    assert_eq!(agents::ask_feed(OsStr::new("/usr/bin/curl"), feed), None, "a version was taken from a page at a plain http address");
    assert_eq!(seen.load(Ordering::SeqCst), 1, "the check connected to a server that speaks plain http: `--proto =https` was not kept");
}
