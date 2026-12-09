//! The compile cache between installs. The Node programs that an agent runs (a build, a test run, a linter) have the cache in their environment too, and each module that one loads adds a
//! file, so the cache grows while no install comes, and an install was the only thing that held it to its bound: a computer that does not update never made one. A server that keeps running
//! tidies it every few hours (`tidy_compile_cache`), with the bound that an install keeps. The files here weigh by their length and take nothing of the disk (a hole), so the bound of 200 MiB
//! is tried as it is.

use super::*;
use crate::testkit::scratch::Scratch;

/// A file of the cache that weighs `megabytes` by its length, of this age, in the folder of a version of Node.
fn weighing(home: &Path, node: &str, name: &str, megabytes: u64, age: Duration, now: SystemTime) -> PathBuf {
    let file = compile_cache_in(home).join(node).join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let made = fs::File::create(&file).unwrap();
    made.set_len(megabytes << 20).unwrap();
    made.set_modified(now - age).unwrap();
    file
}

#[test]
fn a_cache_that_grew_past_its_bound_between_installs_is_cut_back_oldest_first_across_the_folders_of_every_version_of_node() {
    let scratch = Scratch::new("adapters_cache_growth_bound");
    let home = scratch.create().to_path_buf();
    let (now, hour) = (SystemTime::now(), Duration::from_secs(3600));
    // A build of a project under an older Node, the adapter's own modules and a test run of today: 300 MiB by length, and none of it a day old, so that only the bound can take any.
    let oldest = weighing(&home, "v20.18.0-arm64-9a", "build", 100, 3 * hour, now);
    let middle = weighing(&home, "v22.12.0-arm64-1f", "adapter", 100, 2 * hour, now);
    let newest = weighing(&home, "v22.12.0-arm64-1f", "tests", 100, hour, now);
    assert_eq!(compile_cache_size(&home), 300 << 20);
    tidy_compile_cache_in(&home, now);
    assert!(!oldest.exists(), "the oldest goes, for the cache is over its bound");
    assert!(middle.is_file() && newest.is_file(), "and no more than it takes");
    assert!(compile_cache_size(&home) <= COMPILE_CACHE_MOST, "{} bytes", compile_cache_size(&home));
    assert!(!oldest.parent().unwrap().exists(), "the folder of a version of Node that nothing is left in goes with it");
    assert!(compile_cache_in(&home).is_dir(), "the cache's own folder stays");
}

#[test]
fn a_cache_under_its_bound_keeps_what_is_fresh_and_a_file_of_a_day_ago_still_goes() {
    let scratch = Scratch::new("adapters_cache_growth_day");
    let home = scratch.create().to_path_buf();
    let (now, hour) = (SystemTime::now(), Duration::from_secs(3600));
    let fresh = weighing(&home, "v22.12.0-arm64-1f", "fresh", 10, hour, now);
    let stale = weighing(&home, "v22.12.0-arm64-1f", "stale", 1, KEEP_OLD_FOR + hour, now);
    tidy_compile_cache_in(&home, now);
    assert!(fresh.is_file(), "nothing that is young and under the bound is touched");
    assert!(!stale.exists(), "what is older than its day goes, as it does at an install");
}

#[test]
fn a_computer_with_no_cache_has_none_made_by_the_tidy_and_no_folder_of_the_adapters_either() {
    let scratch = Scratch::new("adapters_cache_growth_none");
    let home = scratch.path().join("adapters");
    tidy_compile_cache_in(&home, SystemTime::now());
    assert!(!home.exists(), "a look at what is not there makes nothing");
    fs::create_dir_all(&home).unwrap();
    tidy_compile_cache_in(&home, SystemTime::now());
    assert!(!compile_cache_in(&home).exists());
}
