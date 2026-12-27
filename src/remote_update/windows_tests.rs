//! The update of a Windows computer (build182 t4): what `remote_update` asks of it, what it says when it cannot, and which program is sent to it.

use super::*;
use crate::config::MachineConfig;
use crate::remote_windows::{HOME_DIR as WINDOWS_DIR, MARK};
use std::cell::RefCell;

fn machine(command: Option<&str>) -> MachineConfig {
    MachineConfig { name: "pc".into(), host: "me@pc".into(), command: command.map(String::from), ssh_args: Vec::new(), watch: false }
}

/// Answers in place of the other computer, and says what it was asked: what a window sends is the script, whatever the system there reads it as.
struct Asked {
    said: RefCell<Vec<String>>,
    /// What each call answers, in order: the code it ended with, what it printed, and what it said on its error output.
    answers: RefCell<Vec<(i32, String, String)>>,
    got: RefCell<Vec<u8>>,
}

impl Asked {
    fn new(answers: &[(i32, &str, &str)]) -> Asked {
        let answers = answers.iter().rev().map(|(code, out, err)| (*code, out.to_string(), err.to_string())).collect();
        Asked { said: RefCell::new(Vec::new()), answers: RefCell::new(answers), got: RefCell::new(Vec::new()) }
    }

    fn answer(&self, script: &str) -> Result<Executed, String> {
        self.said.borrow_mut().push(script.to_string());
        let (code, stdout, stderr) = self.answers.borrow_mut().pop().expect("an answer for it");
        Ok(Executed { code, stdout, stderr })
    }
}

impl Ssh for Asked {
    fn run(&self, script: &str) -> Result<Executed, String> {
        self.answer(script)
    }

    fn put(&self, script: &str, body: &mut dyn Read) -> Result<Executed, String> {
        let mut bytes = Vec::new();
        body.read_to_end(&mut bytes).map_err(|error| error.to_string())?;
        *self.got.borrow_mut() = bytes;
        self.answer(script)
    }

    fn get(&self, script: &str, _: &mut dyn std::io::Write) -> Result<Executed, String> {
        self.answer(script)
    }
}

#[test]
fn a_computer_whose_command_is_a_windows_program_is_updated_in_the_folder_of_win_install() {
    assert_eq!(home_dir_of(&machine(None)), HOME_DIR);
    for command in ["~/bin/cursio", "cursio", "/opt/it's/cursio"] {
        assert_eq!(home_dir_of(&machine(Some(command))), HOME_DIR, "{command}");
    }
    for command in ["cursio.exe", r"C:\x\mine.exe", r"%LOCALAPPDATA%\Programs\Cursio\cursio.cmd"] {
        assert_eq!(home_dir_of(&machine(Some(command))), WINDOWS_DIR, "{command}");
    }
    // Its own Cursio is updated; a program of its own is not (as on any computer), and a bare `cursio` is what it always was.
    for command in ["cursio.exe", "cursio.cmd", r"%LOCALAPPDATA%\Programs\Cursio\cursio.cmd"] {
        assert_eq!(runs_own_program(&machine(Some(command))), None, "{command}");
    }
    for command in [r"D:\tools\cursio.exe", "mine.exe", "cursio", "~/bin/cursio", "/opt/cursio"] {
        assert_eq!(runs_own_program(&machine(Some(command))), Some(command), "{command}");
    }
    assert_eq!(runs_own_program(&machine(None)), None);
    assert_eq!(runs_own_program(&machine(Some("  "))), None);
}

#[test]
fn the_folder_of_the_builds_is_a_word_of_sh_for_most_computers_and_a_windows_path_for_a_windows_one() {
    // `CURSIO_REMOTE_DIR` is a folder of the shell there.
    assert_eq!(dir_for(&machine(None), None), HOME_DIR);
    assert_eq!(dir_for(&machine(None), Some("/tmp/x y".into())), "'/tmp/x y'");
    assert_eq!(dir_for(&machine(None), Some("  ".into())), HOME_DIR);
    let pc = machine(Some("cursio.exe"));
    assert_eq!(dir_for(&pc, None), WINDOWS_DIR);
    assert_eq!(dir_for(&pc, Some(r"D:\builds".into())), r"D:\builds");
    assert_eq!(dir_for(&pc, Some("/tmp/x".into())), WINDOWS_DIR, "a folder of `sh` is no folder of a Windows computer");
}

#[test]
fn an_update_of_a_windows_computer_asks_sends_and_switches_in_powershell_and_never_in_sh() {
    let scratch = crate::testkit::scratch::Scratch::new("windows-update");
    let exe = scratch.create().join("cursio.exe");
    std::fs::write(&exe, b"MZ the program of this build").unwrap();
    let size = std::fs::metadata(&exe).unwrap().len();
    let ours = Platform::parse("Windows amd64").unwrap();
    let ssh = Asked::new(&[(0, "platform Windows amd64\r\ncurrent cursio-aaa\r\nversion cursio-aaa\r\n", ""), (0, "", ""), (0, "bbb\r\n", "")]);
    let job = Job { ssh: &ssh, host: "me@pc", dir: WINDOWS_DIR };
    let mut steps = Vec::new();
    let outcome = update(&job, &ours, &exe, &[], "bbb", &mut |step| steps.push(step)).unwrap();
    let said = ssh.said.borrow();
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said.iter().all(|script| script.starts_with(MARK)), "every script is one of PowerShell: {said:?}");
    assert!(said[0].contains("'platform Windows '"), "{}", said[0]);
    assert!(said[1].contains("OpenStandardInput") && said[1].contains(&format!("$got -ne {size}")) && said[1].contains("$b = 'bbb'"), "{}", said[1]);
    assert!(said[2].contains("$b = 'bbb'") && said[2].contains("Point 'previous' 'aaa'") && said[2].contains("Point 'current' $b"), "{}", said[2]);
    assert_eq!(*ssh.got.borrow(), std::fs::read(&exe).unwrap(), "what was sent is this program");
    assert_eq!(steps.first(), Some(&Step::Asking));
    assert_eq!(steps.last(), Some(&Step::Switching));
    assert_eq!((outcome.build.as_str(), outcome.previous.as_deref(), outcome.sent), ("bbb", Some("aaa"), true));
}

#[test]
fn a_build_that_a_windows_computer_keeps_is_not_sent_again_and_going_back_switches_to_the_one_before() {
    let ours = Platform::parse("Windows amd64").unwrap();
    let kept = "platform Windows amd64\r\ncurrent cursio-bbb\r\nprevious cursio-aaa\r\nversion cursio-bbb\r\nversion cursio-aaa\r\n";
    for reply in ["", "aaa\r\n", "bbb-incomplete"] {
        let ssh = Asked::new(&[(0, kept, ""), (0, reply, "")]);
        let job = Job { ssh: &ssh, host: "me@pc", dir: WINDOWS_DIR };
        assert!(update(&job, &ours, Path::new("not-read"), &[], "bbb", &mut |_| {}).is_err());
        assert_eq!(ssh.said.borrow().len(), 2);
    }
    // A retry can lose its final reply too. A new look must still verify
    // the kept build without uploading or replacing either pointer.
    let ssh = Asked::new(&[(0, kept, ""), (255, "", ""), (0, kept, ""), (0, "bbb\r\n", "")]);
    let job = Job { ssh: &ssh, host: "me@pc", dir: WINDOWS_DIR };
    assert!(update(&job, &ours, Path::new("not-read"), &[], "bbb", &mut |_| {}).is_err());
    let outcome = update(&job, &ours, Path::new("not-read"), &[], "bbb", &mut |_| {}).unwrap();
    assert!(outcome.nothing && !outcome.sent && ssh.said.borrow().len() == 4, "{outcome:?}");
    let verification = &ssh.said.borrow()[3];
    assert!(verification.contains("Said $e") && !verification.contains("Point 'current' $b"));
    assert!(verification.contains("$p.ExitCode") && verification.contains(&format!("exit {STALE}")));

    let ssh = Asked::new(&[(0, kept, ""), (0, "aaa\r\n", "")]);
    let job = Job { ssh: &ssh, host: "me@pc", dir: WINDOWS_DIR };
    let back = roll_back(&job, &mut |_| {}).unwrap();
    let said = ssh.said.borrow();
    assert!(said.iter().all(|script| script.starts_with(MARK)), "{said:?}");
    assert!(said[1].contains("$b = 'aaa'") && said[1].contains("Point 'previous' 'bbb'") && said[1].contains("Point 'current' $b"), "{}", said[1]);
    assert!(back.rolled_back && back.previous.as_deref() == Some("bbb"), "{back:?}");
}

#[test]
fn a_mac_sends_a_windows_computer_the_build_made_for_windows_when_one_is_where_the_other_builds_are() {
    let scratch = crate::testkit::scratch::Scratch::new("windows-helper");
    let helpers = vec![scratch.create().to_path_buf()];
    let (theirs, ours) = (Platform::parse("Windows amd64").unwrap(), Platform::parse("Darwin arm64").unwrap());
    let exe = Path::new("/the/program/of/this/mac");
    let said = program_for("me@pc", &theirs, &ours, exe, &helpers).unwrap_err();
    assert!(said.contains("cursio-windows-x86_64.exe") && said.contains("Nothing was sent") && said.contains("CURSIO_HELPERS"), "{said}");
    std::fs::write(helpers[0].join("cursio-windows-x86_64.exe"), b"MZ").unwrap();
    assert_eq!(program_for("me@pc", &theirs, &ours, exe, &helpers).unwrap(), helpers[0].join("cursio-windows-x86_64.exe"));
    // A Windows window sends its own program to a Windows computer, and a kind with no build has the words that it always had.
    assert_eq!(program_for("me@pc", &theirs, &theirs, exe, &[]).unwrap(), exe);
    let other = Platform::parse("FreeBSD amd64").unwrap();
    assert!(program_for("me@bsd", &other, &ours, exe, &helpers).unwrap_err().contains("cursio-freebsd-x86_64"));
}

#[test]
fn install_there_is_for_the_door_that_asks_in_powershell_when_the_command_is_a_windows_program() {
    for command in ["cursio.exe", "cursio.cmd", r"C:\x\mine.exe", r"%LOCALAPPDATA%\Programs\Cursio\cursio.cmd"] {
        assert!(is_windows_computer(&machine(Some(command))), "{command}");
        // The door of the update is the one that has the Windows scripts, and it is the one whose folder this is.
        assert_eq!(home_dir_of(&machine(Some(command))), WINDOWS_DIR, "{command}");
    }
    for command in [None, Some("cursio"), Some("~/bin/cursio"), Some("/opt/it's/cursio"), Some("")] {
        assert!(!is_windows_computer(&machine(command)), "{command:?}: a line of sh is how a computer with a shell is put Cursio on");
    }
}

#[test]
fn the_app_of_a_mac_sends_a_windows_computer_the_file_that_bundle_sh_puts_in_its_remote_folder() {
    let scratch = crate::testkit::scratch::Scratch::new("windows-app");
    let app = scratch.create().join("Cursio.app");
    let remote = app.join("Contents/Resources/remote");
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::create_dir_all(&remote).unwrap();
    let exe = app.join("Contents/MacOS/cursio");
    std::fs::write(&exe, b"the program of the app").unwrap();
    std::fs::write(remote.join("cursio-linux-x86_64"), b"ELF").unwrap();
    let (theirs, ours) = (Platform::parse("Windows amd64").unwrap(), Platform::parse("Darwin arm64").unwrap());
    let dirs = crate::remote::helper_dirs(&exe);
    // An app that was bundled with the programs for Linux alone has nothing for a Windows PC, and says which file it needs.
    let said = program_for("me@pc", &theirs, &ours, &exe, &dirs).unwrap_err();
    assert!(said.contains("cursio-windows-x86_64.exe") && said.contains("Nothing was sent"), "{said}");
    std::fs::write(remote.join("cursio-windows-x86_64.exe"), b"MZ").unwrap();
    let sent = program_for("me@pc", &theirs, &ours, &exe, &dirs).unwrap();
    assert_eq!(std::fs::read(sent).unwrap(), b"MZ");
    // The name that the window looks for and the name that the script that makes the app gives the file are written in two places: they are one.
    let bundle = std::fs::read_to_string(crate::testkit::tree::root().join("bundle.sh")).unwrap();
    assert!(bundle.contains(&format!("{}.exe", theirs.file())), "bundle.sh does not name {}.exe", theirs.file());
}

#[test]
fn a_computer_that_has_no_sh_is_told_that_it_is_asked_by_its_command() {
    let said = "'sh' is not recognized as an internal or external command,\r\noperable program or batch file.\r\n";
    // A Windows computer whose entry has no `command` is asked in `sh`, as every computer is: the look of it ends there, in words that help.
    let ssh = Asked::new(&[(1, "", said)]);
    let error = look(&Job { ssh: &ssh, host: "me@pc", dir: HOME_DIR }).unwrap_err();
    assert!(error.contains("me@pc has no `sh`") && error.contains("`command`") && error.contains("cursio.exe"), "{error}");
    assert_eq!(crate::remote::needs_of(&error), Some(crate::remote::Needs::Cursio), "the row says that Cursio is not there: {error}");
    // Any other failure is told as it was.
    let done = Executed { code: 2, stdout: String::new(), stderr: "boom\n".to_string() };
    assert_eq!(failed("me@box", &done), "me@box could not do it: boom");
}

#[test]
fn the_guarded_windows_switch_fits_the_transport_with_retained_builds() {
    let names = (0..7).map(|id| format!("cursio-{id:040}")).collect::<Vec<_>>();
    let there = There {
        platform: Platform::parse("Windows amd64"),
        current: Some(names[0].clone()),
        previous: Some(names[1].clone()),
        versions: names,
    };
    let plan = plan_update(&there, &"f".repeat(40)).unwrap();
    let digest = "d".repeat(64);
    let target = format!("computer:{}", WINDOWS_DIR);
    for expected in [None, Some(digest.as_str())] {
        let script = crate::remote_windows::switch_after_look(WINDOWS_DIR, &plan, &there, expected, Some(&target));
        let body: Vec<_> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(crate::remote_windows::encoded(&script).ends_with(&crate::mcp::base64(&body)));
    }
}
