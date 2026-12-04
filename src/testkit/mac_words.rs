//! The one reading of the words that name a Mac, which the lint of the Windows window (`win_rules::mac_words_tests`) and the tests of the engine that hold a
//! line to it both use.

/// The word of a Mac that a line names, if it names one: a word is the word alone (`Mac`, `Macs`, `Mac's`; not `macro`, not a name such as `this_mac_name`, and `Dock` is not `Docker`), and a phrase is found
/// in any case. This is the one reading of the words, which the palette's test (`palette::mac_only_tests`) uses too.
pub fn names_the_mac(line: &str) -> Option<&'static str> {
    let lower = line.to_lowercase();
    let words: Vec<&str> = lower.split(|ch: char| !(ch.is_alphanumeric() || ch == '_')).collect();
    ["dock", "mac", "macs", "macos", "finder", "spotlight"]
        .into_iter()
        .find(|word| words.contains(word))
        .or_else(|| ["menu bar", "system settings"].into_iter().find(|phrase| lower.contains(phrase)))
}
