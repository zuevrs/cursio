//! Finding a file by the words typed for it: which of a list of paths go with the words, the best first, and which letters of a path a row of what was found shows stronger. Plain
//! work on paths, with no window in it: the Files panel and the `@` offer of a Thread's field both ask it.

/// The files that go with what was typed, the best first, as places in
/// `files`. Every word of it has to be in the path, though not all in one
/// piece: `wsp` is in `src/workspace.rs`. A word that is in the name of the
/// file counts for more than one that is in the folders only, and of two files
/// that go as well the one with the shorter path comes first.
pub fn find(files: &[String], query: &str, most: usize) -> Vec<usize> {
    find_counted(files, query, most).0
}

/// What `find` finds, and how many files went with the query in all, when there are more than `most`: the panel says how
/// many it leaves out. Where no file goes with the words as they were typed, the same keys on the other layout are looked for (`ыкс` is `src`: `other_words`), for a person who forgot which
/// layout was on; what a query finds as typed is what it always found.
pub fn find_counted(files: &[String], query: &str, most: usize) -> (Vec<usize>, usize) {
    let words = words_of(query);
    if words.is_empty() {
        return (Vec::new(), 0);
    }
    let found = scan(files, &words, most, 0..files.len(), None);
    if found.1 > 0 {
        return found;
    }
    match other_words(query) {
        Some(other) => scan(files, &other, most, 0..files.len(), None),
        None => found,
    }
}

/// The walk of `find_counted` over the places `candidates` of `files`, in the order of the list: the first `most` that go with the words, the best first, and how many went in all. A search that keeps what
/// went with the words before (`Narrowing`) hands over those places and not the whole list, and takes back in `matched` the place of every path that went with these words, so that the next key can do the same.
fn scan(files: &[String], words: &[String], most: usize, candidates: impl Iterator<Item = usize>, mut matched: Option<&mut Vec<u32>>) -> (Vec<usize>, usize) {
    // ONE text is made small for each path in turn and used again for the next: a list of three hundred thousand paths is asked at every key, and a text made for each of them was most of
    // what the key cost.
    let mut scratch = String::new();
    let order = |a: &(i64, usize), b: &(i64, usize)| b.0.cmp(&a.0).then_with(|| files[a.1].len().cmp(&files[b.1].len())).then_with(|| files[a.1].cmp(&files[b.1]));
    // Only the first `most` are wanted, so only a path that could be among them is kept: the score puts paths in order before the length and the name do, so one that scores under the
    // `most`th best so far is behind all of those, whatever its name. A query that goes with every path of a project then keeps a few thousand of them and not all, and the paths that
    // are put to one side are put in order a few thousand at a time (`TRIM_AT`).
    let trim_at = most.saturating_mul(8).max(TRIM_AT);
    let (mut kept, mut floor, mut total): (Vec<(i64, usize)>, i64, usize) = (Vec::new(), i64::MIN, 0);
    for at in candidates {
        let Some(score) = score_in(&files[at], words, &mut scratch) else { continue };
        total += 1;
        if let Some(matched) = matched.as_mut() {
            matched.push(at as u32);
        }
        if score < floor {
            continue;
        }
        kept.push((score, at));
        if kept.len() >= trim_at {
            keep_first(&mut kept, most, order);
            if most > 0 && kept.len() == most {
                floor = kept[most - 1].0;
            }
        }
    }
    keep_first(&mut kept, most, order);
    (kept.into_iter().map(|(_, at)| at).collect(), total)
}

/// The words of what was typed as the search reads them: one for each stretch of letters, in lower case. The paths here are git's, with `/` between the names; a word typed on Windows
/// with `\` between them is read as it is there.
fn words_of(query: &str) -> Vec<String> {
    query.split_whitespace().map(|word| crate::fold::lower(&crate::os_paths::with_slashes(word))).collect()
}

/// The words of what was typed as the same keys on the other layout (`ыкс` is `src`, `куфвьу` is `readme`: `fuzzy::other_layout`), where it can be read so and has a word.
fn other_words(query: &str) -> Option<Vec<String>> {
    let words = words_of(&crate::fuzzy::other_layout(query)?);
    (!words.is_empty()).then_some(words)
}

/// What a path that was worked on lately is given over the others when it goes with the words: more than a longer path or a later place in a name takes away, and less than the step from
/// one way of going with a word to the next (`word_score`: a whole name, its start, a piece of it, a piece of the folders), so that it comes before the others that go as well and never
/// before one that goes better.
const RECENT_BONUS: i64 = 300;

/// `find` for a list in which some paths were worked on lately (`recent`, the latest first): the best `most` paths, where a recent one goes before the others that go with the words as well
/// as it does, and of two recent ones that go as well the later one comes first. A recent path need not be in `files` (the list may not be read yet, or leaves out the folders that are
/// not looked into): it is found when it goes with the words. The paths are given back and not their places, for that reason.
#[cfg(test)]
pub fn find_recent_first(files: &[String], recent: &[String], query: &str, most: usize) -> Vec<String> {
    find_recent_first_by(files, recent, query, most, |query, most| find(files, query, most))
}

/// `find_recent_first` with the search of `files` done by `find`, which gives the places of the best `most` paths of `files` that go with the query: a search that keeps what went with the words before
/// (`Narrowing`) is handed in here. Where no path goes with the words as typed, the same keys on the other layout are asked (`ыкс` is `src`), as `find_counted` does.
pub fn find_recent_first_by(files: &[String], recent: &[String], query: &str, most: usize, mut find: impl FnMut(&str, usize) -> Vec<usize>) -> Vec<String> {
    let rows = recent_first(files, recent, query, most, &mut find);
    if !rows.is_empty() {
        return rows;
    }
    match crate::fuzzy::other_layout(query) {
        Some(other) => recent_first(files, recent, &other, most, &mut find),
        None => rows,
    }
}

/// `find_recent_first_by` for the words of `query` just as they are.
fn recent_first(files: &[String], recent: &[String], query: &str, most: usize, find: &mut impl FnMut(&str, usize) -> Vec<usize>) -> Vec<String> {
    let words = words_of(query);
    if words.is_empty() || most == 0 {
        return Vec::new();
    }
    let mut scratch = String::new();
    // What a path scores, how lately it was worked on (the places of `recent`; none is the last), and the path.
    let mut rows: Vec<(i64, usize, &String)> = Vec::new();
    for (lately, path) in recent.iter().enumerate() {
        if rows.iter().any(|(_, _, seen)| *seen == path) {
            continue;
        }
        if let Some(score) = score_in(path, &words, &mut scratch) {
            rows.push((score + RECENT_BONUS, lately, path));
        }
    }
    // The best `most` of the list are enough: a path that is behind all of them stays behind them with nothing added to its score, and the recent ones are all here already.
    for at in find(query, most) {
        let path = &files[at];
        if recent.contains(path) {
            continue;
        }
        if let Some(score) = score_in(path, &words, &mut scratch) {
            rows.push((score, usize::MAX, path));
        }
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.len().cmp(&b.2.len())).then_with(|| a.2.cmp(b.2)));
    rows.truncate(most);
    rows.into_iter().map(|(_, _, path)| path.clone()).collect()
}

/// How many paths that could be among the first are kept before the ones behind are let go (`find_counted`).
const TRIM_AT: usize = 2048;

/// The first `most` of `items` by `order`, in that order, and no more: the rest are let go. Only those that stay are put in order (the others are put to one side in one pass), so a list of
/// every file that has the letter `e` in it, of which forty are shown, costs a pass over the list and not a sort of it. `order` has to put any two in one order or the other (the paths do:
/// the last thing that tells two apart is the path itself).
pub(crate) fn keep_first<T>(items: &mut Vec<T>, most: usize, order: impl Fn(&T, &T) -> std::cmp::Ordering) {
    if most == 0 {
        items.clear();
        return;
    }
    if items.len() > most {
        items.select_nth_unstable_by(most - 1, &order);
        items.truncate(most);
    }
    items.sort_by(order);
}

/// A letter as it is compared, one letter for one, so that a place in a text is a place in the other: `fold::letter`, which also takes the sigma that ends a word for the sigma of the
/// middle, so that a name that ends in one is marked for its capitals and for either small spelling (b2849).
pub(crate) fn plain(letter: char) -> char {
    crate::fold::letter(letter)
}

/// Where in a path the words of a query are, as the places of its characters, in order: the letters a row of what was
/// found shows stronger. Each word is taken where `word_score` first finds it, so that what is marked is what put the file
/// where it is: a piece of the name, a piece of the folders, its letters in that order in the name, and in the whole path. A row that the same keys on the other layout found (`ыкс` is `src`) has the
/// letters of those words marked, where the words as typed are nowhere in it.
pub fn marks(path: &str, query: &str) -> Vec<usize> {
    let places = marks_of(path, query);
    if !places.is_empty() {
        return places;
    }
    match crate::fuzzy::other_layout(query) {
        Some(other) => marks_of(path, &other),
        None => places,
    }
}

/// `marks` for the words of `query` just as they are.
fn marks_of(path: &str, query: &str) -> Vec<usize> {
    // The path and the words in the one form (`fold`), as `score` finds them; what is marked is told of the path as it was given.
    let folded = crate::fold::fold(path);
    let chars: Vec<char> = folded.text.chars().map(plain).collect();
    let name_at = chars.iter().rposition(|letter| *letter == '/').map_or(0, |at| at + 1);
    let mut places = Vec::new();
    for word in query.split_whitespace() {
        let word: Vec<char> = crate::fold::fold(&crate::os_paths::with_slashes(word)).text.chars().map(plain).collect();
        places.extend(word_marks(&chars, name_at, &word));
    }
    places.sort_unstable();
    places.dedup();
    folded.original_chars(path, &places)
}

/// Where one word is in a path, by the first of the ways of `word_score` that has it.
pub(crate) fn word_marks(chars: &[char], name_at: usize, word: &[char]) -> Vec<usize> {
    if word.is_empty() {
        return Vec::new();
    }
    let piece_in = |from: usize, to: usize| -> Option<Vec<usize>> {
        chars[from..to].windows(word.len()).position(|piece| piece == word).map(|at| (from + at..from + at + word.len()).collect())
    };
    piece_in(name_at, chars.len())
        .or_else(|| piece_in(0, name_at))
        .or_else(|| letters_in(&chars[name_at..], word).map(|places| places.into_iter().map(|at| name_at + at).collect()))
        .or_else(|| letters_in(chars, word))
        .unwrap_or_default()
}

/// The places of a word's letters in a text, in that order, the earliest ones (as `spread_of` takes them).
pub(crate) fn letters_in(text: &[char], word: &[char]) -> Option<Vec<usize>> {
    let mut places = Vec::with_capacity(word.len());
    for (at, letter) in text.iter().enumerate() {
        if places.len() < word.len() && *letter == word[places.len()] {
            places.push(at);
        }
    }
    (places.len() == word.len()).then_some(places)
}

/// The stretches of a part of a path (its folders, or its name) that are marked, as byte ranges of that part, where the part
/// begins at character `first` of the whole path and `marks` are the sorted places `marks` gave. Marked letters that touch
/// are one stretch.
pub fn marked_ranges(part: &str, first: usize, marks: &[usize]) -> Vec<std::ops::Range<usize>> {
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    for (index, (at, letter)) in part.char_indices().enumerate() {
        if marks.binary_search(&(first + index)).is_ok() {
            let end = at + letter.len_utf8();
            match ranges.last_mut() {
                Some(last) if last.end == at => last.end = end,
                _ => ranges.push(at..end),
            }
        }
    }
    ranges
}

/// How well a path goes with the words, or not at all (what a search over many paths asks through `score_in`, with one scratch text for all of them).
#[cfg(test)]
pub(crate) fn score(path: &str, words: &[String]) -> Option<i64> {
    score_in(path, words, &mut String::new())
}

/// `score`, with the path made small in `scratch`, which a search over many paths hands from one path to the next.
fn score_in(path: &str, words: &[String], scratch: &mut String) -> Option<i64> {
    let lower = lowered(path, scratch);
    // Every way that `word_score` has of finding a word has the word's letters in the path in that order (a whole name, a start, a piece of the name or of the folders are all that), so a path
    // that has not the letters of every word has none of the ways, and is let go after one pass over it, with nothing made for it.
    if !words.iter().all(|word| has_letters(lower, word)) {
        return None;
    }
    let name_at = lower.rfind('/').map_or(0, |at| at + 1);
    let (folders, name) = lower.split_at(name_at);
    let mut total = 0;
    for word in words {
        total += word_score(folders, name, word)?;
    }
    Some(total - lower.len() as i64)
}

/// The path as `fold::lower` makes it, in `scratch`. A path that is plain ASCII (nearly every path) is made small in place, with no allocation of its own; any other goes through `fold::lower`, which
/// puts the two spellings of a letter in one form (the names that came from an older disk have the letter and its mark apart).
fn lowered<'a>(path: &str, scratch: &'a mut String) -> &'a str {
    if path.is_ascii() {
        scratch.clear();
        scratch.push_str(path);
        scratch.make_ascii_lowercase();
    } else {
        *scratch = crate::fold::lower(path);
    }
    scratch.as_str()
}

/// Whether the letters of `word` are in `text` in that order, apart or not (`spread_of` without the count).
fn has_letters(text: &str, word: &str) -> bool {
    let mut letters = word.chars();
    let Some(mut want) = letters.next() else { return true };
    for have in text.chars() {
        if have == want {
            match letters.next() {
                Some(next) => want = next,
                None => return true,
            }
        }
    }
    false
}

/// How well one word is in a file: all of the name, the start of it, a piece
/// of it, a piece of the folders, then its letters in that order in the name,
/// and in the whole path.
pub(crate) fn word_score(folders: &str, name: &str, word: &str) -> Option<i64> {
    if name == word {
        return Some(5000);
    }
    if name.starts_with(word) {
        return Some(4000 - (name.len() - word.len()) as i64);
    }
    if let Some(at) = name.find(word) {
        return Some(3000 - at as i64);
    }
    if let Some(at) = folders.find(word) {
        return Some(2000 - at as i64);
    }
    if let Some(spread) = spread_of(name, word) {
        return Some(1500 - spread as i64);
    }
    // The folders and the name are one text for this last way, read one after the other: no text is made of them.
    spread_through(folders.chars().chain(name.chars()), word).map(|spread| 800 - spread as i64)
}

/// How many letters lie between the first and the last of a word's, when its
/// letters are in a text in that order; the earliest such places are taken.
pub(crate) fn spread_of(text: &str, word: &str) -> Option<usize> {
    spread_through(text.chars(), word)
}

/// `spread_of` for a text that comes as its characters.
fn spread_through(text: impl Iterator<Item = char>, word: &str) -> Option<usize> {
    let mut letters = word.chars();
    let mut want = letters.next()?;
    let (mut first, mut count) = (None, 0);
    for (at, have) in text.enumerate() {
        if have == want {
            first.get_or_insert(at);
            count += 1;
            match letters.next() {
                Some(next) => want = next,
                None => return Some(at - first.unwrap_or(0) + 1 - count),
            }
        }
    }
    None
}

mod narrowing;
pub use narrowing::Narrowing;

#[cfg(test)]
#[path = "file_find/search_tests.rs"]
pub(crate) mod search_tests;

#[cfg(test)]
#[path = "file_find/narrowing_tests.rs"]
mod narrowing_tests;

#[cfg(test)]
#[path = "file_find/layout_tests.rs"]
mod layout_tests;
