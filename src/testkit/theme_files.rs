//! The places and the files of a Thread theme, for the tests that are not the theme's own (the window's): a computer's folders of a test's own, the smallest file that is a whole theme with lines
//! added to its header, and what a folder holds with every file's bytes, to see that nothing was written. They are the fixtures of `thread_theme`, which only that engine's own tests may name; the
//! files are data only and nothing in them runs.

pub(crate) use crate::thread_theme::support::{Home, home, small_file, small_file_with, snapshot};
