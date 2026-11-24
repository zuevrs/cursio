//! The question that a plugin asks a person (`ui.input`, `ui.pick`, b2918), through a real program: a stand-in plugin of `sh`, the real supervisor and the real pipes between them.
//!
//! The engine's own tests (`prompt_tests`) feed it the lines that a plugin would write and read what it returns. This is what they cannot reach: the lines that really cross the pipes, the
//! supervisor that carries the engine's effects to the windows and a window's answer back to the engine, and the clock that ends a question that no one answers. The window's part is a
//! backend that writes down what it was asked and lets the test answer; the person is the test.

use super::*;
use crate::plugin_proto::prompt::{PromptAnswer, PromptReason, PromptSpec};
use crate::testkit::scratch::Scratch;

/// What the stand-in for the windows was asked and told, for the test to read.
#[derive(Default)]
struct Windows {
    /// The questions that were put to it: (plugin, number, question).
    asked: Mutex<Vec<(String, u64, PromptSpec)>>,
    /// The numbers of the questions that it was told are over without an answer from it.
    closed: Mutex<Vec<u64>>,
    /// What it says to a question when it is set: that no window is attached, say.
    refuse: Mutex<Option<PromptReason>>,
}

struct Backend {
    windows: Arc<Windows>,
    enabled: Mutex<HashSet<String>>,
}

impl HostBackend for Backend {
    fn handle_call(&self, _plugin_id: &str, _call: HostCall) -> Result<Value, (String, String)> {
        Err(("unsupported".to_string(), "this stand-in answers no host call".to_string()))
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
    fn prompt_open(&self, plugin: &str, number: u64, spec: &PromptSpec) -> Result<(), PromptReason> {
        if let Some(reason) = *self.windows.refuse.lock().unwrap() {
            return Err(reason);
        }
        self.windows.asked.lock().unwrap().push((plugin.to_string(), number, spec.clone()));
        Ok(())
    }
    fn prompt_close(&self, number: u64) {
        self.windows.closed.lock().unwrap().push(number);
    }
}

/// A plugin of `sh` that, when its command `ask` is run, asks the person for a line (`timeout` seconds) and writes the line that the host answers with to `answer`, whole or not at all.
fn write_plugin(root: &Path, answer: &Path, timeout: u64) {
    let dir = root.join("plugins").join("demo");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::write(
        dir.join("plugin.toml"),
        "id = \"demo\"\nname = \"Demo Plugin\"\nversion = \"0.1.0\"\ndescription = \"Test stand-in\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n\n[[commands]]\nid = \"ask\"\ntitle = \"Ask\"\n",
    )
    .unwrap();
    let script = r#"#!/bin/sh
while IFS= read -r line; do
  case "$line" in
    *'"method":"init"'*)
      printf '{"id":1,"result":{"protocol":1,"rail":[{"id":"st","title":"Status"}]}}\n'
      ;;
    *'"method":"command"'*)
      printf '{"id":100,"method":"ui.input","params":{"title":"Name the branch","timeout":@TIMEOUT@}}\n'
      IFS= read -r reply
      printf '%s\n' "$reply" > '@ANSWER@.part'
      mv '@ANSWER@.part' '@ANSWER@'
      printf '{"id":2,"result":{"ok":true,"message":"late"}}\n'
      ;;
    *'"method":"shutdown"'*)
      exit 0
      ;;
  esac
done
"#
    .replace("@TIMEOUT@", &timeout.to_string())
    .replace("@ANSWER@", &answer.display().to_string());
    std::fs::write(dir.join("run.sh"), script).unwrap();
}

/// The host that runs the stand-in, with all the time that a loaded machine can need for what is not the question's own clock.
fn start_host(root: &Path, windows: &Arc<Windows>) -> Handle {
    let budgets = Budgets {
        call_timeout: Duration::from_secs(60),
        pipe_timeout: Duration::from_secs(60),
        backoff_first: Duration::from_millis(100),
        backoff_second: Duration::from_millis(150),
        failure_window: Duration::from_secs(10),
        max_failures: 3,
        kill_grace: Duration::from_millis(20),
        ..Budgets::default()
    };
    start(Setup {
        plugins_dir: root.join("plugins"),
        data_dir: root.join("data"),
        sock_path: root.join("c.sock"),
        machine: None,
        safe_mode: false,
        budgets,
        backend: Box::new(Backend { windows: Arc::clone(windows), enabled: Mutex::new(HashSet::new()) }),
    })
}

/// The person turns the plugin on, and its answer to `init` is taken (the chip that it declares is in the list).
fn turned_on(host: &Handle) {
    host.set_enabled("demo", true, false, "cli").expect("turned on");
    let by = Instant::now() + Duration::from_secs(60);
    while !host.list().iter().any(|p| p.id == "demo" && p.rail_chips.iter().any(|chip| chip.id == "st")) {
        assert!(Instant::now() < by, "the answer of the stand-in to init was not taken in a minute");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The question that the windows were asked, once it has been.
fn the_question(windows: &Windows) -> (String, u64, PromptSpec) {
    let by = Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(asked) = windows.asked.lock().unwrap().first().cloned() {
            return asked;
        }
        assert!(Instant::now() < by, "no window was asked in a minute");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The line that the stand-in wrote of what the host answered, read as a response: (id, code of its error, its result).
fn what_it_was_answered(answer: &Path, within: Duration) -> (Value, Option<String>, Option<Value>) {
    let by = Instant::now() + within;
    loop {
        if let Ok(line) = std::fs::read_to_string(answer)
            && line.ends_with('\n')
        {
            return match RpcFrame::parse_line(line.trim_end()) {
                Ok(RpcFrame::Response(response)) => (response.id, response.error.map(|error| error.code), response.result),
                other => panic!("the plugin was sent something that is not a response: {other:?}"),
            };
        }
        assert!(Instant::now() < by, "the plugin was not answered within {within:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn status_of_demo(host: &Handle) -> PluginStatus {
    host.list().iter().find(|p| p.id == "demo").expect("listed").status.clone()
}

#[cfg(unix)]
#[test]
fn a_question_that_a_real_plugin_asks_while_its_command_runs_is_answered_through_the_pipes() {
    let scratch = Scratch::new("pl-ask");
    let root = scratch.create().to_path_buf();
    let answer = root.join("answer.txt");
    write_plugin(&root, &answer, 600);
    let windows = Arc::new(Windows::default());
    let host = start_host(&root, &windows);
    turned_on(&host);

    // The command that the person pressed is told as done once the question is open, not when the person has answered it: it is the window's five seconds that a person is longer than.
    let done = host.run_command("demo", "ask", None).expect("the command is taken");
    assert!(done.ok, "{done:?}");
    let (plugin, number, spec) = the_question(&windows);
    assert_eq!(plugin, "demo");
    assert_eq!((spec.title.as_str(), spec.timeout, spec.pick.is_none()), ("Name the branch", 600, true), "{spec:?}");

    assert!(host.prompt_answer(number, PromptAnswer::Text { value: "feature/login".to_string() }));
    let (id, error, result) = what_it_was_answered(&answer, Duration::from_secs(60));
    assert_eq!(id, json!(100), "it is the response to the request that the plugin made");
    assert_eq!(error, None);
    assert_eq!(result, Some(json!({ "value": "feature/login" })));

    // What the plugin says at the end of the command that was told as done has no command waiting, and costs it nothing.
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(status_of_demo(&host), PluginStatus::Running);
    assert!(windows.closed.lock().unwrap().is_empty(), "an answer from a window is not an end that the windows are told");
    host.shutdown();
}

#[cfg(unix)]
#[test]
fn a_question_that_no_one_answers_ends_with_timeout_on_the_clock_of_the_host_and_the_windows_are_told() {
    let scratch = Scratch::new("pl-late");
    let root = scratch.create().to_path_buf();
    let answer = root.join("answer.txt");
    write_plugin(&root, &answer, 1);
    let windows = Arc::new(Windows::default());
    let host = start_host(&root, &windows);
    turned_on(&host);

    host.run_command("demo", "ask", None).expect("the command is taken");
    let (_, number, spec) = the_question(&windows);
    assert_eq!(spec.timeout, 1);
    // The supervisor sleeps until something is due: the end of the question has to be one of the things that it wakes for, or it is told long after its second.
    let (id, error, result) = what_it_was_answered(&answer, Duration::from_secs(30));
    assert_eq!((id, error.as_deref(), result), (json!(100), Some("timeout"), None));
    assert_eq!(*windows.closed.lock().unwrap(), vec![number], "the windows that were asked are told that it is over");
    assert_eq!(status_of_demo(&host), PluginStatus::Running);
    host.shutdown();
}

#[cfg(unix)]
#[test]
fn a_question_that_no_window_can_be_asked_is_answered_at_once_with_the_reason_the_windows_gave() {
    let scratch = Scratch::new("pl-none");
    let root = scratch.create().to_path_buf();
    let answer = root.join("answer.txt");
    write_plugin(&root, &answer, 600);
    let windows = Arc::new(Windows::default());
    *windows.refuse.lock().unwrap() = Some(PromptReason::NoClient);
    let host = start_host(&root, &windows);
    turned_on(&host);

    host.run_command("demo", "ask", None).expect("the command is taken");
    let (id, error, result) = what_it_was_answered(&answer, Duration::from_secs(60));
    assert_eq!((id, error.as_deref(), result), (json!(100), Some("no_client"), None));
    assert!(windows.asked.lock().unwrap().is_empty());
    // The end of a question that no window ever saw is not told to the windows, which were never asked.
    assert!(windows.closed.lock().unwrap().len() <= 1, "{:?}", windows.closed.lock().unwrap());
    assert_eq!(status_of_demo(&host), PluginStatus::Running);
    host.shutdown();
}

#[cfg(unix)]
#[test]
fn a_plugin_that_is_turned_off_while_it_asks_takes_its_question_from_the_windows() {
    let scratch = Scratch::new("pl-off");
    let root = scratch.create().to_path_buf();
    let answer = root.join("answer.txt");
    write_plugin(&root, &answer, 600);
    let windows = Arc::new(Windows::default());
    let host = start_host(&root, &windows);
    turned_on(&host);

    host.run_command("demo", "ask", None).expect("the command is taken");
    let (_, number, _) = the_question(&windows);
    host.set_enabled("demo", false, false, "cli").expect("turned off");
    let by = Instant::now() + Duration::from_secs(60);
    while !windows.closed.lock().unwrap().contains(&number) {
        assert!(Instant::now() < by, "the windows were not told in a minute that the plugin that asked is gone");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!answer.exists(), "a plugin that was stopped is answered nothing");
    host.shutdown();
}
