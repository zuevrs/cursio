//! A quiet line on the error output while the adapter of an agent is put on this computer for the first time (`fix127`, r2).
//!
//! A Thread's wire is told the seconds that go by (`chat::Event::Preparing`), and its line says `Getting Claude Code ready (first time only)… 41s`.
//! A person at a shell who runs `cursio acp --list` (or `cursio acp -- claude`) has no Thread, and the first run waited a hundred seconds with no
//! word at all (the real run of 2026-10-28). This is the same line (`adapters::preparing_line`, the one place for the words), from the second that
//! the Thread starts to count at, at most once a second, and one line when the install is over. It is no progress bar: on a terminal the line is
//! written over where it stands, and where the error output is a file or a pipe each second is a line of its own with nothing in it that a
//! terminal would act on. What the program prints on its output (the sessions, as JSON) is not touched: nothing here is given that output.
//!
//! The window asks `cursio acp --list` in the background too, and reads the last line of its error output as the reason for an empty list
//! (`asked::reason_of`). It asks only the agents of the chat list that keep no session files that it reads itself (Cursor Agent, OpenCode, dsh and
//! the like; never Claude Code, Codex, omp or pi, since build164 s1 took their `Load` rows away), which go through no adapter and so never say
//! these lines; `no_agent_the_window_asks_goes_through_an_adapter` pins that.

use std::io::{IsTerminal, Write};
use std::path::Path;
use std::time::Duration;

use crate::adapters::{self, Ready, Where};

/// The longest line that is said: the words of a failure are one line and are cut like any other that is shown.
const LONGEST: usize = 200;

/// What is said while an adapter is put on this computer, and when it is over.
pub(in crate::acp) struct Quiet<'a> {
    out: &'a mut dyn Write,
    /// The error output is a screen that takes a line that is written over (`\r` and an erase), not a file or a pipe.
    tty: bool,
    /// The count is told from this many seconds on.
    from: u32,
    /// The adapter that is being put here, and how long the person has waited for it.
    who: String,
    waited: Duration,
    /// The install began (a person waits), and a line of the count was said, which on a screen stands there until the end is said.
    began: bool,
    told: bool,
    /// The last line that was said: a line is said once, so a ladder that keeps `1m` for a whole minute says it once and not sixty times.
    last: Option<String>,
}

impl<'a> Quiet<'a> {
    pub(in crate::acp) fn new(out: &'a mut dyn Write, tty: bool, from: u32) -> Quiet<'a> {
        Quiet { out, tty, from, who: String::new(), waited: Duration::ZERO, began: false, told: false, last: None }
    }

    /// The install of `who`'s adapter has gone on for `waited`: nothing before `from` seconds, and then the Thread's own line, said again when it
    /// is not the same (so, at most once a second).
    pub(in crate::acp) fn tell(&mut self, who: &str, waited: Duration) {
        self.began = true;
        self.who = who.to_string();
        self.waited = waited;
        let secs = waited.as_secs().min(u64::from(u32::MAX)) as u32;
        if secs < self.from {
            return;
        }
        let line = plain(&adapters::preparing_line(who, secs));
        // The Thread's line says the time in the ladder of `elapsed` (`59s`, then `1m` for a minute), and a second that does not change it
        // changes nothing: it is not said again, on a screen and in a file alike.
        if self.last.as_deref() == Some(line.as_str()) {
            return;
        }
        let _ = if self.tty { write!(self.out, "\r\x1b[2K{line}") } else { writeln!(self.out, "{line}") };
        self.last = Some(line);
        let _ = self.out.flush();
        self.told = true;
    }

    /// The install is over. When it was waited for long enough to be told, one line says it is done (`direct`: the adapter is on this computer
    /// and starts from there); when it did not come to that, the words of why are the error's own (`why`), also for an install that failed in
    /// less time than it takes to be counted. An adapter that was there already, and a quick install that worked, say nothing.
    pub(in crate::acp) fn over(&mut self, direct: bool, why: Option<&str>) {
        let line = match (direct, why) {
            (true, _) if self.told => Some(format!("{} is ready (took {})", self.who, crate::elapsed::took(self.waited))),
            (false, Some(why)) if self.began => Some(why.to_string()),
            _ => None,
        };
        let line = line.map(|line| plain(&line));
        let end = if self.tty { "\r\n" } else { "\n" };
        let _ = match (self.tty && self.told, line) {
            // A line of the count stands on the screen: the end is written over it.
            (true, Some(line)) => write!(self.out, "\r\x1b[2K{line}{end}"),
            (true, None) => write!(self.out, "{end}"),
            (false, Some(line)) => write!(self.out, "{line}{end}"),
            (false, None) => Ok(()),
        };
        let _ = self.out.flush();
        self.told = false;
    }
}

/// A line of words for a person, in one line: what a terminal would act on (an escape, a bell, a line break) is left out, and it is cut whole.
fn plain(words: &str) -> String {
    let one: String = words.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
    let one = one.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::graphemes::head(&one, LONGEST).to_string()
}

/// Whether the error output is a screen that takes a line written over: a terminal, which is not a dumb one.
pub(in crate::acp) fn stderr_is_a_screen() -> bool {
    std::io::stderr().is_terminal() && !std::env::var("TERM").is_ok_and(|term| term == "dumb")
}

/// What a person at a shell is told while the program of the agent is spawned, which takes seconds on a slow computer and left the screen blank: `Starting NAME…`, with the name that the agent
/// has in the window where its card knows the command or the name of the pane, else the name that the pane is called, else the program's own file name, else `the agent`.
pub(in crate::acp) fn starting_line(command: &[String], name: Option<&str>) -> String {
    let named = name.map(str::trim).filter(|name| !name.is_empty());
    let who = crate::accounts::product_for_command(command, named.unwrap_or_default())
        .map(|product| product.name().to_string())
        .or_else(|| named.map(str::to_string))
        .or_else(|| command.first().and_then(|program| Path::new(program).file_name()).map(|file| file.to_string_lossy().into_owned()))
        .map(|who| plain(&who))
        .filter(|who| !who.is_empty())
        .unwrap_or_else(|| "the agent".to_string());
    format!("Starting {who}\u{2026}")
}

/// Says `starting_line` on `out`, as one line: with a carriage return on a screen, whose keys are read raw, and a plain line break in a file or a pipe.
pub(in crate::acp) fn say_starting(out: &mut dyn Write, tty: bool, command: &[String], name: Option<&str>) {
    let end = if tty { "\r\n" } else { "\n" };
    let _ = write!(out, "{}{end}", starting_line(command, name));
    let _ = out.flush();
}

/// Makes the adapter of `command` ready where `w` says, as a Thread's start does (`direct::prepare`), and tells a person who waits for it on
/// `err`. What is not an adapter from a package costs nothing and says nothing.
pub(in crate::acp) fn make_ready_telling(w: &Where, command: &[String], err: &mut dyn Write, tty: bool, from: u32) -> Ready {
    let mut quiet = Quiet::new(err, tty, from);
    let ready = adapters::make_ready_in(w, command, &mut |adapter, waited| quiet.tell(adapter.display, waited));
    match &ready {
        Ready::Direct(_) => quiet.over(true, None),
        Ready::Npx { why } => quiet.over(false, why.as_deref()),
        Ready::Own => quiet.over(false, None),
        // The count ends here and says nothing more: the reason is a line of its own, said once by what ends on it (`ready_or_over`).
        Ready::Stopped(_) => quiet.over(false, None),
    }
    ready
}

/// `make_ready_telling` for the list: `Some(code)` is the end of it. The install failed for a cause that `npx` would meet again (a network that re-signs what it carries, no network, a
/// proxy that wants a sign-in, a registry that refuses, a disk that is full), and going on to the agent would only wait more than a minute for `npx` to say the same or nothing. The reason
/// is on the error output, once, as a line of the list's own (`cursio: acp --list: `, which the window that asked takes off when it shows the last line of it as the reason) in the words
/// that a Thread's own start ends with for it (`direct::stopped_events`), and nothing is started.
pub(in crate::acp) fn ready_or_over(w: &Where, command: &[String], err: &mut dyn Write, tty: bool, from: u32) -> Option<i32> {
    match make_ready_telling(w, command, err, tty, from) {
        Ready::Stopped(stopped) => {
            let _ = writeln!(err, "cursio: acp --list: {}", plain(&stopped.failed.words));
            Some(1)
        }
        _ => None,
    }
}

/// What `cursio acp --list` does before it starts the agent: the adapter that is not on this computer yet is put there, with the quiet line on
/// the error output for the person who waits. The agent then starts from the adapter's folder, as it does for a Thread; `Some(code)` says that the list ends without it (`ready_or_over`).
pub(in crate::acp) fn make_ready_on_stderr(command: &[String]) -> Option<i32> {
    ready_or_over(&Where::here(), command, &mut std::io::stderr(), stderr_is_a_screen(), adapters::COUNT_FROM)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use crate::testkit::scratch::Scratch;
    #[cfg(unix)]
    use crate::testkit::stage;
    use std::sync::{Arc, Mutex};
    #[cfg(unix)]
    use std::time::Instant;

    fn said(out: &[u8]) -> String {
        String::from_utf8(out.to_vec()).expect("words")
    }

    /// A time in milliseconds, so that no fraction is a rounding of a float.
    fn at(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn nothing_is_said_before_the_third_second_and_a_line_is_said_once_for_each_second_after_it() {
        let out = Shared::default();
        let mut writer = out.clone();
        let mut quiet = Quiet::new(&mut writer, false, adapters::COUNT_FROM);
        for waited in [0, 250, 1500, 2750, 2990] {
            quiet.tell("Claude Code", at(waited));
        }
        assert_eq!(out.text(), "", "the first seconds are the quick installs, and they say nothing");
        // The third second, told again within it, then the fourth, and a late look that skipped to the sixth.
        for waited in [3000, 3250, 3900, 4000, 4400, 6100] {
            quiet.tell("Claude Code", at(waited));
        }
        quiet.over(true, None);
        let text = out.text();
        assert_eq!(
            text.lines().collect::<Vec<_>>(),
            [
                "Getting Claude Code ready (first time only)\u{2026} 3s",
                "Getting Claude Code ready (first time only)\u{2026} 4s",
                "Getting Claude Code ready (first time only)\u{2026} 6s",
                "Claude Code is ready (took 6.1s)",
            ],
            "the words are the Thread's own, a second is said once, and the end is one line"
        );
        assert!(!text.contains(['\x1b', '\r']), "a file or a pipe gets no escape and no carriage return");
    }

    #[test]
    fn a_ladder_that_keeps_one_word_for_a_minute_says_it_once() {
        // Every second of an install past a minute has its own words (`adapters::install_time`), and from the tenth minute `elapsed::took` says whole minutes: `10m` for sixty seconds in a row.
        // Sixty equal lines in a file would be noise, and nothing on a screen, so the one word that holds a minute is said once.
        let out = Shared::default();
        let mut writer = out.clone();
        let mut quiet = Quiet::new(&mut writer, false, 3);
        for secs in 598..=661 {
            quiet.tell("Codex", Duration::from_secs(secs));
        }
        let text = out.text();
        let times: Vec<&str> = text.lines().map(|line| line.rsplit("\u{2026} ").next().unwrap()).collect();
        assert_eq!(times, ["9m 58s", "9m 59s", "10m", "11m"], "{text}");
    }

    #[test]
    fn on_a_terminal_the_one_line_is_written_over_and_ends_with_a_break() {
        let mut out = Vec::new();
        let mut quiet = Quiet::new(&mut out, true, 3);
        for waited in [3000, 4000, 5000] {
            quiet.tell("Codex", at(waited));
        }
        quiet.over(true, None);
        drop(quiet);
        let all = said(&out);
        assert_eq!(all.matches("\r\x1b[2K").count(), 4, "three counts and the end, each written over the line that stands");
        assert!(all.ends_with("\r\x1b[2KCodex is ready (took 5s)\r\n"), "{all:?}");
        assert_eq!(all.matches('\n').count(), 1, "no line is begun that stays: only the end breaks the line");
    }

    #[test]
    fn a_quick_install_and_an_adapter_that_was_there_already_say_nothing_and_a_failure_says_why_in_the_errors_own_words() {
        for tty in [false, true] {
            let mut out = Vec::new();
            let mut quiet = Quiet::new(&mut out, tty, 3);
            // An adapter that is there: the install is never asked for.
            quiet.over(true, None);
            // An install that took two seconds, and worked.
            quiet.tell("pi", at(0));
            quiet.tell("pi", at(2000));
            quiet.over(true, None);
            // Not an adapter at all.
            quiet.over(false, None);
            drop(quiet);
            assert_eq!(said(&out), "", "tty {tty}");
        }
        // An install that failed in a second is told: the person waited, and the program goes on through npx.
        let mut out = Vec::new();
        let mut quiet = Quiet::new(&mut out, false, 3);
        quiet.tell("Codex", at(0));
        quiet.over(false, Some("Codex starts through npx: npm could not get @agentclientprotocol/codex-acp\n\u{1b}[31mEAI_AGAIN\u{7}"));
        drop(quiet);
        assert_eq!(said(&out), "Codex starts through npx: npm could not get @agentclientprotocol/codex-acp [31mEAI_AGAIN\n");
        // Why that is no install at all (an adapter that did not start before) is not told by this: no one waited.
        let mut out = Vec::new();
        let mut quiet = Quiet::new(&mut out, false, 3);
        quiet.over(false, Some("the Codex adapter that was installed did not start"));
        drop(quiet);
        assert_eq!(said(&out), "");
    }

    #[test]
    fn a_long_line_is_cut_whole_and_a_line_of_another_script_is_one_line() {
        let long = "x".repeat(500);
        assert_eq!(plain(&long).chars().count(), LONGEST);
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}".repeat(300);
        assert!(plain(&family).chars().count() <= LONGEST);
        assert!(plain(&family).chars().all(|ch| ch != '\u{fffd}'));
        assert_eq!(plain("a\r\nb\tc\u{85}d"), "a b c d");
    }

    /// A stand-in `npm` that finishes its install when the test says so (a file `go` beside it), so that what the test sees never depends on how
    /// long a machine took: the wait is a deadline that the test drives. It writes what a real install leaves where it was told to.
    #[cfg(unix)]
    const NPM: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$@" >> "$here/log"
case "$1" in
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
    while [ ! -f "$here/go" ]; do sleep 0.05; done
    pkg="${spec%@*}"
    dir="$prefix/node_modules/$pkg"
    mkdir -p "$dir/dist" "$prefix/node_modules/.bin"
    printf '{"name":"%s","version":"0.9.1","bin":"dist/index.js"}' "$pkg" > "$dir/package.json"
    echo "// stand-in" > "$dir/dist/index.js"
    exit 0 ;;
esac
exit 3
"#;

    /// The error output, as a thread that installs writes it and the test reads it.
    #[derive(Clone, Default)]
    struct Shared(Arc<Mutex<Vec<u8>>>);

    impl Write for Shared {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Shared {
        fn text(&self) -> String {
            said(&self.0.lock().unwrap())
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_install_that_takes_long_is_told_on_the_error_output_and_ends_in_one_line() {
        let root = Scratch::new("quiet-install");
        root.create();
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        for program in ["npx", "node"] {
            stage::executable(&bin.join(program), "#!/bin/sh\nexit 0\n");
        }
        stage::executable(&bin.join("npm"), NPM);
        let w = Where { home: root.join("adapters"), path: bin.clone().into() };
        let command: Vec<String> = ["npx", "-y", "@agentclientprotocol/claude-agent-acp"].map(str::to_string).to_vec();

        let err = Shared::default();
        let installing = {
            let (w, command, mut err) = (w.clone(), command.clone(), err.clone());
            std::thread::spawn(move || make_ready_telling(&w, &command, &mut err, false, adapters::COUNT_FROM))
        };
        // The install waits for the word `go`: what is said meanwhile is what a person who waits is told, and it is waited for to appear.
        let until = Instant::now() + Duration::from_secs(120);
        while !err.text().contains("ready (first time only)\u{2026} 3s") {
            assert!(Instant::now() < until, "nothing was said while the install went on: {:?}", err.text());
            std::thread::sleep(Duration::from_millis(20));
        }
        std::fs::write(bin.join("go"), "").unwrap();
        let ready = installing.join().expect("the install ended");
        assert!(matches!(ready, Ready::Direct(_)), "the adapter is on this computer and starts from its folder: {ready:?}");

        let text = err.text();
        let lines: Vec<&str> = text.lines().collect();
        let (end, counts) = lines.split_last().expect("lines");
        assert!(end.starts_with("Claude Code is ready (took ") && end.ends_with(')'), "one line says it is done: {end}");
        let mut seconds = Vec::new();
        for line in counts {
            let secs = line
                .strip_prefix("Getting Claude Code ready (first time only)\u{2026} ")
                .and_then(|rest| rest.strip_suffix('s'))
                .and_then(|number| number.parse::<u32>().ok())
                .unwrap_or_else(|| panic!("a line of the count in the Thread's own words: {line:?}"));
            seconds.push(secs);
        }
        assert_eq!(seconds.first(), Some(&3), "the count is told from the second that the Thread counts from");
        assert!(seconds.windows(2).all(|pair| pair[0] < pair[1]), "a second is told once: {seconds:?}");
        assert!(!text.contains(['\x1b', '\r']), "{text:?}");

        // The adapter is there now: the same start says nothing, and asks the installer nothing.
        let asked = std::fs::read_to_string(bin.join("log")).unwrap_or_default().lines().count();
        let mut again = Vec::new();
        assert!(matches!(make_ready_telling(&w, &command, &mut again, false, adapters::COUNT_FROM), Ready::Direct(_)));
        assert!(again.is_empty(), "{:?}", said(&again));
        assert_eq!(std::fs::read_to_string(bin.join("log")).unwrap_or_default().lines().count(), asked);
    }

    /// A stand-in `npm` whose install ends in the lines that a real npm printed for a failure (without their `npm error ` prefix), and one line of `log` for each call.
    #[cfg(unix)]
    fn npm_that_fails(lines: &[&str]) -> String {
        let said: String = lines.iter().map(|line| format!("echo 'npm error {line}' >&2\n")).collect();
        format!("#!/bin/sh\necho \"$@\" >> \"$(dirname \"$0\")/log\"\n{said}exit 1\n")
    }

    /// A computer of stand-ins: one folder with `npx`, `node` and the `npm` that is given, and a folder of the adapters.
    #[cfg(unix)]
    fn machine(name: &str, npm: &str) -> (Scratch, Where) {
        let root = Scratch::new(name);
        root.create();
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        for program in ["npx", "node"] {
            stage::executable(&bin.join(program), "#!/bin/sh\nexit 0\n");
        }
        stage::executable(&bin.join("npm"), npm);
        let w = Where { home: root.join("adapters"), path: bin.into() };
        (root, w)
    }

    #[cfg(unix)]
    fn claude_line() -> Vec<String> {
        ["npx", "-y", "@agentclientprotocol/claude-agent-acp"].map(str::to_string).to_vec()
    }

    /// Where the list went on from a failed install to the agent, `npx` met the same certificate, waited about 72 seconds, and said nothing of why.
    #[cfg(unix)]
    #[test]
    fn an_install_that_fails_for_the_network_ends_the_list_at_once_with_the_reason_said_once() {
        let certificate = ["code UNABLE_TO_VERIFY_LEAF_SIGNATURE", "errno UNABLE_TO_VERIFY_LEAF_SIGNATURE", "request to https://registry.npmjs.org/x failed, reason: unable to verify the first certificate"];
        let (root, w) = machine("quiet-install-fails", &npm_that_fails(&certificate));
        let mut err = Vec::new();
        let begun = Instant::now();
        let code = ready_or_over(&w, &claude_line(), &mut err, false, adapters::COUNT_FROM);
        assert_eq!(code, Some(1), "the list ends here: the agent is not started to wait for an `npx` that meets the same thing ({:?})", said(&err));
        assert!(begun.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "the end is at once");
        let text = said(&err);
        assert_eq!(text.lines().count(), 1, "the reason is said once: {text:?}");
        assert!(text.starts_with("cursio: acp --list: npm could not install @agentclientprotocol/claude-agent-acp: "), "the list's own line, in the words of a Thread's own start that stops for it: {text:?}");
        assert!(text.contains("unable to verify the first certificate"), "the reason is npm's own: {text:?}");
        let log = std::fs::read_to_string(root.join("bin/log")).unwrap_or_default();
        assert_eq!(log.lines().filter(|line| line.starts_with("install")).count(), 1, "one try and no second one: {log:?}");
    }

    #[cfg(unix)]
    #[test]
    fn an_install_that_worked_a_cause_npx_may_not_meet_and_a_program_that_is_no_adapter_go_on_to_the_agent() {
        // An install that worked: the adapter is on this computer, and nothing is said of a quick one.
        let (root, w) = machine("quiet-install-works", NPM);
        std::fs::write(root.join("bin/go"), "").unwrap();
        let mut err = Vec::new();
        assert_eq!(ready_or_over(&w, &claude_line(), &mut err, false, adapters::COUNT_FROM), None);
        assert!(err.is_empty(), "{:?}", said(&err));
        // A folder that may not be written is no cause of the network or of the disk: the line stays as it was given, and the agent is started as it always was.
        let (_root, w) = machine("quiet-install-no-right", &npm_that_fails(&["code EACCES", "syscall mkdir", "errno -13"]));
        assert_eq!(ready_or_over(&w, &claude_line(), &mut Vec::new(), false, adapters::COUNT_FROM), None);
        // Not an adapter from a package: the program is the agent's own, and npm is not asked.
        let own: Vec<String> = ["sh", "-c", "exit 0"].map(str::to_string).to_vec();
        assert_eq!(ready_or_over(&w, &own, &mut err, false, adapters::COUNT_FROM), None);
        assert!(err.is_empty(), "{:?}", said(&err));
    }

    #[test]
    fn no_agent_the_window_asks_goes_through_an_adapter() {
        // The window reads the last line of the error output of `cursio acp --list` as the reason for an empty list (`asked::reason_of`), and
        // asks the agents whose cards have `asked_sessions`. A line of this install said there would be the reason, so the two do not meet.
        let adapters: Vec<&str> = adapters::known().iter().map(|adapter| adapter.name).collect();
        for id in crate::vendors::VendorId::ALL {
            let card = id.spec();
            if card.asked_sessions.is_some() {
                assert!(!adapters.contains(&card.key), "{} is asked for its sessions in the background and has an adapter: read `asked::reason_of`", card.key);
            }
        }
        // Mended to the new fact of build164 s1 (the header said "only the agents whose cards have `asked_sessions`", which was not true while
        // the adapters of Claude Code and Codex were asked on a click): every agent that the window asks, with every program found, is
        // none that has an adapter, whatever its card says.
        let candidates = crate::agents::candidates(&crate::config::Config::default());
        let found: std::collections::HashSet<String> = candidates.iter().flat_map(|agent| agent.programs().into_iter().map(str::to_string)).collect();
        for asker in crate::asked::askers(&candidates, &found) {
            assert!(!adapters::known().iter().any(|adapter| adapter.display.eq_ignore_ascii_case(&asker.name)), "{} is asked and has an adapter", asker.name);
        }
    }
}
