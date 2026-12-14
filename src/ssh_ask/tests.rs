//! What the questions of ssh do between the program that ssh runs and the window: the hub, its socket, its tickets. The window's own part (the card,
//! the heading's menu) is in `shell/ssh_questions_tests.rs`, and the connection that asks is in `remote/tests/ask_through_the_window.rs`.

use super::*;
#[cfg(unix)]
use crate::os_fs::{MetadataExt as _, PermissionsExt as _};
use crate::testkit::scratch::Scratch;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// A hub whose socket is made in a folder of the test's own. The folder is kept as long as the guard is.
fn hub_in_scratch() -> (Hub, Scratch) {
    // A Unix socket has to fit in the length of an address; the key file of Windows has no such limit.
    #[cfg(unix)]
    let place = Scratch::for_socket_in(&std::env::temp_dir(), "ask", "cursio-ask-1000/1234567-0.sock");
    #[cfg(windows)]
    let place = Scratch::new("ask");
    place.create();
    (Hub::in_folder(place.path()), place)
}

fn wait_until(what: &str, mut ready: impl FnMut() -> bool) {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    while !ready() {
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A program of this system that ends at once and well.
fn quick_program() -> Command {
    #[cfg(unix)]
    {
        Command::new("true")
    }
    #[cfg(windows)]
    {
        let mut command = Command::new("cmd");
        command.args(["/C", "exit 0"]);
        command
    }
}

/// The program of ssh, which asks: on a thread of its own, since it waits for the answer.
fn ask_on_a_thread(ticket: &Ticket, prompt: &str, hint: Option<&str>) -> std::thread::JoinHandle<Option<String>> {
    let (socket, token, prompt, hint) = (ticket.socket.clone(), ticket.token.clone(), prompt.to_string(), hint.map(str::to_string));
    std::thread::spawn(move || ask_over(&socket, &token, &prompt, hint.as_deref()))
}

#[test]
fn the_kind_of_a_question_is_told_by_the_hint_that_ssh_gives_and_then_by_its_words() {
    let passphrase = "Enter passphrase for key '/Users/me/.ssh/id_ed25519': ";
    let host_key = "The authenticity of host 'box (10.0.0.4)' can't be established.\nED25519 key fingerprint is SHA256:abc.\n\
                    Are you sure you want to continue connecting (yes/no/[fingerprint])? ";
    for (prompt, hint, kind) in [
        (passphrase, None, Kind::Secret),
        ("me@box's password: ", None, Kind::Secret),
        ("Verification code: ", Some("anything else"), Kind::Secret),
        (passphrase, Some("confirm"), Kind::Confirm),
        ("Allow use of key SHA256:abc?", Some("confirm"), Kind::Confirm),
        ("Confirm user presence for key ED25519-SK SHA256:abc", Some("none"), Kind::Note),
        (host_key, None, Kind::Confirm),
        ("Please type 'yes', 'no' or the fingerprint: ", None, Kind::Confirm),
        ("Are you sure you want to continue connecting (yes/no)? ", None, Kind::Confirm),
        ("", None, Kind::Secret),
    ] {
        assert_eq!(Kind::of(prompt, hint), kind, "{prompt:?} with the hint {hint:?}");
    }
}

#[test]
fn a_question_is_put_to_the_window_and_what_is_answered_goes_back_to_the_program() {
    let (hub, _place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    let asking = ask_on_a_thread(&ticket, "Enter passphrase for key '/Users/me/.ssh/id_ed25519': ", None);
    wait_until("the question shows", || !hub.open().is_empty());
    let open = hub.open();
    assert_eq!(open.len(), 1);
    assert_eq!((open[0].machine.as_str(), open[0].kind), ("devbox", Kind::Secret));
    assert_eq!(open[0].text, "Enter passphrase for key '/Users/me/.ssh/id_ed25519':", "what ssh said, as it said it");
    assert!(ticket.is_asking() && hub.is_asking("devbox") && !hub.is_asking("other"));
    hub.answer(open[0].id, Reply::Answer("correct horse".into()));
    assert_eq!(asking.join().unwrap().as_deref(), Some("correct horse"));
    wait_until("the answered question is gone", || hub.open().is_empty());
    assert!(!ticket.is_asking());
}

#[test]
fn a_no_is_an_answer_and_a_refusal_is_none() {
    let (hub, _place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    let host_key = "Are you sure you want to continue connecting (yes/no/[fingerprint])? ";
    let asking = ask_on_a_thread(&ticket, host_key, None);
    wait_until("the question shows", || !hub.open().is_empty());
    let open = hub.open();
    assert_eq!(open[0].kind, Kind::Confirm);
    hub.answer(open[0].id, Reply::Answer(NO.into()));
    assert_eq!(asking.join().unwrap().as_deref(), Some("no"));

    let asking = ask_on_a_thread(&ticket, "me@box's password: ", None);
    wait_until("the second question shows", || !hub.open().is_empty());
    hub.answer(hub.open()[0].id, Reply::Refuse);
    assert_eq!(asking.join().unwrap(), None, "ssh is told that there is no answer, and says what it says of that");
}

#[test]
fn a_question_is_withdrawn_when_the_attempt_that_asked_it_ends() {
    let (hub, _place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    let asking = ask_on_a_thread(&ticket, "me@box's password: ", None);
    wait_until("the question shows", || !hub.open().is_empty());
    drop(ticket);
    assert_eq!(asking.join().unwrap(), None);
    assert!(hub.open().is_empty());
    assert!(!hub.is_asking("devbox"));
}

#[test]
fn a_program_that_ended_takes_its_question_with_it() {
    let (hub, _place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    let mut stream = UnixStream::connect(&ticket.socket).unwrap();
    let request = Request { ticket: ticket.token.clone(), prompt: "me@box's password: ".into(), hint: None };
    writeln!(stream, "{}", serde_json::to_string(&request).unwrap()).unwrap();
    wait_until("the question shows", || !hub.open().is_empty());
    drop(stream);
    wait_until("the question of a program that is gone is withdrawn", || hub.open().is_empty());
    assert!(!ticket.is_refused(), "a program that ended is not the person saying no");
}

#[test]
fn a_note_is_answered_at_once_and_stays_among_the_open_ones_until_the_attempt_ends() {
    let (hub, _place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    let note = "Confirm user presence for key ED25519-SK SHA256:abc";
    let answer = ask_over(&ticket.socket, &ticket.token, note, Some("none"));
    assert_eq!(answer.as_deref(), Some(""), "ssh goes on at once");
    let open = hub.open();
    assert_eq!((open.len(), open[0].kind), (1, Kind::Note));
    assert!(!ticket.is_asking() && !hub.is_asking("devbox"), "nobody is waited for to answer a note");
    hub.answer(open[0].id, Reply::Refuse);
    assert!(hub.open().is_empty(), "a note that was put away is gone");
    ask_over(&ticket.socket, &ticket.token, note, Some("none"));
    assert_eq!(hub.open().len(), 1);
    drop(ticket);
    assert!(hub.open().is_empty());
}

#[test]
fn a_question_that_names_no_attempt_that_is_open_gets_no_answer_and_shows_nowhere() {
    let (hub, _place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    assert_eq!(ask_over(&ticket.socket, "not-the-token", "me@box's password: ", None), None);
    let ended = ticket.token.clone();
    let socket = ticket.socket.clone();
    drop(ticket);
    assert_eq!(ask_over(&socket, &ended, "me@box's password: ", None), None, "the token of an attempt that ended is no token");
    assert!(hub.open().is_empty());
}

#[test]
fn letting_go_of_a_computer_refuses_what_it_asked_and_what_it_would_ask_next() {
    let (hub, _place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    let other = hub.ticket("laptop").unwrap();
    let asking = ask_on_a_thread(&ticket, "me@box's password: ", None);
    let elsewhere = ask_on_a_thread(&other, "me@laptop's password: ", None);
    wait_until("both questions show", || hub.open().len() == 2);
    hub.cancel("devbox");
    assert_eq!(asking.join().unwrap(), None);
    assert!(ticket.is_refused() && !other.is_refused());
    assert_eq!(ask_over(&ticket.socket, &ticket.token, "me@box's password: ", None), None, "an attempt that was refused is not asked more");
    assert!(hub.open().iter().all(|question| question.machine == "laptop"));
    hub.answer(hub.open()[0].id, Reply::Answer("x".into()));
    assert_eq!(elsewhere.join().unwrap().as_deref(), Some("x"));
}

#[test]
fn the_window_is_told_each_time_the_open_questions_are_not_what_they_were() {
    let (hub, _place) = hub_in_scratch();
    let told = Arc::new(AtomicUsize::new(0));
    let counter = told.clone();
    hub.on_change(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    });
    let ticket = hub.ticket("devbox").unwrap();
    let asking = ask_on_a_thread(&ticket, "me@box's password: ", None);
    wait_until("the question shows", || !hub.open().is_empty());
    assert!(told.load(Ordering::SeqCst) >= 1, "it is told that there is a question");
    let before = told.load(Ordering::SeqCst);
    hub.answer(hub.open()[0].id, Reply::Answer("x".into()));
    asking.join().unwrap();
    wait_until("it is told that the question is gone", || told.load(Ordering::SeqCst) > before);
}

#[test]
fn what_ssh_is_given_names_the_program_the_socket_and_the_attempt_and_forces_the_program() {
    let (hub, _place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    let mut command = Command::new("ssh");
    ticket.apply(&mut command, Path::new("/Applications/Cursio.app/Contents/MacOS/cursio"));
    let set = |name: &str| -> Option<Option<String>> {
        command
            .get_envs()
            .find(|(key, _)| key.to_str() == Some(name))
            .map(|(_, value)| value.map(|value| value.to_string_lossy().into_owned()))
    };
    assert_eq!(set(vars::PROGRAM), Some(Some("/Applications/Cursio.app/Contents/MacOS/cursio".to_string())));
    assert_eq!(set(vars::REQUIRE), Some(Some("force".to_string())));
    assert_eq!(set(vars::SOCKET), Some(Some(ticket.socket.to_string_lossy().into_owned())));
    assert_eq!(set(vars::TICKET), Some(Some(ticket.token.clone())));
    assert_eq!(set(vars::PROMPT), Some(None), "a hint that a profile left is taken away");
    assert_eq!(ticket.token.len(), 32);
    assert!(ticket.token.chars().all(|c| c.is_ascii_hexdigit()));
    let second = hub.ticket("devbox").unwrap();
    assert_ne!(second.token, ticket.token);
    assert_eq!(second.socket, ticket.socket, "one socket serves the attempts of a hub");
}

#[cfg(unix)]
#[test]
fn the_socket_is_in_a_folder_of_the_persons_own_that_the_others_cannot_enter() {
    let (hub, place) = hub_in_scratch();
    let me = crate::os_fs::effective_user();
    // A folder of this account's that others could enter is shut, not given up on.
    let folder = place.path().join(format!("cursio-ask-{me}"));
    std::fs::create_dir(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    let ticket = hub.ticket("devbox").unwrap();
    let folder_meta = std::fs::symlink_metadata(&folder).unwrap();
    assert_eq!(folder_meta.mode() & 0o777, 0o700);
    assert_eq!(folder_meta.uid(), me);
    assert_eq!(ticket.socket.parent(), Some(folder.as_path()));
    assert_eq!(std::fs::symlink_metadata(&ticket.socket).unwrap().mode() & 0o077, 0, "the socket is shut to the others as well");
    assert!(ticket.socket.as_os_str().len() < SOCKET_PATH_MAX);
}

#[cfg(unix)]
#[test]
fn a_link_where_the_folder_should_be_is_no_place_for_the_socket() {
    let place = Scratch::new("ask-link");
    place.create();
    let elsewhere = place.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    let me = crate::os_fs::effective_user();
    std::os::unix::fs::symlink(&elsewhere, place.path().join(format!("cursio-ask-{me}"))).unwrap();
    let hub = Hub::in_folder(place.path());
    assert!(hub.ticket("devbox").is_err());
    assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0, "nothing was made where the link leads");
}

#[cfg(unix)]
#[test]
fn a_place_too_long_for_the_name_of_a_socket_is_said_and_no_socket_is_made_elsewhere() {
    let place = Scratch::new("ask-long");
    place.create();
    let long = place.path().join("x".repeat(110));
    std::fs::create_dir(&long).unwrap();
    let hub = Hub::in_folder(&long);
    let error = hub.ticket("devbox").err().expect("a name of more than 104 bytes is no socket's name");
    assert!(error.to_string().contains("too long"), "{error}");
    let me = crate::os_fs::effective_user();
    assert!(!std::env::temp_dir().join(format!("cursio-ask-{me}")).join(format!("{}-0.sock", std::process::id())).exists());
}

#[test]
fn sockets_that_programs_which_ended_left_are_taken_away_and_nothing_else_is() {
    let place = Scratch::new("ask-stale");
    place.create();
    let hub = Hub::in_folder(place.path());
    let me = crate::os_fs::effective_user();
    let folder = place.path().join(format!("cursio-ask-{me}"));
    std::fs::create_dir(&folder).unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
    let mut gone = quick_program().spawn().unwrap();
    let dead = gone.id();
    gone.wait().unwrap();
    let stale = folder.join(format!("{dead}-3.sock"));
    let mine = folder.join(format!("{}-99.sock", std::process::id()));
    let notes = folder.join("notes.txt");
    let odd = folder.join(format!("{dead}-x.sock"));
    for path in [&stale, &mine, &notes, &odd] {
        std::fs::write(path, b"").unwrap();
    }
    let _ticket = hub.ticket("devbox").unwrap();
    assert!(!stale.exists(), "the socket of a program that ended");
    assert!(mine.exists() && notes.exists() && odd.exists(), "a file that is not a socket of an ended program stays");
}

#[test]
fn a_hub_that_is_let_go_of_takes_its_socket_away_and_ends_the_thread_that_accepted() {
    let (hub, _place) = hub_in_scratch();
    let socket = hub.ticket("devbox").unwrap().socket.clone();
    assert!(socket.exists());
    drop(hub);
    wait_until("the socket is taken away", || !socket.exists());
}

#[test]
fn a_reply_prints_how_long_the_answer_is_and_never_the_answer() {
    assert_eq!(format!("{:?}", Reply::Answer("correct horse".into())), "Answer(<13 chars>)");
    assert_eq!(format!("{:?}", Reply::Refuse), "Refuse");
}

#[test]
fn what_ssh_says_is_cut_whole_when_it_is_long() {
    let (hub, _place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    // The last letter is an `e` and its accent, one cluster of two characters that the count would cut in two.
    let long = format!("{}e\u{301}", "x".repeat(MOST_TEXT - 1));
    let asking = ask_on_a_thread(&ticket, &long, None);
    wait_until("the question shows", || !hub.open().is_empty());
    assert_eq!(hub.open()[0].text, "x".repeat(MOST_TEXT - 1), "a letter is not left without its accent, nor its accent without it");
    hub.answer(hub.open()[0].id, Reply::Refuse);
    asking.join().unwrap();
}

#[test]
fn a_refusal_is_the_persons_word_that_the_attempt_is_not_asked_any_more() {
    let (hub, _place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    let other = hub.ticket("devbox").unwrap();
    let asking = ask_on_a_thread(&ticket, "me@box's password: ", None);
    wait_until("the question shows", || !hub.open().is_empty());
    hub.answer(hub.open()[0].id, Reply::Refuse);
    assert_eq!(asking.join().unwrap(), None);
    assert!(ticket.is_refused() && !other.is_refused());
    // ssh asks again (it asks three times for a password): the answer is no at once, and no card is made for it.
    assert_eq!(ask_over(&ticket.socket, &ticket.token, "me@box's password: ", None), None);
    assert!(hub.open().is_empty() && !hub.is_asking("devbox"));
    // Another attempt of the same Computer is a new attempt and is asked.
    let asking = ask_on_a_thread(&other, "me@box's password: ", None);
    wait_until("the other attempt is asked", || hub.is_asking("devbox"));
    hub.answer(hub.open()[0].id, Reply::Answer("x".into()));
    assert_eq!(asking.join().unwrap().as_deref(), Some("x"));
}

#[test]
fn the_program_of_ssh_prints_the_answer_and_a_line_end_and_nothing_when_there_is_none() {
    let (hub, _place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    let run = |words: Vec<&str>| {
        let (socket, token) = (ticket.socket.clone(), ticket.token.clone());
        let words: Vec<std::ffi::OsString> = words.into_iter().map(Into::into).collect();
        std::thread::spawn(move || {
            let mut out = Vec::new();
            let code = askpass_through(&socket, &words, &token, None, &mut out);
            (code, String::from_utf8(out).unwrap())
        })
    };
    let asked = run(vec!["Enter passphrase for key 'k': "]);
    wait_until("the question shows", || !hub.open().is_empty());
    hub.answer(hub.open()[0].id, Reply::Answer("two words".into()));
    assert_eq!(asked.join().unwrap(), (Some(0), "two words\n".to_string()));

    let asked = run(vec!["Enter passphrase for key 'k': "]);
    wait_until("the second question shows", || !hub.open().is_empty());
    hub.answer(hub.open()[0].id, Reply::Refuse);
    assert_eq!(asked.join().unwrap(), (Some(1), String::new()), "nothing is printed: ssh's error output is what a person reads");

    // Run with no word or with more than one, it is not ssh asking a question.
    assert_eq!(run(vec!["a", "b"]).join().unwrap(), (None, String::new()));
}

#[test]
fn the_version_that_ssh_says_is_read_from_its_first_numbers() {
    for (said, version) in [
        ("OpenSSH_10.2p1, LibreSSL 3.3.6", Some((10, 2))),
        ("OpenSSH_for_Windows_9.5p2, LibreSSL 3.8.2", Some((9, 5))),
        ("OpenSSH_8.4p1 Debian-5+deb11u3, OpenSSL 1.1.1w  11 Sep 2023", Some((8, 4))),
        ("OpenSSH_7.9p1", Some((7, 9))),
        ("OpenSSH_9", None),
        ("OpenSSH_", None),
        ("unknown option -- V", None),
        ("", None),
    ] {
        assert_eq!(version_in(said), version, "{said:?}");
    }
}

#[cfg(unix)]
#[test]
fn ssh_is_asked_through_the_window_only_when_it_says_it_is_openssh_8_4_or_later() {
    let place = Scratch::new("ssh-version");
    place.create();
    let says = |name: &str, text: &str, code: i32| {
        let path = crate::testkit::stage::executable(&place.path().join(name), format!("#!/bin/sh\n[ \"$1\" = -V ] || exit 9\necho '{text}' >&2\nexit {code}\n"));
        asks_through_the_window(path.to_str().unwrap())
    };
    assert!(says("new", "OpenSSH_9.6p1 Ubuntu-3ubuntu13.5, OpenSSL 3.0.13 30 Jan 2024", 0));
    assert!(says("first", "OpenSSH_8.4p1, OpenSSL 1.1.1k  25 Mar 2021", 0));
    assert!(!says("old", "OpenSSH_8.3p1, OpenSSL 1.1.1f  31 Mar 2020", 0), "SSH_ASKPASS_REQUIRE is not there before 8.4");
    assert!(!says("another", "Dropbear v2022.83", 0), "a program that does not say OpenSSH is not asked through");
    assert!(!says("stand-in", "", 0), "a stand-in that says nothing of itself is not asked through");
    assert!(!asks_through_the_window(place.path().join("nothing-is-here").to_str().unwrap()));
}

/// The clock is the test's own: what `asks_in` is given is how long after `began` it is, and the program that is asked is what `said` says it came to.
#[test]
fn a_program_that_said_nothing_in_time_is_asked_again_after_a_while_and_one_that_answered_is_not() {
    let known = Mutex::new(Known::default());
    let began = Instant::now();
    let after = std::cell::Cell::new(Duration::ZERO);
    let clock = || began + after.get();
    let never = || -> Said { panic!("`-V` was asked again of a program that was not to be") };

    // The first start was too slow to say anything: that is told as it was, and the attempts that come in the moment after it do not each ask again.
    assert_eq!(asks_in(&known, "ssh", &clock, || Said::Nothing), Asks::Unknown);
    after.set(ASK_AGAIN_AFTER / 2);
    assert_eq!(asks_in(&known, "ssh", &clock, never), Asks::Unknown);
    // After the moment it is asked, and it says what it is: that is the answer for good.
    after.set(ASK_AGAIN_AFTER);
    assert_eq!(asks_in(&known, "ssh", &clock, || Said::Version(9, 6)), Asks::Yes);
    after.set(ASK_AGAIN_AFTER * 1000);
    assert_eq!(asks_in(&known, "ssh", &clock, never), Asks::Yes, "what it said stays");

    // A program that said it is no OpenSSH, and one that said it is an old one, are what they are: no later look is made at them.
    assert_eq!(asks_in(&known, "another", &clock, || Said::Another), Asks::Unknown);
    assert_eq!(asks_in(&known, "old", &clock, || Said::Version(7, 7)), Asks::Older(7, 7));
    after.set(ASK_AGAIN_AFTER * 2000);
    assert_eq!(asks_in(&known, "another", &clock, never), Asks::Unknown);
    assert_eq!(asks_in(&known, "old", &clock, never), Asks::Older(7, 7));

    // Silent a second time, it is silent for a moment again and no longer.
    assert_eq!(asks_in(&known, "slow", &clock, || Said::Nothing), Asks::Unknown);
    after.set(ASK_AGAIN_AFTER * 2000 + ASK_AGAIN_AFTER);
    assert_eq!(asks_in(&known, "slow", &clock, || Said::Nothing), Asks::Unknown);
    assert_eq!(asks_in(&known, "slow", &clock, never), Asks::Unknown, "the moment began again with the second silence");
}

#[cfg(unix)]
#[test]
fn what_ssh_asks_is_not_told_to_a_socket_in_a_folder_that_others_can_enter() {
    let place = Scratch::for_socket_in(&std::env::temp_dir(), "ask-open", "open/ask.sock");
    let folder = place.create().join("open");
    std::fs::create_dir(&folder).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = folder.join("ask.sock");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    assert_eq!(ask_over(&path, "token", "me@box's password: ", None), None);
    assert!(matches!(listener.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock), "the program did not so much as connect");
}

#[test]
fn the_socket_of_the_questions_is_made_by_peer_and_a_program_of_the_same_account_is_taken_in() {
    let (hub, _place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    let stream = UnixStream::connect(&ticket.socket).unwrap();
    assert!(crate::peer::same_user(&stream));
    assert!(crate::peer::own_socket(&ticket.socket), "the socket and its folder are the account's alone");
}

#[cfg(windows)]
#[test]
fn ssh_is_asked_through_the_window_only_when_it_says_it_is_openssh_8_4_or_later_on_windows() {
    let place = Scratch::new("ssh-version");
    place.create();
    let says = |name: &str, text: &str| {
        // A stand-in that is asked what it is (`-V`) and says it on its error output, as ssh does.
        let lines = format!("if not \"%1\"==\"-V\" exit /b 9\necho {text} 1>&2\nexit /b 0");
        asks_of(crate::testkit::stage_windows::batch(place.path(), name, &lines).to_str().unwrap())
    };
    assert_eq!(says("new", "OpenSSH_for_Windows_9.5p2, LibreSSL 3.8.2"), Asks::Yes);
    assert_eq!(says("first", "OpenSSH_for_Windows_8.4p1, LibreSSL 3.3.2"), Asks::Yes);
    assert_eq!(says("old", "OpenSSH_for_Windows_7.7p2, LibreSSL 2.6.5"), Asks::Older(7, 7), "SSH_ASKPASS_REQUIRE is not there before 8.4");
    assert_eq!(says("another", "Dropbear v2022.83"), Asks::Unknown, "a program that does not say OpenSSH is not asked through");
    assert!(!asks_through_the_window(place.path().join("nothing-is-here").to_str().unwrap()));
}

#[cfg(windows)]
#[test]
fn the_socket_of_the_questions_on_windows_is_a_file_with_a_key_in_the_account_folder_and_goes_with_the_hub() {
    let (hub, place) = hub_in_scratch();
    let ticket = hub.ticket("devbox").unwrap();
    let key_file = ticket.socket.clone();
    assert!(key_file.is_file(), "the name of the socket is a file, which holds the port and the key");
    assert_eq!(key_file.parent(), Some(place.path().join("cursio-ask-0").as_path()));
    assert!(crate::peer::own_socket(&key_file), "the file and its folder are the account's alone");
    drop(ticket);
    drop(hub);
    wait_until("the key file is taken away with the hub", || !key_file.exists());
}
