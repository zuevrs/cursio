//! What the sweep of the parts (`part_sweep`) takes away and what it never touches. It is run against a disk that a test makes up, where what a name is and what the folder is can
//! change at the exact moment between two of the sweep's questions, and, on a Unix, against real folders of the test's own, where a link, a folder and a second name lie in the way.

use super::*;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};

/// A number that no process has: the numbers that the system gives do not reach it.
const GONE: u32 = 2_000_000_001;

/// What a folder is on the made-up disk (device and inode), and what another one is.
const FOLDER: (u64, u64) = (1, 100);
const ANOTHER_FOLDER: (u64, u64) = (1, 200);

/// The time at which the made-up disk is looked through.
fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000_000)
}

/// The name of a part that `keep_file` makes for a picture.
fn part(process: u32, n: u64) -> String {
    format!(".pasted-{process}-{n}.part")
}

/// What a part that a process which is gone left a while ago is, as `keep_file` makes one: what the sweep takes.
fn left() -> Look {
    Look { plain: true, ours: true, written: Some(now() - STALE_AFTER - Duration::from_secs(1)) }
}

/// A disk that is made up: what each name is, what the folder is at each question, which processes are there, and what the sweep asked and took.
struct Pretend {
    /// What `folder` answers at each question, the first answer first, and the last one again at every question after.
    folders: RefCell<VecDeque<Option<(u64, u64)>>>,
    looks: RefCell<BTreeMap<String, Look>>,
    running: BTreeSet<u32>,
    listed: Cell<usize>,
    asked_most: Cell<usize>,
    looked: RefCell<Vec<String>>,
    taken: RefCell<Vec<String>>,
    /// Done to the disk once, as soon as the sweep has the names: what changes between the listing and the look.
    after_listing: RefCell<Option<Box<dyn Fn(&Pretend)>>>,
}

impl Pretend {
    fn new(folders: &[Option<(u64, u64)>], names: impl IntoIterator<Item = (String, Look)>) -> Pretend {
        Pretend {
            folders: RefCell::new(folders.iter().copied().collect()),
            looks: RefCell::new(names.into_iter().collect()),
            running: BTreeSet::new(),
            listed: Cell::new(0),
            asked_most: Cell::new(0),
            looked: RefCell::default(),
            taken: RefCell::default(),
            after_listing: RefCell::new(None),
        }
    }

    /// What was taken away, sorted.
    fn taken(&self) -> Vec<String> {
        let mut taken = self.taken.borrow().clone();
        taken.sort();
        taken
    }
}

impl Ground for Pretend {
    fn folder(&self, _: &Path) -> Option<(u64, u64)> {
        let mut answers = self.folders.borrow_mut();
        let answer = if answers.len() > 1 { answers.pop_front() } else { answers.front().copied() };
        answer.flatten()
    }

    /// Every name there is, whatever it looks like: the sweep does not lean on what the real disk leaves out.
    fn names(&self, _: &Path, most: usize) -> Vec<String> {
        self.listed.set(self.listed.get() + 1);
        self.asked_most.set(most);
        let names: Vec<String> = self.looks.borrow().keys().take(most).cloned().collect();
        if let Some(doing) = self.after_listing.borrow_mut().take() {
            doing(self);
        }
        names
    }

    fn look(&self, _: &Path, name: &str) -> Option<Look> {
        self.looked.borrow_mut().push(name.to_string());
        self.looks.borrow().get(name).copied()
    }

    fn take_away(&self, _: &Path, name: &str) -> bool {
        self.taken.borrow_mut().push(name.to_string());
        self.looks.borrow_mut().remove(name);
        true
    }

    fn is_running(&self, process: u32) -> bool {
        self.running.contains(&process)
    }
}

#[test]
fn a_name_is_the_name_of_a_part_when_keep_file_makes_it_to_the_letter_and_never_otherwise() {
    for (name, process) in [
        (".pasted-123-4.part", 123),
        (".shot-7-0.part", 7),
        (".my-photo_2-4242-18446744073709551615.part", 4242),
        (".r\u{e9}sum\u{e9}-9-1.part", 9),
        (".pasted-4294967295-1.part", u32::MAX),
    ] {
        assert_eq!(process_of(name), Some(process), "{name}");
    }
    for name in [
        "",
        ".",
        ".part",
        ".pasted.part",
        ".pasted-1.part",
        ".pasted--1.part",
        ".-5-1.part",
        "pasted-5-1.part",
        ".pasted-5-1",
        ".pasted-5-1.partial",
        ".pasted-5-1.part.part",
        ".pasted-5-1.PART",
        ".pasted-05-1.part",
        ".pasted-5-01.part",
        ".pasted-+5-1.part",
        ".pasted-5-+1.part",
        ".pasted-x-1.part",
        ".pasted-5-x.part",
        ".pasted-4294967296-1.part",
        ".pasted-5-18446744073709551616.part",
        ".my photo-5-1.part",
        ".my.photo-5-1.part",
        ".a/b-5-1.part",
        ".pasted-\u{ff15}-1.part",
        ".pasted-5-1 .part",
        ".pasted-5- 1.part",
    ] {
        assert_eq!(process_of(name), None, "{name:?}");
    }
}

#[test]
fn a_part_goes_when_its_process_is_gone_and_it_is_an_old_plain_file_of_ours_and_every_other_name_stays() {
    let (me, there) = (std::process::id(), 424_242);
    let mut disk = Pretend::new(&[Some(FOLDER)], []);
    disk.running.insert(there);
    let goes = [part(GONE, 0), format!(".shot-{GONE}-7.part"), format!(".r\u{e9}sum\u{e9}-{GONE}-1.part")];
    for name in &goes {
        disk.looks.borrow_mut().insert(name.clone(), left());
    }
    let stays = [
        (part(me, 1), left(), "a part of this process: its keeping may be going on"),
        (part(there, 1), left(), "a part of a process that is there"),
        (part(GONE, 2), Look { written: Some(now() - Duration::from_secs(60)), ..left() }, "written a minute ago"),
        (part(GONE, 3), Look { written: Some(now() - STALE_AFTER + Duration::from_secs(1)), ..left() }, "a second short of the time"),
        (part(GONE, 4), Look { written: None, ..left() }, "no time"),
        (part(GONE, 5), Look { written: Some(now() + Duration::from_secs(3600)), ..left() }, "a time that is yet to come"),
        (part(GONE, 6), Look { plain: false, ..left() }, "a link, a folder or a device"),
        (part(GONE, 7), Look { ours: false, ..left() }, "a file that is not what keep_file makes"),
    ];
    for (name, look, _) in &stays {
        disk.looks.borrow_mut().insert(name.clone(), *look);
    }
    let others = [
        ".pasted.part".to_string(),
        ".pasted-1.part".to_string(),
        format!("pasted-{GONE}-1.part"),
        format!(".pasted-{GONE}-1.partial"),
        format!(".pasted-0{GONE}-1.part"),
        format!(".a b-{GONE}-1.part"),
        format!(".a.b-{GONE}-1.part"),
        ".notes".to_string(),
        "pasted-0123.png".to_string(),
    ];
    for name in &others {
        disk.looks.borrow_mut().insert(name.clone(), left());
    }

    assert_eq!(sweep(Path::new("kept"), &disk, now()), goes.len());
    let mut wanted = goes.to_vec();
    wanted.sort();
    assert_eq!(disk.taken(), wanted, "the parts of a process that is gone, and only those");
    for (name, _, why) in &stays {
        assert!(disk.looks.borrow().contains_key(name), "{name} stays: {why}");
    }
    for name in &others {
        assert!(disk.looks.borrow().contains_key(name), "{name} stays: it is no part's name");
        assert!(!disk.looked.borrow().contains(name), "{name}: nothing is asked of the disk about a name that is no part's");
    }
}

#[test]
fn a_folder_that_is_not_the_persons_own_is_not_looked_through() {
    let disk = Pretend::new(&[None], [(part(GONE, 0), left())]);
    assert_eq!(sweep(Path::new("kept"), &disk, now()), 0);
    assert_eq!(disk.listed.get(), 0, "its names are not even listed");
    assert!(disk.taken().is_empty());
}

#[test]
fn a_folder_that_is_put_in_the_place_of_the_listed_one_is_left_alone_from_then_on() {
    for (answers, goes, why) in [
        (vec![Some(FOLDER), Some(ANOTHER_FOLDER)], 0, "put in its place before the first part is taken"),
        (vec![Some(FOLDER), Some(FOLDER), Some(ANOTHER_FOLDER)], 1, "put in its place after the first part"),
        (vec![Some(FOLDER), None], 0, "no longer a folder of the person's own"),
    ] {
        let disk = Pretend::new(&answers, (0..3).map(|n| (part(GONE, n), left())));
        assert_eq!(sweep(Path::new("kept"), &disk, now()), goes, "{why}");
        assert_eq!(disk.taken().len(), goes, "{why}");
        assert_eq!(disk.looks.borrow().len(), 3 - goes, "{why}: the rest is as it was");
    }
}

#[test]
fn a_name_that_changed_after_the_listing_is_what_it_is_now_and_one_that_went_is_no_error() {
    let disk = Pretend::new(&[Some(FOLDER)], (0..3).map(|n| (part(GONE, n), left())));
    *disk.after_listing.borrow_mut() = Some(Box::new(|disk| {
        disk.looks.borrow_mut().insert(part(GONE, 0), Look { plain: false, ..left() });
        disk.looks.borrow_mut().remove(&part(GONE, 1));
    }));
    assert_eq!(sweep(Path::new("kept"), &disk, now()), 1);
    assert_eq!(disk.taken(), vec![part(GONE, 2)], "only the one that is still a part");
    assert!(disk.looks.borrow().contains_key(&part(GONE, 0)), "what took the place of a part is not taken");
}

#[test]
fn a_look_names_at_most_look_at_names_and_takes_at_most_most_taken_parts() {
    let kept = 44;
    let disk = Pretend::new(&[Some(FOLDER)], (0..(MOST_TAKEN + kept) as u64).map(|n| (part(GONE, n), left())));
    assert_eq!(sweep(Path::new("kept"), &disk, now()), MOST_TAKEN);
    assert_eq!(disk.asked_most.get(), LOOK_AT, "the folder is asked for no more names than that");
    assert_eq!(disk.looks.borrow().len(), kept, "the rest waits for the next process");
}

#[test]
fn only_the_windows_own_folders_are_looked_through_and_each_of_them_once() {
    let own = [PathBuf::from("/own/pasted"), PathBuf::from("/own/context")];
    let swept = Mutex::new(BTreeSet::new());
    let disk = Pretend::new(&[Some(FOLDER)], [(part(GONE, 0), left())]);
    // The disk's time is not the clock's: what the sweep takes is not the question here, how often and where it looks is.
    let looks = || disk.listed.get();

    sweep_once_among(Path::new("/elsewhere/pasted"), &own, &swept, &disk);
    sweep_once_among(Path::new("/own"), &own, &swept, &disk);
    assert_eq!(looks(), 0, "a folder that the window did not make for itself is not looked through");
    assert!(swept.lock().unwrap().is_empty());

    sweep_once_among(Path::new("/own/pasted"), &own, &swept, &disk);
    assert_eq!(looks(), 1);
    sweep_once_among(Path::new("/own/pasted"), &own, &swept, &disk);
    sweep_once_among(Path::new("/own/pasted/"), &own, &swept, &disk);
    assert_eq!(looks(), 1, "the same folder is not looked through again in this process");

    sweep_once_among(Path::new("/own/context"), &own, &swept, &disk);
    assert_eq!(looks(), 2, "and the other one of the window's own is looked through once");

    // A folder that was refused (it is not the person's own, or the system tells no identity) is not asked again either.
    let refused = Pretend::new(&[None], [(part(GONE, 0), left())]);
    let swept = Mutex::new(BTreeSet::new());
    sweep_once_among(Path::new("/own/pasted"), &own, &swept, &refused);
    sweep_once_among(Path::new("/own/pasted"), &own, &swept, &refused);
    assert_eq!(swept.lock().unwrap().len(), 1);
    assert_eq!(refused.listed.get(), 0);
}

/// Where the system tells no identity of a file (Windows), the sweep is off: nothing is looked through, and a part that lies there stays, however old it is. This is what keeps
/// the sweep from a folder that cannot be told from one that took its place; it is turned on there only with a way to tell them.
#[cfg(windows)]
#[test]
fn nothing_is_looked_through_where_the_system_tells_no_identity_of_a_folder() {
    let scratch = crate::testkit::scratch::Scratch::new("part-sweep-off");
    let dir = scratch.create().to_path_buf();
    std::fs::write(dir.join(part(GONE, 0)), b"a part").unwrap();
    assert_eq!(Disk.folder(&dir), None);
    assert_eq!(sweep(&dir, &Disk, SystemTime::now() + STALE_AFTER * 2), 0);
    assert!(dir.join(part(GONE, 0)).exists());
}

/// The sweep on real folders: a Unix tells what a folder is on the disk, and has links, second names and modes that a made-up disk can only pretend.
#[cfg(unix)]
mod on_disk {
    use super::*;
    use crate::testkit::scratch::{Made, Scratch};
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    const HOUR: Duration = Duration::from_secs(3600);

    /// A folder of the test's own that nobody else can enter, as the window's folders are.
    fn make_folder(path: &Path) {
        std::fs::create_dir_all(path).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
    }

    /// A file as `keep_file` makes a part (mode `0600`), written `ago` ago.
    fn plant(dir: &Path, name: &str, ago: Duration) -> PathBuf {
        let path = dir.join(name);
        let file = std::fs::File::create(&path).unwrap();
        file.set_modified(SystemTime::now() - ago).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        path
    }

    /// Whether there is anything at `path`, a link that points nowhere included.
    fn is_there(path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok()
    }

    /// The real disk with something done to it between two of the sweep's questions.
    struct Interfered {
        after_names: RefCell<Option<Box<dyn FnOnce()>>>,
        after_look: RefCell<Option<Box<dyn FnOnce()>>>,
    }

    impl Interfered {
        fn new(after_names: Option<Box<dyn FnOnce()>>, after_look: Option<Box<dyn FnOnce()>>) -> Interfered {
            Interfered { after_names: RefCell::new(after_names), after_look: RefCell::new(after_look) }
        }
    }

    impl Ground for Interfered {
        fn folder(&self, dir: &Path) -> Option<(u64, u64)> {
            Disk.folder(dir)
        }

        fn names(&self, dir: &Path, most: usize) -> Vec<String> {
            let names = Disk.names(dir, most);
            if let Some(doing) = self.after_names.borrow_mut().take() {
                doing();
            }
            names
        }

        fn look(&self, dir: &Path, name: &str) -> Option<Look> {
            let look = Disk.look(dir, name);
            if let Some(doing) = self.after_look.borrow_mut().take() {
                doing();
            }
            look
        }

        fn take_away(&self, dir: &Path, name: &str) -> bool {
            Disk.take_away(dir, name)
        }

        fn is_running(&self, process: u32) -> bool {
            Disk.is_running(process)
        }
    }

    #[test]
    fn on_a_real_folder_only_the_old_parts_of_gone_processes_that_are_ours_go() {
        let (scratch, elsewhere) = (Scratch::new("part-sweep-real"), Scratch::new("part-sweep-elsewhere"));
        let dir = scratch.create().to_path_buf();
        let outside = elsewhere.create().to_path_buf();
        let goes = [plant(&dir, &part(GONE, 0), HOUR), plant(&dir, &format!(".shot-{GONE}-1.part"), HOUR)];

        let parent = std::os::unix::process::parent_id();
        let mut stays = vec![
            // The numbers that are no process of anyone's, or of a process that cannot be asked after, are taken to be there.
            plant(&dir, &part(std::process::id(), 5), HOUR),
            plant(&dir, &part(parent, 1), HOUR),
            plant(&dir, &part(0, 1), HOUR),
            plant(&dir, &part(u32::MAX, 1), HOUR),
            plant(&dir, &part(GONE, 2), Duration::from_secs(30)),
            plant(&dir, ".notes", HOUR),
            plant(&dir, "pasted-0123.png", HOUR),
            plant(&dir, &format!("pasted-{GONE}-3.part"), HOUR),
        ];
        // A file that a person made by hand, which the others can read.
        let by_hand = plant(&dir, &part(GONE, 4), HOUR);
        std::fs::set_permissions(&by_hand, std::fs::Permissions::from_mode(0o644)).unwrap();
        stays.push(by_hand);
        // A second name of a file that lies elsewhere.
        let linked = plant(&dir, &part(GONE, 5), HOUR);
        std::fs::hard_link(&linked, outside.join("second-name")).unwrap();
        stays.push(linked);
        // A link to a file that lies elsewhere, and what is at the end of it.
        let precious = outside.join("precious");
        std::fs::write(&precious, b"the person's file").unwrap();
        let link = dir.join(part(GONE, 6));
        symlink(&precious, &link).unwrap();
        stays.push(link);
        // A folder that has the name of a part, with a part in it.
        let folder = dir.join(part(GONE, 7));
        make_folder(&folder);
        let inside = plant(&folder, &part(GONE, 8), HOUR);
        stays.push(folder);
        stays.push(inside);

        assert_eq!(sweep(&dir, &Disk, SystemTime::now()), goes.len());
        for part in &goes {
            assert!(!is_there(part), "{part:?} went");
        }
        for name in &stays {
            assert!(is_there(name), "{name:?} stays");
        }
        assert_eq!(std::fs::read(&precious).unwrap(), b"the person's file");
        assert_eq!(std::fs::read_link(dir.join(part(GONE, 6))).unwrap(), precious);
    }

    #[test]
    fn the_real_disk_lists_only_names_that_may_be_parts_and_no_more_of_them_than_it_is_asked_for() {
        let scratch = Scratch::new("part-sweep-names");
        let dir = scratch.create().to_path_buf();
        for n in 0..30 {
            plant(&dir, &part(GONE, n), HOUR);
        }
        for other in [".notes", "pasted-1.png", ".pasted-1-2.partial", "pasted-1-2.part"] {
            plant(&dir, other, HOUR);
        }
        let all = Disk.names(&dir, LOOK_AT);
        assert_eq!(all.len(), 30, "the names that begin with a dot and end in .part, and no other: {all:?}");
        assert!(Disk.names(&dir, 10).len() <= 10, "no more names are looked at than are asked for");
        assert!(Disk.names(&dir.join("not-made"), LOOK_AT).is_empty(), "a folder that cannot be read has no names");
    }

    #[test]
    fn a_folder_that_is_a_link_or_that_others_can_enter_is_not_looked_through() {
        let scratch = Scratch::new("part-sweep-folders");
        let base = scratch.create().to_path_buf();
        let (real, open) = (base.join("real"), base.join("open"));
        make_folder(&real);
        make_folder(&open);
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();
        let link = base.join("link");
        symlink(&real, &link).unwrap();
        let (in_real, in_open) = (plant(&real, &part(GONE, 0), HOUR), plant(&open, &part(GONE, 0), HOUR));

        assert_eq!(sweep(&link, &Disk, SystemTime::now()), 0, "a link to a folder");
        assert_eq!(sweep(&open, &Disk, SystemTime::now()), 0, "a folder that the group and the others can enter");
        assert_eq!(sweep(&base.join("not-made"), &Disk, SystemTime::now()), 0, "a folder that is not there");
        assert!(is_there(&in_real) && is_there(&in_open));
        assert_eq!(sweep(&real, &Disk, SystemTime::now()), 1, "the same part, in the person's own folder");
        assert!(!is_there(&in_real));
    }

    #[test]
    fn a_folder_that_is_put_in_the_place_of_the_listed_one_is_left_alone_on_a_real_disk() {
        let scratch = Scratch::new("part-sweep-swap");
        let base = scratch.create().to_path_buf();
        let elsewhere = base.join("elsewhere");
        make_folder(&elsewhere);
        let in_elsewhere = plant(&elsewhere, &part(GONE, 0), HOUR);
        for by_a_link in [true, false] {
            let (dir, aside) = (base.join(format!("kept-{by_a_link}")), base.join(format!("aside-{by_a_link}")));
            make_folder(&dir);
            let listed = plant(&dir, &part(GONE, 0), HOUR);
            let swap: Box<dyn FnOnce()> = {
                let (dir, aside, elsewhere) = (dir.clone(), aside.clone(), elsewhere.clone());
                Box::new(move || {
                    std::fs::rename(&dir, &aside).unwrap();
                    if by_a_link {
                        symlink(&elsewhere, &dir).unwrap();
                    } else {
                        make_folder(&dir);
                        plant(&dir, &part(GONE, 0), HOUR);
                    }
                })
            };
            let ground = Interfered::new(Some(swap), None);
            assert_eq!(sweep(&dir, &ground, SystemTime::now()), 0, "put in its place by a link: {by_a_link}");
            assert!(is_there(&aside.join(listed.file_name().unwrap())), "the folder that was listed is as it was");
            assert!(is_there(&dir.join(part(GONE, 0))), "and so is what stands in its place");
            assert!(is_there(&in_elsewhere));
        }
    }

    #[test]
    fn a_part_that_is_made_a_link_or_a_folder_after_it_was_looked_at_costs_nothing_but_its_name() {
        let (scratch, elsewhere) = (Scratch::new("part-sweep-late"), Scratch::new("part-sweep-late-elsewhere"));
        let (dir, outside) = (scratch.create().to_path_buf(), elsewhere.create().to_path_buf());
        let precious = outside.join("precious");
        std::fs::write(&precious, b"the person's file").unwrap();
        let folder_inside = outside.join("folder");
        make_folder(&folder_inside);
        std::fs::write(folder_inside.join("file"), b"the person's file in a folder").unwrap();

        // A link is put in the place of the part: the name goes, and not what the link points to.
        let part_one = plant(&dir, &part(GONE, 1), HOUR);
        let swap = Box::new({
            let (part, precious) = (part_one.clone(), precious.clone());
            move || {
                std::fs::remove_file(&part).unwrap();
                symlink(&precious, &part).unwrap();
            }
        });
        assert_eq!(sweep(&dir, &Interfered::new(None, Some(swap)), SystemTime::now()), 1);
        assert!(!is_there(&part_one) && precious.exists(), "the link went and the file that it pointed to did not");

        // A folder is put in its place: a file is taken away and a folder never is.
        let part_two = plant(&dir, &part(GONE, 2), HOUR);
        let swap = Box::new({
            let part = part_two.clone();
            move || {
                std::fs::remove_file(&part).unwrap();
                make_folder(&part);
                std::fs::write(part.join("kept"), b"in a folder").unwrap();
            }
        });
        assert_eq!(sweep(&dir, &Interfered::new(None, Some(swap)), SystemTime::now()), 0);
        assert_eq!(std::fs::read(part_two.join("kept")).unwrap(), b"in a folder");
        assert_eq!(std::fs::read(&precious).unwrap(), b"the person's file");
        assert!(folder_inside.join("file").exists());
    }

    #[test]
    fn the_first_keeping_into_a_folder_of_the_window_takes_the_parts_of_gone_processes_away_and_only_those() {
        let dir = super::super::super::context_dir();
        let mut files = Made::default();
        let first = super::super::super::keep_context_file(b"the folder is made by the first keeping", "sweep", "txt", &dir).unwrap();
        files.add(&first);
        let (gone, there) = (plant(&dir, &format!(".sweep-{GONE}-1.part"), HOUR), plant(&dir, &format!(".sweep-{}-1.part", std::os::unix::process::parent_id()), HOUR));
        files.add(&gone);
        files.add(&there);
        // This process has looked through the folder once already, at some keeping of some test: what is asked here is what the next keeping does the first time.
        forget(&dir);

        let kept = super::super::super::keep_context_file(b"the file of this keeping", "sweep", "txt", &dir).unwrap();
        files.add(&kept);
        assert!(!is_there(&gone), "the part that a process which is gone left");
        assert!(is_there(&there) && is_there(&first) && is_there(&kept), "a part of a process that is there, and the files that are kept");
        assert_eq!(std::fs::read(&kept).unwrap(), b"the file of this keeping");
    }
}
