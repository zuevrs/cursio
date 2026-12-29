//! The ssh of the tests of `remote.rs` on Windows. A Unix stands in for ssh with a script of `sh` (`Fake`); here it is a program that the test builds and that is told what to do by the lines of a file
//! beside it: one program, as `ssh.exe` is one, so that what Cursio ends when it ends ssh is all of it. The tests are those of a far end that says things, ends with a code, stays connected,
//! floods, or says nothing, and of the words that ssh is given, which the program writes down and the test reads back. Never a real ssh, never a far end.

use super::*;
use crate::testkit::scratch::Scratch;
use std::io::Write as _;
use std::time::Instant;

/// The program. Its lines are read from the file beside it, with the same name and the ending `script`, one line at a time:
/// `echo TEXT` and `err TEXT` (a line on the output and on the error output), `raw TEXT` (the text as it is, `\n` standing for a line break, and no more), `err-hex BYTES` (a line on the error
/// output made of the bytes that are written as pairs of hexadecimal digits: the words of a code page), `sleep SECONDS`, `stay` (an hour),
/// `pid FILE` (its own number into the file), `touch FILE`, `args FILE` (the words it was given, one after the other with a NUL between), `out-bytes N` and `err-bytes N` (that many letters),
/// `yes TEXT` (a line for ever, until nobody reads), `cat` (what is given to it, given back) and `exit CODE`. A far end that is a shell is told by three more: `env NAME=VALUE` (for the shell),
/// `said-to-be TEXT` (when what ssh is asked to run names `uname`, say TEXT and end: the far end is of another kind) and `here BASH` (what ssh is asked to run, its last word, is a line for `sh`:
/// the bash that is given reads it from a file beside this program, with this program's own input and output, and its code is this one's).
const SOURCE: &str = r##"
use std::io::{Read, Write};

fn flood(sink: &mut dyn Write, mut left: u64) {
    let chunk = [b'x'; 8192];
    while left > 0 {
        let now = left.min(8192) as usize;
        if sink.write_all(&chunk[..now]).is_err() {
            return;
        }
        left -= now as u64;
    }
    let _ = sink.flush();
}

fn main() {
    let program = std::env::current_exe().unwrap();
    let script = std::fs::read_to_string(program.with_extension("script")).unwrap_or_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let mut env: Vec<(String, String)> = Vec::new();
    for line in script.lines() {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        match word {
            "echo" => {
                let _ = writeln!(out, "{rest}");
                let _ = out.flush();
            }
            "err" => {
                let _ = writeln!(err, "{rest}");
                let _ = err.flush();
            }
            "raw" => {
                let _ = out.write_all(rest.replace("\\n", "\n").as_bytes());
                let _ = out.flush();
            }
            "err-hex" => {
                let bytes: Vec<u8> = rest.split_whitespace().filter_map(|pair| u8::from_str_radix(pair, 16).ok()).collect();
                let _ = err.write_all(&bytes);
                let _ = err.write_all(b"\n");
                let _ = err.flush();
            }
            "sleep" => std::thread::sleep(std::time::Duration::from_secs_f64(rest.trim().parse().unwrap_or(0.0))),
            "stay" => std::thread::sleep(std::time::Duration::from_secs(3600)),
            "pid" => {
                let _ = std::fs::write(rest, std::process::id().to_string());
            }
            "touch" => {
                let _ = std::fs::write(rest, "");
            }
            "args" => {
                let _ = std::fs::write(rest, args.join("\0"));
            }
            "out-bytes" => flood(&mut out, rest.trim().parse().unwrap_or(0)),
            "err-bytes" => flood(&mut err, rest.trim().parse().unwrap_or(0)),
            "yes" => {
                while writeln!(out, "{rest}").is_ok() {}
            }
            "cat" => {
                let mut stdin = std::io::stdin();
                let mut chunk = [0u8; 4096];
                while let Ok(taken) = stdin.read(&mut chunk) {
                    if taken == 0 || out.write_all(&chunk[..taken]).is_err() {
                        break;
                    }
                    let _ = out.flush();
                }
            }
            "env" => {
                if let Some((name, value)) = rest.split_once('=') {
                    env.push((name.to_string(), value.to_string()));
                }
            }
            "said-to-be" => {
                if args.last().is_some_and(|last| last.contains("uname")) {
                    let _ = writeln!(out, "{rest}");
                    let _ = out.flush();
                    std::process::exit(0);
                }
            }
            "here" => {
                let line = program.with_extension("line");
                let _ = std::fs::write(&line, format!("{}\n", args.last().cloned().unwrap_or_default()));
                let bash = std::path::Path::new(rest);
                let mut path = vec![bash.parent().unwrap().to_path_buf()];
                path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
                let status = std::process::Command::new(bash).arg(&line).env("PATH", std::env::join_paths(path).unwrap()).envs(env.iter().cloned()).status();
                std::process::exit(status.ok().and_then(|status| status.code()).unwrap_or(255));
            }
            "exit" => std::process::exit(rest.trim().parse().unwrap_or(0)),
            _ => {}
        }
    }
}
"##;

/// A program that stands in for ssh, in a folder of its own that is taken away when this is dropped.
pub(super) struct StandIn {
    _folder: Scratch,
    program: std::path::PathBuf,
}

impl StandIn {
    pub(super) fn new(name: &str, script: &str) -> StandIn {
        let folder = Scratch::new(&format!("remote-ssh-{name}"));
        let program = crate::testkit::stage_windows::built(folder.create(), &format!("{name}.exe"), "remote-ssh-stand-in", SOURCE)
            .expect("a compiler to build the stand-in ssh with");
        std::fs::write(program.with_extension("script"), script).unwrap();
        StandIn { _folder: folder, program }
    }

    pub(super) fn program(&self) -> &str {
        self.program.to_str().unwrap()
    }
}

/// A far end that is a computer with `sh`: what ssh is asked to run is run by the bash of Git for Windows, and `uname` says `platform` when there is one to say (otherwise it says what the bash says of
/// this PC). None, with a line that says so, where there is no bash of that kind: a test that cannot go on without it is left undone.
pub(super) fn far(name: &str, platform: Option<&str>) -> Option<StandIn> {
    let Some(bash) = crate::testkit::stage_windows::git_bash() else {
        println!("SKIPPED: there is no bash of Git for Windows to stand for the far end");
        return None;
    };
    let said = platform.map(|platform| format!("said-to-be {platform}\n")).unwrap_or_default();
    Some(StandIn::new(name, &format!("{said}here {}", bash.display())))
}

fn running(command: &str) -> MachineConfig {
    MachineConfig { command: Some(command.into()), ..machine() }
}

/// What the stand-in that wrote its words into `file` was given, one word each.
fn given_in(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file).expect("the stand-in wrote down what it was given").split('\0').map(str::to_string).collect()
}

/// Whether the stand-in is gone, and not only ended: the system does not let the file of a program that runs be written, and lets it when the program has gone.
fn gone(fake: &StandIn) -> bool {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while crate::testkit::stage_windows::runs(&fake.program) {
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// How long a call that is to end a far end may take to come back before the test says that it holds it: a far end that stays for an hour is only freed by the call that ends it, so this is
/// what the call has to come back in at the worst, and not the time it takes (milliseconds).
const ENDS_WITHIN: Duration = Duration::from_secs(120);

/// A stand-in for ssh that says its number in a file of the folder first, then does `flood`, then stays an hour: nothing but the call that ends it lets it go, and the number says afterwards
/// whether that call did.
fn stays(folder: &Path, name: &str, flood: &str) -> (StandIn, std::path::PathBuf) {
    let pid_file = folder.join(format!("{name}.pid"));
    (StandIn::new(name, &format!("pid {}\n{flood}\nstay", pid_file.display())), pid_file)
}

/// What `call` gives back, waited for at most `ENDS_WITHIN`: a call that is still holding the stand-in then is let go of (the stand-in is ended, so that the call and the test can end) and told as a
/// failure.
fn comes_back<T: Send>(pid_file: &Path, call: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        let (said, back) = mpsc::channel::<()>();
        let calling = scope.spawn(move || {
            let result = call();
            let _ = said.send(());
            result
        });
        if let Err(mpsc::RecvTimeoutError::Timeout) = back.recv_timeout(ENDS_WITHIN) {
            if let Ok(pid) = std::fs::read_to_string(pid_file).map(|text| text.trim().parse::<u32>().unwrap_or(0)) {
                let _ = crate::os_process::kill_hard_group(pid as crate::os_process::Pid);
            }
            let _ = calling.join();
            panic!("the call was still waiting for a far end that stays after {ENDS_WITHIN:?}: it holds it");
        }
        calling.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

#[test]
fn what_a_far_windows_printed_in_its_code_page_is_told_in_letters_when_ssh_ends_with_it() {
    use super::far_words::{IN_1251, IN_866, RUSSIAN};
    for (page, bytes) in [(866, IN_866), (1251, IN_1251)] {
        let hex: String = bytes.iter().map(|byte| format!("{byte:02x} ")).collect();
        let fake = StandIn::new(&format!("ssh-page-{page}"), &format!("err-hex {hex}\nexit 255"));
        let error = exec_with(fake.program(), &machine(), &["ps".to_string()], false).unwrap_err().to_string();
        assert!(!error.contains('\u{fffd}'), "the bytes of page {page} came out as replacement characters: {error:?}");
        // The same words that the console's page gives the bytes anywhere else (`far_text`), and where this PC's page is theirs, the sentence.
        assert!(error.contains(&far_text(bytes)), "{error:?}");
        if far_text(bytes) == RUSSIAN {
            assert!(error.contains(RUSSIAN), "{error:?}");
        }
    }
}

#[test]
fn a_connection_that_failed_is_an_error_with_what_it_said_and_not_a_command_that_failed_on_windows() {
    let fake = StandIn::new("ssh-no", "err me@devbox: Permission denied (publickey).\nexit 255");
    let error = exec_with(fake.program(), &machine(), &["ps".to_string()], false).unwrap_err();
    assert!(error.to_string().contains("Permission denied (publickey)"), "{error}");
    assert!(!error.to_string().contains("without saying why"), "{error}");
    // A command of its own that ends with a code is one that ran.
    let fake = StandIn::new("ssh-ended", "exit 1");
    let done = exec_with(fake.program(), &running("sh -c 'exit 1' --"), &["x".to_string()], false).unwrap();
    assert_eq!(done.code, 1);
}

#[test]
fn a_command_run_on_a_machine_says_what_it_printed_and_how_it_ended_and_ssh_is_given_one_word_for_each_word_on_windows() {
    let scratch = Scratch::new("remote-words");
    let written = scratch.create().join("given");
    let fake = StandIn::new("ssh-printed", &format!("args {}\necho ran: ps two words\nerr oops\nexit 3", written.display()));
    let words = ["ps", "two words", "it's \"fine\"", "$HOME; echo pwned", "a  b", "", "`id`", r"C:\dir with space\", "100%", "say \"hi\" & bye"];
    let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    let machine = running("sh -c 'echo \"ran: $1 $2\"; echo oops >&2; exit 3' --");
    let done = exec_with(fake.program(), &machine, &words, false).unwrap();
    assert_eq!(done.code, 3);
    assert_eq!(done.stdout, "ran: ps two words\n");
    assert_eq!(done.stderr, "oops\n");
    // What ssh was given is what Cursio says it is: its own words, the host after `--`, and one word for the far end, with every word of the command in single quotes for `sh`.
    assert_eq!(given_in(&written), exec_args(&machine, &words));
}

#[test]
fn a_far_end_that_stays_connected_and_never_answers_is_ended_at_the_time_a_question_has_on_windows() {
    // What a disk that stopped answering is to ssh: the connection is well, and the program there does not end. (The stand-in ends after six seconds, so that a call that waits for it is told by the
    // clock and the test does not hang.)
    let fake = StandIn::new("ssh-stays", "sleep 6");
    ASKED_WITHIN.with(|within| within.set(Some(Duration::from_millis(400))));
    let began = Instant::now();
    // A small script, as the stat of a file and the look at an update are, and the question that the history of a far shell is.
    let small = Over::standing_in(fake.program(), &machine()).run("ls");
    let history = history_with(fake.program(), &machine(), 1000);
    ASKED_WITHIN.with(|within| within.set(None));
    let took = began.elapsed();
    let error = small.unwrap_err();
    assert!(error.contains("the other computer did not answer in 1s"), "{error}");
    assert!(error.contains("me@devbox.example.com"), "it says which: {error}");
    let error = history.unwrap_err();
    assert!(error.contains("the other computer did not answer in 1s"), "{error}");
    assert!(took < crate::testkit::slack_below(Duration::from_secs(4), Duration::from_secs(6)), "the questions waited for the far end: {took:?}");
    // A far end that answers in time is as it was.
    let quick = StandIn::new("ssh-quick", "echo fine");
    let done = Over::standing_in(quick.program(), &machine()).run("ls").unwrap();
    assert_eq!((done.code, done.stdout.as_str()), (0, "fine\n"));
}

#[test]
fn a_far_end_that_prints_more_than_an_answer_can_be_is_ended_and_not_held_on_windows() {
    // Some megabytes of text, and then it stays for an hour: what waits for its end waits for that. So the test is told by the calls coming back at all and by the far end being gone when they have,
    // and never by how long they took.
    let scratch = Scratch::new("remote-flood");
    let folder = scratch.create().to_path_buf();
    let (fake, pid_file) = stays(&folder, "ssh-flood-out", "out-bytes 6000000");
    let error = comes_back(&pid_file, || exec_with(fake.program(), &machine(), &["ps".to_string()], false)).unwrap_err();
    assert!(error.to_string().contains("said more than"), "{error}");
    assert!(gone(&fake), "the far end that printed too much was left running");
    // Its error output is bounded the same way.
    let (fake, pid_file) = stays(&folder, "ssh-flood-err", "err-bytes 3000000");
    let error = comes_back(&pid_file, || exec_with(fake.program(), &machine(), &["ps".to_string()], false)).unwrap_err();
    assert!(error.to_string().contains("said more than"), "{error}");
    assert!(gone(&fake), "the far end that printed too much to its error output was left running");
    // A history is asked for so many bytes: a far end that says far more than that is ended too.
    let (fake, pid_file) = stays(&folder, "ssh-flood-history", "out-bytes 300000");
    let error = comes_back(&pid_file, || history_with(fake.program(), &machine(), 1000)).unwrap_err();
    assert!(error.contains("said more than"), "{error}");
    assert!(gone(&fake), "the far end that printed too much for a history was left running");
    // What is within the bounds is as it was.
    let fake = StandIn::new("ssh-not-too-much", "out-bytes 3000000\nerr oops");
    let done = exec_with(fake.program(), &machine(), &["ps".to_string()], false).unwrap();
    assert_eq!((done.code, done.stdout.len(), done.stderr.as_str()), (0, 3_000_000, "oops\n"));
}

/// What `print_of` makes of a stand-in for ssh that prints `printed` bytes, for a limit of `most`; with `ended_first` the stand-in is let to end (all of it is in the pipe) before it is waited for, as when ssh is
/// quicker than the one who reads it.
fn printed_by(printed: usize, most: usize, ended_first: bool) -> Printed {
    let fake = StandIn::new("ssh-prints", &format!("out-bytes {printed}"));
    let mut child = crate::os_exec::command(fake.program()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    if ended_first {
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        while child.try_wait().unwrap().is_none() {
            assert!(Instant::now() < until, "the stand-in did not end ({printed} bytes do not fit in a pipe?)");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    print_of(child, most, MOST_EXEC_ERR, &NEVER, None).unwrap()
}

#[test]
fn a_far_end_that_prints_a_little_more_than_the_limit_and_ends_at_once_is_told_as_too_much_and_not_as_nothing_on_windows() {
    let most = 1000;
    for ended_first in [false, true] {
        // Within the limit it is what it printed, whole; past it, by one byte or by thousands, it is too much, and not kept.
        for (printed, too_long) in [(0, false), (most - 1, false), (most, false), (most + 1, true), (most + 20, true), (most + 5000, true)] {
            // A pipe of Windows holds 4 KB: a stand-in that prints more is not over before the pipe is read, and is not waited for first.
            if ended_first && printed > 4000 {
                continue;
            }
            let done = printed_by(printed, most, ended_first);
            assert_eq!(done.too_long, too_long, "{printed} bytes of {most}, ended first: {ended_first}");
            assert_eq!(done.stdout.len(), if too_long { 0 } else { printed }, "{printed} bytes of {most}, ended first: {ended_first}");
        }
    }
    // A far end that goes on past what a pipe holds is ended and told as too much too (the reader, which has stopped, is not what it waits for).
    let most = 100_000;
    for printed in [most + 1, most + 20_000, most + 300_000] {
        assert!(printed_by(printed, most, false).too_long, "{printed} bytes of {most}");
    }
    assert_eq!(printed_by(most, most, false).stdout.len(), most);
    // And as the callers see it: the error that says so, and not an empty answer.
    let fake = StandIn::new("ssh-just-over", "raw x");
    assert_eq!(run_there_bytes(fake.program(), &machine(), "printf x", 1).unwrap(), b"x");
    let fake = StandIn::new("ssh-just-over-more", "raw xy");
    let error = run_there_bytes(fake.program(), &machine(), "printf xy", 1).unwrap_err();
    assert!(error.contains("said more than 1 bytes"), "{error}");
}

#[test]
fn a_login_banner_is_skipped_and_the_connection_works_on_windows() {
    let fake = StandIn::new("ssh-banner", "echo Welcome to a machine\necho Last login: yesterday\necho cursio-stdio-ready 1\ncat");
    let mut socket = connect_with(fake.program(), &machine(), Duration::from_secs(10)).unwrap();
    socket.write_all(b"ping").unwrap();
    let mut back = [0_u8; 4];
    socket.read_exact(&mut back).unwrap();
    assert_eq!(&back, b"ping");
    drop(socket);
}

#[test]
fn bytes_that_follow_the_ready_line_at_once_are_not_lost_on_windows() {
    let fake = StandIn::new("ssh-eager", "raw noise\\ncursio-stdio-ready 1\\nHELLO\nsleep 1");
    let mut socket = connect_with(fake.program(), &machine(), Duration::from_secs(10)).unwrap();
    let mut back = [0_u8; 5];
    socket.read_exact(&mut back).unwrap();
    assert_eq!(&back, b"HELLO");
}

#[test]
fn a_refusal_is_reported_in_ssh_s_own_words_on_windows() {
    let fake = StandIn::new("ssh-refuses", "err me@devbox: Permission denied (publickey).\nexit 255");
    let error = connect_with(fake.program(), &machine(), Duration::from_secs(10)).unwrap_err();
    let text = error.to_string();
    assert!(text.contains("Permission denied (publickey)"), "{text}");
}

#[test]
fn a_machine_that_never_answers_is_given_up_on_on_windows() {
    let fake = StandIn::new("ssh-silent", "sleep 30");
    let started = Instant::now();
    let error = connect_with(fake.program(), &machine(), Duration::from_secs(1)).unwrap_err();
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)));
    assert!(error.to_string().contains("did not answer"), "{error}");
    assert!(gone(&fake), "the stand-in that never answered was left running");
}

#[test]
fn a_login_that_prints_forever_is_not_waited_for_on_windows() {
    let fake = StandIn::new("ssh-chatty", "yes blah blah blah blah blah blah");
    let started = Instant::now();
    // Thirty seconds are given, and twenty is the most that the end may take: only the bound can end it in a moment.
    let error = connect_with(fake.program(), &machine(), Duration::from_secs(30)).unwrap_err();
    assert_eq!(error.to_string(), TALKING_LOGIN);
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(20), Duration::from_secs(30)), "it was waited for {:?}", started.elapsed());
}

#[test]
fn a_login_that_prints_one_line_for_ever_is_given_up_on_and_not_waited_for_until_the_time_is_out_on_windows() {
    // 2 MB and not one newline, and then it hangs, as a login that is stuck does. The stand-in notes when it began; what is measured is how long the connection is held once the far end talks. The time given
    // to it is far longer than any wait of a busy machine, so that the end it comes to is the line that is too long, and not the clock.
    let scratch = Scratch::new("remote-one-line");
    let began = scratch.create().join("began");
    let fake = StandIn::new("ssh-one-line", &format!("touch {}\nout-bytes 2000000\nsleep 30", began.display()));
    let error = connect_with(fake.program(), &machine(), Duration::from_secs(60)).unwrap_err();
    let talked = std::fs::metadata(&began).and_then(|meta| meta.modified()).expect("the stand-in ran").elapsed().unwrap_or_default();
    assert!(talked < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(30)), "it was waited for {talked:?} after the far end began: {error}");
    assert_eq!(error.to_string(), TALKING_LOGIN, "it ended for another reason than the long line: {error}");
}

#[test]
fn what_is_run_there_is_one_word_for_each_word_whatever_is_in_it_on_windows() {
    // The far end's login shell runs `sh -c` of the script, as it is run here, with `printf` for Cursio: it says what it was given, a line each. A PC of Windows has no `sh`; the bash of Git for Windows (a PC that
    // runs Cursio has git) stands for the far end, and reads the line from a file, so that no way of writing a command line on this system stands between it and the words.
    let Some(bash) = crate::testkit::stage_windows::git_bash() else {
        println!("SKIPPED: there is no bash of Git for Windows to stand for the far end");
        return;
    };
    let args: Vec<String> = ["send", "it's \"fine\"", "$HOME; echo pwned", "a  b", "", "`id`"].iter().map(|word| word.to_string()).collect();
    let command = remote_command_with(Some("printf '%s\\n'"), &args);
    let scratch = Scratch::new("remote-line");
    let file = scratch.create().join("line.sh");
    std::fs::write(&file, format!("{command}\n")).unwrap();
    let inherited = std::env::var_os("PATH").unwrap_or_default();
    let folders = std::iter::once(bash.parent().unwrap().to_path_buf()).chain(std::env::split_paths(&inherited));
    let out = crate::os_exec::command(&bash).arg(&file).env("PATH", std::env::join_paths(folders).unwrap()).output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    let lines: Vec<&str> = said.split('\n').collect();
    assert_eq!(&lines[..args.len()], &args.iter().map(String::as_str).collect::<Vec<_>>()[..], "{said:?} {}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn remote_gitops_commands_quote_every_word_and_guard_leading_dashes_in_paths_and_branches_on_windows() {
    assert_eq!(safe_git_path("src/main.rs"), "src/main.rs");
    assert_eq!(safe_git_path("-flag.rs"), "./-flag.rs");
    assert_eq!(safe_git_path("--double.rs"), "./--double.rs");
    assert_eq!(safe_git_path("./-already.rs"), "./-already.rs");

    assert_eq!(safe_git_branch("main"), Some("main"));
    assert_eq!(safe_git_branch("feature/remote-ship"), Some("feature/remote-ship"));
    for bad in ["", " ", "-f", "--upload-pack=sh", "/lead", "trail/", "trail.", "ref.lock", "a..b", "a@{1}", "a//b", "a b", "a~1", "a^2", "a:b", "a?b", "a*b", "a[b", "a\\b"] {
        assert_eq!(safe_git_branch(bad), None, "{bad:?}");
    }

    let words = vec!["stage".into(), "--".into(), safe_git_path("-odd's file.rs")];
    assert_eq!(gitops_local_args(Path::new("/home/me/proj's dir"), &words), ["--root", "/home/me/proj's dir", "--json", "stage", "--", "./-odd's file.rs"]);
    assert_eq!(gitops_local_args(Path::new("-dashed-root"), &["status".into()]), ["--root=-dashed-root", "--json", "status"]);

    let devbox = machine();
    let remote_cmd = gitops_remote_command(&devbox, Path::new("/home/me/proj's dir"), &words);
    assert!(remote_cmd.starts_with("sh -c '"), "{remote_cmd}");
    assert!(remote_cmd.contains("git") && remote_cmd.contains("--root") && remote_cmd.contains("./-odd"), "{remote_cmd}");

    let ssh = gitops_ssh_args(&devbox, Path::new("/work/repo"), &["branch-status".into()]);
    let sep = ssh.iter().position(|arg| arg == "--").expect("ssh -- separator");
    assert_eq!(ssh[sep + 1], "me@devbox.example.com");
    assert_eq!(ssh[sep + 2], gitops_remote_command(&devbox, Path::new("/work/repo"), &["branch-status".into()]));

    // And the words that the stand-in is given are those: the line for the far end is one word, and what `ssh` is given is what `gitops_ssh_args` says, without the program.
    let scratch = Scratch::new("remote-gitops");
    let written = scratch.create().join("given");
    let fake = StandIn::new("gitops-exec", &format!("args {}\necho {{\"ok\":true,\"author\":\"Ada <ada@example.com>\"}}", written.display()));
    let done = exec_gitops_with(fake.program(), &devbox, Path::new("/work/repo"), &["author".into()]).unwrap();
    assert_eq!(done.code, 0);
    assert!(done.stdout.contains("\"Ada <ada@example.com>\""), "{}", done.stdout);
    assert_eq!(given_in(&written), gitops_ssh_args(&devbox, Path::new("/work/repo"), &["author".into()]));
}
