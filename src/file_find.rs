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
/// many it leaves out.
pub fn find_counted(files: &[String], query: &str, most: usize) -> (Vec<usize>, usize) {
    // The paths here are git's, with `/` between the names; a word typed on Windows with `\` between them is read as it is there.
    let words: Vec<String> = query.split_whitespace().map(|word| crate::fold::lower(&crate::os_paths::with_slashes(word))).collect();
    if words.is_empty() {
        return (Vec::new(), 0);
    }
    let mut scored: Vec<(i64, usize)> =
        files.iter().enumerate().filter_map(|(at, path)| score(path, &words).map(|score| (score, at))).collect();
    let total = scored.len();
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0).then_with(|| files[a.1].len().cmp(&files[b.1].len())).then_with(|| files[a.1].cmp(&files[b.1]))
    });
    scored.truncate(most);
    (scored.into_iter().map(|(_, at)| at).collect(), total)
}

/// A letter as it is compared, one letter for one, so that a place in a text is a place in the other: `fold::letter`, which also takes the sigma that ends a word for the sigma of the
/// middle, so that a name that ends in one is marked for its capitals and for either small spelling (b2849).
pub(crate) fn plain(letter: char) -> char {
    crate::fold::letter(letter)
}

/// Where in a path the words of a query are, as the places of its characters, in order: the letters a row of what was
/// found shows stronger. Each word is taken where `word_score` first finds it, so that what is marked is what put the file
/// where it is: a piece of the name, a piece of the folders, its letters in that order in the name, and in the whole path.
pub fn marks(path: &str, query: &str) -> Vec<usize> {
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

/// How well a path goes with the words, or not at all.
pub(crate) fn score(path: &str, words: &[String]) -> Option<i64> {
    let lower = crate::fold::lower(path);
    let name_at = lower.rfind('/').map_or(0, |at| at + 1);
    let (folders, name) = lower.split_at(name_at);
    let mut total = 0;
    for word in words {
        total += word_score(folders, name, word)?;
    }
    Some(total - lower.len() as i64)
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
    let whole = format!("{folders}{name}");
    spread_of(&whole, word).map(|spread| 800 - spread as i64)
}

/// How many letters lie between the first and the last of a word's, when its
/// letters are in a text in that order; the earliest such places are taken.
pub(crate) fn spread_of(text: &str, word: &str) -> Option<usize> {
    let mut letters = word.chars();
    let mut want = letters.next()?;
    let (mut first, mut count) = (None, 0);
    for (at, have) in text.chars().enumerate() {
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
