//! What the page of the computers says of the agent that ssh is given (`ssh_agent.rs` is what the choice does): whether the socket that a person typed for a custom agent is there. It is asked of the file
//! system while the person types, which costs one look at one path.
//! What the agent answers when it is asked which keys it holds (`ssh-add -l`) is asked of a program, which waits for it, so the page asks it off the window's thread; a test never starts one and is told what it says.
//! Whether the ssh configuration names an agent of its own for a computer (`ssh -G`) is asked the same way: ssh follows that one there and not the choice.

use super::expand;
use std::path::{Path, PathBuf};
// Only the window and the tests of a Unix start a program and wait for it; a test of another system is told what the agent says (`say_in_test`).
#[cfg(any(not(any(test, test_support)), unix))]
use std::time::{Duration, Instant};

/// What is at the place that a person typed for the socket of an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Nothing is typed yet.
    Blank,
    /// There is no such file.
    Nothing,
    /// There is a file, and it is not a socket.
    NotASocket,
    /// A socket, which is what an agent listens on.
    Socket,
}

/// What is at `typed`, looking through a link, as ssh would.
pub fn place_of(typed: &str) -> Place {
    let path = expand(typed);
    if path.is_empty() {
        return Place::Blank;
    }
    match std::fs::metadata(&path) {
        Err(_) => Place::Nothing,
        Ok(meta) if is_socket(&path, &meta) => Place::Socket,
        Ok(_) => Place::NotASocket,
    }
}

#[cfg(unix)]
fn is_socket(_: &str, meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::FileTypeExt as _;
    meta.file_type().is_socket()
}

/// What an agent listens on, as a Windows has it: a named pipe (the ssh agent of Windows is one), which has no file but a place of its own among the system's names (`names_a_pipe`), or a Unix
/// socket, which is a file of no bytes that is a reparse point (`is_a_socket_file`). A file of any other kind, and a folder, is neither.
#[cfg(windows)]
fn is_socket(path: &str, meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    names_a_pipe(path) || is_a_socket_file(meta.file_attributes(), meta.len(), meta.is_dir())
}

/// Whether `path` is a name in the place where Windows keeps its named pipes, `\\.\pipe\NAME` (or `\\?\pipe\NAME`; the system reads `/` for `\` and a name in any case). A file is never there,
/// so the name says what it is, whatever the system answers of it; the place itself (`\\.\pipe\`, no name after it) is no pipe.
#[cfg(any(windows, any(test, test_support)))]
fn names_a_pipe(path: &str) -> bool {
    let path = path.replace('/', "\\").to_ascii_lowercase();
    ["\\\\.\\pipe\\", "\\\\?\\pipe\\"].iter().any(|front| path.strip_prefix(front).is_some_and(|name| !name.is_empty()))
}

/// Whether what the system says of a file is what a Unix socket is on Windows: a file of no bytes that is a reparse point (`FILE_ATTRIBUTE_REPARSE_POINT`, 0x400). Measured with a socket that
/// `bind` made: no bytes and the attributes 0x420, where a plain file has 0x20 and a pipe 0x80. A file in the cloud that is not on the disk is a reparse point too, but it has its size.
#[cfg(any(windows, any(test, test_support)))]
fn is_a_socket_file(attributes: u32, len: u64, folder: bool) -> bool {
    const REPARSE_POINT: u32 = 0x400;
    !folder && len == 0 && attributes & REPARSE_POINT != 0
}

/// What an agent said when it was asked which keys it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Answered with this many keys.
    Keys(usize),
    /// Answered, with none.
    NoKeys,
    /// Did not answer: it is not running, or its socket is not there.
    NotRunning,
}

/// What `ssh-add -l` meant: it ends with 0 and a line for each key, with 1 and a line that says there are none, and with 2 when it could not talk to an agent; a program that is missing, or
/// that was ended, or that said nothing in time, is the same as that: nothing answered.
pub fn standing_from(code: Option<i32>, said: &str) -> Standing {
    match code {
        Some(0) => match said.lines().filter(|line| !line.trim().is_empty()).count() {
            0 => Standing::NoKeys,
            keys => Standing::Keys(keys),
        },
        Some(1) => Standing::NoKeys,
        _ => Standing::NotRunning,
    }
}

/// Asks the agent that an ssh of Cursio would be given for this choice (`super::socket_for`) which keys it holds. It waits for a program, so it is for a thread that is not the window's.
pub fn check_choice(choice: super::Choice, custom: &str, mac: Option<&str>) -> Standing {
    check(super::socket_for(choice, custom, mac).as_deref())
}

/// Asks the agent at `socket` (the one that the environment names, for none) which keys it holds.
fn check(socket: Option<&str>) -> Standing {
    #[cfg(any(test, test_support))]
    {
        let _ = socket;
        ASKED_IN_TEST.with(|said| said.borrow().as_ref().map(|said| said.0.clone())).unwrap_or(Standing::NotRunning)
    }
    #[cfg(not(any(test, test_support)))]
    {
        let program = if cfg!(target_os = "macos") { std::path::PathBuf::from("/usr/bin/ssh-add") } else { crate::agents::on_path("ssh-add") };
        let mut command = crate::os_exec::command(program);
        command.arg("-l");
        if let Some(socket) = socket {
            command.env("SSH_AUTH_SOCK", socket);
        }
        // An agent that has nothing to say in four seconds is not going to.
        run_for(command, Duration::from_secs(4)).map_or(Standing::NotRunning, |(code, said)| standing_from(code, &said))
    }
}

/// Runs `command` with no input and no error output, and says how it ended and what it wrote, or none where it could not be started or did not end within `patience` (it is ended then).
#[cfg(any(not(any(test, test_support)), unix))]
fn run_for(mut command: std::process::Command, patience: Duration) -> Option<(Option<i32>, String)> {
    use std::io::Read as _;
    use std::process::Stdio;
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    // What it writes is read as it comes, so that a long answer cannot fill the pipe and keep the program from ending.
    let out = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(out) = out {
            let _ = out.take(1 << 20).read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some((status.code(), reader.join().unwrap_or_default())),
            Ok(None) if started.elapsed() < patience => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// The socket that `ssh -G` is run with: nothing listens there, and the name says that it is only a probe.
const PROBE: &str = "/cursio-agent-probe/agent.sock";

/// Whether what `ssh -G HOST` printed (the settings ssh would use for the host, read from its configuration with no connection made) names an agent of its own: the line `identityagent`
/// with a value that is not the environment's. No line at all is no `IdentityAgent`; `SSH_AUTH_SOCK` and `$SSH_AUTH_SOCK` say the environment, which an older ssh prints as what it holds
/// (the probe) and a newer one as those words; a path, `none` and the name of another variable are an agent that the choice does not reach.
pub fn names_an_agent(printed: &str) -> bool {
    printed.lines().any(|line| {
        let mut words = line.split_whitespace();
        words.next().is_some_and(|key| key.eq_ignore_ascii_case("identityagent"))
            && words.next().is_some_and(|value| !matches!(value, PROBE | "SSH_AUTH_SOCK" | "$SSH_AUTH_SOCK"))
    })
}

/// The computers (by name) for which the ssh configuration names an agent. It starts an ssh for each, so it is for a thread that is not the window's.
pub fn computers_with_an_agent(computers: &[crate::config::MachineConfig]) -> Vec<String> {
    #[cfg(any(test, test_support))]
    {
        let _ = computers;
        ASKED_IN_TEST.with(|said| said.borrow().as_ref().map(|said| said.1.clone())).unwrap_or_default()
    }
    #[cfg(not(any(test, test_support)))]
    {
        let program = crate::remote::program();
        computers
            .iter()
            .filter(|machine| {
                let mut command = crate::os_exec::command(&program);
                command.args(super::settings_args(machine)).env("SSH_AUTH_SOCK", PROBE);
                run_for(command, Duration::from_secs(5)).is_some_and(|(code, printed)| code == Some(0) && names_an_agent(&printed))
            })
            .map(|machine| machine.name.trim().to_string())
            .collect()
    }
}

/// The file of ssh that a person edits to say how each computer is reached.
pub fn config_file() -> PathBuf {
    crate::os_paths::below(&crate::os_paths::home_dir(), ".ssh/config")
}

/// Opens that file as text in the editor of the machine, making it (empty, as ssh wants a private file) where there is none yet, so that there is something to write in.
pub fn open_config() -> std::io::Result<()> {
    let path = config_file();
    #[cfg(any(test, test_support))]
    {
        let _ = path;
        OPENED_IN_TEST.with(|opened| opened.set(opened.get() + 1));
        Ok(())
    }
    #[cfg(not(any(test, test_support)))]
    {
        make_private_file(&path)?;
        crate::config::open_text(&path)
    }
}

/// Makes `path` where it is not (and its folder, which ssh also wants private), empty, and leaves it alone where it is.
fn make_private_file(path: &Path) -> std::io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    if let Some(folder) = path.parent().filter(|folder| !folder.exists()) {
        std::fs::create_dir_all(folder)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    match options.open(path) {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

/// How many times a test asked for the file to be opened: a test never opens the person's file or starts an editor.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub fn opened_in_test() -> usize {
    OPENED_IN_TEST.with(|opened| opened.get())
}

#[cfg(any(test, test_support))]
thread_local! {
    static ASKED_IN_TEST: std::cell::RefCell<Option<(Standing, Vec<String>)>> = const { std::cell::RefCell::new(None) };
    static OPENED_IN_TEST: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Makes the questions say this on the thread of the test: how the agent answers, and for which computers the ssh configuration names an agent.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub fn say_in_test(standing: Standing, named: &[&str]) {
    ASKED_IN_TEST.with(|said| *said.borrow_mut() = Some((standing, named.iter().map(|name| name.to_string()).collect())));
}

/// Whether the test said something: the page asks nothing of a program in a test that did not.
#[cfg(any(test, test_support))]
pub fn is_said_in_test() -> bool {
    ASKED_IN_TEST.with(|said| said.borrow().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_at_the_typed_place_is_told_as_ssh_would_find_it() {
        let folder = std::env::temp_dir().join(format!("cursio-agent-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let plain = folder.join("plain.txt");
        std::fs::write(&plain, "x").expect("a file");
        assert_eq!(place_of(""), Place::Blank);
        assert_eq!(place_of("   "), Place::Blank);
        assert_eq!(place_of(&folder.join("nothing.sock").display().to_string()), Place::Nothing);
        assert_eq!(place_of(&plain.display().to_string()), Place::NotASocket);
        assert_eq!(place_of(&folder.display().to_string()), Place::NotASocket, "a folder is no socket either");
        #[cfg(unix)]
        {
            let socket = folder.join("a.sock");
            let _listener = std::os::unix::net::UnixListener::bind(&socket).expect("a socket");
            assert_eq!(place_of(&socket.display().to_string()), Place::Socket);
            assert_eq!(place_of(&format!("  {}  ", socket.display())), Place::Socket, "the spaces round a typed path are not part of it");
            let link = folder.join("l.sock");
            std::os::unix::fs::symlink(&socket, &link).expect("a link");
            assert_eq!(place_of(&link.display().to_string()), Place::Socket, "a link to the socket is the socket, as ssh follows it");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn what_ssh_add_ended_with_is_what_the_agent_held() {
        let two = "256 SHA256:aaa me@mac (ED25519)\n3072 SHA256:bbb key (RSA)\n";
        assert_eq!(standing_from(Some(0), two), Standing::Keys(2));
        assert_eq!(standing_from(Some(0), "256 SHA256:aaa me@mac (ED25519)\n"), Standing::Keys(1));
        assert_eq!(standing_from(Some(0), "\n\n"), Standing::NoKeys, "an answer with no key in it holds none");
        assert_eq!(standing_from(Some(1), "The agent has no identities.\n"), Standing::NoKeys);
        assert_eq!(standing_from(Some(2), "Could not open a connection to your authentication agent.\n"), Standing::NotRunning);
        assert_eq!(standing_from(None, ""), Standing::NotRunning, "a program that was ended said nothing");
        assert_eq!(standing_from(Some(127), ""), Standing::NotRunning);
    }

    /// The program is run as ssh-add is: what it ends with is read, the socket it is given is the one in its environment, and one that does not end in time is ended.
    #[cfg(unix)]
    #[test]
    fn a_program_that_answers_is_read_and_one_that_is_silent_is_ended_at_its_time() {
        use crate::testkit::computers::Stand;
        let stand = Stand::new("cursio-agent-ask");
        // A stand-in is run with the one word `-l`, and the first run of each is paid before the clock of the test starts.
        let two = stand.ssh_looked_at("two", "echo '256 SHA256:aaa me (ED25519)'; echo '3072 SHA256:bbb key (RSA)'");
        let none = stand.ssh_looked_at("none", "echo 'The agent has no identities.'; exit 1");
        let down = stand.ssh_looked_at("down", "echo 'Could not open a connection to your authentication agent.' >&2; exit 2");
        let given = stand.ssh_looked_at("given", "[ \"$SSH_AUTH_SOCK\" = /given/agent.sock ] || exit 2\necho '256 SHA256:aaa me (ED25519)'");
        let silent = stand.ssh_looked_at("silent", "exec sleep 30");
        let ask = |program: &str, socket: Option<&str>, patience: Duration| {
            let mut command = crate::os_exec::command(program);
            command.arg("-l");
            if let Some(socket) = socket {
                command.env("SSH_AUTH_SOCK", socket);
            }
            run_for(command, patience).map_or(Standing::NotRunning, |(code, said)| standing_from(code, &said))
        };
        let plenty = Duration::from_secs(30);
        assert_eq!(ask(&two, None, plenty), Standing::Keys(2));
        assert_eq!(ask(&none, None, plenty), Standing::NoKeys);
        assert_eq!(ask(&down, None, plenty), Standing::NotRunning);
        assert_eq!(ask(&given, Some("/given/agent.sock"), plenty), Standing::Keys(1), "the socket is given in the environment of the program");
        assert_eq!(ask(&given, Some("/other/agent.sock"), plenty), Standing::NotRunning);
        let started = Instant::now();
        assert_eq!(ask(&silent, None, Duration::from_millis(300)), Standing::NotRunning);
        // The bound tells the call that was ended at its 300 ms from one that ran to the end of the stand-in's `sleep 30`: it is stretched for a slow machine, and never up to thirty seconds.
        assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "a program that says nothing is ended at its time, not left to its own end: {:?}", started.elapsed());
        assert_eq!(ask("/no/such/program", None, plenty), Standing::NotRunning, "a program that is not there answers nothing");
    }

    #[test]
    fn the_configuration_names_an_agent_when_the_line_is_there_and_is_not_the_environment() {
        assert!(names_an_agent("user me\nhostname h\nidentityagent /Users/me/.1password/agent.sock\nport 22\n"));
        assert!(names_an_agent("IdentityAgent none\n"), "`none` is the configuration's own word about the agent, and ssh follows it");
        assert!(names_an_agent("identityagent $OTHER_AGENT\n"), "the name of another variable is an agent that the choice does not reach");
        assert!(!names_an_agent("identityagent SSH_AUTH_SOCK\n"), "the environment, as a newer ssh prints it: which the choice gives");
        assert!(!names_an_agent("identityagent $SSH_AUTH_SOCK\n"));
        assert!(!names_an_agent(&format!("user me\nidentityagent {PROBE}\n")), "the environment, as an older ssh prints what it holds");
        assert!(!names_an_agent("user me\nhostname h\nidentitiesonly no\nport 22\n"), "no line, no agent of its own");
        assert!(!names_an_agent(""));
    }

    #[test]
    fn the_file_of_ssh_is_made_private_where_there_is_none_and_left_alone_where_there_is() {
        let home = std::env::temp_dir().join(format!("cursio-ssh-config-make-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let path = home.join(".ssh/config");
        make_private_file(&path).expect("made");
        assert!(path.is_file() && std::fs::read(&path).expect("read").is_empty());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(&path).expect("file").permissions().mode() & 0o777, 0o600, "ssh refuses a configuration that others can write");
            assert_eq!(std::fs::metadata(path.parent().expect("folder")).expect("folder").permissions().mode() & 0o777, 0o700);
        }
        std::fs::write(&path, "Host a\n  HostName b\n").expect("write");
        make_private_file(&path).expect("again");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "Host a\n  HostName b\n", "what a person wrote is not touched");
        let _ = std::fs::remove_dir_all(&home);
    }
}

// What a file, a named pipe and a Unix socket are for the line under the field: the places of a Unix and the ones of a Windows.
#[cfg(test)]
#[path = "page_place_tests.rs"]
mod page_place_tests;
