//! The first run of the native program of an adapter (fix143, i1).
//!
//! A program that npm has just written to the disk is looked at by the system the first time it runs, which cost 10.0 s for Codex's `codex` and 7.6 s for
//! Claude Code's `claude` on a loaded Mac (1.34 s on a quiet one) and 0.05 s the second time. The first Thread of the agent paid it. So an install that
//! puts a NEW folder in place runs the ONE program that the agent's card names, once, with `--version`, in the background, nicer than the window, with a
//! clock that ends it, and writes `NAME.warmed`. The program here is a stand-in that says when it began and when it ended, and waits at a gate (a named
//! pipe) for the test to let it go, so that nothing in these tests is told by how long a thing took.

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// A stand-in `npm`: it puts the package where `--prefix` says and, for the agent whose card names a native program, that program too, copied from
/// the stand-in that lies beside it (`program`) to the place that `native.AGENT` says. It does what files beside it tell it (`latest`, `fail`).
#[cfg(unix)]
const NPM: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$@" >> "$here/log"
if [ -f "$here/fail" ]; then cat "$here/fail" >&2; exit 1; fi
case "$1" in
  view) cat "$here/latest"; exit 0 ;;
  install)
    shift
    prefix=""; spec=""
    while [ $# -gt 0 ]; do
      case "$1" in
        --prefix) prefix="$2"; shift 2 ;;
        --*) shift ;;
        *) spec="$1"; shift ;;
      esac
    done
    pkg="${spec%@*}"
    ver="${spec##*@}"
    if [ "$ver" = latest ]; then ver=$(cat "$here/latest"); fi
    dir="$prefix/node_modules/$pkg"
    mkdir -p "$dir/dist"
    printf '{"name":"%s","version":"%s","bin":"dist/index.js"}' "$pkg" "$ver" > "$dir/package.json"
    echo "// stand-in $ver" > "$dir/dist/index.js"
    case "$pkg" in
      *codex-acp) agent=codex ;;
      *claude-agent-acp) agent=claude ;;
      *) agent="" ;;
    esac
    if [ -n "$agent" ] && [ -f "$here/native.$agent" ]; then
      target="$prefix/node_modules/$(cat "$here/native.$agent")"
      mkdir -p "$(dirname "$target")"
      cp "$here/program" "$target"
      chmod 755 "$target"
    fi
    exit 0 ;;
esac
exit 3
"#;

/// What the stand-in native program does.
#[derive(Clone, Copy)]
#[cfg(unix)]
enum Program {
    /// Says it began, says a lot to its output and its error (300 KB each: more than a pipe that nobody reads holds), says it ended.
    Quick,
    /// Says it began, waits at the gate, says it ended.
    Gated,
    /// Says it began and never ends by itself.
    Hung,
}

#[cfg(unix)]
fn program_text(kind: Program, runs: &Path, gate: &Path) -> String {
    let (runs, gate) = (runs.display(), gate.display());
    let head = format!("#!/bin/sh\necho \"start $$ $*\" >> '{runs}'\n");
    match kind {
        Program::Quick => format!(
            "{head}i=0\nwhile [ $i -lt 3000 ]; do echo \"0123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789\"; echo \"0123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789\" >&2; i=$((i+1)); done\necho \"end $$\" >> '{runs}'\n"
        ),
        Program::Gated => format!("{head}IFS= read -r line < '{gate}'\necho \"end $$\" >> '{runs}'\n"),
        Program::Hung => format!("{head}exec sleep 600\n"),
    }
}

#[cfg(unix)]
fn make_gate(path: &Path) {
    let name = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: a name that was just made, and a mode.
    let made = unsafe { libc::mkfifo(name.as_ptr(), 0o600) };
    assert_eq!(made, 0, "the gate: {}", io::Error::last_os_error());
}

/// Lets the program at the gate go on. The gate is opened for writing without waiting: it opens only when the program is there to read it, so a
/// program that has not come to it yet is tried again until it has (the test never waits on the pipe itself, which would hang for good).
#[cfg(unix)]
fn let_go(gate: &Path, within: Duration) -> bool {
    let until = Instant::now() + crate::testkit::slack_for(within);
    loop {
        match OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(gate) {
            Ok(mut file) => return file.write_all(b"go\n").is_ok(),
            Err(_) if Instant::now() < until => std::thread::sleep(Duration::from_millis(5)),
            Err(_) => return false,
        }
    }
}

#[cfg(unix)]
fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there.
    unsafe { libc::kill(pid, 0) == 0 }
}

#[cfg(unix)]
fn nice_of(pid: libc::id_t) -> Option<i32> {
    // SAFETY: only reads the priority of a process; -1 is what a process that is gone gives, and nothing here has a nice of -1.
    let nice = unsafe { libc::getpriority(libc::PRIO_PROCESS, pid) };
    (nice != -1).then_some(nice)
}

/// Where the card says the program of this agent is, for the machine that runs the test.
#[cfg(unix)]
fn card_path(agent: &str) -> &'static str {
    vendors::by_key(agent)
        .unwrap()
        .spec()
        .acp_quirks
        .native_program(std::env::consts::OS, std::env::consts::ARCH)
        .expect("the card names no native program for this machine: add its row, or this test cannot say what it should")
}

/// The adapter with no version pinned: the first run of what an install puts in place is the same whatever the version is. Mended to the new fact of
/// fix153 t1: the cards pin their adapter now, and these tests install "the newest" (`latest`, 0.9.1 here) and name its folder.
#[cfg(unix)]
fn adapter(name: &str) -> Adapter {
    Adapter { pin: None, ..known().into_iter().find(|adapter| adapter.name == name).unwrap() }
}

/// A computer with a stand-in `npx`, `node`, `npm` and native program, and a folder of the adapters.
#[cfg(unix)]
struct Machine {
    root: Scratch,
    bin: PathBuf,
    gate: PathBuf,
    runs: PathBuf,
    gated: bool,
}

#[cfg(unix)]
impl Machine {
    #[cfg(unix)]
    fn new(name: &str, kind: Program) -> Machine {
        let root = Scratch::new(name);
        root.create();
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        stage::executable(&bin.join("npx"), "#!/bin/sh\nexit 0\n");
        stage::executable(&bin.join("node"), "#!/bin/sh\nexit 0\n");
        stage::executable(&bin.join("npm"), NPM);
        fs::write(bin.join("latest"), "0.9.1").unwrap();
        let (gate, runs) = (root.join("gate"), root.join("runs"));
        make_gate(&gate);
        stage::executable(&bin.join("program"), program_text(kind, &runs, &gate));
        Machine { root, bin, gate, runs, gated: matches!(kind, Program::Gated) }
    }

    /// The package of this agent brings its native program, as the card says it does.
    fn with_program_of(self, agent: &str) -> Machine {
        fs::write(self.bin.join(format!("native.{agent}")), card_path(agent)).unwrap();
        self
    }

    fn w(&self) -> Where {
        Where { home: self.root.join("adapters"), path: self.bin.clone().into() }
    }

    fn asked(&self, verb: &str) -> usize {
        fs::read_to_string(self.bin.join("log")).unwrap_or_default().lines().filter(|line| line.split_whitespace().next() == Some(verb)).count()
    }

    fn lines(&self) -> Vec<String> {
        fs::read_to_string(&self.runs).unwrap_or_default().lines().map(str::to_string).collect()
    }

    /// The first line that begins with `word`, waited for as long as it takes (the program is started by a thread that nothing here joins).
    fn wait_for(&self, word: &str) -> String {
        let until = Instant::now() + Duration::from_secs(120);
        loop {
            if let Some(line) = self.lines().into_iter().find(|line| line.split_whitespace().next() == Some(word)) {
                return line;
            }
            assert!(Instant::now() < until, "the program never said `{word}`: {:?}", self.lines());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn program_in(&self, folder: &str, agent: &str) -> PathBuf {
        self.root.join("adapters").join(folder).join("node_modules").join(card_path(agent))
    }
}

#[cfg(unix)]
impl Drop for Machine {
    /// A test that fails while the program waits at the gate does not leave it there for good: one that began and did not end is let go.
    #[cfg(unix)]
    fn drop(&mut self) {
        let said = |word: &str| self.lines().iter().filter(|line| line.split_whitespace().next() == Some(word)).count();
        if self.gated && said("start") > said("end") {
            let _ = let_go(&self.gate, Duration::from_secs(2));
        }
    }
}

#[cfg(unix)]
fn pid_of(line: &str) -> i32 {
    line.split_whitespace().nth(1).and_then(|word| word.parse().ok()).unwrap_or_else(|| panic!("no process number in `{line}`"))
}

#[test]
fn the_card_names_one_file_of_the_package_for_each_machine_and_pi_names_none() {
    let places = |agent: &str| -> Vec<Option<&'static str>> {
        let quirks = vendors::by_key(agent).unwrap().spec().acp_quirks;
        [("macos", "aarch64"), ("macos", "x86_64"), ("linux", "x86_64"), ("linux", "aarch64"), ("windows", "x86_64"), ("macos", "riscv64")]
            .iter()
            .map(|(os, arch)| quirks.native_program(os, arch))
            .collect()
    };
    assert_eq!(
        places("codex"),
        [
            Some("@openai/codex-darwin-arm64/vendor/aarch64-apple-darwin/bin/codex"),
            Some("@openai/codex-darwin-x64/vendor/x86_64-apple-darwin/bin/codex"),
            Some("@openai/codex-linux-x64/vendor/x86_64-unknown-linux-musl/bin/codex"),
            Some("@openai/codex-linux-arm64/vendor/aarch64-unknown-linux-musl/bin/codex"),
            None,
            None,
        ]
    );
    assert_eq!(
        places("claude"),
        [
            Some("@anthropic-ai/claude-agent-sdk-darwin-arm64/claude"),
            Some("@anthropic-ai/claude-agent-sdk-darwin-x64/claude"),
            Some("@anthropic-ai/claude-agent-sdk-linux-x64/claude"),
            Some("@anthropic-ai/claude-agent-sdk-linux-arm64/claude"),
            None,
            None,
        ]
    );
    assert!(places("pi").iter().all(Option::is_none), "pi's package brings no native program");
    for card in vendors::VendorId::ALL {
        if !["claude", "codex"].contains(&card.spec().key) {
            assert!(places(card.spec().key).iter().all(Option::is_none), "{}: an agent that goes through no package names no program", card.spec().key);
        }
    }
    for path in places("codex").into_iter().chain(places("claude")).flatten() {
        assert!(Path::new(path).components().all(|part| matches!(part, Component::Normal(_))), "{path}: a path inside the package, never a way out of it");
    }
}

#[cfg(unix)]
#[test]
fn only_the_file_the_card_names_is_taken_of_a_folder_that_holds_other_programs_too() {
    let machine = Machine::new("adapters_warm_only_one", Program::Quick);
    let (w, codex) = (machine.w(), adapter("codex"));
    let folder = "codex-0.9.1";
    let wanted = card_path("codex");
    let bin = w.home.join(folder).join("node_modules").join(wanted).parent().unwrap().to_path_buf();
    fs::create_dir_all(&bin).unwrap();
    for name in ["codex", "codex-voice-host", "codex-code-mode-host"] {
        stage::executable(&bin.join(name), "#!/bin/sh\nexit 0\n");
    }
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    assert_eq!(native_program_in(&w.home, folder, &codex, os, arch), Some(bin.join("codex")), "the one the card names, and no other of the folder");
    // A file that is there and cannot be run is none, and so is the one that is not there.
    crate::os_fs::set_mode(&bin.join("codex"), 0o644).unwrap();
    assert_eq!(native_program_in(&w.home, folder, &codex, os, arch), None, "not a program");
    fs::remove_file(bin.join("codex")).unwrap();
    assert_eq!(native_program_in(&w.home, folder, &codex, os, arch), None, "the hosts beside it are never taken in its place");
    // An agent whose card names none has none, whatever lies in its folder.
    assert_eq!(native_program_in(&w.home, "pi-1.0.0", &adapter("pi"), os, arch), None);
}

#[cfg(unix)]
#[test]
fn an_install_that_puts_a_new_folder_in_place_runs_its_native_program_once_with_version_after_it_and_does_not_wait_for_it() {
    let machine = Machine::new("adapters_warm_background", Program::Gated).with_program_of("codex");
    let (w, codex) = (machine.w(), adapter("codex"));
    let own_before = nice_of(0).unwrap();
    let folder = ensure(&w, &codex, &mut |_| {});
    assert_eq!(folder, Ok("codex-0.9.1".to_string()), "the install's result is back");
    // The program runs on a thread of its own, and waits at the gate: it is still going while the result is in hand.
    let began = machine.wait_for("start");
    let pid = pid_of(&began);
    assert!(alive(pid), "the install's result is back BEFORE the program ends: it waits at the gate, so it cannot have ended: {:?}", machine.lines());
    assert!(began.ends_with("--version"), "once, with `--version` and nothing else: {began}");
    assert_eq!(fs::read_to_string(w.home.join("codex.warmed")).unwrap().trim(), "codex-0.9.1", "the mark says which version was done");
    // At the lower priority of what nobody waits for: as much nicer than this process as an install ahead, as far as 19 allows. The window is not always at 0 (the gate runs the tests at 19)
    // and its own may be moved while a run goes on, so it is read before the install and here, either answer is the right one, and the priority is looked at until the window has set it.
    let own = nice_of(0).unwrap();
    let wanted = [(own_before + NICE_AHEAD).min(19), (own + NICE_AHEAD).min(19)];
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    let mut seen = nice_of(pid as libc::id_t);
    while !seen.is_some_and(|nice| wanted.contains(&nice)) {
        assert!(
            alive(pid) && Instant::now() < until,
            "the program (process {pid}, {}) has the priority {seen:?}, not {wanted:?}: the window's own was {own_before} before the install and {own} after it",
            if alive(pid) { "still there" } else { "gone" }
        );
        std::thread::sleep(Duration::from_millis(5));
        seen = nice_of(pid as libc::id_t);
    }
    assert!(let_go(&machine.gate, Duration::from_secs(60)));
    machine.wait_for("end");
    assert_eq!(machine.lines().len(), 2, "one run, one start and one end: {:?}", machine.lines());
    assert_eq!(machine.asked("install"), 1);
}

#[cfg(unix)]
#[test]
fn the_look_of_the_day_that_installs_a_newer_folder_runs_its_program_too_and_the_old_mark_is_replaced() {
    let machine = Machine::new("adapters_warm_update", Program::Quick).with_program_of("claude");
    let (w, claude) = (machine.w(), adapter("claude"));
    fs::write(machine.bin.join("latest"), "0.9.1").unwrap();
    assert_eq!(ensure(&w, &claude, &mut |_| {}), Ok("claude-0.9.1".to_string()));
    machine.wait_for("end");
    assert_eq!(fs::read_to_string(w.home.join("claude.warmed")).unwrap().trim(), "claude-0.9.1");
    fs::write(machine.bin.join("latest"), "0.9.2").unwrap();
    assert_eq!(update(&w, &claude, SystemTime::now(), true, &mut |_| {}), Ok(Looked::Installed("claude-0.9.2".into())));
    let until = Instant::now() + Duration::from_secs(120);
    while machine.lines().iter().filter(|line| line.starts_with("end")).count() < 2 {
        assert!(Instant::now() < until, "the newer folder's program never ran: {:?}", machine.lines());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(fs::read_to_string(w.home.join("claude.warmed")).unwrap().trim(), "claude-0.9.2", "the mark names the newer version, once for each version");
}

#[cfg(unix)]
#[test]
fn a_program_that_says_a_great_deal_is_not_held_by_what_it_says() {
    // Its words go nowhere: a pipe that nobody reads would hold it at its first 64 KB for good, and the thread that waits for it would wait for the clock.
    let machine = Machine::new("adapters_warm_output", Program::Quick).with_program_of("codex");
    let (w, codex) = (machine.w(), adapter("codex"));
    let program = {
        assert_eq!(ensure(&w, &codex, &mut |_| {}), Ok("codex-0.9.1".to_string()));
        machine.wait_for("end");
        machine.program_in("codex-0.9.1", "codex")
    };
    assert_eq!(warm_run(&program, Duration::from_secs(120)), Warmed::Ended, "ended by itself, not by the clock");
    assert_eq!(machine.lines().iter().filter(|line| line.starts_with("end")).count(), 2);
}

#[cfg(unix)]
#[test]
fn a_program_that_never_ends_is_ended_when_the_clock_runs_out_and_nothing_of_it_is_left() {
    let machine = Machine::new("adapters_warm_hung", Program::Hung).with_program_of("codex");
    let (w, codex) = (machine.w(), adapter("codex"));
    // The install only puts the program in place here; the first run is the one that the test makes with its own clock (the seam: the clock is an argument, and the
    // install passes `WARM_WITHIN`). The install's own run is the same stand-in, ended by the clock of a minute or by the end of the test.
    assert_eq!(ensure(&w, &codex, &mut |_| {}), Ok("codex-0.9.1".to_string()));
    let first = machine.wait_for("start");
    let program = machine.program_in("codex-0.9.1", "codex");
    let begun = Instant::now();
    assert_eq!(warm_run(&program, Duration::from_millis(300)), Warmed::Killed, "still going after the clock: ended");
    assert!(begun.elapsed() < Duration::from_secs(60), "the clock ended it, the program's own 600 s did not");
    let own_starts: Vec<String> = machine.lines().into_iter().filter(|line| line.starts_with("start")).collect();
    let pid = own_starts.iter().map(|line| pid_of(line)).find(|pid| *pid != pid_of(&first)).expect("the second run began");
    assert!(!alive(pid), "the program that the clock ended is gone, and reaped");
    // The run of the install itself is ended by the same clock when it runs out; here it is ended by hand so that nothing outlives the test.
    // SAFETY: the group of a program that this test's own warm-up made.
    unsafe { libc::kill(-pid_of(&first), libc::SIGKILL) };
}

#[cfg(unix)]
#[test]
fn nothing_is_run_when_the_direct_start_is_off_or_the_file_is_not_there_or_the_card_names_none_and_nothing_is_marked() {
    let machine = Machine::new("adapters_warm_nothing", Program::Quick).with_program_of("codex");
    let (w, codex, pi) = (machine.w(), adapter("codex"), adapter("pi"));
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    let folder = "codex-0.9.1";
    let program = machine.program_in(folder, "codex");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    stage::executable(&program, "#!/bin/sh\nexit 0\n");
    assert_eq!(claim_warm(&w, &codex, folder, os, arch, true), None, "the person turned the direct start off (`CURSIO_ADAPTERS=npx`)");
    assert!(!w.home.join("codex.warmed").exists(), "and nothing was said on the disk");
    assert_eq!(claim_warm(&w, &codex, "codex-0.9.2", os, arch, false), None, "a folder that has no such file");
    assert_eq!(claim_warm(&w, &codex, folder, "windows", "x86_64", false), None, "a machine that the card names no program for");
    assert_eq!(claim_warm(&w, &pi, "pi-1.0.0", os, arch, false), None, "an agent whose package has none");
    assert!(!w.home.join("codex.warmed").exists() && !w.home.join("pi.warmed").exists(), "nothing was marked for any of them");
    assert_eq!(claim_warm(&w, &codex, folder, os, arch, false), Some(program), "and the one that can be run is claimed");
    assert!(machine.lines().is_empty(), "claiming runs nothing: {:?}", machine.lines());
}

#[cfg(unix)]
#[test]
fn it_is_done_once_for_each_version_whoever_asks_again_after_a_restart_too() {
    let machine = Machine::new("adapters_warm_once", Program::Quick).with_program_of("codex");
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    let folder = "codex-0.9.1";
    let w = machine.w();
    let program = machine.program_in(folder, "codex");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    stage::executable(&program, "#!/bin/sh\nexit 0\n");
    let codex = adapter("codex");
    assert_eq!(claim_warm(&w, &codex, folder, os, arch, false), Some(program.clone()));
    // A restart knows nothing of the one before it but what is on the disk.
    let again = Where { home: w.home.clone(), path: w.path.clone() };
    assert_eq!(claim_warm(&again, &adapter("codex"), folder, os, arch, false), None, "the mark says this version was done");
    // A newer version is another folder, and is not the one that was marked.
    let newer = "codex-0.9.2";
    let next = machine.program_in(newer, "codex");
    fs::create_dir_all(next.parent().unwrap()).unwrap();
    stage::executable(&next, "#!/bin/sh\nexit 0\n");
    assert_eq!(claim_warm(&again, &codex, newer, os, arch, false), Some(next));
}

#[cfg(unix)]
#[test]
fn an_install_that_failed_or_a_folder_that_was_already_chosen_runs_nothing_and_marks_nothing() {
    let machine = Machine::new("adapters_warm_failed", Program::Quick).with_program_of("codex");
    let (w, codex) = (machine.w(), adapter("codex"));
    fs::write(machine.bin.join("fail"), "offline").unwrap();
    assert!(ensure(&w, &codex, &mut |_| {}).is_err(), "npm could not install it");
    assert!(!w.home.join("codex.warmed").exists(), "no mark for an install that failed");
    assert!(machine.lines().is_empty(), "{:?}", machine.lines());
    fs::remove_file(machine.bin.join("fail")).unwrap();
    assert_eq!(ensure(&w, &codex, &mut |_| {}), Ok("codex-0.9.1".to_string()));
    machine.wait_for("end");
    // The folder is chosen now: a start that finds it installs nothing and so claims nothing (the mark is taken away, and a claim would write it again).
    fs::remove_file(w.home.join("codex.warmed")).unwrap();
    let installs = machine.asked("install");
    assert_eq!(ensure(&w, &codex, &mut |_| {}), Ok("codex-0.9.1".to_string()));
    assert_eq!(machine.asked("install"), installs, "nothing was installed again");
    assert!(!w.home.join("codex.warmed").exists(), "a folder that was already chosen is not claimed");
    assert_eq!(machine.lines().iter().filter(|line| line.starts_with("start")).count(), 1, "and its program was run the once: {:?}", machine.lines());
}

#[cfg(unix)]
#[test]
fn the_mark_of_a_folder_that_is_gone_is_taken_away_with_it_and_the_folder_put_in_place_again_is_run_again() {
    let machine = Machine::new("adapters_warm_tidy", Program::Quick).with_program_of("codex");
    let (w, codex) = (machine.w(), adapter("codex"));
    assert_eq!(ensure(&w, &codex, &mut |_| {}), Ok("codex-0.9.1".to_string()));
    machine.wait_for("end");
    tidy_at(&w.home, &codex, SystemTime::now());
    assert!(w.home.join("codex.warmed").exists(), "the folder is there: its mark stays");
    // A person (or a failed start) took the folder away; what is installed again is new on the disk, and the system looks at it again.
    fs::remove_dir_all(w.home.join("codex-0.9.1")).unwrap();
    remove_pointer(&w.home, "codex", "current");
    tidy_at(&w.home, &codex, SystemTime::now());
    assert!(!w.home.join("codex.warmed").exists(), "the mark went with its folder");
    assert_eq!(ensure(&w, &codex, &mut |_| {}), Ok("codex-0.9.1".to_string()));
    let until = Instant::now() + Duration::from_secs(120);
    while machine.lines().iter().filter(|line| line.starts_with("end")).count() < 2 {
        assert!(Instant::now() < until, "the folder that was put in place again was not run: {:?}", machine.lines());
        std::thread::sleep(Duration::from_millis(5));
    }
}
