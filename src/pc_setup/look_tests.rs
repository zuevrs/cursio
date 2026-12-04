//! The look at this PC where it can be run on any system: the port is asked of real sockets on this computer, the key file is read from real files, the accounts' groups from the text that `whoami` prints, and a
//! program is started and stopped for real. What only Windows can say (the service, the firewall, the networks) is the script's, and the facts it prints are the verdicts' tests (`tests`).

use super::probe::{self, account_of, count_keys, key_file_of, look_at_key_file, place_of, port_of, sid_of};
use super::*;
use std::io::Write as _;
use std::net::{SocketAddr, TcpListener};
use std::path::PathBuf;
use std::time::Duration;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-pcsetup-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    dir
}

/// A server on this computer that says `said` to the first one that connects and then keeps the connection open for a while.
fn serve(said: &'static [u8]) -> SocketAddr {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a port");
    let addr = listener.local_addr().expect("its address");
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.write_all(said);
            let _ = stream.flush();
            std::thread::sleep(Duration::from_millis(1500));
        }
    });
    addr
}

const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOyKq0xq7z7g1m8Zr2a3m5wq0e1xQ1u3p9c0e5xg7mZk alice@mac";

#[test]
fn a_server_that_says_ssh_is_ssh_and_one_that_says_other_words_or_none_is_something_else() {
    let wait = Duration::from_secs(10);
    assert_eq!(port_of(serve(b"SSH-2.0-OpenSSH_for_Windows_9.5\r\nmore"), wait), Port::Ssh("SSH-2.0-OpenSSH_for_Windows_9.5".into()));
    assert_eq!(port_of(serve(b"HTTP/1.1 400 Bad Request\r\n"), wait), Port::Other);
    assert_eq!(port_of(serve(b""), Duration::from_millis(300)), Port::Other, "a server that accepts and says nothing is listening, and is no ssh");
}

#[test]
fn a_port_that_nothing_listens_on_is_silent() {
    let addr = {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("a port");
        listener.local_addr().expect("its address")
    };
    assert_eq!(port_of(addr, Duration::from_secs(5)), Port::Silent);
}

#[test]
fn the_banner_of_a_server_is_cut_to_its_first_line_and_a_length_that_the_page_can_hold() {
    let long: &'static [u8] = b"SSH-2.0-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n";
    let Port::Ssh(banner) = port_of(serve(long), Duration::from_secs(10)) else { panic!("ssh") };
    assert_eq!(banner.chars().count(), 80);
}

#[test]
fn the_banner_of_a_server_is_cut_between_whole_letters_and_not_through_a_letter_and_its_accent() {
    // The 80th character is an `e` and the 81st is the accent that goes on it: a cut after the 80th shows the `e` without its accent.
    let said: &'static [u8] = Box::leak(format!("SSH-2.0-{}e\u{301}\r\n", "a".repeat(71)).into_bytes().into_boxed_slice());
    let Port::Ssh(banner) = port_of(serve(said), Duration::from_secs(10)) else { panic!("ssh") };
    assert_eq!(banner, format!("SSH-2.0-{}", "a".repeat(71)), "the letter that does not fit with its accent is left out whole");
}

#[test]
fn the_keys_of_a_file_are_the_lines_that_have_a_type_of_key_and_its_base64() {
    assert_eq!(count_keys(KEY), 1);
    assert_eq!(count_keys(&format!("{KEY}\r\n{KEY}\r\n")), 2, "the line end of Windows");
    assert_eq!(count_keys(&format!("# {KEY}\n\n   \n{KEY}\nnot a key\n")), 1, "a comment, a blank line and a line of other words are no key");
    assert_eq!(count_keys(&format!("command=\"echo hi\",no-pty {KEY}")), 1, "options may come first");
    assert_eq!(count_keys("ecdsa-sha2-nistp256 AAAAE2VjZHNhLXNoYTItbmlzdHAyNTYAAAAIbmlzdHAyNTY= x\nsk-ssh-ed25519@openssh.com AAAAGnNrLXNzaC1lZDI1NTE5QG9wZW5zc2guY29t y\nssh-rsa AAAAB3NzaC1yc2E z"), 3);
    assert_eq!(count_keys("ssh-ed25519 notbase64 x"), 0);
    assert_eq!(count_keys("ssh-ed25519"), 0);
    assert_eq!(count_keys("-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAABG5vbmU\n-----END OPENSSH PRIVATE KEY-----"), 0, "a private key is no key to be let in by");
    assert_eq!(count_keys(""), 0);
}

#[test]
fn a_file_of_utf16_that_a_redirect_of_powershell_makes_holds_no_key_for_sshd_and_so_none_here() {
    let text: String = format!("\u{feff}{KEY}\r\n");
    let bytes: Vec<u8> = text.encode_utf16().flat_map(|unit| unit.to_le_bytes()).collect();
    let dir = scratch("utf16");
    let file = dir.join("administrators_authorized_keys");
    std::fs::write(&file, bytes).expect("written");
    assert_eq!(look_at_key_file(&file), Keys::Readable { keys: 0 });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_key_file_that_is_not_there_is_missing_and_one_that_is_there_is_read_for_its_keys() {
    let dir = scratch("keyfile");
    let file = dir.join("authorized_keys");
    assert_eq!(look_at_key_file(&file), Keys::Missing);
    assert_eq!(look_at_key_file(&dir.join("no folder").join("authorized_keys")), Keys::Missing);
    std::fs::write(&file, "").expect("written");
    assert_eq!(look_at_key_file(&file), Keys::Readable { keys: 0 });
    std::fs::write(&file, format!("{KEY}\n# a note\n{KEY}\n")).expect("written");
    assert_eq!(look_at_key_file(&file), Keys::Readable { keys: 2 });
    std::fs::write(&file, [0xff_u8, 0xfe, 0x00, 0x80, 0x81]).expect("written");
    assert_eq!(look_at_key_file(&file), Keys::Readable { keys: 0 }, "bytes that are no text are read as text that holds none");
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn a_key_file_that_this_window_may_not_open_is_there_and_closed_with_its_size() {
    use std::os::unix::fs::PermissionsExt as _;
    if crate::testkit::atomic_file::kit::is_root() {
        return;
    }
    let dir = scratch("closed");
    let file = dir.join("administrators_authorized_keys");
    std::fs::write(&file, KEY).expect("written");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).expect("closed");
    assert_eq!(look_at_key_file(&file), Keys::Closed { len: Some(KEY.len() as u64) });
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).expect("closed");
    assert_eq!(look_at_key_file(&file), Keys::Closed { len: None }, "a folder that cannot be looked into hides the size and not that something may be there");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).expect("opened");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_administrator_is_told_by_the_group_in_any_language_and_a_window_is_elevated_by_its_level_of_trust() {
    let groups = |level: &str, admin: &str| {
        format!(
            "\"Everyone\",\"Well-known group\",\"S-1-1-0\",\"Mandatory group, Enabled by default, Enabled group\"\r\n\
             \"{admin}\",\"Alias\",\"S-1-5-32-544\",\"Group used for deny only\"\r\n\
             \"Mandatory Label\\{level}\",\"Label\",\"{}\",\"\"\r\n",
            if level.starts_with("High") { "S-1-16-12288" } else { "S-1-16-8192" }
        )
    };
    assert_eq!(account_of(&groups("Medium Mandatory Level", r"BUILTIN\Administrators")), (Account::Administrator, false));
    assert_eq!(account_of(&groups("High Mandatory Level", r"BUILTIN\Administrators")), (Account::Administrator, true));
    assert_eq!(account_of(&groups("Medium Mandatory Level", r"ВСТРОЕННЫЕ\Администраторы")), (Account::Administrator, false));
    let person = "\"Everyone\",\"Well-known group\",\"S-1-1-0\",\"x\"\r\n\"BUILTIN\\Users\",\"Alias\",\"S-1-5-32-545\",\"x\"\r\n\"Mandatory Label\\Medium Mandatory Level\",\"Label\",\"S-1-16-8192\",\"\"";
    assert_eq!(account_of(person), (Account::Standard, false));
    assert_eq!(account_of(""), (Account::Unknown, false));
    assert_eq!(account_of("ERROR: Access is denied."), (Account::Unknown, false));
}

#[test]
fn the_number_of_the_account_is_read_from_the_table_that_whoami_prints() {
    assert_eq!(sid_of("\"DESK-4F2K\\alice\",\"S-1-5-21-111-222-333-1001\"\r\n").as_deref(), Some("S-1-5-21-111-222-333-1001"));
    assert_eq!(sid_of("\"ПК\\Алиса\",\"S-1-5-21-1-2-3-500\"").as_deref(), Some("S-1-5-21-1-2-3-500"));
    assert_eq!(sid_of("ERROR: something"), None);
    assert_eq!(sid_of("\"x\",\"S-1-\""), None);
    assert_eq!(sid_of("\"x\",\"S-1-5-21-1; calc\""), None, "what is not a number is never put in a command");
    assert_eq!(sid_of(""), None);
}

#[test]
fn the_file_that_sshd_reads_is_the_shared_one_for_an_administrator_and_the_persons_own_for_anyone_else() {
    let (profile, data) = (PathBuf::from("people").join("alice"), PathBuf::from("data"));
    let shared = data.join("ssh").join("administrators_authorized_keys");
    let own = profile.join(".ssh").join("authorized_keys");
    let (profile, data) = (profile.as_path(), data.as_path());
    assert_eq!(key_file_of(Account::Administrator, Some(profile), Some(data)), (shared, true));
    assert_eq!(key_file_of(Account::Standard, Some(profile), Some(data)), (own.clone(), false));
    assert_eq!(key_file_of(Account::Administrator, Some(profile), None), (PathBuf::new(), true));
    assert_eq!(key_file_of(Account::Standard, None, Some(data)), (PathBuf::new(), false));
    assert_eq!(key_file_of(Account::Unknown, None, None), (PathBuf::new(), false));
    assert_eq!(key_file_of(Account::Unknown, Some(profile), Some(data)), (own, false), "where the account is not known and the shared file is not there, the person's own is the one");
}

#[test]
fn where_the_account_is_not_known_the_shared_file_is_taken_when_it_is_there() {
    let dir = scratch("unknown_account");
    let data = dir.join("data");
    std::fs::create_dir_all(data.join("ssh")).expect("folder");
    std::fs::write(data.join("ssh").join("administrators_authorized_keys"), KEY).expect("written");
    let profile = dir.join("alice");
    assert_eq!(key_file_of(Account::Unknown, Some(profile.as_path()), Some(data.as_path())), (data.join("ssh").join("administrators_authorized_keys"), true));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn cursio_is_found_by_the_launcher_of_its_install_when_it_has_one_and_by_its_own_program_when_not() {
    let dir = scratch("place");
    let exe = dir.join("0.1.0-alpha.7").join("cursio.exe");
    std::fs::create_dir_all(exe.parent().expect("folder")).expect("folder");
    std::fs::write(&exe, "").expect("written");
    let program = Place { path: exe.display().to_string(), launcher: false };
    assert_eq!(place_of(Some(&exe)), Some(program.clone()), "no launcher beside the builds, so the program is the place");
    let launcher = dir.join(crate::win_install::LAUNCHER);
    std::fs::write(&launcher, "").expect("written");
    assert_eq!(place_of(Some(&exe)), Some(Place { path: launcher.display().to_string(), launcher: true }));
    let elsewhere = dir.join("tools").join("bin").join("cursio.exe");
    assert_eq!(place_of(Some(&elsewhere)), Some(Place { path: elsewhere.display().to_string(), launcher: false }), "a folder with no launcher beside it is no install");
    assert_eq!(place_of(None), None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_script_of_the_look_changes_nothing_on_the_pc_and_has_no_double_quote() {
    let script = probe::SCRIPT;
    assert!(!script.contains('"'), "one argument that no way of quoting changes");
    for change in ["Set-", "New-Item", "Remove-", "Add-", "Start-", "Stop-", "Restart-", "Enable-", "Disable-", "Out-File", "Invoke-", "Install-", "icacls", "Add-Content", "Set-Content"] {
        assert!(!script.contains(change), "the look only reads: {change}");
    }
    assert!(!script.contains(" > ") && !script.contains(">>"), "no redirect to a file");
}

#[test]
fn the_script_prints_each_key_that_the_text_of_a_look_is_read_by() {
    for key in ["sshd", "sshd_start", "rule", "rule_enabled", "rule_profile", "net", "nets", "addr", "acl"] {
        assert!(probe::SCRIPT.contains(&format!("'{key}=")), "{key}");
    }
}

#[cfg(unix)]
mod program {
    use super::*;
    use std::path::Path;
    use std::time::Instant;

    /// Runs `sh -c script`, again where the system could not start it a moment ago (a test run with many others at once can be refused a new process now and then).
    fn ran(script: &str, envs: &[(&str, String)], limit: Duration) -> Option<String> {
        let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
        loop {
            if let Some(said) = probe::run(Path::new("/bin/sh"), &["-c", script], envs, limit) {
                return Some(said);
            }
            if Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn what_a_program_prints_comes_back_and_the_variables_it_was_given_are_in_its_environment() {
        assert_eq!(ran("echo one; echo two", &[], Duration::from_secs(20)).as_deref(), Some("one\ntwo\n"));
        assert_eq!(ran("echo \"$CURSIO_PC_TEST\"", &[("CURSIO_PC_TEST", "a b".to_string())], Duration::from_secs(20)).as_deref(), Some("a b\n"));
    }

    #[test]
    fn a_program_that_does_not_end_in_time_is_stopped_and_gives_nothing() {
        // A try that is refused a process at once says nothing either, so only a try that took its whole time is the one that shows it.
        let mut waited = Duration::ZERO;
        for _ in 0..40 * crate::testkit::slack() as usize {
            let started = Instant::now();
            assert_eq!(probe::run(Path::new("/bin/sh"), &["-c", "exec sleep 30"], &[], Duration::from_millis(300)), None);
            waited = started.elapsed();
            if waited >= Duration::from_millis(300) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(waited >= Duration::from_millis(300), "the program was started");
        // Under the thirty seconds that the program itself sleeps, however slow the machine: a call that waited them out is what this tells from one that was stopped.
        assert!(waited < crate::testkit::slack_below(Duration::from_secs(15), Duration::from_secs(30)), "and stopped, not waited for");
    }

    #[test]
    fn a_program_that_is_not_there_gives_nothing() {
        assert_eq!(probe::run(Path::new("/no/such/program"), &[], &[], Duration::from_secs(1)), None);
    }
}
