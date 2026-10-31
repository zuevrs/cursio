//! Which lens the command line of a block asks for. The lenses of the text (`Json`, `Stacktrace`) are told by what the output says and the
//! one that folds (`Long`) by its size; these two are told by the PROGRAM that ran, because a tree or a listing has no mark of its own that
//! a text can be told by, and because a person who ran `ls -l` is the one who wants its table:
//!
//! - `OutputLens::Tree`: `cargo tree`, `npm why`, `pnpm why`, `bun why`;
//! - `OutputLens::Listing`: `ls -l` and `ls -m`, `eza` with `--git` or `-l`, `lsd` with `-l`.
//!
//! Only the start of the command line is read (the program and what it was asked first), never what it printed: that is read when the
//! lens is asked for (`tree_lens::parse`, `listing_lens::parse`), so a block of another program has neither a line in its menu nor a command
//! in the palette, and a block of these programs costs nothing until a person asks.

use super::{OutputLens, Tick};
use alacritty_terminal::index::Line;

/// The flags whose value is the next word, which a subcommand is not looked for in: `pnpm --filter app why x` asks `why` of `app`'s
/// dependencies, and `app` is not the subcommand.
const FLAGS_WITH_A_VALUE: [&str; 8] = ["--filter", "-F", "--prefix", "--workspace", "-w", "--dir", "-C", "--cwd"];

/// The characters that end what a program was asked: a pipe, a list of commands, a background `&` or `&&`, a redirection.
const ENDS: [char; 5] = ['|', ';', '&', '>', '<'];

/// A word that sets a variable for the program (`FORCE_COLOR=1`), which stands before the program's name.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// The program's own name: `/usr/bin/ls` is `ls`.
fn program_of(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

/// The first word of what the program was asked that is its subcommand: no flag, no `+toolchain` (cargo's), and not the value of a flag that
/// takes one.
fn subcommand<'a>(asked: &[&'a str]) -> Option<&'a str> {
    let mut words = asked.iter().copied();
    while let Some(word) = words.next() {
        if FLAGS_WITH_A_VALUE.contains(&word) {
            words.next();
        } else if !(word.starts_with('-') || word.starts_with('+')) {
            return Some(word);
        }
    }
    None
}

/// Whether `word` is a flag of one letter, or several in one (`-l`, `-lah`), and one of the letters is among `wanted`.
fn has_short(word: &str, wanted: &[char]) -> bool {
    let Some(letters) = word.strip_prefix('-').filter(|letters| !letters.starts_with('-')) else {
        return false;
    };
    !letters.is_empty() && letters.chars().all(|c| c.is_ascii_alphabetic()) && letters.chars().any(|c| wanted.contains(&c))
}

/// The lens that the first row of a command line asks for, if any: the program is one of the six and what it was asked is one of the forms
/// above. What the program was asked ends at a pipe, a `;`, an `&` or a redirection, and a program that is not the first of the line is not looked
/// at: the block is what the whole line printed, and `cd src && ls -l` is what `ls` printed after a `cd`, which a person who wants a table of it
/// has not asked this lens for.
pub fn lens_of(command: &str) -> Option<OutputLens> {
    let first = command.split(ENDS).next().unwrap_or_default();
    let words: Vec<&str> = first.split_whitespace().skip_while(|word| is_assignment(word)).collect();
    let (program, asked) = words.split_first()?;
    // The flags of a lister end at `--`: what comes after it is names.
    let flags = || asked.iter().copied().take_while(|word| *word != "--");
    match program_of(program) {
        "cargo" if subcommand(asked) == Some("tree") => Some(OutputLens::Tree),
        "npm" | "pnpm" | "bun" if subcommand(asked) == Some("why") => Some(OutputLens::Tree),
        "ls" if flags().any(|word| has_short(word, &['l', 'm'])) => Some(OutputLens::Listing),
        "eza" if flags().any(|word| word == "--git" || word == "--long" || has_short(word, &['l'])) => Some(OutputLens::Listing),
        "lsd" if flags().any(|word| word == "--long" || has_short(word, &['l'])) => Some(OutputLens::Listing),
        _ => None,
    }
}

/// The block that a palette command for `lens` acts on, among the blocks of a pane (`ticks`, the oldest first): the one that has `pointer` (a line of
/// the grid) among its rows, when that one has the lens; else the last one that has it, which is the one that was run most lately. A block the pointer is
/// on that has none is no reason to leave the others alone (`long_fold::pick` does the same).
pub fn pick(ticks: &[Tick], lens: OutputLens, pointer: Option<Line>) -> Option<&Tick> {
    let with = || ticks.iter().filter(move |tick| tick.lens == Some(lens));
    let under = pointer.and_then(|line| with().find(|tick| (tick.rows().0..=tick.rows().1).contains(&line)));
    under.or_else(|| with().next_back())
}
