use super::*;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

// ---- the world -------------------------------------------------------------------------------

/// The agent, for what ends this to end it too.
pub(super) static AGENT: AtomicI32 = AtomicI32::new(0);
/// The program of a sign-in that is run at the terminal, while one is: it is of the group of this program, so it is
/// told alone.
static LOGIN: AtomicI32 = AtomicI32::new(0);
/// Whether the keys are lent to a sign-in that is run at the terminal, and whether the thread that reads them has let
/// go of them: what the person types then is the sign-in's.
static KEYS_LENT: AtomicBool = AtomicBool::new(false);
static KEYS_FREE: AtomicBool = AtomicBool::new(false);

pub(super) extern "C" fn ended_by(signal: libc::c_int) {
    ttyio::restore_now();
    let agent = AGENT.load(Ordering::Relaxed);
    if agent > 0 {
        // SAFETY: kill, nanosleep and _exit are async-signal-safe. The agent has a
        // group of its own, which is all of what it started.
        unsafe {
            libc::kill(-agent, libc::SIGTERM);
            // What does not end by it is killed a moment later, as the end of a chat does: the group is the agent's, and
            // nothing else is going to end it when this is gone (a lister that a window gave up on is ended by this alone).
            let tick = libc::timespec { tv_sec: 0, tv_nsec: 10_000_000 };
            let mut left = true;
            for _ in 0..100 {
                left = libc::kill(-agent, 0) == 0;
                if !left {
                    break;
                }
                libc::nanosleep(&tick, std::ptr::null_mut());
            }
            if left {
                libc::kill(-agent, libc::SIGKILL);
            }
        }
    }
    let login = LOGIN.load(Ordering::Relaxed);
    if login > 0 {
        // SAFETY: as above.
        unsafe {
            libc::kill(login, libc::SIGTERM);
        }
    }
    // SAFETY: as above.
    unsafe { libc::_exit(128 + signal) };
}

/// What a signal that the terminal sends to the sign-in (Ctrl-C, there) is met with here, for as long as one runs: nothing.
/// It is not for this program, and it is not left ignored, for a program that is run would be left ignoring it too.
extern "C" fn left_to_the_login(_: libc::c_int) {}

fn keys_in(tx: mpsc::Sender<Ev>) {
    let mut decoder = Decoder::default();
    let mut buffer = [0_u8; 4096];
    loop {
        // Lent to a sign-in, the keys are not read: not one of them is this program's.
        if KEYS_LENT.load(Ordering::Acquire) {
            KEYS_FREE.store(true, Ordering::Release);
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        if KEYS_FREE.swap(false, Ordering::AcqRel) {
            // What was half a key then is nothing now.
            decoder = Decoder::default();
        }
        // A key that is half there is waited for a moment, and is then what
        // it was: Escape, alone. Where none is, it is looked again whether the keys are lent.
        let wait = if decoder.waiting() { 40 } else { 100 };
        let mut watch = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
        // SAFETY: polls and reads a descriptor into a buffer of our own.
        let ready = unsafe { libc::poll(&mut watch, 1, wait) };
        if ready == 0 {
            for key in decoder.quiet() {
                let _ = tx.send(Ev::Key(key));
            }
            continue;
        }
        if ready < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            break;
        }
        let got = unsafe { libc::read(0, buffer.as_mut_ptr().cast(), buffer.len()) };
        if got <= 0 {
            break;
        }
        for key in decoder.feed(&buffer[..got as usize]) {
            if tx.send(Ev::Key(key)).is_err() {
                return;
            }
        }
    }
    let _ = tx.send(Ev::InputEnd);
}

fn lines_in(tx: mpsc::Sender<Ev>) {
    for line in BufReader::new(std::io::stdin()).lines() {
        let Ok(line) = line else { break };
        if tx.send(Ev::Said(line)).is_err() {
            return;
        }
    }
    let _ = tx.send(Ev::InputEnd);
}

/// What the environment of an agent is given besides what it inherits, by the program that is run (by its name, not by where it
/// is). OpenCode is told that a client speaks to it over ACP, and that it has no question tool: ACP cannot answer one, and the
/// agent would wait for ever. What the owner has set himself is left as he set it: `set` says whether he has.
fn agent_env(program: &str, set: impl Fn(&str) -> bool) -> Vec<(&'static str, &'static str)> {
    let table: &[(&str, &str)] = match Path::new(program).file_name().and_then(|name| name.to_str()) {
        Some("opencode") => &[("OPENCODE_CLIENT", "acp"), ("OPENCODE_ENABLE_QUESTION_TOOL", "false")],
        _ => &[],
    };
    table.iter().filter(|(name, _)| !set(name)).copied().collect()
}

/// `cursio acp`.
pub fn command(args: &[String]) -> i32 {
    let tty = ttyio::is_tty(0) && ttyio::is_tty(1);
    let color = ttyio::is_tty(1) && std::env::var_os("NO_COLOR").is_none();
    let mut options = match parse_args(args, tty, color, ttyio::columns(1)) {
        Ok(options) => options,
        Err(message) if message.is_empty() => {
            print!("{USAGE}");
            return 0;
        }
        Err(message) => {
            eprintln!("cursio: acp: {message}\n\n{USAGE}");
            return 2;
        }
    };
    if options.list {
        return super::list::run(options);
    }
    // The tools that were asked for are this program, started by the agent: they are known now, and not before.
    options.mcp_servers = servers_here(options.tools);
    run(options)
}

/// An agent that runs: what is said to it, and what ends it.
struct Agent {
    pid: i32,
    to: std::process::ChildStdin,
    /// Set when it is let go of: what it says after is not heard, and that it ended is no event.
    retired: Arc<AtomicBool>,
    /// Set when it was waited for: there is nothing left of it to end.
    reaped: Arc<AtomicBool>,
}

impl Agent {
    /// Lets go of it, as a connection that was and is not the one that goes on: what it says from now on is not heard, it
    /// is asked to end, and it is made to if it does not.
    fn retire(self) {
        self.retired.store(true, Ordering::Release);
        let Agent { pid, to, reaped, .. } = self;
        drop(to);
        // SAFETY: signals the agent's group, which is ours to end.
        unsafe {
            libc::kill(-pid, libc::SIGTERM);
        }
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(2));
            if !reaped.load(Ordering::Acquire) {
                // SAFETY: as above.
                unsafe {
                    libc::kill(-pid, libc::SIGKILL);
                }
            }
        });
    }
}

/// Runs the agent, and says what it says as events: its messages, what it writes on its error output, and its end.
fn start_agent(command: &[String], cwd: &Path, tx: &mpsc::Sender<Ev>) -> std::io::Result<Agent> {
    let mut child = Command::new(&command[0])
        .args(&command[1..])
        .envs(agent_env(&command[0], |name| std::env::var_os(name).is_some()))
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()?;
    let pid = child.id() as i32;
    let to = child.stdin.take().expect("piped");
    let from_agent = child.stdout.take().expect("piped");
    let errors = child.stderr.take().expect("piped");
    let retired = Arc::new(AtomicBool::new(false));
    let reaped = Arc::new(AtomicBool::new(false));

    let (log_tx, log_retired) = (tx.clone(), retired.clone());
    let log = std::thread::spawn(move || {
        for line in BufReader::new(errors).lines() {
            let Ok(line) = line else { break };
            if !log_retired.load(Ordering::Acquire) && log_tx.send(Ev::Log(line)).is_err() {
                break;
            }
        }
    });
    let (says_tx, says_retired, says_reaped) = (tx.clone(), retired.clone(), reaped.clone());
    std::thread::spawn(move || {
        for line in BufReader::new(from_agent).lines() {
            let Ok(line) = line else { break };
            let ev = match parse(&line) {
                Some(message) => Ev::Agent(message),
                None => Ev::Noise(line),
            };
            if !says_retired.load(Ordering::Acquire) && says_tx.send(ev).is_err() {
                return;
            }
        }
        // What it said on its error output comes before that it ended.
        let until = Instant::now() + Duration::from_millis(300);
        while !log.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        let code = child.wait().ok().and_then(|status| status.code());
        says_reaped.store(true, Ordering::Release);
        if !says_retired.load(Ordering::Acquire) {
            let _ = says_tx.send(Ev::Gone(code));
        }
    });
    Ok(Agent { pid, to, retired, reaped })
}

/// Runs the agent's own program at this terminal, with what a way of signing in adds to it, for the person to go through,
/// and waits for it to end: this program lends the terminal as a shell lends it to what it runs, and what comes of it is
/// its exit status, which is 0 when they are signed in. A signal for it (Ctrl-C) is not one for this program.
fn sign_in_here(command: &[String], cwd: &Path, args: &[String], env: &[(String, String)]) -> Result<(), String> {
    // SAFETY: the handler does nothing, which is safe in one; both are set before the program is, and put back after.
    unsafe {
        libc::signal(libc::SIGINT, left_to_the_login as *const () as libc::sighandler_t);
        libc::signal(libc::SIGQUIT, left_to_the_login as *const () as libc::sighandler_t);
    }
    let result = run_login(command, cwd, args, env);
    // SAFETY: as above.
    unsafe {
        libc::signal(libc::SIGINT, ended_by as *const () as libc::sighandler_t);
        libc::signal(libc::SIGQUIT, libc::SIG_DFL);
    }
    result
}

/// The program, as it is run: with the terminal of this one, and an answer that is how it ended.
fn run_login(command: &[String], cwd: &Path, args: &[String], env: &[(String, String)]) -> Result<(), String> {
    let Some(program) = command.first() else {
        return Err("there is no program to run".to_string());
    };
    let mut run = Command::new(program);
    run.args(&command[1..]).args(args).current_dir(cwd).stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit());
    for (name, value) in env {
        run.env(name, value);
    }
    let mut child = run.spawn().map_err(|error| format!("cannot run {program}: {error}"))?;
    LOGIN.store(child.id() as i32, Ordering::Relaxed);
    let status = child.wait();
    LOGIN.store(0, Ordering::Relaxed);
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(how_it_ended(status.code(), std::os::unix::process::ExitStatusExt::signal(&status))),
        Err(error) => Err(format!("cannot wait for {program}: {error}")),
    }
}

/// Lends the keys, and waits (a moment at most) until the thread that reads them has let go.
fn lend_keys() {
    KEYS_LENT.store(true, Ordering::Release);
    for _ in 0..50 {
        if KEYS_FREE.load(Ordering::Acquire) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn take_keys_back() {
    KEYS_LENT.store(false, Ordering::Release);
}

fn run(mut options: Options) -> i32 {
    let mut raw = if options.interactive { ttyio::Raw::on(0) } else { None };
    options.interactive = raw.is_some();
    let interactive = options.interactive;
    // In a pane of Cursio, which may show the conversation in its own way.
    options.chat = interactive && chat::window_may_hear();

    // The adapter of Codex, going back to a session, is run through the bridge that joins the shared server where it
    // holds that session, so that the chat does not wait for the minute it holds it (see `codex_bridge`).
    let command = crate::codex_bridge::wrap(&options.command, options.resume.as_deref());
    // What a sign-in runs at the terminal is the agent as it was configured, and the folder it works in.
    let (configured, cwd) = (options.command.clone(), options.cwd.clone());
    let (tx, rx) = mpsc::channel::<Ev>();
    let mut agent = match start_agent(&command, &cwd, &tx) {
        Ok(agent) => agent,
        Err(error) => {
            drop(raw);
            let program = &command[0];
            eprintln!("cursio: acp: cannot run {program}: {error}");
            return if error.kind() == std::io::ErrorKind::NotFound { 127 } else { 126 };
        }
    };
    AGENT.store(agent.pid, Ordering::Relaxed);
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        // SAFETY: the handler only calls what is safe in one.
        unsafe {
            libc::signal(signal, ended_by as *const () as libc::sighandler_t);
        }
    }

    if interactive {
        let tx = tx.clone();
        std::thread::spawn(move || keys_in(tx));
    } else {
        let tx = tx.clone();
        std::thread::spawn(move || lines_in(tx));
    }
    let tick_tx = tx.clone();
    std::thread::spawn(move || {
        let mut width = ttyio::columns(1);
        loop {
            std::thread::sleep(Duration::from_millis(if interactive { 120 } else { 500 }));
            if tick_tx.send(Ev::Tick).is_err() {
                return;
            }
            let now = ttyio::columns(1);
            if now != width {
                width = now;
                if tick_tx.send(Ev::Resize(width)).is_err() {
                    return;
                }
            }
        }
    });

    // What the pane is told is told from a thread of its own: a server that
    // is slow to answer is not to stop the conversation.
    let (told_tx, told_rx) = mpsc::channel::<Told>();
    let teller = std::thread::spawn(move || {
        for told in told_rx {
            crate::hooks::report(told);
        }
    });

    let mut stdout = std::io::stdout();
    if interactive {
        let _ = stdout.write_all(ttyio::PASTE_ON.as_bytes());
    }
    let started = Instant::now();
    let mut engine = Engine::new(options);
    let mut outs = engine.on(Ev::Start, started.elapsed());
    let code = 'talk: loop {
        let mut login = None;
        for out in outs.drain(..) {
            match out {
                Out::Screen(text) => {
                    let _ = stdout.write_all(text.as_bytes());
                    let _ = stdout.flush();
                }
                Out::Agent(line) => {
                    let _ = agent.to.write_all(line.as_bytes());
                    let _ = agent.to.write_all(b"\n");
                    let _ = agent.to.flush();
                }
                Out::Told(told) => {
                    let _ = told_tx.send(told);
                }
                Out::Chat(event) => {
                    let _ = stdout.write_all(chat::event_command(&event).as_bytes());
                    let _ = stdout.flush();
                }
                Out::Exit(code) => break 'talk code,
                // The last of what is said at a time: all of it before is written by now.
                Out::Login { args, env } => login = Some((args, env)),
            }
        }
        if let Some((args, env)) = login {
            // The terminal is the sign-in's while it goes on: in the mode it was before this program made the keys raw, with
            // no key read here, and nothing written.
            let _ = stdout.write_all(ttyio::PASTE_OFF.as_bytes());
            let _ = stdout.flush();
            lend_keys();
            drop(raw.take());
            let mut result = sign_in_here(&configured, &cwd, &args, &env);
            // What the program did to the terminal is undone, and the keys are this program's again.
            ttyio::restore_now();
            raw = ttyio::Raw::on(0);
            take_keys_back();
            let _ = stdout.write_all(format!("\x1b[0m\x1b[?25h{}", ttyio::PASTE_ON).as_bytes());
            let _ = stdout.flush();
            if result.is_ok() {
                // The agent that was is not the one that is signed in: this is begun again, and the old one let go of.
                match start_agent(&command, &cwd, &tx) {
                    Ok(fresh) => {
                        // The new one is what ends with this program before the old one is let go of.
                        let old = std::mem::replace(&mut agent, fresh);
                        AGENT.store(agent.pid, Ordering::Relaxed);
                        old.retire();
                        // What the old one said, and the ticks that went by, are not for what begins now; the size of the
                        // terminal and the end of the keys are, and are said again.
                        let mut kept = Vec::new();
                        while let Ok(ev) = rx.try_recv() {
                            if matches!(ev, Ev::Resize(_) | Ev::InputEnd) {
                                kept.push(ev);
                            }
                        }
                        for ev in kept {
                            let _ = tx.send(ev);
                        }
                    }
                    Err(error) => result = Err(format!("cannot run {}: {error}", command[0])),
                }
            }
            outs = engine.on(Ev::LoginDone(result), started.elapsed());
            continue;
        }
        let Ok(ev) = rx.recv() else {
            break 1;
        };
        // The keyboard going away is the terminal going away.
        if interactive && matches!(ev, Ev::InputEnd) {
            break 0;
        }
        outs = engine.on(ev, started.elapsed());
    };

    if interactive {
        let _ = stdout.write_all(ttyio::PASTE_OFF.as_bytes());
        let _ = stdout.flush();
    }
    drop(raw);
    let Agent { pid, to, .. } = agent;
    drop(to);
    // SAFETY: signals the agent's group, which is ours to end.
    unsafe {
        libc::kill(-pid, libc::SIGTERM);
    }
    let until = Instant::now() + Duration::from_secs(1);
    let mut gone = false;
    while let Some(wait) = until.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(wait) {
            Ok(Ev::Gone(_)) => {
                gone = true;
                break;
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    if !gone {
        // SAFETY: as above.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    drop(told_tx);
    let _ = teller.join();
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opencode_is_told_it_speaks_acp_and_has_no_question_tool_unless_the_owner_said_otherwise() {
        let nothing_set = |_: &str| false;
        let both = [("OPENCODE_CLIENT", "acp"), ("OPENCODE_ENABLE_QUESTION_TOOL", "false")];
        assert_eq!(agent_env("opencode", nothing_set), both);
        // Where the program is does not matter, only what it is called.
        assert_eq!(agent_env("/Users/me/.opencode/bin/opencode", nothing_set), both);
        // What the owner set is his: the other is still given.
        assert_eq!(agent_env("opencode", |name| name == "OPENCODE_ENABLE_QUESTION_TOOL"), [("OPENCODE_CLIENT", "acp")]);
        assert_eq!(agent_env("opencode", |name| name == "OPENCODE_CLIENT"), [("OPENCODE_ENABLE_QUESTION_TOOL", "false")]);
        assert!(agent_env("opencode", |_| true).is_empty());
        // Any other program is given nothing, and a name that only has opencode in it is another program.
        for program in ["omp", "claude", "codex", "opencode-acp", "my-opencode", "/opt/opencode/bin/run", ""] {
            assert!(agent_env(program, nothing_set).is_empty(), "{program}");
        }
    }

    fn words(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| part.to_string()).collect()
    }

    #[test]
    fn a_sign_in_is_the_agents_program_with_what_the_way_adds_and_how_it_ends_is_the_answer() {
        let here = std::env::temp_dir();
        // `sh -c SCRIPT agent ARGS...`: the script sees the arguments that the way adds, and the variables it sets.
        let program = words(&["sh", "-c", r#"test "$1" = --terminal-login && test "$SIGN_IN_WAY" = "a b""#, "agent"]);
        let env = vec![("SIGN_IN_WAY".to_string(), "a b".to_string())];
        assert_eq!(run_login(&program, &here, &words(&["--terminal-login"]), &env), Ok(()));
        // What the way does not add is not there: the program ends badly, and that is said.
        assert_eq!(run_login(&program, &here, &[], &env), Err("it ended with exit code 1".to_string()));
        assert_eq!(run_login(&program, &here, &words(&["--terminal-login"]), &[]), Err("it ended with exit code 1".to_string()));
        // An exit code is what it says; a signal is named.
        assert_eq!(run_login(&words(&["sh", "-c", "exit 7"]), &here, &[], &[]), Err("it ended with exit code 7".to_string()));
        assert_eq!(run_login(&words(&["sh", "-c", "kill -9 $$"]), &here, &[], &[]), Err("it was ended by signal 9 (kill)".to_string()));
    }

    #[test]
    fn a_program_that_cannot_be_run_or_is_not_named_is_a_way_that_failed_too() {
        let here = std::env::temp_dir();
        let Err(words_of_it) = run_login(&words(&["/nonexistent/agent"]), &here, &[], &[]) else {
            panic!("it ran");
        };
        assert!(words_of_it.starts_with("cannot run /nonexistent/agent: "), "{words_of_it}");
        assert_eq!(run_login(&[], &here, &[], &[]), Err("there is no program to run".to_string()));
    }

    #[test]
    fn the_program_is_run_in_the_folder_of_the_chat() {
        let folder = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        let program = words(&["sh", "-c", &format!(r#"test "$(pwd -P)" = '{}'"#, folder.display())]);
        assert_eq!(run_login(&program, &folder, &[], &[]), Ok(()));
        assert_eq!(run_login(&program, Path::new("/"), &[], &[]), Err("it ended with exit code 1".to_string()));
    }
}
