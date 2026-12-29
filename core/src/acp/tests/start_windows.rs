//! How the program of an agent is started on Windows, where Cursio has no window of its own for it and no console to show it in (`cli::agent_command`, `start_agent_logged`):
//! `npx` is found as the `npx.cmd` that npm makes and is run through `cmd`, its words come out whole where one has a space or an `&` in it, a line said to it reaches it,
//! the number it ends with comes back, and the console it has is a console of its own with no window (what `os_process::own_group` asks of the system: the programs it starts
//! share that console and open no window of their own).
//!
//! Real programs, none of them an agent: a batch file called `npx.cmd` and a copy of this test program called `probe.exe` or `standin.exe`, in a folder that the lookup of this
//! thread has first (`testkit::programs_first`), so that the real `npx` of the computer is never found (it would go to the network) and the test says so before it starts
//! anything. The copy says what it was given and what console it has when it is asked to by a word of its command line (`THE_PROBE`), and does nothing in a plain run of the tests.
//! Windows only: a script that npm makes, and the console, are Windows'.

#[cfg(windows)]
use super::*;

/// The test that is run again as a stand-in program (`stand_in_exe`).
#[cfg(windows)]
const THE_PROBE: &str = "acp::tests::start_windows::a_stand_in_program_says_its_console_and_its_words_when_it_is_asked_to_and_not_in_a_plain_run";

/// The word that asks the stand-in to speak, and the word that makes it end with a number (`exit=N`).
#[cfg(windows)]
const SPEAK: &str = "stand-in-speaks";

/// This test program under another name, in `folder`: a link to it where the disk allows one, else a copy. The program of a stand-in agent that is an `.exe`.
#[cfg(windows)]
fn stand_in_exe(folder: &Path, name: &str) -> PathBuf {
    let target = folder.join(format!("{name}.exe"));
    let this = std::env::current_exe().expect("the test program");
    if std::fs::hard_link(&this, &target).is_err() {
        std::fs::copy(&this, &target).expect("a copy of the test program");
    }
    target
}

/// What the stand-in prints when it was started with `SPEAK` among its words: the console it has (whether it has a window, and how many programs share it) and every
/// word that came after the name of this test and `SPEAK`, as the program was given it; then it ends with the number that an `exit=N` word names, if one does.
#[cfg(windows)]
#[test]
fn a_stand_in_program_says_its_console_and_its_words_when_it_is_asked_to_and_not_in_a_plain_run() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleWindow() -> isize;
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    }
    let words: Vec<String> = std::env::args().collect();
    let Some(at) = words.iter().position(|word| word == SPEAK) else { return };
    let mut list = [0u32; 64];
    // SAFETY: both calls only read the state of the console of this program, and the list has the room that it is told it has.
    let (window, programs) = unsafe { (GetConsoleWindow(), GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32)) };
    // Each on a line of its own: the harness has printed the name of the test, without a line end, before it runs.
    println!("\nCONSOLE window={} programs={programs}", window != 0);
    let mut exit = None;
    for (number, word) in words[at + 1..].iter().enumerate() {
        match word.strip_prefix("exit=").and_then(|code| code.parse::<i32>().ok()) {
            Some(code) => exit = Some(code),
            None => println!("WORD{}=[{word}]", number + 1),
        }
    }
    if let Some(code) = exit {
        std::process::exit(code);
    }
}

/// What a start of `command` in `cwd` came to, as the engine hears it: the lines the program printed, the lines it wrote on its error output, and the number it ended with.
/// `said` is a line that is said to the program after it has started.
#[cfg(windows)]
fn started(command: &[String], cwd: &Path, said: Option<&str>) -> (Vec<String>, Vec<String>, Option<i32>) {
    let accounts = crate::testkit::scratch::fresh("start-windows-accounts");
    let own = |name: &str| std::env::var_os(name).is_some();
    let start = cli::Start { command, cwd, omp_rpc: false, accounts: &accounts, own: &own, direct: false };
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = std::sync::Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let agent = cli::start_agent_logged(&start, &tx, &backlog, None).expect("the stand-in starts");
    if let Some(line) = said {
        agent.to.send(line.to_string()).expect("the line is handed to the program");
    }
    let (mut printed, mut errors) = (Vec::new(), Vec::new());
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(60));
    loop {
        match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(Ev::Noise(line)) => printed.push(line.trim().to_string()),
            Ok(Ev::Log(line)) => errors.push(line.trim().to_string()),
            Ok(Ev::Gone(code)) => return (printed, errors, code),
            Ok(_) => {}
            Err(_) => panic!("the stand-in did not end; it printed {printed:?} and wrote {errors:?}"),
        }
    }
}

/// The words of the line of the Claude Code adapter that the card of Claude Code starts a Thread with, and a word with a space in it and a word with an `&`, which a person's
/// line may hold (a folder, an argument of a launcher): the first of them is `npx`.
#[cfg(windows)]
fn npx_line() -> Vec<String> {
    let line = crate::vendors::VendorId::Claude.spec().default_acp_command.expect("Claude Code has an adapter line");
    let mut words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
    assert_eq!(words[0], "npx", "the line of the adapter begins with the launcher: {line}");
    words.extend(["a folder with spaces".to_string(), "a&b".to_string()]);
    words
}

/// The batch file that npm makes for `npx`, as a stand-in: it says each word it was given, reads the line that is said to it, runs a copy of the test program to say what
/// console it has, and ends with 7. `setlocal EnableDelayedExpansion` and `set "x=%~1"` are the way a batch file holds a word that has an `&` in it without running what follows it.
#[cfg(windows)]
const NPX_CMD: &str = "@echo off\r\n\
setlocal EnableDelayedExpansion\r\n\
set \"n=0\"\r\n\
:next\r\n\
if \"%~1\"==\"\" goto done\r\n\
set /a n+=1\r\n\
set \"a=%~1\"\r\n\
echo ARG!n!=[!a!]\r\n\
shift\r\n\
goto next\r\n\
:done\r\n\
set /p got=\r\n\
echo GOT=[!got!]\r\n\
\"%~dp0probe.exe\" --exact THE_PROBE --nocapture --test-threads=1 SPEAK\r\n\
exit /b 7\r\n";

#[cfg(windows)]
#[test]
fn an_npx_line_runs_the_cmd_that_npm_makes_through_cmd_with_its_words_whole_and_the_line_said_to_it_and_its_number_back_in_a_console_with_no_window() {
    let first = crate::testkit::programs_first::with(&[]);
    let folder = first.folder().to_path_buf();
    stand_in_exe(&folder, "probe");
    let script = NPX_CMD.replace("THE_PROBE", THE_PROBE).replace("SPEAK", SPEAK);
    std::fs::write(folder.join("npx.cmd"), script).unwrap();
    // The lookup that starts the adapter finds the stand-in and not the `npx` of this computer, which would fetch a package from the network: said before anything runs.
    let found = crate::agents::on_path("npx");
    assert_eq!(found, folder.join("npx.cmd"), "`npx` is found as the file that npm makes, `npx.cmd`, in the first folder that has it: {found:?}");

    let command = npx_line();
    let (printed, errors, ended) = started(&command, &folder, Some("a line said to it & more"));
    assert_eq!(ended, Some(7), "the number that the batch file ends with comes back through `cmd`; it printed {printed:?} and wrote {errors:?}");
    for (number, word) in command[1..].iter().enumerate() {
        let wanted = format!("ARG{}=[{word}]", number + 1);
        assert!(printed.contains(&wanted), "the word {word:?} came whole, as {wanted}: {printed:?} {errors:?}");
    }
    assert!(printed.contains(&"GOT=[a line said to it & more]".to_string()), "the line that was said to it reached it: {printed:?}");
    // The batch file runs a program, and that program shares the console of `cmd`, which has no window: two programs on it, `cmd` and the copy.
    assert!(printed.contains(&"CONSOLE window=false programs=2".to_string()), "the program under `cmd` has the console of its own with no window, shared with `cmd` alone: {printed:?} {errors:?}");
}

/// Where npm keeps `npx.cmd` is a folder with a blank in it (`C:\Program Files\nodejs`, which the installer of Node makes for everyone), and the folder of the npm of one person
/// is under the name that person has, with the blanks and the letters of it. The same stand-in as above, started by the whole way to it, with the words that have a blank and an `&`.
#[cfg(windows)]
#[test]
fn an_npx_cmd_in_a_folder_with_blanks_and_cyrillic_letters_is_run_with_its_words_whole_and_its_number_comes_back() {
    let root = crate::testkit::scratch::fresh("start-windows-npx-folders");
    let script = NPX_CMD.replace("THE_PROBE", THE_PROBE).replace("SPEAK", SPEAK);
    for folder in [root.join("Program Files").join("nodejs"), root.join("Иван Петров").join("AppData").join("Roaming").join("npm")] {
        std::fs::create_dir_all(&folder).unwrap();
        stand_in_exe(&folder, "probe");
        std::fs::write(folder.join("npx.cmd"), &script).unwrap();
        let mut command = npx_line();
        command[0] = folder.join("npx.cmd").to_string_lossy().into_owned();
        let (printed, errors, ended) = started(&command, &folder, Some("a line said to it & more"));
        assert_eq!(ended, Some(7), "{folder:?}: the number that the batch file ends with comes back; it printed {printed:?} and wrote {errors:?}");
        for (number, word) in command[1..].iter().enumerate() {
            let wanted = format!("ARG{}=[{word}]", number + 1);
            assert!(printed.contains(&wanted), "{folder:?}: the word {word:?} came whole, as {wanted}: {printed:?} {errors:?}");
        }
        assert!(printed.contains(&"GOT=[a line said to it & more]".to_string()), "{folder:?}: the line that was said to it reached it: {printed:?}");
        assert!(printed.contains(&"CONSOLE window=false programs=2".to_string()), "{folder:?}: no window for it: {printed:?} {errors:?}");
    }
}

#[cfg(windows)]
#[test]
fn an_exe_found_by_its_bare_name_gets_every_word_whole_a_console_of_its_own_with_no_window_and_the_number_it_ends_with_comes_back() {
    let first = crate::testkit::programs_first::with(&[]);
    let folder = first.folder().to_path_buf();
    stand_in_exe(&folder, "standin");
    assert_eq!(crate::agents::on_path("standin"), folder.join("standin.exe"), "a name with no ending is found as the `.exe` that is there");

    let mut command: Vec<String> = ["standin", "--exact", THE_PROBE, "--nocapture", "--test-threads=1", SPEAK, "a folder with spaces", "a&b", "exit=3"].map(str::to_string).to_vec();
    let (printed, errors, ended) = started(&command, &folder, None);
    assert_eq!(ended, Some(3), "the number that the program ends with comes back; it printed {printed:?} and wrote {errors:?}");
    assert!(printed.contains(&"CONSOLE window=false programs=1".to_string()), "the program has a console of its own with no window: {printed:?} {errors:?}");
    for wanted in ["WORD1=[a folder with spaces]", "WORD2=[a&b]"] {
        assert!(printed.contains(&wanted.to_string()), "{wanted} came whole: {printed:?}");
    }

    // The same program asked to end with 0 says so, which tells the number from a failure to start.
    command.pop();
    let (_, _, ended) = started(&command, &folder, None);
    assert_eq!(ended, Some(0), "a program that ends well ends with 0");
}

/// The program that `CURSIO_BIN` names for a hook, as a stand-in: a batch file that says the words it was run with, runs a copy of the test program to say what console it has,
/// and ends with 0, as the program of a pane does when a hook has nothing more to say. (A copy of the test program is never given `hook claude` as its own words: it would read
/// them as the names of tests.)
#[cfg(windows)]
const HOOK_RECORDER_CMD: &str = "@echo off\r\n\
echo HOOKWORDS=[%*]\r\n\
\"%~dp0probe.exe\" --exact THE_PROBE --nocapture --test-threads=1 SPEAK\r\n\
exit /b 0\r\n";

/// An agent that has no window and runs the hook line that Cursio writes for an agent of a pane (`os_shell::hook_line`), as the shell of an agent runs a hook: the line says
/// PowerShell, and PowerShell runs the program that `CURSIO_BIN` names, which is the recorder. Nothing in the chain is started with a flag of its own, so a console that is seen
/// anywhere in it (a window that opens and shuts for each hook of each turn) is one that the agent's own console did not reach.
#[cfg(windows)]
#[test]
fn the_hook_line_run_by_an_agent_that_has_no_console_window_opens_no_window_and_runs_the_program_of_the_pane() {
    let first = crate::testkit::programs_first::with(&[]);
    let folder = first.folder().to_path_buf();
    stand_in_exe(&folder, "probe");
    std::fs::write(folder.join("record.cmd"), HOOK_RECORDER_CMD.replace("THE_PROBE", THE_PROBE).replace("SPEAK", SPEAK)).unwrap();
    let line = crate::os_shell::hook_line("claude");
    std::fs::write(folder.join("hookagent.cmd"), format!("@echo off\r\nset \"CURSIO_BIN=%~dp0record.cmd\"\r\n{line}\r\nexit /b %ERRORLEVEL%\r\n")).unwrap();
    assert_eq!(crate::agents::on_path("hookagent"), folder.join("hookagent.cmd"), "the agent is the stand-in, and no program of this computer");

    let (printed, errors, ended) = started(&["hookagent".to_string()], &folder, None);
    assert_eq!(ended, Some(0), "the line of the hook ended well; it printed {printed:?} and wrote {errors:?}");
    assert!(printed.contains(&"HOOKWORDS=[hook claude]".to_string()), "the program that CURSIO_BIN names was run with the words of the hook: {printed:?} {errors:?}");
    let console = printed.iter().find(|said| said.starts_with("CONSOLE ")).unwrap_or_else(|| panic!("the program of the hook said what console it has: {printed:?} {errors:?}"));
    assert!(console.starts_with("CONSOLE window=false "), "no window was opened for the hook, from the shell of the agent to the program that the hook runs: {console} {errors:?}");
    // The shell of the agent, PowerShell, the shell that runs the batch file named by CURSIO_BIN, and the copy: all of them on the one console, which is the agent's.
    let programs: u32 = console.rsplit('=').next().and_then(|count| count.parse().ok()).unwrap_or(0);
    assert!(programs >= 4, "PowerShell and what it runs share the console of the agent, which has no window: {console}");
}
