//! The way out of a start that failed, on the layout of a Mac and with nothing run: one computer of the test's own, and the real pieces of the way out on it, from the update that kept the earlier app
//! (`mac_install::replace`) and the line that each start leaves (`launch_record`) to the card's choices and the earlier app in the place of the one that failed (`back`, `safe`). It is the Mac's side of
//! `failed_start_tests`, which tells the same story on the folders of a Windows install.
//!
//! The computer is a folder of the test's: Cursio's own folder (what a person saved, the record of the starts, and what an update keeps), a folder of apps, and in it the app of the build that fails, with the one
//! before it kept where an update keeps it. An app is a folder with a plist and a script that answers as a build does and that no test runs.
//!
//! What this simulated boundary does not show:
//! - No app is opened and no program is run. Opening the earlier app is a closure of the test that writes down which app it was asked to open; what `open` then does once this process has ended, and whether the
//!   system starts the app that stands at the place, is not shown (`mac_install::reopen_tests` read the script that does it). The safe start is written down as the command that it would run.
//! - What a program says when it is asked what it is (`--resume-formats`) is read from the plist of the app that it is in: the real question runs the earlier program and is not made.
//! - The card is a closure that gives the person's choice: what it draws, and how its process ends with a number, are not shown.
//! - Where the places are: folders of the test's own, never `/Applications` or the person's home, and `mac_install::here` (which tells where the running program stands) is not asked: the places are given to the way out.
//! - The processes of the computer are not modelled: no other window is there, and the twenty seconds after which a window counts as working are not waited for (the test says that the window worked).

use super::*;
use crate::launch_record::{self, Begin, FAILED_STARTS, Offer, Record};
use crate::mac_install::kit::put_app;
use crate::mac_install::standing;
use crate::os_process::Pid;
use crate::recovery::choice::{Chosen, Facts as Card};
use crate::recovery::{Then, Ways, offer_with, safe};
use crate::testkit::scratch::Scratch;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, SystemTime};

mod handoff;

/// The build that is the app and whose starts fail, and the one before it, which the update kept.
const NEW: &str = "0.1.0-alpha.14";
const OLD: &str = "0.1.0-alpha.13";

/// The language of the wire that both builds speak.
const WIRE: u32 = 7;

/// The time that a test says it is when it plans a safe start: a second of 2026.
const THEN: u64 = 1_797_552_543;

/// The build that a version is, as the record of starts keeps it.
fn build_of(version: &str) -> String {
    format!("build-{version}")
}

/// The version that the app at `app` says it is in its own plist.
fn version_at(app: &Path) -> Option<String> {
    standing::read(app).version
}

/// What the program of an app says when it is asked what it is (`--resume-formats`): the version that the app it is in says, and the layout of the saved tabs that both builds read.
fn app_says(program: &Path) -> Result<String, String> {
    let app = program.ancestors().nth(3).ok_or_else(|| "the program is in no app".to_string())?;
    let version = version_at(app).ok_or_else(|| "the app says no version".to_string())?;
    Ok(serde_json::json!({ "format": 1, "wire": WIRE, "version": version, "build": build_of(&version), "state_version": 1 }).to_string())
}

/// Every file under `folder` but those whose first name is one of `leave`, by its path from the folder and what it holds.
fn files_under(folder: &Path, leave: &[&str]) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, at: &Path, leave: &[&str], into: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(at).unwrap().flatten() {
            let path = entry.path();
            let name = path.strip_prefix(base).unwrap().to_string_lossy().into_owned();
            if leave.contains(&name.as_str()) {
                continue;
            }
            if path.is_dir() {
                walk(base, &path, leave, into);
            } else {
                into.insert(name, std::fs::read(&path).unwrap_or_default());
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(folder, folder, leave, &mut files);
    files
}

/// A Mac of the test's own.
struct Mac {
    dir: Scratch,
    /// Cursio's own folder: what a person saved, the record of the starts, and what an update keeps.
    data: PathBuf,
    /// The folder of apps.
    apps: PathBuf,
    /// The app that runs.
    app: PathBuf,
}

impl Mac {
    /// A Mac with the app `OLD` in the folder of apps and no update made. A person's saved tabs (in the layout that both builds read), settings and a draft are in Cursio's own folder.
    fn installed(name: &str) -> Mac {
        let dir = Scratch::new(name);
        dir.create();
        let data = dir.path().join("Application Support").join("Cursio");
        let apps = dir.path().join("Applications");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(dir.path().join("temp")).unwrap();
        std::fs::write(data.join("state.json"), "{\"version\": 1, \"tabs\": []}\n").unwrap();
        std::fs::write(data.join("settings.json"), "{\"theme\": \"dark\"}\n").unwrap();
        std::fs::create_dir_all(data.join("drafts")).unwrap();
        std::fs::write(data.join("drafts").join("1.md"), "a half written message").unwrap();
        put_app(&apps, "Cursio.app", OLD, WIRE);
        let app = apps.join("Cursio.app");
        Mac { dir, data, apps, app }
    }

    /// A Mac on which an update from `OLD` to `NEW` was made as `Restart to update` makes it (`mac_install::replace`): `NEW` is the app, and `OLD` is kept where an update keeps the app that it replaced.
    fn updated(name: &str) -> Mac {
        let mac = Mac::installed(name);
        let copy = mac_install::staged(&mac.data, &mac.app, NEW).expect("a folder for the copy");
        put_app(copy.parent().expect("the folder of the copy"), "Cursio.app", NEW, WIRE);
        mac_install::replace(&mac.data, &mac.app, NEW).expect("the update puts the new app in the place of the old one");
        assert_eq!(version_at(&mac.app).as_deref(), Some(NEW), "the update made the new app the app");
        assert_eq!(version_at(&mac.previous()).as_deref(), Some(OLD), "and kept the old one beside Cursio's files");
        mac
    }

    /// The program of the app that runs: what runs while a start is held back.
    fn program(&self) -> PathBuf {
        self.app.join("Contents").join("MacOS").join("cursio")
    }

    /// Where the app that an update replaced is kept.
    fn previous(&self) -> PathBuf {
        mac_install::previous_of(&self.data, &self.app).expect("the app has a name")
    }

    /// Where a safe start makes its folder.
    fn temp(&self) -> PathBuf {
        self.dir.path().join("temp")
    }

    fn record_file(&self) -> PathBuf {
        self.data.join("launches")
    }

    fn record(&self) -> Record {
        launch_record::read_at(&self.record_file())
    }

    /// What this computer says of the build `ours` that runs: the saved tabs are read as they lie in the folder.
    fn facts(&self, ours: &str) -> Facts {
        Facts { ours: Formats { version: ours.to_string(), wire: WIRE, layout: Some(1) }, layout: layout_at(&self.data.join("state.json"), Some(1)), held: Held::Maybe }
    }

    /// The record as an update leaves it for the first start of the new build: the earlier build is the one that has worked.
    fn after_the_update(&self) {
        launch_record::write_at(&self.record_file(), &Record { healthy: Some(build_of(OLD)), ..Record::default() }).unwrap();
    }

    /// The start of `version` by the process `pid`, as a window begins one before it loads anything: the record is asked, and written where the start is counted.
    fn begin(&self, version: &str, pid: Pid) -> Begin {
        crate::testkit::launch_record::begin_at(&self.record_file(), &build_of(version), pid, |_| false)
    }

    /// The starts of `version` by the processes `pids`, one after the other: each is counted and goes on, and each ends before a window of it worked.
    fn fail(&self, version: &str, pids: &[Pid]) {
        for &pid in pids {
            assert!(matches!(self.begin(version, pid), Begin::Normal), "the start by {pid} goes on, and is counted where a start is");
        }
    }

    /// The offer that the start of `version` by the process `pid` makes.
    fn offered(&self, version: &str, pid: Pid) -> Offer {
        match self.begin(version, pid) {
            Begin::Offer(offer) => offer,
            Begin::Normal => panic!("the start by {pid} was to be an offer, and none was made: the record says {:?}", self.record()),
        }
    }

    /// The window of `version` has stood for the time and its program still turns: the build is written down as working.
    fn works(&self, version: &str) {
        launch_record::healthy_at(&self.record_file(), &build_of(version));
    }

    /// Whether the app of `version` is kept whole where an update keeps the app that it replaced: in the stage of its version, or beside Cursio's files.
    fn keeps(&self, version: &str) -> bool {
        let stage = mac_install::staged(&self.data, &self.app, version).expect("a folder for a copy");
        [stage, self.previous()].iter().any(|place| version_at(place).as_deref() == Some(version))
    }

    /// The files that the way out could touch: those in Cursio's own folder and those in the folder of apps.
    fn everything(&self) -> (BTreeMap<String, Vec<u8>>, BTreeMap<String, Vec<u8>>) {
        (files_under(&self.data, &[]), files_under(&self.apps, &[]))
    }
}

/// What the offer asks of the world outside it, answered by the test: the choices of the person (one for each card), what opening the app comes to, and the safe start, which is written down and not made. The look for
/// the way back and going back are the real ones, on the computer of the test.
struct Offering<'a> {
    mac: &'a Mac,
    /// The version of the build that runs and whose start is held back.
    ours: &'static str,
    choices: RefCell<VecDeque<Chosen>>,
    cards: RefCell<Vec<Card>>,
    /// The apps that it was asked to open.
    opened: RefCell<Vec<PathBuf>>,
    /// The programs that a safe start was asked for, with what each sets or takes away in its environment.
    safe_starts: RefCell<Vec<(PathBuf, BTreeMap<String, Option<String>>)>>,
    /// What opening the earlier app comes to: it is, or the words that it fails with.
    open: Result<(), String>,
}

impl<'a> Offering<'a> {
    /// The offer for the build `ours` that runs, where the person chooses `choices` one after the other and the earlier app opens.
    fn new(mac: &'a Mac, ours: &'static str, choices: &[Chosen]) -> Offering<'a> {
        Offering {
            mac,
            ours,
            choices: RefCell::new(choices.iter().copied().collect()),
            cards: RefCell::default(),
            opened: RefCell::default(),
            safe_starts: RefCell::default(),
            open: Ok(()),
        }
    }

    /// The offer for a start whose last `failed` starts did not work, to its end.
    fn run(&self, failed: u32) -> Then {
        let show = |card: &Card| -> Chosen {
            self.cards.borrow_mut().push(card.clone());
            self.choices.borrow_mut().pop_front().expect("a card was shown that the person had no choice for")
        };
        let find = || find_app(&self.mac.data, &self.mac.app, &self.mac.program(), &self.mac.facts(self.ours), &app_says).ok();
        let reopen = |app: &Path| -> Result<(), String> {
            self.opened.borrow_mut().push(app.to_path_buf());
            self.open.clone()
        };
        let go = |back: &Back| go_recorded(back, &reopen, &|_: &Install| panic!("a Mac starts no folder of builds"), &self.mac.record_file());
        let safe = || {
            let record = |command: &mut std::process::Command| -> std::io::Result<()> {
                let set: BTreeMap<String, Option<String>> =
                    command.get_envs().map(|(name, value)| (name.to_string_lossy().into_owned(), value.map(|value| value.to_string_lossy().into_owned()))).collect();
                self.safe_starts.borrow_mut().push((PathBuf::from(command.get_program()), set));
                Ok(())
            };
            safe::start_in(&self.mac.program(), &self.mac.temp(), 4242, SystemTime::UNIX_EPOCH + Duration::from_secs(THEN), false, &record)
        };
        offer_with(Offer { failed }, &Ways { show: &show, find: &find, go: &go, safe: &safe })
    }
}

#[test]
fn the_third_start_after_two_that_ended_before_a_window_worked_offers_the_kept_app_and_changes_nothing_by_itself() {
    let mac = Mac::updated("mac-story-offer");
    mac.after_the_update();
    mac.fail(NEW, &[101, 102]);
    assert_eq!(mac.record(), Record { healthy: Some(build_of(OLD)), trying: Some(build_of(NEW)), attempts: FAILED_STARTS, pid: 102 });
    let offer = mac.offered(NEW, 103);
    assert_eq!(offer.failed, FAILED_STARTS);
    assert_eq!(mac.record().attempts, FAILED_STARTS, "the offer counts none: the start that it holds back is not one");
    let before = mac.everything();
    // Quit on the card ends the start, and a card that is closed lets it go on as usual (the start that goes on counts itself, as `begin_anyway` does). Neither moves an app, writes a file of the person's or
    // changes a line of the record.
    let quit = Offering::new(&mac, NEW, &[Chosen::Nothing]);
    assert!(matches!(quit.run(offer.failed), Then::End), "Quit ends the start that was held back");
    let closed = Offering::new(&mac, NEW, &[Chosen::Start]);
    assert!(matches!(closed.run(offer.failed), Then::Start), "a card that is closed is the start as usual");
    let card = Card { failed: FAILED_STARTS, back: Some(OLD.to_string()), note: None };
    let cards: Vec<Card> = quit.cards.take().into_iter().chain(closed.cards.take()).collect();
    assert_eq!(cards, vec![card.clone(), card], "each card offers the app that the update kept, by its version");
    assert!(quit.opened.take().is_empty() && closed.opened.take().is_empty(), "no app was opened");
    assert_eq!(mac.everything(), before, "no app, no file of the person's and no line of the record is changed until a choice is made");
}

#[test]
fn going_back_puts_the_kept_app_in_its_place_keeps_the_failed_one_and_leaves_what_the_person_saved() {
    let mac = Mac::updated("mac-story-back");
    mac.after_the_update();
    mac.fail(NEW, &[101, 102]);
    let offer = mac.offered(NEW, 103);
    let saved = files_under(&mac.data, &["updates", "launches"]);
    let outside = Offering::new(&mac, NEW, &[Chosen::Back]);
    assert!(matches!(outside.run(offer.failed), Then::End), "going back ends the start that was held back");
    assert_eq!(outside.opened.take(), vec![mac.app.clone()], "the app at the place is opened once, for the person");
    assert_eq!(version_at(&mac.app).as_deref(), Some(OLD), "the earlier app is where the app was");
    assert!(mac.keeps(NEW), "the app that failed is kept whole and not deleted");
    assert_eq!(files_under(&mac.data, &["updates", "launches"]), saved, "the saved tabs, the settings and the drafts are as they were: the earlier build reads them as any start does");
    // The earlier build is no longer named as one that works, so that its own starts are counted (a Windows says the same of its record), and a window of it that works is written down as any window is.
    assert_eq!(mac.record().healthy, None);
    assert!(matches!(mac.begin(OLD, 201), Begin::Normal));
    assert_eq!(mac.record().trying, Some(build_of(OLD)), "the start of the earlier build is counted");
    mac.works(OLD);
    assert_eq!(mac.record(), Record { healthy: Some(build_of(OLD)), trying: None, attempts: 0, pid: 0 }, "a window that worked is written down, and its starts are counted no more");
}

#[test]
fn the_earlier_app_that_is_gone_back_to_is_offered_a_way_out_too_when_it_does_not_get_to_a_window() {
    let mac = Mac::updated("mac-story-back-fails");
    mac.after_the_update();
    mac.fail(NEW, &[101, 102]);
    let offer = mac.offered(NEW, 103);
    assert!(matches!(Offering::new(&mac, NEW, &[Chosen::Back]).run(offer.failed), Then::End));
    // The earlier app is the app now, and its starts end before a window works, as those of the one that failed did.
    mac.fail(OLD, &[201, 202]);
    let again = mac.offered(OLD, 203);
    assert_eq!(again.failed, FAILED_STARTS, "the way out is offered for the earlier build too, though it had worked before the update");
    // The build that failed is kept in its stage and not where an update keeps the earlier app, so no way back is offered from here: the person has the two other choices.
    let second = Offering::new(&mac, OLD, &[Chosen::Start]);
    assert!(matches!(second.run(again.failed), Then::Start));
    assert_eq!(second.cards.take(), vec![Card { failed: FAILED_STARTS, back: None, note: None }]);
}

#[test]
fn where_the_place_of_the_app_holds_something_else_when_the_press_comes_nothing_is_exchanged_and_nothing_is_opened() {
    // What may have happened while the card was up: the app was moved, a copy of the person's own was put in its place, the place was made a link, or another card of the same offer went back first.
    for what in ["moved", "another", "same version", "another backup", "link", "gone back"] {
        let mac = Mac::updated("mac-story-place");
        mac.after_the_update();
        mac.fail(NEW, &[101, 102]);
        let found = find_app(&mac.data, &mac.app, &mac.program(), &mac.facts(NEW), &app_says).expect("a way back");
        let aside = mac.apps.join("Cursio moved.app");
        match what {
            "moved" => std::fs::rename(&mac.app, &aside).unwrap(),
            "another" => {
                std::fs::rename(&mac.app, &aside).unwrap();
                put_app(&mac.apps, "Cursio.app", "0.1.0-alpha.20", WIRE);
            }
            "same version" => {
                std::fs::rename(&mac.app, &aside).unwrap();
                put_app(&mac.apps, "Cursio.app", NEW, WIRE);
            }
            "another backup" => {
                let previous = mac.previous();
                std::fs::rename(&previous, &aside).unwrap();
                put_app(previous.parent().unwrap(), "Cursio.app", OLD, WIRE);
            }
            "link" => {
                std::fs::rename(&mac.app, &aside).unwrap();
                std::os::unix::fs::symlink(&aside, &mac.app).unwrap();
            }
            _ => go_recorded(&found, &|_: &Path| Ok(()), &|_: &Install| panic!("a Mac starts no folder of builds"), &mac.record_file()).expect("the first press goes back"),
        }
        let before = mac.everything();
        let opened = Cell::new(false);
        let reopen = |_: &Path| -> Result<(), String> {
            opened.set(true);
            Ok(())
        };
        let why = go_recorded(&found, &reopen, &|_: &Install| panic!("a Mac starts no folder of builds"), &mac.record_file()).expect_err("the press is refused");
        assert!(!why.is_empty(), "{what}: the card says that nothing was done");
        assert!(!opened.get(), "{what}: nothing was opened");
        assert_eq!(mac.everything(), before, "{what}: no app was exchanged, nothing was kept or deleted, and the record is as it was");
        if what == "another" {
            assert_eq!(version_at(&mac.app).as_deref(), Some("0.1.0-alpha.20"), "the app that the person put there is where it was");
        }
    }
}

#[test]
fn an_earlier_app_that_cannot_be_opened_is_in_place_all_the_same_and_its_starts_are_counted() {
    let mac = Mac::updated("mac-story-closed");
    mac.after_the_update();
    mac.fail(NEW, &[101, 102]);
    let offer = mac.offered(NEW, 103);
    let mut outside = Offering::new(&mac, NEW, &[Chosen::Back]);
    outside.open = Err("sh did not start".to_string());
    assert!(matches!(outside.run(offer.failed), Then::End), "it is done, and the next time that the person opens Cursio it is the earlier app");
    assert_eq!(outside.opened.take(), vec![mac.app.clone()], "the app was asked to be opened once");
    assert_eq!(version_at(&mac.app).as_deref(), Some(OLD));
    assert_eq!(mac.record().healthy, None, "the next start is of the earlier build, which is counted whether or not this opened it");
}

#[test]
fn saved_tabs_in_a_layout_that_the_earlier_app_cannot_read_are_a_reason_to_offer_no_way_back_and_move_nothing() {
    let mac = Mac::updated("mac-story-layout");
    mac.after_the_update();
    // The build that failed saved its tabs in a layout that the earlier one does not know.
    std::fs::write(mac.data.join("state.json"), "{\"version\": 2, \"tabs\": []}\n").unwrap();
    mac.fail(NEW, &[101, 102]);
    let offer = mac.offered(NEW, 103);
    let before = mac.everything();
    let outside = Offering::new(&mac, NEW, &[Chosen::Back, Chosen::Nothing]);
    assert!(matches!(outside.run(offer.failed), Then::End));
    let cards = outside.cards.take();
    assert_eq!(cards.len(), 2, "the choice that cannot be made brings the card again");
    assert_eq!(cards[0].back, None, "no way back is offered: the earlier build would not read the tabs that are saved");
    assert!(cards[1].note.is_some(), "the choice that was made without a way back is said to have come to nothing");
    assert!(outside.opened.take().is_empty(), "no app was opened");
    assert_eq!(mac.everything(), before, "nothing was moved, and the saved tabs are as they were");
}

#[test]
fn the_safe_start_is_the_program_of_the_app_alone_on_a_folder_of_its_own_and_no_file_of_the_person_is_touched() {
    let mac = Mac::updated("mac-story-safe");
    mac.after_the_update();
    mac.fail(NEW, &[101, 102]);
    let offer = mac.offered(NEW, 103);
    let before = mac.everything();
    let outside = Offering::new(&mac, NEW, &[Chosen::Safe]);
    assert!(matches!(outside.run(offer.failed), Then::End), "the start that was held back ends, and the safe window takes its place");
    let started = outside.safe_starts.take();
    assert_eq!(started.len(), 1, "one program is to be started");
    let (program, set) = &started[0];
    assert_eq!(*program, mac.program(), "the program is the build that failed, by its own file in its app");
    let home = mac.temp().join(format!("cursio-safe-4242-{THEN}"));
    assert_eq!(set.get("CURSIO_HOME"), Some(&Some(home.to_string_lossy().into_owned())), "the data folder of the safe start is its own, and not the person's");
    assert_eq!(set.get("CURSIO_SAFE"), Some(&Some("1".to_string())), "the plugins are off");
    assert_eq!(set.get("CURSIO_PERSIST"), Some(&Some("0".to_string())), "the window holds its own programs and saves no layout");
    assert!(home.is_dir(), "the folder is made before the program is started");
    assert_eq!(std::fs::read_dir(mac.temp()).unwrap().count(), 1, "and nothing else is made beside it");
    assert_eq!(mac.everything(), before, "the apps, Cursio's folder and the record are as they were: the safe window reads and writes none of them");
}
