//! Tests only (fix102 s4): the way to another computer, read with a hostile eye. A computer is a line of the config (or a name that
//! ssh's own config has), and what is said to it is made of strings: a host that begins with a dash, a name nobody set up, a word
//! with a quote or a `$(...)` in it. No ssh is started here: what ssh would be given is read as a list of arguments, and what the
//! other computer would be told is run by `sh` on this one, with a stand-in for the program.

use crate::config::{Config, MachineConfig};
use crate::remote::{Executed, Ssh};
use crate::testkit::scratch::Scratch;
use std::io::{Read, Write};
use std::path::Path;
#[cfg(unix)]
use std::process::Command;

fn machine(host: &str) -> MachineConfig {
    MachineConfig { name: "devbox".to_string(), host: host.to_string(), command: None, ssh_args: Vec::new(), watch: false }
}

/// Hosts that ssh would read as options if they came before the end of the options.
const HOSTS: [&str; 5] = ["-oProxyCommand=touch /tmp/pwned", "-F/etc/passwd", "-J evil", "-Rlocalhost:1:2", "-W evil:1"];

/// Every list of arguments that Cursio gives to ssh for a computer: the login that carries the protocol, a command, a command of
/// git, and a forward.
fn every_list(host: &str) -> Vec<(&'static str, Vec<String>)> {
    let machine = machine(host);
    vec![
        ("the login", crate::remote::ssh_args(&machine)),
        ("a command", crate::remote::exec_args(&machine, &["git".to_string(), "--".to_string(), "-x".to_string()])),
        ("git", crate::remote::gitops_ssh_args(&machine, Path::new("/srv/p"), &["status".to_string()])),
        ("a forward", crate::forward::args(&machine, 4000, 4000)),
    ]
}

#[test]
fn a_host_that_looks_like_an_option_is_not_read_as_one_by_ssh_in_any_list_of_arguments() {
    for host in HOSTS {
        for (what, args) in every_list(host) {
            let fence = args.iter().position(|arg| arg == "--").unwrap_or_else(|| panic!("{what}: no `--` before the host: {args:?}"));
            assert_eq!(args.get(fence + 1).map(String::as_str), Some(host), "{what}: the host comes right after the fence: {args:?}");
            assert!(!args[..fence].iter().any(|arg| arg == host), "{what}: the host is among the options too: {args:?}");
        }
    }
    // And a place that begins with a dash is not offered or taken as one either.
    for host in HOSTS {
        assert!(!crate::remote::is_place(host), "{host}");
    }
}

/// The ssh that prints the settings of a computer (`-G`, which the page of the ssh agent runs for each of them) makes no connection, but it reads what it is given as ssh does:
/// a host that begins with a dash is an option of it (`-F` names the file of settings whose `Match exec` it runs) unless it comes after the fence.
#[test]
fn a_host_that_looks_like_an_option_is_not_read_as_one_by_the_ssh_that_prints_the_settings_of_a_computer() {
    for host in HOSTS {
        let args = crate::ssh_agent::settings_args(&machine(host));
        let fence = args.iter().position(|arg| arg == "--").unwrap_or_else(|| panic!("no `--` before the host: {args:?}"));
        assert_eq!(args.get(fence + 1).map(String::as_str), Some(host), "the host comes right after the fence: {args:?}");
        assert!(!args[..fence].iter().any(|arg| arg == host), "the host is among the options too: {args:?}");
    }
    // What the computer says of itself comes before the fence, as it does for the login, and the host has no blanks round it.
    let mut with_port = machine(" me@devbox ");
    with_port.ssh_args = vec!["-p".to_string(), "2222".to_string()];
    assert_eq!(crate::ssh_agent::settings_args(&with_port), ["-G", "-p", "2222", "--", "me@devbox"]);
}

#[test]
fn ssh_is_asked_for_a_login_that_asks_nothing_and_trusts_no_host_it_does_not_know() {
    for (what, args) in every_list("me@devbox") {
        let fence = args.iter().position(|arg| arg == "--").unwrap();
        let (mut options, mut flags) = (Vec::new(), Vec::new());
        let mut words = args[..fence].iter();
        while let Some(word) = words.next() {
            if word == "-o" {
                options.push(words.next().unwrap_or_else(|| panic!("{what}: a -o with no option: {args:?}")).as_str());
            } else {
                flags.push(word.as_str());
            }
        }
        assert!(options.contains(&"BatchMode=yes"), "{what}: it may ask nobody for a password or a yes: {options:?}");
        for option in &options {
            let key = option.split('=').next().unwrap_or("").to_ascii_lowercase();
            // What would turn the trust in a host off, hand a key on, or run something of its own on this Mac is the person's to put in
            // their own ssh config; Cursio never writes any of it.
            for never in [
                "stricthostkeychecking",
                "userknownhostsfile",
                "globalknownhostsfile",
                "proxycommand",
                "proxyjump",
                "forwardagent",
                "forwardx11",
                "forwardx11trusted",
                "permitlocalcommand",
                "localcommand",
                "identityfile",
                "checkhostip",
                "verifyhostkeydns",
                "updatehostkeys",
                "tunnel",
                "remoteforward",
                "dynamicforward",
            ] {
                assert_ne!(key, never, "{what}: {option}");
            }
            // Mended to the new fact (`remote::tests::remote_command`): `RemoteCommand=none` is no command of Cursio's. It takes away the one that the person's own ssh config would run on every
            // login (a tmux that it attaches), which ssh refuses to carry beside a command that is given on its line. Any other value would run something here, and is still a fault.
            if key == "remotecommand" {
                assert!(option.eq_ignore_ascii_case("RemoteCommand=none"), "{what}: {option}");
            }
        }
        for flag in flags {
            // The flags are the ones that say: no terminal, nothing to run, one forward to a port that is on this Mac alone.
            assert!(["-T", "-N", "-L"].contains(&flag) || flag.starts_with("127.0.0.1:"), "{what}: a flag that Cursio does not give: {flag}");
        }
    }
}

#[test]
fn a_name_that_is_not_in_the_config_is_not_a_computer() {
    let config = Config::parse("[[machine]]\nname = \"devbox\"\nhost = \"me@devbox\"\n").unwrap();
    for name in ["-oProxyCommand=touch x", "devbox; touch x", "me@devbox", "", " ", "dev*", "--machine", "devbox\n"] {
        // The one that has surrounding blanks is the same name; the rest are none.
        let found = crate::control::find_machine(&config, name);
        if name.trim() == "devbox" {
            assert!(found.is_ok(), "{name:?}");
        } else {
            assert!(found.is_err(), "{name:?} is a computer: {found:?}");
        }
    }
    assert!(crate::control::find_machine(&config, "DevBox").is_ok(), "names are not told apart by their case");
}

#[cfg(unix)]
#[test]
fn every_word_that_is_sent_to_the_other_computer_is_one_word_there_whatever_is_in_it() {
    let scratch = Scratch::new("remote-doors");
    let dir = scratch.create().to_path_buf();
    let pwned = dir.join("pwned");
    let there = pwned.display().to_string();
    let hostile: Vec<String> = vec![
        format!("$(touch {there})"),
        format!("`touch {there}`"),
        format!("'; touch {there} #"),
        format!("\"; touch {there} #"),
        format!("a\ntouch {there}\nb"),
        "a b".to_string(),
        "\\".to_string(),
        "".to_string(),
        "--".to_string(),
        "-n".to_string(),
        "*".to_string(),
        "~".to_string(),
        "it's".to_string(),
    ];
    // What the other computer is told to run is `sh -c '...'`, and the one thing that the config gives, the place of Cursio, is run as
    // it stands: here it is `printf`, which says each word it is given between brackets, one to a line.
    let line = crate::remote::remote_command_with(Some("printf '[%s]\\n'"), &hostile);
    let out = Command::new("sh")
        .arg("-c")
        .arg(&line)
        .env("HOME", &dir)
        .current_dir(&dir)
        .output()
        .expect("sh runs");
    assert!(out.status.success(), "{line}\n{}", String::from_utf8_lossy(&out.stderr));
    assert!(!pwned.exists(), "a word of the command ran something: {line}");
    let expected: String = hostile.iter().map(|word| format!("[{word}]\n")).collect();
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "each word is one word, as it was said");
    // `quote` is that, for a word alone, whatever the word is.
    for word in &hostile {
        let said = Command::new("sh").arg("-c").arg(format!("printf '%s' {}", crate::remote::quote(word))).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&said.stdout), *word);
    }
    assert!(!pwned.exists(), "a word that was quoted ran something");
}

#[cfg(unix)]
#[test]
fn the_program_that_is_started_is_given_exactly_the_list_with_the_host_after_the_fence() {
    let scratch = Scratch::new("remote-doors-ssh");
    let dir = scratch.create().to_path_buf();
    let record = dir.join("argv");
    // A stand-in for ssh: it keeps each argument it is given, ends with a NUL, and says nothing.
    let script = format!("#!/bin/sh\nfor a in \"$@\"; do printf '%s\\0' \"$a\"; done > '{}'\nexit 0\n", record.display());
    let program = crate::testkit::stage::executable(&dir.join("ssh"), script);
    let root = Path::new("/srv/p");
    let words = vec!["status".to_string()];
    for host in HOSTS {
        let _ = std::fs::remove_file(&record);
        let machine = machine(host);
        let _ = crate::remote::exec_gitops_with(program.to_str().unwrap(), &machine, root, &words);
        let bytes = std::fs::read(&record).unwrap_or_else(|error| panic!("the stand-in was not run for {host}: {error}"));
        let given: Vec<String> = bytes.split(|byte| *byte == 0).filter(|part| !part.is_empty()).map(|part| String::from_utf8_lossy(part).into_owned()).collect();
        assert_eq!(given, crate::remote::gitops_ssh_args(&machine, root, &words), "{host}");
        let fence = given.iter().position(|arg| arg == "--").expect("a fence");
        assert_eq!(given[fence + 1], host, "the host is the first word after the fence");
        assert!(given[..fence].iter().all(|arg| !arg.contains("ProxyCommand=touch") && !arg.starts_with("-F/") && !arg.starts_with("-J ")), "{given:?}");
    }
}

/// A far end that answers every question as if the file asked about were `path`, and says only what a far end that can be moved from says of itself besides.
struct Says(&'static str);

impl Ssh for Says {
    fn run(&self, _: &str) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: format!("file 5\nparent folder\npath {}\n{}", self.0, crate::testkit::transfer::FAR_FACTS), stderr: String::new() })
    }

    fn put(&self, _: &str, _: &mut dyn Read) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() })
    }

    fn get(&self, _: &str, _: &mut dyn Write) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() })
    }
}

#[test]
fn a_far_end_that_answers_with_another_name_than_the_one_asked_about_makes_no_plan_for_a_file_here() {
    let scratch = Scratch::new("remote-doors-fetch");
    let folder = scratch.create().to_path_buf();
    // The person asked for notes.txt; a far end that lies says the file is `.bash_profile`, and the plan would write that name here.
    for typed in ["notes.txt", "~/notes.txt", "sub/notes.txt", "/abs/notes.txt"] {
        let plan = crate::transfer::prepare_fetch(&Says("/home/me/.bash_profile"), "me@devbox", typed, &folder);
        assert!(plan.is_err(), "{typed}: a plan was made for a name that was not asked for: {plan:?}");
        let plan = crate::transfer::prepare_fetch(&Says("/home/me/notes.txt\u{202e}gpj.exe"), "me@devbox", typed, &folder);
        assert!(plan.is_err(), "{typed}: a plan was made for another name: {plan:?}");
    }
    // The far end that is honest only puts the home folder in front of what was typed: the last name is the same.
    for (typed, answer) in [("notes.txt", "/home/me/notes.txt"), ("~/notes.txt", "/home/me/notes.txt"), ("sub/notes.txt", "/home/me/sub/notes.txt"), ("/abs/notes.txt", "/abs/notes.txt")] {
        let plan = crate::transfer::prepare_fetch(&Says(answer), "me@devbox", typed, &folder).unwrap_or_else(|why| panic!("{typed}: {why}"));
        assert_eq!(plan.to, folder.join("notes.txt").to_string_lossy());
    }
}
