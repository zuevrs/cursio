//! A connection that ssh may ask something of, on Windows (`ssh_ask`): ssh is told that it may ask, its question reaches the window over the loopback port that the hub listens on, and the answer
//! that the person gives reaches ssh. ssh is a program of the test's own that runs the program of a question as ssh does (the program that it runs here is a twin of it that talks to the hub as Cursio's
//! own program does: the test binary is not Cursio). Never a real ssh and never a real computer.

use super::*;
use crate::ssh_ask::{Hub, Reply, Through};
use crate::testkit::scratch::Scratch;
use crate::testkit::stage_windows;
use std::time::Instant;

/// One program that is two: called `askpass...` it is what ssh runs for a question (it says the question to the port that the key file in `CURSIO_ASKPASS` names, as Cursio's own program does, and prints the
/// answer); called anything else it is ssh. ssh notes what it was told in files beside it (`env.txt`, `args.txt`), says its version for `-V` (the words in `version.txt` beside it, or those of a current OpenSSH
/// for Windows), runs the `askpass.exe` beside it with one question, and is ready when the answer is `open sesame`; any other answer, or none, ends it as a login that no key opens.
const SOURCE: &str = r##"
use std::io::{BufRead, Read, Write};

fn field(text: &str, name: &str) -> Option<String> {
    let mark = format!("\"{name}\":");
    let rest = text[text.find(&mark)? + mark.len()..].trim_start_matches('"');
    Some(rest.chars().take_while(|c| !matches!(c, ',' | '}' | '"')).collect())
}

fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r")
}

fn unescaped(text: &str) -> String {
    let (mut out, mut chars) = (String::new(), text.chars());
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

fn askpass() -> i32 {
    let prompt = std::env::args().nth(1).unwrap_or_default();
    let (Some(file), Ok(ticket)) = (std::env::var_os("CURSIO_ASKPASS"), std::env::var("CURSIO_ASKPASS_TICKET")) else { return 2 };
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let (Some(port), Some(key)) = (field(&text, "port").and_then(|port| port.parse::<u16>().ok()), field(&text, "key")) else { return 3 };
    let bytes: Vec<u8> = (0..key.len() / 2).filter_map(|at| u8::from_str_radix(&key[at * 2..at * 2 + 2], 16).ok()).collect();
    let Ok(mut stream) = std::net::TcpStream::connect(("127.0.0.1", port)) else { return 4 };
    if stream.write_all(&bytes).is_err() {
        return 5;
    }
    let hint = std::env::var("SSH_ASKPASS_PROMPT").ok().map(|hint| format!(",\"hint\":\"{}\"", escaped(&hint))).unwrap_or_default();
    let line = format!("{{\"ticket\":\"{ticket}\",\"prompt\":\"{}\"{hint}}}\n", escaped(&prompt));
    if stream.write_all(line.as_bytes()).is_err() {
        return 6;
    }
    let mut said = String::new();
    if std::io::BufReader::new(&stream).read_line(&mut said).is_err() {
        return 7;
    }
    let Some(at) = said.find("\"answer\":\"") else { return 1 };
    let rest = &said[at + 10..];
    let (mut end, mut slash) = (rest.len(), false);
    for (at, c) in rest.char_indices() {
        if slash {
            slash = false;
        } else if c == '\\' {
            slash = true;
        } else if c == '"' {
            end = at;
            break;
        }
    }
    println!("{}", unescaped(&rest[..end]));
    0
}

fn ssh() -> i32 {
    let here = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("-V") {
        let says = std::fs::read_to_string(here.join("version.txt")).unwrap_or_else(|_| "OpenSSH_for_Windows_9.5p2, LibreSSL 3.8.2".to_string());
        eprintln!("{}", says.trim());
        return 0;
    }
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| "(not set)".to_string());
    let set = |name: &str| if std::env::var_os(name).is_some() { "yes" } else { "no" };
    let seen = format!(
        "SSH_ASKPASS={}\nSSH_ASKPASS_REQUIRE={}\nSSH_ASKPASS_PROMPT={}\nCURSIO_ASKPASS set={}\nCURSIO_ASKPASS_TICKET set={}\n",
        var("SSH_ASKPASS"), var("SSH_ASKPASS_REQUIRE"), var("SSH_ASKPASS_PROMPT"), set("CURSIO_ASKPASS"), set("CURSIO_ASKPASS_TICKET")
    );
    let _ = std::fs::write(here.join("env.txt"), seen);
    let _ = std::fs::write(here.join("args.txt"), args.join("\n"));
    let mut answer = String::new();
    if let Some(named) = std::env::var_os("SSH_ASKPASS") {
        // The program that `SSH_ASKPASS` names is the one that is run, as ssh does; one that is not a twin of Cursio's (the test binary, which `connector_asking` names) leaves the twin beside this one to be run.
        let named = std::path::PathBuf::from(named);
        let twin = named.file_stem().is_some_and(|stem| stem.to_string_lossy().to_lowercase().starts_with("askpass"));
        let program = if twin { named } else { here.join("askpass.exe") };
        let done = std::process::Command::new(program).arg("Enter passphrase for key 'C:\\Users\\me\\.ssh\\id_ed25519': ").stdin(std::process::Stdio::null()).output();
        if let Ok(done) = done {
            if done.status.success() {
                answer = String::from_utf8_lossy(&done.stdout).trim_end().to_string();
            }
        }
    }
    if answer == "open sesame" {
        println!("READY_LINE");
        let mut rest = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut rest);
        0
    } else {
        eprintln!("me@devbox: Permission denied (publickey).");
        255
    }
}

fn main() {
    let me = std::env::current_exe().ok().and_then(|path| path.file_stem().map(|stem| stem.to_string_lossy().to_lowercase())).unwrap_or_default();
    std::process::exit(if me.starts_with("askpass") { askpass() } else { ssh() });
}
"##;

fn devbox() -> MachineConfig {
    MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// The two programs in `folder`: ssh, and the program that it runs for a question. `version` is what `ssh -V` says, where it is not what a current OpenSSH for Windows says.
fn stand_ins(folder: &Path, version: Option<&str>) -> (PathBuf, PathBuf) {
    let source = SOURCE.replace("READY_LINE", &crate::stdio::ready_line());
    let build = |file: &str| stage_windows::built(folder, file, "ask-through-the-window-on-windows", &source).expect("a compiler to build the stand-in ssh with");
    let (ssh, askpass) = (build("ssh.exe"), build("askpass.exe"));
    if let Some(version) = version {
        std::fs::write(folder.join("version.txt"), version).unwrap();
    }
    (ssh, askpass)
}

fn wait_until(what: &str, mut ready: impl FnMut() -> bool) {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    while !ready() {
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn ssh_puts_its_question_to_the_window_on_windows_and_the_answer_that_is_given_gets_it_in() {
    let place = Scratch::new("asked-on-windows");
    let (ssh, _askpass) = stand_ins(place.create(), None);
    let hub = Hub::new();
    let connect = connector_asking(&devbox(), &hub);
    let connected = std::thread::scope(|scope| {
        let attempt = scope.spawn(|| {
            let _program = program_in_test(ssh.to_str().unwrap());
            connect()
        });
        wait_until("ssh asks the window", || hub.is_asking("devbox") || attempt.is_finished());
        if attempt.is_finished() {
            panic!("ssh put no question to the window: {:?}", attempt.join().unwrap().err());
        }
        let open = hub.open();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].machine, "devbox");
        assert!(open[0].text.contains("passphrase"), "{}", open[0].text);
        hub.answer(open[0].id, Reply::Answer("open sesame".into()));
        attempt.join().unwrap()
    });
    let stream = connected.expect("the connection is made when the answer is the one that ssh wanted");
    // ssh was told to run the program of Cursio's own, whatever else it has, and that it may ask.
    let seen = std::fs::read_to_string(place.path().join("env.txt")).unwrap();
    let itself = std::env::current_exe().unwrap();
    assert!(seen.lines().any(|line| line == format!("SSH_ASKPASS={}", itself.display())), "{seen}");
    assert!(seen.lines().any(|line| line == "SSH_ASKPASS_REQUIRE=force"), "{seen}");
    assert!(seen.contains("CURSIO_ASKPASS set=yes") && seen.contains("CURSIO_ASKPASS_TICKET set=yes"), "{seen}");
    let args = std::fs::read_to_string(place.path().join("args.txt")).unwrap();
    assert!(args.lines().any(|arg| arg == "BatchMode=no") && !args.lines().any(|arg| arg == "BatchMode=yes"), "ssh may ask: {args}");
    assert!(hub.open().is_empty(), "an answered question is not open any more");
    drop(stream);
}

#[test]
fn a_question_that_the_person_refuses_ends_the_attempt_as_a_login_that_no_key_opens_on_windows() {
    let place = Scratch::new("refused-on-windows");
    let (ssh, askpass) = stand_ins(place.create(), None);
    let hub = Hub::new();
    let ticket = hub.ticket("devbox").unwrap();
    let through = Through { ticket: &ticket, askpass: &askpass, patience: Duration::from_secs(60) };
    let outcome = std::thread::scope(|scope| {
        let attempt = scope.spawn(|| connect_inner(ssh.to_str().unwrap(), &devbox(), crate::testkit::slack_for(Duration::from_secs(30)), Some(&through)));
        wait_until("ssh asks the window", || hub.is_asking("devbox") || attempt.is_finished());
        assert!(!attempt.is_finished(), "ssh put no question to the window");
        hub.answer(hub.open()[0].id, Reply::Refuse);
        attempt.join().unwrap()
    });
    let error = outcome.expect_err("no answer, no connection").to_string();
    // Mended: a Cancel was read as a login that no key opens; it is a question that was not answered now, said in our own words.
    assert!(error.contains(CANCELLED) && error.contains("me@devbox") && !error.contains("Permission denied"), "{error}");
    assert_eq!(needs_of(&error), Some(Needs::Unanswered));
    assert!(ticket.is_refused(), "the rest of the attempt is not asked");
}

#[test]
fn a_question_that_nobody_answers_ends_the_attempt_in_words_and_does_not_hold_it_for_ever_on_windows() {
    let place = Scratch::new("unanswered-on-windows");
    let (ssh, askpass) = stand_ins(place.create(), None);
    let hub = Hub::new();
    let ticket = hub.ticket("devbox").unwrap();
    let through = Through { ticket: &ticket, askpass: &askpass, patience: Duration::from_millis(400) };
    let error = connect_inner(ssh.to_str().unwrap(), &devbox(), Duration::from_secs(60), Some(&through)).expect_err("nobody answered").to_string();
    assert!(error.contains(UNANSWERED) && error.contains("me@devbox"), "{error}");
    // Mended: it was read as a login that is refused; it is the question that was not answered now. Either way it waits to be told to try again.
    assert_eq!(needs_of(&error), Some(Needs::Unanswered), "it waits to be told to try again, and does not ask again by itself");
    drop(ticket);
    wait_until("the question is withdrawn with its attempt", || hub.open().is_empty());
}

#[test]
fn an_attempt_that_is_not_given_a_way_to_ask_is_made_as_it_always_was_on_windows() {
    let place = Scratch::new("plain-on-windows");
    let (ssh, _askpass) = stand_ins(place.create(), None);
    let error = connect_inner(ssh.to_str().unwrap(), &devbox(), Duration::from_secs(30), None).expect_err("it asks and nobody is there").to_string();
    assert!(error.contains("Permission denied"), "{error}");
    let args = std::fs::read_to_string(place.path().join("args.txt")).unwrap();
    assert!(args.lines().any(|arg| arg == "BatchMode=yes") && !args.lines().any(|arg| arg == "BatchMode=no"), "{args}");
    let seen = std::fs::read_to_string(place.path().join("env.txt")).unwrap();
    assert!(seen.contains("CURSIO_ASKPASS set=no") && seen.contains("CURSIO_ASKPASS_TICKET set=no"), "a plain attempt is given nothing to ask through: {seen}");
}

#[test]
fn an_ssh_before_8_4_is_run_as_it_always_was_and_a_try_that_fails_says_why_nothing_was_asked() {
    let place = Scratch::new("old-ssh-on-windows");
    let (ssh, _askpass) = stand_ins(place.create(), Some("OpenSSH_for_Windows_7.7p2, LibreSSL 2.6.5"));
    let hub = Hub::new();
    let connect = connector_asking(&devbox(), &hub);
    let error = {
        let _program = program_in_test(ssh.to_str().unwrap());
        connect().expect_err("the old ssh asks nobody and the login is refused").to_string()
    };
    assert!(error.contains("Permission denied"), "what ssh said stays: {error}");
    assert!(error.contains("OpenSSH 7.7") && error.contains("8.4"), "and the words say why nothing was asked: {error}");
    assert!(hub.open().is_empty(), "no question was put to the window");
    let args = std::fs::read_to_string(place.path().join("args.txt")).unwrap();
    assert!(args.lines().any(|arg| arg == "BatchMode=yes"), "it was told to ask nothing: {args}");
}
