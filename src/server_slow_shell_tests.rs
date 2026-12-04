//! A helper whose shell is slow to start is not an agent that ended (`fix96`, p1, backlog b320). `fix94` read a shell that was found in front a
//! grace after the line was typed as the end of the line's program (`PaneInner::start_line_is_over`), but a shell that reads a big startup file
//! (nvm, conda, a prompt framework: 5 to 10 seconds) is in front for those seconds too, before it has read the line at all. The helper was
//! counted done before its program had begun, its place of `max_children` went, and its Manager could start more than the cap.
//!
//! The mend is that the shell must be found IDLE at its prompt (its terminal's echo off, as a shell turns it when it is ready for a command), not
//! only in front, and that a shell that is only in front counts as ended after a long limit and not a grace (`line_is_over`, `terminal_is_at_rest`).
//! The first two tests are that rule on its own, seated by hand, and run everywhere. The other two are real: the server opens a pseudo-terminal for
//! each pane and types the line into the shell, and the loop that looks at the panes (`watch_panes`) runs, since it is what finds the shell. The
//! shell is a stand-in that is slow to start (`slow_shell`: a script that does nothing for some seconds, with the terminal as the system made it,
//! and then becomes a real interactive shell with no startup files), and the lines are `sh -c ...` stand-ins, never an agent. The two that open a
//! pseudo-terminal need a real pseudo-terminal, which a Mac that cannot open one in a test skips.

use super::*;
#[cfg(unix)]
use crate::testkit::{scratch, stage};
#[cfg(unix)]
use std::path::Path;

/// The Managers that these helpers stand under: no pane stands for them (the caps read the family that the server holds, and a parent that is not
/// there only has children), and unusual numbers, since a pane's number is the key of stores that every test of the binary shares.
#[cfg(unix)]
const STAYS_MANAGER: u32 = 4700;
#[cfg(unix)]
const FAILS_MANAGER: u32 = 4701;
#[cfg(unix)]
const RC_MANAGER: u32 = 4702;
const SEATED_BUSY_MANAGER: u32 = 4703;
const SEATED_IDLE_MANAGER: u32 = 4704;

/// How long the stand-in shell takes to start, in seconds: a shell is in front and idle of any program for this long, and `fix94`'s grace is
/// 2.5 s of waiting for the prompt and then `START_GRACE`, so its rule would have said done at about 8 s, four seconds before the line is read.
#[cfg(unix)]
const SLOW_START: u64 = 12;

/// How many looks the tests take, 50 ms apart: a count and not a stretch of the clock, so that a process that is not run for seconds (a Mac mini
/// under its load) does not run it out before the thread that is waited for has had its turn. About 35 seconds when nothing is slow.
#[cfg(unix)]
const LOOKS: u32 = 700;

fn orch(max_children: u32) -> config::OrchestrationConfig {
    config::OrchestrationConfig { enabled: true, max_depth: 1, max_children, max_tab_panes: 8, ..Default::default() }
}

/// A helper of `manager` that is started with the line `line`, as `cursio agent start` does.
#[cfg(unix)]
fn start(name: &str, manager: u32, line: &str) -> Launch {
    Launch { cwd: None, name: Some(name.into()), input: Some(line.into()), parent_pane: Some(manager), idem: None, tab: false }
}

/// Whether the pane takes a place of `max_children` as the cap counts it.
fn at_work(server: &Server, pane: u32) -> bool {
    server.relations(&config::Config::default()).iter().find(|rel| rel.id == pane).is_some_and(Relation::at_work)
}

/// What a start under `manager` is told, with room for one helper at a time (`max_children` of 1).
fn judged(server: &Server, manager: u32) -> Result<(), String> {
    check_orchestration_caps(&orch(1), &server.relations(&config::Config::default()), Some(manager))
}

/// The real interactive shells with no startup files of their own, with the flags that say so: zsh and bash.
#[cfg(unix)]
const REAL_SHELLS: [&str; 2] = ["/bin/zsh -f -i", "/bin/bash --norc --noprofile -i"];

/// The shells of `REAL_SHELLS` that this computer has.
#[cfg(unix)]
fn real_shells() -> Vec<&'static str> {
    REAL_SHELLS.into_iter().filter(|line| line.split(' ').next().is_some_and(|program| Path::new(program).exists())).collect()
}

/// A real interactive shell with no startup files of its own, and the flags that say so: the first of zsh and bash that this computer has.
#[cfg(unix)]
fn real_shell() -> Option<&'static str> {
    real_shells().into_iter().next()
}

/// A shell that takes `seconds` to start: it does nothing for that long, as one that reads a big startup file does (the terminal as the system made
/// it, with its echo on, and the shell in front of it), and then is a real interactive shell. Its first lines let it end at once when it is not run
/// on a terminal, which is how `first_run` pays the system's first look at a new program (macOS holds it back for 0.2 s) before the test starts
/// its clock.
#[cfg(unix)]
pub(super) fn slow_shell(name: &str, seconds: u64) -> Option<String> {
    Some(slow_shell_of(name, seconds, real_shell()?))
}

/// `slow_shell` for each of the real shells that this computer has, with the program's name (`zsh`, `bash`), for a test whose fault is one of a shell's own line editor.
#[cfg(unix)]
pub(super) fn slow_shells(name: &str, seconds: u64) -> Vec<(&'static str, String)> {
    real_shells()
        .into_iter()
        .map(|shell| {
            let program = shell.split(' ').next().and_then(|path| path.rsplit('/').next()).unwrap_or("shell");
            (program, slow_shell_of(&format!("{name}-{program}"), seconds, shell))
        })
        .collect()
}

#[cfg(unix)]
fn slow_shell_of(name: &str, seconds: u64, shell: &str) -> String {
    let dir = scratch::fresh(&format!("slow-shell-{name}"));
    let path = stage::executable(&dir.join("slowshell"), format!("#!/bin/sh\n[ -t 0 ] || exit 0\nsleep {seconds}\nexec {shell}\n"));
    stage::first_run(&path);
    path.to_string_lossy().into_owned()
}

/// Runs `launch` with panes that this thread starts given `shell` in place of the user's.
#[cfg(unix)]
pub(super) fn with_shell<T>(shell: &str, launch: impl FnOnce() -> T) -> T {
    TEST_SHELL.with(|slot| *slot.borrow_mut() = Some(shell.to_string()));
    let out = launch();
    TEST_SHELL.with(|slot| *slot.borrow_mut() = None);
    out
}

/// What `fix94`'s rule says of the pane: its line was typed and the shell was found in front `START_GRACE` or more after it.
#[cfg(unix)]
fn the_old_rule_says_done(server: &Server, pane: u32) -> bool {
    let pane = server.pane(pane).expect("the pane");
    let inner = lock(&pane.inner);
    match (inner.start_typed_at, inner.shell_in_front_at) {
        (Some(typed), Some(seen)) => seen.saturating_duration_since(typed) >= START_GRACE,
        _ => false,
    }
}

/// When, in seconds from `began`, each thing was first seen of one pane.
#[derive(Default, Debug)]
#[cfg(unix)]
struct Seen {
    /// Its line was typed.
    typed: Option<f64>,
    /// `fix94`'s rule would have said done.
    old_rule_done: Option<f64>,
    /// What its line prints was on its screen: the program has run.
    ran: Option<f64>,
    /// The cap stopped counting it, whenever that was.
    freed: Option<f64>,
    /// The cap stopped counting it before its line had run: the fault.
    freed_early: Option<f64>,
}

#[cfg(unix)]
impl Seen {
    fn look(&mut self, server: &Server, pane: u32, prints: &str, began: Instant) {
        let now = began.elapsed().as_secs_f64();
        if self.typed.is_none() {
            let held = server.pane(pane).expect("the pane");
            if lock(&held.inner).start_typed_at.is_some() {
                self.typed = Some(now);
            }
        }
        if self.old_rule_done.is_none() && the_old_rule_says_done(server, pane) {
            self.old_rule_done = Some(now);
        }
        if self.ran.is_none() && server.read(pane, 0, false).is_ok_and(|text| text.contains(prints)) {
            self.ran = Some(now);
        }
        if !at_work(server, pane) {
            self.freed.get_or_insert(now);
            if self.ran.is_none() {
                self.freed_early.get_or_insert(now);
            }
        }
    }
}

/// A helper under `manager` whose line was typed at `typed`, seated by hand with the two looks that `watch_panes` stamps (the pane has no program
/// and no terminal). The keyboard is kept so that nothing the server types into the pane goes nowhere.
fn seated(server: &Server, id: u32, manager: u32, typed: Instant, in_front: Option<Instant>, idle: Option<Instant>) -> mpsc::Receiver<Vec<u8>> {
    let keyboard = server.add_test_pane(id, Some(manager), "zsh", None);
    let pane = server.pane(id).expect("the helper that was just seated");
    let mut inner = lock(&pane.inner);
    inner.start_typed_at = Some(typed);
    inner.shell_in_front_at = in_front;
    inner.shell_idle_at = idle;
    keyboard
}

#[test]
fn a_shell_that_is_only_in_front_is_not_a_program_that_ended_until_it_is_found_idle_or_the_limit_has_run_out() {
    let typed = Instant::now();
    let a_hair_sooner = |wait: Duration| typed + wait - Duration::from_millis(1);
    // Found idle at its prompt the grace after the line, in front as it must be to be idle: the program of the line is over, as it was.
    assert!(line_is_over(Some(typed), Some(typed + START_GRACE), Some(typed + START_GRACE)));
    // A look a hair sooner proves nothing: the shell is idle for the moment between the line arriving and the program being started.
    assert!(!line_is_over(Some(typed), Some(a_hair_sooner(START_GRACE)), Some(a_hair_sooner(START_GRACE))));
    // The mend: in front the whole grace, and far beyond it, but never idle, as a shell that still reads its startup files is. It has not read
    // the line, so the line's program is not over ...
    assert!(!line_is_over(Some(typed), Some(typed + START_GRACE), None));
    assert!(!line_is_over(Some(typed), Some(a_hair_sooner(START_LIMIT)), None));
    // ... until the limit, for a shell that never turns its echo off or never ends its startup.
    assert!(line_is_over(Some(typed), Some(typed + START_LIMIT), None));
    // A last look that found a program in front, or none yet, says nothing; and a pane whose line was never typed is over for no look at all.
    assert!(!line_is_over(Some(typed), None, None));
    assert!(!line_is_over(None, Some(typed + START_LIMIT), Some(typed + START_LIMIT)));
}

#[test]
fn a_helper_whose_shell_was_found_in_front_but_not_idle_takes_its_place_and_one_found_idle_does_not() {
    let server = Server::new_test_server();
    let typed = Instant::now();
    let found = typed + START_GRACE;
    let _keyboards = [
        // In front the grace after its line, as a shell that reads its startup files is: its program has not begun.
        seated(&server, 4710, SEATED_BUSY_MANAGER, typed, Some(found), None),
        // In front and idle the grace after its line: its program has run and ended.
        seated(&server, 4711, SEATED_IDLE_MANAGER, typed, Some(found), Some(found)),
    ];
    let state = |id| lock(&server.pane(id).expect("the pane").inner).agent_state();
    assert_eq!((state(4710), state(4711)), (None, Some(AgentState::Done)));
    assert!(at_work(&server, 4710), "a helper that is still starting takes its place");
    assert!(!at_work(&server, 4711), "a helper whose program is over takes none");
    assert!(judged(&server, SEATED_BUSY_MANAGER).is_err(), "so its Manager has no room for another while its shell reads its startup files");
    assert_eq!(judged(&server, SEATED_IDLE_MANAGER), Ok(()));
}

#[cfg(unix)]
#[test]
fn a_helper_whose_shell_is_slow_to_start_is_at_work_until_its_line_has_run_and_a_line_that_fails_frees_its_place_then() {
    // A start is judged by the caps of this computer first; that they are the usual ones is what the numbers below count on.
    if config::Config::load().0.orchestration != config::OrchestrationConfig::default() {
        println!("SKIPPED: the caps of this computer are not the usual ones, which this test counts on");
        return;
    }
    let Some(shell) = slow_shell("timeline", SLOW_START) else {
        println!("SKIPPED: this computer has neither zsh nor bash to be the shell after the wait");
        return;
    };
    let server = Server::new_test_server();
    start_watching(&server);
    let began = Instant::now();
    // Two helpers whose shells are slow: the line of one runs for long, the line of the other fails at once, so quick that no look of the loop
    // that watches the panes could find it running. Neither says a word (no `cursio status`, no hook).
    let (stays, fails) = with_shell(&shell, || {
        let stays = server.launch(start("stays", STAYS_MANAGER, "sh -c 'echo stays-$((6*7)); sleep 40'\r")).expect("the helper that stays is started");
        let fails = server.launch(start("fails", FAILS_MANAGER, "sh -c 'echo fails-$((6*7)); exit 1'\r")).expect("the helper that fails is started");
        (stays, fails)
    });
    let (mut of_stays, mut of_fails) = (Seen::default(), Seen::default());
    for _ in 0..LOOKS {
        of_stays.look(&server, stays, "stays-42", began);
        of_fails.look(&server, fails, "fails-42", began);
        // Done when both lines have run and the failed one has been let go of, or after the whole of the looks.
        if of_fails.ran.is_some() && of_fails.freed.is_some() && of_stays.ran.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    println!("slow shell ({SLOW_START} s to start), seconds from the start of the helpers:");
    println!("  stays: {of_stays:?}");
    println!("  fails: {of_fails:?}");

    // What the loop was held to: the old rule would have said done long before the lines had run, so that what follows is a case that it got wrong.
    for (name, seen) in [("stays", &of_stays), ("fails", &of_fails)] {
        let (old, ran) = (seen.old_rule_done.unwrap_or(f64::MAX), seen.ran.expect("its line ran"));
        assert!(old < ran, "{name}: the grace of the old rule ran out ({:?} s) before its line ran ({ran:.1} s), or this does not try what it is for", seen.old_rule_done);
        assert!(seen.freed_early.is_none(), "{name}: a helper whose shell has not read its line yet is not an agent that ended, and was let go of at {:?} s", seen.freed_early);
    }
    // A line that runs for long keeps its place.
    assert!(at_work(&server, stays), "a helper whose program runs takes its place");
    assert!(judged(&server, STAYS_MANAGER).is_err(), "and its Manager has no room for another");
    // A line that failed at once, with nothing for a look to find running, is let go of by the next look that finds its shell idle.
    let freed = of_fails.freed.expect("the helper whose line failed is let go of");
    assert!(freed - of_fails.ran.expect("its line ran") < 5.0, "the place is freed within a few looks of the end of the line: ran {:?}, freed {freed:.1}", of_fails.ran);
    assert_eq!(judged(&server, FAILS_MANAGER), Ok(()), "so the next start under its Manager is not refused for its sake");

    for pane in [stays, fails] {
        server.close_subtree(pane);
    }
}

/// What the server sees of a real zsh that reads a slow startup file, as a measurement and a pin of what the rule counts on: the startup file runs an
/// external program (`sleep`) and then waits inside the shell (`zselect`), and before the prompt is drawn the terminal's echo is on, however long that
/// takes, so the shell is in front but is not found idle; at the prompt the echo is off and it is. Whether a program was found in front during the
/// startup is printed: it is what a rule that waited for a program to be seen would have read as the line's own.
#[cfg(unix)]
#[test]
fn a_real_shell_that_reads_a_slow_startup_file_is_found_in_front_but_not_idle_until_its_prompt() {
    if !Path::new("/bin/zsh").exists() {
        println!("SKIPPED: this computer has no zsh");
        return;
    }
    let home = scratch::fresh("slow-startup-zdotdir");
    stage::with_mode(&home.join(".zshrc"), "/bin/sleep 2\nzmodload zsh/zselect\nzselect -t 250\nPROMPT='READY> '\n", 0o644);
    let wrapper = stage::executable(&home.join("zsh-with-a-slow-rc"), format!("#!/bin/sh\n[ -t 0 ] || exit 0\nZDOTDIR={} exec /bin/zsh -i\n", home.display()));
    stage::first_run(&wrapper);
    let server = Server::new_test_server();
    start_watching(&server);
    let began = Instant::now();
    let pane = with_shell(&wrapper.to_string_lossy(), || {
        server.launch(Launch { cwd: None, name: Some("rc".into()), input: None, parent_pane: Some(RC_MANAGER), idem: None, tab: false }).expect("the pane is started")
    });
    let (mut in_front_at_startup, mut idle_at_startup, mut program_at_startup) = (None, None, None);
    let (mut ready, mut idle_at_prompt) = (None, None);
    for _ in 0..LOOKS {
        let now = began.elapsed().as_secs_f64();
        let (front, idle, process) = {
            let held = server.pane(pane).expect("the pane");
            let inner = lock(&held.inner);
            (inner.shell_in_front_at.is_some(), inner.shell_idle_at.is_some(), inner.process.clone())
        };
        if ready.is_none() && server.read(pane, 0, false).is_ok_and(|text| text.contains("READY>")) {
            ready = Some(now);
        }
        if ready.is_none() {
            if front {
                in_front_at_startup.get_or_insert(now);
            } else if !procinfo::is_shell(&process) && program_at_startup.is_none() {
                program_at_startup = Some((now, process));
            }
            if idle {
                idle_at_startup.get_or_insert(now);
            }
        } else if idle {
            idle_at_prompt.get_or_insert(now);
        }
        // Done when the prompt has been found idle, or a few looks of the loop after it was drawn.
        if idle_at_prompt.is_some() || ready.is_some_and(|at| now - at > 4.0) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    println!(
        "slow zshrc: shell first found in front at {in_front_at_startup:?}, idle during the startup at {idle_at_startup:?}, a program first found in front \
         during the startup {program_at_startup:?}, prompt drawn at {ready:?}, found idle at the prompt at {idle_at_prompt:?}"
    );
    let ready = ready.expect("the prompt was drawn");
    assert!(in_front_at_startup.is_some(), "the shell was found in front while it read its startup file, which is why in front is no proof");
    // The look that finds the echo off may come a few milliseconds before the poll of this loop finds the prompt on the screen, and no more.
    assert!(
        idle_at_startup.is_none_or(|at| ready - at < 0.5),
        "found idle at {idle_at_startup:?} s while its startup file was still being read, and the prompt came at {ready:.1} s"
    );
    assert!(idle_at_prompt.is_some(), "the shell at its prompt is found idle");
    server.close_subtree(pane);
}

#[test]
fn a_shell_in_front_of_a_pane_with_no_echo_flag_is_idle_when_it_answered_the_line_and_has_been_quiet_since() {
    // A terminal that has the flag says it, and what the pane printed adds nothing to that.
    assert!(shell_is_idle(true, true, None));
    assert!(shell_is_idle(true, true, Some(Duration::ZERO)));
    // A pseudo-console has none, so what the pane printed since the line was typed tells. Nothing yet: a shell that reads its startup files has not read the line.
    assert!(!shell_is_idle(true, false, None));
    assert!(!shell_is_idle(true, false, Some(SHELL_QUIET - Duration::from_millis(1))), "a shell that printed a moment ago may still be drawing its prompt");
    assert!(shell_is_idle(true, false, Some(SHELL_QUIET)));
    assert!(shell_is_idle(true, false, Some(START_LIMIT)));
    // A program in front is no shell at its prompt, however quiet it is or whatever the flag says.
    assert!(!shell_is_idle(false, false, Some(START_LIMIT)));
    assert!(!shell_is_idle(false, true, None));
    // The quiet that settles it is shorter than the grace, so that the grace is what a pane waits and not the limit.
    const { assert!(SHELL_QUIET.as_millis() < START_GRACE.as_millis()) };
}

#[test]
fn a_pane_has_been_quiet_since_its_line_only_for_what_it_printed_after_the_line_was_typed() {
    let server = Server::new_test_server();
    let typed = Instant::now();
    let _keyboard = seated(&server, 4712, SEATED_BUSY_MANAGER, typed, None, None);
    let pane = server.pane(4712).expect("the pane that was just seated");
    let quiet = || lock(&pane.inner).quiet_since_the_line();
    // What it printed was before the line: it has said nothing since, which is no quiet.
    lock(&pane.inner).printed = typed.checked_sub(Duration::from_secs(1)).unwrap_or(typed);
    assert_eq!(quiet(), None);
    // After the line it printed, and the quiet is how long ago.
    lock(&pane.inner).printed = typed + Duration::from_millis(1);
    assert!(quiet().is_some_and(|quiet| quiet < Duration::from_secs(60)));
    // A pane that was started with no line has none to be quiet since.
    lock(&pane.inner).start_typed_at = None;
    assert_eq!(quiet(), None);
}

#[test]
fn a_pane_that_waits_for_a_line_at_the_start_of_a_row_is_no_shell_at_its_prompt_however_quiet_it_is() {
    use super::light_tests::{feed, pane_of, say};
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 4713, 1_000, 40, 10);
    let typed = Instant::now();
    {
        let mut inner = lock(&pane.inner);
        inner.start_typed_at = Some(typed);
        inner.printed = typed + Duration::from_millis(1);
    }
    let quiet = || lock(&pane.inner).quiet_at_a_prompt();
    let says = |text: &str| {
        let mut out = Vec::new();
        say(&mut out, text);
        feed(&pane, &out);
    };
    // A program that ran inside the shell, as a batch file does, and wrote its last line: it waits for the next at the start of a row.
    says("C:\\work>start.cmd\r\nREADY\r\nGOT [hello there]\r\n");
    assert_eq!(quiet(), None, "nothing is drawn before the cursor, so it is no prompt that has been drawn again");
    // The shell, back at its prompt: the cursor stands behind what it drew.
    says("C:\\work>");
    assert!(quiet().is_some_and(|quiet| quiet < Duration::from_secs(60)), "the cursor is behind the prompt, and the quiet is how long ago the pane printed");
    // And once more a line that nobody answers: the next row is empty again.
    says("\r\n");
    assert_eq!(quiet(), None);
}

#[test]
fn on_a_pane_with_no_echo_flag_the_start_line_is_over_by_the_grace_once_the_shell_answered_it_and_not_only_by_the_limit() {
    let typed = Instant::now();
    let found = typed + START_GRACE;
    // What the look that `watch_panes` makes the grace after the line stamps on a pseudo-console: the shell in front, and the pane quiet since it answered the line.
    let idle = shell_is_idle(true, false, Some(SHELL_QUIET)).then_some(found);
    assert!(line_is_over(Some(typed), Some(found), idle), "the program of the line is over after the grace, not after the limit");
    // A shell that printed nothing since the line (still at its startup files) is not idle, and the limit is what ends the wait, as it always was.
    let idle = shell_is_idle(true, false, None).then_some(found);
    assert!(!line_is_over(Some(typed), Some(found), idle));
    assert!(line_is_over(Some(typed), Some(typed + START_LIMIT), idle));
}
