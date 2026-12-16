//! The old versions of the adapters (`adapters_prune.rs`): which of the folders of a home nothing wants, and that a program running from one keeps it. Each test has a home of its own under the
//! temporary folder; no adapter is installed and no real agent is started (the one program that runs is a `sh` that sleeps).

use super::prune::{as_windows_compares, named_in, old_folders, rank, without_verbatim};
use super::*;
use crate::testkit::scratch::Scratch;

/// A folder of an adapter in `home` with a file in it, as a package leaves one.
fn made(home: &Path, name: &str) {
    let path = home.join(name).join("node_modules");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("index.js"), vec![7u8; 4096]).unwrap();
}

/// The names of the folders that `old_folders` gives, sorted.
fn old_names(home: &Path, used: &[&str]) -> Vec<String> {
    let used = used.iter().map(|name| name.to_string()).collect();
    old_folders(home, &used).iter().map(|path| path.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

#[test]
fn versions_are_ranked_by_their_numbers_and_a_release_comes_after_its_pre_release() {
    assert!(rank("0.99.0") < rank("0.102.0"), "numbers, not letters: 99 is before 102");
    assert!(rank("2.6.0") < rank("2.12.1") && rank("2.12.1") < rank("2.13.0"));
    assert!(rank("1.0.0-beta.2") < rank("1.0.0"), "the release is after its pre-release");
    assert!(rank("1.0") < rank("1.0.1"), "a shorter version is before a longer one that starts the same");
}

#[cfg(unix)]
#[test]
fn a_word_of_a_command_line_names_the_folder_of_the_adapters_it_is_in_and_no_other() {
    use super::prune::folder_in;
    let prefixes = vec!["/h/adapters/".to_string(), "/private/h/adapters/".to_string()];
    assert_eq!(folder_in("/h/adapters/claude-0.9.0/node_modules/x/index.js", &prefixes).as_deref(), Some("claude-0.9.0"));
    assert_eq!(folder_in("--require=/h/adapters/codex-2.1.0/hook.js", &prefixes).as_deref(), Some("codex-2.1.0"));
    assert_eq!(folder_in("/private/h/adapters/pi-0.0.3", &prefixes).as_deref(), Some("pi-0.0.3"), "the path as the system has it");
    assert_eq!(folder_in("/h/adapters-elsewhere/claude-0.9.0/x.js", &prefixes), None, "another folder that starts with the same letters");
    assert_eq!(folder_in("/h/adapters/", &prefixes), None, "no folder named");
    assert_eq!(folder_in("node", &prefixes), None);
}

#[test]
fn a_command_line_of_windows_names_the_folders_it_runs_from_in_any_letters_and_with_either_slash() {
    let scratch = Scratch::new("adapters-named-in");
    // A home with a space in its path, as a PC's user may have, which a command line says inside quotes.
    let home = scratch.create().join("Anna Smith").join("adapters");
    for name in ["claude-7.99.0", "claude-7.99.0-beta.1", "codex-7.3.0", "pi-7.0.34", "pi-7.0.35", "elsewhere-1.0.0"] {
        made(&home, name);
    }
    // The home as a PC writes it: with backslashes.
    let there = home.to_string_lossy().replace('/', "\\");
    let used = |lines: &[String]| named_in(&home, lines).into_iter().collect::<Vec<_>>();

    let script = format!(r#""C:\Program Files\nodejs\node.exe" "{there}\claude-7.99.0\node_modules\x\index.js" --stdio"#);
    assert_eq!(used(&[script]), ["claude-7.99.0"], "a script in a quoted path with a space in it");
    let beta = format!(r"node.exe {there}\claude-7.99.0-beta.1\x.js");
    assert_eq!(used(&[beta]), ["claude-7.99.0-beta.1"], "a longer name that begins the same is not the shorter one");
    let loud = format!("node.exe --require={}/CODEX-7.3.0/hook.js", there.to_uppercase().replace('\\', "/"));
    assert_eq!(used(&[loud]), ["codex-7.3.0"], "any letters and either slash name the folder, as the disk has it");
    let json = format!(r#"node.exe --config {{"path":"{}\\pi-7.0.34\\x.js"}}"#, there.replace('\\', r"\\"));
    assert_eq!(used(&[json]), ["pi-7.0.34"], "a path that went through JSON has its backslashes doubled");
    let at_end = format!(r#"tool.exe --cwd="{there}\pi-7.0.35""#);
    assert_eq!(used(&[at_end]), ["pi-7.0.35"], "the folder itself, at the end of a word");
    let bare = format!(r"tool.exe {there}\codex-7.3.0");
    assert_eq!(used(&[bare]), ["codex-7.3.0"], "the folder itself, at the end of the line");
    // Many programs, each one line: what each names is told, and once.
    let many = vec![
        r"C:\Windows\System32\cmd.exe /d /c ping -n 3 127.0.0.1".to_string(),
        format!(r"node.exe {there}\codex-7.3.0\a.js"),
        format!(r"node.exe {there}\codex-7.3.0\b.js {there}\pi-7.0.34\c.js"),
    ];
    assert_eq!(used(&many), ["codex-7.3.0", "pi-7.0.34"]);

    let elsewhere = format!(r"node.exe {there}-elsewhere\claude-7.99.0\x.js");
    assert!(used(&[elsewhere]).is_empty(), "another folder that starts with the same letters");
    assert!(used(&[format!(r"node.exe {there}\")]).is_empty(), "no folder named");
    assert!(used(&[format!(r"node.exe {there}\not-a-folder-1.0.0\x.js")]).is_empty(), "a name that is no folder of the home");
    assert!(used(&[r"cmd.exe /c ping -n 3 127.0.0.1".to_string()]).is_empty());
    assert!(used(&[]).is_empty(), "no program, no folder in use");
    assert!(named_in(&home.join("not-here"), &[format!(r"node.exe {there}\not-here\claude-7.99.0")]).is_empty(), "a home that is not there has none");
}

#[test]
fn a_path_that_the_system_writes_with_its_own_marker_is_the_path_a_command_line_says_without_it() {
    let folded = |text: &str| without_verbatim(&as_windows_compares(text));
    assert_eq!(folded(r"\\?\C:\Users\Me\adapters"), r"c:\users\me\adapters", "a drive");
    assert_eq!(folded(r"\\?\UNC\Host\Share\adapters"), folded(r"\\Host\Share\adapters"), "a share is the share that its plain path says");
    assert_eq!(folded(r"C:\Users\Me\adapters"), r"c:\users\me\adapters", "a path that has no marker is as it was, in small letters");
    assert_eq!(folded("C:/Users//Me\\\\adapters"), r"c:\users\me\adapters", "one slash and one separator");
}

#[test]
fn of_each_adapter_the_version_that_starts_the_one_on_trial_and_the_newest_stay_and_the_others_are_old() {
    let scratch = Scratch::new("adapters-old-folders");
    let home = scratch.create().to_path_buf();
    // Claude Code: four versions that a chain of copies left, the newest is the one that starts.
    for name in ["claude-7.99.0", "claude-7.102.0", "claude-7.113.0", "claude-7.115.1"] {
        made(&home, name);
    }
    write_pointer(&home, "claude", "current", "claude-7.115.1").unwrap();
    // Codex: the one that starts is not the newest, the newest is on trial, and numbers decide which is newest (7.13 is after 7.6).
    for name in ["codex-7.3.0", "codex-7.6.0", "codex-7.12.1", "codex-7.13.0"] {
        made(&home, name);
    }
    write_pointer(&home, "codex", "current", "codex-7.6.0").unwrap();
    write_pointer(&home, "codex", "next", "codex-7.13.0").unwrap();
    // pi: nothing is said by a pointer, so the newest alone stays.
    for name in ["pi-7.0.34", "pi-7.0.35"] {
        made(&home, name);
    }
    // What is no adapter's is never named, and neither is a file that looks like a version.
    made(&home, "elsewhere-1.0.0");
    made(&home, "notes");
    fs::write(home.join("claude-7.1.0"), b"a file").unwrap();

    assert_eq!(
        old_names(&home, &[]),
        ["claude-7.102.0", "claude-7.113.0", "claude-7.99.0", "codex-7.12.1", "codex-7.3.0", "pi-7.0.34"],
        "every version but the one that starts, the one on trial and the newest"
    );
}

#[test]
fn a_version_that_a_program_runs_from_is_not_old_and_this_cursios_own_pin_is_not_either() {
    let scratch = Scratch::new("adapters-old-in-use");
    let home = scratch.create().to_path_buf();
    for name in ["claude-7.99.0", "claude-7.113.0", "claude-7.115.1"] {
        made(&home, name);
    }
    write_pointer(&home, "claude", "current", "claude-7.115.1").unwrap();
    assert_eq!(old_names(&home, &[]), ["claude-7.113.0", "claude-7.99.0"]);
    assert_eq!(old_names(&home, &["claude-7.99.0"]), ["claude-7.113.0"], "a session that still runs from it keeps it");
    assert_eq!(old_names(&home, &["claude-7.99.0", "claude-7.113.0"]), Vec::<String>::new());
    // The version that this Cursio pins is the one it puts in place next: it stays whatever the pointers say, though it is older than the newest.
    let claude = known().into_iter().find(|adapter| adapter.name == "claude").expect("the card of Claude Code runs through a package");
    if let Some(pin) = claude.pin.as_deref() {
        made(&home, &format!("claude-{pin}"));
        assert!(!old_names(&home, &[]).contains(&format!("claude-{pin}")), "the pinned version is wanted");
    }
}

#[test]
fn a_home_with_one_version_of_each_has_nothing_old_and_a_home_that_is_not_there_has_nothing() {
    let scratch = Scratch::new("adapters-old-none");
    let home = scratch.create().to_path_buf();
    made(&home, "claude-7.115.1");
    made(&home, "codex-7.13.0");
    assert!(old_names(&home, &[]).is_empty());
    assert!(old_names(&home.join("not-here"), &[]).is_empty());
    assert_eq!(remove_old(&home), 0, "nothing to take");
    assert!(home.join("claude-7.115.1").is_dir() && home.join("codex-7.13.0").is_dir());
}

#[cfg(unix)]
#[test]
fn a_removal_counts_what_went_and_says_nothing_where_every_old_folder_went() {
    let scratch = Scratch::new("adapters-remove-old-told");
    let home = scratch.create().to_path_buf();
    for name in ["claude-7.99.0", "claude-7.113.0", "claude-7.115.1"] {
        made(&home, name);
    }
    write_pointer(&home, "claude", "current", "claude-7.115.1").unwrap();
    let told = super::prune::remove_old_told(&home);
    assert_eq!((told.gone, told.why), (2, None));
    assert!(!home.join("claude-7.99.0").is_dir() && !home.join("claude-7.113.0").is_dir() && home.join("claude-7.115.1").is_dir());
}

/// A home whose own folder cannot be written lets none of its folders go. A user that may write anyway (root) takes them all, and then there is nothing to say: the test holds for both.
#[cfg(unix)]
#[test]
fn a_folder_that_stayed_says_why() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("adapters-remove-old-stayed");
    let home = scratch.create().to_path_buf();
    for name in ["claude-7.99.0", "claude-7.113.0", "claude-7.115.1"] {
        made(&home, name);
    }
    write_pointer(&home, "claude", "current", "claude-7.115.1").unwrap();
    fs::set_permissions(&home, fs::Permissions::from_mode(0o555)).unwrap();
    let told = super::prune::remove_old_told(&home);
    fs::set_permissions(&home, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(told.gone == 0, told.why.is_some(), "a folder that stayed is said, and where every one went there is nothing to say");
    assert!(told.why.as_deref().is_none_or(|why| !why.trim().is_empty()), "the cause is words");
}

#[cfg(unix)]
#[test]
fn old_versions_go_but_the_one_that_a_running_program_was_started_from_stays_with_its_mark_of_a_first_run() {
    let scratch = Scratch::new("adapters-remove-old");
    let home = scratch.create().to_path_buf();
    for name in ["claude-7.99.0", "claude-7.113.0", "claude-7.115.1", "codex-7.3.0", "codex-7.13.0"] {
        made(&home, name);
    }
    write_pointer(&home, "claude", "current", "claude-7.115.1").unwrap();
    write_pointer(&home, "codex", "current", "codex-7.13.0").unwrap();
    // The mark of a first run of a folder that goes goes with it.
    write_pointer(&home, "codex", "warmed", "codex-7.3.0").unwrap();
    // A program that runs from an old version: its command line names a file of that folder, as `node FILE` does.
    let entry = home.join("claude-7.99.0").join("node_modules").join("index.js");
    // (`; :` keeps the shell itself: a shell that has one command only starts it in its own place and the path is gone from the command line.)
    let mut running = std::process::Command::new("sh").arg("-c").arg("sleep 10; :").arg(&entry).spawn().expect("a program that sleeps");
    // It is listed once it has started, a moment after the call that made it.
    let seen = (0..150).any(|_| {
        let listed = super::prune::in_use(&home).is_some_and(|used| used.contains("claude-7.99.0"));
        if !listed {
            std::thread::sleep(Duration::from_millis(20));
        }
        listed
    });
    assert!(seen, "the program that sleeps is seen to run from the folder of the old version");
    let gone = remove_old(&home);
    let _ = running.kill();
    let _ = running.wait();

    let there = |name: &str| home.join(name).is_dir();
    assert!(there("claude-7.99.0"), "the program that runs from it keeps it");
    assert!(!there("claude-7.113.0") && !there("codex-7.3.0"), "the old ones go");
    assert!(there("claude-7.115.1") && there("codex-7.13.0"), "the ones that start stay");
    assert_eq!(gone, 2);
    assert_eq!(read_folder(&home, "codex", "warmed"), None, "the mark of the first run goes with its folder");
    assert_eq!(read_folder(&home, "claude", "current").as_deref(), Some("claude-7.115.1"), "the pointers are as they were");
    // With the program gone nothing runs from the old version any more, and the next start takes it.
    assert_eq!(remove_old(&home), 1);
    assert!(!there("claude-7.99.0"));
}

/// A file of an old version that another program has open (a virus scan, an editor: nothing of it is in a command line, so `in_use` does not see it) keeps the folder it is in, and the removal
/// says why in the window's words; the old folder that nothing holds goes, and once the file is let go the next removal takes the rest. The program that holds the file is the test: it
/// shares the file for reading and not for deleting, as a program that reads a file does.
#[cfg(windows)]
#[test]
fn an_old_version_with_a_file_that_is_open_stays_and_says_why_and_goes_once_the_file_is_let_go() {
    use std::os::windows::fs::OpenOptionsExt as _;
    // `FILE_SHARE_READ`: others may read the file while it is open, and may not delete it.
    const SHARE_READ: u32 = 1;
    let scratch = Scratch::new("adapters-remove-old-held");
    let home = scratch.create().to_path_buf();
    for name in ["claude-7.99.0", "claude-7.113.0", "claude-7.115.1"] {
        made(&home, name);
    }
    write_pointer(&home, "claude", "current", "claude-7.115.1").unwrap();
    let held_file = home.join("claude-7.99.0").join("node_modules").join("index.js");
    let held = fs::OpenOptions::new().read(true).share_mode(SHARE_READ).open(&held_file).expect("a file that is open");
    let there = |name: &str| home.join(name).is_dir();

    let told = super::prune::remove_old_told(&home);
    assert_eq!(told.gone, 1, "the old folder that nothing holds went: {:?}", told.why);
    assert!(told.why.as_deref().is_some_and(|why| why.contains("another program is using it")), "the folder that stayed says why: {:?}", told.why);
    assert!(there("claude-7.99.0"), "the folder with the open file stays");
    assert!(!there("claude-7.113.0"), "the old one that nothing holds goes");
    assert!(there("claude-7.115.1"), "the one that starts stays");
    assert_eq!(fs::read(&held_file).unwrap().len(), 4096, "the file that is open is whole");

    drop(held);
    // A virus scan that looks at a file as it is closed may have it for a moment more: the removal is asked again for as long as that takes.
    let mut again = super::prune::remove_old_told(&home);
    for _ in 0..50 * crate::testkit::slack() {
        if again.why.is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        again = super::prune::remove_old_told(&home);
    }
    assert!(again.why.is_none(), "with the file let go nothing stays: {:?}", again.why);
    assert!(!there("claude-7.99.0"), "the folder goes at the next removal");
    assert!(there("claude-7.115.1"), "and the one that starts is still there");
    assert_eq!(remove_old(&home), 0, "nothing is left to take");
}

/// The Windows twin of the test above: the program that runs is `cmd` waiting on `ping`, and the path is in the line that it was started with.
#[cfg(windows)]
#[test]
fn old_versions_go_but_the_one_that_a_program_of_windows_runs_from_stays() {
    let scratch = Scratch::new("adapters-remove-old-windows");
    let home = scratch.create().to_path_buf();
    for name in ["claude-7.99.0", "claude-7.113.0", "claude-7.115.1"] {
        made(&home, name);
    }
    write_pointer(&home, "claude", "current", "claude-7.115.1").unwrap();
    let entry = home.join("claude-7.99.0").join("node_modules").join("index.js");
    // `rem` ends the line, so the path is in the line of `cmd` and nothing runs from it.
    let mut command = std::process::Command::new("cmd.exe");
    command.args(["/d", "/c"]).arg(format!("ping -n 30 127.0.0.1 >nul & rem {}", entry.display()));
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let mut running = command.spawn().expect("a program that waits");
    // It is listed once it has started, a moment after the call that made it.
    let seen = (0..150).any(|_| {
        let listed = super::prune::in_use(&home).is_some_and(|used| used.contains("claude-7.99.0"));
        if !listed {
            std::thread::sleep(Duration::from_millis(20));
        }
        listed
    });
    assert!(seen, "the program that waits is seen to run from the folder of the old version");
    let gone = remove_old(&home);
    let _ = running.kill();
    let _ = running.wait();

    let there = |name: &str| home.join(name).is_dir();
    assert!(there("claude-7.99.0"), "the program that runs from it keeps it");
    assert!(!there("claude-7.113.0"), "the old one that nothing runs from goes");
    assert!(there("claude-7.115.1"), "the one that starts stays");
    assert_eq!(gone, 1);
    // With the program gone nothing runs from the old version any more, and the next start takes it.
    assert_eq!(remove_old(&home), 1);
    assert!(!there("claude-7.99.0"));
}
