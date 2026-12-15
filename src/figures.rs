//! How a count of bytes is written, in the one way the window writes it: `812 B`, `1.0 KB`, `146 KB`, `1.9 MB`, `10 MB`, `3.1 GB`. A file in the Files view, a folder in Storage, an answer
//! of an agent, a Worktree and a program's memory all ask `size_words`, so one size reads the same wherever it stands.
//!
//! The figure is a tenth of its unit where it is under ten and whole units from ten, and a size that rounds to 1024 of its unit is said in the next one: `1024 KB` and `1024.0 MB`
//! are never said for a megabyte and a gigabyte. The units are 1,024 apart. Everything is counted in whole numbers, so nothing depends on how a float rounds.

/// The size of `bytes` in the words of the window: `812 B`, `1.0 KB`, `146 KB`, `1.9 MB`, `10 MB`, `1.0 GB`. Whatever count of any whole type is handed over; what is below zero is none.
pub fn size_words(bytes: impl TryInto<u64>) -> String {
    let bytes = u128::from(bytes.try_into().unwrap_or(0));
    if bytes < 1024 {
        return tr_f!("{bytes} B", bytes = bytes);
    }
    // The figure is the size over `step`, rounded to the nearest whole; one that comes to 1024 of its unit is a unit of the next, where the largest unit is the end of the ladder.
    let (mut unit, mut step) = (0, 1024u128);
    while unit < 2 && (bytes + step / 2) / step >= 1024 {
        unit += 1;
        step *= 1024;
    }
    let tenths = (bytes * 10 + step / 2) / step;
    // A tenth is a row of its own: Russian writes the decimal point as a comma.
    let size = if tenths < 100 { tr_f!("{whole}.{tenth}", whole = tenths / 10, tenth = tenths % 10) } else { ((bytes + step / 2) / step).to_string() };
    match unit {
        0 => tr_f!("{size} KB", size = size),
        1 => tr_f!("{size} MB", size = size),
        _ => tr_f!("{size} GB", size = size),
    }
}

#[cfg(test)]
mod size_tests;
