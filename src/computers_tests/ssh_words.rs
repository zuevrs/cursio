//! c6: what `remote::explain` makes of what a REAL ssh says. The tests that were there said to `explain` what their author thought ssh
//! prints (`ssh: Could not resolve hostname nope: Name or service not known`, and little else); the owner's real checks (`fix129`) showed
//! that the strings OpenSSH 9 really prints are others, and that a refused connection to a Mac was told "Is it on, and is the network up?"
//! with no word of Remote Login, the one switch that is usually off. Each row is one thing ssh says, written as OpenSSH 9.x prints it
//! (`LogLevel=ERROR` and `BatchMode=yes`, which is how Cursio runs it), and what a person must be able to read in what comes out.

use crate::remote::{explain, needs_of, Needs};

/// The Computer, as the config says where it is.
const HOST: &str = "me@devbox.example.com";

/// What is told to do about a file of ssh's that others can reach: `chmod 600` where a file has a mode, and where it has an access list (Windows) the command of that.
const MENDED_BY_MODE_OR_LIST: &str = if cfg!(windows) { "icacls FILE /inheritance:r" } else { "chmod 600" };
const KEY_MENDED_BY_MODE_OR_LIST: &str = if cfg!(windows) { "icacls FILE /inheritance:r" } else { "`chmod 600` it" };

struct Row {
    /// What ssh says, as it prints it.
    says: &'static str,
    /// What the explanation must have in it: the Computer, plain words, what to do (all of these, anywhere in it).
    contains: &'static [&'static str],
    /// What it must not have in it, besides the words that no explanation has (see `NEVER_SAID`).
    absent: &'static [&'static str],
    /// What the explanation must not begin with, besides `ssh:`, which none may.
    not_begin: &'static [&'static str],
    /// What a person has to see to, when it is one of those (a login, a key, Cursio): the rest are what waiting may mend.
    needs: Option<Needs>,
}

const fn row(says: &'static str, contains: &'static [&'static str]) -> Row {
    Row { says, contains, absent: &[], not_begin: &[], needs: None }
}

impl Row {
    const fn needing(self, needs: Needs) -> Row {
        Row { needs: Some(needs), ..self }
    }

    const fn without(self, absent: &'static [&'static str]) -> Row {
        Row { absent, ..self }
    }

    const fn not_beginning(self, not_begin: &'static [&'static str]) -> Row {
        Row { not_begin, ..self }
    }
}

/// What no explanation says, whatever ssh said: advice to turn off a check of ssh's, and the number of the system's error.
const NEVER_SAID: &[&str] = &["StrictHostKeyChecking", "UserKnownHostsFile", "(os error"];

const CHANGED_KEY: &str = "@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@
@    WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!     @
@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@@
IT IS POSSIBLE THAT SOMEONE IS DOING SOMETHING NASTY!
Someone could be eavesdropping on you right now (man-in-the-middle attack)!
It is also possible that a host key has just been changed.
The fingerprint for the ED25519 key sent by the remote host is
SHA256:0dX9oJ1mWc3Q4l9yWg2h7T5kZ8nPq1vXr6sUeYb3aIc.
Please contact your system administrator.
Add correct host key in /Users/me/.ssh/known_hosts to get rid of this message.
Offending ECDSA key in ~/.ssh/known_hosts:12
Host key for devbox.example.com has changed and you have requested strict checking.
Host key verification failed.";

const ROWS: &[Row] = &[
    // The login.
    row(
        "me@devbox.example.com: Permission denied (publickey).",
        &["Permission denied (publickey)", HOST, "ssh-copy-id", "ssh-add", "`Host` entry"],
    )
    .needing(Needs::Login),
    row("me@devbox.example.com: Permission denied (publickey,password).", &["(publickey,password)", HOST, "ssh-copy-id", "ssh-add"])
        .needing(Needs::Login),
    row(
        "me@devbox.example.com: Permission denied (publickey,gssapi-keyex,gssapi-with-mic,password,keyboard-interactive).",
        &["keyboard-interactive", HOST, "ssh-copy-id"],
    )
    .needing(Needs::Login),
    row(
        "Received disconnect from 10.0.0.7 port 22:2: Too many authentication failures\nDisconnected from 10.0.0.7 port 22",
        &["Too many authentication failures", HOST, "too many keys", "IdentitiesOnly", "ssh-add"],
    )
    .needing(Needs::Login),
    row(
        "Warning: Permanently added 'devbox.example.com' (ED25519) to the list of known hosts.\nme@devbox.example.com: Permission denied (publickey).",
        &["Permission denied (publickey)", "ssh-copy-id"],
    )
    .without(&["Permanently added"])
    .not_beginning(&["Warning:"])
    .needing(Needs::Login),
    // The key of the computer.
    row("Host key verification failed.", &["Host key verification failed.", HOST, "once", "say yes"]).needing(Needs::HostKey { changed: false }),
    // Only the end of what ssh says is shown (the last eight lines), which is where the line of the file and the verdict are.
    row(
        CHANGED_KEY,
        &["Offending ECDSA key in ~/.ssh/known_hosts:12", "Host key for devbox.example.com has changed", HOST, "ssh-keygen -R devbox.example.com", "find out first", "line 12 of ~/.ssh/known_hosts"],
    )
    .without(&["say yes"])
    .needing(Needs::HostKey { changed: true }),
    // The way to it.
    row(
        "ssh: connect to host devbox.example.com port 22: Connection refused",
        &["connect to host devbox.example.com port 22: Connection refused", HOST, "cannot be reached", "refused the connection", "Remote Login", "System Settings, General, Sharing"],
    ),
    row(
        "ssh: connect to host devbox.example.com port 22: Operation timed out",
        &["Operation timed out", HOST, "cannot be reached", "did not answer", "VPN"],
    ),
    row(
        "ssh: connect to host devbox.example.com port 22: Connection timed out",
        &["Connection timed out", HOST, "cannot be reached", "did not answer"],
    ),
    row(
        "ssh: connect to host devbox.example.com port 22: No route to host",
        &["No route to host", HOST, "cannot be reached", "no route to it"],
    ),
    row(
        "ssh: connect to host devbox.example.com port 22: Network is unreachable",
        &["Network is unreachable", HOST, "cannot be reached", "Connect to it"],
    ),
    row(
        "ssh: Could not resolve hostname devbox.example.com: nodename nor servname provided, or not known",
        &["Could not resolve hostname devbox.example.com", "The name devbox.example.com is not known", "~/.ssh/config"],
    ),
    row(
        "ssh: Could not resolve hostname devbox.example.com: Name or service not known",
        &["Could not resolve hostname devbox.example.com", "The name devbox.example.com is not known"],
    ),
    row(
        "ssh: Could not resolve hostname devbox.example.com: Temporary failure in name resolution",
        &["Temporary failure in name resolution", "The name devbox.example.com is not known"],
    ),
    row(
        "Connection timed out during banner exchange\nConnection to 10.0.0.7 port 22 timed out",
        &["banner exchange", HOST, "did not say hello in time"],
    ),
    // The door that shuts, and the connection that breaks.
    row("Connection closed by 10.0.0.7 port 22", &["Connection closed by 10.0.0.7 port 22", HOST, "closed the connection", "try again in a minute"]),
    row("Connection reset by 10.0.0.7 port 22", &["Connection reset by 10.0.0.7 port 22", HOST, "closed the connection"]),
    row(
        "kex_exchange_identification: read: Connection reset by peer\nConnection reset by 10.0.0.7 port 22",
        &["kex_exchange_identification", HOST, "closed the connection", "ssh -v me@devbox.example.com"],
    ),
    row(
        "kex_exchange_identification: Connection closed by remote host\nConnection closed by 10.0.0.7 port 22",
        &["kex_exchange_identification", HOST, "closed the connection"],
    ),
    row("client_loop: send disconnect: Broken pipe", &["Broken pipe", HOST, "broke while it was in use", "connects again by itself"]),
    row(
        "packet_write_wait: Connection to 10.0.0.7 port 22: Broken pipe",
        &["packet_write_wait", HOST, "broke while it was in use"],
    ),
    row("Timeout, server 10.0.0.7 not responding.", &["not responding", HOST, "broke while it was in use"]),
    // What is wrong with ssh's own settings and files.
    row(
        "/Users/me/.ssh/config: line 3: Bad configuration option: foo\n/Users/me/.ssh/config: terminating, 1 bad configuration options",
        &["Bad configuration option: foo", "terminating, 1 bad configuration options", HOST, "~/.ssh/config", "cannot read its own settings"],
    ),
    row(
        "Bad owner or permissions on /Users/me/.ssh/config",
        &["Bad owner or permissions on /Users/me/.ssh/config", HOST, MENDED_BY_MODE_OR_LIST],
    ),
    row(
        "no such identity: ~/.ssh/id_x: No such file or directory",
        &["no such identity: ~/.ssh/id_x", HOST, "IdentityFile", "is not there"],
    ),
    row(
        "Warning: Identity file ~/.ssh/id_x not accessible: No such file or directory.",
        &["Identity file ~/.ssh/id_x not accessible", HOST, "IdentityFile"],
    ),
    row(
        "Load key \"~/.ssh/id_x\": invalid format",
        &["Load key \"~/.ssh/id_x\": invalid format", HOST, "ssh-keygen", "without `.pub`"],
    ),
    row(
        "Load key \"/Users/me/.ssh/id_x\": Permission denied",
        &["Permission denied", HOST, KEY_MENDED_BY_MODE_OR_LIST],
    ),
    row(
        "Control socket connect(~/.ssh/cm-x): No such file or directory",
        &["Control socket connect(~/.ssh/cm-x)", HOST, "ControlPath"],
    ),
    row(
        "Unable to negotiate with 10.0.0.7 port 22: no matching host key type found. Their offer: ssh-rsa",
        &["no matching host key type found", HOST, "no algorithm in common"],
    ),
    // What ssh says of a login that went on.
    row(
        "Could not chdir to home directory /Users/x: Permission denied",
        &["Could not chdir to home directory /Users/x", HOST, "home folder cannot be entered", "owner or permissions"],
    )
    .without(&["ssh-copy-id"]),
    row("Warning: Permanently added 'devbox.example.com' (ED25519) to the list of known hosts.", &["me@devbox.example.com closed the connection without saying why"])
        .without(&["Permanently added", "known hosts"])
        .not_beginning(&["Warning:"]),
    // What a forward that ssh was told to open meets.
    row(
        "channel 0: open failed: connect failed: Connection refused",
        &["open failed", HOST, "forward that ssh was told to open", "ProxyJump"],
    )
    .without(&["Remote Login"]),
];

/// The paragraphs of an explanation: the first is what ssh said, the second (when there is one) is what to do.
fn paragraphs(text: &str) -> Vec<&str> {
    text.split("\n\n").collect()
}

#[test]
fn what_a_real_ssh_says_is_told_with_the_computer_in_plain_words_and_what_to_do() {
    for row in ROWS {
        let out = explain(row.says, HOST);
        let shown = format!("ssh said {:?}\nit is told as {out:?}", row.says);
        for word in row.contains {
            assert!(out.contains(word), "{word:?} is missing: {shown}");
        }
        for word in row.absent.iter().chain(NEVER_SAID) {
            assert!(!out.contains(word), "{word:?} must not be in it: {shown}");
        }
        // Nothing begins with the program's own `ssh:`, as a whole or as a paragraph, and no line of what ssh said is given it again.
        for begin in row.not_begin.iter().chain(&["ssh:"]) {
            assert!(!out.starts_with(begin), "it begins with {begin:?}: {shown}");
        }
        for part in paragraphs(&out) {
            assert!(!part.starts_with("ssh:"), "a paragraph begins with ssh's own prefix: {shown}");
        }
        assert!(out.lines().all(|line| !line.starts_with("ssh: ")), "a line keeps ssh's own prefix: {shown}");
        // The window and the command line read the same answer from what ssh said and from what is told of it.
        assert_eq!(needs_of(row.says), row.needs, "what ssh said: {shown}");
        assert_eq!(needs_of(&out), row.needs, "what is told of it: {shown}");
    }
}

#[test]
fn what_ssh_says_comes_first_and_what_to_do_is_a_paragraph_of_its_own() {
    for row in ROWS {
        let out = explain(row.says, HOST);
        let parts = paragraphs(&out);
        // Where there is advice, it is the last paragraph, and it names the Computer; what ssh said stays where the window shows it as the detail.
        if parts.len() > 1 {
            let advice = parts[parts.len() - 1];
            assert!(advice.contains("devbox.example.com"), "the advice names the computer: {out:?}");
            assert!(advice.ends_with('.') || advice.ends_with('?'), "the advice is a sentence: {out:?}");
        }
        assert!(!parts[0].trim().is_empty(), "{out:?}");
    }
}

#[test]
fn only_the_end_of_a_long_complaint_is_shown_and_ssh_s_own_prefix_is_taken_off_each_line() {
    let long: String = (0..12).map(|n| format!("ssh: line {n}\n")).collect();
    let out = explain(&long, HOST);
    assert!(out.starts_with("line 4\n"), "{out:?}");
    assert!(out.ends_with("line 11"), "{out:?}");
    assert_eq!(out.lines().count(), 8, "{out:?}");
}

#[test]
fn what_is_not_known_keeps_its_own_first_line_as_the_detail_and_nothing_is_made_up() {
    let said = "ssh: something that no table has: it is new\nand a second line";
    assert_eq!(explain(said, HOST), "something that no table has: it is new\nand a second line");
    // A word of the table in a place that is not the cause does not start advice: `timed out` in the name of a file is the file's.
    let out = explain("Load key \"/Users/me/.ssh/timed out key\": invalid format", HOST);
    assert!(out.contains("cannot be read"), "{out:?}");
    assert!(!out.contains("did not answer"), "{out:?}");
}

#[test]
fn a_refused_connection_to_a_mac_is_told_of_remote_login_and_a_refused_key_is_not() {
    let refused = explain("ssh: connect to host devbox.example.com port 22: Connection refused", HOST);
    assert!(refused.contains("Remote Login") && refused.contains("Sharing"), "{refused:?}");
    let key = explain("me@devbox.example.com: Permission denied (publickey).", HOST);
    assert!(!key.contains("Remote Login"), "{key:?}");
    assert!(key.contains("ssh-add") && key.contains("`Host` entry"), "{key:?}");
}

#[test]
fn a_computer_that_was_let_in_with_a_home_it_cannot_enter_is_not_taken_for_a_refused_login() {
    // `Permission denied` is the folder's. Before this the word alone made it a refused login, with a chip that said `Needs a login`.
    let said = "Could not chdir to home directory /Users/x: Permission denied";
    assert_eq!(needs_of(said), None);
    assert_eq!(needs_of(&format!("{said}\nme@devbox.example.com: Permission denied (publickey).")), Some(Needs::Login), "a real refusal beside it still is one");
    // A key file or a socket that ssh names, and that has `cursio` in its path, is not a missing Cursio either.
    assert_eq!(needs_of("no such identity: /Users/me/.cursio/key: No such file or directory"), None);
    assert_eq!(needs_of("Control socket connect(/Users/me/.cursio/cm-x): No such file or directory"), None);
}

#[test]
fn a_changed_key_names_the_line_to_take_out_when_ssh_names_it_and_never_says_to_turn_the_check_off() {
    let out = explain(CHANGED_KEY, HOST);
    assert!(out.contains("The old key is on line 12 of ~/.ssh/known_hosts."), "{out:?}");
    // Without the line that names the file, the advice is the same and says no place.
    let nameless = explain("@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nHost key verification failed.", HOST);
    assert!(nameless.contains("find out first") && !nameless.contains("The old key is on"), "{nameless:?}");
    // ssh's own line says `strict checking`; what is told on top of it never says to take that off.
    for text in [&out, &nameless] {
        let advice = paragraphs(text).pop().expect("a text has a paragraph");
        assert!(!advice.to_lowercase().contains("strict") && !advice.contains("known_hosts /dev/null"), "{advice:?}");
    }
}
