//! The whole way of a Mac from a window that runs from a mounted image to the app that a person returns to, on one computer of the test's own and in one run: the move that the person confirmed is cancelled at
//! its last moment, is refused where the place changed under the card, fails on a full disk, and is then made; the new build asks for an update that is put back; two of its starts end before a window works,
//! and the card of the third gives the earlier app back. What every step may touch is asserted on the same folders: the saved Thread, the tabs, the settings and the drafts never change, the folder of apps
//! holds what the person put in it, and the app that the person had is never lost, for it stands in its place or is kept where the next card finds it.
//!
//! What stands in for the rest: the image is a folder with an app in it, `ditto` and the program of each app are the stand-ins of `mac_install::kit` (no program of the system but `sh` runs), the cancel is
//! a flag that the test sets at the moment it chooses, and the update that is put back is the real replacement and its undo with no window and no helper. No app is opened, no real image is attached, and no
//! window shows a card or restores a Thread: the saved files that a window would read are shown to be as they were, which is all that a restore starts from.

use super::*;
use crate::mac_install::kit::{Ditto, ditto};
use crate::mac_install::offer::{self, Plan};
use crate::mac_install::place::{Agreed, Outside, Placed, Stop, carry_out};
use crate::mac_install::{Programs, install_dir};
use crate::testkit::scratch::names_in;
use crate::win_install::says;
use std::sync::atomic::{AtomicBool, Ordering};

/// The build that an update brings to the moved one, whose copy a test stages and puts back.
const NEWER: &str = "0.1.0-alpha.15";

/// A Mac with the earlier app installed and a saved Thread in Cursio's own folder, and a mounted image with the newer build on it, which is the build that runs.
struct Handoff {
    mac: Mac,
    /// The mounted image: a folder with the app that runs from it.
    image: PathBuf,
    /// A folder of the person's own, outside the folder of apps.
    desk: PathBuf,
    log: PathBuf,
    /// The person's cancel.
    cancel: AtomicBool,
}

impl Handoff {
    fn new(name: &str) -> Handoff {
        let mac = Mac::installed(name);
        let image = mac.dir.path().join("Volumes").join("Cursio");
        put_app(&image, "Cursio.app", NEW, WIRE);
        // What the file holds is the test's own; the point is that no byte of the person's folder moves.
        let thread = mac.data.join("history").join("thread-1.jsonl");
        std::fs::create_dir_all(thread.parent().expect("the folder of the Thread")).unwrap();
        std::fs::write(&thread, "the words of a Thread that the person kept\n").unwrap();
        let (desk, log) = (mac.dir.path().join("Desktop"), mac.dir.path().join("log.txt"));
        Handoff { mac, image, desk, log, cancel: AtomicBool::new(false) }
    }

    fn image_app(&self) -> PathBuf {
        self.image.join("Cursio.app")
    }

    /// The programs of the move: the stand-in `ditto` that does `how`, and nothing else of the system.
    fn programs(&self, how: Ditto) -> Programs {
        let base = self.mac.dir.path();
        Programs {
            hdiutil: base.join("no-hdiutil"),
            ditto: ditto(&base.join("ditto"), &self.log, how),
            open: base.join("no-open"),
            sh: PathBuf::from("/bin/sh"),
            detach_pause: Duration::from_millis(1),
        }
    }

    /// What the card of a window that runs from the image offers, as it looks at the folders of this computer now.
    fn offered(&self) -> Plan {
        let found = standing::look(&self.image_app(), &[self.mac.apps.clone()]);
        offer::offer(&found, self.mac.dir.path(), &offer::System { root: &self.mac.data }).put.expect("the card offers a move")
    }

    /// The move that the person confirmed, with a copy that goes as `how` says. Where `cancel_when_asked` is set, the person's cancel comes when the copy has been asked who it is: it is whole and has been
    /// checked, and nothing has been put in the place yet.
    fn move_with(&self, plan: &Plan, how: Ditto, cancel_when_asked: bool) -> Result<Placed, Stop> {
        let (programs, places) = (self.programs(how), offer::System { root: &self.mac.data });
        let idle = |_: &Path| false;
        let ask = |program: &Path| {
            let said = says::ask(program);
            if cancel_when_asked {
                self.cancel.store(true, Ordering::SeqCst);
            }
            said
        };
        let out = Outside { programs: &programs, root: &self.mac.data, places: &places, in_use: &idle, ours: WIRE, ask: &ask, cancel: &self.cancel, wait: Duration::from_millis(100) };
        carry_out(&out, plan, Agreed::Replace)
    }

    /// What the person saved: every file of Cursio's own folder but what the install and the record of the starts keep.
    fn saved(&self) -> BTreeMap<String, Vec<u8>> {
        files_under(&self.mac.data, &["updates", "launches"])
    }

    fn apps(&self) -> BTreeMap<String, Vec<u8>> {
        files_under(&self.mac.apps, &[])
    }

    /// What the stage holds: nothing, where a move or an update left no copy.
    fn stage(&self) -> Vec<String> {
        let stage = install_dir(&self.mac.data).join("stage");
        if stage.is_dir() { names_in(&stage) } else { Vec::new() }
    }
}

#[test]
fn a_move_that_is_cancelled_refused_and_failed_and_an_update_that_is_put_back_leave_the_earlier_app_for_two_failed_starts_to_return_to() {
    let h = Handoff::new("mac-handoff");
    let (mac, saved, image) = (&h.mac, h.saved(), files_under(&h.image, &[]));
    let plan = h.offered();
    assert_eq!(plan.target, mac.app, "the card offers the place of the earlier app");
    assert_eq!(plan.replaces.as_ref().and_then(|older| older.version.as_deref()), Some(OLD), "and says that the move replaces it");

    // The person cancels at the last moment: the copy is whole and has been checked, and the cancel comes before anything is put in the place.
    let apps = h.apps();
    assert_eq!(h.move_with(&plan, Ditto::Copies, true).unwrap_err(), Stop::Cancelled);
    assert_eq!(h.apps(), apps, "the earlier app stands and no copy is in the folder of apps");
    assert!(h.stage().is_empty(), "the copy that was made is taken away: {:?}", h.stage());
    assert_eq!((h.saved(), files_under(&h.image, &[])), (saved.clone(), image.clone()), "the saved files and the image are as they were");
    h.cancel.store(false, Ordering::SeqCst);

    // While the card was up the person moved the earlier app to the Desktop and put a fresh copy of it in the folder of apps: what the card showed is not what stands there now.
    std::fs::create_dir_all(&h.desk).unwrap();
    std::fs::rename(&mac.app, h.desk.join("Cursio.app")).unwrap();
    put_app(&mac.apps, "Cursio.app", OLD, WIRE);
    let (apps, desk) = (h.apps(), files_under(&h.desk, &[]));
    assert_eq!(h.move_with(&plan, Ditto::Copies, false).unwrap_err(), Stop::TargetChanged(mac.app.clone()));
    assert_eq!((h.apps(), files_under(&h.desk, &[])), (apps.clone(), desk.clone()), "nothing was replaced and nothing of the person's was touched");
    assert!(h.stage().is_empty(), "no copy was made for a place that had changed: {:?}", h.stage());

    // The card looks again, and the person confirms what it now offers; the disk is full, and the copy that was begun is taken away.
    let plan = h.offered();
    assert!(matches!(h.move_with(&plan, Ditto::Full, false), Err(Stop::Failed(_))), "a copy that cannot be finished is a move that did not happen");
    assert_eq!((h.apps(), files_under(&h.desk, &[])), (apps.clone(), desk.clone()), "the earlier app stands");
    assert!(h.stage().is_empty(), "no half copy is left: {:?}", h.stage());

    // The person confirms once more and the move is made: this build is the app, and the earlier app is kept where an update keeps the app that it replaced.
    let placed = h.move_with(&plan, Ditto::Copies, false).expect("the move is made");
    assert_eq!((placed.app.as_path(), placed.kept.as_deref()), (mac.app.as_path(), Some(mac.previous().as_path())));
    assert_eq!(version_at(&mac.app).as_deref(), Some(NEW), "this build is the app");
    assert_eq!(version_at(&mac.previous()).as_deref(), Some(OLD), "and the earlier app is the way back");
    assert!(mac.program().is_file(), "the copy is whole");
    assert!(h.stage().is_empty(), "the copy is the app: {:?}", h.stage());
    assert_eq!((h.saved(), files_under(&h.image, &[]), files_under(&h.desk, &[])), (saved.clone(), image, desk.clone()), "the saved files, the image and the Desktop are as they were");

    // The moved build starts, and the earlier build is the one that has worked. Its window asks for an update; the replacement is made and the step after it cannot go on, so the update is put back.
    mac.after_the_update();
    assert!(matches!(mac.begin(NEW, 101), Begin::Normal));
    let copy = mac_install::staged(&mac.data, &mac.app, NEWER).expect("a folder for the copy");
    put_app(copy.parent().expect("the folder of the copy"), "Cursio.app", NEWER, WIRE);
    let replaced = mac_install::replace_keeping(&mac.data, &mac.app, NEWER).expect("the update puts the new app in the place");
    assert_eq!((version_at(&mac.app).as_deref(), version_at(&replaced.previous).as_deref()), (Some(NEWER), Some(NEW)));
    mac_install::undo(&mac.data, &mac.app, NEWER, &replaced).expect("the update is put back");
    assert_eq!(version_at(&mac.app).as_deref(), Some(NEW), "the app that ran is the app again");
    assert_eq!(version_at(&copy).as_deref(), Some(NEWER), "the copy waits in its stage for another press");
    assert_eq!(version_at(&mac.previous()).as_deref(), Some(OLD), "an update that was put back took nothing away: the earlier app is still the way back");
    assert_eq!(h.saved(), saved);

    // The next start ends before a window works as the first did, and the third is held back with the card that offers the earlier app.
    assert!(matches!(mac.begin(NEW, 102), Begin::Normal));
    let held_back = mac.offered(NEW, 103);
    assert_eq!(held_back.failed, FAILED_STARTS);
    let outside = Offering::new(mac, NEW, &[Chosen::Back]);
    assert!(matches!(outside.run(held_back.failed), Then::End), "going back ends the start that was held back");
    assert_eq!(outside.cards.take(), vec![Card { failed: FAILED_STARTS, back: Some(OLD.to_string()), note: None }], "the card offers the app that the move kept, by its version");
    assert_eq!(outside.opened.take(), vec![mac.app.clone()], "the app at the place is opened once, for the person");

    // The person is back in the app that they had, with every file as it was; the build that was moved in is kept whole, and the first window of the earlier build that works is written down.
    assert_eq!(version_at(&mac.app).as_deref(), Some(OLD));
    assert!(mac.keeps(NEW), "the build that failed is kept and not deleted");
    assert_eq!((h.saved(), files_under(&h.desk, &[])), (saved, desk), "the saved Thread, the tabs, the settings and the drafts are as they were, and so is the Desktop");
    assert_eq!(names_in(&mac.apps), ["Cursio.app"], "the folder of apps holds the one app that the person has");
    assert_eq!(mac.record().healthy, None, "the earlier build is no longer named as one that works, so that its own starts are counted");
    assert!(matches!(mac.begin(OLD, 201), Begin::Normal));
    mac.works(OLD);
    assert_eq!(mac.record(), Record { healthy: Some(build_of(OLD)), trying: None, attempts: 0, pid: 0 });
}
