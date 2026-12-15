use super::*;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;
use std::sync::{Arc, Mutex};

/// A stand-in `npm`. What it does is told by files that lie beside it (`latest`, `delay`, `fail`, `binstring`), never by the
/// environment, which every test of the process shares. It writes what a real install leaves where it was told to (`--prefix DIR`), and
/// one line of what it was asked in `log`.
#[cfg(unix)]
const NPM: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$@" >> "$here/log"
if [ -f "$here/delay" ]; then sleep "$(cat "$here/delay")"; fi
if [ -f "$here/fail" ]; then cat "$here/fail" >&2; exit 1; fi
if [ "$1" = install ] && [ -f "$here/failinstall" ]; then cat "$here/failinstall" >&2; exit 1; fi
case "$1" in
  view) cat "$here/latest"; exit 0 ;;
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
    pkg="${spec%@*}"
    ver="${spec##*@}"
    if [ "$ver" = latest ]; then ver=$(cat "$here/latest"); fi
    dir="$prefix/node_modules/$pkg"
    mkdir -p "$dir/dist" "$prefix/node_modules/.bin"
    short="${pkg##*/}"
    if [ -f "$here/binstring" ]; then
      printf '{"name":"%s","version":"%s","bin":"dist/index.js"}' "$pkg" "$ver" > "$dir/package.json"
    else
      printf '{"name":"%s","version":"%s","bin":{"%s":"dist/index.js"}}' "$pkg" "$ver" "$short" > "$dir/package.json"
    fi
    echo "// stand-in $ver" > "$dir/dist/index.js"
    exit 0 ;;
esac
exit 3
"#;

/// The stand-in `npm` of a Windows, where a script is no program: a small program of the test's own that does what the script above does, with the files that lie beside it. The `npm` that
/// is found there is a batch file, as the real one is (`npm.cmd`), which hands what it was given to this program.
#[cfg(windows)]
pub(super) const NPM_SOURCE: &str = r#"
use std::io::Write;
use std::path::PathBuf;

fn read(here: &PathBuf, name: &str) -> Option<String> {
    std::fs::read_to_string(here.join(name)).ok()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let here: PathBuf = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(here.join("log")).unwrap();
    writeln!(log, "{}", args.join(" ")).unwrap();
    drop(log);
    let _ = std::fs::write(here.join("path"), std::env::var("PATH").unwrap_or_default());
    if let Some(delay) = read(&here, "delay") {
        std::thread::sleep(std::time::Duration::from_secs_f64(delay.trim().parse().unwrap_or(0.0)));
    }
    if let Some(text) = read(&here, "fail") {
        eprint!("{text}");
        std::process::exit(1);
    }
    let verb = args.first().cloned().unwrap_or_default();
    if verb == "install" {
        if let Some(text) = read(&here, "failinstall") {
            eprint!("{text}");
            std::process::exit(1);
        }
    }
    match verb.as_str() {
        "view" => {
            print!("{}", read(&here, "latest").unwrap_or_default());
        }
        "install" => {
            let (mut prefix, mut spec) = (String::new(), String::new());
            let mut rest = args[1..].iter();
            while let Some(arg) = rest.next() {
                if arg == "--prefix" {
                    prefix = rest.next().cloned().unwrap_or_default();
                } else if !arg.starts_with("--") {
                    spec = arg.clone();
                }
            }
            let (package, mut version) = match spec.rfind('@') {
                Some(at) => (spec[..at].to_string(), spec[at + 1..].to_string()),
                None => (spec.clone(), spec.clone()),
            };
            if version == "latest" {
                version = read(&here, "latest").unwrap_or_default().trim().to_string();
            }
            let dir = PathBuf::from(&prefix).join("node_modules").join(&package);
            std::fs::create_dir_all(dir.join("dist")).unwrap();
            std::fs::create_dir_all(PathBuf::from(&prefix).join("node_modules").join(".bin")).unwrap();
            let short = package.rsplit('/').next().unwrap_or(&package).to_string();
            let json = if here.join("binstring").exists() {
                format!("{{\"name\":\"{package}\",\"version\":\"{version}\",\"bin\":\"dist/index.js\"}}")
            } else {
                format!("{{\"name\":\"{package}\",\"version\":\"{version}\",\"bin\":{{\"{short}\":\"dist/index.js\"}}}}")
            };
            std::fs::write(dir.join("package.json"), json).unwrap();
            std::fs::write(dir.join("dist").join("index.js"), format!("// stand-in {version}\n")).unwrap();
        }
        _ => std::process::exit(3),
    }
}
"#;

/// The program of a Windows that says the variable that Node reads for its compile cache, and `none` where it is not set: what the script of a Unix says with `printf`.
#[cfg(windows)]
const SAYS_ENV_SOURCE: &str = r#"
fn main() {
    print!("{}", std::env::var("NODE_COMPILE_CACHE").unwrap_or_else(|_| "none".to_string()));
}
"#;

/// A computer with a stand-in `npx`, `npm` and `node` in one folder, and a folder of the adapters.
struct Machine {
    root: Scratch,
    bin: PathBuf,
}

impl Machine {
    #[cfg(unix)]
    fn new(name: &str) -> Machine {
        let root = Scratch::new(name);
        root.create();
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        stage::executable(&bin.join("npx"), "#!/bin/sh\nexit 0\n");
        stage::executable(&bin.join("node"), "#!/bin/sh\nexit 0\n");
        stage::executable(&bin.join("npm"), NPM);
        fs::write(bin.join("latest"), "0.9.1").unwrap();
        Machine { root, bin }
    }

    /// The same on a Windows: `npx` and `node` are batch files that end well, and `npm` is the batch file that a real one is, handing what it is given to the program that
    /// stands for it beside it.
    #[cfg(windows)]
    fn new(name: &str) -> Machine {
        use crate::testkit::stage_windows::{batch, built};
        let root = Scratch::new(name);
        root.create();
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        batch(&bin, "npx", "exit /b 0");
        batch(&bin, "node", "exit /b 0");
        built(&bin, "npm-stand-in.exe", "adapters-npm", NPM_SOURCE).expect("a compiler to build the stand-in npm with");
        batch(&bin, "npm", "\"%~dp0npm-stand-in.exe\" %*\nexit /b %errorlevel%");
        fs::write(bin.join("latest"), "0.9.1").unwrap();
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

    fn log(&self) -> String {
        fs::read_to_string(self.bin.join("log")).unwrap_or_default()
    }

    fn asked(&self, verb: &str) -> usize {
        self.log().lines().filter(|line| line.split_whitespace().next() == Some(verb)).count()
    }
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// The adapter as its card has it: pinned at the version that was tried with the real agent (fix153 t1).
fn pinned(name: &str) -> Adapter {
    known().into_iter().find(|adapter| adapter.name == name).unwrap()
}

/// The same adapter with no version pinned, which is what a line that names none is: a newer one is looked for (`npm view`) and taken on the next
/// start. Mended to the new fact of fix153 t1: the three cards pin their adapter now, so the tests of that mechanism (the look of the day, the trial
/// of a newer folder, the skip of one that did not start) take this one, and what the pin does is in the tests that say `pinned`.
fn adapter(name: &str) -> Adapter {
    Adapter { pin: None, ..pinned(name) }
}

fn nothing() -> impl FnMut(Duration) {
    |_| {}
}

/// A folder that looks like an install that is whole, written by hand.
fn whole(home: &Path, folder: &str, package: &str, version: &str) {
    let root = package.split('/').fold(home.join(folder).join("node_modules"), |path, part| path.join(part));
    fs::create_dir_all(root.join("dist")).unwrap();
    fs::write(root.join("package.json"), format!(r#"{{"name":"{package}","version":"{version}","bin":"dist/index.js"}}"#)).unwrap();
    fs::write(root.join("dist/index.js"), "//").unwrap();
}

#[test]
fn the_agents_that_go_through_a_package_are_claude_codex_and_pi() {
    let mut found: Vec<(&str, String)> = known().into_iter().map(|adapter| (adapter.name, adapter.package)).collect();
    found.sort();
    assert_eq!(
        found,
        [
            ("claude", "@agentclientprotocol/claude-agent-acp".to_string()),
            ("codex", "@agentclientprotocol/codex-acp".to_string()),
            ("pi", "pi-acp".to_string()),
        ],
        "the others start their own program (omp, Gemini, Cursor Agent, OpenCode, Grok, dsh): a card that gains an `npx` line is listed here"
    );
}

#[test]
fn an_npx_line_is_taken_apart_and_anything_else_is_left_alone() {
    let codex = pinned("codex");
    let pin = codex.pin.clone().expect("the card of Codex pins its adapter");
    // A line that names no version is the card's: a Thread that was saved before the cards pinned one, or a line typed by hand.
    assert_eq!(adapter_for(&words("npx -y @agentclientprotocol/codex-acp")), Some((codex.clone(), vec![])));
    assert_eq!(adapter_for(&words("npx --yes @agentclientprotocol/codex-acp --a b")), Some((codex.clone(), words("--a b"))));
    // So is the line that names the card's own pin, which is what every card has since fix153 t1.
    assert_eq!(adapter_for(&words(&format!("npx -y @agentclientprotocol/codex-acp@{pin}"))), Some((codex, vec![])));
    assert_eq!(adapter_for(&words("/opt/homebrew/bin/npx -y pi-acp")).map(|(adapter, _)| adapter.name), Some("pi"));
    for own in [
        // A version of its own is the person's choice.
        "npx -y @agentclientprotocol/codex-acp@0.3.1",
        // Mended to the new fact of fix153 t1: `@latest` was the same as none while the cards named no version; where the card pins one it asks for
        // the newest, which is another version than the one that was tried, so it is the person's own line.
        "npx @agentclientprotocol/codex-acp@latest",
        // Another flag of npx is not ours to understand.
        "npx -p other pi-acp",
        "npx -y some-other-package",
        "node codex-acp.js",
        "codex-acp",
        "omp acp",
        "gemini --acp",
        "npx -y",
        "npx",
        "",
    ] {
        assert_eq!(adapter_for(&words(own)), None, "{own}");
    }
}

#[test]
fn the_first_start_installs_once_into_a_folder_of_its_own_and_starts_node_directly() {
    let machine = Machine::new("adapters_layout");
    let w = machine.w();
    // Mended to the new fact of fix153 t1: the card pins the version, so that is the one that is installed (the newest on this machine is 0.9.1).
    let codex = pinned("codex");
    let pin = codex.pin.clone().expect("the card of Codex pins its adapter");
    let folder = ensure(&w, &codex, &mut nothing()).unwrap();
    assert_eq!(folder, format!("codex-{pin}"));
    let package = w.home.join(format!("codex-{pin}/node_modules/@agentclientprotocol/codex-acp"));
    assert!(package.join("dist/index.js").is_file());
    assert_eq!(fs::read_to_string(w.home.join("codex.current")).unwrap().trim(), format!("codex-{pin}"));
    let log = machine.log();
    assert!(log.contains("install --prefix "), "{log}");
    // What npm is asked to install is the version the card pins, and the registry is not asked which one is the newest.
    assert!(log.contains(&format!("--no-audit --no-fund --ignore-scripts @agentclientprotocol/codex-acp@{pin}")), "{log}");
    assert_eq!(machine.asked("view"), 0, "{log}");

    match start_in(&w, &words("npx -y @agentclientprotocol/codex-acp --flag")) {
        Start::Direct { in_use, argv, bin_dir } => {
            assert_eq!((in_use.folder.as_str(), in_use.trial), (format!("codex-{pin}").as_str(), false));
            #[cfg(unix)]
            assert_eq!(argv, [machine.bin.join("node").to_string_lossy().into_owned(), package.join("dist/index.js").to_string_lossy().into_owned(), "--flag".to_string()]);
            // The node that is found is the batch file `node.cmd`, and a place is spelled with `\` where the name that the test gives it has a `/`.
            #[cfg(windows)]
            {
                let spelled = |path: PathBuf| path.to_string_lossy().replace('/', "\\");
                assert_eq!(
                    argv.iter().map(|word| word.replace('/', "\\")).collect::<Vec<_>>(),
                    [spelled(machine.bin.join("node.cmd")), spelled(package.join("dist/index.js")), "--flag".to_string()]
                );
            }
            assert_eq!(bin_dir, w.home.join(format!("codex-{pin}/node_modules/.bin")));
        }
        other => panic!("{other:?}"),
    }
    // The second start installs nothing, and no folder of a work under way is left.
    assert_eq!(ensure(&w, &codex, &mut nothing()).unwrap(), format!("codex-{pin}"));
    assert_eq!(machine.asked("install"), 1);
    let left: Vec<String> = fs::read_dir(&w.home).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert!(left.iter().all(|name| !name.contains("installing") && !name.starts_with(".npm-")), "{left:?}");
}

#[test]
fn the_file_to_start_is_the_one_the_package_names_whatever_its_form() {
    let machine = Machine::new("adapters_bin_forms");
    let home = machine.w().home;
    // A string.
    whole(&home, "pi-1.0.0", "pi-acp", "1.0.0");
    assert!(bin_of(&home.join("pi-1.0.0"), "pi-acp").unwrap().ends_with("node_modules/pi-acp/dist/index.js"));
    // An object that has the package's short name, and one that has another name only (the first is taken).
    let root = home.join("pi-2.0.0/node_modules/pi-acp");
    fs::create_dir_all(root.join("bin")).unwrap();
    fs::write(root.join("bin/run.js"), "//").unwrap();
    fs::write(root.join("package.json"), r#"{"name":"pi-acp","version":"2.0.0","bin":{"other":"bin/run.js"}}"#).unwrap();
    assert!(bin_of(&home.join("pi-2.0.0"), "pi-acp").unwrap().ends_with("bin/run.js"));
    // A file that leaves the package, or that is not there, is not taken.
    for bin in [r#""../../../../outside.js""#, r#""/etc/hosts""#, r#""bin/missing.js""#, r#"{"pi-acp":"../x.js"}"#, "7", "null"] {
        fs::write(root.join("package.json"), format!(r#"{{"name":"pi-acp","version":"2.0.0","bin":{bin}}}"#)).unwrap();
        assert_eq!(bin_of(&home.join("pi-2.0.0"), "pi-acp"), None, "{bin}");
    }
}

#[test]
fn a_half_finished_install_is_never_used() {
    let machine = Machine::new("adapters_half");
    let w = machine.w();
    let codex = adapter("codex");
    let line = words("npx -y @agentclientprotocol/codex-acp");
    fs::create_dir_all(&w.home).unwrap();
    // npm is still working: the folder looks whole, and a pointer that names it is no pointer to a folder of this adapter.
    whole(&w.home, ".codex-installing-1-1", "@agentclientprotocol/codex-acp", "0.5.0");
    for pointer in [".codex-installing-1-1", "../../outside", "codex-", "codex-1/../../x", "claude-1.0.0", ""] {
        fs::write(w.home.join("codex.current"), pointer).unwrap();
        assert_eq!(start_in(&w, &line), Start::AsGiven { why: None }, "{pointer:?}");
    }
    // A folder with its name and no program in it, or a package.json that is cut off.
    fs::create_dir_all(w.home.join("codex-0.1.0/node_modules/@agentclientprotocol/codex-acp")).unwrap();
    fs::write(w.home.join("codex.current"), "codex-0.1.0").unwrap();
    assert_eq!(start_in(&w, &line), Start::AsGiven { why: None });
    fs::write(w.home.join("codex-0.1.0/node_modules/@agentclientprotocol/codex-acp/package.json"), r#"{"name":"@agentclientprotocol/codex-acp","vers"#).unwrap();
    assert_eq!(start_in(&w, &line), Start::AsGiven { why: None });
    // What is not whole is put right by the next start, not trusted.
    assert_eq!(ensure(&w, &codex, &mut nothing()).unwrap(), "codex-0.9.1");
    assert!(matches!(start_in(&w, &line), Start::Direct { .. }));
}

#[test]
fn a_newer_adapter_waits_beside_the_old_and_is_taken_on_the_next_start() {
    let machine = Machine::new("adapters_flip");
    let w = machine.w();
    let codex = adapter("codex");
    let line = words("npx -y @agentclientprotocol/codex-acp");
    ensure(&w, &codex, &mut nothing()).unwrap();
    machine.set("latest", "1.0.0");
    let now = SystemTime::now();
    assert_eq!(update(&w, &codex, now, true, &mut nothing()), Ok(Looked::Installed("codex-1.0.0".into())));
    assert_eq!(fs::read_to_string(w.home.join("codex.current")).unwrap().trim(), "codex-0.9.1", "the old one is what is written until the new one has answered");
    assert_eq!(fs::read_to_string(w.home.join("codex.next")).unwrap().trim(), "codex-1.0.0");
    assert!(w.home.join("codex-0.9.1").is_dir() && w.home.join("codex-1.0.0").is_dir());
    // The next start tries the new one.
    match start_in(&w, &line) {
        Start::Direct { in_use, .. } => assert_eq!((in_use.folder.as_str(), in_use.trial), ("codex-1.0.0", true)),
        other => panic!("{other:?}"),
    }
    // It answered `initialize`: it is the one that starts, and the old folder is kept for a day.
    proved(&w, &codex, "codex-1.0.0");
    assert_eq!(fs::read_to_string(w.home.join("codex.current")).unwrap().trim(), "codex-1.0.0");
    assert!(!w.home.join("codex.next").exists());
    match start_in(&w, &line) {
        Start::Direct { in_use, .. } => assert_eq!((in_use.folder.as_str(), in_use.trial), ("codex-1.0.0", false)),
        other => panic!("{other:?}"),
    }
    tidy_at(&w.home, &codex, SystemTime::now());
    assert!(w.home.join("codex-0.9.1").is_dir(), "an adapter that still runs from it may read one more file");
    tidy_at(&w.home, &codex, SystemTime::now() + KEEP_OLD_FOR + Duration::from_secs(3600));
    assert!(!w.home.join("codex-0.9.1").exists());
    assert!(w.home.join("codex-1.0.0").is_dir(), "the one that starts is never taken away");
    // A proof for a folder that is not on trial changes nothing.
    proved(&w, &codex, "codex-1.0.0");
    assert_eq!(fs::read_to_string(w.home.join("codex.current")).unwrap().trim(), "codex-1.0.0");
}

#[test]
fn a_failed_update_leaves_the_old_adapter_working_and_what_did_not_start_is_not_installed_again() {
    let machine = Machine::new("adapters_failed_update");
    let w = machine.w();
    let codex = adapter("codex");
    let line = words("npx -y @agentclientprotocol/codex-acp");
    ensure(&w, &codex, &mut nothing()).unwrap();
    machine.set("latest", "1.0.0");
    // The install fails: nothing is changed, and no folder of the failed work is left.
    machine.set("failinstall", "npm ERR! network request failed\nnpm ERR! ENOTFOUND registry.npmjs.org");
    let failed = update(&w, &codex, SystemTime::now(), true, &mut nothing());
    // Mended to the new fact: a failure carries its cause (`Failed::reason`, read from what npm printed), and its words are the first line of npm's that is words, not its last,
    // which is the pointer to npm's log in every real error (this stand-in's last line happened to be the cause, and the old pin said so).
    assert!(matches!(&failed, Err(Failed { words, reason: Some(Reason::Offline), .. }) if words.contains("network request failed")), "{failed:?}");
    assert!(!w.home.join("codex.next").exists());
    assert!(matches!(start_in(&w, &line), Start::Direct { in_use, .. } if in_use.folder == "codex-0.9.1" && !in_use.trial));
    assert!(fs::read_dir(&w.home).unwrap().flatten().all(|entry| !entry.file_name().to_string_lossy().contains("installing")));
    // The install works; the new one ends before it answers.
    machine.unset("failinstall");
    assert_eq!(update(&w, &codex, SystemTime::now(), true, &mut nothing()), Ok(Looked::Installed("codex-1.0.0".into())));
    distrust(&w, &codex, "codex-1.0.0");
    assert!(!w.home.join("codex.next").exists() && !w.home.join("codex-1.0.0").exists());
    assert_eq!(fs::read_to_string(w.home.join("codex.skip")).unwrap().trim(), "codex-1.0.0");
    assert!(matches!(start_in(&w, &line), Start::Direct { in_use, .. } if in_use.folder == "codex-0.9.1" && !in_use.trial));
    // The same version is not tried again; a newer one is.
    let installs = machine.asked("install");
    assert_eq!(update(&w, &codex, SystemTime::now(), true, &mut nothing()), Ok(Looked::UpToDate));
    assert_eq!(machine.asked("install"), installs);
    machine.set("latest", "1.0.1");
    assert_eq!(update(&w, &codex, SystemTime::now(), true, &mut nothing()), Ok(Looked::Installed("codex-1.0.1".into())));
    proved(&w, &codex, "codex-1.0.1");
    assert!(!w.home.join("codex.skip").exists(), "a version that works clears what was said of the one before");
}

#[test]
fn an_adapter_that_ended_before_it_answered_and_has_no_older_one_leaves_the_npx_line() {
    let machine = Machine::new("adapters_no_older");
    let w = machine.w();
    let codex = adapter("codex");
    let line = words("npx -y @agentclientprotocol/codex-acp");
    ensure(&w, &codex, &mut nothing()).unwrap();
    // MENDED to the new fact (b4836): ONE end before the answer keeps the only adapter that was proven (`adapters::gone_tests`), and the SECOND end of the same folder takes it away; the old pin
    // said that one end did, which is what left a person with the `npx` line for good after a start on a busy computer.
    distrust(&w, &codex, "codex-0.9.1");
    distrust(&w, &codex, "codex-0.9.1");
    assert!(!w.home.join("codex-0.9.1").exists());
    assert_eq!(start_in(&w, &line), Start::AsGiven { why: None });
    // A start does not install it again; it only goes on with npx and says why.
    let before = machine.asked("install");
    match make_ready_in(&w, &line, &mut |_, _| {}) {
        Ready::Npx { why: Some(why) } => assert!(why.contains("did not start"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(machine.asked("install"), before);
    // A folder of another adapter or a name that is not one is no reason to take anything away.
    distrust(&w, &codex, "pi-1.0.0");
    distrust(&w, &codex, "../codex-0.9.1");
}

#[test]
fn what_cannot_be_done_leaves_the_npx_line_and_the_person_chooses_their_own() {
    let line = words("npx -y @agentclientprotocol/codex-acp");
    let none = |_: &Adapter, _: Duration| {};
    // No npm beside the npx that would run (a stand-in that someone put first): it runs, and nothing is installed.
    let machine = Machine::new("adapters_standin_npx");
    let standin = machine.root.join("standin");
    fs::create_dir_all(&standin).unwrap();
    #[cfg(unix)]
    stage::executable(&standin.join("npx"), "#!/bin/sh\nexit 0\n");
    #[cfg(windows)]
    crate::testkit::stage_windows::batch(&standin, "npx", "exit /b 0");
    let w = Where { home: machine.root.join("adapters"), path: std::env::join_paths([&standin, &machine.bin]).unwrap() };
    assert_eq!(make_ready_in(&w, &line, &mut { none }), Ready::Npx { why: None });
    assert_eq!(machine.log(), "", "nothing was run");
    assert!(!w.home.exists());
    // No npx at all.
    let empty = Where { home: machine.root.join("adapters"), path: OsString::new() };
    assert_eq!(make_ready_in(&empty, &line, &mut { none }), Ready::Npx { why: None });
    assert!(matches!(ensure(&empty, &adapter("codex"), &mut nothing()), Err(Failed { words, .. }) if words.contains("npx was not found")));
    // The install fails: the line is npx, and the reason is for the person.
    machine.set("fail", "npm ERR! 503");
    match make_ready_in(&machine.w(), &line, &mut { none }) {
        Ready::Npx { why: Some(why) } => assert!(why.starts_with("Codex starts through npx: npm could not install @agentclientprotocol/codex-acp") && why.contains("503"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert!(!machine.w().home.join("codex.current").exists());
    // Something the person set is theirs.
    for own in ["npx -y @agentclientprotocol/codex-acp@0.3.1", "node /my/adapter.js", "omp acp", "cursor-agent acp"] {
        assert_eq!(make_ready_in(&machine.w(), &words(own), &mut { none }), Ready::Own, "{own}");
    }
    // Installed, and node went away: the reason is said.
    machine.unset("fail");
    let mut ready = make_ready_in(&machine.w(), &line, &mut { none });
    assert!(matches!(ready, Ready::Direct(_)), "{ready:?}");
    let no_node = Where { home: machine.w().home, path: OsString::new() };
    ready = make_ready_in(&no_node, &line, &mut { none });
    assert_eq!(ready, Ready::Npx { why: Some("Codex starts through npx: node was not found".into()) });
    // The switch that keeps npx.
    assert!(off_by(Some("npx")) && off_by(Some(" NPX ")) && !off_by(Some("direct")) && !off_by(Some("")) && !off_by(None));
}

#[test]
fn two_windows_installing_at_once_install_once() {
    let machine = Machine::new("adapters_two_windows");
    machine.set("delay", "0.6");
    let (w, codex) = (machine.w(), adapter("codex"));
    let told = Arc::new(Mutex::new(Vec::<Duration>::new()));
    let threads: Vec<_> = (0..2)
        .map(|_| {
            let (w, codex, told) = (w.clone(), codex.clone(), told.clone());
            std::thread::spawn(move || ensure(&w, &codex, &mut |waited| told.lock().unwrap().push(waited)))
        })
        .collect();
    for thread in threads {
        assert_eq!(thread.join().unwrap(), Ok("codex-0.9.1".to_string()));
    }
    assert_eq!(machine.asked("install"), 1, "{}", machine.log());
    assert!(!w.home.join("codex.lock").exists());
    assert!(!told.lock().unwrap().is_empty(), "the one that waits is told how long, as the one that installs is");
}

#[test]
fn a_lock_of_a_process_that_is_gone_or_that_took_too_long_is_taken_over() {
    let machine = Machine::new("adapters_stale_lock");
    let (w, codex) = (machine.w(), adapter("codex"));
    fs::create_dir_all(&w.home).unwrap();
    let now = unix_secs(SystemTime::now());
    // A process that is not there.
    fs::write(w.home.join("codex.lock"), format!("2000000000 {now}")).unwrap();
    assert_eq!(ensure(&w, &codex, &mut nothing()), Ok("codex-0.9.1".to_string()));
    assert!(!w.home.join("codex.lock").exists());
    // This process, now, is a lock that holds; this process an hour ago is not (no install takes an hour).
    let path = w.home.join("codex.lock");
    fs::write(&path, format!("{} {now}", std::process::id())).unwrap();
    assert!(!Lock::is_stale(&path));
    fs::write(&path, format!("{} {}", std::process::id(), now - 3600)).unwrap();
    assert!(Lock::is_stale(&path));
    // One that has no words yet is being written, and is given a few seconds.
    fs::write(&path, "").unwrap();
    assert!(!Lock::is_stale(&path));
}

#[test]
fn a_newer_one_is_looked_for_once_a_day() {
    let machine = Machine::new("adapters_daily");
    let (w, codex) = (machine.w(), adapter("codex"));
    ensure(&w, &codex, &mut nothing()).unwrap();
    let start = SystemTime::now();
    assert_eq!(update(&w, &codex, start, false, &mut nothing()), Ok(Looked::UpToDate));
    assert_eq!(machine.asked("view"), 1);
    assert_eq!(fs::read_to_string(w.home.join("codex.checked")).unwrap().trim(), unix_secs(start).to_string());
    assert_eq!(update(&w, &codex, start + Duration::from_secs(3600), false, &mut nothing()), Ok(Looked::NotDue));
    assert_eq!(machine.asked("view"), 1);
    assert_eq!(update(&w, &codex, start + LOOK_EVERY + Duration::from_secs(60), false, &mut nothing()), Ok(Looked::UpToDate));
    assert_eq!(machine.asked("view"), 2);
    // A look that failed is not made again at every start of the day either.
    machine.set("fail", "offline");
    let failed_at = start + LOOK_EVERY * 3;
    assert!(update(&w, &codex, failed_at, false, &mut nothing()).is_err());
    assert_eq!(update(&w, &codex, failed_at + Duration::from_secs(60), false, &mut nothing()), Ok(Looked::NotDue));
    // A version that npm says in words that are no version is not trusted.
    machine.unset("fail");
    machine.set("latest", "1.0/../../x");
    assert!(matches!(update(&w, &codex, failed_at, true, &mut nothing()), Err(Failed { words, .. }) if words.contains("not one")));
}

#[test]
fn the_time_that_npm_takes_is_told_while_it_works() {
    let machine = Machine::new("adapters_progress");
    machine.set("delay", "0.8");
    let w = machine.w();
    let told = Arc::new(Mutex::new(Vec::<Duration>::new()));
    let sink = told.clone();
    let began = std::time::Instant::now();
    ensure(&w, &adapter("pi"), &mut |waited| sink.lock().unwrap().push(waited)).unwrap();
    let took = began.elapsed();
    let told = told.lock().unwrap();
    assert_eq!(told[0], Duration::ZERO, "the Thread is told at once that a wait begins: {told:?}");
    assert!(told.len() >= 3, "{told:?}");
    assert!(told.windows(2).all(|pair| pair[0] < pair[1] || pair[0] == Duration::ZERO), "{told:?}");
    // What the last report says is true of the call that made it: it is no more than the whole call took. This was a bound of five seconds on an install
    // that has a delay of 0.8 s (fix161 t6, b573: ten flaky lines of the gate): the gate runs its shards at the lowest priority (`nice`, which the stand-in npm
    // inherits), and on a machine that is busy with ten shards a program waits for seconds for its turn, and a report of those seconds is a true one.
    assert!(told.last().unwrap() <= &took, "the last report says {:?} of a call that took {took:?}: {told:?}", told.last().unwrap());
}

#[test]
fn a_start_that_makes_the_adapter_ready_says_how_it_will_start() {
    let machine = Machine::new("adapters_make_ready");
    let line = words("npx -y @agentclientprotocol/claude-agent-acp");
    let pin = pinned("claude").pin.expect("the card of Claude Code pins its adapter");
    let told = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = told.clone();
    machine.set("delay", "0.5");
    let ready = make_ready_in(&machine.w(), &line, &mut |adapter, _| sink.lock().unwrap().push(adapter.display.to_string()));
    match &ready {
        // Mended to the new fact of fix153 t1: the folder is the card's pinned version, not the newest on the machine (0.9.1).
        Ready::Direct(in_use) => assert_eq!(in_use.folder, format!("claude-{pin}")),
        other => panic!("{other:?}"),
    }
    assert!(told.lock().unwrap().iter().all(|who| who == "Claude Code") && !told.lock().unwrap().is_empty());
    // The next start asks nothing.
    machine.unset("delay");
    let asked = machine.asked("install");
    assert!(matches!(make_ready_in(&machine.w(), &line, &mut |_, _| panic!("nothing is waited for")), Ready::Direct(_)));
    assert_eq!(machine.asked("install"), asked);
    // What the clock of the switch is told.
    assert_eq!(ready.how(), Some("direct"));
    assert_eq!(Ready::Npx { why: None }.how(), Some("npx"));
    assert_eq!(make_ready_in(&machine.w(), &words("omp acp"), &mut |_, _| {}).how(), None);
}

#[test]
fn a_reason_is_said_once() {
    let machine = Machine::new("adapters_said_once");
    let (w, codex) = (machine.w(), adapter("codex"));
    assert!(said_once(&w, &codex, "Codex starts through npx: npm could not install it"));
    assert!(!said_once(&w, &codex, "Codex starts through npx: npm could not install it"));
    assert!(said_once(&w, &codex, "Codex starts through npx: node was not found"));
    // A start that worked forgets it, so that the next trouble is said again.
    ensure(&w, &codex, &mut nothing()).unwrap();
    proved(&w, &codex, "codex-0.9.1");
    assert!(said_once(&w, &codex, "Codex starts through npx: node was not found"));
}

#[test]
fn the_listing_says_what_is_there_in_a_table_and_as_data() {
    let machine = Machine::new("adapters_listing");
    let (w, codex) = (machine.w(), adapter("codex"));
    let rows = rows(&w);
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|row| row.current.is_none() && row.program.is_none() && row.checked.is_none()));
    ensure(&w, &codex, &mut nothing()).unwrap();
    machine.set("latest", "1.0.0");
    update(&w, &codex, SystemTime::now(), true, &mut nothing()).unwrap();
    let rows = rows_of(&w);
    let row = rows.iter().find(|row| row.name == "codex").unwrap();
    assert_eq!((row.current.as_deref(), row.next.as_deref()), (Some("codex-0.9.1"), Some("codex-1.0.0")));
    #[cfg(unix)]
    assert!(row.program.as_deref().is_some_and(|file| file.ends_with("codex-1.0.0/node_modules/@agentclientprotocol/codex-acp/dist/index.js")), "the next start takes the newer one");
    // The place is spelled with `\` where a Windows joins its parts, and with the `/` that the name of the package and the `bin` of its file have in them.
    #[cfg(windows)]
    assert!(
        row.program.as_deref().is_some_and(|file| file.replace('\\', "/").ends_with("codex-1.0.0/node_modules/@agentclientprotocol/codex-acp/dist/index.js")),
        "the next start takes the newer one: {:?}",
        row.program
    );
    let text = table(&rows, SystemTime::now());
    let codex_line = text.lines().find(|line| line.starts_with("codex")).unwrap();
    // Mended to the new fact of fix153 t1: the rows are the cards', and the cards pin their adapter, so the last column says the pin and not when a newer
    // one was looked for (nothing looks). The versions that are installed are still the ones the pointers name.
    let pin = pinned("codex").pin.unwrap();
    assert!(codex_line.contains("0.9.1") && codex_line.contains("1.0.0"), "{text}");
    assert!(codex_line.contains(&format!("pinned at {pin}, a newer one is not looked for")) && !codex_line.contains("less than an hour ago"), "{text}");
    assert!(text.lines().find(|line| line.starts_with("pi")).unwrap().contains("pinned at"), "{text}");
    assert!(!text.contains("never"), "no adapter that is pinned is looked for, so none is said never to have been: {text}");
    let json = serde_json::to_value(&rows).unwrap();
    // The words of the listing are what a script reads by name; their order is the struct's and is not promised.
    let mut keys: Vec<&String> = json[0].as_object().unwrap().keys().collect();
    keys.sort();
    // `compile_cache_bytes` is new (build89 s1): the size of Node's compile cache, the same on every row.
    // `pinned` is new (fix153 t1): the version that the card pins, which is what is installed and never looked past.
    assert_eq!(keys, ["checked", "compile_cache_bytes", "current", "name", "next", "package", "pinned", "program", "skipped"]);
}

/// `rows` shadows the function inside the test above, which wants both.
fn rows_of(w: &Where) -> Vec<Row> {
    rows(w)
}

/// A file of the compile cache, of this size and this age.
fn cached(home: &Path, name: &str, bytes: usize, age: Duration, now: SystemTime) -> PathBuf {
    let file = compile_cache_in(home).join("v22.12.0-arm64-1f").join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, vec![b'x'; bytes]).unwrap();
    fs::OpenOptions::new().write(true).open(&file).unwrap().set_modified(now - age).unwrap();
    file
}

#[test]
fn a_direct_start_gets_the_compile_cache_and_the_npx_line_does_not() {
    let machine = Machine::new("adapters_compile_cache_env");
    let (w, codex) = (machine.w(), adapter("codex"));
    ensure(&w, &codex, &mut nothing()).unwrap();
    let line = words("npx -y @agentclientprotocol/codex-acp");
    // The `node` of this machine says when it is run: finding out how to start must never run it (no `node --version`).
    #[cfg(unix)]
    stage::executable(&machine.bin.join("node"), "#!/bin/sh\ntouch \"$(dirname \"$0\")/node-ran\"\nexit 0\n");
    #[cfg(windows)]
    crate::testkit::stage_windows::batch(&machine.bin, "node", "echo ran> \"%~dp0node-ran\"\nexit /b 0");
    // A stand-in program that says what its environment holds. The variable is taken out of what it inherits first, so that the
    // answer is what the start gave and nothing of this process.
    #[cfg(unix)]
    let says = machine.bin.join("says_env");
    #[cfg(unix)]
    stage::executable(&says, "#!/bin/sh\nprintf '%s' \"${NODE_COMPILE_CACHE-none}\"\n");
    #[cfg(windows)]
    let says = crate::testkit::stage_windows::built(&machine.bin, "says_env.exe", "adapters-says-env", SAYS_ENV_SOURCE).expect("a compiler to build the program with");
    let said = |env: Vec<(&'static str, OsString)>| {
        let out = crate::os_exec::command(&says).env_remove(COMPILE_CACHE_VAR).envs(env).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let nobody = |_: &str| false;
    // The direct start of an installed adapter: `node FILE` from its folder, with the cache under the adapters' home.
    assert!(matches!(start_in(&w, &line), Start::Direct { .. }));
    assert_eq!(said(direct_env(true, &w.home, &nobody)), w.home.join(".compile-cache").to_string_lossy());
    // The old way gives nothing: `CURSIO_ADAPTERS=npx` is a start that is not direct, and `off_by` is what reads it.
    assert!(off_by(Some("npx")) && !off_by(None));
    assert_eq!(said(direct_env(false, &w.home, &nobody)), "none");
    // A cache that the person set is theirs.
    assert_eq!(said(direct_env(true, &w.home, &|name| name == COMPILE_CACHE_VAR)), "none");
    // Node is never asked its version to find out whether it takes the variable (an older one ignores it).
    assert!(!machine.bin.join("node-ran").exists());
}

/// A network that re-signs what it carries has its root in the store of the system and not in the list that Node carries, so the npm that put an adapter on a Windows computer of a company
/// ended with `unable to verify the first certificate`, and so did the `npx` that the Thread fell back to (the owner's A1159c): Claude Code and Codex never opened a Thread there.
/// `NODE_USE_SYSTEM_CA=1` makes Node believe the roots of the system as well. The npm of an install and of a look for a version, and the `node FILE` of a direct start, carry it; the line that
/// was given is told by the name of its program (`acp::cli::agent_env` reads `runs_on_node`); and where the person set the variable, `0` too, it is theirs and nothing is put beside it.
/// Nothing runs: the commands and the names are read.
#[test]
fn the_npm_and_the_node_that_run_for_an_adapter_trust_the_roots_of_the_system_and_what_the_person_set_is_theirs() {
    let (nobody, own) = (|_: &str| false, |name: &str| name == SYSTEM_CA_VAR);
    let given = |command: &Command, name: &str| command.get_envs().find(|(var, _)| var.to_str() == Some(name)).map(|(_, value)| value.map(|value| value.to_string_lossy().into_owned()));
    // The npm that installs and the npm that looks are one command with other words; it keeps what it always had.
    let tools = Tools { node: PathBuf::from("/node/bin/node"), npm: PathBuf::from("/node/bin/npm") };
    let args = [OsStr::new("install"), OsStr::new("--prefix")];
    let npm = npm_command(&tools, &args, &nobody);
    assert_eq!(given(&npm, SYSTEM_CA_VAR), Some(Some("1".to_string())), "the npm of an install trusts the roots of the system");
    assert_eq!(given(&npm, "npm_config_fund"), Some(Some("false".to_string())), "what it was always given is still there");
    assert_eq!(npm.get_args().collect::<Vec<_>>(), args, "and it is still asked the same");
    assert_eq!(given(&npm_command(&tools, &args, &own), SYSTEM_CA_VAR), None, "the person set it: the command says nothing of it, and npm has theirs as they set it");
    // `node FILE` from the folder of the adapter: the roots beside the cache (the Codex bridge starts its adapter by this list as well).
    let home = Path::new("/cursio-home/adapters");
    let started = |own: &dyn Fn(&str) -> bool| direct_env(true, home, own).into_iter().find(|(name, _)| *name == SYSTEM_CA_VAR).map(|(_, value)| value);
    assert_eq!(started(&nobody), Some(OsString::from("1")), "a direct start trusts the roots of the system");
    assert_eq!(started(&own), None, "the person set it");
    // The cache of their own does not take the roots away, and the roots of their own do not take the cache away.
    assert_eq!(started(&|name| name == COMPILE_CACHE_VAR), Some(OsString::from("1")));
    assert!(direct_env(true, home, &own).iter().any(|(name, _)| *name == COMPILE_CACHE_VAR));
    // The line that was given is no start from the folder: none of this list is for it.
    assert!(direct_env(false, home, &nobody).is_empty());
    // The line as it was given is read by the name of its program, as the endings of Windows spell it, wherever it stands: Node, npm and npx, and no other.
    for program in ["node", "npm", "npx", "NPX.CMD", "npm.cmd", "node.exe", "/opt/homebrew/bin/npx", "/usr/local/bin/node"] {
        assert!(runs_on_node(program), "{program}");
    }
    #[cfg(windows)]
    for program in [r"C:\Program Files\nodejs\npx.cmd", r"C:\Program Files\nodejs\node.exe"] {
        assert!(runs_on_node(program), "{program}");
    }
    for program in ["", "omp", "claude", "codex-acp", "gemini", "sh", "nodejs", "node-gyp", "my-npx", "npx.sh", "npm-check", "/usr/bin/env"] {
        assert!(!runs_on_node(program), "{program} is not Node, npm or npx");
    }
}

#[test]
fn the_compile_cache_is_kept_for_a_day_and_never_over_its_size() {
    let machine = Machine::new("adapters_compile_cache_tidy");
    let (w, codex) = (machine.w(), adapter("codex"));
    let now = SystemTime::now();
    let minute = Duration::from_secs(60);
    let (a, b, c) = (cached(&w.home, "a", 100, 3 * minute, now), cached(&w.home, "b", 100, 2 * minute, now), cached(&w.home, "c", 100, minute, now));
    assert_eq!(compile_cache_size(&w.home), 300);
    // Under the bound and fresh: nothing goes.
    tidy_at(&w.home, &codex, now);
    assert!(a.is_file() && b.is_file() && c.is_file());
    // Over the bound: the oldest go first, and only as many as it takes.
    tidy_cache_at(&w.home, now, 150);
    assert!(!a.exists() && !b.exists() && c.is_file(), "the newest stays");
    assert_eq!(compile_cache_size(&w.home), 100);
    // A day old: gone with the folders that the old adapters are kept in, and the cache's own folder stays.
    let old = cached(&w.home, "old", 10, KEEP_OLD_FOR + minute, now);
    tidy_at(&w.home, &codex, now);
    assert!(!old.exists() && c.is_file());
    tidy_at(&w.home, &codex, now + KEEP_OLD_FOR + minute);
    assert!(!c.exists(), "a day later it is old too");
    assert!(compile_cache_in(&w.home).is_dir() && !c.parent().unwrap().exists(), "an empty folder of a version of Node goes, the cache stays");
    assert_eq!(compile_cache_size(&w.home), 0);
}

#[test]
fn the_compile_cache_tidy_never_follows_a_link_out_of_the_cache() {
    let machine = Machine::new("adapters_compile_cache_link");
    let w = machine.w();
    let now = SystemTime::now();
    let outside = machine.root.join("outside.txt");
    fs::write(&outside, "not the cache's").unwrap();
    let folder = compile_cache_in(&w.home).join("v22.12.0-arm64-1f");
    fs::create_dir_all(&folder).unwrap();
    #[cfg(unix)]
    crate::os_fs::symlink(&outside, folder.join("link")).unwrap();
    // A symbolic link to a file needs the right to make one on Windows (Developer Mode, or an administrator): where it is not held there is no link of that kind to
    // test, and it is said so; the link to a folder is a junction, which needs none.
    #[cfg(windows)]
    if let Err(error) = crate::os_fs::symlink(&outside, folder.join("link")) {
        println!("SKIPPED: the link to a file: {error}");
    }
    let elsewhere = machine.root.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(elsewhere.join("kept"), "x").unwrap();
    #[cfg(unix)]
    crate::os_fs::symlink(&elsewhere, compile_cache_in(&w.home).join("dir-link")).unwrap();
    #[cfg(windows)]
    crate::os_fs::link_folder(&elsewhere, &compile_cache_in(&w.home).join("dir-link")).unwrap();
    tidy_cache_at(&w.home, now + KEEP_OLD_FOR * 3, 0);
    assert!(outside.is_file() && elsewhere.join("kept").is_file(), "a link is not followed, and nothing it points at is touched");
    // A cache that is not there is not an error.
    tidy_cache_at(&machine.root.join("none"), now, 0);
    assert_eq!(compile_cache_size(&machine.root.join("none")), 0);
}

#[test]
fn the_listing_says_how_much_the_compile_cache_holds() {
    let machine = Machine::new("adapters_compile_cache_listing");
    let w = machine.w();
    assert!(rows(&w).iter().all(|row| row.compile_cache_bytes == 0));
    cached(&w.home, "a", 1234, Duration::from_secs(5), SystemTime::now());
    let rows = rows_of(&w);
    assert!(rows.iter().all(|row| row.compile_cache_bytes == 1234), "one cache for all the adapters, so every row says the same");
    assert_eq!(serde_json::to_value(&rows).unwrap()[0]["compile_cache_bytes"], 1234);
    let text = table(&rows, SystemTime::now());
    // MENDED to the new fact: the listing says both sizes in the words of the one size function, and the cache that holds 1,234 bytes is not `0 B`.
    let (held, most) = (crate::figures::size_words(1234u64), crate::figures::size_words(COMPILE_CACHE_MOST));
    assert!(text.contains(&format!("Node's compile cache: {held} (at most {most})")), "{text}");
}

// ---- put on the computer ahead (build81_thread_ready_start, b4) -------------------------------------------------------------------------

/// What `wanted_ahead` finds, by the names of the agents.
fn ahead(w: &Where, has: &[&str]) -> Vec<&'static str> {
    wanted_ahead(w, &|adapter| has.contains(&adapter.name)).into_iter().map(|adapter| adapter.name).collect()
}

#[test]
fn an_agent_the_person_has_and_that_has_no_adapter_yet_is_put_on_the_computer_ahead_and_the_first_thread_finds_it() {
    let machine = Machine::new("adapters_ahead_first");
    let (w, codex) = (machine.w(), adapter("codex"));
    assert_eq!(ahead(&w, &["codex", "claude"]), ["claude", "codex"], "both are wanted: neither has an adapter here, and the person has both");
    assert_eq!(ahead(&w, &["codex"]), ["codex"], "an agent that the person never had is not put on the computer behind their back");
    assert_eq!(install_quietly(&w, &codex), Ok(Looked::Installed("codex-0.9.1".into())));
    assert_eq!(machine.asked("install"), 1, "{}", machine.log());
    // The Thread that comes next finds it whole and installs nothing, tells nobody that it waits.
    let told = Arc::new(Mutex::new(Vec::<Duration>::new()));
    let sink = told.clone();
    assert_eq!(ensure(&w, &codex, &mut |waited| sink.lock().unwrap().push(waited)), Ok("codex-0.9.1".to_string()));
    assert_eq!(machine.asked("install"), 1, "still one install: {}", machine.log());
    assert!(told.lock().unwrap().is_empty(), "the Thread of that agent is told of no wait: the first Thread is as quick as the second");
    // MENDED to the new fact (the owner's A741): `codex-0.9.1` is what a look for the newest put here (this `codex` has no pin), and the card pins another
    // version, so the window moves it as it starts, which it did not before: only an agent with NO adapter was wanted. An agent that has the pin is the one that
    // is not wanted again (`adapters_pin_tests`: `an_agent_the_person_has_whose_adapter_is_not_the_pin_is_wanted_ahead_and_is_not_wanted_again...`).
    assert_eq!(ahead(&w, &["codex", "claude"]), ["claude", "codex"], "an adapter that is not the pin is moved, and one that is the pin is not wanted again");
}

#[test]
fn an_adapter_that_was_installed_and_did_not_start_is_not_put_on_the_computer_again_behind_the_persons_back() {
    let machine = Machine::new("adapters_ahead_skip");
    let w = machine.w();
    fs::create_dir_all(&w.home).unwrap();
    write_pointer(&w.home, "pi", "skip", "pi-1.0.0").unwrap();
    assert_eq!(ahead(&w, &["pi", "claude"]), ["claude"], "what did not start waits for the look of the day, which tries a newer one");
}

#[test]
fn the_install_ahead_is_made_once_a_day_even_when_npm_cannot_be_reached() {
    let machine = Machine::new("adapters_ahead_daily");
    let (w, claude) = (machine.w(), adapter("claude"));
    machine.set("fail", "offline");
    assert!(install_quietly(&w, &claude).is_err(), "no network: it did not come");
    assert_eq!(machine.asked("view"), 1);
    // The next window of the same day does not ask again, and the agent's own Thread still installs as it starts, as it always did.
    assert_eq!(install_quietly(&w, &claude), Ok(Looked::NotDue));
    assert_eq!(machine.asked("view"), 1, "{}", machine.log());
    machine.unset("fail");
    assert_eq!(ensure(&w, &claude, &mut nothing()), Ok("claude-0.9.1".to_string()), "a Thread that finds none installs it");
}

#[test]
fn a_thread_that_starts_while_the_install_ahead_goes_on_joins_it_and_is_told_how_long_it_waits() {
    let machine = Machine::new("adapters_ahead_joined");
    machine.set("delay", "0.5");
    let (w, codex) = (machine.w(), adapter("codex"));
    let ahead_thread = {
        let (w, codex) = (w.clone(), codex.clone());
        std::thread::spawn(move || install_quietly(&w, &codex))
    };
    // The Thread comes while the install holds its lock (npm has looked for the version and is putting the package on the computer), which is
    // read from the lock itself and not from a clock: a machine that is busy takes longer than any time that a test could give it.
    let lock = w.home.join("codex.lock");
    let deadline = Instant::now() + Duration::from_secs(60);
    while !lock.exists() {
        assert!(Instant::now() < deadline, "the install ahead never took its lock: {}", machine.log());
        std::thread::sleep(Duration::from_millis(5));
    }
    let told = Arc::new(Mutex::new(Vec::<Duration>::new()));
    let sink = told.clone();
    let folder = ensure(&w, &codex, &mut |waited| sink.lock().unwrap().push(waited));
    assert_eq!(ahead_thread.join().unwrap(), Ok(Looked::Installed("codex-0.9.1".into())));
    assert_eq!(folder, Ok("codex-0.9.1".to_string()));
    assert_eq!(machine.asked("install"), 1, "ONE install ran: {}", machine.log());
    assert!(!lock.exists());
    assert!(!told.lock().unwrap().is_empty(), "the Thread that waited was told, as the one that installs is (`Getting Codex ready`)");
}

#[test]
fn an_install_that_waited_for_the_lock_finds_the_work_done_and_does_not_do_it_again() {
    // A look of the day that took the lock after a Thread's own install: the adapter is there, and npm is not asked to put it there again.
    let machine = Machine::new("adapters_ahead_second");
    let (w, codex) = (machine.w(), adapter("codex"));
    machine.set("delay", "0.4");
    let ahead_thread = {
        let (w, codex) = (w.clone(), codex.clone());
        std::thread::spawn(move || update(&w, &codex, SystemTime::now(), true, &mut nothing()))
    };
    // Its `view` is asked first; the Thread's own install takes the lock while it waits for the answer.
    let deadline = Instant::now() + Duration::from_secs(60);
    while machine.asked("view") == 0 {
        assert!(Instant::now() < deadline, "no look began: {}", machine.log());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(ensure(&w, &codex, &mut nothing()), Ok("codex-0.9.1".to_string()));
    assert_eq!(ahead_thread.join().unwrap(), Ok(Looked::UpToDate), "the look found what it came for");
    assert_eq!(machine.asked("install"), 1, "{}", machine.log());
}

// Stays on Unix: the priority is a `nice` (`getpriority`), and on Windows `lower_priority` does nothing yet (it says so where it is), so there is none to read.
/// The priority of a process (`nice`), read from outside it; none for a process that is no longer there (`getpriority` says -1 for that, and a
/// program that nobody made special never has a nice of -1).
#[cfg(unix)]
fn nice_of(pid: libc::id_t) -> Option<i32> {
    // SAFETY: only reads the priority of a process.
    let nice = unsafe { libc::getpriority(libc::PRIO_PROCESS, pid) };
    (nice != -1).then_some(nice)
}

#[cfg(unix)]
#[test]
fn an_install_that_nobody_waits_for_runs_at_a_lower_priority_than_one_a_thread_waits_for() {
    // The stand-in npm says its own process number as an install begins and then waits until the test says that it has read it: the test reads the
    // priority that the window gave that process while it waits, and the priority that the window itself runs at before the install and as it is read. That is not
    // always 0 and not always the same: the gate of this repository runs its tests at the lowest priority (`nice -n 19`), `netgov` lowers a run to 19 while it
    // goes on, and nothing can be nicer than 19, so the install ahead is asked for `NICE_AHEAD` more than the window up to 19 and the one a Thread waits for for
    // exactly the window's own (an earlier test read the window's priority once, at its start, and failed in a run that lowers it, never on a quiet machine). The stand-in
    // does not end on a clock of its own: a test thread that a loaded machine does not run for two seconds found it gone, with nothing to read.
    let script = NPM.replacen("echo \"$@\" >> \"$here/log\"\n", "echo \"$@\" >> \"$here/log\"\necho $$ > \"$here/pid.$1\"\nif [ \"$1\" = install ]; then n=0; while [ ! -f \"$here/released\" ] && [ \"$n\" -lt 2000 ]; do sleep 0.05; n=$((n+1)); done; fi\n", 1);
    assert!(script.contains("pid.$1") && script.contains("released"), "the stand-in was changed");
    // What the install ran at, and what the window ran at before it began and as it was read: the window's own may have been moved in between, and the program took the one it had as it was made.
    let niceness_of_the_install = |name: &str, nobody_waits: bool| -> (i32, i32, i32) {
        let machine = Machine::new(name);
        stage::executable(&machine.bin.join("npm"), &script);
        let (w, codex) = (machine.w(), adapter("codex"));
        let before = nice_of(0).expect("the test's own priority");
        let running = std::thread::spawn(move || {
            if nobody_waits {
                let _ = install_quietly(&w, &codex);
            } else {
                let _ = ensure(&w, &codex, &mut nothing());
            }
        });
        let file = machine.bin.join("pid.install");
        let deadline = Instant::now() + Duration::from_secs(60);
        let pid = loop {
            if let Some(pid) = fs::read_to_string(&file).ok().and_then(|text| text.trim().parse::<u32>().ok()) {
                break pid;
            }
            assert!(Instant::now() < deadline, "the install never began: {}", machine.log());
            std::thread::sleep(Duration::from_millis(5));
        };
        // What the window runs at as the program is read: a program takes it from its parent, and the one made ahead is given more of it.
        let own = nice_of(0).expect("the test's own priority");
        // The window sets it on the thread that made the program, a moment after the program began: that is a state to wait for, and not a time. A runner at a load of thirty did not give
        // that thread its turn within the second that stood here, and the program was read as it was made, at the window's own priority. So the answer that is wanted is waited for (the one that a
        // Thread waits for has it from the start and is read at once), up to a deadline that ends before the stand-in does, and the last reading stays.
        let wanted = |nice: i32| {
            if nobody_waits { [(before + NICE_AHEAD).min(19), (own + NICE_AHEAD).min(19)].contains(&nice) } else { [before, own].contains(&nice) }
        };
        let mut seen = None;
        let until = Instant::now() + crate::testkit::slack_below(Duration::from_secs(30), Duration::from_secs(100));
        loop {
            seen = nice_of(pid).or(seen);
            if seen.is_some_and(wanted) || Instant::now() >= until {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        fs::write(machine.bin.join("released"), "read").expect("to say that the priority is read");
        let _ = running.join();
        (seen.unwrap_or_else(|| panic!("the priority of the stand-in (process {pid}) could not be read: {}", machine.log())), before, own)
    };
    let (ahead, before_ahead, own_ahead) = niceness_of_the_install("adapters_ahead_nice_quiet", true);
    let (thread, before_thread, own_thread) = niceness_of_the_install("adapters_ahead_nice_waited", false);
    let ahead_wanted = [(before_ahead + NICE_AHEAD).min(19), (own_ahead + NICE_AHEAD).min(19)];
    assert!(ahead_wanted.contains(&ahead), "the install ahead is nicer than the window by NICE_AHEAD, as far as 19 allows: it ran at {ahead}, the window at {before_ahead} before it and {own_ahead} after");
    assert!([before_thread, own_thread].contains(&thread), "the install that a Thread waits for runs as the window does: it ran at {thread}, the window at {before_thread} before it and {own_thread} after");
    LOWER.with(|lower| assert!(!lower.get(), "the thread is not left at a low priority"));
}

/// What the priority test above can say on Windows: an install that nobody waits for is made and comes out whole, and the thread is not left marked for a low priority after it (the priority itself
/// is not set on Windows yet).
#[cfg(windows)]
#[test]
fn an_install_that_nobody_waits_for_leaves_the_thread_as_it_was_on_windows() {
    let machine = Machine::new("adapters_ahead_marked");
    let (w, codex) = (machine.w(), adapter("codex"));
    assert_eq!(install_quietly(&w, &codex), Ok(Looked::Installed("codex-0.9.1".into())));
    LOWER.with(|lower| assert!(!lower.get(), "the thread is not left at a low priority"));
}

/// The old folder of an adapter is kept a day for what still runs from it, and the day is counted from the start that proved the new one, not
/// from the day the old one was installed. A folder's time is set through the right to write its attributes: a handle that was opened to read
/// cannot set it on Windows, and the old folder was then tidied away a day after it was installed.
#[test]
fn the_old_folder_of_an_adapter_has_the_day_of_the_start_that_proved_the_new_one() {
    let root = Scratch::new("adapters_old_folder_day");
    root.create();
    let w = Where { home: root.join("adapters"), path: OsString::new() };
    let codex = adapter("codex");
    whole(&w.home, "codex-0.9.1", &codex.package, "0.9.1");
    whole(&w.home, "codex-1.0.0", &codex.package, "1.0.0");
    write_pointer(&w.home, "codex", "current", "codex-0.9.1").unwrap();
    write_pointer(&w.home, "codex", "next", "codex-1.0.0").unwrap();
    let installed = SystemTime::now() - KEEP_OLD_FOR * 3;
    crate::os_fs::set_modified(&w.home.join("codex-0.9.1"), installed).unwrap();
    proved(&w, &codex, "codex-1.0.0");
    assert_eq!(read_folder(&w.home, "codex", "current").as_deref(), Some("codex-1.0.0"));
    let counted_from = fs::metadata(w.home.join("codex-0.9.1")).unwrap().modified().unwrap();
    assert!(counted_from > installed + KEEP_OLD_FOR * 2, "the folder says the day of the proof, and not the day it was installed");
}
