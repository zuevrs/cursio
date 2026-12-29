//! The tool's own command, `cursio screen attended`, as the program of a pane runs it, from the Go to the Stop: the real command over the real socket of a profile of its own, to the relay that
//! tells who calls from the system's own word of which program started it, and on to the station over a stand-in screen and a stand-in agent adapter. Nothing outside is touched: no window
//! opens, nothing is captured or typed, no agent runs, and the person's own door is never looked for (`CURSIO_HOME` is the profile).
//!
//! The command is this test binary started again for one test, the way `config::data_dir_tests` does it. The program of a pane is a shell that the test keeps, and each run of the command
//! is a program of that shell, as an agent's tool is a program of the pane of its Thread: the programs above the command are the ones that the relay follows up.

use super::*;
use crate::screen::attended::{PausedBy, Standing};
use crate::screen::attended_host::relay::Panes;
use crate::screen::attended_host::station::tests::{OTHER, Scene, pane_of, scene, window};
use crate::screen::attended_host::tests::{THREAD, said};
use crate::screen::attended_ui as ui;
use crate::screen::attended_ui::Controller as _;
use crate::testkit::scratch::Scratch;
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Instant;

/// Set where this test binary is to be the command: it then does what `main` does for `cursio screen attended`, and ends with the command's status.
const AS_THE_COMMAND: &str = "CURSIO_TEST_AS_SCREEN_ATTENDED";

/// The test that is the command, as `--exact` names it.
const THE_COMMAND: &str = "the_command_takes_no_words";

/// The call that looks at the window.
const LOOK: &str = r#"{"op":"preview"}"#;

fn the_command_name() -> String {
    let module = module_path!().split_once("::").map_or(module_path!(), |(_, rest)| rest);
    format!("{module}::{THE_COMMAND}")
}

/// In a test run it checks that the command takes no words. Where `AS_THE_COMMAND` is set it is the command itself, looking for its door in the profile that `CURSIO_HOME` names.
#[test]
fn the_command_takes_no_words() {
    if std::env::var_os(AS_THE_COMMAND).is_some() {
        let home = std::env::var_os("CURSIO_HOME").expect("the test names the profile");
        assert_eq!(socket_path(), PathBuf::from(home).join("attended").join("attended.sock"), "the command looks for the door in its profile");
        std::process::exit(crate::screen::command(&["attended".to_string()]));
    }
    assert_eq!(crate::screen::command(&["attended".to_string(), "now".to_string()]), 2);
}

/// What one run of the command did: its status, what it printed and what it said as an error.
#[derive(Debug)]
struct Ran {
    code: i32,
    out: String,
    err: String,
}

impl Ran {
    /// The tool's answer as the agent reads it. The test binary prints a header of its own before the answer, on the same line.
    fn answer(&self) -> (Value, bool) {
        let at = self.out.find('{').unwrap_or_else(|| panic!("the command printed no answer: {self:?}"));
        said(&serde_json::from_str(self.out[at..].trim()).unwrap_or_else(|error| panic!("{error}: {self:?}")))
    }

    /// The code that a refusal carries, as the tool words it.
    fn refusal(&self) -> String {
        let (told, was_error) = self.answer();
        assert!(was_error, "{self:?}");
        told["evidence"]["code"].as_str().unwrap_or_default().to_string()
    }
}

fn spawn(command: &mut Command) -> Child {
    crate::catalogue::spawn_until(command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("the program starts")
}

/// The command started by this test itself: a program that no pane started.
fn as_a_stray(home: &Path, call: &str) -> Ran {
    let mut command = Command::new(std::env::current_exe().expect("this test binary has a path"));
    command
        .args(["--exact", &the_command_name(), "--nocapture", "--test-threads", "1"])
        .env(AS_THE_COMMAND, "1")
        .env("CURSIO_HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = spawn(&mut command);
    child.stdin.take().expect("the command's input is piped").write_all(call.as_bytes()).expect("the call is written");
    let output = child.wait_with_output().expect("the command ends");
    Ran { code: output.status.code().unwrap_or(-1), out: String::from_utf8_lossy(&output.stdout).into_owned(), err: String::from_utf8_lossy(&output.stderr).into_owned() }
}

/// The program of a pane: a shell that this test keeps, and that each run of the command is a program of.
struct Pane {
    shell: Child,
    done: mpsc::Receiver<String>,
    room: PathBuf,
}

impl Pane {
    fn open(room: &Path, home: &Path) -> Pane {
        std::fs::create_dir_all(room).expect("the pane has a room");
        let mut command = Command::new("sh");
        command
            .env("CURSIO_HOME", home)
            .env(AS_THE_COMMAND, "1")
            .env("THE_PROGRAM", std::env::current_exe().expect("this test binary has a path"))
            .env("THE_TEST", the_command_name())
            .env("THE_ROOM", room)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut shell = spawn(&mut command);
        let out = shell.stdout.take().expect("the shell's output is piped");
        let (tell, done) = mpsc::channel();
        std::thread::spawn(move || {
            for line in io::BufReader::new(out).lines().map_while(Result::ok) {
                if tell.send(line).is_err() {
                    break;
                }
            }
        });
        Pane { shell, done, room: room.to_path_buf() }
    }

    fn pid(&self) -> u32 {
        self.shell.id()
    }

    /// One run of the command from this pane, with `call` on its standard input.
    fn run(&mut self, call: &str) -> Ran {
        std::fs::write(self.room.join("call"), call).expect("the call is written");
        let line = "\"$THE_PROGRAM\" --exact \"$THE_TEST\" --nocapture --test-threads 1 < \"$THE_ROOM/call\" > \"$THE_ROOM/out\" 2> \"$THE_ROOM/err\"; echo \"done $?\"";
        let stdin = self.shell.stdin.as_mut().expect("the shell's input is piped");
        writeln!(stdin, "{line}").and_then(|()| stdin.flush()).expect("the shell takes the line");
        let told = self.done.recv_timeout(crate::testkit::slack_for(Duration::from_secs(60))).expect("the command ended");
        let code = told.strip_prefix("done ").and_then(|code| code.parse().ok()).unwrap_or_else(|| panic!("the shell said {told:?}"));
        let read = |name: &str| std::fs::read_to_string(self.room.join(name)).unwrap_or_default();
        Ran { code, out: read("out"), err: read("err") }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        let _ = self.shell.kill();
        let _ = self.shell.wait();
    }
}

/// The door of a profile of its own over the scene's station, and the panes of the scene's two Threads.
struct World {
    pane: Pane,
    other: Pane,
    home: PathBuf,
    _scratch: Scratch,
}

impl World {
    /// None where the place does not let a program listen on a socket (said as `SKIPPED`).
    fn open(scene: &Scene) -> Option<World> {
        let scratch = Scratch::for_socket_in(&std::env::temp_dir(), "attended-cli", "attended/attended.sock");
        let home = scratch.create().to_path_buf();
        let (pane, other) = (Pane::open(&home.join("rooms").join("pane"), &home), Pane::open(&home.join("rooms").join("other"), &home));
        let table = [(pane_of(THREAD).expect("the scene gives the Thread a pane"), pane.pid()), (pane_of(OTHER).expect("and the other one"), other.pid())];
        let seats = Panes::new(scene.station.clone(), Arc::new(move |number: u32| table.iter().find(|(known, _)| *known == number).map(|(_, pid)| *pid)));
        let relay = Relay::new(scene.station.clone(), Arc::new(System), Arc::new(seats));
        match start(relay, &home.join("attended").join("attended.sock")) {
            Ok(()) => Some(World { pane, other, home, _scratch: scratch }),
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                println!("SKIPPED: this place does not let a program listen on a socket ({error})");
                None
            }
            Err(error) => panic!("{error}"),
        }
    }
}

/// A scene in which the Thread is in front, and a door that its pane's programs speak to.
fn lit() -> Option<(Scene, World)> {
    let scene = scene();
    scene.thread(THREAD);
    scene.thread(OTHER);
    scene.station.select(Some(THREAD));
    let world = World::open(&scene)?;
    Some((scene, world))
}

/// The same, with the person's Go and the person's yes to the right to work.
fn working() -> Option<(Scene, World)> {
    let (scene, world) = lit()?;
    scene.go(THREAD);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    Some((scene, world))
}

/// The call that presses Save in the tree that `looked` is the answer with.
fn press_in(looked: &Value) -> String {
    let save = looked["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == "Save")).expect("Save is in the tree").clone();
    json!({ "op": "act", "frame": looked["tree"]["frame"].clone(), "selector": { "id": save["id"] }, "action": { "kind": "press" } }).to_string()
}

/// How many steps the stand-in screen was asked to take.
fn acts(scene: &Scene) -> usize {
    scene.machine.asked.locked().iter().filter(|request| request["op"] == "act").count()
}

/// The question that stands on the person's strip, if one does.
fn asking(scene: &Scene) -> Option<ui::Ask> {
    match scene.step() {
        ui::Step::Live(live) => live.asking,
        _ => None,
    }
}

#[test]
fn a_program_of_a_pane_looks_is_not_let_work_until_the_person_says_yes_and_reaches_nothing_after_the_stop() {
    let Some((scene, mut world)) = lit() else { return };

    // Before the Go nothing is open: the command is answered, and it says so.
    let before = world.pane.run(LOOK);
    assert_eq!((before.code, before.refusal().as_str()), (1, "not_connected"), "{before:?}");
    assert!(scene.machine.asked.locked().is_empty(), "nothing reached the window");

    // The Go lends the window for looking: the command looks, and a press is refused and raises the person's question, with nothing done.
    scene.go(THREAD);
    let looked = world.pane.run(LOOK);
    assert_eq!(looked.code, 0, "{looked:?}");
    let (tree, was_error) = looked.answer();
    assert!(!was_error && tree["tree"].is_object(), "{tree}");
    let refused = world.pane.run(&press_in(&tree));
    assert_eq!(refused.code, 1, "{refused:?}");
    assert_eq!(acts(&scene), 0, "a look is not a leave to work");
    let asked = asking(&scene).expect("the person is asked whether it may work");
    assert_eq!(asked.kind, ui::AskKind::Work);

    // The person's yes gives the right to work: the command looks again and the press is carried out.
    scene.press(ui::Intent::Allow(asked.id));
    let looked = world.pane.run(LOOK);
    assert_eq!(looked.code, 0, "{looked:?}");
    let press = press_in(&looked.answer().0);
    let acted = world.pane.run(&press);
    assert_eq!(acted.code, 0, "{acted:?}");
    assert_eq!(acts(&scene), 1, "the press reached the window once");

    // The person's Stop ends it, and the same call that worked a moment ago reaches nothing.
    scene.press(ui::Intent::Stop);
    for call in [press.as_str(), LOOK] {
        let after = world.pane.run(call);
        assert_eq!((after.code, after.refusal().as_str()), (1, "not_connected"), "{after:?}");
    }
    assert_eq!(acts(&scene), 1, "nothing was done after the Stop");
}

#[test]
fn the_command_reaches_the_window_only_from_the_pane_of_the_thread_that_was_lent_it() {
    let Some((scene, mut world)) = working() else { return };
    let looked = world.pane.run(LOOK);
    assert_eq!(looked.code, 0, "{looked:?}");
    let asked = scene.machine.asked.locked().len();

    // The pane of another Thread holds no task, and a program that no pane started has no Thread at all.
    let other = world.other.run(LOOK);
    assert_eq!((other.code, other.refusal().as_str()), (1, "not_connected"), "{other:?}");
    let stray = as_a_stray(&world.home, LOOK);
    assert_eq!((stray.code, stray.refusal().as_str()), (1, "not_connected"), "{stray:?}");
    assert!(stray.answer().0["reason"].as_str().unwrap_or_default().contains("no pane of a Thread"), "{stray:?}");
    assert_eq!(scene.machine.asked.locked().len(), asked, "nothing of it reached the window");

    // What a call says of its Thread, its lease or its window is not believed: the window that the person chose is the one that is worked.
    world.pane.run(r#"{"op":"preview","thread":"thread-2","lease":"mine","window":"w9","generation":"g9"}"#);
    let named = scene.machine.asked.locked().iter().any(|request| request["thread"] == OTHER || request["lease"] == "mine" || request["window"] == "w9" || request["generation"] == "g9");
    assert!(!named, "{:?}", scene.machine.asked.locked());
    let handed = scene.port.handed.locked().clone();
    assert!(!handed.is_empty() && handed.iter().all(|call| call.thread == THREAD && call.window.as_deref() != Some("w9")), "{handed:?}");
}

#[test]
fn the_persons_pause_refuses_the_press_that_worked_a_moment_before() {
    let Some((scene, mut world)) = working() else { return };
    let press = press_in(&world.pane.run(LOOK).answer().0);
    let acted = world.pane.run(&press);
    assert_eq!(acted.code, 0, "{acted:?}");
    assert_eq!(acts(&scene), 1);

    scene.press(ui::Intent::Pause);
    let held = world.pane.run(&press);
    assert_eq!(held.code, 1, "{held:?}");
    assert_eq!(acts(&scene), 1, "no step is taken while the person holds it");
}

#[test]
fn the_persons_own_input_pauses_the_press_and_a_revoked_leave_closes_the_door_for_it() {
    let Some((scene, mut world)) = working() else { return };
    let press = press_in(&world.pane.run(LOOK).answer().0);
    assert_eq!(world.pane.run(&press).code, 0);
    assert_eq!(acts(&scene), 1);

    // The person uses the window themselves: the system says so, and the next step is refused.
    scene.machine.stands(Standing::Paused(PausedBy::Manual));
    scene.station.poll();
    scene.settle();
    let held = world.pane.run(&press);
    assert_eq!(held.code, 1, "{held:?}");
    assert_eq!(acts(&scene), 1, "no step is taken while the person is at the window");

    // The system takes the leave back: the share is over, and the door says that nothing is open.
    scene.machine.stands(Standing::Revoked);
    scene.station.poll();
    scene.settle();
    assert!(!scene.is_open() && !scene.station.is_open(), "{:?}", scene.step());
    let gone = world.pane.run(&press);
    assert_eq!((gone.code, gone.refusal().as_str()), (1, "not_connected"), "{gone:?}");
    assert_eq!(acts(&scene), 1);
}

#[test]
fn the_command_says_so_when_nothing_answers_at_its_door() {
    let scratch = Scratch::for_socket_in(&std::env::temp_dir(), "attended-cli-none", "attended/attended.sock");
    let ran = as_a_stray(scratch.create(), LOOK);
    assert_eq!(ran.code, 2, "{ran:?}");
    assert!(ran.err.contains("cursio: window control does not answer here"), "{ran:?}");
    assert!(!ran.out.contains('{'), "no answer was printed: {ran:?}");
}
