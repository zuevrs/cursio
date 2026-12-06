//! The person's own program in the place of the copy that an adapter fetches, and the Stop of a fetch (`adapters::own`, `pack_adapter_first_start_offline_1203`): a person who has Claude
//! Code never waits for a second copy of it; one who has not is told what is fetched before it is and can stop it; a fetch that lost the big part of the package on a dropped line
//! is no ready adapter; a program of theirs that is too old is told before anything is fetched. No real npm and no real agent runs here: a stand-in `npm` writes the folders that the
//! real one would (the adapter and the SDK that names the platform's program among its optional packages) and a stand-in `claude` prints a version.

use super::own::*;
// The tests that use these two run a stand-in `npm` that is a shell script (`cfg(unix)`).
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// A stand-in `npm` for the adapter of Claude Code. What it does is told by files beside it: `fail` (the words an install ends with), `stall` (seconds that it waits and writes
/// nothing), `lose` (the platform package never arrives and npm says nothing, as it does for an optional package that failed), and `platform` (the program's place under
/// `node_modules`, as the card names it for this machine). Every call is a line of `log`.
#[cfg(unix)]
const NPM: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$@" >> "$here/log"
if [ -f "$here/fail" ]; then cat "$here/fail" >&2; exit 1; fi
if [ "$1" != install ]; then exit 3; fi
shift
prefix=""; spec=""; omit=no
while [ $# -gt 0 ]; do
  case "$1" in
    --prefix) prefix="$2"; shift 2 ;;
    --omit=optional) omit=yes; shift ;;
    --*) shift ;;
    *) spec="$1"; shift ;;
  esac
done
if [ -f "$here/stall" ]; then sleep "$(cat "$here/stall")"; fi
pkg="${spec%@*}"
ver="${spec##*@}"
dir="$prefix/node_modules/$pkg"
mkdir -p "$dir/dist" "$prefix/node_modules/.bin"
short="${pkg##*/}"
printf '{"name":"%s","version":"%s","bin":{"%s":"dist/index.js"}}' "$pkg" "$ver" "$short" > "$dir/package.json"
echo "// stand-in $ver" > "$dir/dist/index.js"
rel=$(cat "$here/platform")
plat="${rel%/*}"
sdk="$prefix/node_modules/@anthropic-ai/claude-agent-sdk"
mkdir -p "$sdk"
printf '{"name":"@anthropic-ai/claude-agent-sdk","version":"0.2.0","optionalDependencies":{"%s":"0.2.0"}}' "$plat" > "$sdk/package.json"
if [ "$omit" = no ] && [ ! -f "$here/lose" ]; then
  mkdir -p "$prefix/node_modules/$plat"
  printf '#!/bin/sh\nexit 0\n' > "$prefix/node_modules/$rel"
  chmod +x "$prefix/node_modules/$rel"
fi
exit 0
"#;

/// A computer with a stand-in `npx`, `npm` and `node` in one folder, a folder of the adapters, and, when the test gives one, the person's own `claude`.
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
        let program = vendors::by_key("claude")
            .and_then(|vendor| vendor.spec().acp_quirks.native_program(std::env::consts::OS, std::env::consts::ARCH))
            .expect("the card of Claude Code names its program for the machine of the tests");
        fs::write(bin.join("platform"), program).unwrap();
        Machine { root, bin }
    }

    fn w(&self) -> Where {
        Where { home: self.root.join("adapters"), path: self.bin.clone().into() }
    }

    fn set(&self, file: &str, text: &str) {
        fs::write(self.bin.join(file), text).unwrap();
    }

    /// The person's own `claude`, which prints `version` for `--version` and writes a line to `runs` each time it is run.
    fn give_claude(&self, version: &str) {
        stage::executable(&self.bin.join("claude"), format!("#!/bin/sh\necho x >> \"$(dirname \"$0\")/runs\"\necho '{version}'\n"));
    }

    fn take_claude(&self) {
        let _ = fs::remove_file(self.bin.join("claude"));
    }

    fn runs_of_claude(&self) -> usize {
        fs::read_to_string(self.bin.join("runs")).unwrap_or_default().lines().count()
    }

    /// The lines of npm's log that are installs.
    fn installs(&self) -> Vec<String> {
        fs::read_to_string(self.bin.join("log")).unwrap_or_default().lines().filter(|line| line.split_whitespace().next() == Some("install")).map(str::to_string).collect()
    }
}

#[cfg(unix)]
fn line() -> Vec<String> {
    "npx -y @agentclientprotocol/claude-agent-acp@0.113.0".split_whitespace().map(str::to_string).collect()
}

#[cfg(unix)]
fn claude() -> Adapter {
    known().into_iter().find(|adapter| adapter.name == "claude").unwrap()
}

/// The program of Claude Code that an installed folder holds for this machine, none where the install left it out.
#[cfg(unix)]
fn program_in(w: &Where, folder: &str) -> Option<PathBuf> {
    native_program_in(&w.home, folder, &claude(), std::env::consts::OS, std::env::consts::ARCH)
}

#[cfg(unix)]
fn leftovers(home: &Path) -> Vec<String> {
    fs::read_dir(home).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.contains("installing")).collect()).unwrap_or_default()
}

#[cfg(unix)]
#[test]
fn a_person_who_has_claude_code_fetches_the_small_part_and_one_who_has_not_fetches_the_whole() {
    let with = Machine::new("adapters-own-lean");
    with.give_claude("2.1.5 (Claude Code)");
    let (w, adapter) = (with.w(), claude());
    assert!(lean_wanted(&w, &adapter), "the person's own claude stands in the place of the SDK's copy");
    let folder = ensure(&w, &adapter, &mut |_| {}).expect("the small part is put in place");
    let installs = with.installs();
    assert_eq!(installs.len(), 1, "{installs:?}");
    assert!(installs[0].contains("--omit=optional"), "the optional packages, which hold the 174 MB program, are left out: {}", installs[0]);
    assert!(installs[0].contains("--prefer-offline"), "what npm already has is taken from its cache first: {}", installs[0]);
    assert!(installs[0].contains("@agentclientprotocol/claude-agent-acp@0.113.0"), "{}", installs[0]);
    assert_eq!(program_in(&w, &folder), None, "no copy of the program came");
    assert!(usable(&w, &adapter, &folder), "the folder starts the agent, with the person's program in the place of the copy");
    assert!(matches!(start_in(&w, &line()), Start::Direct { .. }));

    let without = Machine::new("adapters-own-whole");
    let (w, adapter) = (without.w(), claude());
    assert!(!lean_wanted(&w, &adapter));
    let folder = ensure(&w, &adapter, &mut |_| {}).expect("the whole is put in place");
    let installs = without.installs();
    assert!(!installs[0].contains("--omit=optional"), "nothing is left out where there is no program of the person's: {}", installs[0]);
    assert!(program_in(&w, &folder).is_some(), "the copy of the program came, and runs the agent");
    assert!(usable(&w, &adapter, &folder));
}

#[cfg(unix)]
#[test]
fn a_program_of_the_person_that_is_a_script_for_a_shell_is_not_taken_for_theirs() {
    // A `claude.cmd` of Windows is what the adapter cannot start without a shell; here the stand-in is named so, and the finder looks for `claude` as it is named on this computer,
    // so what it finds is the program or nothing, never a script that a program cannot run.
    assert!(runs_without_shell(Path::new("/x/claude")));
    assert!(runs_without_shell(Path::new("C:\\x\\claude.exe")));
    for script in ["claude.cmd", "claude.BAT", "claude.ps1"] {
        assert!(!runs_without_shell(Path::new(script)), "{script}");
    }
}

#[cfg(unix)]
#[test]
fn an_install_that_lost_the_big_part_on_a_dropped_line_is_told_and_leaves_no_adapter_that_cannot_start_the_agent() {
    // npm leaves out an optional package that did not arrive and says nothing: the install ends well, and the first Thread would die with the adapter's own sentence.
    let machine = Machine::new("adapters-own-lost");
    machine.set("lose", "");
    let (w, adapter) = (machine.w(), claude());
    let failed = ensure(&w, &adapter, &mut |_| {}).expect_err("the program did not come");
    assert_eq!(failed.reason, Some(Reason::NoProgram), "{failed:?}");
    assert!(failed.words.starts_with("npm finished and the program of Claude Code did not come"), "{}", failed.words);
    assert!(!failed.printed.is_empty());
    assert!(!w.home.join("claude.current").exists() && leftovers(&w.home).is_empty(), "{:?}", leftovers(&w.home));
    assert!(w.home.read_dir().map(|dir| dir.flatten().all(|entry| !entry.file_name().to_string_lossy().starts_with("claude-"))).unwrap_or(true), "no folder was put in place");

    // A start says it at once and does not go on to `npx`, which would fetch the same package over the same line; the stamp holds the quiet moves back.
    let Ready::Stopped(stopped) = make_ready_in(&w, &line(), &mut |_, _| {}) else { panic!("the start ends here") };
    assert_eq!(stopped.reason, Reason::NoProgram);
    assert!(fs::read_to_string(w.home.join("claude.failed")).unwrap().contains("no-program"));

    // Where the person's own claude stands in its place the same install is whole: the program was never expected from npm.
    let own = Machine::new("adapters-own-lost-but-own");
    own.set("lose", "");
    own.give_claude("2.1.5 (Claude Code)");
    assert!(matches!(make_ready_in(&own.w(), &line(), &mut |_, _| {}), Ready::Direct(_)));
}

#[cfg(unix)]
#[test]
fn a_folder_that_was_fetched_small_is_made_whole_when_the_program_of_the_person_is_gone() {
    let machine = Machine::new("adapters-own-gone");
    machine.give_claude("2.1.5 (Claude Code)");
    let (w, adapter) = (machine.w(), claude());
    let folder = ensure(&w, &adapter, &mut |_| {}).unwrap();
    assert!(program_in(&w, &folder).is_none());
    assert!(matches!(start_in(&w, &line()), Start::Direct { .. }));

    // The person uninstalled Claude Code: the small folder cannot start the agent any more, and is not started from.
    machine.take_claude();
    assert!(!lean_wanted(&w, &adapter));
    assert!(!usable(&w, &adapter, &folder));
    assert!(matches!(start_in(&w, &line()), Start::AsGiven { why: None }), "the folder is no folder of an adapter that can run");
    assert_eq!(fetch_plan(&w, &line()), Some(FetchPlan { whole: true, mb: 197 }), "the card says it before the fetch: the whole, with its size");

    // The start makes it whole, in the same place, and the first Thread of the agent starts from it.
    let Ready::Direct(in_use) = make_ready_in(&w, &line(), &mut |_, _| {}) else { panic!("made whole") };
    assert_eq!(in_use.folder, folder);
    assert!(program_in(&w, &folder).is_some(), "the copy of the program is in the folder now");
    let installs = machine.installs();
    assert_eq!(installs.len(), 2, "{installs:?}");
    assert!(installs[0].contains("--omit=optional") && !installs[1].contains("--omit=optional"), "{installs:?}");
    assert_eq!(fetch_plan(&w, &line()), None, "nothing is fetched for a folder that runs");
}

#[cfg(unix)]
#[test]
fn the_card_is_told_what_is_fetched_and_how_big_before_it_is() {
    let own = Machine::new("adapters-own-plan-own");
    own.give_claude("2.1.5 (Claude Code)");
    assert_eq!(fetch_plan(&own.w(), &line()), Some(FetchPlan { whole: false, mb: 12 }));

    let none = Machine::new("adapters-own-plan-none");
    assert_eq!(fetch_plan(&none.w(), &line()), Some(FetchPlan { whole: true, mb: 197 }));
    // Where the direct start is off, or no npm stands beside the npx, nothing of Cursio's is fetched and no plan is made.
    let no_npm = Machine::new("adapters-own-plan-no-npm");
    fs::remove_file(no_npm.bin.join("npm")).unwrap();
    assert_eq!(fetch_plan(&no_npm.w(), &line()), None);
    // An adapter whose package brings no program of the agent's has nothing to say, and a command that is no adapter's has none.
    let pi = vendors::by_key("pi").and_then(|vendor| vendor.spec().default_acp_command).map(|command| command.split_whitespace().map(str::to_string).collect::<Vec<_>>());
    if let Some(pi) = pi {
        assert_eq!(fetch_plan(&none.w(), &pi), None, "pi's 0.8 MB are not a card");
    }
    assert_eq!(fetch_plan(&none.w(), &["omp".to_string(), "acp".to_string()]), None);

    // Codex: its relay runs the person's own program wherever Cursio is the program that runs, which a test is not; here the package is fetched whole.
    let codex: Vec<String> = "npx -y @agentclientprotocol/codex-acp".split_whitespace().map(str::to_string).collect();
    let plan = fetch_plan(&none.w(), &codex).expect("Codex fetches a package too");
    if std::env::var_os("CODEX_PATH").is_none() {
        assert!(plan.whole && plan.mb > 100, "{plan:?}");
    }
}

/// Codex's relay runs a `codex`, and a lean install leaves the adapter's own without its program (`Missing optional dependency @openai/codex-darwin-arm64`, a Thread that ends at
/// its first start): the install is lean only where the relay has a `codex` to run, one that the person's PATH has. A test binary is not Cursio's own file, which is where the
/// relay stands in the adapter's place, so the test says that it is (for its own thread).
#[cfg(unix)]
#[test]
fn codex_is_fetched_lean_only_where_a_codex_of_the_persons_is_there_for_the_relay_to_run() {
    // What the computer's own environment names is not what is looked at here (as for Claude Code's variable): where a run of the tests has one, there is nothing to tell.
    if ["CODEX_PATH", "CURSIO_CODEX"].iter().any(|name| std::env::var_os(name).is_some()) {
        return;
    }
    let _as_cursio = crate::codex_bridge::AsCursio::begin();
    let codex = known().into_iter().find(|adapter| adapter.name == "codex").expect("Codex is a known adapter");
    let card = card_of(&codex).expect("the card of Codex names its program");
    let line: Vec<String> = "npx -y @agentclientprotocol/codex-acp".split_whitespace().map(str::to_string).collect();

    // No `codex` in any place: the relay would run the adapter's own by its bare name, so the package comes whole, program and all.
    let none = Machine::new("adapters-own-codex-none");
    assert_eq!(own_of(&none.w(), &codex), Own::Nothing);
    assert!(!install_flags(&codex, lean_wanted(&none.w(), &codex)).contains(&"--omit=optional"), "the optional package that holds the program is fetched");
    assert_eq!(fetch_plan(&none.w(), &line), Some(FetchPlan { whole: true, mb: card.whole_mb + card.lean_mb }));

    // The person's own `codex` is in a folder of their PATH: the relay runs it, and the adapter's own program is left out.
    let own = Machine::new("adapters-own-codex-found");
    stage::executable(&own.bin.join("codex"), "#!/bin/sh\nexit 0\n");
    assert_eq!(own_of(&own.w(), &codex), Own::Relay);
    assert!(install_flags(&codex, lean_wanted(&own.w(), &codex)).contains(&"--omit=optional"), "the optional package is left out");
    assert_eq!(fetch_plan(&own.w(), &line), Some(FetchPlan { whole: false, mb: card.lean_mb }));
}

#[cfg(unix)]
#[test]
fn a_stop_ends_the_fetch_with_everything_npm_started_and_the_next_start_is_not_stopped() {
    let machine = Machine::new("adapters-own-stop");
    machine.set("stall", "30");
    let w = machine.w();
    let begun = Instant::now();
    let ready = make_ready_in(&w, &line(), &mut |_, waited| {
        if waited >= Duration::from_millis(300) {
            stop_fetch();
        }
    });
    assert!(begun.elapsed() < crate::testkit::slack_for(Duration::from_secs(10)), "the person's Stop is not waited for 30 seconds");
    let Ready::Stopped(stopped) = ready else { panic!("{ready:?}") };
    assert_eq!(stopped.reason, Reason::Stopped);
    assert_eq!(stopped.failed.reason, Some(Reason::Stopped));
    assert!(leftovers(&w.home).is_empty() && !w.home.join("claude.current").exists(), "what had begun to come is taken away: {:?}", leftovers(&w.home));
    assert!(fs::read_to_string(w.home.join("claude.failed")).unwrap().contains("stopped"), "the stamp holds the quiet moves back until the person asks again");

    // `Try again` takes the stamp away, and a start that comes after a Stop is a start of its own: nothing of the earlier Stop is in it.
    forget_failure(&w, &claude());
    fs::remove_file(machine.bin.join("stall")).unwrap();
    assert!(matches!(make_ready_in(&w, &line(), &mut |_, _| {}), Ready::Direct(_)));
}

#[cfg(unix)]
#[test]
fn a_stop_ends_the_wait_for_another_start_that_is_fetching_the_same_adapter_too() {
    let machine = Machine::new("adapters-own-stop-lock");
    let w = machine.w();
    fs::create_dir_all(&w.home).unwrap();
    // Another start holds the lock: this process's own number, so that it is not taken for a crashed one's.
    fs::write(w.home.join("claude.lock"), format!("{} {}", std::process::id(), unix_secs(SystemTime::now()))).unwrap();
    let ready = make_ready_in(&w, &line(), &mut |_, waited| {
        if waited >= Duration::from_millis(300) {
            stop_fetch();
        }
    });
    let Ready::Stopped(stopped) = ready else { panic!("{ready:?}") };
    assert_eq!(stopped.reason, Reason::Stopped, "the person does not wait a quarter of an hour for a start that is not theirs");
}

#[cfg(unix)]
#[test]
fn a_program_of_the_person_that_is_too_old_is_told_before_anything_is_fetched_and_run_once_for_a_file() {
    let machine = Machine::new("adapters-own-old");
    machine.give_claude("1.0.88 (Claude Code)");
    let w = machine.w();
    let Ready::Stopped(stopped) = make_ready_in(&w, &line(), &mut |_, _| {}) else { panic!("an old program is told") };
    assert_eq!(stopped.reason, Reason::OldProgram);
    assert_eq!(stopped.failed.reason, Some(Reason::OldProgram));
    assert!(stopped.failed.words.contains("1.0.88 (Claude Code)") && stopped.failed.words.contains("2.0.0"), "{}", stopped.failed.words);
    assert_eq!(stopped.failed.printed, vec!["claude --version says 1.0.88 (Claude Code)".to_string(), "the Thread needs 2.0.0 or newer".to_string()]);
    assert!(machine.installs().is_empty(), "a second copy of the adapter does not make the person's program newer, so nothing is fetched");
    assert!(!w.home.join("claude.failed").exists(), "it is no failure of an install: nothing waits for a half hour, the person updates and presses Try again");
    // The program is asked once for a file that has not changed.
    assert_eq!(machine.runs_of_claude(), 1);
    assert!(matches!(make_ready_in(&w, &line(), &mut |_, _| {}), Ready::Stopped(_)));
    assert_eq!(machine.runs_of_claude(), 1, "its size and time are what is looked at, so the second start does not run it again");

    // The person updates it (another file of another size): it is asked again, and the start goes on.
    machine.give_claude("2.1.331 (Claude Code)");
    assert!(matches!(make_ready_in(&w, &line(), &mut |_, _| {}), Ready::Direct(_)));
    assert_eq!(machine.runs_of_claude(), 2);
}

#[cfg(unix)]
#[test]
fn a_program_that_says_no_version_is_not_called_old_and_one_that_is_not_there_is_not_asked() {
    let machine = Machine::new("adapters-own-quiet");
    machine.give_claude("");
    let w = machine.w();
    assert!(too_old(&w, &claude()).is_none(), "a program that prints nothing of its version is no news");
    machine.give_claude("some build with no number");
    assert!(too_old(&w, &claude()).is_none());
    machine.take_claude();
    assert!(too_old(&w, &claude()).is_none() && machine.runs_of_claude() == 2, "no program, nothing run: the whole is what the card says");
    // Codex has no floor: its relay runs the person's own, whatever it is.
    let codex = known().into_iter().find(|adapter| adapter.name == "codex").unwrap();
    assert!(too_old(&w, &codex).is_none());
}

#[test]
fn the_package_of_the_program_is_the_scope_and_the_name_of_the_first_two_parts() {
    assert_eq!(platform_package("@anthropic-ai/claude-agent-sdk-darwin-arm64/claude"), Some("@anthropic-ai/claude-agent-sdk-darwin-arm64"));
    assert_eq!(platform_package("@openai/codex-darwin-arm64/vendor/aarch64-apple-darwin/bin/codex"), Some("@openai/codex-darwin-arm64"));
    assert_eq!(platform_package("plain-package/bin/x"), Some("plain-package"));
    assert_eq!(platform_package(""), None);
    assert_eq!(platform_package("@scope"), None);
}

#[cfg(unix)]
#[test]
fn a_folder_whose_package_says_nothing_of_a_program_is_never_said_to_lack_one() {
    // A stand-in adapter (and an old install) holds no package that names the program: it is whole as it is.
    let root = Scratch::new("adapters-own-nothing");
    root.create();
    let folder = "claude-0.113.0";
    let dir = root.join(folder).join("node_modules/@agentclientprotocol/claude-agent-acp");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("package.json"), r#"{"name":"@agentclientprotocol/claude-agent-acp","version":"0.113.0"}"#).unwrap();
    assert!(!program_is_missing(&root, folder, &claude(), "macos", "aarch64"));
    // The carrier that names the platform's package lacks the program when it is not there, and has it when it is.
    let sdk = root.join(folder).join("node_modules/@anthropic-ai/claude-agent-sdk");
    fs::create_dir_all(&sdk).unwrap();
    fs::write(sdk.join("package.json"), r#"{"name":"@anthropic-ai/claude-agent-sdk","optionalDependencies":{"@anthropic-ai/claude-agent-sdk-darwin-arm64":"1"}}"#).unwrap();
    assert!(program_is_missing(&root, folder, &claude(), "macos", "aarch64"));
    // A machine that the card names no program for is never said to lack one (the package may well come as it is).
    assert!(!program_is_missing(&root, folder, &claude(), "freebsd", "riscv64"));
    let platform = root.join(folder).join("node_modules/@anthropic-ai/claude-agent-sdk-darwin-arm64");
    fs::create_dir_all(&platform).unwrap();
    stage::executable(&platform.join("claude"), "#!/bin/sh\nexit 0\n");
    assert!(!program_is_missing(&root, folder, &claude(), "macos", "aarch64"));
}
