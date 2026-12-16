//! A folder of its own for a Thread that has no project (`scratch_threads`).
//!
//! A Thread that began at the home folder, where no project is, worked in the home folder itself: its agent wrote its files among the person's own, and the Threads of one
//! day shared one place. With `scratch_threads` on (it is, until the file says otherwise) each such Thread gets a folder made for it under `scratch` in Cursio's data folder
//! (`~/.cursio/scratch/2026-11-23-0455-a1b2c3`) when it starts. A folder that has something in it stays when the Thread is closed, for the files that the agent wrote are
//! the person's; one that has nothing in it goes with the tab, and comes back if the tab does (`remake`). When the work grows into something real, `Turn into project` makes
//! the folder a project where it is (`workspace/thread_scratch.rs`): nothing moves, and the agent goes on in the same place.
//!
//! What stands here is the part that needs no window: where the folders are, which start gets one, how one is named and made, what it is called where its name is shown (two words:
//! the folder keeps its own name on the disk), and when one is taken away.

use crate::zone::{Unix, Zone};
use std::io;
use std::path::{Path, PathBuf};

/// The folder that holds the folders of the Threads: `scratch` in the data folder.
pub fn root() -> PathBuf {
    crate::config::data_dir().join("scratch")
}

/// The folder of a Thread that `dir` is, or is in: the first folder under `root` on the way to it. None for `root` itself and for a path that is not under it.
pub fn folder_of(root: &Path, dir: &Path) -> Option<PathBuf> {
    let relative = |root: &Path, dir: &Path| dir.strip_prefix(root).ok()?.components().next().map(|first| root.join(first));
    relative(root, dir).or_else(|| {
        let (root, dir) = (crate::os_fs::canonical(root).ok()?, crate::os_fs::canonical(dir).ok()?);
        relative(&root, &dir)
    })
}

/// Whether a Thread that is asked to start in `dir` starts where no project is: nowhere in particular (no folder given) or at the home folder, which is never a project.
/// A folder that a person went to is theirs, and a Thread there keeps to it.
pub fn at_home(dir: Option<&Path>, home: Option<&Path>) -> bool {
    match (dir, home) {
        (None, _) => true,
        (Some(dir), Some(home)) => dir == home || crate::projects::same_folder(dir, home),
        (Some(dir), None) => dir.as_os_str().is_empty(),
    }
}

/// The name of a Thread's folder: the date and the minute it was made at, as the clock of this computer says them, and a short id that tells two of one minute apart.
/// Sorted by name the folders are in the order they were made in.
pub fn folder_name(zone: &Zone, at: Unix, id: &str) -> String {
    let when = zone.civil(at);
    format!("{:04}-{:02}-{:02}-{:02}{:02}-{id}", when.year, when.month, when.day, when.hour, when.minute)
}

/// Six characters of 0 to 9 and a to f that nobody could guess and no two starts share: the program's own random keys, mixed with the place of the try.
fn short_id(attempt: u64) -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u64(attempt);
    hasher.write_u32(std::process::id());
    format!("{:06x}", hasher.finish() & 0x00ff_ffff)
}

/// Makes the folder of a new Thread under `root` (itself made when it is not there), for the person alone, and gives it back. A name that is taken is tried again with
/// another id.
pub fn make(root: &Path, zone: &Zone, at: Unix) -> io::Result<PathBuf> {
    std::fs::create_dir_all(root)?;
    let mut taken = None;
    for attempt in 0..16 {
        let dir = root.join(folder_name(zone, at, &short_id(attempt)));
        match std::fs::create_dir(&dir) {
            Ok(()) => {
                // A Windows folder under the person's profile is the person's already (`os_fs::Private` has no folder there).
                #[cfg(not(windows))]
                crate::os_fs::set_private(&dir, crate::os_fs::Private::Folder)?;
                return Ok(dir);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => taken = Some(error),
            Err(error) => return Err(error),
        }
    }
    Err(taken.unwrap_or_else(|| io::Error::from(io::ErrorKind::AlreadyExists)))
}

/// Takes the folder of a Thread away when nothing is in it, so that a tab that was opened and closed again with nothing said leaves none behind. A folder with anything in it
/// is left as it is, and so is a path that is no folder of a Thread (`folder_of`). Whether the folder was taken away.
pub fn tidy(root: &Path, dir: &Path) -> bool {
    folder_of(root, dir).is_some_and(|folder| std::fs::remove_dir(folder).is_ok())
}

/// Whether the folder of a Thread is there with nothing in it: what `tidy` leaves behind when a program of the Thread is still in the folder. A system that does not take away a folder that a program
/// works in (Windows) refuses until the program that was told to end has ended, and takes it away then. A folder with anything in it, one that is gone, and a path that is no folder of a Thread are not that.
pub fn left_empty(root: &Path, dir: &Path) -> bool {
    folder_of(root, dir).is_some_and(|folder| std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none()))
}

/// Makes the folder again when a tab that had it is brought back (`Reopen Closed Tab`) and it was taken away by `tidy`: only a folder of a Thread is made, and only where
/// none is.
pub fn remake(root: &Path, dir: &Path) {
    if !dir.exists() && folder_of(root, dir).is_some() {
        let _ = std::fs::create_dir_all(dir);
    }
}

// ---- two words for a folder ----------------------------------------------------------------------------------------------------------------------

/// What the name of a folder of a Thread says, as `folder_name` writes it: the minute the folder was made at, by the clock of the computer it was made on, and its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Made {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    /// The six digits of the id, as the number they write (24 bits).
    pub id: u32,
}

/// The date, the minute and the id that a folder's name has, or none for a name that `folder_name` never makes: a folder that a person made under the root keeps the name they gave it.
pub(crate) fn made_of(name: &str) -> Option<Made> {
    let bytes = name.as_bytes();
    // `2026-11-23-0455-a1b2c3`: the dashes stand where `folder_name` puts them, and what is between them is digits and, at the end, the digits of the id (0 to 9 and a to f, as `short_id` writes them).
    if bytes.len() != 22 || [4, 7, 10, 15].iter().any(|&at| bytes[at] != b'-') {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<i64> {
        let digits = name.get(from..to)?;
        if digits.bytes().all(|byte| byte.is_ascii_digit()) { digits.parse().ok() } else { None }
    };
    let (year, month, day, hour, minute) = (number(0, 4)?, number(5, 7)?, number(8, 10)?, number(11, 13)?, number(13, 15)?);
    let id = name.get(16..22).filter(|id| id.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))?;
    let real = (1..=12).contains(&month) && (1..=crate::zone::days_in_month(year, month)).contains(&day) && hour < 24 && minute < 60;
    real.then_some(Made { year, month, day, hour, minute, id: u32::from_str_radix(id, 16).ok()? })
}

/// What `dir` says of itself when it is a folder of a Thread: straight under `root`, with a name that `folder_name` makes. The root itself, a folder inside a Thread's folder, a folder
/// elsewhere and a folder of a person's own under the root (whose name `made_of` does not read) say nothing. The root is read as it is written and as the disk spells it (`/var` and `/private/var`).
pub(crate) fn made_in(root: &Path, dir: &Path) -> Option<Made> {
    let made = made_of(dir.file_name()?.to_str()?)?;
    let parent = dir.parent()?;
    (parent == root || crate::projects::same_folder(parent, root)).then_some(made)
}

/// `made_in` for a path as it is said to a person, the home folder written `~` (`~/.cursio/scratch/2026-11-26-1922-38f27d`): what the head, the chips and the lines of a Thread hold.
pub(crate) fn made_in_shown(root: &Path, home: Option<&Path>, shown: &str) -> Option<Made> {
    made_of(Path::new(shown).file_name()?.to_str()?)?;
    made_in(root, &crate::projects::expand_root(shown, home).unwrap_or_else(|| PathBuf::from(shown)))
}

/// The two words that stand for the folder of a Thread, where its name would be shown: a describing word and a thing, one of 256 each, picked by the six digits of the id (`eager-canyon`),
/// so that a folder is always called the same two words and two folders are almost never called alike. The folder keeps its name on the disk: the agents keep their sessions by it.
/// None where `dir` is no folder of a Thread (`made_in`), and then the folder's own name is what is shown.
pub fn display_name(dir: &Path) -> Option<String> {
    // Nearly every folder that is asked about is no Thread's, and its last part says so before the data folder is asked for.
    made_of(dir.file_name()?.to_str()?)?;
    display_name_in(&root(), dir)
}

/// `display_name` for a root that is given.
pub(crate) fn display_name_in(root: &Path, dir: &Path) -> Option<String> {
    made_in(root, dir).map(|made| words_of(made.id))
}

/// `display_name` for a path as it is said to a person (`made_in_shown`).
pub fn display_name_of_shown(shown: &str) -> Option<String> {
    made_of(Path::new(shown).file_name()?.to_str()?)?;
    made_in_shown(&root(), crate::procinfo::home().as_deref(), shown).map(|made| words_of(made.id))
}

/// When the folder of a Thread was made, in the words of a tip: `26 November, 19:22`, and the year after the month when it is not this year's. It is read from the folder's own name, so it is the clock of
/// the computer that made the folder; the year of now is the system's (in UTC: for a few hours at New Year a folder of the last minutes of the old year says its year, which is no harm). None where the path is no folder of a Thread.
pub fn made_words_of_shown(shown: &str) -> Option<String> {
    made_of(Path::new(shown).file_name()?.to_str()?)?;
    let made = made_in_shown(&root(), crate::procinfo::home().as_deref(), shown)?;
    Some(made_words(&made, crate::zone::civil_of_local(crate::limits::now()).year))
}

/// The date and the minute of `made` as a person reads them: the year is said when it is not `year_now`.
pub(crate) fn made_words(made: &Made, year_now: i64) -> String {
    let day = made.day;
    // Each month is a text of its own with the day in it, so that a language can give the month the case that follows a number (`26 ноября`), and the three-letter months of a message's date are no other row's.
    let date = match made.month {
        1 => tr_f!("{day} January", day = day),
        2 => tr_f!("{day} February", day = day),
        3 => tr_f!("{day} March", day = day),
        4 => tr_f!("{day} April", day = day),
        5 => tr_f!("{day} May", day = day),
        6 => tr_f!("{day} June", day = day),
        7 => tr_f!("{day} July", day = day),
        8 => tr_f!("{day} August", day = day),
        9 => tr_f!("{day} September", day = day),
        10 => tr_f!("{day} October", day = day),
        11 => tr_f!("{day} November", day = day),
        _ => tr_f!("{day} December", day = day),
    };
    let time = format!("{:02}:{:02}", made.hour, made.minute);
    if made.year == year_now { tr_f!("{date}, {time}", date = date, time = time) } else { tr_f!("{date} {year}, {time}", date = date, year = made.year, time = time) }
}

/// The two words of an id: the first of `ADJECTIVES` by the low byte and the high byte together, the second of `NOUNS` by the middle byte. 24 bits go to 16, and the high byte is folded into the low
/// one, so that two ids that differ in one byte alone never share a pair.
pub(crate) fn words_of(id: u32) -> String {
    let (first, second) = (((id >> 16) ^ id) & 0xff, (id >> 8) & 0xff);
    format!("{}-{}", ADJECTIVES[first as usize], NOUNS[second as usize])
}

// The words are data: 256 of each, none in both lists, plain lower case, so that a name is two of them with a hyphen between.

const ADJECTIVES: [&str; 256] = [
    "agile", "amber", "ample", "ancient", "apt", "arctic", "ardent", "astute",
    "autumn", "azure", "bold", "brave", "breezy", "bright", "brisk", "broad",
    "bronze", "bubbly", "burly", "busy", "calm", "candid", "careful", "cheery",
    "chilly", "civil", "clear", "clever", "cobalt", "cool", "copper", "cosmic",
    "cozy", "crisp", "curious", "dainty", "dapper", "deft", "dense", "devout",
    "direct", "dizzy", "dusty", "eager", "early", "earnest", "easy", "elated",
    "elfin", "epic", "even", "exact", "fair", "fancy", "feisty", "fertile",
    "fiery", "fine", "firm", "fleet", "fluent", "fond", "frank", "fresh",
    "frosty", "frugal", "gentle", "giddy", "glad", "golden", "grand", "great",
    "green", "hardy", "hasty", "hazel", "hearty", "honest", "humble", "hushed",
    "icy", "idle", "inky", "ivory", "jade", "jaunty", "jolly", "jovial",
    "joyful", "keen", "kind", "lanky", "lavish", "lazy", "leafy", "level",
    "light", "lilac", "linen", "lively", "lofty", "loyal", "lucid", "lucky",
    "lunar", "lush", "magic", "major", "mellow", "merry", "mild", "minty",
    "misty", "modest", "mossy", "mighty", "nifty", "nimble", "noble", "novel",
    "oaken", "olive", "onyx", "open", "opal", "orange", "pale", "patient",
    "peppy", "perky", "placid", "plain", "plucky", "polite", "proud", "pure",
    "quaint", "quick", "quiet", "rapid", "rare", "ready", "regal", "rich",
    "rosy", "round", "royal", "rustic", "sandy", "savvy", "scarlet", "serene",
    "sharp", "shiny", "silent", "silky", "silver", "sleek", "smart", "smooth",
    "snowy", "snug", "solar", "solid", "sonic", "spare", "spicy", "spry",
    "stable", "steady", "stoic", "stormy", "sturdy", "sunny", "super", "sweet",
    "swift", "tall", "tame", "tawny", "teal", "tender", "tidy", "tiny",
    "topaz", "tough", "true", "trusty", "ultra", "upbeat", "urban", "vast",
    "velvet", "verdant", "vivid", "vocal", "warm", "wary", "wavy", "wild",
    "windy", "wise", "witty", "woolly", "worthy", "young", "zany", "zealous",
    "zesty", "zippy", "brindle", "cheerful", "clean", "crimson", "daring", "dreamy",
    "fuzzy", "gifted", "gleeful", "handy", "happy", "hilly", "humming", "indigo",
    "jazzy", "lemon", "limber", "mauve", "mint", "nutty", "peachy", "plum",
    "pretty", "quirky", "roomy", "rowdy", "sage", "salty", "shady", "sincere",
    "spotty", "sprightly", "sterling", "stout", "sublime", "tangy", "toasty", "tonal",
    "umber", "unique", "vital", "whole", "wintry", "wooden", "yellow", "gallant",
];

const NOUNS: [&str; 256] = [
    "acorn", "anchor", "antler", "arch", "aspen", "atlas", "badger", "basin",
    "bay", "beacon", "beaver", "birch", "bison", "bluff", "boulder", "bramble",
    "breeze", "bridge", "brook", "buffalo", "cabin", "cactus", "canal", "canyon",
    "cape", "cave", "cedar", "cliff", "clover", "comet", "coral", "cove",
    "coyote", "crane", "creek", "crest", "crow", "dale", "delta", "dune",
    "eagle", "elk", "ember", "falcon", "fern", "fjord", "finch", "flint",
    "forest", "fox", "frost", "galaxy", "garden", "gecko", "glacier", "glade",
    "gorge", "grove", "gull", "harbor", "hawk", "heath", "hedge", "heron",
    "hill", "hollow", "horizon", "island", "ivy", "jungle", "kelp", "kestrel",
    "kite", "lagoon", "lake", "lantern", "lark", "laurel", "ledge", "lichen",
    "lily", "lynx", "marsh", "meadow", "mesa", "meteor", "mist", "moon",
    "moss", "nebula", "newt", "oak", "oasis", "ocean", "orchard", "otter",
    "owl", "panda", "pasture", "pebble", "pelican", "plateau", "pond", "prairie",
    "puffin", "quail", "quarry", "rabbit", "rapids", "raven", "reef", "ridge",
    "river", "robin", "rock", "salmon", "sand", "savanna", "shore", "sierra",
    "sky", "slope", "sparrow", "spring", "spruce", "squirrel", "star", "stream",
    "summit", "swan", "thicket", "thistle", "tide", "tiger", "timber", "trail",
    "tulip", "tundra", "valley", "violet", "volcano", "walrus", "wave", "willow",
    "wolf", "wren", "yak", "zebra", "aurora", "bamboo", "bobcat", "canoe",
    "caribou", "cascade", "cinder", "cypress", "dolphin", "dragonfly", "drift", "fable",
    "fawn", "firefly", "flame", "fossil", "geyser", "gust", "hamlet", "harvest",
    "iceberg", "jasper", "juniper", "koala", "lava", "lemur", "lotus", "magnolia",
    "mammoth", "marmot", "mirage", "monsoon", "mountain", "nectar", "orchid", "osprey",
    "oyster", "parrot", "peak", "petal", "pigeon", "pinecone", "pollen", "poppy",
    "quartz", "rainbow", "rambler", "ripple", "rowan", "sapling", "seagull", "shadow",
    "shell", "skiff", "snowdrift", "sprout", "stone", "sunbeam", "sunrise", "sunset",
    "swallow", "tern", "thunder", "trout", "twilight", "vale", "vine", "voyage",
    "waterfall", "whale", "wheat", "wildcat", "windmill", "zenith", "aqueduct", "bluebird",
    "cardinal", "chestnut", "cricket", "daisy", "dawn", "alder", "cairn", "cavern",
    "dell", "dove", "dusk", "egret", "estuary", "fennel", "ferry", "field",
    "fig", "gale", "gazelle", "glen", "ibis", "iris", "jay", "lime",
    "linden", "loon", "mallard", "marten", "moor", "mulberry", "narwhal", "nutmeg",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    fn utc() -> Zone {
        Zone::posix("UTC0").unwrap()
    }

    #[test]
    fn a_thread_that_starts_at_home_or_nowhere_starts_where_no_project_is_and_one_in_another_folder_does_not() {
        let home = Path::new("/home/me");
        assert!(at_home(None, Some(home)), "no folder given is the home folder");
        assert!(at_home(Some(home), Some(home)));
        assert!(!at_home(Some(Path::new("/home/me/Downloads")), Some(home)), "a folder that a person went to is theirs");
        assert!(!at_home(Some(Path::new("/home/me/work/app")), Some(home)));
        assert!(!at_home(Some(Path::new("/")), Some(home)), "the root of the disk is no start of ours");
        assert!(at_home(None, None) && !at_home(Some(Path::new("/tmp")), None), "with no home to compare, only no folder is where no project is");
    }

    #[test]
    fn the_name_of_a_folder_is_the_date_and_the_minute_and_an_id_and_sorts_in_the_order_the_folders_were_made_in() {
        // 2026-11-23 04:55:30 UTC.
        let at = crate::zone::days_from_civil(2026, 11, 23) * crate::zone::DAY + 4 * 3600 + 55 * 60 + 30;
        assert_eq!(folder_name(&utc(), at, "a1b2c3"), "2026-11-23-0455-a1b2c3");
        assert!(folder_name(&utc(), at, "ffffff") < folder_name(&utc(), at + 60, "000000"), "a later minute sorts after, whatever the ids are");
    }

    #[test]
    fn every_folder_made_is_new_empty_and_under_the_root_and_two_of_one_minute_are_two() {
        let base = Scratch::new("thread-scratch-make");
        let root = base.path().join("scratch");
        let (first, second) = (make(&root, &utc(), 1_795_398_000).unwrap(), make(&root, &utc(), 1_795_398_000).unwrap());
        assert_ne!(first, second);
        for dir in [&first, &second] {
            assert!(dir.is_dir() && dir.parent() == Some(root.as_path()), "{dir:?}");
            assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&first).unwrap().permissions().mode() & 0o777, 0o700, "the folder is the person's alone");
        }
    }

    #[test]
    fn a_folder_with_nothing_in_it_goes_when_its_tab_does_and_one_with_a_file_stays_and_so_does_what_is_no_thread_folder() {
        let base = Scratch::new("thread-scratch-tidy");
        let root = base.path().join("scratch");
        let empty = make(&root, &utc(), 1_795_398_000).unwrap();
        assert!(tidy(&root, &empty) && !empty.exists(), "an empty one is taken away");
        let kept = make(&root, &utc(), 1_795_398_000).unwrap();
        std::fs::write(kept.join("notes.txt"), "what the agent wrote").unwrap();
        assert!(!tidy(&root, &kept) && kept.join("notes.txt").exists(), "what the agent wrote stays");
        // Where the tab was in a folder inside the Thread's own, the Thread's folder is what is looked at, and it is not empty then.
        let inner = make(&root, &utc(), 1_795_398_000).unwrap();
        std::fs::create_dir(inner.join("src")).unwrap();
        assert!(!tidy(&root, &inner.join("src")), "the folder inside it is not empty of what it holds, and the outer one holds it");
        assert!(inner.join("src").exists());
        // What is no folder of a Thread is not touched: not the root itself, not a folder beside it.
        let elsewhere = base.path().join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        assert!(!tidy(&root, &elsewhere) && elsewhere.exists());
        assert!(!tidy(&root, &root) && root.exists(), "the root is no folder of a Thread");
    }

    #[test]
    fn a_folder_is_left_empty_only_where_it_is_there_with_nothing_in_it_and_is_a_folder_of_a_thread() {
        let base = Scratch::new("thread-scratch-left-empty");
        let root = base.path().join("scratch");
        let dir = make(&root, &utc(), 1_795_398_000).unwrap();
        assert!(left_empty(&root, &dir), "a folder that was made and holds nothing");
        assert!(left_empty(&root, &dir.join("src")), "a place inside it is asked for by the folder of the Thread, as `tidy` does");
        std::fs::write(dir.join("notes.txt"), "what the agent wrote").unwrap();
        assert!(!left_empty(&root, &dir), "a folder with a file in it is not left empty: what the agent wrote stays");
        std::fs::remove_file(dir.join("notes.txt")).unwrap();
        assert!(left_empty(&root, &dir));
        let elsewhere = base.path().join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        assert!(!left_empty(&root, &elsewhere) && !left_empty(&root, &root), "what is no folder of a Thread is not one that is waited for");
        assert!(tidy(&root, &dir));
        assert!(!left_empty(&root, &dir), "a folder that was taken away is not there to be left");
    }

    #[test]
    fn the_folder_of_a_thread_is_the_first_one_under_the_root_on_the_way_and_a_folder_taken_away_comes_back_with_its_tab() {
        let root = Path::new("/data/scratch");
        assert_eq!(folder_of(root, Path::new("/data/scratch/2026-11-23-0455-a1b2c3/src/deep")), Some(PathBuf::from("/data/scratch/2026-11-23-0455-a1b2c3")));
        assert_eq!(folder_of(root, Path::new("/data/scratch/x")), Some(PathBuf::from("/data/scratch/x")));
        assert_eq!(folder_of(root, root), None);
        assert_eq!(folder_of(root, Path::new("/data/other/x")), None);

        let base = Scratch::new("thread-scratch-remake");
        let root = base.path().join("scratch");
        let dir = make(&root, &utc(), 1_795_398_000).unwrap();
        assert!(tidy(&root, &dir));
        remake(&root, &dir);
        assert!(dir.is_dir(), "the tab that is brought back finds its folder");
        let outside = base.path().join("outside");
        remake(&root, &outside);
        assert!(!outside.exists(), "only a folder of a Thread is made again");
    }
}

#[cfg(test)]
mod names_tests;

#[cfg(test)]
mod places_tests;
