//! What the browser of the agents is told about the pages it keeps. Its profile folder stays from one start to the next and nothing clears it, and the browser's own rule for the cache of
//! the pages it has loaded is a share of the free disk (a few hundred megabytes), so a profile that is used on real sites grows to that. The flag that bounds it is told on every start,
//! on every system, and it must say a number: `0` is the browser's way of saying `use your own rule`.

use super::*;

/// What the flag of the cache says, in bytes: the one flag of that name in what every start is given.
fn cache_bytes() -> u64 {
    let told: Vec<&str> = FLAGS.iter().filter_map(|flag| flag.strip_prefix("--disk-cache-size=")).collect();
    assert_eq!(told.len(), 1, "told once, and not twice with two numbers: {FLAGS:?}");
    told[0].parse().unwrap_or_else(|_| panic!("a number of bytes, and not {:?}", told[0]))
}

#[test]
fn every_start_bounds_the_cache_of_the_pages_the_browser_loaded_to_a_number_that_is_neither_nothing_nor_a_hundred_megabytes() {
    let bytes = cache_bytes();
    assert!(bytes > 0, "0 gives the cache back to the browser's own rule, which is what grew");
    assert!(bytes <= 100 << 20, "{bytes} bytes is more than a profile of the agents is to keep of pages");
}
