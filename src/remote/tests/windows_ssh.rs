//! The ssh that a window on Windows runs is `ssh.exe`, the OpenSSH of Windows, and what `remote.rs` says of it was looked at on a laptop with
//! `ssh -V` and `ssh -G` before it was written (OpenSSH_for_Windows_9.5p2; both only read, and no connection was made). A test here never
//! makes a connection either: it says what command line is built, and, where there is an `ssh.exe`, what `ssh -G` makes of that line.

use super::*;

fn devbox() -> MachineConfig {
    MachineConfig { name: "devbox".into(), host: "devbox".into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// What `ssh -G` prints for `args` over the config file `config`, a line each, as ssh writes it (the names of the settings in lower case).
/// `-G` only reads the settings and prints what they come to; it ends at once, but waits for its input when it is given a pipe and no `-T`
/// (six runs of it timed out when it was looked at), so its input is nothing, the arguments of Cursio say `-T`, and the time it has is bounded.
#[cfg(windows)]
fn said_by_ssh_g(ssh: &Path, config: &Path, args: &[String]) -> Vec<String> {
    let mut child = Command::new(ssh)
        .arg("-F")
        .arg(config)
        .arg("-G")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = child.stdout.take().unwrap();
    let reading = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut out, &mut text);
        text
    });
    let began = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if began.elapsed() > crate::testkit::slack_for(Duration::from_secs(30)) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ssh -G did not end for {args:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut err = String::new();
    if let Some(mut stderr) = child.stderr.take() {
        let _ = std::io::Read::read_to_string(&mut stderr, &mut err);
    }
    assert!(status.success(), "ssh -G ended with {status}: {err}");
    reading.join().unwrap().lines().map(str::to_string).collect()
}

/// The lines of what `ssh -G` said that are about the settings that a test is about (it says some eighty), in order of the words, which
/// is not the order that ssh says them in: that is its own, and another version may have another.
#[cfg(windows)]
fn about<'a>(said: &'a [String], names: &[&str]) -> Vec<&'a str> {
    let mut lines: Vec<&str> =
        said.iter().map(String::as_str).filter(|line| names.iter().any(|name| line.split(' ').next() == Some(name))).collect();
    lines.sort_unstable();
    lines
}

#[test]
fn the_ssh_of_windows_is_given_two_options_more_than_the_others_and_a_computer_can_say_otherwise() {
    let mut machine = devbox();
    let others = ssh_args_for(&machine, "run".into(), false);
    let windows = ssh_args_for(&machine, "run".into(), true);
    // The others have the line that they always had (no word of sharing a connection), and Windows has the same with the two options before `-T`.
    assert!(!others.iter().any(|arg| arg.starts_with("Control")), "{others:?}");
    let at = others.iter().position(|arg| arg == "-T").unwrap();
    let mut with = others.clone();
    with.splice(at..at, ["-o", "ControlMaster=no", "-o", "ControlPath=none"].map(String::from));
    assert_eq!(windows, with);
    // What the Computer says for itself comes first, and ssh keeps the first of an option that is given twice.
    machine.ssh_args = vec!["-o".into(), "ControlMaster=auto".into()];
    let own = ssh_args_for(&machine, "run".into(), true);
    assert_eq!(&own[..2], ["-o", "ControlMaster=auto"]);
    assert!(own.iter().position(|arg| arg == "ControlMaster=auto") < own.iter().position(|arg| arg == "ControlMaster=no"));
}

#[test]
fn a_refused_login_is_told_as_it_always_was_and_for_windows_with_what_windows_has_not_added() {
    let others = login_hint("devbox", false);
    assert!(others.contains("ssh-copy-id") && others.contains("ssh-add") && others.contains("IdentityFile"), "{others}");
    assert!(!others.contains("authorized_keys") && !others.contains("ssh-agent"), "{others}");
    let windows = login_hint("devbox", true);
    assert!(windows.starts_with(&others), "what is said everywhere comes first: {windows}");
    for word in ["authorized_keys", "ssh-keygen -t ed25519", "Set-Service ssh-agent", "Start-Service ssh-agent", "DOMAIN\\name"] {
        assert!(windows.contains(word), "{word}: {windows}");
    }
    // Mended to the new fact: the questions of ssh are put to the window on Windows too (`ssh_ask`), so the words no longer say that Cursio never asks for a passphrase.
    assert!(!windows.contains("never asks") && windows.contains("window of Cursio"), "{windows}");
    // With the user in front of the name, the account is not what ssh signs in as.
    assert!(!login_hint("me@devbox", true).contains("DOMAIN"));
}

#[cfg(windows)]
#[test]
fn the_ssh_of_windows_is_told_to_share_no_connection_and_to_ask_for_nothing() {
    let args = ssh_args(&devbox());
    for option in ["ControlMaster=no", "ControlPath=none", "BatchMode=yes"] {
        assert!(args.windows(2).any(|pair| pair == ["-o", option]), "{option}: {args:?}");
    }
}

#[cfg(windows)]
#[test]
fn the_ssh_of_windows_does_what_the_line_of_cursio_says_over_a_config_made_on_a_mac() {
    let ssh = crate::agents::on_path("ssh");
    if !ssh.is_file() {
        eprintln!("skipped: there is no ssh on the PATH of this PC");
        return;
    }
    let scratch = crate::testkit::scratch::Scratch::new("ssh-g");
    let config = scratch.create().join("config");
    // What a person copies from a Mac, saved by Notepad (a mark in front, and a CR before every line end).
    std::fs::write(
        &config,
        "\u{feff}Host devbox\r\n  HostName devbox.example.test\r\n  ControlMaster auto\r\n  ControlPath ~/.ssh/cm-%r@%h:%p\r\n  ControlPersist 10m\r\n",
    )
    .unwrap();
    // The file is read, and without a word to the contrary a connection of Cursio would be shared (the reason for what Cursio says).
    let bare = said_by_ssh_g(&ssh, &config, &["-T".to_string(), "--".to_string(), "devbox".to_string()]);
    assert_eq!(about(&bare, &["hostname", "controlmaster"]), ["controlmaster auto", "hostname devbox.example.test"], "{bare:?}");
    // What Cursio says comes to this: none shared, and so no file to share by; nothing asked for; a connection that does not wait long for
    // a computer that is not there, and notices one that went; and no terminal.
    let ours = said_by_ssh_g(&ssh, &config, &ssh_args(&devbox()));
    let settings = ["hostname", "controlmaster", "controlpath", "batchmode", "connecttimeout", "serveraliveinterval", "serveralivecountmax", "loglevel", "requesttty"];
    assert_eq!(
        about(&ours, &settings),
        [
            "batchmode yes",
            "connecttimeout 10",
            "controlmaster false",
            "hostname devbox.example.test",
            "loglevel ERROR",
            "requesttty false",
            "serveralivecountmax 3",
            "serveraliveinterval 15",
        ],
        "ssh -G says no controlpath when it is told none"
    );
    // What a person says for the Computer comes first on the line, and ssh keeps the first of an option that is given twice.
    let mut said_so = devbox();
    said_so.ssh_args = vec!["-o".into(), "ControlMaster=auto".into()];
    let theirs = said_by_ssh_g(&ssh, &config, &ssh_args(&said_so));
    assert_eq!(about(&theirs, &["controlmaster"]), ["controlmaster auto"], "{theirs:?}");
}

#[cfg(windows)]
#[test]
fn a_refused_login_is_told_in_the_words_of_windows_where_windows_is_not_the_other_systems() {
    let hint = Needs::Login.hint("devbox");
    // ssh of Windows has no `ssh-copy-id`; its agent is a service that is off; it signs in as the Windows account.
    assert!(hint.contains("authorized_keys") && hint.contains("Set-Service ssh-agent") && hint.contains("DOMAIN\\name"), "{hint}");
    // A name that has the user in front of it is signed in as that user, and nothing is said of the account.
    assert!(!Needs::Login.hint("me@devbox").contains("DOMAIN\\name"));
}

/// An `ssh` that is a file of text, which Windows will not run (error 193; 216 for the name of a program of another kind of machine), is answered in the system's own sentence with `%1` where the name of
/// the program goes, and every door that runs the ssh of a computer says why it was not run in the line that it always had (`cannot run PROGRAM: WHY`), with the name in that place and no number (b2721). No
/// ssh is run, and no connection is made.
#[cfg(windows)]
#[test]
fn an_ssh_that_is_no_program_is_told_by_every_door_that_runs_it_with_its_name_and_no_template_of_the_system() {
    let scratch = crate::testkit::scratch::Scratch::new("ssh-no-program");
    let file = scratch.create().join("ssh.exe");
    std::fs::write(&file, "this is text and no program").unwrap();
    let ssh = file.to_string_lossy().into_owned();
    let machine = devbox();
    let said = "a file of text was run";
    let told = [
        ("a script run there", run_there_bytes(&ssh, &machine, "true", 1024).expect_err(said)),
        ("Cursio run there", exec_with(&ssh, &machine, &[], false).expect_err(said).to_string()),
        ("the disk of a computer", dial_far_with(&ssh, &machine).err().expect(said).to_string()),
        ("the connection", connect_with(&ssh, &machine, Duration::from_secs(5)).expect_err(said).to_string()),
        ("a script run there, by the line that keeps its ssh", Over { program: ssh.clone(), machine: machine.clone() }.start("true", false).expect_err(said)),
    ];
    let mut wrong = Vec::new();
    for (door, words) in told {
        if !words.starts_with(&format!("cannot run {ssh}: ")) || words.contains("%1") || words.contains("os error") {
            wrong.push(format!("{door}: {words}"));
        }
    }
    assert!(wrong.is_empty(), "what the system says of a file that is no program, with the name of the file in its place and no number:\n{}", wrong.join("\n"));
}
