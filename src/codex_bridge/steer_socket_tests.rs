//! The name of a Thread's steering socket when the temporary folder is long (fix107 s3). A socket address takes 103 bytes on a Mac and the
//! name is `cursio-steer-UID/PID-N.sock` under the temporary folder, so a `TMPDIR` of about 75 bytes or more (a sandbox's own, a long home)
//! left a name that the relay could not listen at, and steering went the old way without a word. The name now falls back to
//! `/tmp/cursio-steer-UID`, a folder made and checked the same way, and stays where it was when it fits.

#[cfg(unix)]
use super::*;

/// Set in the process that the test below starts: it names a socket with the temporary folder that the test gave it and says what it found.
/// The value is `inside` where the name is wanted in the temporary folder and `fallback` where it is wanted in `/tmp`.
#[cfg(unix)]
const CHILD: &str = "CURSIO_STEER_NAME_TEST_CHILD";
#[cfg(unix)]
const TEST: &str = "codex_bridge::steer_socket_tests::a_long_temporary_folder_leaves_the_steering_socket_a_name_that_fits_and_a_short_one_keeps_its_place";

/// A folder under `/tmp` whose path is exactly `bytes` long, made, and taken away when the test process ends.
#[cfg(unix)]
fn temp_of(bytes: usize) -> PathBuf {
    let head = format!("/tmp/cst{}-", std::process::id());
    assert!(bytes > head.len(), "{bytes} bytes is room for the name {head}");
    let folder = PathBuf::from(format!("{head}{}", "a".repeat(bytes - head.len())));
    std::fs::create_dir_all(&folder).unwrap();
    crate::testkit::scratch::remove_at_exit(folder.clone());
    assert_eq!(folder.as_os_str().len(), bytes);
    folder
}

/// What the process that was given a temporary folder finds: the name fits a socket address, it is in a folder of this user's alone, it is
/// where the test said, and a relay can listen there and a sender would trust what it finds.
#[cfg(unix)]
fn child(wanted: &str) {
    let temp = std::env::temp_dir();
    let socket = steer_socket_for_child();
    assert_eq!(
        crate::config::socket_path_problem(&socket),
        None,
        "a name that does not fit a socket would steer nothing (the temporary folder is {} bytes, the name {})",
        temp.as_os_str().len(),
        socket.display()
    );
    let folder = socket.parent().unwrap();
    // SAFETY: geteuid cannot fail.
    let me = unsafe { libc::geteuid() };
    let meta = std::fs::symlink_metadata(folder).unwrap();
    assert!(meta.is_dir() && meta.uid() == me && meta.mode() & 0o077 == 0, "{} is not a folder of this user's alone", folder.display());
    match wanted {
        "inside" => assert!(folder.starts_with(&temp), "{} fits, so it stays in the temporary folder {}", socket.display(), temp.display()),
        _ => assert!(!folder.starts_with(&temp), "{} does not fit, so the name is not in the temporary folder {}", socket.display(), temp.display()),
    }
    match crate::peer::bind_private(&socket) {
        Ok(listener) => {
            assert!(crate::peer::own_socket(&socket), "the sender would not trust the socket that the relay made at {}", socket.display());
            drop(listener);
            let _ = std::fs::remove_file(&socket);
        }
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => println!("SKIPPED: this place does not let a program listen on a socket ({error})"),
        Err(error) => panic!("a relay cannot listen at {}: {error}", socket.display()),
    }
}

#[cfg(unix)]
#[test]
fn a_long_temporary_folder_leaves_the_steering_socket_a_name_that_fits_and_a_short_one_keeps_its_place() {
    if let Ok(wanted) = std::env::var(CHILD) {
        return child(&wanted);
    }
    // 40 bytes leave room, 80 and 100 do not (the name takes about 30 more); a Mac's socket address takes 103.
    for (bytes, wanted) in [(40, "inside"), (80, "fallback"), (100, "fallback")] {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args(["--test-threads", "1", "--exact", TEST])
            .env(CHILD, wanted)
            .env("TMPDIR", temp_of(bytes))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let child = crate::catalogue::spawn_until(&mut command, std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(10))).expect("this test binary starts again");
        let out = child.wait_with_output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success() && said.contains("1 passed; 0 failed"), "a temporary folder of {bytes} bytes:\n{said}");
    }
}
