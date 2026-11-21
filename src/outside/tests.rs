use super::*;

fn at(secs: u64) -> Instant {
    // The same start for the whole test: `Instant` has no zero of its own.
    thread_local!(static START: Instant = Instant::now());
    START.with(|start| *start + Duration::from_secs(secs))
}

fn word(key: &str, state: Option<AgentState>) -> Word {
    Word { key: key.into(), agent: "Claude Code".into(), host: "iTerm".into(), state, ..Word::default() }
}

fn said(table: &mut Table, now: u64, key: &str, state: AgentState) -> bool {
    table.tell(at(now), now + 1, word(key, Some(state)))
}

fn keys(table: &Table, now: u64) -> Vec<String> {
    table.list(at(now)).into_iter().map(|row| row.key).collect()
}

#[test]
fn the_app_that_holds_the_terminal_is_named_the_way_a_person_would() {
    let name = host_name;
    assert_eq!(name(Some("iTerm.app"), None, false, false), "iTerm");
    assert_eq!(name(Some("Apple_Terminal"), None, false, false), "Terminal");
    assert_eq!(name(Some("vscode"), None, false, false), "VS Code");
    // Cursor says what VS Code says, and is told by its own marks.
    assert_eq!(name(Some("vscode"), None, false, true), "Cursor");
    assert_eq!(name(Some("vscode"), Some("com.todesktop.230313mzl4w4u92"), false, false), "Cursor");
    assert_eq!(name(Some("vscode"), Some("com.microsoft.VSCode"), false, false), "VS Code");
    // The bundle is the app, wherever tmux (which says `tmux`) runs.
    assert_eq!(name(Some("tmux"), Some("com.googlecode.iterm2"), false, false), "iTerm");
    assert_eq!(name(Some("WarpTerminal"), None, false, false), "Warp");
    assert_eq!(name(Some("Tabby.app"), None, false, false), "Tabby");
    // A session that came in over ssh is that.
    assert_eq!(name(Some("iTerm.app"), Some("com.googlecode.iterm2"), true, false), "ssh");
    assert_eq!(name(None, None, true, false), "ssh");
    // Nothing said is a terminal.
    assert_eq!(name(None, None, false, false), "Terminal");
    assert_eq!(name(Some("  "), None, false, false), "Terminal");
}

#[test]
fn the_session_an_agent_says_it_is_in_makes_it_one_row_and_where_it_runs_is_the_fall_back() {
    assert_eq!(key_of("claude", Some("0b1c-22"), "ttys003", 4242), "claude:0b1c-22");
    // The same session from another process or terminal is the same agent.
    assert_eq!(key_of("claude", Some("0b1c-22"), "ttys009", 1), key_of("claude", Some("0b1c-22"), "ttys003", 4242));
    // Without one, it is the terminal and the process; and another kind of agent is another row.
    assert_eq!(key_of("codex", None, "ttys003", 4242), "codex:ttys003:4242");
    assert_eq!(key_of("codex", Some(""), "ttys003", 4242), "codex:ttys003:4242");
    assert_ne!(key_of("codex", None, "ttys003", 4242), key_of("codex", None, "ttys004", 4242));
    assert_ne!(key_of("codex", None, "ttys003", 4242), key_of("claude", None, "ttys003", 4242));
    assert_ne!(key_of("claude", Some("a"), "t", 1), key_of("codex", Some("a"), "t", 1));
}

#[test]
fn a_line_of_ps_is_taken_apart() {
    assert_eq!(parse_ps("  1234 ttys003 /bin/zsh"), Some(Proc { ppid: 1234, tty: "ttys003".into(), comm: "zsh".into() }));
    assert_eq!(parse_ps("1 ?? /sbin/launchd"), Some(Proc { ppid: 1, tty: "??".into(), comm: "launchd".into() }));
    // A name with spaces in it is whole.
    assert_eq!(parse_ps("77 ttys001 /Applications/My App/bin/my agent").unwrap().comm, "my agent");
    assert_eq!(parse_ps(""), None);
    assert_eq!(parse_ps("x ttys003 zsh"), None);
    assert_eq!(parse_ps("12"), None);
}

#[test]
fn the_agent_is_the_first_process_above_the_hook_that_is_not_a_shell() {
    let proc = |ppid: u32, tty: &str, comm: &str| Some(Proc { ppid, tty: tty.into(), comm: comm.into() });
    // sh (the hook's parent) <- claude (a version number for a name) <- zsh
    let plain = |pid: u32| match pid {
        300 => proc(200, "ttys003", "sh"),
        200 => proc(100, "ttys003", "2.1.100"),
        100 => proc(50, "ttys003", "-zsh"),
        _ => None,
    };
    assert_eq!(find_agent(300, plain), Some((200, "ttys003".to_string())));
    // Run through `env` by a shell, the same.
    let through_env = |pid: u32| match pid {
        301 => proc(300, "ttys002", "env"),
        300 => proc(200, "ttys002", "bash"),
        200 => proc(1, "ttys002", "node"),
        _ => None,
    };
    assert_eq!(find_agent(301, through_env), Some((200, "ttys002".to_string())));
    // Nothing but shells above: the highest one seen is as near as it gets.
    let shells = |pid: u32| match pid {
        300 => proc(100, "??", "sh"),
        100 => proc(1, "??", "zsh"),
        _ => None,
    };
    assert_eq!(find_agent(300, shells), Some((100, "??".to_string())));
    // No answer from the system is none; and the walk does not go on for ever.
    assert_eq!(find_agent(300, |_| None), None);
    assert_eq!(find_agent(1, plain), None);
    assert!(find_agent(10, |pid| proc(pid + 1, "t", "sh")).is_some());
}

#[test]
fn a_cursio_that_is_run_as_the_file_of_a_build_is_a_launcher_as_cursio_is() {
    let proc = |ppid: u32, tty: &str, comm: &str| Some(Proc { ppid, tty: tty.into(), comm: comm.into() });
    // The hook's parent (a shell) runs under a Cursio, and the agent is above that: on a Mac it is `cursio`, and on a Computer that Cursio
    // updated it is `cursio-<build>`, which a system may name by its first 15 characters, or give with its whole path (`ps`).
    for launcher in ["cursio", "cursio-9d8b40f12", "cursio-9d8b40f12+0f0f0f0", "cursio-9d8b40f1", "/home/me/.cursio/bin/cursio-9d8b40f12"] {
        let walk = |pid: u32| match pid {
            300 => proc(250, "pts/3", "sh"),
            250 => proc(200, "pts/3", launcher),
            200 => proc(100, "pts/3", "claude"),
            100 => proc(50, "pts/3", "bash"),
            _ => None,
        };
        assert_eq!(find_agent(300, walk), Some((200, "pts/3".to_string())), "{launcher}");
    }
    // A program that is not Cursio's is the agent, however its name starts: the walk stops at it.
    for other in ["cursio-notes", "cursiox", "my-cursio"] {
        let walk = |pid: u32| match pid {
            300 => proc(250, "pts/3", "sh"),
            250 => proc(200, "pts/3", other),
            200 => proc(100, "pts/3", "claude"),
            _ => None,
        };
        assert_eq!(find_agent(300, walk), Some((250, "pts/3".to_string())), "{other}");
    }
}

#[test]
fn a_cursio_that_a_mac_computer_runs_through_its_link_is_a_launcher_by_the_name_the_system_gives_it_and_a_program_called_current_is_not() {
    let proc = |ppid: u32, tty: &str, comm: &str| Some(Proc { ppid, tty: tty.into(), comm: comm.into() });
    let walk_over = |launcher: &'static str| {
        move |pid: u32| match pid {
            300 => proc(250, "ttys003", "sh"),
            250 => proc(200, "ttys003", launcher),
            200 => proc(100, "ttys003", "claude"),
            100 => proc(50, "ttys003", "zsh"),
            _ => None,
        }
    };
    // `std::env::current_exe` and the arguments of such a process say the link, `<home>/.cursio/bin/current`, but what the system names it
    // by (`proc_pidinfo`, which this reads first) is the file the link points at: measured on Darwin 25.5 (b129), a process run as
    // `current -> cursio-9d8b40f12` is `cursio-9d8b40f12`, cut to `cursio-9d8b40f1` in `pbi_comm`. So the name that this is given is the
    // file's, and it is a launcher as on Linux, with no path to ask (`friendly_name` is where the path is, and it says `cursio` for it).
    assert_eq!(find_agent(300, walk_over("cursio-9d8b40f1")), Some((200, "ttys003".to_string())));
    // A bare `current` is only a name: nothing tells the link from a program of the person's that is called so, and it is the agent.
    assert_eq!(find_agent(300, walk_over("current")), Some((250, "ttys003".to_string())));
}

/// The names that the list of the processes of Windows gives (`procinfo::program_name`: no `.exe`, the letters as the file has them) are the names that the walk knows (build228 t2).
/// `cmd`, `powershell` and `pwsh` are shells only where the system reads them (`procinfo::is_shell`: on a Unix a program of such a name is the person's own), so the walks name
/// them on Windows and the shells every system knows elsewhere: the way up past shells is the same, and Windows' own names are asked where they mean something (mended in r239,
/// after the gate on a Mac said the walk stopped at `powershell`).
#[test]
fn the_agent_above_a_hook_on_windows_is_found_past_its_shells_and_the_terminal_that_holds_it_is_named() {
    let proc = |ppid: u32, comm: &str| Some(Proc { ppid, tty: "??".into(), comm: comm.into() });
    let (power, pwsh, shim) = if cfg!(windows) { ("powershell", "pwsh", "cmd") } else { ("sh", "sh", "sh") };
    // Claude Code runs the line of a hook through a Git Bash, whose `bash` starts another, and the line starts PowerShell, which starts Cursio.
    let claude = |pid: u32| match pid {
        500 => proc(400, power),
        400 => proc(300, "bash"),
        300 => proc(200, "bash"),
        200 => proc(100, "claude"),
        100 => proc(50, "WindowsTerminal"),
        _ => None,
    };
    assert_eq!(find_agent(500, claude), Some((200, "??".to_string())));
    // What npm made of an agent is node, which a shim of `cmd` started; the hook's shells are `cmd` and PowerShell in either case.
    let codex = |pid: u32| match pid {
        500 => proc(400, shim),
        400 => proc(350, pwsh),
        350 => proc(300, "cursio"),
        300 => proc(200, "node"),
        200 => proc(100, shim),
        _ => None,
    };
    assert_eq!(find_agent(500, codex), Some((300, "??".to_string())));
    // Windows Terminal says nothing of itself but a number for each terminal; the terminal of an editor says what it is.
    assert_eq!(windows_host("Terminal".to_string(), true), "Windows Terminal");
    assert_eq!(windows_host("Terminal".to_string(), false), "Terminal");
    assert_eq!(windows_host("VS Code".to_string(), true), "VS Code", "an app that named itself is that app, in Windows Terminal or not");
    assert_eq!(windows_host("ssh".to_string(), true), "ssh");
}

#[cfg(unix)]
#[test]
fn this_process_is_found_by_the_system_and_by_ps() {
    let me = proc_of(std::process::id()).expect("the system knows this process");
    assert_eq!(me.ppid, std::os::unix::process::parent_id());
    assert!(!me.comm.is_empty());
    assert!(is_alive(std::process::id()));
    assert!(!is_alive(0) && !is_alive(1));
    // `ps` is the way when the system cannot say; where it is not to be run (a sandbox) it says nothing, and that is no fault here.
    if let Some(by_ps) = proc_by_ps(std::process::id()) {
        assert_eq!(by_ps.ppid, me.ppid);
    }
}

// Windows has the list of its programs and no call for one: this one is in it, and so is a program that it started, by its parent and the name of its file.
#[cfg(windows)]
#[test]
fn this_process_and_a_program_it_started_are_found_in_the_list_of_the_system() {
    use std::process::{Command, Stdio};
    let me = std::process::id();
    let found = processes()(me).expect("the list of the system has this process");
    assert_eq!(found.tty, "??", "no program there has a terminal of its own to be told by");
    assert!(!found.comm.is_empty());
    assert!(is_alive(me));
    assert!(!is_alive(0) && !is_alive(1) && !is_alive(u32::MAX));
    // A program that this one started and that stays a while, as a server that an agent left does.
    let mut child = Command::new("ping.exe").args(["-n", "60", "127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("a program that waits starts");
    let started = child.id();
    let look = processes();
    let seen = look(started);
    let alive = is_alive(started);
    // A hook that ran under it finds it as its agent: it is no shell and no launcher.
    let agent = find_agent(started, &look);
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(seen, Some(Proc { ppid: me, tty: "??".to_string(), comm: "ping".to_string() }));
    assert!(alive);
    assert_eq!(agent, Some((started, "??".to_string())));
}

#[test]
fn a_word_makes_a_row_and_a_repeat_of_it_is_no_news() {
    let mut table = Table::new(Rules::STANDARD);
    let step = |text: &str| Word { activity: Some(text.into()), ..word("a", Some(AgentState::Working)) };
    assert!(table.tell(at(0), 1, step("Ran ls")));
    // At work, with the same words: nothing the windows have not seen.
    assert!(!table.tell(at(1), 2, step("Ran ls")));
    // A step that is a new one is.
    assert!(table.tell(at(2), 3, step("Read main.rs")));
    assert_eq!(table.list(at(2))[0].activity.as_deref(), Some("Ran ls \u{b7} Read main.rs"));
    // The state changes, so does what is seen.
    assert!(said(&mut table, 3, "a", AgentState::Waiting));
    assert!(!said(&mut table, 4, "a", AgentState::Waiting));
    assert!(said(&mut table, 5, "b", AgentState::Working));
    assert_eq!(table.len(), 2);
    // The session ending forgets the row, and does not make one.
    assert!(table.tell(at(6), 9, word("a", None)));
    assert!(!table.tell(at(6), 10, word("a", None)));
    assert!(!table.tell(at(6), 11, word("never", None)));
    assert_eq!(table.len(), 1);
    // A word without a key is nobody's.
    assert!(!table.tell(at(7), 12, word("  ", Some(AgentState::Done))));
}

#[test]
fn a_turn_is_told_in_order_and_a_new_task_begins_a_new_one() {
    let mut table = Table::new(Rules::STANDARD);
    let with = |task: Option<&str>, step: Option<&str>, state| Word {
        task: task.map(str::to_string),
        activity: step.map(str::to_string),
        ..word("a", Some(state))
    };
    table.tell(at(0), 1, with(Some("fix the build"), None, AgentState::Working));
    for step in ["one", "two", "three", "four"] {
        table.tell(at(1), 2, with(None, Some(step), AgentState::Working));
    }
    let row = &table.list(at(1))[0];
    assert_eq!(row.task.as_deref(), Some("fix the build"));
    assert_eq!(row.activity.as_deref(), Some("two \u{b7} three \u{b7} four"), "the last three");
    // The task is kept through the rest of the turn.
    table.tell(at(2), 3, with(None, None, AgentState::Done));
    assert_eq!(table.list(at(2))[0].task.as_deref(), Some("fix the build"));
    table.tell(at(3), 4, with(Some("and the docs"), None, AgentState::Working));
    let row = &table.list(at(3))[0];
    assert_eq!((row.task.as_deref(), row.activity.as_deref()), (Some("and the docs"), None));
}

#[test]
fn what_is_said_is_kept_as_a_line_and_an_id_that_could_not_be_typed_is_not_kept() {
    let mut table = Table::new(Rules::STANDARD);
    table.tell(
        at(0),
        1,
        Word {
            message: Some("  needs\n a permission ".into()),
            session: Some("x;rm -rf ~".into()),
            cwd: Some("/work/app".into()),
            ..word("a", Some(AgentState::Waiting))
        },
    );
    let row = &table.list(at(0))[0];
    assert_eq!(row.message.as_deref(), Some("needs a permission"));
    assert_eq!(row.session, None);
    assert_eq!((row.cwd.as_deref(), row.host.as_str(), row.agent.as_str()), (Some("/work/app"), "iTerm", "Claude Code"));
    table.tell(at(1), 2, Word { session: Some("0b1c-22_x".into()), ..word("a", Some(AgentState::Waiting)) });
    assert_eq!(table.list(at(1))[0].session.as_deref(), Some("0b1c-22_x"));
    // What it said of where it is, and its session, stay when a word does not say them.
    table.tell(at(2), 3, word("a", Some(AgentState::Working)));
    let row = &table.list(at(2))[0];
    assert_eq!((row.cwd.as_deref(), row.session.as_deref()), (Some("/work/app"), Some("0b1c-22_x")));
}

#[test]
fn an_agent_that_is_over_lives_ten_minutes_after_it_said_so() {
    let mut table = Table::new(Rules::STANDARD);
    said(&mut table, 0, "a", AgentState::Working);
    said(&mut table, 100, "a", AgentState::Done);
    assert!(!table.sweep(at(100 + 599), |_| true));
    assert_eq!(table.len(), 1);
    assert!(table.sweep(at(100 + 600), |_| true));
    assert!(table.is_empty());
    // A failure is over too.
    said(&mut table, 1000, "b", AgentState::Error);
    assert!(table.sweep(at(1000 + 600), |_| true));
    // One that went on after it said it was done is not over.
    said(&mut table, 2000, "c", AgentState::Done);
    said(&mut table, 2300, "c", AgentState::Working);
    said(&mut table, 2500, "c", AgentState::Working);
    assert!(!table.sweep(at(2000 + 700), |_| true));
    // A second word that it is done begins the ten minutes again.
    table.clear();
    said(&mut table, 3000, "d", AgentState::Done);
    said(&mut table, 3500, "d", AgentState::Done);
    assert!(!table.sweep(at(3000 + 700), |_| true));
    assert!(table.sweep(at(3500 + 600), |_| true));
}

#[test]
fn an_agent_that_has_not_spoken_for_twenty_minutes_is_forgotten() {
    let mut table = Table::new(Rules::STANDARD);
    said(&mut table, 0, "a", AgentState::Working);
    assert!(!table.sweep(at(1199), |_| true));
    assert!(table.sweep(at(1200), |_| true));
    assert!(table.is_empty());
    // Speaking puts it off.
    said(&mut table, 2000, "b", AgentState::Working);
    said(&mut table, 3000, "b", AgentState::Waiting);
    assert!(!table.sweep(at(3000 + 1199), |_| true));
    assert!(table.sweep(at(3000 + 1200), |_| true));
}

#[test]
fn an_agent_that_asks_and_is_still_there_is_not_forgotten_for_its_silence() {
    let mut table = Table::new(Rules::STANDARD);
    table.tell(at(0), 1, Word { pid: Some(4242), ..word("a", Some(AgentState::Waiting)) });
    assert!(!table.sweep(at(5000), |pid| pid == 4242), "the user has not been back yet");
    // Until its process is gone.
    assert!(table.sweep(at(5001), |_| false));
    // One that asks and has no process to look for is forgotten as the others are.
    table.tell(at(6000), 2, word("b", Some(AgentState::Waiting)));
    assert!(table.sweep(at(6000 + 1200), |_| true));
}

#[test]
fn a_process_that_is_gone_ends_the_row_at_the_next_sweep() {
    let mut table = Table::new(Rules::STANDARD);
    table.tell(at(0), 1, Word { pid: Some(10), ..word("a", Some(AgentState::Working)) });
    table.tell(at(0), 2, Word { pid: Some(20), ..word("b", Some(AgentState::Working)) });
    table.tell(at(0), 3, word("c", Some(AgentState::Working)));
    assert!(!table.sweep(at(5), |_| true));
    assert!(table.sweep(at(10), |pid| pid != 10));
    assert_eq!(keys(&table, 10), ["b", "c"]);
    // The process is learned from a later word, too.
    table.tell(at(11), 4, Word { pid: Some(30), ..word("c", Some(AgentState::Working)) });
    assert!(table.sweep(at(12), |pid| pid != 30));
    assert_eq!(table.len(), 1);
}

#[test]
fn an_agent_at_work_that_has_gone_quiet_is_stale_and_a_word_makes_it_news() {
    let mut table = Table::new(Rules::STANDARD);
    said(&mut table, 0, "a", AgentState::Working);
    let row = &table.list(at(89))[0];
    assert_eq!((row.quiet_ms, row.stale_after_ms), (89_000, 90_000));
    // The same word, after it was shown as stale, is news: it is no longer stale.
    assert!(table.tell(at(120), 5, word("a", Some(AgentState::Working))), "back from being stale");
    assert!(!table.tell(at(121), 6, word("a", Some(AgentState::Working))));
    // What waits is not stale: it is waiting.
    said(&mut table, 130, "b", AgentState::Waiting);
    assert!(!table.tell(at(300), 7, word("b", Some(AgentState::Waiting))), "no news in it, stale or not");
    // How long it has been this way is counted from the change.
    assert_eq!(table.list(at(300))[1].for_secs, 170);
}

#[test]
fn the_most_that_are_kept_is_sixty_four_and_what_is_over_goes_first() {
    let mut table = Table::new(Rules::STANDARD);
    for n in 0..MOST {
        said(&mut table, n as u64, &format!("k{n}"), AgentState::Working);
    }
    said(&mut table, 100, "k3", AgentState::Done);
    said(&mut table, 101, "k5", AgentState::Waiting);
    assert_eq!(table.len(), MOST);
    // Room for a new one is made of what is over.
    said(&mut table, 200, "new", AgentState::Working);
    assert_eq!(table.len(), MOST);
    let now = keys(&table, 200);
    assert!(!now.contains(&"k3".to_string()) && now.contains(&"new".to_string()) && now.contains(&"k5".to_string()));
    // Then of what has been quiet longest.
    said(&mut table, 201, "newer", AgentState::Working);
    let now = keys(&table, 201);
    assert!(!now.contains(&"k0".to_string()) && now.contains(&"newer".to_string()));
    // And what asks is the last to go.
    for n in 0..MOST {
        said(&mut table, 300 + n as u64, &format!("more{n}"), AgentState::Working);
    }
    assert_eq!(table.len(), MOST);
    assert!(keys(&table, 400).contains(&"k5".to_string()), "the one that asks is still there");
}

#[test]
fn the_times_can_be_made_short_for_a_test_in_the_same_proportions() {
    let short = Rules::scaled(Duration::from_millis(4000));
    assert_eq!(short.linger, Duration::from_millis(4000));
    assert_eq!(short.forget, Duration::from_millis(8000));
    assert_eq!(short.quiet_after, Duration::from_millis(600));
    assert_eq!(short.every, Duration::from_millis(400));
    assert_eq!(Rules::scaled(Duration::from_millis(100)).every, Duration::from_millis(25));
    assert_eq!(Rules::scaled(Duration::from_secs(600)), Rules::STANDARD);
}

#[test]
fn clearing_forgets_all_of_them() {
    let mut table = Table::new(Rules::STANDARD);
    assert!(!table.clear());
    said(&mut table, 0, "a", AgentState::Done);
    said(&mut table, 0, "b", AgentState::Done);
    assert!(table.clear());
    assert!(table.is_empty());
}
