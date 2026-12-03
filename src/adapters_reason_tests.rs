//! Why an adapter could not be put on the computer, read from what npm itself printed, and what a start does about it: a cause that `npx` would meet again (the network's
//! certificate, no network, a proxy that wants a sign-in, a registry that refuses, a disk that is full) ends the start at once with the reason and no `npx` wait of more than a
//! minute; a cause that `npx` may not meet (a folder that may not be written, an install that was slow, another start that did not end) leaves the `npx` line as it always did. A
//! slow install is not given up on while it writes. The texts are what npm 10 and 11 print (`npm error ...`) and npm 6 to 8 (`npm ERR! ...`), written from npm's own messages for each
//! code; only the words of the certificate failure (`unable to verify the first certificate`) were seen on a real computer, a Windows laptop on a company network. No real npm runs
//! here: a stand-in script prints them.

use super::*;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// The line that npm ends every error with, and that the first version of the Thread's words took for the reason.
const LOG: &str = "A complete log of this run can be found in: /Users/someone/.npm/_logs/2026-11-28T18_43_11_042Z-debug-0.log";

/// What npm 10 and 11 print for a failure whose lines are `lines`.
fn npm_error(lines: &[&str]) -> String {
    lines.iter().map(|line| format!("npm error {line}\n")).chain(std::iter::once(format!("npm error {LOG}\n"))).collect()
}

/// What npm 6 to 8 print for the same.
fn npm_err(lines: &[&str]) -> String {
    lines.iter().map(|line| format!("npm ERR! {line}\n")).chain(std::iter::once(format!("npm ERR! {LOG}\n"))).collect()
}

/// A failure as npm words it: what the cause is called here, its lines after the prefix, and the reason that they are read as.
type Cause = (&'static str, Vec<&'static str>, Option<Reason>);

fn causes() -> Vec<Cause> {
    vec![
        (
            "the certificate of a network that looks into what it carries",
            vec![
                "code UNABLE_TO_VERIFY_LEAF_SIGNATURE",
                "errno UNABLE_TO_VERIFY_LEAF_SIGNATURE",
                "request to https://registry.npmjs.org/@openai/codex/-/codex-0.172.0.tgz failed, reason: unable to verify the first certificate; if the root CA is installed locally, try running Node.js with --use-system-ca",
            ],
            Some(Reason::Certificate),
        ),
        (
            "a certificate that signed itself",
            vec![
                "code SELF_SIGNED_CERT_IN_CHAIN",
                "errno SELF_SIGNED_CERT_IN_CHAIN",
                "request to https://registry.npmjs.org/@agentclientprotocol%2fclaude-agent-acp failed, reason: self-signed certificate in certificate chain",
            ],
            Some(Reason::Certificate),
        ),
        (
            "a certificate that ran out",
            vec!["code CERT_HAS_EXPIRED", "errno CERT_HAS_EXPIRED", "request to https://registry.npmjs.org/@agentclientprotocol%2fcodex-acp failed, reason: certificate has expired"],
            Some(Reason::Certificate),
        ),
        (
            "no network",
            vec![
                "code ENOTFOUND",
                "syscall getaddrinfo",
                "errno ENOTFOUND",
                "network request to https://registry.npmjs.org/@agentclientprotocol%2fcodex-acp failed, reason: getaddrinfo ENOTFOUND registry.npmjs.org",
                "network This is a problem related to network connectivity.",
                "network In most cases you are behind a proxy or have bad network settings.",
            ],
            Some(Reason::Offline),
        ),
        (
            "a network that never answers",
            vec![
                "code ETIMEDOUT",
                "errno ETIMEDOUT",
                "network request to https://registry.npmjs.org/@agentclientprotocol%2fcodex-acp failed, reason: connect ETIMEDOUT 104.16.3.35:443",
                "network This is a problem related to network connectivity.",
            ],
            Some(Reason::Offline),
        ),
        (
            "a connection that is refused",
            vec!["code ECONNREFUSED", "syscall connect", "errno ECONNREFUSED", "network request to http://127.0.0.1:3128/ failed, reason: connect ECONNREFUSED 127.0.0.1:3128"],
            Some(Reason::Offline),
        ),
        (
            "a name server that is away",
            vec!["code EAI_AGAIN", "syscall getaddrinfo", "errno EAI_AGAIN", "network request to https://registry.npmjs.org/x failed, reason: getaddrinfo EAI_AGAIN registry.npmjs.org"],
            Some(Reason::Offline),
        ),
        (
            "a proxy that wants a sign-in",
            vec![
                "code E407",
                "407 Proxy Authentication Required - GET https://registry.npmjs.org/@agentclientprotocol%2fcodex-acp - Proxy Authentication Required",
            ],
            Some(Reason::ProxyLogin),
        ),
        (
            "a registry that refuses",
            vec!["code E403", "403 403 Forbidden - GET https://registry.npmjs.org/@agentclientprotocol%2fcodex-acp - Forbidden"],
            Some(Reason::Registry),
        ),
        (
            "a registry that does not have it",
            vec!["code E404", "404 Not Found - GET https://registry.npmjs.org/@agentclientprotocol%2fcodex-acp - Not found"],
            Some(Reason::Registry),
        ),
        ("a registry that says to wait", vec!["code E429", "429 Too Many Requests - GET https://registry.npmjs.org/x - Too Many Requests"], Some(Reason::Registry)),
        ("a registry that is down", vec!["code E503", "503 Service Unavailable - GET https://registry.npmjs.org/x - Service Unavailable"], Some(Reason::Registry)),
        (
            "no room on the disk",
            vec![
                "code ENOSPC",
                "syscall write",
                "errno -28",
                "nospc ENOSPC: no space left on device, write",
                "nospc There appears to be insufficient space on your system to finish.",
                "nospc Clear up some disk space and try again.",
            ],
            Some(Reason::DiskFull),
        ),
        (
            "a folder that may not be written",
            vec![
                "code EACCES",
                "syscall mkdir",
                "path /Users/someone/Library/Application Support/Cursio/adapters/.codex-installing-4121-1/node_modules/@agentclientprotocol",
                "errno -13",
                "Error: EACCES: permission denied, mkdir '/Users/someone/Library/Application Support/Cursio/adapters/.codex-installing-4121-1/node_modules/@agentclientprotocol'",
                " [Error: EACCES: permission denied, mkdir '/Users/someone/Library/Application Support/Cursio/adapters/.codex-installing-4121-1/node_modules/@agentclientprotocol'] {",
                "   errno: -13,",
                "   code: 'EACCES',",
                "   syscall: 'mkdir',",
                " }",
                "",
                "The operation was rejected by your operating system.",
                "It is likely you do not have the permissions to access this file as the current user",
            ],
            Some(Reason::NoRight),
        ),
        (
            "a file that a program on Windows holds",
            vec!["code EPERM", "syscall unlink", "errno -4048", "Error: EPERM: operation not permitted, unlink 'C:\\Users\\someone\\AppData\\Local\\Cursio\\adapters\\.codex-installing-1-1\\x'"],
            Some(Reason::NoRight),
        ),
        ("a failure that none of the causes fits", vec!["code ELIFECYCLE", "errno 1", "@x/y@1.0.0 postinstall: `node setup.js`"], None),
    ]
}

#[test]
fn every_cause_is_read_from_the_codes_that_npm_prints_in_both_of_its_shapes() {
    for (name, lines, want) in causes() {
        for text in [npm_error(&lines), npm_err(&lines)] {
            assert_eq!(reason_of(&text), want, "{name}: {text}");
        }
    }
}

#[test]
fn the_last_code_is_the_cause_and_the_words_alone_are_read_where_there_is_no_code() {
    // npm tries a timeout again and again and then stops for what the registry said: the lines before the last code are what it met on the way.
    let retried = "npm warn retry Will retry in 10 seconds. 2 retries left.\nnpm warn network ETIMEDOUT while getting the package\nnpm error code E503\nnpm error 503 Service Unavailable\n";
    assert_eq!(reason_of(retried), Some(Reason::Registry));
    // An older text that has no code line is read for any code and for the words npm uses.
    assert_eq!(reason_of("npm ERR! network request failed\nnpm ERR! ENOTFOUND registry.npmjs.org"), Some(Reason::Offline));
    assert_eq!(reason_of("npm ERR! 407 Proxy Authentication Required"), Some(Reason::ProxyLogin));
    assert_eq!(reason_of("request failed, reason: unable to verify the first certificate"), Some(Reason::Certificate));
    assert_eq!(reason_of("EACCES: permission denied, open '/x'"), Some(Reason::NoRight));
    // Where it names more than one, the cause that a person can mend comes before the one that only says that the network is bad.
    assert_eq!(reason_of("ETIMEDOUT, then ENOSPC: no space left on device"), Some(Reason::DiskFull));
    // A name in lower case, or in a path, is no code; and nothing said is no cause.
    assert_eq!(reason_of("npm ERR! the folder /Users/me/enospc/eacces is not there"), None);
    assert_eq!(reason_of(""), None);
}

#[test]
fn the_cause_in_what_an_agents_start_left_is_npms_code_wherever_it_stands_and_nothing_else() {
    // How the engine quotes the first line that a program printed after its own words, and the lines that follow it.
    assert_eq!(reason_npm_gave("the agent ended (exit code 1); the first it printed was: npm error code EACCES"), Some(Reason::NoRight));
    assert_eq!(reason_npm_gave("the agent ended (exit code 1); the first it printed was: npm ERR! code ENOTFOUND"), Some(Reason::Offline));
    assert_eq!(reason_npm_gave("npm error code E403\nnpm error 403 Forbidden - GET https://registry.npmjs.org/x"), Some(Reason::Registry));
    // As in `reason_of`, the last code is the cause.
    assert_eq!(reason_npm_gave("npm error code ETIMEDOUT\nnpm error code E503"), Some(Reason::Registry));
    // The words of an agent's own error, a code that stands alone, a path, npm's words that carry no code, and a code that is no cause of an install are none.
    for text in [
        "",
        "the agent ended (exit code 1)",
        "EACCES: permission denied, open '/x'",
        "Error: connect ECONNREFUSED 127.0.0.1:8080",
        "npm error It is likely you do not have the permissions to access this file",
        "npm error code",
        "npm error code lower_case_thing",
        "npm error path /Users/me/enospc/eacces",
    ] {
        assert_eq!(reason_npm_gave(text), None, "{text:?}");
    }
}

#[test]
fn a_reason_has_a_key_that_is_read_back_and_a_note_that_a_window_reads() {
    for reason in Reason::ALL {
        assert_eq!(Reason::from_key(reason.key()), Some(reason));
        assert_eq!(reason_in_note(&not_put_in_place_note(reason)), Some(reason), "{reason:?}");
    }
    let mut keys: Vec<&str> = Reason::ALL.iter().map(|reason| reason.key()).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), Reason::ALL.len(), "no two reasons share a key");
    assert_eq!(Reason::from_key("nonsense"), None);
    for text in ["", "the agent ended (exit code 1)", "the adapter could not be put in place: nonsense", "the adapter could not be put in place: "] {
        assert_eq!(reason_in_note(text), None, "{text:?}");
    }
    // The ones that npx would meet are the five of the network and the disk, which it writes to as well, and the three of the first Thread of an agent that has to be fetched (the
    // person's own Stop, a program that did not come, a program of theirs that is too old: `npx` would fetch the same package again or run the same old program); no other ends a start.
    let ends: Vec<Reason> = Reason::ALL.into_iter().filter(|reason| reason.npx_meets_it()).collect();
    assert_eq!(ends.len(), 8, "{ends:?}");
    assert!(ends.iter().all(|reason| !matches!(reason, Reason::NoRight | Reason::TooSlow | Reason::Busy)));
    for reason in [Reason::Stopped, Reason::NoProgram, Reason::OldProgram] {
        assert!(ends.contains(&reason), "{reason:?}");
    }
}

#[test]
fn what_a_failure_says_is_npms_first_line_of_words_and_never_the_pointer_to_its_log() {
    let certificate = &causes()[0];
    for text in [npm_error(&certificate.1), npm_err(&certificate.1)] {
        let said = what_npm_said(&text);
        assert!(said.starts_with("request to https://registry.npmjs.org/@openai/codex/"), "{said}");
        assert!(!said.contains("complete log"), "{said}");
        let printed = printed_lines(&text);
        assert_eq!(printed.len(), 3, "{printed:?}: its lines, and not the pointer to its log");
        assert!(printed[0].ends_with("code UNABLE_TO_VERIFY_LEAF_SIGNATURE"), "{printed:?}");
        // The longest line that npm prints ends with its own hint, and is kept to the end: a person who opens `Details` reads what npm says to do.
        assert!(printed[2].chars().count() > 200 && printed[2].ends_with("try running Node.js with --use-system-ca"), "{printed:?}");
    }
    // A long error keeps its first lines, each cut, no blank one and no line twice.
    let long = &causes().into_iter().find(|(_, _, reason)| *reason == Some(Reason::NoRight)).unwrap();
    let printed = printed_lines(&npm_error(&long.1));
    assert_eq!(printed.len(), MOST_PRINTED, "{printed:?}");
    assert!(printed.iter().all(|line| !line.trim().is_empty() && line.chars().count() <= PRINTED_LINE));
    assert_eq!(printed_lines(&format!("npm error {LOG}\n\n")), Vec::<String>::new());
    assert_eq!(what_npm_said(""), "it ended with no words");
}

#[test]
fn an_error_of_the_disk_carries_the_cause_that_its_kind_names() {
    let reason = |kind: io::ErrorKind| Failed::from(io::Error::from(kind)).reason;
    assert_eq!(reason(io::ErrorKind::StorageFull), Some(Reason::DiskFull));
    assert_eq!(reason(io::ErrorKind::QuotaExceeded), Some(Reason::DiskFull));
    assert_eq!(reason(io::ErrorKind::PermissionDenied), Some(Reason::NoRight));
    assert_eq!(reason(io::ErrorKind::ReadOnlyFilesystem), Some(Reason::NoRight));
    assert_eq!(reason(io::ErrorKind::NotFound), None);
    assert_eq!(Failed::said("it ended").reason, None);
    assert_eq!(Failed::said("it ended").printed, Vec::<String>::new());
}

#[test]
fn the_deadline_moves_while_the_folder_grows_and_has_a_most_that_nothing_moves() {
    let patience = Patience { quiet: Duration::from_secs(180), most: Duration::from_secs(15 * 60) };
    let secs = Duration::from_secs;
    // Written to a moment ago: not over, at any time up to the most.
    assert!(!patience.is_over(secs(1), secs(1)));
    assert!(!patience.is_over(secs(600), secs(5)));
    assert!(!patience.is_over(secs(899), secs(0)));
    // Nothing written for the quiet that is allowed: over, however little time has gone by in all.
    assert!(!patience.is_over(secs(200), secs(180)));
    assert!(patience.is_over(secs(200), secs(181)));
    // The most is the most, written to or not.
    assert!(patience.is_over(secs(901), secs(0)));
    // A look at the registry writes nothing and ends at its time.
    let flat = Patience::flat(secs(30));
    assert!(!flat.is_over(secs(10), secs(10)) && flat.is_over(secs(31), secs(31)));
    // The folder is looked at every two seconds, and oftener where the quiet is short: four times in it, and never oftener than every 50 ms.
    assert_eq!(patience.look_every(), GROWTH_EVERY);
    let looks = |quiet: Duration| Patience { quiet, most: secs(5) }.look_every();
    assert_eq!(looks(Duration::from_millis(400)), Duration::from_millis(100));
    assert_eq!(looks(Duration::from_millis(40)), Duration::from_millis(50));
    // An install is given up on after the quiet, and a quarter of an hour at the most, and a lock outlasts it.
    assert_eq!((INSTALL_QUIET_FOR, INSTALL_MOST), (secs(180), secs(15 * 60)));
    assert!(LOCK_WAIT > INSTALL_MOST && LOCK_STALE_AFTER > INSTALL_MOST);
    // A start that waits for another one's install waits for a holder that shows no sign of life as long as that holder itself waits for a quiet install, a few seconds more, and
    // never longer than for one that writes.
    assert!(LOCK_QUIET_FOR > INSTALL_QUIET_FOR && LOCK_QUIET_FOR < LOCK_WAIT);
    assert_eq!(lock_patience(), Patience { quiet: LOCK_QUIET_FOR, most: LOCK_WAIT });
}

#[test]
fn the_size_of_an_install_is_told_from_a_megabyte_on_and_with_the_seconds() {
    let mb = |n: u64| n << 20;
    // Under the count of seconds nothing is counted, whatever has come.
    assert_eq!(preparing_line_sized("Codex", 2, Some(mb(300))), preparing_line_sized("Codex", 0, None));
    // From it the seconds are told, and from a megabyte the size, after them, as the one place that says a size says it (`transfer::megabytes`).
    let plain = preparing_line_sized("Codex", 41, None);
    let sized = preparing_line_sized("Codex", 41, Some(mb(220)));
    assert!(sized.starts_with(&plain) && sized.ends_with(&crate::transfer::megabytes(mb(220))) && sized.len() > plain.len(), "{plain} / {sized}");
    assert_eq!(preparing_line_sized("Codex", 41, Some((1 << 20) - 1)), plain, "under a megabyte there is no news");
    assert_eq!(preparing_line_sized("Codex", 41, Some(0)), plain);
    assert!(preparing_line_sized("Codex", 41, Some(mb(41))).ends_with(&crate::transfer::megabytes(mb(41))));
    // The line of a name that is no adapter's has no size to look up.
    assert_eq!(preparing_line("Some other agent", 41), preparing_line_sized("Some other agent", 41, None));
}

#[test]
fn what_an_install_has_written_is_what_its_own_folder_holds_and_no_other() {
    let scratch = Scratch::new("adapters-install-size");
    let home = scratch.create().to_path_buf();
    assert_eq!(installing_bytes(&home, "codex"), None, "no install goes on");
    let mine = home.join(format!(".codex-installing-{}-0", std::process::id()));
    fs::create_dir_all(mine.join("node_modules/a/b")).unwrap();
    fs::write(mine.join("node_modules/a/b/x"), vec![0u8; 3000]).unwrap();
    fs::write(mine.join("y"), vec![0u8; 500]).unwrap();
    assert_eq!(installing_bytes(&home, "codex"), Some(3500));
    assert_eq!(folder_bytes(&mine), 3500);
    // A folder that a crash left (its process is gone), one of another adapter's install and a folder that is no install's are not what this one writes.
    let gone = home.join(".codex-installing-2000000000-0");
    fs::create_dir_all(&gone).unwrap();
    fs::write(gone.join("z"), vec![0u8; 9000]).unwrap();
    let other = home.join(format!(".claude-installing-{}-0", std::process::id()));
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("z"), vec![0u8; 9000]).unwrap();
    fs::create_dir_all(home.join("codex-1.0.0")).unwrap();
    fs::write(home.join("codex-1.0.0/z"), vec![0u8; 9000]).unwrap();
    assert_eq!(installing_bytes(&home, "codex"), Some(3500));
    // A folder that is not there is nothing, and not a failure.
    assert_eq!(folder_bytes(&home.join("not-there")), 0);
}

// ---------------------------------------------------------------------------------------------------------------------------------
// A start with a stand-in npm (a script: on Windows these are compiled only; the stand-in of `adapters::tests` is the one that is built there).

/// A stand-in `npm`. What it does is told by files that lie beside it: `fail` (the words an install ends with, as a failed npm prints them), `pieces` and `every` (an install
/// that writes that many files, one every so many seconds, before it ends well: a slow line), `stall` (seconds that it waits and writes nothing). Every call is a line of `log`.
#[cfg(unix)]
const NPM: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$@" >> "$here/log"
if [ -f "$here/fail" ]; then cat "$here/fail" >&2; exit 1; fi
if [ "$1" != install ]; then exit 3; fi
shift
prefix=""; spec=""
while [ $# -gt 0 ]; do
  case "$1" in
    --prefix) prefix="$2"; shift 2 ;;
    --*) shift ;;
    *) spec="$1"; shift ;;
  esac
done
if [ -f "$here/pieces" ]; then
  # What the loop needs is read once and written with the shell's own commands, so that a machine that is busy (npm runs at a lower priority, and a start of a program is what it
  # is slowest at) is not what makes the pieces come late: the only program the loop starts is `sleep`.
  read -r pieces < "$here/pieces"
  read -r every < "$here/every"
  n=0
  while [ "$n" -lt "$pieces" ]; do
    echo "piece $n" > "$prefix/piece-$n"
    n=$((n + 1))
    sleep "$every"
  done
fi
if [ -f "$here/stall" ]; then sleep "$(cat "$here/stall")"; fi
pkg="${spec%@*}"
ver="${spec##*@}"
dir="$prefix/node_modules/$pkg"
mkdir -p "$dir/dist" "$prefix/node_modules/.bin"
short="${pkg##*/}"
printf '{"name":"%s","version":"%s","bin":{"%s":"dist/index.js"}}' "$pkg" "$ver" "$short" > "$dir/package.json"
echo "// stand-in $ver" > "$dir/dist/index.js"
exit 0
"#;

/// A computer with a stand-in `npx`, `npm` and `node` in one folder, and a folder of the adapters.
#[cfg(unix)]
struct Machine {
    root: Scratch,
    bin: PathBuf,
}

#[cfg(unix)]
impl Machine {
    fn new(name: &str) -> Machine {
        let root = Scratch::new(name);
        root.create();
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        stage::executable(&bin.join("npx"), "#!/bin/sh\nexit 0\n");
        stage::executable(&bin.join("node"), "#!/bin/sh\nexit 0\n");
        stage::executable(&bin.join("npm"), NPM);
        Machine { root, bin }
    }

    fn w(&self) -> Where {
        Where { home: self.root.join("adapters"), path: self.bin.clone().into() }
    }

    fn set(&self, file: &str, text: &str) {
        fs::write(self.bin.join(file), text).unwrap();
    }

    fn unset(&self, file: &str) {
        let _ = fs::remove_file(self.bin.join(file));
    }

    fn installs(&self) -> usize {
        fs::read_to_string(self.bin.join("log")).unwrap_or_default().lines().filter(|line| line.split_whitespace().next() == Some("install")).count()
    }
}

#[cfg(unix)]
fn line() -> Vec<String> {
    "npx -y @agentclientprotocol/codex-acp".split_whitespace().map(str::to_string).collect()
}

#[cfg(unix)]
fn codex() -> Adapter {
    known().into_iter().find(|adapter| adapter.name == "codex").unwrap()
}

/// The install folders that are left in `home`: none, where a failed install cleaned up.
#[cfg(unix)]
fn leftovers(home: &Path) -> Vec<String> {
    fs::read_dir(home).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.contains("installing")).collect()).unwrap_or_default()
}

#[cfg(unix)]
#[test]
fn a_cause_that_npx_would_meet_again_ends_the_start_at_once_with_the_reason_kept_beside_the_time() {
    let ends: Vec<Cause> = causes().into_iter().filter(|(_, _, reason)| reason.is_some_and(Reason::npx_meets_it)).collect();
    assert!(ends.len() >= 8, "the certificates, the ways that the network fails, the proxy, the registry and the disk");
    for (at, (name, lines, reason)) in ends.into_iter().enumerate() {
        let reason = reason.unwrap();
        let machine = Machine::new(&format!("adapters-stop-{at}"));
        machine.set("fail", &npm_error(&lines));
        let (w, adapter) = (machine.w(), codex());
        let begun = Instant::now();
        let ready = make_ready_in(&w, &line(), &mut |_, _| {});
        assert!(begun.elapsed() < crate::testkit::slack_for(Duration::from_secs(5)), "{name}: the reason is told at once and not after npm tries again");
        assert_eq!(ready.how(), None, "{name}: nothing starts");
        let Ready::Stopped(stopped) = ready else { panic!("{name}: {ready:?}") };
        assert_eq!((stopped.reason, stopped.failed.reason), (reason, Some(reason)), "{name}");
        let words = &stopped.failed.words;
        assert!(words.starts_with("npm could not install @agentclientprotocol/codex-acp: "), "{name}: {words}");
        assert!(!words.contains("complete log"), "{name}: the reason is not thrown away for npm's pointer to its log: {words}");
        assert!(!stopped.failed.printed.is_empty() && stopped.failed.printed.iter().all(|line| !line.contains("complete log")), "{name}: {:?}", stopped.failed.printed);
        assert_eq!(machine.installs(), 1, "{name}: one try, and no second one");
        let stamp = fs::read_to_string(w.home.join("codex.failed")).unwrap();
        let (at, kept) = (stamp.split_whitespace().next().unwrap_or(""), stamp.split_whitespace().nth(1));
        assert!(at.parse::<u64>().is_ok() && kept == Some(reason.key()), "{name}: the file keeps the reason beside the time: {stamp:?}");
        assert!(failed_lately(&w.home, &adapter, SystemTime::now()), "{name}");
        assert!(!w.home.join("codex.current").exists() && leftovers(&w.home).is_empty(), "{name}: {:?}", leftovers(&w.home));
    }
}

#[cfg(unix)]
#[test]
fn a_cause_that_npx_may_not_meet_leaves_the_npx_line_and_says_what_npm_said() {
    let goes_on: Vec<Cause> = causes().into_iter().filter(|(_, _, reason)| reason.is_some_and(|reason| !reason.npx_meets_it())).collect();
    assert_eq!(goes_on.len(), 2, "the folder that may not be written, in the shapes of Unix and of Windows");
    for (at, (name, lines, reason)) in goes_on.into_iter().enumerate() {
        let machine = Machine::new(&format!("adapters-go-on-{at}"));
        machine.set("fail", &npm_error(&lines));
        let (w, adapter) = (machine.w(), codex());
        match make_ready_in(&w, &line(), &mut |_, _| {}) {
            Ready::Npx { why: Some(why) } => {
                assert!(why.starts_with("Codex starts through npx: npm could not install @agentclientprotocol/codex-acp: "), "{name}: {why}");
                assert!(!why.contains("complete log"), "{name}: {why}");
            }
            other => panic!("{name}: {other:?}"),
        }
        assert_eq!(ensure(&w, &adapter, &mut |_| {}).unwrap_err().reason, reason, "{name}");
        assert!(!w.home.join("codex.failed").exists(), "{name}: nothing is stamped, for npx goes on and may do better");
    }
}

#[cfg(unix)]
fn patient(quiet: Duration, most: Duration) {
    PATIENCE.with(|patience| patience.set(Some(Patience { quiet, most })));
}

#[cfg(unix)]
#[test]
fn an_install_that_writes_is_not_given_up_on_and_one_that_writes_nothing_is() {
    let millis = Duration::from_millis;
    // A slow line: a piece of the package every half second, for four seconds, and the quiet that is allowed is two (a busy machine is slow to start npm, so it is not a tight one).
    let machine = Machine::new("adapters-slow-writes");
    machine.set("pieces", "8");
    machine.set("every", "0.5");
    patient(millis(2000), Duration::from_secs(60));
    let (w, adapter) = (machine.w(), codex());
    let begun = Instant::now();
    let folder = ensure(&w, &adapter, &mut |_| {}).expect("an install that writes all the while is waited for");
    assert_eq!(folder, format!("codex-{}", adapter.pin.as_deref().unwrap()));
    assert!(begun.elapsed() > millis(2000), "it went on for longer than the quiet that is allowed, for it wrote all the while: {:?}", begun.elapsed());
    assert_eq!(machine.installs(), 1);
    // The same line that writes nothing for the quiet is ended, and says it took too long.
    let machine = Machine::new("adapters-slow-nothing");
    machine.set("stall", "30");
    patient(millis(600), Duration::from_secs(60));
    let (w, adapter) = (machine.w(), codex());
    let begun = Instant::now();
    let failed = ensure(&w, &adapter, &mut |_| {}).unwrap_err();
    assert_eq!(failed.reason, Some(Reason::TooSlow), "{failed:?}");
    assert!(begun.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "{:?}", begun.elapsed());
    assert!(leftovers(&w.home).is_empty(), "{:?}", leftovers(&w.home));
    // One that never stops writing is ended at the most that an install is given.
    let machine = Machine::new("adapters-slow-for-ever");
    machine.set("pieces", "100000");
    machine.set("every", "0.05");
    patient(Duration::from_secs(30), millis(1500));
    let (w, adapter) = (machine.w(), codex());
    let begun = Instant::now();
    let failed = ensure(&w, &adapter, &mut |_| {}).unwrap_err();
    assert_eq!(failed.reason, Some(Reason::TooSlow), "{failed:?}");
    assert!(begun.elapsed() >= millis(1500) && begun.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "{:?}", begun.elapsed());
    assert!(leftovers(&w.home).is_empty(), "{:?}", leftovers(&w.home));
    // A slow install is a cause that npx may meet differently: the start goes on through npx and says that it took too long.
    match make_ready_in(&w, &line(), &mut |_, _| {}) {
        Ready::Npx { why: Some(why) } => assert!(why.starts_with("Codex starts through npx: "), "{why}"),
        other => panic!("{other:?}"),
    }
    PATIENCE.with(|patience| patience.set(None));
}

#[cfg(unix)]
#[test]
fn a_start_waits_for_another_start_while_its_install_writes_and_not_for_one_that_shows_no_sign_of_life() {
    let millis = Duration::from_millis;
    // A lock that a process that is alive holds (this one): its number and the time are in it, so it is no stale lock.
    fn held(name: &str) -> (Scratch, PathBuf) {
        let scratch = Scratch::new(name);
        let home = scratch.create().to_path_buf();
        fs::write(home.join("codex.lock"), format!("{} {}", std::process::id(), unix_secs(SystemTime::now()))).unwrap();
        (scratch, home)
    }
    fn taken(home: &Path, patience: Patience) -> Failed {
        Lock::take_with(home, "codex", &mut |_| {}, patience).err().expect("the holder does not let go")
    }
    // No install folder at all (a lock whose number another program took over, an install that hangs before it writes): it is waited for the quiet and not for a quarter of an hour.
    let (_scratch, home) = held("adapters-lock-no-life");
    let begun = Instant::now();
    let failed = taken(&home, Patience { quiet: millis(500), most: Duration::from_secs(60) });
    assert_eq!(failed.reason, Some(Reason::Busy), "{failed:?}");
    assert!(begun.elapsed() >= millis(500) && begun.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "{:?}", begun.elapsed());
    // An install that writes for a second and a half is waited for through it, and given up on once it has written nothing for the quiet that is allowed.
    let (_scratch, home) = held("adapters-lock-writes");
    let folder = home.join(format!(".codex-installing-{}-0", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let writing = {
        let folder = folder.clone();
        std::thread::spawn(move || {
            for piece in 0..15 {
                fs::write(folder.join(format!("piece-{piece}")), vec![0u8; 100]).unwrap();
                std::thread::sleep(millis(100));
            }
        })
    };
    let begun = Instant::now();
    let failed = taken(&home, Patience { quiet: millis(700), most: Duration::from_secs(60) });
    writing.join().unwrap();
    assert_eq!(failed.reason, Some(Reason::Busy), "{failed:?}");
    assert!(begun.elapsed() >= millis(2000), "it was waited for while it wrote, and then for the quiet: {:?}", begun.elapsed());
    assert!(begun.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "{:?}", begun.elapsed());
    // One that never stops writing is waited for no longer than the most.
    let (_scratch, home) = held("adapters-lock-writes-for-ever");
    let folder = home.join(format!(".codex-installing-{}-0", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let writing = {
        let (folder, stop) = (folder.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut piece = 0;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                fs::write(folder.join(format!("piece-{piece}")), vec![0u8; 100]).unwrap();
                piece += 1;
                std::thread::sleep(millis(50));
            }
        })
    };
    let begun = Instant::now();
    let failed = taken(&home, Patience { quiet: Duration::from_secs(30), most: millis(1200) });
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    writing.join().unwrap();
    assert_eq!(failed.reason, Some(Reason::Busy), "{failed:?}");
    assert!(begun.elapsed() >= millis(1200) && begun.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "{:?}", begun.elapsed());
}

#[cfg(unix)]
#[test]
fn try_again_forgets_what_held_a_start_back_and_what_was_said_of_it() {
    let machine = Machine::new("adapters-try-again");
    machine.set("fail", &npm_error(&causes()[0].1));
    let (w, adapter) = (machine.w(), codex());
    assert!(matches!(make_ready_in(&w, &line(), &mut |_, _| {}), Ready::Stopped(_)));
    // The stamp holds back the moves that a window makes by itself, and a start that went on through npx said its reason once.
    assert_eq!(update(&w, &adapter, SystemTime::now(), false, &mut |_| {}), Ok(Looked::NotDue));
    assert!(said_once(&w, &adapter, "Codex starts through npx: it took too long"));
    assert!(!said_once(&w, &adapter, "Codex starts through npx: it took too long"));
    // A line that no adapter runs through forgets nothing.
    forget_failure_of(&w, &["omp".to_string(), "acp".to_string()]);
    assert!(w.home.join("codex.failed").exists() && w.home.join("codex.said").exists());
    // `Try again`: both are gone, and the words are said again if they come again.
    forget_failure_of(&w, &line());
    assert!(!w.home.join("codex.failed").exists() && !w.home.join("codex.said").exists());
    assert!(said_once(&w, &adapter, "Codex starts through npx: it took too long"));
    // A move is tried at once and stamps what it meets; the network that is back installs.
    let failed = update(&w, &adapter, SystemTime::now(), false, &mut |_| {}).unwrap_err();
    assert_eq!(failed.reason, Some(Reason::Certificate), "{failed:?}");
    forget_failure_of(&w, &line());
    machine.unset("fail");
    assert!(matches!(make_ready_in(&w, &line(), &mut |_, _| {}), Ready::Direct(_)));
    assert!(!w.home.join("codex.failed").exists(), "an install that worked leaves no stamp");
}

#[cfg(unix)]
#[test]
fn try_again_of_a_pane_reads_the_agent_from_the_line_that_started_it() {
    let machine = Machine::new("adapters-try-again-pane");
    machine.set("fail", &npm_error(&causes()[0].1));
    let (w, adapter) = (machine.w(), codex());
    assert!(matches!(make_ready_in(&w, &line(), &mut |_, _| {}), Ready::Stopped(_)));
    assert!(said_once(&w, &adapter, "Codex starts through npx: it took too long"));
    // A pane that runs another program, a line with no agent in it and a line that is not Cursio's forget nothing.
    for pane in ["\"$CURSIO_BIN\" acp --name omp -- omp acp", "\"$CURSIO_BIN\" acp --name Codex", "npx -y @agentclientprotocol/codex-acp", ""] {
        forget_failure_of_pane(&w, pane);
        assert!(w.home.join("codex.failed").exists() && w.home.join("codex.said").exists(), "{pane:?}");
    }
    forget_failure_of_pane(&w, "\"$CURSIO_BIN\" acp --name Codex --cwd /w -- npx -y @agentclientprotocol/codex-acp");
    assert!(!w.home.join("codex.failed").exists() && !w.home.join("codex.said").exists());
}
