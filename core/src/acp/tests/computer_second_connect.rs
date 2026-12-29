//! A computer that a person connects to a second time. The adapter of a Thread is put on the computer the first time an agent starts there, by the computer's own `cursio acp`
//! (`direct::prepare`), into the folder of the adapters that the computer has (`adapters::home`), and everything a start knows of that computer is what the folder holds. So a second
//! window, a second connection and a restart of the session server are all the same thing: a new start over the folder that the first left. It finds the adapter in place, tells the
//! window nothing to wait for, and asks npm for nothing. The computer here is a stand-in: a folder with a `node`, `npx`, `npm` and `claude` that are scripts, and a folder of the
//! adapters of its own. Nothing real is started and nothing is fetched.

use crate::acp::direct::{Prepared, prepare_in};
use crate::adapters::{self, Where};
use crate::chat::Event;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage;

/// A stand-in `npm` that puts a package where it is told (`--prefix DIR`) and writes one line of what it was asked in `log`. A file `stall` beside it holds the seconds that an install
/// takes, which is how a slow line is made.
const NPM: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$@" >> "$here/log"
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

/// A computer that has Claude Code of the person's own (so what is fetched is the small part) and no adapter yet.
struct Computer {
    root: Scratch,
}

impl Computer {
    fn new(name: &str) -> Computer {
        let root = Scratch::new(name);
        root.create();
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        for program in ["npx", "node"] {
            stage::executable(&bin.join(program), "#!/bin/sh\nexit 0\n");
        }
        stage::executable(&bin.join("npm"), NPM);
        stage::executable(&bin.join("claude"), "#!/bin/sh\necho '2.1.5 (Claude Code)'\n");
        Computer { root }
    }

    /// What a start asks of this computer. Each call is a new one over the same folders, as each start of `cursio acp` is.
    fn w(&self) -> Where {
        Where { home: self.root.join("adapters"), path: self.root.join("bin").into() }
    }

    /// An install now takes this many seconds (none: it takes none).
    fn stall(&self, secs: Option<&str>) {
        let file = self.root.join("bin/stall");
        match secs {
            Some(secs) => std::fs::write(file, secs).unwrap(),
            None => drop(std::fs::remove_file(file)),
        }
    }

    /// The installs that npm was asked for, one line each.
    fn installs(&self) -> Vec<String> {
        let log = std::fs::read_to_string(self.root.join("bin/log")).unwrap_or_default();
        log.lines().filter(|line| line.split_whitespace().next() == Some("install")).map(str::to_string).collect()
    }

    /// Starts Claude Code on this computer as the window's Thread does, and gives what came of it with everything the window was told.
    fn connect(&self) -> (Prepared, Vec<Event>) {
        let mut told = Vec::new();
        let prepared = prepare_in(&self.w(), &line(), |event| told.push(event));
        (prepared, told)
    }
}

/// The line of the card of Claude Code, as a Thread starts it.
fn line() -> Vec<String> {
    let adapter = adapters::known().into_iter().find(|adapter| adapter.name == "claude").expect("the card of Claude Code");
    vec!["npx".to_string(), "-y".to_string(), adapter.spec()]
}

/// Where the window is told what is fetched (the event that makes the card of the start): the places of such events in what was told.
fn fetching_at(told: &[Event]) -> Vec<usize> {
    told.iter().enumerate().filter(|(_, event)| matches!(event, Event::Fetching { .. })).map(|(at, _)| at).collect()
}

#[test]
fn the_second_connection_to_a_computer_shows_no_card_and_fetches_nothing() {
    let computer = Computer::new("acp-second-connect");
    let w = computer.w();
    assert!(adapters::fetch_plan(&w, &line()).is_some(), "a computer with no adapter has something to fetch, which is what the card is for");

    // The first connection waits for npm for longer than the count begins (3 s, told every quarter of a second, so a second of room for a loaded computer): the window is told what is fetched,
    // once, and then how long it has gone on.
    computer.stall(Some("4.5"));
    let (first, told) = computer.connect();
    assert!(first.in_use.is_some() && !first.by_npx, "the adapter is in place and started directly: {told:?}");
    let at = fetching_at(&told);
    assert_eq!(at.len(), 1, "what is fetched is told once: {told:?}");
    assert!(matches!(&told[at[0]], Event::Fetching { whole: false, mb } if *mb > 0), "the small part, with its size: {told:?}");
    assert!(told[..at[0]].iter().all(|event| matches!(event, Event::Preparing { secs, .. } if *secs < 3)), "before the count begins only the quiet seconds are told: {told:?}");
    assert!(told[at[0] + 1..].iter().all(|event| matches!(event, Event::Preparing { who, secs } if who == "Claude Code" && *secs >= 3)), "{told:?}");
    assert_eq!(computer.installs().len(), 1, "one install, into the computer's own folder of the adapters");
    assert!(w.home.join("claude.current").is_file(), "what says that the adapter is there: the pointer in the folder of the computer");

    // A second connection, a new window or a restarted server, which have nothing of the first but that folder. Nothing may wait for npm this time, so an install that came would be
    // quick, and that it came is what the count of installs says.
    computer.stall(None);
    assert!(adapters::fetch_plan(&computer.w(), &line()).is_none(), "nothing is left to fetch, so no card is made");
    let (second, told) = computer.connect();
    assert!(second.in_use.is_some() && !second.by_npx && second.say.is_none() && second.stopped.is_none(), "started directly from the folder that is there");
    assert_eq!(second.in_use.as_ref().map(|used| &used.folder), first.in_use.as_ref().map(|used| &used.folder), "the very folder that the first connection put in place");
    assert!(told.is_empty(), "no card and no count the second time: {told:?}");
    assert_eq!(computer.installs().len(), 1, "npm is not asked again: {:?}", computer.installs());
}

#[test]
fn a_computer_whose_folder_of_adapters_was_cleaned_is_fetched_for_again_and_a_quick_one_shows_no_card() {
    let computer = Computer::new("acp-cleaned-folder");
    computer.connect();
    assert_eq!(computer.installs().len(), 1);
    std::fs::remove_dir_all(computer.w().home).unwrap();
    // What is gone is fetched again, as it was the first time: the plan is made again, and a fetch that ends within the first seconds is never told to the window as one.
    assert!(adapters::fetch_plan(&computer.w(), &line()).is_some());
    let (again, told) = computer.connect();
    assert!(again.in_use.is_some(), "the adapter is put in place again");
    assert!(fetching_at(&told).is_empty(), "an install that is done within three seconds makes no card: {told:?}");
    assert_eq!(computer.installs().len(), 2);
}
