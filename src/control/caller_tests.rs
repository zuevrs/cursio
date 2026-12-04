//! The pane of a command whose agent keeps its commands apart from its pane (Hermes), and the refusal of a start under a pane that the server does not have (`control::caller`).
//!
//! What is held: the session that a command runs under is read from the card of the agent that has a variable for it and from no other; the pane that a screen shows the session in is the pane
//! of the command, whatever `CURSIO_PANE` says (another screen's, a closed one, none), and when no screen shows it, or two do, the pane of the environment stays; a start that names a pane which
//! the server does not have is refused in words, with the code that an agent reads as a refusal, and nothing is made; a pane that is there, even one whose program has ended, is let through; a
//! command that runs in a pane starts no server. The server is a real one in this process on a real socket, as `hooks/apart_tests.rs` has it; no program is started and no pane has a terminal.

use super::caller::{not_here, pane_among, pane_over, server_gone, session_in, whoami_note, when_not_running};
use super::*;
use crate::hooks::ScreenMark;
use crate::os_socket::Listener;
use crate::server::Server;
use crate::testkit::ports::through_the_pool;
use crate::testkit::scratch::Scratch;
use crate::vendors::{VendorHooks as _, VendorId};
use crate::wire::pane_info_for_test;
use std::sync::Arc;

/// A session as Hermes names one: `local-` and 64 hexadecimal characters (SEEN). Its banner shows `226a7baa`.
const SESSION: &str = "local-226a7baa48acefb6d8e9dcae6fadecd201098dd85883c3da21a7130c7613dc02";
/// Another one, that begins with other characters.
const OTHER: &str = "local-09d64e5e1b2a3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f708192a3b4c5";

/// The head of a screen of Hermes as it was seen: a box of the banner with the session in a row.
fn banner(session: &str) -> String {
    let eight = &session["local-".len()..][..8];
    format!("╭────────────── Hermes Agent v0.23.2 ──────────────╮\r\n│  Model: glm-5.3-flash   Session: {eight}      research │\r\n╰───────────────────────────────────────────────────╯\r\n")
}

/// What the card of Hermes says finds the pane of `session`.
fn mark(session: &str) -> ScreenMark {
    crate::vendors::hermes_hooks::HOOKS.mark_of_session(session).expect("Hermes has a mark for a session")
}

/// A server with no pane yet, on a socket of this test's own folder. None where the place does not let a program listen on a socket (said as `SKIPPED`).
struct Place {
    socket: PathBuf,
    server: Arc<Server>,
    _folder: Scratch,
}

fn serve(name: &str) -> Option<Place> {
    let folder = Scratch::for_socket_in(&std::env::temp_dir(), name, "cursio.sock");
    let socket = folder.create().join("cursio.sock");
    let listener = match Listener::bind(&socket) {
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            let test = std::thread::current();
            println!("SKIPPED: {}: this place does not let a program listen on a socket ({error})", test.name().unwrap_or("a test"));
            return None;
        }
        other => other.unwrap(),
    };
    let server = Server::new_test_server();
    let serving = server.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let server = serving.clone();
            std::thread::spawn(move || server.serve(stream));
        }
    });
    Some(Place { socket, server, _folder: folder })
}

impl Place {
    /// A pane that runs `process`, whose screen shows `text`. The receiver of what is typed into it is kept so that a send is not an error.
    fn pane(&self, id: u32, process: &str, text: &str) {
        std::mem::forget(self.server.add_test_pane(id, None, process, None));
        self.server.feed_test_pane(id, text);
    }

    /// The conversation of a command with the server.
    fn line(&self) -> Line {
        let stream = through_the_pool(|| crate::os_socket::connect_within(&self.socket, std::time::Duration::from_secs(5))).expect("connects");
        Line::over(stream).expect("the server greets")
    }
}

/// The environment of a command of Hermes, as a stand-in: only the variable of its session.
fn hermes_environment(name: &str) -> Option<String> {
    (name == "HERMES_SESSION_ID").then(|| SESSION.to_string())
}

#[test]
fn the_session_of_a_command_is_read_for_hermes_and_for_no_other_agent() {
    assert_eq!(session_in(hermes_environment), Some((VendorId::Hermes, SESSION.to_string())));
    assert_eq!(session_in(|_| None), None, "a command of any other agent has no such variable");
    assert_eq!(session_in(|_| Some(String::new())), None, "a variable with nothing in it is no session");
    assert_eq!(session_in(|_| Some("  \t ".to_string())), None, "nor is one with blanks");
    assert_eq!(session_in(|name| (name == "HERMES_SESSION_ID").then(|| format!("  {SESSION}\n"))), Some((VendorId::Hermes, SESSION.to_string())), "the id is the word between the blanks");
}

#[test]
fn only_hermes_is_known_to_run_its_commands_apart_from_the_pane_of_its_screen() {
    // The table that a start from every agent's own screen is held to: a command is a child of the agent and the agent of the pane's shell, so `CURSIO_PANE` is the pane's, for every card but
    // the ones that name a variable for their session. A card gets one only when its commands were read to come from a program that is not the pane's (Hermes's gateway).
    let apart: Vec<&str> = VendorId::ALL.iter().filter(|id| id.spec().hooks.is_some_and(|hooks| hooks.session_variable().is_some())).map(|id| id.spec().key).collect();
    assert_eq!(apart, ["hermes"]);
    for id in VendorId::ALL.iter() {
        let card = id.spec().hooks;
        assert_eq!(card.is_some_and(|hooks| hooks.runs_apart()), *id == VendorId::Hermes, "{}: it runs its hooks apart from the pane exactly where it names a session variable", id.spec().key);
        assert_eq!(card.and_then(|hooks| hooks.mark_of_session(SESSION)).is_some(), *id == VendorId::Hermes, "{}", id.spec().key);
    }
}

#[test]
fn a_command_finds_the_pane_that_shows_its_session_whatever_the_environment_names() {
    let Some(place) = serve("caller_finds") else { return };
    place.pane(1, "hermes", &banner(OTHER));
    place.pane(2, "hermes", &banner(SESSION));
    place.pane(3, "zsh", "plain shell\r\n");
    let mut line = place.line();
    assert_eq!(pane_over(&mut line, Some(1), &mark(SESSION)), Some(2), "the gateway was started in the first screen, and the command is the second screen's");
    assert_eq!(pane_over(&mut line, Some(10), &mark(SESSION)), Some(2), "the pane that the environment names is closed");
    assert_eq!(pane_over(&mut line, None, &mark(SESSION)), Some(2), "and one that names none is given the pane of its session");
    assert_eq!(pane_over(&mut line, Some(2), &mark(SESSION)), Some(2));
}

#[test]
fn a_command_keeps_the_pane_of_the_environment_when_no_screen_shows_its_session_or_two_do() {
    let Some(place) = serve("caller_keeps") else { return };
    place.pane(1, "hermes", &banner(OTHER));
    let mut line = place.line();
    assert_eq!(pane_over(&mut line, Some(1), &mark(SESSION)), Some(1), "no screen shows it: nothing is guessed, and the environment's pane stays");
    assert_eq!(pane_over(&mut line, Some(10), &mark(SESSION)), Some(10), "a closed pane stays as named, and the start from it is refused (`not_here`)");
    assert_eq!(pane_over(&mut line, None, &mark(SESSION)), None);
    place.pane(2, "hermes", &banner(SESSION));
    place.pane(4, "hermes", &banner(SESSION));
    assert_eq!(pane_over(&mut line, Some(1), &mark(SESSION)), Some(1), "two screens show it: neither is taken for a guess");
}

#[test]
fn a_start_under_a_pane_that_the_server_does_not_have_is_refused_in_words_and_nothing_is_made() {
    let Some(place) = serve("caller_refuses") else { return };
    place.pane(1, "hermes", &banner(OTHER));
    let mut line = place.line();
    let launch_under = |parent: u32| Launch { cwd: None, name: None, input: Some("sh\r".into()), parent_pane: Some(parent), idem: None };
    let refused = launch(&mut line, launch_under(10)).unwrap_err();
    assert!(refused.starts_with("refused: "), "{refused}");
    assert!(refused.contains("pane 10") && refused.contains("has no pane 10") && refused.contains("nothing was started"), "{refused}");
    assert!(refused.contains("Tell the person"), "{refused}");
    assert_eq!(exit_of(Err(refused)), EXIT_REFUSED, "the code that an agent reads as a refusal to report and not to retry around");
    let tab = TabSpec { name: None, layout: None, panes: vec![launch_under(10)], focus: false, idem: None, ratio: None };
    let refused_tab = open_tab(&mut line, tab).unwrap_err();
    assert!(refused_tab.starts_with("refused: ") && refused_tab.contains("has no pane 10"), "a tab is refused in the same words: {refused_tab}");
    let panes = panes_of(&mut line).expect("the list");
    assert_eq!(panes.iter().map(|pane| pane.id).collect::<Vec<_>>(), [1], "no pane was made for either");
}

#[test]
fn a_start_under_a_pane_that_is_there_or_under_none_passes_the_look_even_when_the_program_has_ended() {
    let Some(place) = serve("caller_passes") else { return };
    place.pane(1, "hermes", &banner(OTHER));
    let mut line = place.line();
    assert_eq!(caller::check_pane_is_here(&mut line, None), Ok(()), "a person's start, or one for another computer, has no parent");
    assert_eq!(caller::check_pane_is_here(&mut line, Some(1)), Ok(()));
    let ended = crate::wire::PaneInfo { exited: Some(0), ..pane_info_for_test(5) };
    assert_eq!(pane_among(&[pane_info_for_test(1), ended], 5, None), Ok(()), "a pane whose program ended is still there until it is closed");
    assert!(pane_among(&[pane_info_for_test(1)], 5, None).is_err());
}

#[test]
fn the_words_say_why_for_an_agent_that_keeps_one_background_program_and_for_every_other_one() {
    let generic = not_here(10, None);
    assert!(generic.contains("started in a pane that is closed, or in a Cursio window that is not this one"), "{generic}");
    assert!(!generic.contains("background program"), "{generic}");
    let hermes = not_here(10, Some("Hermes Agent"));
    assert!(hermes.contains("Hermes Agent keeps one background program for all of its screens"), "{hermes}");
    assert!(hermes.starts_with("refused: ") && hermes.ends_with("the helper can be started from a pane of this window."), "{hermes}");
    let gone = server_gone(10, Some("Hermes Agent"));
    assert!(gone.starts_with("refused: ") && gone.contains("the Cursio that has that pane is not running") && gone.contains("nothing was started"), "{gone}");
    assert!(whoami_note(10, None).starts_with("this Cursio has no pane 10, so a helper that is started from here is refused."), "{}", whoami_note(10, None));
}

#[test]
fn a_command_in_a_pane_that_finds_no_server_is_told_the_cursio_of_its_pane_is_gone_and_no_other_is_changed() {
    let none = "no session server is running (open Cursio, or start a pane with `cursio spawn`)".to_string();
    let told = when_not_running(none.clone(), Some(10), true, None);
    assert!(told.starts_with("refused: ") && told.contains("pane 10") && told.contains("is not running"), "{told}");
    assert_eq!(when_not_running(none.clone(), None, true, None), none, "a command outside a pane is left to start the server, as it always did");
    assert_eq!(when_not_running(none.clone(), Some(10), false, None), none, "a start on another computer is about that computer's server");
    let other = "the session server: it took too long".to_string();
    assert_eq!(when_not_running(other.clone(), Some(10), true, None), other, "only a missing server is said so");
}

#[test]
fn whoami_says_that_a_pane_is_not_the_servers_and_nothing_where_it_is_or_where_no_server_answered() {
    let config = Config::default();
    let panes = [pane_info_for_test(1)];
    assert_eq!(whoami_value(&panes, Some(1), &config)["known"], true);
    assert_eq!(whoami_value(&panes, Some(10), &config)["known"], false);
    assert_eq!(whoami_value(&panes, None, &config)["known"], Value::Null, "outside a pane there is nothing to know");
    assert_eq!(whoami_value(&[], Some(10), &config)["known"], Value::Null, "no list says nothing of the pane: no server may have answered");
    let mut told = whoami_value(&panes, Some(10), &config);
    told["note"] = json!(whoami_note(10, Some("Hermes Agent")));
    let text = whoami_text(&told);
    assert!(text.contains("pane:     10 (not a pane of this Cursio)"), "{text}");
    assert!(text.contains("note:     this Cursio has no pane 10, so a helper that is started from here is refused. Hermes Agent keeps one background program"), "{text}");
    let here = whoami_text(&whoami_value(&panes, Some(1), &config));
    assert!(!here.contains("note:") && !here.contains("not a pane"), "{here}");
}
