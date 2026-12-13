//! What a pinned adapter does (fix153 t1): the card names `npx -y PACKAGE@VERSION`, the version that was tried with the real agent, so that
//! version is what is installed and the registry is never asked which one is the newest. The stand-in `npm` here logs what it was asked, and its
//! `latest` is a number that no card pins, so a version that is taken from it is seen at once.

use super::*;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// A stand-in `npm`: `view` says `latest`, `install --prefix DIR PACKAGE@VERSION` writes the package where a real install does, and every call is
/// one line of `log`. The words in a file `fail` make an install end with them, as npm does when the registry cannot be reached, a file `hold` keeps an
/// install waiting for as long as it is there (its process number is in `pid`), and `path` keeps the `PATH` that the last call ran with.
#[cfg(unix)]
const NPM: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$@" >> "$here/log"
echo "$PATH" > "$here/path"
case "$1" in
  view) cat "$here/latest"; exit 0 ;;
  install)
    echo $$ > "$here/pid"
    while [ -f "$here/hold" ]; do sleep 0.05; done
    if [ -f "$here/fail" ]; then cat "$here/fail" >&2; exit 1; fi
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
    printf '{"name":"%s","version":"%s","bin":{"%s":"dist/index.js"}}' "$pkg" "$ver" "$short" > "$dir/package.json"
    echo "// stand-in $ver" > "$dir/dist/index.js"
    exit 0 ;;
esac
exit 3
"#;

/// The newest version on the stand-in's registry: no card pins it.
const NEWEST: &str = "9.9.9";

pub(super) struct Machine {
    pub(super) root: Scratch,
    pub(super) bin: PathBuf,
}

impl Machine {
    #[cfg(unix)]
    pub(super) fn new(name: &str) -> Machine {
        let root = Scratch::new(name);
        root.create();
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        stage::executable(&bin.join("npx"), "#!/bin/sh\nexit 0\n");
        stage::executable(&bin.join("node"), "#!/bin/sh\nexit 0\n");
        stage::executable(&bin.join("npm"), NPM);
        fs::write(bin.join("latest"), NEWEST).unwrap();
        Machine { root, bin }
    }

    /// The same on a Windows: `npx` and `node` are batch files that end well, and `npm` is the batch file that a real one is, handing what it is given to the program that stands for it beside it
    /// (the one of `adapters::tests`, which says the `PATH` of its last call in `path` too).
    #[cfg(windows)]
    pub(super) fn new(name: &str) -> Machine {
        use crate::testkit::stage_windows::{batch, built};
        let root = Scratch::new(name);
        root.create();
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        batch(&bin, "npx", "exit /b 0");
        batch(&bin, "node", "exit /b 0");
        built(&bin, "npm-stand-in.exe", "adapters-npm", super::tests::NPM_SOURCE).expect("a compiler to build the stand-in npm with");
        batch(&bin, "npm", "\"%~dp0npm-stand-in.exe\" %*\nexit /b %errorlevel%");
        fs::write(bin.join("latest"), NEWEST).unwrap();
        Machine { root, bin }
    }

    pub(super) fn w(&self) -> Where {
        Where { home: self.root.join("adapters"), path: self.bin.clone().into() }
    }

    pub(super) fn log(&self) -> String {
        fs::read_to_string(self.bin.join("log")).unwrap_or_default()
    }

    /// How many calls of `npm VERB` the stand-in has had.
    pub(super) fn asked(&self, verb: &str) -> usize {
        self.log().lines().filter(|line| line.split_whitespace().next() == Some(verb)).count()
    }

    /// Puts words in a file of the stand-in's folder (`fail`: the install ends with them).
    pub(super) fn set(&self, file: &str, text: &str) {
        fs::write(self.bin.join(file), text).unwrap();
    }

    pub(super) fn unset(&self, file: &str) {
        let _ = fs::remove_file(self.bin.join(file));
    }
}

fn nothing() -> impl FnMut(Duration) {
    |_| {}
}

/// The adapter as its card has it.
fn pinned(name: &str) -> Adapter {
    known().into_iter().find(|adapter| adapter.name == name).unwrap()
}

fn pin_of(adapter: &Adapter) -> String {
    adapter.pin.clone().unwrap_or_else(|| panic!("the card of {} pins its adapter", adapter.name))
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn what_npm_is_asked_to_install_is_the_package_at_the_pin_and_the_newest_where_a_line_names_none() {
    let codex = pinned("codex");
    assert_eq!(codex.spec(), format!("@agentclientprotocol/codex-acp@{}", pin_of(&codex)));
    let unpinned = Adapter { pin: None, ..codex };
    assert_eq!(unpinned.spec(), "@agentclientprotocol/codex-acp@latest");
}

#[test]
fn a_pinned_adapter_is_installed_at_its_pin_and_the_registry_is_never_asked_which_is_the_newest() {
    let machine = Machine::new("adapters_pin_install");
    let w = machine.w();
    for name in ["claude", "codex", "pi"] {
        let card = pinned(name);
        let pin = pin_of(&card);
        assert_eq!(ensure(&w, &card, &mut nothing()), Ok(format!("{name}-{pin}")), "{name}");
        assert!(machine.log().contains(&format!("{}@{pin}", card.package)), "{name}: {}", machine.log());
        // The daily look has nothing to look for: the folder that is current is the pin.
        assert_eq!(update(&w, &card, SystemTime::now(), true, &mut nothing()), Ok(Looked::UpToDate), "{name}");
    }
    assert_eq!(machine.asked("view"), 0, "no card pins a version that needs the registry to say which is the newest: {}", machine.log());
    assert_eq!(machine.asked("install"), 3, "one install for each adapter and none for a look: {}", machine.log());
    assert!(!machine.log().contains(NEWEST), "the newest version was never taken: {}", machine.log());
}

#[test]
fn a_computer_that_has_another_version_gets_the_pin_beside_it_and_takes_it_on_the_next_start() {
    // Both an older version (what the install of an earlier Cursio put there) and a newer one (what its daily look took).
    for (name, had) in [("adapters_pin_older", "1.0.0"), ("adapters_pin_newer", NEWEST)] {
        let machine = Machine::new(name);
        let w = machine.w();
        let codex = pinned("codex");
        let pin = pin_of(&codex);
        let line = words("npx -y @agentclientprotocol/codex-acp");
        // What an earlier Cursio did: it asked for the newest and the folder is named for what it got.
        fs::write(machine.bin.join("latest"), had).unwrap();
        let earlier = Adapter { pin: None, ..codex.clone() };
        assert_eq!(ensure(&w, &earlier, &mut nothing()), Ok(format!("codex-{had}")));
        let views = machine.asked("view");
        // The look puts the pinned one beside it, and asks the registry nothing. MENDED to the new fact (the owner's A741): this call, and the one under
        // "the look of the next day", said `force`, the way past the day's gate that held a pinned move back; a start of a window or of a Thread does not
        // say it. A pinned adapter has no newest to look for, so no day's gate stands before its move (only a try that failed lately is waited out,
        // `a_pinned_move_that_failed_...`), and what a start does is what is pinned here: `false`.
        assert_eq!(update(&w, &codex, SystemTime::now(), false, &mut nothing()), Ok(Looked::Installed(format!("codex-{pin}"))), "{had}");
        assert_eq!(machine.asked("view"), views, "{had}: {}", machine.log());
        assert_eq!(fs::read_to_string(w.home.join("codex.current")).unwrap().trim(), format!("codex-{had}"), "the old one is what is written until the pinned one has answered");
        assert_eq!(fs::read_to_string(w.home.join("codex.next")).unwrap().trim(), format!("codex-{pin}"));
        // The next start tries it, and it is the one that starts when it answers.
        match start_in(&w, &line) {
            Start::Direct { in_use, .. } => assert_eq!((in_use.folder.as_str(), in_use.trial), (format!("codex-{pin}").as_str(), true), "{had}"),
            other => panic!("{other:?}"),
        }
        // The look of the next day finds the pin where it belongs and installs nothing (MENDED with the call above: a start, not a forced look; the
        // answer is that the pin is in place, where the old gate said that the day was not over).
        let installs = machine.asked("install");
        assert_eq!(update(&w, &codex, SystemTime::now(), false, &mut nothing()), Ok(Looked::UpToDate), "{had}");
        assert_eq!(machine.asked("install"), installs, "{had}");
    }
}

#[test]
fn a_pinned_adapter_that_did_not_start_is_not_installed_again_and_a_newer_version_does_not_replace_it() {
    let machine = Machine::new("adapters_pin_skip");
    let w = machine.w();
    let codex = pinned("codex");
    let pin = pin_of(&codex);
    ensure(&w, &codex, &mut nothing()).unwrap();
    // The pinned folder ended before it answered, twice: it is not used again, and the look does not put it there again behind a person's back. MENDED to the new fact (b4836): the first end of
    // the one folder that was proven keeps it (`adapters::gone_tests`), so the pin said that one end took it away and now it is the second.
    distrust(&w, &codex, &format!("codex-{pin}"));
    distrust(&w, &codex, &format!("codex-{pin}"));
    let installs = machine.asked("install");
    assert_eq!(update(&w, &codex, SystemTime::now(), true, &mut nothing()), Ok(Looked::UpToDate));
    assert_eq!(machine.asked("install"), installs, "{}", machine.log());
    assert_eq!(machine.asked("view"), 0, "{}", machine.log());
    assert!(!w.home.join(format!("codex-{pin}")).exists());
}

#[test]
fn the_listing_says_the_pin_of_each_adapter_in_its_table_and_in_its_data() {
    let machine = Machine::new("adapters_pin_listing");
    let w = machine.w();
    let codex = pinned("codex");
    ensure(&w, &codex, &mut nothing()).unwrap();
    let listed = rows(&w);
    for row in &listed {
        let card = pinned(row.name);
        assert_eq!(row.pinned, card.pin, "{}", row.name);
    }
    let text = table(&listed, SystemTime::now());
    for name in ["claude", "codex", "pi"] {
        let pin = pin_of(&pinned(name));
        let line = text.lines().find(|line| line.starts_with(name)).unwrap_or_else(|| panic!("{name} in:\n{text}"));
        assert!(line.contains(&format!("pinned at {pin}, a newer one is not looked for")), "{text}");
    }
    let json = serde_json::to_value(&listed).unwrap();
    let row = json.as_array().unwrap().iter().find(|row| row["name"] == "codex").unwrap();
    assert_eq!(row["pinned"], pin_of(&codex), "a script reads the pin by its name");
}

// ---- a pinned adapter is moved as the window starts, with no Thread needed (the owner's A741) ---------------------------------------------------
// The Codex row of the Agents page said `The adapter is 2.3.0, this Cursio uses 2.6.0` and waited: the move came only after a Thread of that agent had started
// and proved its adapter AND the day of a look for the newest had gone by, though a pinned adapter asks no registry and has no newest to look for.

/// A computer that has an adapter of another version, as an earlier Cursio left it: that folder is the one that starts, and the card's pin is not on it.
fn with_an_earlier_one(machine: &Machine, had: &str) -> (Where, Adapter) {
    let (w, codex) = (machine.w(), pinned("codex"));
    fs::write(machine.bin.join("latest"), had).unwrap();
    assert_eq!(ensure(&w, &Adapter { pin: None, ..codex.clone() }, &mut nothing()), Ok(format!("codex-{had}")));
    (w, codex)
}

/// The names of the agents that a window would put on the computer ahead, when the person has this one.
fn wanted(w: &Where, has: &'static str) -> Vec<&'static str> {
    wanted_ahead(w, &|adapter| adapter.name == has).into_iter().map(|adapter| adapter.name).collect()
}

#[test]
fn an_agent_the_person_has_whose_adapter_is_not_the_pin_is_wanted_ahead_and_is_not_wanted_again_once_the_pin_is_in_place() {
    let machine = Machine::new("adapters_pin_ahead");
    let (w, codex) = with_an_earlier_one(&machine, "1.0.0");
    let pin = pin_of(&codex);
    assert_eq!(wanted(&w, "codex"), ["codex"], "another version starts and the person has the agent: the window moves it as it starts, whatever a Thread has done");
    assert!(wanted_ahead(&w, &|_| false).is_empty(), "an agent that the person never had is not touched behind their back");
    // The move made ahead puts the pin beside the old one, which stays the one that starts until the pin has answered.
    assert_eq!(install_quietly(&w, &codex), Ok(Looked::Installed(format!("codex-{pin}"))), "{}", machine.log());
    assert_eq!(fs::read_to_string(w.home.join("codex.current")).unwrap().trim(), "codex-1.0.0");
    assert_eq!(fs::read_to_string(w.home.join("codex.next")).unwrap().trim(), format!("codex-{pin}"));
    assert_eq!(machine.asked("view"), 0, "a pinned adapter asks the registry nothing: {}", machine.log());
    assert!(wanted(&w, "codex").is_empty(), "the pin is in place as the one that is tried next: nothing is left to do");
    // It answered: it is the one that starts, and nothing is left to do either.
    proved(&w, &codex, &format!("codex-{pin}"));
    assert!(wanted(&w, "codex").is_empty());

    // A pin that was installed and did not start is not put in again behind the person's back, and neither is anything while a folder that did not start
    // is on record: what did not start waits for the person's own press, or for a Thread that has started.
    let machine = Machine::new("adapters_pin_ahead_skip");
    let (w, codex) = with_an_earlier_one(&machine, "1.0.0");
    write_pointer(&w.home, "codex", "skip", &format!("codex-{}", pin_of(&codex))).unwrap();
    assert!(wanted(&w, "codex").is_empty());
}

#[test]
fn a_pinned_move_is_not_held_back_by_the_stamp_of_a_look_for_the_newest_that_was_made_a_minute_ago() {
    let machine = Machine::new("adapters_pin_not_held");
    let (w, codex) = with_an_earlier_one(&machine, "1.0.0");
    let (pin, now) = (pin_of(&codex), SystemTime::now());
    // What an earlier release left: the stamp of a daily look, and a start that has just come asks again.
    write_pointer(&w.home, "codex", "checked", &unix_secs(now - Duration::from_secs(60)).to_string()).unwrap();
    assert_eq!(update(&w, &codex, now, false, &mut nothing()), Ok(Looked::Installed(format!("codex-{pin}"))), "{}", machine.log());
    assert_eq!(machine.asked("view"), 0, "{}", machine.log());
    // An adapter that asks the registry which version is the newest still waits for its day.
    let unpinned = Adapter { pin: None, ..codex };
    write_pointer(&w.home, "codex", "checked", &unix_secs(now).to_string()).unwrap();
    assert_eq!(update(&w, &unpinned, now + Duration::from_secs(3600), false, &mut nothing()), Ok(Looked::NotDue));
}

#[test]
fn a_pinned_adapter_that_is_in_place_is_asked_about_with_a_few_reads_and_no_npm_and_leaves_nothing_written() {
    let machine = Machine::new("adapters_pin_in_place");
    let (w, codex) = (machine.w(), pinned("codex"));
    ensure(&w, &codex, &mut nothing()).unwrap();
    // A start that cannot find npm at all (a window opened from the Dock has a bare PATH) has nothing to move, and says so without a word of complaint.
    let nowhere = Where { home: w.home.clone(), path: OsString::new() };
    assert_eq!(update(&nowhere, &codex, SystemTime::now(), false, &mut nothing()), Ok(Looked::UpToDate), "no npm is needed to see that nothing is to be done");
    assert!(!w.home.join("codex.checked").exists() && !w.home.join("codex.failed").exists(), "a start that finds nothing to do writes nothing for it");
}

#[test]
fn a_pinned_move_that_failed_is_not_tried_again_by_a_start_for_half_an_hour_and_the_button_does_not_wait() {
    let machine = Machine::new("adapters_pin_failed");
    let (w, codex) = with_an_earlier_one(&machine, "1.0.0");
    let pin = pin_of(&codex);
    machine.set("fail", "npm ERR! 503 Service Unavailable");
    let begun = SystemTime::now();
    assert!(matches!(update(&w, &codex, begun, false, &mut nothing()), Err(Failed { words, .. }) if words.contains("503")));
    let installs = machine.asked("install");
    // No network: the next start of a window or of a Thread does not ask npm again, as a look for the newest is not asked again at every start of the day.
    assert_eq!(update(&w, &codex, begun + Duration::from_secs(60), false, &mut nothing()), Ok(Looked::NotDue));
    assert_eq!(machine.asked("install"), installs, "{}", machine.log());
    // The person's press and the command line are asking, not starting: they try at once.
    assert!(update(&w, &codex, begun + Duration::from_secs(60), true, &mut nothing()).is_err());
    assert_eq!(machine.asked("install"), installs + 1, "{}", machine.log());
    // Half an hour later a start tries again, and a move that comes to be leaves no stamp of a failure.
    machine.unset("fail");
    assert_eq!(update(&w, &codex, begun + RETRY_AFTER + Duration::from_secs(120), false, &mut nothing()), Ok(Looked::Installed(format!("codex-{pin}"))));
    assert!(!w.home.join("codex.failed").exists());
    // A stamp of a time that has not come (a clock that was put back) holds nothing back.
    let (machine, codex) = (Machine::new("adapters_pin_failed_future"), pinned("codex"));
    let (w, _) = with_an_earlier_one(&machine, "1.0.0");
    write_pointer(&w.home, "codex", "failed", &unix_secs(begun + Duration::from_secs(3 * 24 * 3600)).to_string()).unwrap();
    assert_eq!(update(&w, &codex, begun, false, &mut nothing()), Ok(Looked::Installed(format!("codex-{}", pin_of(&codex)))));
}

#[test]
fn a_computer_that_has_no_npm_to_be_found_is_not_stamped_as_a_failed_try() {
    // A window that cannot find npx (a bare PATH) must not hold back, for half an hour, a Thread that can: finding no npm is a few reads to see again.
    let machine = Machine::new("adapters_pin_no_npm");
    let (w, codex) = with_an_earlier_one(&machine, "1.0.0");
    let nowhere = Where { home: w.home.clone(), path: OsString::new() };
    assert_eq!(update(&nowhere, &codex, SystemTime::now(), false, &mut nothing()), Err(Failed::said("npx was not found")));
    assert!(!w.home.join("codex.failed").exists());
    assert_eq!(update(&w, &codex, SystemTime::now(), false, &mut nothing()), Ok(Looked::Installed(format!("codex-{}", pin_of(&codex)))));
}

#[test]
fn move_now_says_the_version_that_starts_next_or_why_the_pin_could_not_be_put_in_place() {
    let machine = Machine::new("adapters_pin_move_now");
    let (w, codex) = with_an_earlier_one(&machine, "1.0.0");
    let pin = pin_of(&codex);
    // The registry cannot be reached: the words are npm's own, and the old adapter is what starts.
    machine.set("fail", "npm ERR! 503 Service Unavailable");
    assert!(matches!(move_to_pin(&w, &codex), Err(Failed { words, .. }) if words.contains("npm could not install") && words.contains("503")));
    assert_eq!(fs::read_to_string(w.home.join("codex.current")).unwrap().trim(), "codex-1.0.0");
    // It is reached: at once, though the failure is a minute old, and the answer is the version that the next Thread tries.
    machine.unset("fail");
    assert_eq!(move_to_pin(&w, &codex), Ok(pin.clone()));
    assert_eq!(fs::read_to_string(w.home.join("codex.next")).unwrap().trim(), format!("codex-{pin}"));
    assert_eq!(move_to_pin(&w, &codex), Ok(pin.clone()), "pressed again, it finds the pin in place and says so");
    // An adapter whose card names no version has nothing to move to.
    assert!(matches!(move_to_pin(&w, &Adapter { pin: None, ..codex.clone() }), Err(Failed { words, .. }) if words.contains("pins no version")));

    // A pin that was installed and did not start is not put in again, and the answer is not a version that is not so.
    let machine = Machine::new("adapters_pin_move_now_skip");
    let (w, codex) = with_an_earlier_one(&machine, "1.0.0");
    write_pointer(&w.home, "codex", "skip", &format!("codex-{}", pin_of(&codex))).unwrap();
    let installs = machine.asked("install");
    match move_to_pin(&w, &codex) {
        Err(Failed { words, .. }) => assert!(words.contains(&pin_of(&codex)) && words.contains("did not start") && words.contains("1.0.0"), "{words}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(machine.asked("install"), installs, "nothing is put in again: {}", machine.log());
}

#[cfg(unix)]
#[test]
fn npm_is_run_with_the_folder_of_its_own_node_first_whatever_path_the_window_has() {
    // A window that was opened from the Dock has a bare PATH, and npm starts `node` by its name: the program that was found beside `npx` has to find the one beside it.
    let machine = Machine::new("adapters_pin_npm_path");
    ensure(&machine.w(), &pinned("codex"), &mut nothing()).unwrap();
    let path = fs::read_to_string(machine.bin.join("path")).unwrap();
    assert_eq!(path.trim().split(':').next().map(Path::new), Some(machine.bin.as_path()), "{path}");
}

/// The same on a Windows, where the places of a path are told apart by `;` and a place has a `:` of its own after the letter of its disk.
#[cfg(windows)]
#[test]
fn npm_is_run_with_the_folder_of_its_own_node_first_whatever_path_the_window_has_on_windows() {
    let machine = Machine::new("adapters_pin_npm_path");
    ensure(&machine.w(), &pinned("codex"), &mut nothing()).unwrap();
    let path = fs::read_to_string(machine.bin.join("path")).unwrap();
    assert_eq!(std::env::split_paths(path.trim()).next(), Some(machine.bin.clone()), "{path}");
}

#[test]
fn what_a_window_does_as_it_starts_moves_a_pinned_adapter_with_no_thread_and_no_day_that_has_to_pass() {
    // The owner's A741: `The adapter is 1.0.0, this Cursio uses 2.6.0` stood on the Agents page until a Thread of that agent had started and a day had gone by.
    let machine = Machine::new("adapters_pin_put_ahead");
    let (w, codex) = with_an_earlier_one(&machine, "1.0.0");
    let pin = pin_of(&codex);
    write_pointer(&w.home, "codex", "checked", &unix_secs(SystemTime::now()).to_string()).unwrap();
    let only_codex = |adapter: &Adapter| adapter.name == "codex";
    assert_eq!(put_ahead(&w, &only_codex), vec![("codex", Ok(Looked::Installed(format!("codex-{pin}"))))], "{}", machine.log());
    assert_eq!(fs::read_to_string(w.home.join("codex.next")).unwrap().trim(), format!("codex-{pin}"), "the next Thread tries it");
    assert_eq!(fs::read_to_string(w.home.join("codex.current")).unwrap().trim(), "codex-1.0.0", "the one that has been tried stays until it has answered");
    // The window that starts after it finds nothing to do, and npm is not run.
    let installs = machine.asked("install");
    assert_eq!(put_ahead(&w, &only_codex), Vec::new());
    assert_eq!(machine.asked("install"), installs, "{}", machine.log());
}

#[test]
fn a_pointer_to_a_pinned_folder_that_is_gone_is_no_adapter_in_place_and_the_move_puts_it_there_again() {
    let machine = Machine::new("adapters_pin_gone");
    let (w, codex) = with_an_earlier_one(&machine, "1.0.0");
    let pin = pin_of(&codex);
    assert_eq!(update(&w, &codex, SystemTime::now(), false, &mut nothing()), Ok(Looked::Installed(format!("codex-{pin}"))));
    fs::remove_dir_all(w.home.join(format!("codex-{pin}"))).unwrap();
    // The pointer says `next` is the pin and nothing is there: the person's press, a window's start and a Thread are all asked to make it whole.
    assert_eq!(wanted(&w, "codex"), ["codex"]);
    assert_eq!(update(&w, &codex, SystemTime::now(), false, &mut nothing()), Ok(Looked::Installed(format!("codex-{pin}"))));
    assert_eq!(move_to_pin(&w, &codex), Ok(pin.clone()));
    assert_eq!(wanted(&w, "codex"), Vec::<&str>::new());
}

#[test]
fn the_folder_of_an_older_version_goes_when_its_day_is_over_by_a_start_that_finds_the_pin_in_place_and_has_nothing_to_install() {
    let machine = Machine::new("adapters_pin_old_folder");
    let (w, codex) = with_an_earlier_one(&machine, "1.0.0");
    let pin = pin_of(&codex);
    // The pin is put beside the older folder, tried and proved: the older one is no longer the one that starts, and it is kept for a day.
    assert_eq!(install_quietly(&w, &codex), Ok(Looked::Installed(format!("codex-{pin}"))), "{}", machine.log());
    proved(&w, &codex, &format!("codex-{pin}"));
    let now = SystemTime::now();
    assert_eq!(update(&w, &codex, now, false, &mut nothing()), Ok(Looked::UpToDate));
    assert!(w.home.join("codex-1.0.0").is_dir(), "its day is not over: what still runs from it may read one more file");
    // A start that comes after the day finds the pin in place and nothing to install, and still takes the older folder away: that is the 100 MB that stayed on a computer
    // that moved once and never installed again.
    let installs = machine.asked("install");
    assert_eq!(update(&w, &codex, now + KEEP_OLD_FOR + Duration::from_secs(3600), false, &mut nothing()), Ok(Looked::UpToDate));
    assert!(!w.home.join("codex-1.0.0").exists(), "the older version is gone");
    assert!(w.home.join(format!("codex-{pin}")).is_dir(), "the one that starts stays");
    assert_eq!(machine.asked("install"), installs, "nothing was installed to do it: {}", machine.log());
    assert_eq!(fs::read_to_string(w.home.join("codex.current")).unwrap().trim(), format!("codex-{pin}"));
}

#[test]
fn a_folder_that_is_on_trial_or_belongs_to_another_adapter_is_never_taken_away_by_that_sweep() {
    let machine = Machine::new("adapters_pin_old_folder_kept");
    let (w, codex) = with_an_earlier_one(&machine, "1.0.0");
    let pin = pin_of(&codex);
    // The pin is put beside the older folder and has not answered yet: it is `next`, and the older one is still `current`: both are wanted.
    assert_eq!(install_quietly(&w, &codex), Ok(Looked::Installed(format!("codex-{pin}"))), "{}", machine.log());
    fs::create_dir_all(w.home.join("pi-0.0.1")).unwrap();
    let later = SystemTime::now() + KEEP_OLD_FOR * 3;
    assert_eq!(update(&w, &codex, later, false, &mut nothing()), Ok(Looked::UpToDate));
    assert!(w.home.join("codex-1.0.0").is_dir() && w.home.join(format!("codex-{pin}")).is_dir(), "the one that starts and the one on trial stay");
    assert!(w.home.join("pi-0.0.1").is_dir(), "another adapter's folder is that adapter's to tidy");
}
