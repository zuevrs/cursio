//! What an update puts on the wire: the program compressed, to a computer that says it has `gzip` to take it out (and where this build can compress), the program as it is to
//! any other, and a script that takes a compressed program out whole or not at all.

use super::*;
use std::cell::RefCell;
#[cfg(unix)]
use std::process::Command;

/// Answers in the other computer's place: the first call, the look, is answered with `looked` and every other ends well; what is put is kept as it came, with the
/// scripts that asked for it.
struct Taking {
    looked: &'static str,
    said: RefCell<Vec<String>>,
    got: RefCell<Vec<u8>>,
}

impl Taking {
    fn new(looked: &'static str) -> Taking {
        Taking { looked, said: RefCell::new(Vec::new()), got: RefCell::new(Vec::new()) }
    }
}

impl Ssh for Taking {
    fn run(&self, script: &str) -> Result<Executed, String> {
        self.said.borrow_mut().push(script.to_string());
        let stdout = if self.said.borrow().len() == 1 { self.looked.to_string() } else { "bbb\n".into() };
        Ok(Executed { code: 0, stdout, stderr: String::new() })
    }

    fn put(&self, script: &str, body: &mut dyn Read) -> Result<Executed, String> {
        self.said.borrow_mut().push(script.to_string());
        let mut bytes = Vec::new();
        body.read_to_end(&mut bytes).map_err(|error| error.to_string())?;
        *self.got.borrow_mut() = bytes;
        Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() })
    }

    fn get(&self, _: &str, _: &mut dyn std::io::Write) -> Result<Executed, String> {
        Err("nothing is fetched by an update".to_string())
    }
}

/// A program of text that says which build it is, with a lot of lines after that nothing runs, so that it is worth compressing.
fn a_program(name: &str, build: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-wire-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut text = format!("#!/bin/sh\necho {build}\nexit 0\n");
    for line in 0..30_000 {
        text.push_str(&format!("# {line} the lines after the third are the part of a program that makes it big\n"));
    }
    let path = dir.join("cursio");
    #[cfg(unix)]
    crate::testkit::stage::executable(&path, text);
    #[cfg(windows)]
    crate::testkit::stage_windows::shell_script(&path, &text);
    path
}

fn update_with(ssh: &Taking, dir: &str, ours: &str, exe: &Path) -> (Vec<Step>, Result<Outcome, String>) {
    let mut steps = Vec::new();
    let job = Job { ssh, host: "me@devbox", dir };
    let outcome = update(&job, &Platform::parse(ours).unwrap(), exe, &[], "bbb", &mut |step| steps.push(step));
    (steps, outcome)
}

#[cfg(feature = "gui")]
#[test]
fn an_update_sends_the_program_compressed_to_a_computer_that_says_it_has_gzip() {
    let exe = a_program("gzip", "bbb");
    let ssh = Taking::new("platform Linux x86_64\ngzip yes\n");
    let (steps, outcome) = update_with(&ssh, HOME_DIR, "Linux x86_64", &exe);
    outcome.unwrap();
    let said = ssh.said.borrow();
    assert!(said[1].contains("gzip -dc >") && !said[1].contains("cat >"), "{}", said[1]);
    let program = std::fs::read(&exe).unwrap();
    let got = ssh.got.borrow();
    assert!(got.len() * 2 < program.len(), "{} of {} bytes: it was not made smaller", got.len(), program.len());
    let mut taken_out = Vec::new();
    flate2::read::GzDecoder::new(&got[..]).read_to_end(&mut taken_out).unwrap();
    assert_eq!(taken_out, program, "what the far end takes out is the program");
    // The row that says how far it has come counts the file and not the compressed bytes, and ends at the whole of it.
    assert!(matches!(steps.iter().rev().nth(1), Some(Step::Sending { sent, of }) if *sent == *of && *of == program.len() as u64), "{steps:?}");
    std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
}

#[test]
fn an_update_sends_the_program_as_it_is_to_a_computer_that_does_not_say_it_has_gzip() {
    let exe = a_program("no-gzip", "bbb");
    let ssh = Taking::new("platform Linux x86_64\n");
    update_with(&ssh, HOME_DIR, "Linux x86_64", &exe).1.unwrap();
    let said = ssh.said.borrow();
    assert!(said[1].contains("cat >") && !said[1].contains("gzip -dc"), "{}", said[1]);
    assert_eq!(*ssh.got.borrow(), std::fs::read(&exe).unwrap());
    std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
}

#[test]
fn a_windows_computer_is_sent_the_program_as_it_is_whatever_the_answer_says() {
    let exe = a_program("windows", "bbb");
    let ssh = Taking::new("platform Windows amd64\ngzip yes\n");
    update_with(&ssh, crate::remote_windows::HOME_DIR, "Windows amd64", &exe).1.unwrap();
    assert!(!ssh.said.borrow()[1].contains("gzip"), "{}", ssh.said.borrow()[1]);
    assert_eq!(*ssh.got.borrow(), std::fs::read(&exe).unwrap());
    std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
}

#[test]
fn the_question_to_a_computer_has_a_line_for_gzip_and_the_answer_is_read_from_it() {
    assert!(has_gzip("platform Linux x86_64\ngzip yes\n"));
    assert!(!has_gzip("platform Linux x86_64\nversion cursio-aaa\n"));
    // A login that says it is no answer, and the platform's own lines are parsed as they were.
    assert!(!has_gzip("gzip is not here\n"));
    assert_eq!(There::parse("platform Linux x86_64\ngzip yes\n"), There::parse("platform Linux x86_64\n"));
    #[cfg(unix)]
    {
        let said = Command::new("sh").arg("-c").arg(look_script("/nowhere/at/all")).output().unwrap();
        assert!(said.status.success(), "the question ends well on a computer that has no folder of builds");
        let said = String::from_utf8_lossy(&said.stdout).into_owned();
        assert_eq!(has_gzip(&said), Command::new("sh").arg("-c").arg("command -v gzip").output().unwrap().status.success(), "{said}");
    }
}

#[cfg(all(unix, feature = "gui"))]
mod script {
    use super::*;
    use std::io::Write as _;
    use std::process::{Command, Stdio};

    /// Runs `script` on this computer with `bytes` as its input, and says how it ended and what it said.
    fn run_with_input(script: &str, bytes: Vec<u8>) -> (Option<i32>, String) {
        let mut child = Command::new("sh").arg("-c").arg(script).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let writing = std::thread::spawn(move || stdin.write_all(&bytes));
        let done = child.wait_with_output().unwrap();
        // A script that ended before it read it all leaves the writer with a broken pipe, which is no fault of the test.
        let _ = writing.join().unwrap();
        (done.status.code(), String::from_utf8_lossy(&done.stderr).into_owned())
    }

    fn compressed(file: &Path) -> Vec<u8> {
        let mut bytes = Vec::new();
        crate::remote::on_the_wire(std::fs::File::open(file).unwrap(), true).read_to_end(&mut bytes).unwrap();
        bytes
    }

    fn kept_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn the_script_that_takes_a_compressed_program_out_keeps_it_whole_and_keeps_nothing_of_a_cut_one() {
        let exe = a_program("script", "bbb");
        let size = std::fs::metadata(&exe).unwrap().len();
        let bytes = compressed(&exe);
        let there = exe.parent().unwrap().join("there");
        let script = send_script_gzip(&quote(there.to_str().unwrap()), "bbb", size);
        // A stream that ends whole is counted as the program it makes, not as the bytes that came, and is kept under the name of its build.
        let (code, said) = run_with_input(&script, bytes.clone());
        assert_eq!(code, Some(0), "{said}");
        assert_eq!(std::fs::read(there.join("cursio-bbb")).unwrap(), std::fs::read(&exe).unwrap());
        std::fs::remove_dir_all(&there).unwrap();
        // The same stream for a program that is said to be another size does not end well, and says how many bytes there were.
        let (code, said) = run_with_input(&send_script_gzip(&quote(there.to_str().unwrap()), "bbb", size + 1), bytes.clone());
        assert_eq!(code, Some(SHORT), "{said}");
        assert!(!kept_in(&there).iter().any(|name| name.starts_with("cursio-") || name.starts_with(".cursio-new")), "{:?}", kept_in(&there));
        // A stream that stops half way is gzip's to say, and nothing of it is kept.
        let (code, said) = run_with_input(&script, bytes[..bytes.len() / 2].to_vec());
        assert!(matches!(code, Some(code) if code != 0), "{code:?} {said}");
        assert!(said.contains("gzip"), "{said}");
        assert!(!kept_in(&there).iter().any(|name| name.starts_with("cursio-") || name.starts_with(".cursio-new")), "{:?}", kept_in(&there));
        std::fs::remove_dir_all(exe.parent().unwrap()).unwrap();
    }
}
