//! How a count of bytes is written, in the one way the window writes it: `812 B`, `1.0 KB`, `146 KB`, `1.9 MB`, `10 MB`, `3.1 GB`. A file in the Files view, a folder in Storage, an answer
//! of an agent, a Worktree and a program's memory all ask `size_words`, so one size reads the same wherever it stands.
//!
//! The figure is a tenth of its unit where it is under ten and whole units from ten, and a size that rounds to 1024 of its unit is said in the next one: `1024 KB` and `1024.0 MB`
//! are never said for a megabyte and a gigabyte. The units are 1,024 apart. Everything is counted in whole numbers, so nothing depends on how a float rounds.
//!
//! How much of a whole is used is written here too (`share`, `percent_words`): cut down and never rounded up, so that `100%` is only what is full.

/// The size of `bytes` in the words of the window: `812 B`, `1.0 KB`, `146 KB`, `1.9 MB`, `10 MB`, `1.0 GB`. Whatever count of any whole type is handed over; what is below zero is none.
pub fn size_words(bytes: impl TryInto<u64>) -> String {
    let bytes = u128::from(bytes.try_into().unwrap_or(0));
    if bytes < 1024 {
        return tr_f!("{bytes} B", bytes = bytes);
    }
    let (unit, step) = rung(bytes);
    // A tenth is a row of its own: Russian writes the decimal point as a comma.
    let size = match figure(bytes, step) {
        Figure::Tenths(tenths) => tr_f!("{whole}.{tenth}", whole = tenths / 10, tenth = tenths % 10),
        Figure::Whole(whole) => whole.to_string(),
    };
    match unit {
        0 => tr_f!("{size} KB", size = size),
        1 => tr_f!("{size} MB", size = size),
        _ => tr_f!("{size} GB", size = size),
    }
}

/// `size_words` in English, whatever the window speaks: for words that are written down for every person alike (the history of what was cleaned away), where a size in the units and the comma
/// of a Russian window would stand in an English line.
pub fn size_words_in_english(bytes: impl TryInto<u64>) -> String {
    let bytes = u128::from(bytes.try_into().unwrap_or(0));
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let (unit, step) = rung(bytes);
    let size = match figure(bytes, step) {
        Figure::Tenths(tenths) => format!("{}.{}", tenths / 10, tenths % 10),
        Figure::Whole(whole) => whole.to_string(),
    };
    match unit {
        0 => format!("{size} KB"),
        1 => format!("{size} MB"),
        _ => format!("{size} GB"),
    }
}

/// The unit that a size of 1024 bytes or more is said in (0 is KB, 1 is MB, 2 is GB) and the bytes in one of it. A size that comes to 1024 of its unit is a unit of the next, where the largest
/// unit is the end of the ladder.
fn rung(bytes: u128) -> (usize, u128) {
    let (mut unit, mut step) = (0, 1024u128);
    while unit < 2 && (bytes + step / 2) / step >= 1024 {
        unit += 1;
        step *= 1024;
    }
    (unit, step)
}

/// The figure before the unit: the size over `step`, rounded to the nearest whole, and a tenth of the unit where it is under ten.
enum Figure {
    Tenths(u128),
    Whole(u128),
}

fn figure(bytes: u128, step: u128) -> Figure {
    let tenths = (bytes * 10 + step / 2) / step;
    if tenths < 100 { Figure::Tenths(tenths) } else { Figure::Whole((bytes + step / 2) / step) }
}

/// How many whole percent `used` is of `size`, cut down and never rounded up: a window that has room in it never reads `100%` (99.6 of a hundred is `99%`), and one that is past full says how far
/// (`105%`). None where there is no size to put it against: a share is not made up. The sum is made in a width that a count of any size fits in, so that a count that the agent got wrong by the
/// size of a word of memory is a share far past full (the most a number can say) and never one that wrapped round to nothing.
pub fn share(used: u64, size: u64) -> Option<u64> {
    (size > 0).then(|| u64::try_from(u128::from(used) * 100 / u128::from(size)).unwrap_or(u64::MAX))
}

/// A share as it is written: `37%`, and `<1%` for one that `any` says is something and that comes to less than one in a hundred, which `0%` would say is nothing.
pub fn percent_words(percent: u64, any: bool) -> String {
    if percent == 0 && any { "<1%".to_string() } else { format!("{percent}%") }
}

#[cfg(test)]
mod size_tests;
#[cfg(test)]
mod share_tests;
