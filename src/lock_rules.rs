//! A lock must not be taken in the middle of a statement that then waits. A guard that is made inside an expression is a temporary: it lives to the end of the
//! statement, so what the statement does after it, it does with the lock held. `pane.is_agent(&lock(&pane.inner), &Config::load().0)` read the config file with
//! the pane's lock held: a disk that was slow to answer held up the pane's reader and every request that waited for that pane. To read the file first, in a statement
//! of its own, costs one line and holds nothing.
//!
//! This reads the sources of the program, NOT of the tests (a file named for tests or for the kit that they share, and the `#[cfg(test)]` items of the rest), with
//! the comments and the insides of strings blanked, and looks at every statement (the text between two of `;`, `{` and `}`) that takes a lock and, later in that same
//! text, reads the config or a file, runs a program, ends a thread or sleeps. The table is empty and stays so: what is found is mended by taking what waits out of
//! the statement and putting it before the lock.
//!
//! What it cannot see: a guard that a `let`, an `if let`, a `match` or a `while let` keeps through the block that follows, a wait that a called function makes, and
//! a wait for a channel (a pool of workers that share one receiver holds the lock for the wait on purpose). It is a line against the one shape that was found, not a
//! proof that no lock is held across a wait. It stands on text, so it runs headless in a few seconds. It is a test of logic: no size, colour or word of the look is
//! pinned here.

// The reader and the tests are in `tests.rs`, a file with that name on purpose: the lints that read every file of `src/` for a call (`program_table_tests`,
// `program_doors_tests`) leave a file that has `tests` in its name alone, and the table of what waits holds the very text that they look for.
mod tests;
