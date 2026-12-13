//! The person's own program in the place of the copy that an adapter fetches, the words of a fetch that is about to begin, and the Stop of one that has
//! (`pack_adapter_first_start_offline_1203`, the owner's A1223d: the first Thread of Claude Code began to download the SDK, there was no network, and it ended in an error).
//!
//! The adapters of Claude Code and Codex bring the program of the agent as an optional package of their own dependencies (about 174 MB and 160 MB of download, 380 and
//! 400 MB on disk), and run it when nothing else is named. A person who has the agent has that program already, and Cursio already points the adapter at it where it can
//! (`acp::cli::own_program_env` for Claude Code's `CLAUDE_CODE_EXECUTABLE`, the relay of `codex_bridge` for Codex), so the copy that was fetched was never run. Here:
//!   - `lean_wanted`: whether the install leaves the optional packages out (`npm install --omit=optional`), which is the case wherever the way to the person's program is open
//!     (`npm_spec::Reach`: for Codex only where a `codex` is named or found, for the relay has none to run otherwise); the first Thread then fetches the adapter and its libraries
//!     (12 MB for Claude Code, 3 MB for Codex) and not the program;
//!   - `program_is_missing`: npm treats a package that fails to arrive as optional and goes on without it, so an install whose line dropped after the small part "succeeds" and the
//!     first Thread dies later with the adapter's own sentence (`Claude native binary not found for darwin-arm64`); a whole install is looked at for its program before it is put in
//!     place, and the one that lacks it is told as `Reason::NoProgram`;
//!   - `too_old`: the person's own `claude --version`, run once for each file, against the card's floor (`OwnProgram::oldest`);
//!   - `fetch_plan`: what a start is about to fetch, how big and whether it is the agent's own program, so that the card of the Thread says it BEFORE the fetch;
//!   - `stop_fetch`: the person's Stop on that card (the window writes a `cancel` frame to the pane and `cursio acp` reads it while it waits for npm).
//! Nothing here reads a token or a credential file of any agent, names a service of a vendor, or runs the adapter's copy: the one program that is run is the person's own, with
//! `--version`, as the person would (AGENTS rule 21).

use super::*;
use crate::vendors::npm_spec::{self, OwnProgram, Reach};

// ---------------------------------------------------------------------------------------------------------------------------------
// The person's Stop.

#[cfg(not(test))]
static STOP_ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    /// The Stop of a test's own thread: a test that presses it never ends the fetch of another test that runs beside it.
    static STOP_IN_TEST: Cell<bool> = const { Cell::new(false) };
}

/// The person pressed Stop on the card that says an adapter is being fetched: the wait for npm ends and npm is ended with everything it started, at the next look (a fortieth of a
/// second). Asked from the thread that reads what the window writes to `cursio acp`, while the thread that waits for npm goes on.
#[cfg(not(test))]
pub fn stop_fetch() {
    STOP_ASKED.store(true, Ordering::SeqCst);
}

#[cfg(test)]
pub fn stop_fetch() {
    STOP_IN_TEST.with(|stop| stop.set(true));
}

thread_local! {
    /// The end that a window asks of the fetch that runs on this thread (`ahead`): its wait for npm ends as a Stop ends it, when the window goes.
    static ENDED_BY: std::cell::RefCell<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>> = const { std::cell::RefCell::new(None) };
}

/// This thread's fetch is ended when `flag` is set (`ahead::end_all`), and no longer when it is none.
pub(super) fn end_when(flag: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>) {
    ENDED_BY.with(|slot| *slot.borrow_mut() = flag);
}

fn ended_by_the_window() -> bool {
    ENDED_BY.with(|slot| slot.borrow().as_ref().is_some_and(|flag| flag.load(Ordering::SeqCst)))
}

/// Whether a Stop has been asked for since the start began, or the window that this fetch is for was closed.
#[cfg(not(test))]
pub(super) fn stop_wanted() -> bool {
    STOP_ASKED.load(Ordering::SeqCst) || ended_by_the_window()
}

#[cfg(test)]
pub(super) fn stop_wanted() -> bool {
    STOP_IN_TEST.with(Cell::get) || ended_by_the_window()
}

/// A Stop that was asked for a start that is over is no Stop of the next one: each start forgets it as it begins.
#[cfg(not(test))]
pub(super) fn forget_stop() {
    STOP_ASKED.store(false, Ordering::SeqCst);
}

#[cfg(test)]
pub(super) fn forget_stop() {
    STOP_IN_TEST.with(|stop| stop.set(false));
}

/// Whether a start is making the adapter ready right now (`starting`): only then is a `cancel` frame of the window the person's Stop of the fetch, and not the Stop of a turn.
static MAKING_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether `cursio acp` is waiting for an adapter to be made ready, where the window's Stop is for that wait (`acp::cli::lines_in` asks).
pub fn is_fetching() -> bool {
    MAKING_READY.load(Ordering::SeqCst)
}

/// What a start holds while it makes the adapter ready: a Stop that was asked before is forgotten, and a Stop that comes is for this wait until the hold is dropped.
pub(super) struct Starting;

pub(super) fn starting() -> Starting {
    forget_stop();
    MAKING_READY.store(true, Ordering::SeqCst);
    Starting
}

impl Drop for Starting {
    fn drop(&mut self) {
        MAKING_READY.store(false, Ordering::SeqCst);
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The person's own program.

/// What the card says of the person's program for this adapter, none for an adapter whose package brings no program of the agent's (pi).
pub(crate) fn card_of(adapter: &Adapter) -> Option<&'static OwnProgram> {
    vendors::by_key(adapter.name)?.spec().acp_quirks.own_program()
}

/// Where the person's own program is looked for. In a test only the places of the `Where` count, so that a test never finds (nor runs) an agent that the Mac under it has;
/// everywhere else the places that every other start of an agent looks in too (`agents::search_dirs`), which is where `acp::cli::own_program_env` finds the program that it names.
pub(super) fn own_dirs(w: &Where) -> Vec<PathBuf> {
    #[allow(unused_mut)]
    let mut dirs = crate::agents::path_dirs(&w.path);
    #[cfg(not(test))]
    for dir in crate::agents::search_dirs() {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// Whether the adapter can start `path` itself: it hands the program to Node, which starts it with no shell, and Windows refuses a script that way (`.cmd`, `.bat`, `.ps1`: an npm
/// install of Claude Code leaves `claude.cmd`). The rule of `acp::cli::spawns_without_shell`, which names the program that the adapter is given.
pub(super) fn runs_without_shell(path: &Path) -> bool {
    !path.extension().is_some_and(|ending| ["cmd", "bat", "ps1"].into_iter().any(|script| ending.eq_ignore_ascii_case(script)))
}

/// What stands in the place of the copy of the agent's program that the adapter would fetch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Own {
    /// The person's own program, which the adapter is told to run (`OwnProgram::reach` is a variable): the file, found as `agent start` finds it, or the one that the person's own
    /// environment names.
    Found(PathBuf),
    /// Cursio's relay runs the person's program in the adapter's place (`Reach::Relay`).
    Relay,
    /// Nothing: the adapter would run its own copy, which the package brings.
    Nothing,
}

/// What stands in the place of the adapter's own program on this computer.
pub(crate) fn own_of(w: &Where, adapter: &Adapter) -> Own {
    let Some(card) = card_of(adapter) else { return Own::Nothing };
    match card.reach {
        // The relay runs the person's `codex`: where there is none to run (none named, none found) it stands in for nothing, and the package that carries the program comes whole.
        Reach::Relay => {
            if crate::codex_bridge::adapter_runs_another_codex(&own_dirs(w)) {
                Own::Relay
            } else {
                Own::Nothing
            }
        }
        Reach::Variable(name) => {
            // What the person named in their own environment is theirs, as it is (an empty one too: `acp::cli::own_program_env` leaves it alone). A test is never given the
            // environment of the computer that runs it: whatever it sets is the stand-ins' of the test and not the person's.
            #[cfg(not(test))]
            if let Some(named) = std::env::var_os(name) {
                return Own::Found(PathBuf::from(named));
            }
            #[cfg(test)]
            let _ = name;
            let Some(spec) = vendors::by_key(adapter.name).map(|vendor| vendor.spec()) else { return Own::Nothing };
            match crate::agents::find(spec.tui_binary, &own_dirs(w)).filter(|program| runs_without_shell(program)) {
                Some(program) => Own::Found(program),
                None => Own::Nothing,
            }
        }
    }
}

/// Whether the install leaves the adapter's own copy of the agent's program out, because the person's is used.
pub(crate) fn lean_wanted(w: &Where, adapter: &Adapter) -> bool {
    own_of(w, adapter) != Own::Nothing
}

/// The flags of `npm install` that this adapter's install adds to the line of every install: the optional packages are left out where the person's own program is used, and a
/// package that the card pins is taken from the cache of npm where it is there (an exact version is never stale, so a second try on a computer that has begun to lose the network
/// does not ask the registry about 114 packages again).
pub(super) fn install_flags(adapter: &Adapter, lean: bool) -> Vec<&'static str> {
    let mut flags = Vec::new();
    if lean {
        flags.push("--omit=optional");
    }
    if adapter.pin.is_some() {
        flags.push("--prefer-offline");
    }
    flags
}

/// The package that holds the program of `relative` (what the card's `native_program` names under `node_modules`): its scope and its name.
pub(super) fn platform_package(relative: &str) -> Option<&str> {
    let mut parts = relative.split('/');
    let first = parts.next().filter(|part| !part.is_empty())?;
    if first.starts_with('@') {
        let name = parts.next().filter(|part| !part.is_empty())?;
        Some(&relative[..first.len() + 1 + name.len()])
    } else {
        Some(first)
    }
}

/// Whether the install in `folder` lacks the program that its package says it should have come with: the package that carries it (`OwnProgram::carrier`) names the platform's
/// package among its optional dependencies, and the program is not there. npm leaves out an optional package that failed to arrive and says nothing, so an install that lost the line
/// after the small part is whole to look at and cannot run the agent. A folder whose carrier says nothing of the program (a stand-in, an adapter that brings none) is never said to lack it.
pub(crate) fn program_is_missing(home: &Path, folder: &str, adapter: &Adapter, os: &str, arch: &str) -> bool {
    let Some(card) = card_of(adapter) else { return false };
    let Some(relative) = vendors::by_key(adapter.name).and_then(|vendor| vendor.spec().acp_quirks.native_program(os, arch)) else { return false };
    let Some(platform) = platform_package(relative) else { return false };
    let Some(json) = package_json(&home.join(folder), card.carrier) else { return false };
    let listed = json.get("optionalDependencies").and_then(|optional| optional.get(platform)).is_some();
    listed && native_program_in(home, folder, adapter, os, arch).is_none()
}

/// Whether the folder `folder` can start the agent here: it has the program that its package says it came with, or the person's own stands in its place.
pub(crate) fn usable(w: &Where, adapter: &Adapter, folder: &str) -> bool {
    !program_is_missing(&w.home, folder, adapter, std::env::consts::OS, std::env::consts::ARCH) || lean_wanted(w, adapter)
}

// ---------------------------------------------------------------------------------------------------------------------------------
// How old the person's program is.

/// How long `--version` of the person's program may take before it is given up on: it runs in a moment, and a Mac that looks at a program for the first time costs it seconds.
const VERSION_WITHIN: Duration = Duration::from_secs(20);

/// What the person's own program printed for `--version`, the first line of it, cut short: asked once for each file (its size and its time are the key, kept in `NAME.own`), so
/// that a start does not run the program again for a file that has not changed. None where the program cannot be run, took too long, or printed nothing.
pub(crate) fn version_of_own(w: &Where, adapter: &Adapter, program: &Path) -> Option<String> {
    let meta = fs::metadata(program).ok()?;
    let stamp = format!("{} {}", meta.len(), meta.modified().ok().map_or(0, unix_secs));
    let here = program.to_string_lossy();
    if let Ok(text) = fs::read_to_string(pointer(&w.home, adapter.name, "own")) {
        let mut lines = text.lines();
        if lines.next() == Some(here.as_ref()) && lines.next() == Some(stamp.as_str()) {
            return lines.next().map(str::to_string).filter(|version| !version.is_empty());
        }
    }
    let printed = run_version(&w.home, program)?;
    let _ = fs::create_dir_all(&w.home);
    let _ = write_pointer(&w.home, adapter.name, "own", &format!("{here}\n{stamp}\n{printed}"));
    Some(printed)
}

/// Runs `program --version` in a group of its own and gives its first line: the words are read from a file of this install's folder as soon as a whole line is there (a program that
/// prints its version and then waits for something is not waited for), and the program is ended with all it started when it is done or when `VERSION_WITHIN` is out.
fn run_version(home: &Path, program: &Path) -> Option<String> {
    let file = home.join(format!(".own-version-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::create_dir_all(home);
    let first_line = |file: &Path, whole: bool| -> Option<String> {
        let text = fs::read_to_string(file).ok()?;
        // Before the program has ended only a line that has its end counts: the rest of one may still be on its way.
        let lines: Vec<&str> = if whole { text.lines().collect() } else { text.split_inclusive('\n').filter(|line| line.ends_with('\n')).collect() };
        let line = lines.iter().map(|line| line.trim()).find(|line| !line.is_empty())?;
        Some(crate::graphemes::head(line, 60).to_string())
    };
    let result = (|| {
        let mut command = crate::os_exec::command(program);
        command.arg("--version").stdin(Stdio::null()).stdout(Stdio::from(fs::File::create(&file).ok()?)).stderr(Stdio::null());
        let mut child = crate::os_process::own_group(&mut command).spawn().ok()?;
        let begun = Instant::now();
        let mut printed = None;
        let ended = loop {
            match child.try_wait() {
                Ok(Some(_)) => break true,
                Ok(None) => {
                    printed = first_line(&file, false);
                    if printed.is_some() || begun.elapsed() > VERSION_WITHIN {
                        break false;
                    }
                }
                Err(_) => break false,
            }
            std::thread::sleep(Duration::from_millis(LOOK_EVERY_MS));
        };
        if !ended {
            let _ = crate::os_process::kill_hard_group(child.id() as crate::os_process::Pid);
            #[cfg(windows)]
            let _ = child.kill();
            let _ = child.wait();
        }
        printed.or_else(|| first_line(&file, true))
    })();
    let _ = fs::remove_file(&file);
    result
}

/// The failure of a start whose person's own program is older than the card's floor: the Thread says it in plain words and offers the agent's own way to update it
/// (`Reason::OldProgram`). None where the card names no floor, no program of the person's is used, the program says no version, or its version is not older. Never fetches anything:
/// the copy that the adapter would bring is no way round a program that the person has and has not updated.
pub(crate) fn too_old(w: &Where, adapter: &Adapter) -> Option<Failed> {
    let card = card_of(adapter)?;
    let floor = card.oldest?;
    let Own::Found(program) = own_of(w, adapter) else { return None };
    let printed = version_of_own(w, adapter, &program)?;
    if !npm_spec::is_older(&printed, floor) {
        return None;
    }
    let binary = vendors::by_key(adapter.name).map_or("the agent", |vendor| vendor.spec().tui_binary);
    Some(Failed {
        reason: Some(Reason::OldProgram),
        printed: vec![format!("{binary} --version says {printed}"), format!("the Thread needs {floor} or newer")],
        ..Failed::said(format!("{} on this computer is {printed}, older than the {floor} that its Thread needs", adapter.display))
    })
}

// ---------------------------------------------------------------------------------------------------------------------------------
// What a start is about to fetch.

/// What a start is about to fetch, said before it is (the card of a first Thread, `chat_ui::start_card`): about how many megabytes, and whether the agent's own program is among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FetchPlan {
    /// The agent's own program is fetched too (nothing of the person's stands in its place): the size is the whole package. Not set where the person's own program is used.
    pub whole: bool,
    /// About how many megabytes come over the line.
    pub mb: u32,
}

/// What the start of `command` fetches, when it fetches: none where the adapter is on this computer and can start the agent, where the direct start is off or `npx` is not here
/// (the line that was given runs and says what it says), where a folder that did not start is not put in again, and for an adapter that the card says nothing of (pi's 0.8 MB).
pub fn fetch_plan(w: &Where, command: &[String]) -> Option<FetchPlan> {
    let (adapter, _) = adapter_for(command)?;
    let card = card_of(&adapter)?;
    if off() || tools_in(&w.path).is_err() || read_folder(&w.home, adapter.name, "skip").is_some() {
        return None;
    }
    if let Start::Direct { in_use, .. } = start_in(w, command)
        && usable(w, &adapter, &in_use.folder)
    {
        return None;
    }
    let lean = lean_wanted(w, &adapter);
    Some(FetchPlan { whole: !lean, mb: if lean { card.lean_mb } else { card.whole_mb + card.lean_mb } })
}

/// What a start that `npx` fetches brings over the line (`Prepared::by_npx`: the engine's `fetching_tick` says it): the whole package of the card, for `npx` leaves nothing out, and the
/// agent's own program is among it unless the person's own stands in its place. None for a command that no card knows (the card of the Thread then says no size).
pub fn npx_fetch_plan(w: &Where, command: &[String]) -> Option<FetchPlan> {
    let (adapter, _) = adapter_for(command)?;
    let card = card_of(&adapter)?;
    Some(FetchPlan { whole: own_of(w, &adapter) == Own::Nothing, mb: card.whole_mb + card.lean_mb })
}

/// Whether `npx` has the package that `command` asks it for already, at the exact version that is named: `npx` keeps what it fetched under `_npx` in npm's cache
/// (`_npx/HASH/node_modules/PACKAGE`) and starts a line that names a version from there, without asking the network. A start of such a line that is slow waits for Node and for the agent and
/// not for a download, so no card says that something is fetched, once, where it goes on at every start of the Thread (a computer whose line runs through `npx` for good: the adapter that was
/// not put on it, or was taken off it after two ends). False for a line that names no exact version (it asks the registry which is the newest), where the cache is not found, and for a package that is
/// not in it: those are told as a fetch.
pub fn npx_has_it(command: &[String]) -> bool {
    npm_cache_dir().is_some_and(|cache| npx_has_in(&cache, command))
}

/// `npx_has_it` for the npm cache `cache`.
pub(crate) fn npx_has_in(cache: &Path, command: &[String]) -> bool {
    let Some((spec, _)) = launcher(command) else { return false };
    let (package, Some(version)) = npm_spec::split(&spec) else { return false };
    if !version.starts_with(|first: char| first.is_ascii_digit()) {
        return false;
    }
    let Ok(folders) = fs::read_dir(cache.join("_npx")) else { return false };
    folders.flatten().any(|folder| {
        package_json(&folder.path(), package).as_ref().and_then(|json| json.get("version")).and_then(|found| found.as_str()) == Some(version)
    })
}

/// Where npm keeps its cache on this computer: the place that the person's own settings name (`npm_config_cache`), else `.npm` in the home folder, and `npm-cache` in the local application
/// data on Windows. A test never looks into the cache of the computer that runs it.
fn npm_cache_dir() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    if let Some(named) = ["npm_config_cache", "NPM_CONFIG_CACHE"].into_iter().find_map(std::env::var_os).filter(|dir| !dir.is_empty()) {
        return Some(PathBuf::from(named));
    }
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA").filter(|dir| !dir.is_empty()).map(|dir| PathBuf::from(dir).join("npm-cache"));
    }
    Some(crate::os_paths::home_dir().join(".npm"))
}
