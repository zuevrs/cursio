//! What a Manager is told when its worker on another Computer asks or ends (`dispatch::real::tell_over`), against a session server of the test's own in this process: the line is typed once into the
//! pane that is the Manager now, a Thread takes it into its own queue at once and a program on a screen is typed into when it is idle and its person is not typing, and what is typed into a shell
//! is never this. The panes are the server's test panes (no program, no terminal): what is typed into one is read from the channel that stands in for its program.

use super::*;
use crate::dispatch::drive::Told;
use crate::dispatch::real::tell_over;
use crate::testkit::scratch;
use crate::wire::AgentState;
use std::os::unix::net::UnixStream;
use std::path::Path;

/// The line that a Manager is typed when its worker asks (`dispatch::words::notice`): one line that begins `[cursio]`.
const NOTICE: &str = "[cursio] Worker w on devbox (pane 12 there, which is not a pane of this computer) is waiting for an answer: Which branch? Answer a question with `cursio agent prompt --machine devbox 12 \"...\"`; what it asks to be allowed is the user's to allow.";

fn server_in(dir: &Path) -> Arc<Server> {
    let server = Server::new_test_server();
    server.remember_in(dir);
    server
}

/// A conversation with `server`, as the command line has one with the server of its own Computer: over a pair of sockets, one end of which the server serves.
fn line_to(server: &Arc<Server>) -> Line {
    let (ours, theirs) = UnixStream::pair().expect("a pair of sockets");
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(theirs));
    Line::over(ours).expect("the greeting")
}

/// What was typed into a pane, up to the Return that ends it: the program in the pane reads the words and then the Return.
fn typed(input: &mpsc::Receiver<Vec<u8>>) -> String {
    let within = crate::testkit::slack_for(Duration::from_secs(5));
    let mut got = Vec::new();
    while let Ok(chunk) = input.recv_timeout(within) {
        let ends = chunk == b"\r";
        got.extend(chunk);
        if ends {
            break;
        }
    }
    String::from_utf8_lossy(&got).into_owned()
}

/// Whether nothing is typed into a pane for a while.
fn nothing_typed(input: &mpsc::Receiver<Vec<u8>>) -> bool {
    input.recv_timeout(crate::testkit::slack_for(Duration::from_millis(400))).is_err()
}

fn held(server: &Server, pane: u32) -> usize {
    lock(&server.held_inputs).get(&pane).map_or(0, |queue| queue.len())
}

#[test]
fn a_notice_for_a_thread_that_is_at_work_is_typed_at_once_to_wait_in_the_threads_own_queue() {
    let dir = scratch::fresh("notice-thread-at-work");
    let server = server_in(&dir);
    let input = server.add_test_pane(7, None, "cursio", Some("chat"));
    assert!(server.pane(7).expect("the pane").info().thread, "a Thread");
    server.say_test_pane(7, AgentState::Working, Some("claude"), None);
    let mut line = line_to(&server);
    assert_eq!(tell_over(&mut line, 7, None, NOTICE), Told::Delivered);
    assert_eq!(typed(&input), format!("{NOTICE}\r"), "one line, and then the Return: the Thread shows it waiting behind its turn");
    assert_eq!(held(&server, 7), 0, "nothing waits in the server, where nobody would see it and nothing would type it");
    assert!(nothing_typed(&input), "once");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_notice_for_a_thread_that_is_idle_is_typed_at_once() {
    let dir = scratch::fresh("notice-thread-idle");
    let server = server_in(&dir);
    let input = server.add_test_pane(7, None, "cursio", Some("chat"));
    server.say_test_pane(7, AgentState::Done, Some("claude"), None);
    let mut line = line_to(&server);
    assert_eq!(tell_over(&mut line, 7, None, NOTICE), Told::Delivered);
    assert_eq!(typed(&input), format!("{NOTICE}\r"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_notice_for_a_thread_that_waits_for_its_person_is_refused_to_be_handed_over_again_and_is_not_typed() {
    let dir = scratch::fresh("notice-thread-asks");
    let server = server_in(&dir);
    let input = server.add_test_pane(7, None, "cursio", Some("chat"));
    server.say_test_pane(7, AgentState::Waiting, Some("claude"), Some("Which branch?"));
    let mut line = line_to(&server);
    assert!(matches!(tell_over(&mut line, 7, None, NOTICE), Told::Refused(why) if why.contains("waiting")));
    assert!(nothing_typed(&input), "what the person has to answer first is not answered over by a line");
    assert_eq!(held(&server, 7), 0, "and it is not kept, for it is handed over again");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_notice_for_a_program_on_a_screen_that_is_at_work_is_held_by_the_server_and_typed_once_when_it_is_idle() {
    let dir = scratch::fresh("notice-screen-at-work");
    let server = server_in(&dir);
    let input = server.add_test_pane(7, None, "claude", None);
    server.say_test_pane(7, AgentState::Working, Some("claude"), None);
    let mut line = line_to(&server);
    assert_eq!(tell_over(&mut line, 7, None, NOTICE), Told::Delivered, "the server has it");
    assert!(nothing_typed(&input), "typed over a turn that goes on, it would be lost in what the program is saying");
    assert_eq!(held(&server, 7), 1);
    server.say_test_pane(7, AgentState::Done, Some("claude"), None);
    assert_eq!(typed(&input), format!("{NOTICE}\r"), "the turn is over: it is typed");
    assert_eq!(held(&server, 7), 0);
    server.flush_parent_inbox(7, Instant::now() + Duration::from_secs(60));
    assert!(nothing_typed(&input), "once");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_notice_for_a_program_on_a_screen_whose_person_is_typing_waits_until_the_person_has_stopped() {
    let dir = scratch::fresh("notice-screen-typing");
    let server = server_in(&dir);
    let input = server.add_test_pane(7, None, "claude", None);
    server.say_test_pane(7, AgentState::Done, Some("claude"), None);
    let pane = server.pane(7).expect("the pane");
    lock(&pane.inner).last_human_key_at = Some(Instant::now());
    let mut line = line_to(&server);
    assert_eq!(tell_over(&mut line, 7, None, NOTICE), Told::Delivered);
    assert!(nothing_typed(&input), "the person is in the middle of a word");
    assert_eq!(held(&server, 7), 1);
    server.flush_parent_inbox(7, Instant::now());
    assert!(nothing_typed(&input), "and is still");
    lock(&pane.inner).last_human_key_at = Some(Instant::now() - HUMAN_TYPING_COOLDOWN - Duration::from_secs(1));
    server.flush_parent_inbox(7, Instant::now());
    assert_eq!(typed(&input), format!("{NOTICE}\r"), "the person stopped: it is typed");
    assert!(nothing_typed(&input), "once");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `old` is replaced by `new`, a pane that is there already, as a window does when it puts another agent where one stood. The old pane is over already so that nothing is hung up.
fn replace(server: &Server, old: u32, new: u32) {
    lock(&server.pane(old).expect("the old pane").inner).exited = Some(0);
    assert!(server.replace_pane_on_server(old, Some(new)));
}

#[test]
fn a_notice_for_a_manager_whose_pane_was_replaced_is_typed_into_the_pane_that_took_its_place() {
    let dir = scratch::fresh("notice-replaced");
    let server = server_in(&dir);
    let old = server.add_test_pane(7, None, "cursio", Some("chat"));
    let new = server.add_test_pane(12, None, "cursio", Some("chat"));
    replace(&server, 7, 12);
    assert!(server.pane(7).is_none(), "the old pane is gone");
    let mut line = line_to(&server);
    assert_eq!(tell_over(&mut line, 7, None, NOTICE), Told::Delivered);
    assert_eq!(typed(&new), format!("{NOTICE}\r"), "the Thread that stands there now hears what the worker asks");
    assert!(nothing_typed(&old));
    // And the pane that replaced the replacement is found by either of the numbers that the Manager had.
    let newest = server.add_test_pane(15, None, "cursio", Some("chat"));
    replace(&server, 12, 15);
    assert_eq!(tell_over(&mut line, 7, None, NOTICE), Told::Delivered);
    assert_eq!(typed(&newest), format!("{NOTICE}\r"));
    assert_eq!(tell_over(&mut line, 12, None, NOTICE), Told::Delivered);
    assert_eq!(typed(&newest), format!("{NOTICE}\r"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_notice_that_was_refused_is_typed_into_the_pane_that_took_the_managers_place_when_it_is_handed_over_again() {
    let dir = scratch::fresh("notice-refused-then-replaced");
    let server = server_in(&dir);
    let old = server.add_test_pane(7, None, "cursio", Some("chat"));
    server.say_test_pane(7, AgentState::Waiting, Some("claude"), Some("Which branch?"));
    let new = server.add_test_pane(12, None, "cursio", Some("chat"));
    let mut line = line_to(&server);
    assert!(matches!(tell_over(&mut line, 7, None, NOTICE), Told::Refused(_)), "the person has a question to answer first");
    assert!(nothing_typed(&old));
    // The Manager is switched to another agent in the same place before the line is handed over again.
    replace(&server, 7, 12);
    assert_eq!(tell_over(&mut line, 7, None, NOTICE), Told::Delivered, "the number the worker knows is still the Manager's");
    assert_eq!(typed(&new), format!("{NOTICE}\r"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_notice_for_a_manager_that_asked_in_another_run_of_the_server_is_not_typed_into_the_pane_that_has_its_number() {
    let dir = scratch::fresh("notice-other-run");
    let server = server_in(&dir);
    let input = server.add_test_pane(7, None, "cursio", Some("chat"));
    server.say_test_pane(7, AgentState::Done, Some("claude"), None);
    let mut line = line_to(&server);
    // The conversation says which server it is with, and the notice is compared with that run in the same breath as it is handed over.
    let run = line.server_id();
    assert!(matches!(tell_over(&mut line, 7, Some(run.wrapping_add(1)), NOTICE), Told::Gone(why) if why.contains("session")), "the Manager of another run is nobody to tell");
    assert!(nothing_typed(&input), "the pane that has its number now never asked for the work");
    assert_eq!(tell_over(&mut line, 7, Some(run), NOTICE), Told::Delivered, "the Manager of this run is told");
    assert_eq!(typed(&input), format!("{NOTICE}\r"));
    assert_eq!(tell_over(&mut line, 7, None, NOTICE), Told::Delivered, "and one that asked where the run was not known goes by its number, as it always did");
    assert_eq!(typed(&input), format!("{NOTICE}\r"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_notice_is_never_typed_into_a_shell_not_even_one_that_a_manager_mark_stayed_on() {
    let dir = scratch::fresh("notice-shell");
    let server = server_in(&dir);
    // The test's shell is marked as a Manager, as the pane of an agent that ended is: the mark is the person's and stays.
    let input = server.add_test_shell(3);
    assert!(server.pane(3).expect("the pane").info().manager, "marked");
    let mut line = line_to(&server);
    assert!(matches!(tell_over(&mut line, 3, None, NOTICE), Told::Refused(why) if why.contains("shell")), "held off, for the agent may be started there again");
    assert!(nothing_typed(&input));
    assert_eq!(held(&server, 3), 0);
    // A shell that nobody marked is no Manager's at all.
    server.pane(3).expect("the pane").manager.store(false, Ordering::Release);
    assert!(matches!(tell_over(&mut line, 3, None, NOTICE), Told::Gone(why) if why.contains("shell")));
    assert!(nothing_typed(&input));
    // Nor is a pane that is gone.
    assert!(matches!(tell_over(&mut line, 99, None, NOTICE), Told::Gone(_)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_line_said_when_idle_to_a_thread_at_work_goes_to_its_own_queue_and_is_not_held_where_nothing_would_type_it() {
    let dir = scratch::fresh("when-idle-thread");
    let server = server_in(&dir);
    let input = server.add_test_pane(7, None, "cursio", Some("chat"));
    server.say_test_pane(7, AgentState::Working, Some("claude"), None);
    let mut line = line_to(&server);
    // `--when idle`, as an agent says it: the line is from no pane that exists, so the server takes it for an agent's.
    assert_eq!(crate::control::tell_manager(&mut line, 7, "run the tests when you are done", true), Ok(()));
    assert_eq!(typed(&input), "run the tests when you are done\r", "told at once, for the Thread's queue to keep behind its turn");
    assert_eq!(held(&server, 7), 0, "and not held by the server, which never types what it holds for a Thread (it was told `Ok` and the line was lost)");
    server.flush_parent_inbox(7, Instant::now() + Duration::from_secs(60));
    assert!(nothing_typed(&input), "once, now or later");
    let _ = std::fs::remove_dir_all(&dir);
}
