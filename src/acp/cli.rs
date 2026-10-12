use super::*;

// ---- the world -------------------------------------------------------------------------------

/// The agent, for what ends this to end it too.
pub(super) static AGENT: AtomicI32 = AtomicI32::new(0);

pub(super) extern "C" fn ended_by(signal: libc::c_int) {
    ttyio::restore_now();
    let agent = AGENT.load(Ordering::Relaxed);
    if agent > 0 {
        // SAFETY: kill and _exit are async-signal-safe. The agent has a
        // group of its own, which is all of what it started.
        unsafe {
            libc::kill(-agent, libc::SIGTERM);
        }
    }
    // SAFETY: as above.
    unsafe { libc::_exit(128 + signal) };
}

fn keys_in(tx: mpsc::Sender<Ev>) {
    let mut decoder = Decoder::default();
    let mut buffer = [0_u8; 4096];
    loop {
        // A key that is half there is waited for a moment, and is then what
        // it was: Escape, alone.
        let wait = if decoder.waiting() { 40 } else { -1 };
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
    let options = match parse_args(args, tty, color, ttyio::columns(1)) {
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
    run(options)
}

fn run(mut options: Options) -> i32 {
    let raw = if options.interactive { ttyio::Raw::on(0) } else { None };
    options.interactive = raw.is_some();
    let interactive = options.interactive;
    // In a pane of Cursio, which may show the conversation in its own way.
    options.chat = interactive && chat::window_may_hear();

    // The adapter of Codex, going back to a session, is run through the bridge that joins the shared server where it
    // holds that session, so that the chat does not wait for the minute it holds it (see `codex_bridge`).
    let command = crate::codex_bridge::wrap(&options.command, options.resume.as_deref());
    let program = command[0].clone();
    let mut child = match Command::new(&program)
        .args(&command[1..])
        .envs(agent_env(&program, |name| std::env::var_os(name).is_some()))
        .current_dir(&options.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            drop(raw);
            eprintln!("cursio: acp: cannot run {program}: {error}");
            return if error.kind() == std::io::ErrorKind::NotFound { 127 } else { 126 };
        }
    };
    let agent = child.id() as i32;
    AGENT.store(agent, Ordering::Relaxed);
    for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        // SAFETY: the handler only calls what is safe in one.
        unsafe {
            libc::signal(signal, ended_by as *const () as libc::sighandler_t);
        }
    }

    let (tx, rx) = mpsc::channel::<Ev>();
    let mut to_agent = child.stdin.take().expect("piped");
    let from_agent = child.stdout.take().expect("piped");
    let errors = child.stderr.take().expect("piped");

    let log_tx = tx.clone();
    let log = std::thread::spawn(move || {
        for line in BufReader::new(errors).lines() {
            let Ok(line) = line else { break };
            if log_tx.send(Ev::Log(line)).is_err() {
                break;
            }
        }
    });
    let says_tx = tx.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(from_agent).lines() {
            let Ok(line) = line else { break };
            let ev = match parse(&line) {
                Some(message) => Ev::Agent(message),
                None => Ev::Noise(line),
            };
            if says_tx.send(ev).is_err() {
                return;
            }
        }
        // What it said on its error output comes before that it ended.
        let until = Instant::now() + Duration::from_millis(300);
        while !log.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        let code = child.wait().ok().and_then(|status| status.code());
        let _ = says_tx.send(Ev::Gone(code));
    });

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
        for out in outs.drain(..) {
            match out {
                Out::Screen(text) => {
                    let _ = stdout.write_all(text.as_bytes());
                    let _ = stdout.flush();
                }
                Out::Agent(line) => {
                    let _ = to_agent.write_all(line.as_bytes());
                    let _ = to_agent.write_all(b"\n");
                    let _ = to_agent.flush();
                }
                Out::Told(told) => {
                    let _ = told_tx.send(told);
                }
                Out::Chat(event) => {
                    let _ = stdout.write_all(chat::event_command(&event).as_bytes());
                    let _ = stdout.flush();
                }
                Out::Exit(code) => break 'talk code,
            }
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
    drop(to_agent);
    // SAFETY: signals the agent's group, which is ours to end.
    unsafe {
        libc::kill(-agent, libc::SIGTERM);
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
            libc::kill(-agent, libc::SIGKILL);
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
}
