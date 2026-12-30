//! The server of one window (`cursio mcp --attended`) in its real loop, over the pipes of a stand-in for the agent that starts it, as that agent finds it: told of the person's Go and Stop of the server's
//! own accord, asking for its list again when it is told and for nothing when it is not, and making its first call with what the list then says. The window is a stand-in that the test lends and takes back
//! (`window::stand`); no real agent, no socket and no program runs. What the real window's process answers to the question whether a window is lent is `window_tests` (`relayed`), not this.

use super::window::Under;
use super::window::stand::{Agent, Stand, code_of, has_picture};
use super::window_tests::Quiet;
use super::*;

/// How long a Go or a Stop may take to be told to an agent that listed the tools before it. The server looks at the window four times a second, so this is far more than a quiet machine needs, and a
/// server that looked only once in two seconds would not meet it.
const TOLD_WITHIN: Duration = Duration::from_millis(1500);

/// The server of one window as an agent starts it, over the window that `stand` lends and takes back.
fn attended(stand: &Arc<Stand>) -> Server {
    Server::new(&Options { attended: true, ..Options::default() }, Box::new(Quiet)).with_window(Some(stand.window()))
}

/// The yes of the person that the window is lent under, by the name that its process gives it.
fn yes(name: &str) -> Under {
    Under::Named(name.to_string())
}

/// The agent's side of the opening of a session: it asks the server who it is, and says that it has heard.
fn begins(agent: &Agent) {
    let begun = agent.asks(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}));
    assert_eq!(begun["result"]["capabilities"]["tools"]["listChanged"], true, "an agent that is not told that the list changes has no reason to ask for it again");
    agent.says(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
}

#[test]
fn a_go_and_a_stop_are_told_to_an_agent_that_listed_before_them_and_its_first_call_is_served() {
    let stand = Stand::lent();
    stand.lend(false);
    let agent = Agent::start(attended(&stand));
    begins(&agent);
    // Before the Go the agent has no tool, and a call of it by its name is refused without the window being asked.
    assert!(!agent.lists(2), "nothing is listed before the Go");
    assert_eq!(code_of(&agent.looks(3)), "no_lease");
    assert!(stand.asked().is_empty());
    assert_eq!(agent.notices(), 0);
    // The Go. The agent asks for nothing: it is told, and the list that it then asks for has the tool, which is all that its first call needs.
    stand.lend(true);
    agent.waits_for_notices(1, TOLD_WITHIN);
    assert!(agent.lists(4), "the list that an agent that was told asks for has the tool");
    let first = agent.looks(5);
    assert!(has_picture(&first), "{first}");
    assert_eq!(stand.asked().len(), 1);
    // The Stop is told in the same way, and a call that the agent makes after it reaches the window no more.
    stand.lend(false);
    agent.waits_for_notices(2, TOLD_WITHIN);
    assert!(!agent.lists(6), "the tool is gone from the list");
    let after = agent.looks(7);
    assert_eq!(code_of(&after), "no_lease", "{after}");
    assert!(!has_picture(&after));
    assert_eq!(stand.asked().len(), 1, "nothing was said to the window after the Stop");
    assert_eq!(agent.notices(), 2, "each change was told once");
    agent.ends();
}

#[test]
fn a_go_that_came_before_the_first_list_is_in_that_list_and_is_not_told_again() {
    let stand = Stand::lent();
    let agent = Agent::start(attended(&stand));
    begins(&agent);
    // No list was sent yet, so there is nothing to put right: the agent's first list is what is so.
    assert!(agent.lists(2), "the window was lent before the agent first asked: its first list has the tool");
    assert_eq!(agent.notices(), 0, "and it is not told of what it was just given");
    assert!(has_picture(&agent.looks(3)));
    stand.lend(false);
    agent.waits_for_notices(1, TOLD_WITHIN);
    assert!(!agent.lists(4));
    assert_eq!(code_of(&agent.looks(5)), "no_lease");
    assert_eq!(stand.asked().len(), 1);
    agent.ends();
}

#[test]
fn an_agent_that_acts_at_the_moment_of_the_go_is_served_without_waiting_for_the_notice() {
    let stand = Stand::lent();
    stand.lend(false);
    let agent = Agent::start(attended(&stand));
    begins(&agent);
    assert!(!agent.lists(2));
    // The person says Go and the agent's turn begins at once, before the server has looked at the window again: a call is asked of the window as it is made, and a list as it is asked for.
    stand.lend(true);
    assert!(has_picture(&agent.looks(3)), "a call waits for no notice");
    assert!(agent.lists(4), "nor does a list");
    assert_eq!(stand.asked().len(), 1);
    agent.ends();
}

#[test]
fn a_call_that_is_with_the_window_across_a_stop_and_a_new_go_is_not_handed_to_the_agent() {
    let stand = Stand::lent();
    stand.is_lent_under(yes("first"));
    let agent = Agent::start(attended(&stand));
    begins(&agent);
    assert!(agent.lists(2));
    // The person stops and says Go again, under another yes, while the window is carrying out the agent's call.
    let person = Arc::clone(&stand);
    stand.meanwhile(move || {
        person.lend(false);
        person.lend(true);
        person.is_lent_under(yes("second"));
    });
    let held = agent.looks(3);
    assert_eq!(code_of(&held), "stale_recipient", "{held}");
    assert!(!has_picture(&held), "what was made under the first yes is not given to an agent that would take it for the second's");
    assert_eq!(stand.asked().len(), 1, "and it is not asked again");
    // The second yes is served what it asks for.
    let next = agent.looks(4);
    assert!(has_picture(&next), "{next}");
    assert_eq!(stand.asked().len(), 2);
    agent.ends();
}

/// What a client says to open a session and ask for the list of tools once: the line each of the three, and the end of the input.
const OPENS_AND_LISTS: &str = concat!(
    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
    "\n",
    r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    "\n",
    r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
    "\n",
);

/// A client's input that fails at every write and flush: the answer to its list does not reach it.
struct Broken;

impl std::io::Write for Broken {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe))
    }
}

#[test]
fn a_list_is_told_to_the_window_only_when_its_answer_reached_the_client() {
    let written: Box<dyn std::io::Write + Send> = Box::new(Vec::<u8>::new());
    let lost: Box<dyn std::io::Write + Send> = Box::new(Broken);
    for (what, output, told) in [("written", written, vec!["0123456789abcdef".to_string()]), ("not written", lost, Vec::new())] {
        let stand = Stand::lent();
        stand.is_lent_under(yes("0123456789abcdef"));
        let server = Arc::new(attended(&stand));
        serve(&server, std::io::Cursor::new(OPENS_AND_LISTS), output, Duration::from_secs(1));
        assert_eq!(stand.listed(), told, "{what}: the window is told of the list that the client was given, and of none that it was not");
    }
}

#[test]
fn visual_changes_are_published_once_per_transport_on_the_same_grant() {
    #[derive(Debug)]
    struct Window(AtomicBool);
    impl window::Lent for Window {
        fn is_lent(&self) -> bool { true }
        fn lent_under(&self) -> Under { yes("same") }
        fn marks(&self) -> bool { self.0.load(Ordering::SeqCst) }
        fn call(&self, _: &Value, _: &AtomicBool) -> Result<Value, window::Lost> { unreachable!() }
    }
    let lent = Arc::new(Window(AtomicBool::new(false)));
    let server = || Server::new(&Options { attended: true, ..Options::default() }, Box::new(Quiet))
        .with_window(Some(lent.clone()));
    let http = server();
    let mut stream = http.watch_window();
    let agent = Agent::start(server());
    begins(&agent);
    let visual = |id| {
        let reply = agent.asks(&json!({"jsonrpc":"2.0","id":id,"method":"tools/list"}));
        reply["result"]["tools"].as_array().unwrap().iter().any(|tool| tool["name"] == "screen_visual")
    };
    assert!(!visual(2));
    for (number, enabled) in [(1, true), (2, false)] {
        lent.0.store(enabled, Ordering::SeqCst);
        assert!(http.window_moved(&mut stream));
        assert!(!http.window_moved(&mut stream));
        agent.waits_for_notices(number, TOLD_WITHIN);
        assert_eq!(visual(number + 2), enabled);
        assert_eq!(agent.notices(), number);
    }
    agent.ends();
}
