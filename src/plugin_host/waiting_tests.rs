//! The lines of a plugin's output that wait for the supervisor (`waiting`, b4903): a reader waits for room at the bound, goes on when the supervisor has taken a line, and ends when the plugin is gone.
//! Two million lines of a plugin that wrote faster than the host read were held (485 MiB), and the host did not answer a request for 21 s.

use super::wait_tests::wait_until;
use super::waiting::{pump, Gate, Waiting, MAX_WAITING_LINES};
// Only the test of a plugin that floods the host reads it, and that one is a shell script (`cfg(unix)`).
#[cfg(unix)]
use super::waiting::most_seen;
use super::*;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

#[test]
fn the_bound_is_a_thousand_and_twenty_four_lines() {
    assert_eq!(MAX_WAITING_LINES, 1024, "the number that the head of the host's file says");
    let room = Waiting::default();
    for _ in 0..MAX_WAITING_LINES {
        assert!(room.has_room(10));
        assert!(room.admit(10));
    }
    assert!(!room.has_room(10), "the thousand and twenty-fifth line waits");
    room.taken(10);
    assert!(room.has_room(10), "a line that the supervisor took makes room for one");
}

#[test]
fn the_bytes_that_wait_are_bound_as_well_and_a_line_that_is_more_than_them_alone_is_let_through_when_nothing_waits() {
    let room = Waiting::within(1000, 100);
    assert!(room.has_room(500), "nothing waits, so the one line goes through whatever its size");
    assert!(room.admit(500));
    assert!(!room.has_room(1), "a line waits and the bytes that wait are over what may");
    room.taken(500);
    assert!(room.has_room(100) && room.has_room(10_000), "with nothing waiting a line goes through whatever its size, and the bytes count again from nothing");
    assert!(room.admit(60));
    assert!(room.has_room(40) && !room.has_room(41), "sixty bytes wait: forty more are room and forty-one are not");
}

#[test]
fn a_reader_with_no_room_waits_until_the_supervisor_takes_a_line_and_then_goes_on() {
    let room = Arc::new(Waiting::within(3, 1 << 20));
    for _ in 0..3 {
        assert!(room.admit(10));
    }
    let through = Arc::new(AtomicBool::new(false));
    let reader = {
        let (room, through) = (Arc::clone(&room), Arc::clone(&through));
        std::thread::spawn(move || {
            let admitted = room.admit(10);
            through.store(true, Ordering::Release);
            admitted
        })
    };
    // The fourth line has no room: it does not get through while nothing is taken.
    std::thread::sleep(ms(80));
    assert!(!through.load(Ordering::Acquire), "the reader went on with three lines waiting that may be three");
    assert_eq!(room.lines(), 3);
    room.taken(10);
    assert!(wait_until(Duration::from_secs(10), || through.load(Ordering::Acquire)), "the reader did not go on when a line was taken");
    assert!(reader.join().unwrap(), "it was let through");
    assert_eq!(room.lines(), 3, "three were waiting, one was taken and one came");
}

#[test]
fn a_reader_that_waits_for_room_ends_when_the_plugin_is_gone() {
    let room = Arc::new(Waiting::within(1, 1 << 20));
    assert!(room.admit(1));
    let ended = Arc::new(AtomicBool::new(false));
    let reader = {
        let (room, ended) = (Arc::clone(&room), Arc::clone(&ended));
        std::thread::spawn(move || {
            let admitted = room.admit(1);
            ended.store(true, Ordering::Release);
            admitted
        })
    };
    std::thread::sleep(ms(40));
    assert!(!ended.load(Ordering::Acquire), "the reader waits while the plugin is there");
    room.close();
    assert!(wait_until(Duration::from_secs(10), || ended.load(Ordering::Acquire)), "a reader that waits for room that nothing will make was not let go");
    assert!(!reader.join().unwrap(), "it is told that nothing more is to be read, and counts nothing");
    assert_eq!(room.lines(), 1);
}

#[test]
fn the_hold_on_a_waiting_count_tells_the_reader_that_the_process_is_gone_when_it_is_let_go_of() {
    let room = Arc::new(Waiting::within(1, 1 << 20));
    let gate = Gate(Arc::clone(&room));
    assert!(room.admit(1));
    drop(gate);
    assert!(!room.admit(1), "the process was killed or replaced: its reader does not wait for the supervisor");
}

#[test]
fn a_reader_of_ten_thousand_lines_never_has_more_than_the_bound_waiting_and_none_is_lost() {
    let room = Arc::new(Waiting::within(64, 1 << 20));
    let text: String = (0..10_000).map(|n| format!("line {n}\n")).collect();
    let (queue, taken) = mpsc::channel::<String>();
    let reader = {
        let room = Arc::clone(&room);
        std::thread::spawn(move || {
            let mut input = Cursor::new(text.into_bytes());
            let mut most = 0usize;
            let ended = pump(&mut input, 4096, &room, |line| {
                most = most.max(room.lines());
                queue.send(line).is_ok()
            });
            (ended, most)
        })
    };
    // Nothing is taken: the reader fills what may wait and stops there, which is what it does while the supervisor is busy.
    assert!(wait_until(Duration::from_secs(10), || room.lines() == 64), "the reader did not fill the queue");
    std::thread::sleep(ms(60));
    assert_eq!(room.lines(), 64, "the reader went past the bound while no line was taken");
    // The supervisor takes the lines one by one, as it does.
    let mut got = Vec::new();
    while got.len() < 10_000 {
        let line = taken.recv_timeout(crate::testkit::slack_for(Duration::from_secs(30))).expect("a line that the reader had to send");
        room.taken(line.len());
        got.push(line);
    }
    let (ended, most) = reader.join().unwrap();
    assert!(ended, "the end of the output is told");
    assert!(most <= 64, "{most} lines waited together");
    assert_eq!(got.len(), 10_000);
    assert!(got.iter().enumerate().all(|(n, line)| *line == format!("line {n}\n")), "the lines are as they came, in order");
}

#[test]
fn a_reader_whose_queue_is_gone_stops_and_does_not_say_that_the_output_ended() {
    let room = Waiting::within(10, 1 << 20);
    let mut input = Cursor::new(b"one\ntwo\n".to_vec());
    assert!(!pump(&mut input, 4096, &room, |_| false), "the supervisor has ended: there is nowhere to put a line");
}

/// A stand-in plugin of `sh` that answers `init` and, when its command `flood` is run, says its first answer and then writes `lines` valid calls of `log` as fast as the shell can.
#[cfg(unix)]
fn write_flooding_plugin(root: &Path, lines: usize) {
    let dir = root.join("plugins").join("demo");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::write(
        dir.join("plugin.toml"),
        "id = \"demo\"\nname = \"Demo Plugin\"\nversion = \"0.1.0\"\ndescription = \"Test stand-in\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n\n[[commands]]\nid = \"flood\"\ntitle = \"Flood\"\n",
    )
    .unwrap();
    let script = r#"#!/bin/sh
while IFS= read -r line; do
  case "$line" in
    *'"method":"init"'*)
      printf '{"id":1,"result":{"protocol":1,"rail":[{"id":"st","title":"Status"}]}}\n'
      ;;
    *'"method":"command"'*)
      printf '{"id":2,"result":{"ok":true,"message":"flooding"}}\n'
      n=0
      while [ "$n" -lt @LINES@ ]; do
        printf '{"method":"log","params":{"message":"line"}}\n'
        n=$((n+1))
      done
      printf '{"method":"log","params":{"message":"flood-over"}}\n'
      ;;
    *'"method":"shutdown"'*)
      exit 0
      ;;
  esac
done
"#
    .replace("@LINES@", &lines.to_string());
    std::fs::write(dir.join("run.sh"), script).unwrap();
}

/// What the windows would be told, which this test does not read: the host needs a backend to be started over, and the person's turning the plugin on is kept here.
#[cfg(unix)]
struct Backend {
    enabled: Mutex<HashSet<String>>,
}

#[cfg(unix)]
impl HostBackend for Backend {
    fn handle_call(&self, _plugin_id: &str, _call: HostCall) -> Result<Value, (String, String)> {
        Ok(json!({ "ok": true }))
    }
    fn broadcast_plugins(&self, _plugins: Vec<PluginSummary>) {}
    fn broadcast_toast(&self, _plugin: String, _level: String, _title: String, _sub: Option<String>) {}
    fn load_config(&self) -> (HashSet<String>, BTreeMap<String, PluginUserConfig>) {
        (self.enabled.lock().unwrap().clone(), BTreeMap::new())
    }
    fn set_enabled_in_config(&self, id: &str, enabled: bool) -> Result<(), String> {
        let mut on = self.enabled.lock().unwrap();
        if enabled {
            on.insert(id.to_string());
        } else {
            on.remove(id);
        }
        Ok(())
    }
    fn set_setting_in_config(&self, _id: &str, _key: &str, _value: &Value) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(unix)]
#[test]
fn a_plugin_that_writes_faster_than_the_host_reads_is_held_to_the_bound_and_the_host_goes_on_answering() {
    use crate::testkit::scratch::Scratch;
    let scratch = Scratch::new("pl-flood");
    let root = scratch.create().to_path_buf();
    write_flooding_plugin(&root, 30_000);
    let host = start(Setup {
        plugins_dir: root.join("plugins"),
        data_dir: root.join("data"),
        sock_path: root.join("c.sock"),
        machine: None,
        safe_mode: false,
        budgets: Budgets { call_timeout: Duration::from_secs(60), pipe_timeout: Duration::from_secs(60), kill_grace: ms(20), ..Budgets::default() },
        backend: Box::new(Backend { enabled: Mutex::new(HashSet::new()) }),
    });
    host.set_enabled("demo", true, false, "cli").expect("turned on");
    assert!(
        wait_until(Duration::from_secs(60), || host.list().iter().any(|p| p.id == "demo" && p.rail_chips.iter().any(|chip| chip.id == "st"))),
        "the answer of the stand-in to init was not taken"
    );

    let done = host.run_command("demo", "flood", None).expect("the command is taken");
    assert!(done.ok, "{done:?}");
    // While the plugin writes the host answers its other callers: the list comes back in the seconds that a person would wait, which it did not with two million lines in front of it.
    let log = || read_plugin_log(&root.join("data"), "demo", 0);
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(120));
    let mut slowest = Duration::ZERO;
    while !log().contains("flood-over") {
        assert!(Instant::now() < by, "the flood did not end in two minutes");
        let asked = Instant::now();
        let list = host.try_list().expect("the host answers while a plugin floods it");
        slowest = slowest.max(asked.elapsed());
        assert!(list.iter().any(|p| p.id == "demo"));
        std::thread::sleep(ms(20));
    }
    assert!(slowest < crate::testkit::slack_for(Duration::from_secs(3)), "the host took {slowest:?} to say what plugins there are while a plugin wrote to it");
    let most = most_seen::most();
    assert!(most >= 1, "no line went through the bound: the reader of the plugin's output does not ask it");
    assert!(most <= MAX_WAITING_LINES, "{most} lines of one plugin's output waited together (at most {MAX_WAITING_LINES})");
    host.shutdown();
}
