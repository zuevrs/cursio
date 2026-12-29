//! A folder that holds more logs than the engine looks at (`MOST_LISTED`): the logs that are looked at are the newest, and not the first that the folder lists (b3026). NTFS lists a folder by name, and
//! the logs of an agent are named by the time their run began, so the first names that it gives are the OLDEST and a folder with more logs than the bound hid the newest from the reader: a
//! failure of the provider that was in the newest log was never told. A Unix lists in the order of its own (a hash, or the order of making), so there the newest log was cut by chance, and
//! only a folder with many more logs than the bound shows it.

use super::*;
use crate::testkit::scratch::Scratch;

/// The name of the log that began at the `n`th second of an hour, as the agent names a log: the time its run began, to the second, so that names sort as the runs came.
fn log_named(n: usize) -> String {
    format!("2026-11-03T{:02}{:02}{:02}.log", n / 3600, n / 60 % 60, n % 60)
}

#[test]
fn a_folder_of_more_logs_than_are_looked_at_gives_the_newest_and_not_the_first_that_it_lists() {
    let facts = crate::vendors::VendorId::OpenCode.spec().acp_quirks.own_log().expect("OpenCode's card names its log");
    let place = Scratch::new("own-log-listing");
    let _ = std::fs::remove_dir_all(place.path());
    let folder = place.create().to_path_buf();
    // Every log but the last was written a moment ago; the last is the newest by its name and by its time.
    let count = MOST_LISTED + 52;
    for n in 0..count {
        std::fs::write(folder.join(log_named(n)), "INFO  nothing\n").unwrap();
    }
    let newest = folder.join(log_named(count));
    std::fs::write(&newest, "INFO  the newest\n").unwrap();
    std::fs::File::options().write(true).open(&newest).unwrap().set_modified(SystemTime::now() + Duration::from_secs(60)).unwrap();

    let found = newest_files(facts, std::slice::from_ref(&folder), None);
    assert_eq!(found.first().map(|(_, path)| path.as_path()), Some(newest.as_path()), "the newest log of {} is the first that is given", count + 1);
    assert!(found.len() <= MOST_LISTED, "no more than {MOST_LISTED} are looked at, {} were", found.len());
    let newest_three: Vec<PathBuf> = found.iter().take(MOST_FILES).map(|(_, path)| path.clone()).collect();
    assert_eq!(newest_three.first(), Some(&newest), "and the ones that are read are the newest: {newest_three:?}");
}
