//! What a window does for an adapter before a Thread of its agent asks for it (`adapters::ahead`). No real npm and no real agent runs: a stand-in `claude` prints a version and writes a line
//! to a file each time it is run, so that a test counts how many times it was run and never how long anything took.

use super::*;
use crate::config::Config;
#[cfg(unix)]
use crate::adapters::pin_tests::Machine;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

fn adapter(name: &str) -> Adapter {
    known().into_iter().find(|adapter| adapter.name == name).unwrap_or_else(|| panic!("{name} goes through an adapter"))
}

#[cfg(unix)]
fn claude() -> Adapter {
    adapter("claude")
}

/// A computer whose one program is the person's own `claude` of this `version`: it prints the version and writes a line to `runs` beside it each time it is run.
#[cfg(unix)]
fn with_claude(scratch: &Scratch, version: &str) -> (Where, PathBuf) {
    let root = scratch.create().to_path_buf();
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    stage::executable(&bin.join("claude"), format!("#!/bin/sh\necho x >> \"$(dirname \"$0\")/runs\"\necho '{version}'\n"));
    (Where { home: root.join("adapters"), path: bin.clone().into_os_string() }, bin)
}

#[cfg(unix)]
fn runs(bin: &Path) -> usize {
    fs::read_to_string(bin.join("runs")).unwrap_or_default().lines().count()
}

#[cfg(unix)]
#[test]
fn the_persons_own_program_is_asked_its_version_by_the_window_and_a_thread_finds_the_answer_written() {
    let scratch = Scratch::new("ahead-own-version");
    let (w, bin) = with_claude(&scratch, "2.1.331 (Claude Code)");
    ask_own_versions(&w);
    assert_eq!(runs(&bin), 1, "the window asked the program once");
    // The check that a Thread makes before its adapter starts finds the answer in `claude.own` and runs nothing: its seconds were the window's.
    assert!(own::too_old(&w, &claude()).is_none());
    assert_eq!(runs(&bin), 1, "a Thread that starts after the window's look runs nothing");
    // A second window start, for a file that did not change, asks nothing either.
    ask_own_versions(&w);
    assert_eq!(runs(&bin), 1);
    // The agent is updated (another file of another size): the window's next look asks again, and the Thread after it does not.
    stage::executable(&bin.join("claude"), "#!/bin/sh\necho x >> \"$(dirname \"$0\")/runs\"\necho '2.1.332 (Claude Code, build 17)'\n");
    ask_own_versions(&w);
    assert_eq!(runs(&bin), 2);
    assert!(own::too_old(&w, &claude()).is_none());
    assert_eq!(runs(&bin), 2);
}

#[cfg(unix)]
#[test]
fn the_look_at_the_persons_programs_says_nothing_of_an_old_one_and_asks_none_that_is_not_there() {
    let scratch = Scratch::new("ahead-own-old");
    let (w, bin) = with_claude(&scratch, "1.0.88 (Claude Code)");
    ask_own_versions(&w);
    assert_eq!(runs(&bin), 1);
    // The Thread that needs it is the one that tells that it is too old, from the written answer.
    let told = own::too_old(&w, &claude()).expect("a program older than the card's floor is told by the Thread");
    assert_eq!(told.reason, Some(Reason::OldProgram));
    assert_eq!(runs(&bin), 1, "from what the window wrote");
    // A computer with no program of the agent: nothing is run and nothing is made.
    let empty = Scratch::new("ahead-own-none");
    let root = empty.create().to_path_buf();
    fs::create_dir_all(root.join("bin")).unwrap();
    let nobody = Where { home: root.join("adapters"), path: root.join("bin").into_os_string() };
    ask_own_versions(&nobody);
    assert!(!nobody.home.join("claude.own").exists());
}

// ---- the fetch that a window makes when an agent is put on ----------------------------------------------------------------------------

/// Waits for what another thread is to do, as long as it takes up to a generous bound that a slow computer is given more of: a test never asserts how long anything took.
#[cfg(unix)]
fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    while !done() {
        assert!(std::time::Instant::now() < until, "never came: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Whether the program with this number is still there.
#[cfg(unix)]
fn alive(pid: &str) -> bool {
    Command::new("kill").args(["-0", pid]).stderr(Stdio::null()).status().is_ok_and(|status| status.success())
}

#[cfg(unix)]
#[test]
fn putting_an_agent_on_fetches_its_adapter_once_and_the_first_thread_takes_the_copy() {
    let machine = Machine::new("ahead_once");
    let w = machine.w();
    let codex = adapter("codex");
    let folder = format!("codex-{}", codex.pin.clone().expect("the card pins its adapter"));
    assert_eq!(fetch_in(&w, &codex, &|_| true), Some(Outcome::Fetched(Looked::Installed(folder.clone()))), "{}", machine.log());
    assert_eq!(machine.asked("install"), 1);
    // The switch is flipped off and on, or Set up is pressed again: the adapter is in place, and nothing is fetched.
    assert_eq!(fetch_in(&w, &codex, &|_| true), Some(Outcome::InPlace));
    assert_eq!(machine.asked("install"), 1);
    // The first Thread of the agent takes the copy that is there (`ensure` is what a start asks) and fetches nothing.
    assert_eq!(ensure(&w, &codex, &mut |_| {}), Ok(folder));
    assert_eq!(machine.asked("install"), 1);
    assert_eq!(standing(&w.home, "codex"), None, "a fetch that went well leaves nothing to say");
}

#[cfg(unix)]
#[test]
fn an_ask_while_a_fetch_is_on_joins_it_and_begins_none() {
    let machine = Machine::new("ahead_joins");
    let w = machine.w();
    let codex = adapter("codex");
    let going = Claim::take(&w.home, "codex").expect("nothing is on yet");
    going.going();
    assert!(going_for(&w.home, "codex") && going_in(&w.home));
    assert_eq!(fetch_in(&w, &codex, &|_| true), None, "an ask joins the fetch that is on");
    assert_eq!(machine.log(), "", "and asks npm nothing");
    drop(going);
    assert!(!going_in(&w.home));
    assert!(matches!(fetch_in(&w, &codex, &|_| true), Some(Outcome::Fetched(_))));
    assert_eq!(machine.asked("install"), 1);
}

#[cfg(unix)]
#[test]
fn an_agent_that_is_not_on_this_computer_gets_no_adapter_from_a_window() {
    let machine = Machine::new("ahead_not_here");
    let w = machine.w();
    assert_eq!(fetch_in(&w, &adapter("codex"), &|_| false), Some(Outcome::NotHere));
    assert_eq!(machine.log(), "", "npm was not asked");
    assert!(!w.home.join("codex.current").exists());
    assert_eq!(standing(&w.home, "codex"), None);
}

#[cfg(unix)]
#[test]
fn a_fetch_that_failed_says_why_for_the_row_and_the_first_thread_still_tries_by_itself() {
    let machine = Machine::new("ahead_failed");
    let w = machine.w();
    let codex = adapter("codex");
    machine.set("fail", "npm error code ENOTFOUND\nnpm error network request failed");
    let Some(Outcome::Failed(failed)) = fetch_in(&w, &codex, &|_| true) else { panic!("the fetch fails with no network: {}", machine.log()) };
    assert_eq!(failed.reason, Some(Reason::Offline), "{failed:?}");
    assert_eq!(standing(&w.home, "codex"), Some(Standing::Failed(failed)), "the row has the cause");
    // The Thread that the person opens meanwhile does not take the window's failure for its own: it asks npm again.
    let asked = machine.asked("install");
    assert!(ensure(&w, &codex, &mut |_| {}).is_err());
    assert_eq!(machine.asked("install"), asked + 1, "the first Thread tries by itself");
    // The network is back: the person puts the agent on again at once (no wait after a failure stands before the person's own act), and the words are gone.
    machine.unset("fail");
    assert!(matches!(fetch_in(&w, &codex, &|_| true), Some(Outcome::Fetched(_))), "{}", machine.log());
    assert_eq!(standing(&w.home, "codex"), None);
}

#[cfg(unix)]
#[test]
fn what_a_thread_put_in_place_since_a_fetch_failed_is_not_told_as_missing() {
    let machine = Machine::new("ahead_mended");
    let w = machine.w();
    let codex = adapter("codex");
    machine.set("fail", "npm error code ENOTFOUND");
    assert!(matches!(fetch_in(&w, &codex, &|_| true), Some(Outcome::Failed(_))));
    assert!(matches!(standing(&w.home, "codex"), Some(Standing::Failed(_))));
    machine.unset("fail");
    ensure(&w, &codex, &mut |_| {}).expect("a Thread installs it");
    assert_eq!(standing(&w.home, "codex"), None, "the words of the failure give way to what is on the disk");
}

#[cfg(unix)]
#[test]
fn closing_the_window_ends_a_fetch_that_goes_on_and_npm_with_it() {
    let machine = Machine::new("ahead_end");
    let w = machine.w();
    let codex = adapter("codex");
    machine.set("hold", "");
    let fetch = {
        let (w, codex) = (w.clone(), codex.clone());
        std::thread::spawn(move || fetch_in(&w, &codex, &|_| true))
    };
    wait_for("npm is at its install", || machine.bin.join("pid").exists() && going_for(&w.home, "codex"));
    let pid = fs::read_to_string(machine.bin.join("pid")).unwrap().trim().to_string();
    assert!(alive(&pid), "npm runs");
    end_in(&w.home);
    assert_eq!(fetch.join().unwrap(), Some(Outcome::Ended));
    assert!(!alive(&pid), "npm is not left behind when the window is gone");
    assert_eq!(standing(&w.home, "codex"), None, "an end that the window asked for is nothing to say");
    assert!(!going_in(&w.home));
    // A window that is open again fetches it, and finds no lock and no half copy of the one that was ended.
    machine.unset("hold");
    assert!(matches!(fetch_in(&w, &codex, &|_| true), Some(Outcome::Fetched(_))), "{}", machine.log());
}

#[cfg(unix)]
#[test]
fn the_fetch_of_a_launch_is_on_the_row_while_it_goes_and_says_why_where_it_fails() {
    let machine = Machine::new("ahead_launch");
    let w = machine.w();
    machine.set("fail", "npm error code EAI_AGAIN\nnpm error network request failed");
    let only_codex = |adapter: &Adapter| adapter.name == "codex";
    let put = put_ahead(&w, &only_codex);
    assert_eq!(put.len(), 1, "only the agent that is on and here is fetched: {put:?}");
    assert_eq!(put[0].0, "codex");
    let Err(failed) = &put[0].1 else { panic!("no network: {put:?}") };
    assert_eq!(standing(&w.home, "codex"), Some(Standing::Failed(failed.clone())));
    assert_eq!(machine.asked("install"), 1);
}

#[test]
fn a_first_launch_asks_for_no_adapter_and_every_later_start_asks_for_the_agents_that_are_on() {
    let config = Config::default();
    let on = on_in(&config);
    assert!(!on.is_empty(), "a person who said nothing has agents on, so that there is something to hold back");
    assert_eq!(startup_set(&config, false), None, "nothing is fetched, or tidied, before the welcome was read");
    assert_eq!(startup_set(&config, true), Some(on), "a later start warms up the same agents as before");
    let hidden = Config::parse("[agent_menu]\nhidden = [\"claude-code\"]\n").unwrap();
    assert_eq!(startup_set(&hidden, true), Some(on_in(&hidden)), "what the person turned off stays off");
}

#[test]
fn an_agent_is_on_unless_the_person_hid_it_or_opens_it_in_its_own_screen() {
    let on = |config: &Config| on_in(config);
    let usual = on(&Config::default());
    assert!(usual.contains(&"claude") && usual.contains(&"codex"), "a person who said nothing has them on: {usual:?}");
    let hidden = on(&Config::parse("[agent_menu]\nhidden = [\"claude-code\"]\n").unwrap());
    assert!(!hidden.contains(&"claude") && hidden.contains(&"codex"), "{hidden:?}");
    let own_screen = on(&Config::parse("own_screen_agents = [\"Codex\"]\n").unwrap());
    assert!(!own_screen.contains(&"codex") && own_screen.contains(&"claude"), "{own_screen:?}");
}
