//! The server of one window (`Options::attended`, `cursio mcp --attended`): the tool of the window that the person lent to the Thread is the only tool it lists and the only name it answers to.
//! It is built here from options that GIVE every group, with a runner, a plugin host and an asker that would serve anything, so that what keeps it to the window is the scope and nothing that was
//! left out of the list. The window is a stand-in that the test lends and takes back (`window::stand`): no agent runs, no process is asked and no picture is made.

use super::ask::{Asker, Question, Said};
use super::secret::Request;
use super::window::stand::{Stand, code_of, has_picture};
use super::*;
use std::sync::atomic::AtomicUsize;

/// What reached the things that a server must not reach for a server of one window: a program, a plugin, a person.
#[derive(Debug, Default)]
struct Reached {
    ran: AtomicUsize,
    plugin: AtomicUsize,
    asked: AtomicUsize,
}

impl Reached {
    fn none() -> Arc<Reached> {
        Arc::new(Reached::default())
    }

    /// Whether nothing was run, nothing was called of a plugin and no one was asked.
    fn nothing(&self) -> bool {
        [&self.ran, &self.plugin, &self.asked].iter().all(|count| count.load(Ordering::SeqCst) == 0)
    }
}

fn plugin(name: &str, readonly: bool) -> crate::plugin_proto::PluginListedTool {
    crate::plugin_proto::PluginListedTool {
        plugin_id: "demo".to_string(),
        plugin_name: "Demo Plugin".to_string(),
        tool_name: name.to_string(),
        mcp_name: format!("plugin_demo_{name}"),
        description: "A tool of a plugin.".to_string(),
        input_schema: json!({"type": "object", "properties": {}}),
        readonly,
        timeout_ms: 5000,
    }
}

/// A runner that offers two tools of a plugin and runs whatever it is asked, and counts each.
struct Counting(Arc<Reached>);

impl Runner for Counting {
    fn run(&self, _: &Call, _: &Cancel) -> Outcome {
        self.0.ran.fetch_add(1, Ordering::SeqCst);
        Outcome { code: 0, out: "ran".to_string(), err: String::new(), end: End::Done }
    }

    fn plugin_tools(&self) -> Vec<crate::plugin_proto::PluginListedTool> {
        vec![plugin("greet", true), plugin("mutate", false)]
    }

    fn call_plugin_tool(&self, _: &str, _: Value) -> Result<crate::plugin_proto::ToolCallResult, String> {
        self.0.plugin.fetch_add(1, Ordering::SeqCst);
        Ok(crate::plugin_proto::ToolCallResult::text("ran", false))
    }
}

/// An asker of a Thread that takes questions and requests for secrets, and counts each that reaches it.
#[derive(Debug)]
struct Eager(Arc<Reached>);

impl Asker for Eager {
    fn ask(&self, _: &[Question], _: &Cancel, _: Option<Duration>) -> Result<Said, String> {
        self.0.asked.fetch_add(1, Ordering::SeqCst);
        Ok(Said::Skipped)
    }

    fn takes_secrets(&self) -> bool {
        true
    }

    fn secrets(&self, _: &Request, _: &Cancel, _: Option<Duration>) -> Result<Said, String> {
        self.0.asked.fetch_add(1, Ordering::SeqCst);
        Ok(Said::Skipped)
    }
}

/// The options of a server that is given every group and is told it is of one window.
fn over_given() -> Options {
    Options { groups: Group::ALL.to_vec(), attended: true, ..Options::default() }
}

/// The server of one window over `stand`, built from `options`, with the runner and the asker above.
fn server_from(options: &Options, stand: &Arc<Stand>, reached: &Arc<Reached>) -> Server {
    Server::new(options, Box::new(Counting(Arc::clone(reached))))
        .with_asker(Some(Arc::new(Eager(Arc::clone(reached)))))
        .with_window(Some(stand.window()))
}

fn say(server: &Server, message: Value) -> Value {
    server.answer(&message, &Cancel::default()).expect("an answer")
}

fn names(server: &Server) -> Vec<String> {
    let listed = say(server, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    listed["result"]["tools"].as_array().expect("tools").iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect()
}

fn call_named(server: &Server, name: &str, arguments: Value) -> Value {
    say(server, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": name, "arguments": arguments}}))
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

#[test]
fn nothing_is_listed_before_a_window_is_lent_or_after_it_is_taken_back_and_while_one_is_lent_its_tool_is_the_only_one() {
    let (stand, reached) = (Stand::lent(), Reached::none());
    stand.lend(false);
    let server = server_from(&over_given(), &stand, &reached);
    assert!(names(&server).is_empty(), "before the Go: {:?}", names(&server));
    stand.lend(true);
    assert_eq!(names(&server), vec![window::NAME.to_string()], "while a window is lent: its tool alone, though every group, a plugin host and an asker were given");
    stand.lend(false);
    assert!(names(&server).is_empty(), "after the Stop: {:?}", names(&server));
    stand.lend(true);
    assert_eq!(names(&server), vec![window::NAME.to_string()], "a new Go, in the same session");
    assert!(reached.nothing(), "a list asks the window and nothing else: {reached:?}");
    assert!(stand.asked().is_empty());
}

#[test]
fn a_call_by_any_name_but_the_windows_is_refused_whole_and_reaches_nothing_though_a_window_is_lent() {
    let (stand, reached) = (Stand::lent(), Reached::none());
    let server = server_from(&over_given(), &stand, &reached);
    // Every tool that any group has, the tools of the plugin host, the tool that asks the person and the one that asks for a secret, and names that are no tool or are the window's name made otherwise.
    let mut every: Vec<String> = all_tools(&Options { groups: Group::ALL.to_vec(), ..Options::default() }).iter().map(|tool| tool.name.to_string()).collect();
    assert!(every.iter().any(|name| name == "pane_send") && every.iter().any(|name| name == "project_read"), "the tools of the groups are among them: {every:?}");
    every.extend(
        ["plugin_demo_greet", "plugin_demo_mutate", "plugin_unknown_tool", ask::NAME, secret::NAME, "nope", "", "Screen_Attended", " screen_attended", "screen_attended ", "screen_attended\n"].map(str::to_string),
    );
    for name in &every {
        let answer = call_named(&server, name, json!({}));
        assert_eq!(answer["error"]["code"], -32602, "{name:?}: {answer}");
        let said = answer["error"]["message"].as_str().unwrap_or_default();
        assert!(said.contains("is not one of this server's tools") && said.contains("only the window"), "{name:?}: {answer}");
    }
    assert!(reached.nothing(), "no program was run, no plugin called and no one asked: {reached:?}");
    assert!(stand.asked().is_empty(), "and none of them was said to the window");
}

#[test]
fn the_tool_of_the_window_answers_while_one_is_lent_and_is_refused_once_none_is() {
    let (stand, reached) = (Stand::lent(), Reached::none());
    let server = server_from(&over_given(), &stand, &reached);
    let answer = call_named(&server, window::NAME, json!({"op": "preview"}));
    assert!(answer.get("error").is_none(), "{answer}");
    assert!(has_picture(&answer["result"]), "the window's own answer is handed over: {answer}");
    assert_eq!(stand.asked().len(), 1);
    stand.lend(false);
    let refused = call_named(&server, window::NAME, json!({"op": "preview"}));
    assert_eq!(code_of(&refused["result"]), "no_lease", "{refused}");
    assert_eq!(stand.asked().len(), 1, "nothing was said to a window that was taken back");
    assert!(reached.nothing(), "{reached:?}");
}

#[test]
fn a_server_of_one_window_that_has_no_window_to_ask_lists_nothing_and_answers_to_nothing_and_one_that_is_read_only_gives_none() {
    let reached = Reached::none();
    let bare = Server::new(&over_given(), Box::new(Counting(Arc::clone(&reached)))).with_asker(Some(Arc::new(Eager(Arc::clone(&reached)))));
    assert!(names(&bare).is_empty(), "no window to lend: {:?}", names(&bare));
    for name in [window::NAME, "pane_list", ask::NAME] {
        assert_eq!(call_named(&bare, name, json!({}))["error"]["code"], -32602, "{name}");
    }
    assert!(!bare.has_window());
    let stand = Stand::lent();
    let looking = Options { read_only: true, ..over_given() };
    let careful = server_from(&looking, &stand, &reached);
    assert!(names(&careful).is_empty(), "a server that was started to look and not to touch does not give the tool that works a window: {:?}", names(&careful));
    assert!(reached.nothing(), "{reached:?}");
}

#[test]
fn a_change_of_what_is_lent_is_told_once_to_the_client_of_the_same_session_and_its_instructions_name_the_one_tool() {
    let (stand, reached) = (Stand::lent(), Reached::none());
    stand.lend(false);
    let server = server_from(&over_given(), &stand, &reached);
    let initialized = say(&server, json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}));
    assert_eq!(initialized["result"]["capabilities"]["tools"]["listChanged"], true, "the client is told that the list changes");
    let instructions = initialized["result"]["instructions"].as_str().expect("instructions");
    assert!(instructions.contains(window::NAME), "{instructions}");
    for other in ["pane_", "agent_", "browser_", "worktree_", "git_", "project_", "plugin_", "ask_user_question", "request_secret"] {
        assert!(!instructions.contains(other), "the instructions of a server of one window say nothing of `{other}`: {instructions}");
    }
    assert!(names(&server).is_empty());
    assert!(!server.check_window_changed(), "the client was told what is so");
    stand.lend(true);
    assert!(server.check_window_changed(), "a Go: the client is to ask for its list again");
    assert!(!server.check_window_changed(), "told once");
    assert_eq!(names(&server), vec![window::NAME.to_string()]);
    stand.lend(false);
    assert!(server.check_window_changed(), "a Stop is told to the same client of the same session");
    assert!(names(&server).is_empty());
}

#[test]
fn replacing_a_grant_between_probes_requires_a_fresh_list_on_each_connection() {
    let stand = Stand::lent();
    stand.is_lent_under(window::Under::Named("first".into()));
    let server = server_from(&over_given(), &stand, &Reached::none());
    assert_eq!(names(&server), vec![window::NAME.to_string()]);
    let mut stream = server.watch_window();
    assert!(!server.check_window_changed());
    stand.lend(false);
    stand.is_lent_under(window::Under::Named("second".into()));
    stand.lend(true);
    assert!(server.check_window_changed());
    assert!(server.window_moved(&mut stream));
    assert!(!server.check_window_changed());
    assert!(!server.window_moved(&mut stream));
    assert_eq!(names(&server), vec![window::NAME.to_string()]);
    assert!(!server.check_window_changed());
}

/// The usage names the option that the parser takes (`flags_tests` holds `USAGE` to every option of `parse`), and a system that cannot lend a window does not offer it: `parse_on` refuses the word
/// there, so a help that offered it would send a person to an error.
#[test]
fn the_usage_names_the_server_of_one_window_where_a_window_can_be_lent_and_leaves_the_row_out_where_it_cannot() {
    assert!(USAGE.contains(ATTENDED_ROW), "the usage of the program has the row of `--attended`");
    for windows in [false, true] {
        let said = usage_on(windows);
        assert_eq!(said.contains(ATTENDED_ROW), window_served(windows), "windows: {windows}:\n{said}");
        assert_eq!(said.contains("--attended"), window_served(windows), "windows: {windows}: the option is named by its row and nowhere else:\n{said}");
    }
    // Leaving the row out takes nothing else with it: the rest of the table and the last paragraph are there on a PC.
    let on_a_pc = usage_on(true);
    for word in ["cursio mcp config", "--profile NAME", "CURSIO_MCP_LOG"] {
        assert!(on_a_pc.contains(word), "the usage of a PC lost {word}");
    }
    // Where it is said, the row names the tool that the server serves, so that the tool is not renamed with the help left behind.
    if window_served(false) {
        assert!(usage_on(false).contains(window::NAME), "the row of `--attended` names `{}`", window::NAME);
    }
}

#[test]
fn the_server_of_one_window_is_asked_for_by_its_own_word_and_by_no_other_beside_it() {
    if !cfg!(target_os = "macos") {
        // Where no window can be lent there is no server of one: the word is refused rather than given a server that has nothing to give.
        assert_eq!(Options::parse_on(&words(&["--attended"]), false), Err(WINDOW_NOT_SERVED.to_string()));
        return;
    }
    let one = Options::parse_on(&words(&["--attended"]), false).expect("the word of the server of one window");
    assert!(one.attended && one.groups.is_empty() && !one.read_only && one.profile.is_none() && one.screen_only.is_empty(), "{one:?}");
    assert_eq!(one.words(), words(&["--attended"]));
    assert_eq!(Options::parse_on(&one.words(), false), Ok(one.clone()), "what an agent is told to start is what it reads back");
    for same in [&["--scope", "attended"][..], &["--tools", "attended"], &["--scope=attended"], &["--tools=ATTENDED"]] {
        assert_eq!(Options::parse_on(&words(same), false), Ok(one.clone()), "{same:?}");
    }
    for more in [
        &["--attended", "--panes"][..],
        &["--panes", "--attended"],
        &["--attended", "--read-only"],
        &["--attended", "--screen"],
        &["--screen-only", "Cursio", "--attended"],
        &["--attended", "--profile", "work"],
        &["--attended", "--all"],
        &["--attended", "--plugins"],
        &["--attended", "--scope", "read"],
        &["--attended", "--scope", "panes"],
        &["--scope", "attended,panes"],
        &["--scope", "read,attended"],
        &["--scope", "attended,none"],
        &["--scope", "attended,attended"],
    ] {
        assert!(Options::parse_on(&words(more), false).is_err(), "{more:?} asks for the window and for more");
    }
    assert_eq!(Options::parse_on(&words(&["--attended"]), true), Err(WINDOW_NOT_SERVED.to_string()), "a PC does not offer window control");
    assert!(Options::from_scope_on("attended", true).is_err());
    assert_eq!(Options::from_scope_on("attended", false), Ok(Some(one.clone())));
    // Said in words, it is the window and nothing of the panes, the browser or the project.
    let can = one.can();
    assert!(can.contains("window") && !can.contains("pane") && !can.contains("browser") && !can.contains("project"), "{can}");
    // What it was asked for is not what the other scopes are: none of the other options is changed by it.
    assert!(!Options::default().attended && Options::parse_on(&words(&["--panes"]), false).is_ok_and(|options| !options.attended));
}
