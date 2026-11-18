//! The scripts of `remote_windows`, run in PowerShell over a folder of a test's own (Windows only). They are run as files, `powershell -File`, and never as
//! `-EncodedCommand`: an antivirus on a company PC takes that for what malware does, and the line is only the text of the script again, which `tests`
//! decodes. The folder is the `%LOCALAPPDATA%` of the child and of nothing else; no program but the PowerShell of the system and two little programs that a
//! test makes (with the C# compiler that Windows has) is run, and a program that these tests start ends when the script that started it does.

use super::*;
use crate::remote_update::{Platform, There, plan_update};
use crate::testkit::scratch::Scratch;
use crate::win_install::{self, Install};
use std::io::Write as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Ran {
    code: i32,
    out: String,
    /// What it printed, as the bytes that it was.
    raw: Vec<u8>,
    err: String,
}

fn system(under: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(under)
}

/// Runs `script` as a file of PowerShell, with `local` as its `%LOCALAPPDATA%` (and `path`, when there is one, as its PATH), `input` on its input, and
/// says what it printed and how it ended. It is bounded: a script that does not end is killed, and that is a failure.
fn run(work: &Path, script: &str, local: &Path, path: Option<&str>, input: &[u8]) -> Ran {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let file = work.join(format!("script-{}.ps1", NEXT.fetch_add(1, Ordering::SeqCst)));
    // With a mark in front, which is how Windows PowerShell knows that a file is UTF-8.
    let mut text = vec![0xEF, 0xBB, 0xBF];
    text.extend_from_slice(script.as_bytes());
    std::fs::write(&file, text).unwrap();
    let mut command = Command::new(system(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
    command.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(&file).env("LOCALAPPDATA", local);
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_vec();
    // Written on its own thread: a script that does not read its input must not hold this test up, and one that does must not be held up by it.
    let writing = std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let (mut stdout, mut stderr) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let out = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = std::io::Read::read_to_end(&mut stdout, &mut bytes);
        bytes
    });
    let err = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = std::io::Read::read_to_end(&mut stderr, &mut bytes);
        bytes
    });
    let began = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if began.elapsed() > crate::testkit::slack_for(std::time::Duration::from_secs(90)) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("the script did not end: {script}");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let _ = writing.join();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let raw = out.join().unwrap();
    Ran { code: status.code().unwrap_or(-1), out: text(&raw), raw, err: text(&err.join().unwrap()) }
}

/// A little program that Windows can run, made with the compiler of C# that comes with it (`csc.exe`, which is not a server and leaves nothing behind),
/// or none when this PC has no such compiler (and the test says so, and ends).
fn compiled(work: &Path, name: &str, source: &str) -> Option<PathBuf> {
    let csc = system(r"Microsoft.NET\Framework64\v4.0.30319\csc.exe");
    if !csc.is_file() {
        eprintln!("skipped: there is no csc.exe at {}", csc.display());
        return None;
    }
    let (cs, exe) = (work.join(format!("{name}.cs")), work.join(format!("{name}.exe")));
    std::fs::write(&cs, source).unwrap();
    let made = Command::new(&csc).args(["/nologo", "/optimize"]).arg(format!("/out:{}", exe.display())).arg(&cs).stdin(Stdio::null()).output().unwrap();
    assert!(made.status.success() && exe.is_file(), "csc said: {}", String::from_utf8_lossy(&made.stdout));
    Some(exe)
}

/// The program that says which build it is, as Cursio's does for `--build`.
fn says_build(work: &Path, build: &str) -> Option<PathBuf> {
    compiled(work, &format!("says-{build}"), &format!("class P {{ static int Main(string[] a) {{ System.Console.WriteLine(\"{build}\"); return 0; }} }}"))
}

/// The program that says the words it was given, one to a line, then copies its input to its output, and ends with 7.
fn echoes(work: &Path) -> Option<PathBuf> {
    compiled(
        work,
        "echoes",
        "using System; using System.IO; using System.Text;\n\
         class P { static int Main(string[] a) {\n\
           Console.OutputEncoding = new UTF8Encoding(false);\n\
           foreach (var word in a) Console.Out.WriteLine(\"arg:\" + word);\n\
           Console.Out.Flush();\n\
           using (var i = Console.OpenStandardInput()) using (var o = Console.OpenStandardOutput()) { i.CopyTo(o); }\n\
           return 7; } }\n",
    )
}

fn made(root: &Path, version: &str, says: &[u8]) {
    std::fs::create_dir_all(root.join(version)).unwrap();
    std::fs::write(root.join(version).join(win_install::EXE), says).unwrap();
}

/// A folder of builds as an update leaves it, by the code of `win_install`: three builds, the newest current, the one before it previous, each put there
/// a minute after the one before (what the order of the builds is made of).
fn kept_by_win_install(local: &Path) -> Install {
    let install = Install::in_local(local);
    for (at, version) in ["aaaaaaaa1", "bbbbbbbb2", "cccccccc3"].into_iter().enumerate() {
        made(install.root(), version, format!("program {version}").as_bytes());
        let stamp = install.root().join(version).join(win_install::STAMP);
        std::fs::write(&stamp, "1").unwrap();
        std::fs::OpenOptions::new()
            .write(true)
            .open(&stamp)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000 + 60 * at as u64))
            .unwrap();
    }
    let plan = plan_update(&install.there(), "bbbbbbbb2").unwrap();
    install.apply(&plan).unwrap();
    let plan = plan_update(&install.there(), "cccccccc3").unwrap();
    install.apply(&plan).unwrap();
    install
}

/// What the look of PowerShell says of `local`, as the planner reads it.
fn looked(work: &Path, local: &Path) -> There {
    let ran = run(work, &look_script(HOME_DIR), local, None, b"");
    assert_eq!((ran.code, ran.err.as_str()), (0, ""), "{}", ran.out);
    There::parse(&ran.out)
}

#[test]
fn the_look_of_powershell_says_what_win_install_says_of_the_same_folder() {
    let scratch = Scratch::new("windows-look");
    let (work, local) = (scratch.create().to_path_buf(), scratch.path().join("local"));
    // No folder at all: a platform, and nothing kept.
    let none = looked(&work, &local);
    assert_eq!(none.platform, Platform::parse(&crate::remote::own_platform()), "this PC is the Windows computer");
    assert!(none.current.is_none() && none.previous.is_none() && none.versions.is_empty(), "{none:?}");
    // A folder that `win_install` made: the same builds, in the same order, and the same two that the pointers name.
    let install = kept_by_win_install(&local);
    let there = looked(&work, &local);
    assert_eq!((there.current.clone(), there.previous.clone(), there.versions.clone()), {
        let rust = install.there();
        (rust.current, rust.previous, rust.versions)
    });
    assert_eq!(there.current_build(), Some("cccccccc3"));
    assert_eq!(there.previous_build(), Some("bbbbbbbb2"));
    assert_eq!(there.versions, ["cursio-cccccccc3", "cursio-bbbbbbbb2", "cursio-aaaaaaaa1"]);
    // A folder that has no program, and one that is half put there, are not builds.
    std::fs::create_dir_all(install.root().join("dddddddd4")).unwrap();
    std::fs::create_dir_all(install.root().join(".stage-eeeeeeee5")).unwrap();
    std::fs::write(install.root().join(".stage-eeeeeeee5").join(win_install::EXE), b"half").unwrap();
    assert_eq!(looked(&work, &local).versions, there.versions);
}

#[test]
fn an_update_in_powershell_leaves_the_folder_as_win_install_does() {
    let scratch = Scratch::new("windows-update-run");
    let (work, in_script, in_rust) = (scratch.create().to_path_buf(), scratch.path().join("script"), scratch.path().join("rust"));
    let Some(new) = says_build(&work, "dddddddd4") else { return };
    kept_by_win_install(&in_script);
    let install = kept_by_win_install(&in_rust);
    let bytes = std::fs::read(&new).unwrap();
    let size = bytes.len() as u64;

    // By the scripts: look, plan, send, look, switch.
    let there = looked(&work, &in_script);
    let plan = plan_update(&there, "dddddddd4").unwrap();
    assert!(plan.send && plan.prune == ["cursio-aaaaaaaa1"], "{plan:?}");
    let sent = run(&work, &send_script(HOME_DIR, "dddddddd4", size), &in_script, None, &bytes);
    assert_eq!((sent.code, sent.err.as_str()), (0, ""), "{}", sent.out);
    assert!(looked(&work, &in_script).versions.contains(&"cursio-dddddddd4".to_string()));
    let switched = run(&work, &switch_script(HOME_DIR, &plan), &in_script, None, b"");
    assert_eq!((switched.code, switched.err.as_str()), (0, ""), "{}", switched.out);

    // By win_install, from the same folder.
    let plan = install.plan("dddddddd4").unwrap();
    install.stage("dddddddd4", &new).unwrap();
    install.apply(&plan).unwrap();

    let (by_script, by_rust) = (looked(&work, &in_script), install.there());
    assert_eq!((by_script.current.clone(), by_script.previous.clone(), by_script.versions.clone()), (by_rust.current, by_rust.previous, by_rust.versions));
    assert_eq!(by_script.current_build(), Some("dddddddd4"));
    assert_eq!(by_script.previous_build(), Some("cccccccc3"));
    assert_eq!(by_script.versions, ["cursio-dddddddd4", "cursio-cccccccc3", "cursio-bbbbbbbb2"]);
    // Each pointer is one line with no mark, as `win_install` writes it, and the build that went is not there.
    let root = Install::in_local(&in_script).root().to_path_buf();
    assert_eq!(std::fs::read(root.join("current")).unwrap(), b"dddddddd4\r\n");
    assert_eq!(std::fs::read(root.join("previous")).unwrap(), b"cccccccc3\r\n");
    assert!(!root.join("aaaaaaaa1").exists(), "the oldest build is taken away");
    assert!(std::fs::read_dir(&root).unwrap().flatten().all(|entry| !entry.file_name().to_string_lossy().starts_with(".")), "nothing half made is left");
    // The program that was sent is the program that came.
    assert_eq!(std::fs::read(root.join("dddddddd4").join("cursio.exe")).unwrap(), bytes);
}

#[test]
fn what_is_not_the_build_or_comes_short_is_not_kept_and_nothing_is_switched() {
    let scratch = Scratch::new("windows-send-fails");
    let (work, local) = (scratch.create().to_path_buf(), scratch.path().join("local"));
    let Some(new) = says_build(&work, "dddddddd4") else { return };
    let install = kept_by_win_install(&local);
    let before = install.there();
    let bytes = std::fs::read(&new).unwrap();
    let size = bytes.len() as u64;
    let folder = |install: &Install| {
        let mut names: Vec<String> = std::fs::read_dir(install.root()).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    };
    let names = folder(&install);
    // A program that says another build than the one that was meant.
    let wrong = run(&work, &send_script(HOME_DIR, "ffffffff6", size), &local, None, &bytes);
    assert_eq!(wrong.code, NOT_THE_BUILD, "{}", wrong.err);
    assert!(wrong.err.contains("dddddddd4"), "it says what the program said: {}", wrong.err);
    // Fewer bytes than were said: the connection broke.
    let short = run(&work, &send_script(HOME_DIR, "dddddddd4", size), &local, None, &bytes[..bytes.len() / 2]);
    assert_eq!(short.code, SHORT, "{}", short.err);
    assert!(short.err.contains(&format!("only {} of {size} bytes came", bytes.len() / 2)), "{}", short.err);
    // Nothing is left, and nothing that was there is touched.
    assert_eq!(folder(&install), names);
    assert_eq!(install.there(), before);
    // A switch to a build that is not there, and to one that is not the build that was meant.
    let plan = plan_update(&before, "dddddddd4").unwrap();
    let missing = run(&work, &switch_script(HOME_DIR, &plan), &local, None, b"");
    assert_eq!(missing.code, MISSING, "{}", missing.err);
    made(install.root(), "dddddddd4", &std::fs::read(&new).unwrap());
    let plan = plan_update(&install.there(), "eeeeeeee5").unwrap();
    made(install.root(), "eeeeeeee5", &std::fs::read(&new).unwrap());
    let wrong = run(&work, &switch_script(HOME_DIR, &plan), &local, None, b"");
    assert_eq!(wrong.code, NOT_THE_BUILD, "{}", wrong.err);
    assert_eq!((install.current().as_deref(), install.previous().as_deref()), (Some("cccccccc3"), Some("bbbbbbbb2")), "no pointer was moved");
}

#[test]
fn a_build_that_runs_is_kept_by_the_switch_and_the_switch_is_made() {
    let scratch = Scratch::new("windows-switch-running");
    let (work, local) = (scratch.create().to_path_buf(), scratch.path().join("local"));
    let Some(new) = says_build(&work, "dddddddd4") else { return };
    let install = kept_by_win_install(&local);
    let bytes = std::fs::read(&new).unwrap();
    // The oldest build is running: its program is held open, and not for deleting, which is what Windows refuses to remove it for.
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(install.exe("aaaaaaaa1").unwrap()).unwrap();
    let sent = run(&work, &send_script(HOME_DIR, "dddddddd4", bytes.len() as u64), &local, None, &bytes);
    assert_eq!(sent.code, 0, "{}", sent.err);
    let plan = plan_update(&install.there(), "dddddddd4").unwrap();
    assert_eq!(plan.prune, ["cursio-aaaaaaaa1"]);
    let switched = run(&work, &switch_script(HOME_DIR, &plan), &local, None, b"");
    assert_eq!((switched.code, switched.err.as_str()), (0, ""), "{}", switched.out);
    assert_eq!(install.current().as_deref(), Some("dddddddd4"));
    assert!(install.exe("aaaaaaaa1").unwrap().is_file(), "it is kept, and goes at the next update");
    drop(held);
}

#[test]
fn a_send_takes_away_the_folders_that_killed_tries_left_a_day_ago_and_not_a_younger_one() {
    let scratch = Scratch::new("windows-send-sweep");
    let (work, local) = (scratch.create().to_path_buf(), scratch.path().join("local"));
    let Some(new) = says_build(&work, "dddddddd4") else { return };
    let install = kept_by_win_install(&local);
    let root = install.root().to_path_buf();
    let bytes = std::fs::read(&new).unwrap();
    // The folders of tries of other builds that broke off with the connection, after which no line of the script ran: one of two days ago, which no one
    // uses now, and one of two minutes ago, which the try of a second window may be.
    let now = std::time::SystemTime::now();
    for (name, age) in [(".stage-oldbuild01", 2 * 24 * 3600), (".stage-youngbuild2", 120)] {
        std::fs::create_dir_all(root.join(name)).unwrap();
        std::fs::write(root.join(name).join(win_install::EXE), b"half").unwrap();
        crate::os_fs::set_modified(&root.join(name), now - std::time::Duration::from_secs(age)).unwrap();
    }
    let sent = run(&work, &send_script(HOME_DIR, "dddddddd4", bytes.len() as u64), &local, None, &bytes);
    assert_eq!((sent.code, sent.err.as_str()), (0, ""), "{}", sent.out);
    assert!(!root.join(".stage-oldbuild01").exists(), "the folder of a try that broke off two days ago is there for good");
    assert!(root.join(".stage-youngbuild2").join(win_install::EXE).is_file(), "the folder of a try of two minutes ago may be in use by a second window");
    assert!(install.exe("dddddddd4").unwrap().is_file(), "the build that was sent is there");
}

#[test]
fn the_start_script_runs_the_program_with_the_words_input_and_code_that_it_was_given() {
    let scratch = Scratch::new("windows-start");
    let work = scratch.create().join("a folder");
    std::fs::create_dir_all(&work).unwrap();
    let local = scratch.path().join("local");
    let Some(echo) = echoes(&work) else { return };
    let bare_path = system("System32").to_string_lossy().into_owned();
    let args: Vec<String> = [
        "--stdio", "gitops", "/work/my repo", "it's", "quo\"te", "back\\", "two words\\", "a\\\"b", "\"", "100%", "$(Write-Output injected)", "a;b|c&d", "\u{e9}\u{fc} \u{43f}", "", "\u{2018}x",
    ]
    .map(String::from)
    .to_vec();
    // The command is a path with a space in it, written as a person writes it, and the program is run with the words, and the input and the output
    // of the script: what is written to it is what comes back, and the code is the program's own.
    let command = format!("\"{}\" --flag", echo.display());
    let input: &[u8] = b"bytes\x00\xff\r\nthat go through";
    let ran = run(&work, &start_script(&command, &args), &local, Some(&bare_path), input);
    assert_eq!(ran.code, 7, "{}", ran.err);
    assert!(ran.raw.ends_with(input), "the input came out as it went in, byte for byte: {:?}", ran.raw);
    let said = String::from_utf8_lossy(&ran.raw[..ran.raw.len() - input.len()]).into_owned();
    let want: Vec<String> = ["--flag"].iter().map(|word| word.to_string()).chain(args.iter().cloned()).collect();
    let got: Vec<&str> = said.lines().map(|line| line.strip_prefix("arg:").unwrap_or(line)).collect();
    assert_eq!(got, want.iter().map(String::as_str).collect::<Vec<_>>(), "{said}");

    // A program that is not there ends with 127 and says `not found`, which is what the row of the Computer reads as Cursio that is not there.
    let none = run(&work, &start_script(r"C:\no\such\cursio.exe", &["--stdio".to_string()]), &local, Some(&bare_path), b"");
    assert_eq!(none.code, 127, "{}", none.out);
    assert!(none.err.contains("not found") && none.err.contains("cursio"), "{}", none.err);
    assert_eq!(crate::remote::needs_of(&none.err), Some(crate::remote::Needs::Cursio));
}

#[test]
fn cursios_own_program_is_the_build_that_current_names_and_a_pointer_that_names_none_is_not_believed() {
    let scratch = Scratch::new("windows-start-ours");
    let work = scratch.create().to_path_buf();
    let local = scratch.path().join("local");
    let Some(echo) = echoes(&work) else { return };
    let bare_path = system("System32").to_string_lossy().into_owned();
    let root = Install::in_local(&local).root().to_path_buf();
    std::fs::create_dir_all(root.join("bbbbbbbb2")).unwrap();
    std::fs::copy(&echo, root.join("bbbbbbbb2").join("cursio.exe")).unwrap();
    let start = start_script("cursio.exe", &["--stdio".to_string()]);
    // No pointer, and no cursio.exe on the PATH: not found.
    let none = run(&work, &start, &local, Some(&bare_path), b"");
    assert_eq!(none.code, 127, "{}", none.out);
    // A pointer that names the build: that program is run.
    std::fs::write(root.join("current"), "bbbbbbbb2\r\n").unwrap();
    let ran = run(&work, &start, &local, Some(&bare_path), b"");
    assert_eq!((ran.code, ran.out.trim()), (7, "arg:--stdio"), "{}", ran.err);
    // A pointer that names a build that is not there, a path, or nothing is not believed: the name is looked for on the PATH, and is not there.
    for pointer in ["cccccccc3\r\n", "..\\bbbbbbbb2\r\n", "\r\n", "", "bbbbbbbb2 x\r\n"] {
        std::fs::write(root.join("current"), pointer).unwrap();
        let ran = run(&work, &start, &local, Some(&bare_path), b"");
        assert_eq!(ran.code, 127, "{pointer:?}: {}", ran.out);
    }
}
