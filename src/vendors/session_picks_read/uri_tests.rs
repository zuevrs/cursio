//! The URI that a database is opened by as it lies (`immutable_uri`), for the path of a Unix and for the path of a PC: a `sqlite3` that opens the database plain makes `-wal` and `-shm` beside it
//! where neither stands (`sqlite_json`), and the immutable way makes none, so both systems are given it.

use super::*;

#[test]
fn the_path_of_a_pc_is_a_uri_as_the_path_of_a_unix_is() {
    assert_eq!(
        immutable_uri(Path::new(r"C:\Users\me\.local\share\opencode\opencode.db")).as_deref(),
        Some("file:C%3A%5CUsers%5Cme%5C.local%5Cshare%5Copencode%5Copencode.db?immutable=1"),
        "the drive and the backslashes come back to what they were when SQLite reads the URI"
    );
    assert_eq!(
        immutable_uri(Path::new("/home/me/my data/a#b?.db")).as_deref(),
        Some("file:/home/me/my%20data/a%23b%3F.db?immutable=1"),
        "a blank, a hash and a question mark are no part of the URI's own"
    );
}
