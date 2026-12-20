//! The step that a change makes right before its file is replaced (`rewrite_keeping_first_staged`), on real files in a folder of each test's own.
//!
//! A settings transfer keeps how to take itself back (its way back) in a file of its own, and that file takes the place of the way back of the transfer before it: the last whole way back that the person has of THAT
//! transfer. A transfer that the writer then refuses has to give the way back before it back, which is a write over a file that another program may have open at that moment (a virus scanner on Windows, looking at the
//! file that was just made). Where it can be neither written over nor taken away, the way back of the transfer before is gone, and the transfer that was refused is the one that took it.
//!
//! The tests keep the way back as `settings_transfer::apply` does (`Order::Inside`: in `edit`, before anything of the writing is done) and in the step that the writer makes last (`Order::Staged`), and show that every refusal
//! that the writer knows before the replacement (a disk that fills, a read-only file, a folder where the copy is kept, a file that the agent saved meanwhile) leaves the way back before whole in the second order and costs
//! it in the first when a program has the new one open. The refusal of the replacement itself is the one that no order takes out: it is told, and the way back before is lost in it only when a program holds the new one as
//! well (a Windows test holds both for real, and another runs the same through the real transfer).

use super::*;
use crate::atomic_file::kit::{DISK_FULL, WRITE_CUT, WriteCut};
use crate::atomic_file::{self, Mode};
use crate::testkit::scratch::{Scratch, names_in};

/// The settings as they are, what a transfer makes of them, and what the agent saves of its own meanwhile.
const BEFORE: &str = "theme = \"dark\"\nui_scale = 100\n";
const AFTER: &str = "theme = \"nord\"\nui_scale = 110\n";
const SAVED: &str = "theme = \"dark\"\nui_scale = 100\nmodel = \"sonnet\"\n";
/// What the copy beside the settings holds when they were changed before: the file as it was before the first change.
const FIRST_COPY: &str = "theme = \"light\"\n";
/// The way back of the transfer before this one, and the one that this one keeps.
const EARLIER: &str = "{\"version\":1,\"items\":[\"the transfer before\"]}";
const KEPT: &str = "{\"version\":1,\"items\":[\"this transfer\"]}";
const RECORD: &str = "settings-transfer-undo.json";
const COPY: &str = "config.toml.cursio-backup";

/// What a transfer keeps of the way back: the way back of the transfer before it, as it was (none where there was none), and its own.
#[derive(Debug)]
struct Kept {
    earlier: Option<Vec<u8>>,
    text: String,
}

/// The way back of a transfer, kept as `apply::keep_the_way_back` keeps it: in a file of its own in the state folder, whole (`atomic_file::write`), over the one that is there, which is read first for the give-back.
fn keep(record: &Path, text: &str) -> Result<Kept, String> {
    let earlier = match std::fs::read(record) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("cannot keep how to take it back: {error}")),
    };
    atomic_file::write(record, text.as_bytes(), Mode::Usual).map_err(|error| format!("cannot keep how to take it back: {error}"))?;
    Ok(Kept { earlier, text: text.to_string() })
}

/// A way back that was kept for a change that was refused, given back as `apply::give_back` gives it: only while it is the one that was kept, the earlier one is written over it, and where that cannot be it is taken away.
/// What stops both is the answer.
fn give_back(record: &Path, kept: &Kept) -> Result<(), String> {
    match std::fs::read(record) {
        Ok(now) if now == kept.text.as_bytes() => {}
        Ok(_) => return Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.to_string()),
    }
    if let Some(earlier) = &kept.earlier
        && atomic_file::write(record, earlier, Mode::Usual).is_ok()
    {
        return Ok(());
    }
    match std::fs::remove_file(record) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
        _ => Ok(()),
    }
}

/// The next write on this thread lets `skip` writes go through, and is then cut: the new file keeps `kept` bytes and the disk says that it is full.
fn cut_after(skip: usize, kept: u64) {
    WRITE_CUT.with(|slot| slot.set(Some(WriteCut { skip, kept, code: DISK_FULL })));
}

/// Whether a write met the cut (and took it): a cut that no write reached shows nothing, and is taken off so that it is not met by whatever comes next.
fn was_met() -> bool {
    WRITE_CUT.with(std::cell::Cell::take).is_none()
}

/// The file made read only (`on`) or writable again.
fn read_only(path: &Path, on: bool) {
    let mut permissions = std::fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(on);
    std::fs::set_permissions(path, permissions).unwrap();
}

/// A file that another program holds as a scanner does: others may read it, and none may write it, put another file over it or take it away.
#[cfg(windows)]
fn hold_for_reading(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    const FILE_SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path).unwrap()
}

/// Another program that has the way back open (Windows: a real handle, which lets the file be read and neither written over nor taken away for as long as this lives). A Unix lets a file go whatever is open, so there it holds
/// nothing, and what a hold does to the put-back (it cannot be written) is made by `grab_at_give_back`.
struct Scanner {
    #[cfg(windows)]
    _open: std::fs::File,
}

impl Scanner {
    fn at(record: &Path) -> Scanner {
        #[cfg(not(windows))]
        let _ = record;
        Scanner {
            #[cfg(windows)]
            _open: hold_for_reading(record),
        }
    }
}

/// A program that has the new way back open when the transfer that was refused gives back the one before it. Where no program can hold a file (a Unix) the write that puts the earlier one back is the one that the disk refuses,
/// and the new one is taken away: the earlier one is gone all the same.
fn grab_at_give_back(record: &Path) -> Scanner {
    #[cfg(not(windows))]
    cut_after(0, 0);
    Scanner::at(record)
}

/// Where the transfer keeps its way back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    /// Inside `edit`, before any of the writing is done: how `settings_transfer::apply` keeps it.
    Inside,
    /// In the step that the writer makes last, right before the replacement.
    Staged,
}

/// What one try of a transfer came to.
#[derive(Debug)]
struct Went {
    wrote: Result<Wrote, String>,
    /// The way back that the try kept, and what it took the place of: none where it did not get so far.
    kept: Option<Kept>,
    /// What stopped the way back before from being given back, as the give-back tells it.
    stuck: Option<String>,
    /// Whether the write that the test cut was reached (true where none was cut).
    cut_met: bool,
}

/// A folder with the settings in it, a state folder with the way back of an earlier transfer, and the copy that an earlier change of the settings left.
struct Scene {
    config: PathBuf,
    record: PathBuf,
    copy: PathBuf,
    _scratch: Scratch,
}

impl Scene {
    /// `changed_before`: the settings were changed by a transfer before, so the first copy of them is there already. Where not, this change makes it (the way back that is in the state folder is the one of a transfer to another file).
    fn new(name: &str, changed_before: bool) -> Scene {
        let scratch = Scratch::new(name);
        let root = scratch.create().to_path_buf();
        let (home, state) = (root.join("home"), root.join("state"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&state).unwrap();
        let scene = Scene { config: home.join("config.toml"), record: state.join(RECORD), copy: home.join(COPY), _scratch: scratch };
        std::fs::write(&scene.config, BEFORE).unwrap();
        std::fs::write(&scene.record, EARLIER).unwrap();
        if changed_before {
            std::fs::write(&scene.copy, FIRST_COPY).unwrap();
        }
        scene
    }

    fn home(&self) -> &Path {
        self.config.parent().unwrap()
    }

    fn settings(&self) -> String {
        std::fs::read_to_string(&self.config).unwrap()
    }

    fn record(&self) -> Option<String> {
        std::fs::read_to_string(&self.record).ok()
    }

    fn copy(&self) -> Option<String> {
        std::fs::read_to_string(&self.copy).ok()
    }

    fn names(&self) -> Vec<String> {
        names_in(self.home())
    }

    /// A transfer of the settings to `AFTER`, with its way back kept as `order` says (`KEPT` over what is there). `copied` is what happens when the copy of the settings is made, `in_step` what happens in the step after the way back
    /// is kept (the second order alone), and `before_give_back` what happens when the writer is done and a way back that was kept for a refused change is about to be given back.
    fn transfer(&self, order: Order, copied: &mut dyn FnMut(), in_step: &mut dyn FnMut(), before_give_back: &mut dyn FnMut()) -> Went {
        let mut kept: Option<Kept> = None;
        let wrote = match order {
            Order::Inside => rewrite_staging(
                &self.config,
                |_| {
                    kept = Some(keep(&self.record, KEPT)?);
                    Ok(Some(AFTER.to_string()))
                },
                Backup::First,
                copied,
                None,
            ),
            Order::Staged => rewrite_staging(
                &self.config,
                |_| Ok(Some(AFTER.to_string())),
                Backup::First,
                copied,
                Some(&mut |_: &str| {
                    kept = Some(keep(&self.record, KEPT)?);
                    in_step();
                    Ok(())
                }),
            ),
        };
        let cut_met = was_met();
        let mut stuck = None;
        if !matches!(wrote, Ok(Wrote::Changed { .. }))
            && let Some(kept) = &kept
        {
            before_give_back();
            stuck = give_back(&self.record, kept).err();
        }
        // A cut that was set for the put-back and that nothing reached is not left for the next write of the thread.
        let _ = was_met();
        Went { wrote, kept, stuck, cut_met }
    }

    /// The same transfer with nothing in its way.
    fn transfer_plain(&self, order: Order) -> Went {
        self.transfer(order, &mut || {}, &mut || {}, &mut || {})
    }

    /// One try of the transfer that is refused for `late`, on settings that were not changed before, with its way back kept as `order` says. `grabbed`: a program has the new way back open when the one before it would be given back
    /// (in the second order the way back is never touched, so there it holds the one that is there, from the start).
    fn refused(&self, late: Late, order: Order, grabbed: bool) -> Went {
        // The first order writes its way back before anything else, so the new settings are written second.
        let ahead = usize::from(order == Order::Inside);
        match late {
            Late::NewFile => cut_after(ahead, 0),
            Late::TheCopy => cut_after(ahead + 1, 0),
            Late::ReadOnly => read_only(&self.config, true),
            Late::FolderAtTheCopy => std::fs::create_dir(&self.copy).unwrap(),
            Late::SavedWhileCopying => {}
        }
        let mut program = (grabbed && order == Order::Staged).then(|| Scanner::at(&self.record));
        let went = self.transfer(
            order,
            &mut || {
                if matches!(late, Late::SavedWhileCopying) {
                    std::fs::write(&self.config, SAVED).unwrap();
                }
            },
            &mut || {},
            &mut || {
                if grabbed {
                    program = Some(grab_at_give_back(&self.record));
                }
            },
        );
        if matches!(late, Late::ReadOnly) {
            read_only(&self.config, false);
        }
        drop(program);
        went
    }
}

/// A refusal that the writer makes after `edit` has returned and before the replacement, and how the test makes it.
#[derive(Clone, Copy, Debug)]
enum Late {
    /// The disk is full when the new settings are written beside the file.
    NewFile,
    /// The disk is full when the copy of the settings as they were is made.
    TheCopy,
    /// The settings file is read only.
    ReadOnly,
    /// A folder stands where the copy is kept.
    FolderAtTheCopy,
    /// The agent saves its own settings while the copy is made.
    SavedWhileCopying,
}

const LATE: [Late; 5] = [Late::NewFile, Late::TheCopy, Late::ReadOnly, Late::FolderAtTheCopy, Late::SavedWhileCopying];

#[test]
fn a_refusal_that_comes_before_the_replacement_costs_the_way_back_before_it_when_it_was_kept_first_and_a_program_has_the_new_one_and_costs_nothing_when_it_is_kept_last() {
    for late in LATE {
        for (order, grabbed) in [(Order::Inside, false), (Order::Inside, true), (Order::Staged, false), (Order::Staged, true)] {
            let why = format!("{late:?}, kept {}{}", if order == Order::Inside { "first" } else { "last" }, if grabbed { ", a program has the way back open" } else { "" });
            let scene = Scene::new("refused-late", false);
            let went = scene.refused(late, order, grabbed);
            assert!(went.cut_met, "{why}: the write was not cut, so this shows nothing");
            assert!(went.wrote.is_err(), "{why}: a change that was to be refused was made: {:?}", went.wrote);
            // What the person has is whole, and nothing of the change is left beside it.
            let expected = if matches!(late, Late::SavedWhileCopying) { SAVED } else { BEFORE };
            assert_eq!(scene.settings(), expected, "{why}: the settings are not as they were");
            let names: &[&str] = if matches!(late, Late::FolderAtTheCopy) { &["config.toml", COPY] } else { &["config.toml"] };
            assert_eq!(scene.names(), names, "{why}: something of the change is left beside the settings");
            match order {
                Order::Inside => {
                    assert!(went.kept.is_some(), "{why}: the way back was kept before anything else, as a transfer does it");
                    if grabbed {
                        assert_ne!(scene.record().as_deref(), Some(EARLIER), "{why}: the way back of the transfer before is still there");
                        #[cfg(windows)]
                        assert!(went.stuck.is_some(), "{why}: a way back that could be neither put back nor taken away was told nowhere");
                    } else {
                        assert_eq!(scene.record().as_deref(), Some(EARLIER), "{why}: the way back before it was not given back");
                        assert_eq!(went.stuck, None, "{why}");
                    }
                }
                Order::Staged => {
                    assert!(went.kept.is_none(), "{why}: the step was made for a change that was refused before it");
                    assert_eq!(went.stuck, None, "{why}");
                    assert_eq!(scene.record().as_deref(), Some(EARLIER), "{why}: the way back before it was touched");
                }
            }
            if order == Order::Staged && !grabbed {
                // The cause is lifted, and the same transfer said again is made, once, from the settings as they are now.
                if matches!(late, Late::FolderAtTheCopy) {
                    std::fs::remove_dir(&scene.copy).unwrap();
                }
                let now = scene.settings();
                let again = scene.transfer_plain(Order::Staged);
                assert!(matches!(&again.wrote, Ok(Wrote::Changed { backup: Some(_) })), "{why}: said again, the transfer was not made: {:?}", again.wrote);
                assert_eq!(scene.settings(), AFTER, "{why}");
                assert_eq!(scene.record().as_deref(), Some(KEPT), "{why}: the way back is the transfer's own");
                assert_eq!(again.kept.as_ref().and_then(|kept| kept.earlier.as_deref()), Some(EARLIER.as_bytes()), "{why}: the way back that it took the place of is the one before it");
                assert_eq!(scene.copy().as_deref(), Some(now.as_str()), "{why}: the copy is the settings as they were");
                assert_eq!(scene.names(), ["config.toml", COPY], "{why}");
            }
        }
    }
}

#[test]
fn the_step_is_made_with_the_new_file_whole_beside_the_settings_and_their_copy_kept_and_before_the_settings_are_replaced() {
    let scene = Scene::new("the-step-sees", false);
    let mut seen = None;
    let wrote = rewrite_keeping_first_staged(
        &scene.config,
        |_| Ok(Some(AFTER.to_string())),
        |after| {
            let piece = scene.names().into_iter().find(|name| name.ends_with(".part")).map(|name| std::fs::read_to_string(scene.home().join(name)).unwrap());
            seen = Some((after.to_string(), scene.settings(), scene.copy(), piece));
            Ok(())
        },
    )
    .unwrap();
    let Wrote::Changed { backup: Some(backup) } = wrote else { panic!("{wrote:?}") };
    assert_eq!(std::fs::read_to_string(backup).unwrap(), BEFORE, "the copy that is said to be kept is the settings as they were");
    let (after, settings, copy, piece) = seen.expect("the step was made");
    assert_eq!(after, AFTER, "the step is given the text that takes the settings' place");
    assert_eq!(settings, BEFORE, "the settings are not replaced yet");
    assert_eq!(copy.as_deref(), Some(BEFORE), "the copy of the settings as they were is kept already");
    assert_eq!(piece.as_deref(), Some(AFTER), "the new file is whole on the disk beside the settings");
    assert_eq!(scene.settings(), AFTER);
    assert_eq!(scene.names(), ["config.toml", COPY]);
}

#[test]
fn a_change_that_makes_nothing_or_is_refused_by_its_edit_makes_no_step_and_a_file_that_is_not_there_is_made_after_it() {
    let scene = Scene::new("no-step", true);
    let nothing = rewrite_keeping_first_staged(&scene.config, |_| Ok(None), |_| panic!("the step was made for a change that makes nothing")).unwrap();
    assert_eq!(nothing, Wrote::Nothing);
    let refused = rewrite_keeping_first_staged(&scene.config, |_| Err("cannot".to_string()), |_| panic!("the step was made for a change that its edit refused"));
    assert!(refused.is_err());
    assert_eq!((scene.settings(), scene.record().as_deref(), scene.copy().as_deref()), (BEFORE.to_string(), Some(EARLIER), Some(FIRST_COPY)));
    // A file that is not there: it is made after the step, and not made where the step is refused.
    let new = scene.home().join("new.toml");
    let wrote = rewrite_keeping_first_staged(
        &new,
        |before| {
            assert_eq!(before, None);
            Ok(Some(AFTER.to_string()))
        },
        |_| Err("cannot keep how to take it back".to_string()),
    );
    let said = wrote.expect_err("a step that was refused was followed by a file");
    assert!(said.contains("new.toml") && said.contains("cannot keep how to take it back"), "{said}");
    assert!(!new.exists(), "a file was made for a change that was refused");
    assert_eq!(scene.names(), ["config.toml", COPY], "nothing is left beside the settings");
    let made = rewrite_keeping_first_staged(&new, |_| Ok(Some(AFTER.to_string())), |_| Ok(())).unwrap();
    assert_eq!(made, Wrote::Changed { backup: None });
    assert_eq!(std::fs::read_to_string(&new).unwrap(), AFTER);
}

#[test]
fn a_way_back_that_cannot_be_kept_refuses_the_change_before_anything_of_it_is_written_and_the_way_back_before_it_stays() {
    let scene = Scene::new("cannot-keep", true);
    // Windows: a program that is reading the way back holds it, and another cannot take its place. Elsewhere the disk is full for the write: the new settings are the first write of the transfer and the way back the second.
    let program = Scanner::at(&scene.record);
    #[cfg(not(windows))]
    cut_after(1, 0);
    let went = scene.transfer_plain(Order::Staged);
    assert!(went.cut_met, "the write was not cut, so this shows nothing");
    let said = went.wrote.as_ref().expect_err("a transfer whose way back could not be kept was made");
    assert!(said.contains("config.toml") && said.contains("cannot keep how to take it back"), "{said}");
    assert!(went.kept.is_none() && went.stuck.is_none(), "{went:?}");
    assert_eq!((scene.settings(), scene.record().as_deref(), scene.copy().as_deref()), (BEFORE.to_string(), Some(EARLIER), Some(FIRST_COPY)));
    assert_eq!(scene.names(), ["config.toml", COPY], "no new file is left beside the settings");
    assert_eq!(names_in(scene.record.parent().unwrap()), [RECORD], "nothing is left beside the way back");
    // The program lets go, and the transfer said again is made.
    drop(program);
    let again = scene.transfer_plain(Order::Staged);
    assert!(matches!(again.wrote, Ok(Wrote::Changed { .. })), "{again:?}");
    assert_eq!((scene.settings(), scene.record().as_deref()), (AFTER.to_string(), Some(KEPT)));
}

#[test]
fn an_agent_that_saves_its_settings_while_the_way_back_is_kept_is_not_written_over_and_the_way_back_before_is_given_back() {
    let scene = Scene::new("saved-in-the-step", true);
    let went = scene.transfer(Order::Staged, &mut || {}, &mut || std::fs::write(&scene.config, SAVED).unwrap(), &mut || {});
    let said = went.wrote.as_ref().expect_err("a file that the agent saved in the moment between was written over");
    assert!(said.contains("was changed by something else"), "{said}");
    assert!(went.kept.is_some(), "the step was made: the file is looked at once more after it");
    assert_eq!(went.stuck, None);
    assert_eq!(scene.record().as_deref(), Some(EARLIER), "the way back before it is given back");
    assert_eq!((scene.settings(), scene.copy().as_deref()), (SAVED.to_string(), Some(FIRST_COPY)), "what the agent saved stands, and the first copy is as it was");
    assert_eq!(scene.names(), ["config.toml", COPY]);
    // Said again, from the settings as the agent saved them.
    let again = scene.transfer_plain(Order::Staged);
    assert!(matches!(again.wrote, Ok(Wrote::Changed { .. })), "{again:?}");
    assert_eq!((scene.settings(), scene.record().as_deref()), (AFTER.to_string(), Some(KEPT)));
}

/// The new file of the settings, taken away from beside them: what a replacement that is refused after the step looks like on every system.
fn remove_the_new_file(scene: &Scene) {
    for name in scene.names().into_iter().filter(|name| name.ends_with(".part")) {
        std::fs::remove_file(scene.home().join(name)).unwrap();
    }
}

#[test]
fn a_replacement_that_is_refused_after_the_step_gives_the_way_back_before_it_back_and_the_transfer_said_again_is_made() {
    let scene = Scene::new("replacement-refused", true);
    let went = scene.transfer(Order::Staged, &mut || {}, &mut || remove_the_new_file(&scene), &mut || {});
    let said = went.wrote.as_ref().expect_err("a replacement whose new file was gone was made");
    assert!(said.contains("nothing was changed"), "{said}");
    assert!(went.kept.is_some(), "the step was made before the replacement that was refused");
    assert_eq!(went.stuck, None);
    assert_eq!(scene.record().as_deref(), Some(EARLIER), "the way back before it is given back");
    assert_eq!((scene.settings(), scene.copy().as_deref()), (BEFORE.to_string(), Some(FIRST_COPY)));
    assert_eq!(scene.names(), ["config.toml", COPY]);
    let again = scene.transfer_plain(Order::Staged);
    assert!(matches!(again.wrote, Ok(Wrote::Changed { .. })), "{again:?}");
    assert_eq!((scene.settings(), scene.record().as_deref()), (AFTER.to_string(), Some(KEPT)));
    assert_eq!(again.kept.as_ref().and_then(|kept| kept.earlier.as_deref()), Some(EARLIER.as_bytes()));
}

/// The one refusal that no order takes out: the replacement itself, after the way back was put in place. The way back before it is then lost only when a program has the new one open as well, and that is told.
#[test]
fn a_replacement_that_is_refused_after_the_step_while_a_program_has_the_new_way_back_open_costs_the_way_back_before_it_and_says_so() {
    let scene = Scene::new("replacement-refused-and-held", true);
    let mut program = None;
    let went = scene.transfer(Order::Staged, &mut || {}, &mut || remove_the_new_file(&scene), &mut || program = Some(grab_at_give_back(&scene.record)));
    assert!(went.wrote.is_err(), "{went:?}");
    assert!(went.cut_met && went.kept.is_some());
    drop(program);
    assert_eq!(scene.settings(), BEFORE, "the settings are as they were");
    assert_ne!(scene.record().as_deref(), Some(EARLIER), "the way back before it is lost");
    #[cfg(windows)]
    assert!(went.stuck.is_some(), "a way back that could be neither put back nor taken away was told nowhere");
    // The program lets go, and the transfer said again is made.
    let again = scene.transfer_plain(Order::Staged);
    assert!(matches!(again.wrote, Ok(Wrote::Changed { .. })), "{again:?}");
    assert_eq!((scene.settings(), scene.record().as_deref()), (AFTER.to_string(), Some(KEPT)));
}

#[cfg(windows)]
#[test]
fn a_settings_file_that_a_program_holds_is_refused_after_the_step_with_the_way_back_before_it_given_back_and_the_transfer_said_again_is_made() {
    let scene = Scene::new("settings-held", true);
    let program = hold_for_reading(&scene.config);
    let went = scene.transfer_plain(Order::Staged);
    let said = went.wrote.as_ref().expect_err("a file that a program holds was written over");
    assert!(said.contains("nothing was changed"), "{said}");
    assert!(went.kept.is_some() && went.stuck.is_none(), "{went:?}");
    assert_eq!(scene.record().as_deref(), Some(EARLIER), "the way back before it is given back");
    assert_eq!((scene.settings(), scene.copy().as_deref()), (BEFORE.to_string(), Some(FIRST_COPY)));
    assert_eq!(scene.names(), ["config.toml", COPY], "no new file is left beside the settings");
    drop(program);
    let again = scene.transfer_plain(Order::Staged);
    assert!(matches!(again.wrote, Ok(Wrote::Changed { .. })), "{again:?}");
    assert_eq!((scene.settings(), scene.record().as_deref()), (AFTER.to_string(), Some(KEPT)));
}

#[cfg(windows)]
#[test]
fn a_settings_file_and_a_new_way_back_that_programs_hold_are_the_loss_that_is_told_and_the_transfer_said_again_is_made() {
    let scene = Scene::new("both-held", true);
    let settings_held = hold_for_reading(&scene.config);
    let mut record_held = None;
    let went = scene.transfer(Order::Staged, &mut || {}, &mut || {}, &mut || record_held = Some(hold_for_reading(&scene.record)));
    assert!(went.wrote.is_err(), "{went:?}");
    assert!(went.stuck.is_some(), "a way back that could be neither put back nor taken away was told nowhere: {went:?}");
    assert_eq!(scene.settings(), BEFORE, "the settings are as they were");
    assert_eq!(scene.record().as_deref(), Some(KEPT), "what stays is the way back of the transfer that was refused, and that is what is told");
    assert_eq!(scene.names(), ["config.toml", COPY]);
    drop((settings_held, record_held));
    let again = scene.transfer_plain(Order::Staged);
    assert!(matches!(again.wrote, Ok(Wrote::Changed { .. })), "{again:?}");
    assert_eq!((scene.settings(), scene.record().as_deref()), (AFTER.to_string(), Some(KEPT)));
}

/// The same scenario through the real transfer (`settings_transfer::apply`), which keeps its way back in `edit`, before the writer does anything: a second transfer whose settings file a program holds so that the replacement
/// is refused after a wait, and a program that has the new way back open in that wait. The first transfer's way back is gone, and the refusal says that the one that stays is not the one that it was.
#[cfg(all(windows, feature = "gui"))]
mod through_the_transfer {
    use super::{hold_for_reading, names_in};
    use crate::settings_transfer::apply::{self, Fault};
    use crate::settings_transfer::fixtures_tests::{Place, doc_text};
    use crate::settings_transfer::preview::Preview;
    use std::time::{Duration, Instant};

    const FIRST_FILE: &str = "# the first file\ntheme = \"dark\"\nui_scale = 100\nlocal_note = \"first\"\n";
    const INCOMING: &str = "[appearance]\ntheme = \"nord\"\nui_scale = 110\n";
    const LATER: &str = "[appearance]\ntheme = \"nord\"\nui_scale = 125\n";
    const WAY_BACK: &str = "settings-transfer-undo.json";

    fn preview(text: &str, place: &Place) -> Preview {
        Preview::build(&doc_text(text, "mac"), place.text().as_deref(), None).expect("the file is previewed")
    }

    /// A second transfer that is refused after its way back was kept, with the settings held so that the replacement waits and is then refused. `grab`: a program opens the new way back as soon as it is there, and holds it.
    /// Gives what the transfer said, the way back of the first transfer, and what is kept now.
    fn second_transfer_refused(grab: bool) -> (Result<apply::Applied, Fault>, String, Option<String>, Place) {
        let place = Place::new(Some(FIRST_FILE));
        apply::apply_in(&place.config, &place.data, &preview(INCOMING, &place)).expect("the first transfer is made");
        let record = place.data.join(WAY_BACK);
        let first = std::fs::read_to_string(&record).expect("the first transfer kept a way back");
        let later = preview(LATER, &place);
        let settings_held = hold_for_reading(&place.config);
        let watcher = grab.then(|| {
            let (record, first) = (record.clone(), first.clone());
            std::thread::spawn(move || {
                let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
                loop {
                    if std::fs::read_to_string(&record).is_ok_and(|now| now != first) {
                        return hold_for_reading(&record);
                    }
                    assert!(Instant::now() < until, "the transfer never kept a way back of its own");
                    std::thread::sleep(Duration::from_millis(1));
                }
            })
        });
        let result = apply::apply_in(&place.config, &place.data, &later);
        let record_held = watcher.map(|watcher| watcher.join().expect("the program that holds the new way back saw it"));
        let kept = std::fs::read_to_string(&record).ok();
        drop((settings_held, record_held));
        (result, first, kept, place)
    }

    #[test]
    fn a_second_transfer_that_is_refused_late_leaves_the_way_back_of_the_first_unless_a_program_has_the_new_one_open_and_then_it_says_so() {
        let (result, first, kept, place) = second_transfer_refused(false);
        let Err(Fault::Words(said)) = result else { panic!("a transfer that was refused is told in words: {result:?}") };
        assert!(said.contains("nothing was changed") && !said.contains("could not be taken away"), "{said}");
        assert_eq!(kept.as_deref(), Some(first.as_str()), "the way back of the first transfer is given back");
        assert_eq!(names_in(&place.data), [WAY_BACK]);
        let (result, first, kept, place) = second_transfer_refused(true);
        let Err(Fault::Words(said)) = result else { panic!("a transfer that was refused is told in words: {result:?}") };
        assert!(said.contains("nothing was changed") && said.contains("could not be taken away"), "the refusal says that what was kept for taking it back stays: {said}");
        assert_ne!(kept.as_deref(), Some(first.as_str()), "the way back of the first transfer is lost: what stays is the one of the transfer that was refused");
        assert!(apply::has_undo(&place.data), "and it is still there to be used");
    }
}
