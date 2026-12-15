//! The home folder of a person, as a file address spells it (`file:///Users/anna/x`): it is hidden there as it is in a plain path, and the folders that only look like it stay.

#[cfg(unix)]
use super::*;

/// A line, the home that it is taken through, what must not be left in it and what must stay. (The homes are those of a Unix: a home that is not rooted, as these are not on
/// Windows, hides nothing.)
#[cfg(unix)]
type HomeRow = (&'static str, &'static str, &'static [&'static str], &'static [&'static str]);

#[cfg(unix)]
const HOMES: &[HomeRow] = &[
    ("file:///Users/anna/Documents/plan.txt", "/Users/anna", &["anna"], &["Documents/plan.txt"]),
    ("see file:///home/anna/.config/x and /home/anna/.config/y", "/home/anna", &["anna"], &[".config/x", ".config/y"]),
    // Another person's folder that begins with the same letters, and a folder that only ends in the same names, are not this home.
    ("file:///Users/annabel/x", "/Users/anna", &[], &["annabel"]),
    ("/opt/Users/anna/x and file:///opt/Users/anna/x", "/Users/anna", &[], &["/opt/Users/anna/x"]),
];

#[cfg(unix)]
#[test]
fn the_home_folder_is_hidden_in_a_file_address_as_it_is_in_a_path() {
    let mut told = Vec::new();
    for (line, home, gone, kept) in HOMES {
        let out = hide_home(line, home);
        for word in *gone {
            if out.contains(word) {
                told.push(format!("{word} is left in {line:?}: {out:?}"));
            }
        }
        for word in *kept {
            if !out.contains(word) {
                told.push(format!("{word} is gone from {line:?}: {out:?}"));
            }
        }
    }
    assert!(told.is_empty(), "{}", told.join("\n"));
}
