//! Tests only: text that is not plain English, for the helpers that shorten, pad, wrap or count text and for the readers of what
//! a stranger wrote. A name, a title or a path of the owner's own is Russian, and what an agent says may be Chinese, an emoji
//! with a joiner, a letter with its accent apart from it or a right-to-left run: none of that is a byte per letter, and a cut
//! or an index made as if it were panics on a character boundary or cuts a letter in two. `texts` is the corpus (each with a
//! name for the message of a failure), `each_cut` runs a helper over every text and every width, and `spliced` puts these
//! texts into the inputs of the fuzz tests (`mutate::run` does it for its last quarter), at the places where a reader looks at words.

use super::mutate::Rng;
use std::panic::{AssertUnwindSafe, catch_unwind};
use unicode_segmentation::UnicodeSegmentation;

/// The hostile texts: a name for each, and the text. Every kind of thing a count of bytes gets wrong: letters of two, three and
/// four bytes, letters that are wider or narrower than one cell, a letter in two parts, a mark with nothing before it, a letter
/// whose lower case is not as long as it is, a text that is one word, a text of nothing, a text of only spaces.
pub fn texts() -> Vec<(&'static str, String)> {
    let table: &[(&str, &str)] = &[
        ("empty", ""),
        ("spaces", "   \t \u{a0}\u{3000}  "),
        ("one_space", " "),
        ("ascii", "The quick brown fox jumps over the lazy dog"),
        ("cyrillic", "Привет, это очень длинное название вкладки на русском языке"),
        ("cyrillic_word", "Достопримечательность"),
        ("cjk", "日本語のタブの名前がとても長い場合の表示 中文标题很长很长很长"),
        ("korean", "한국어 제목이 아주 깁니다 정말로"),
        ("family", "👨\u{200d}👩\u{200d}👧\u{200d}👦 семья 👨\u{200d}👩\u{200d}👧\u{200d}👦 family 👨\u{200d}👩\u{200d}👧\u{200d}👦"),
        ("flags", "🇷🇺🇺🇸🇯🇵🇩🇪🇫🇷🇬🇧"),
        ("skin_tone", "👍🏽👍🏿👋🏻"),
        ("keycap", "1\u{fe0f}\u{20e3}2\u{fe0f}\u{20e3}3\u{fe0f}\u{20e3}"),
        ("combining", "e\u{301}e\u{301}e\u{301} a\u{300}\u{301}\u{302}\u{303}\u{304} n\u{303}"),
        ("lone_mark", "\u{301}\u{301}x\u{301}"),
        ("zalgo", "z\u{335}\u{321}\u{31b}\u{353}a\u{338}\u{34f}l\u{337}g\u{336}o\u{338}"),
        ("arabic", "مرحبا بالعالم هذا عنوان طويل جدا"),
        ("hebrew", "שלום עולם זה כותרת ארוכה מאוד"),
        ("bidi", "abc\u{202e}def\u{202c}ghi\u{200f}\u{200e}jkl\u{2067}mno\u{2069}"),
        ("four_byte", "𝒳𝒴𝒵𝔄𝔅ℭ 𠮷野家 𝟘𝟙𝟚"),
        ("zero_width", "\u{feff}text\u{200b}with\u{200b}zero\u{200d}width\u{2060}joiners"),
        ("line_separators", "a\u{2028}b\u{2029}c\u{85}d"),
        ("replacement", "\u{fffd}\u{fffd}\u{fffd}"),
        ("case_tricks", "İİİ ǅ ß ŉ \u{212a}elvin ΑΣ ΑΣΑ ǰ ﬃ ᾳ"),
        ("wide_and_narrow", "ab日本cd한국ef"),
        ("controls", "a\0b\x1b[31mc\x07d\r\ne"),
        ("tabs", "\t\t\t x"),
        ("path", "/Users/зуев/Проекты/日本/👨\u{200d}👩\u{200d}👧\u{200d}👦/файл.rs"),
        ("ends_with_wide", "abcdefgh日"),
        ("starts_with_wide", "日abcdefgh"),
        ("four_byte_only", "𝒳𝒳𝒳𝒳𝒳𝒳𝒳𝒳"),
    ];
    let mut out: Vec<(&'static str, String)> = table.iter().map(|(name, text)| (*name, text.to_string())).collect();
    out.push(("emoji_long", "👩\u{200d}💻".repeat(100)));
    out.push(("one_long_word", "a".repeat(600)));
    out.push(("one_long_wide_word", "я".repeat(600)));
    out.push(("one_long_line_no_space", "日本語".repeat(300)));
    out
}

/// Runs `work` over every text with every width from 0 to `widest`, and over every text cut to every prefix of it (a text that is
/// still being typed or said). `work` is given the text, the width and the name; a panic is told with all three.
pub fn each_cut(widest: usize, mut work: impl FnMut(&str, usize)) {
    for (name, text) in texts() {
        for width in 0..=widest {
            if let Err(panic) = catch_unwind(AssertUnwindSafe(|| work(&text, width))) {
                let said = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()));
                panic!("`{name}` ({} chars, {} bytes) at width {width} made it panic: {}", text.chars().count(), text.len(), said.unwrap_or_default());
            }
        }
        // Every prefix at a place where a letter ends: what the text is while it is typed.
        for (at, ch) in text.char_indices() {
            let end = at + ch.len_utf8();
            let prefix = &text[..end];
            if let Err(panic) = catch_unwind(AssertUnwindSafe(|| work(prefix, widest / 2 + 1))) {
                let said = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()));
                panic!("`{name}` cut to {end} bytes made it panic: {}", said.unwrap_or_default());
            }
            // The cap is the same cut many times over for the long ones: three hundred prefixes say all there is.
            if end > 1200 {
                break;
            }
        }
    }
}

/// The texts that a reader that looks at words is put through in the fuzz tests: the short and the odd ones of `texts` (a long one
/// of them is `LONG` times over where a test wants it).
fn pieces() -> Vec<String> {
    texts().into_iter().map(|(_, text)| text).filter(|text| text.len() <= 160).collect()
}

/// `text` said over and over until it is longer than `chars` letters (itself where it has none): a long line of a hostile text that
/// is as long as a cut needs and no longer. `each_cut` gives a test the prefixes of the long texts, up to 1,200 bytes of them, two
/// thousand times: a line made of a fixed number of copies of each is megabytes a call.
pub fn long_of(text: &str, chars: usize) -> String {
    text.repeat(chars / text.chars().count().max(1) + 2)
}

/// The clusters that a cut by letters tears: a flag, a family of emoji, a letter with its accent, a key cap.
const AT_THE_CUT: [(&str, &str); 4] = [
    ("a flag", "\u{1F1F7}\u{1F1FA}"),
    ("a family", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}"),
    ("a letter with its accent", "e\u{301}"),
    ("a key cap", "1\u{fe0f}\u{20e3}"),
];

/// Runs `work(what, line, kept)` over lines that have a cluster at the cut of `most` letters: `most` letters of `x` with one of the clusters
/// put so that the count ends after one, two, ... all but one of its letters (a cut by letters tears it) and once after all of them (a cut
/// by letters is right), then `after`. `kept` is what a cut between whole clusters keeps of the line within the count: the `x`s, and the
/// cluster as well where it fits whole. `what` names the cluster, for the message of a failure (the line itself is `most` letters long).
pub fn each_cluster_at_the_cut(most: usize, after: &str, mut work: impl FnMut(&str, &str, &str)) {
    for (what, cluster) in AT_THE_CUT {
        let size = cluster.chars().count();
        for inside in 1..=size {
            let fill = "x".repeat(most - inside);
            let line = format!("{fill}{cluster}{after}");
            let kept = if inside == size { format!("{fill}{cluster}") } else { fill };
            work(what, &line, &kept);
        }
    }
}

/// `input` with some of these texts put in: at a place where a letter ends, in place of a word (a run of letters or digits), or
/// in place of what is between two quotes (the value of a JSON string, a quoted word of a config). One to three changes; what
/// is left is as valid as the input was, or as broken, but its texts are not ASCII.
pub fn spliced(rng: &mut Rng, input: &[u8]) -> Vec<u8> {
    let pieces = pieces();
    let mut out = input.to_vec();
    for _ in 0..1 + rng.below(3) {
        let piece = pieces[rng.below(pieces.len())].as_bytes().to_vec();
        match rng.below(3) {
            0 => {
                let mut at = rng.below(out.len() + 1);
                while at < out.len() && (out[at] & 0xc0) == 0x80 {
                    at += 1;
                }
                out.splice(at..at, piece);
            }
            1 => {
                let words: Vec<(usize, usize)> = {
                    let mut found = Vec::new();
                    let mut at = 0;
                    while at < out.len() {
                        if out[at].is_ascii_alphanumeric() {
                            let start = at;
                            while at < out.len() && out[at].is_ascii_alphanumeric() {
                                at += 1;
                            }
                            found.push((start, at));
                        } else {
                            at += 1;
                        }
                    }
                    found
                };
                if let Some(&(start, end)) = words.get(rng.below(words.len().max(1))) {
                    out.splice(start..end, piece);
                }
            }
            _ => {
                let quotes: Vec<usize> = out.iter().enumerate().filter(|(_, byte)| **byte == b'"').map(|(at, _)| at).collect();
                if quotes.len() >= 2 {
                    let first = rng.below(quotes.len() - 1);
                    let (open, close) = (quotes[first], quotes[first + 1]);
                    // A piece with a quote or a backslash in it would end the string early: none of these has.
                    out.splice(open + 1..close, piece);
                }
            }
        }
    }
    out
}

/// The letters of `text` that are not blanks, in order: a helper that makes a text one line, or trims it, keeps these.
pub fn bare(text: &str) -> String {
    text.chars().filter(|ch| !ch.is_whitespace()).collect()
}

/// What a cut of `text` to `most` letters owes, whatever it is cut by: no more letters than `most` (one, the ellipsis, where `most`
/// is nothing), and, with the ellipsis off its end, the start of the text, blanks aside (a helper may trim them or make them single).
pub fn assert_cut(text: &str, most: usize, out: &str) {
    let letters = out.chars().count();
    assert!(letters <= most.max(1), "{letters} letters in {out:?}, and {most} were asked for");
    let kept = out.strip_suffix('\u{2026}').unwrap_or(out);
    assert!(bare(text).starts_with(&bare(kept)), "{out:?} is not the start of the text");
}

/// `assert_cut`, and the cut is where a whole cluster of `text` ends: a family of emoji, a flag, a letter with its accents are not torn
/// (`assert_whole_start`). It is what a helper that cuts a person's text owes (`graphemes::head`), as `assert_cut` is what any cut owes.
pub fn assert_cut_whole(text: &str, most: usize, out: &str) {
    assert_cut(text, most, out);
    assert_whole_start(text, out.strip_suffix('\u{2026}').unwrap_or(out));
}

/// Whether the letters of `kept`, blanks aside, are those of a start of `text` that ends where a cluster ends.
pub fn is_whole_start(text: &str, kept: &str) -> bool {
    let want = bare(kept);
    if want.is_empty() {
        return true;
    }
    let mut seen = String::new();
    for cluster in text.graphemes(true) {
        seen.extend(cluster.chars().filter(|ch| !ch.is_whitespace()));
        if seen == want {
            return true;
        }
        if seen.len() > want.len() {
            break;
        }
    }
    false
}

/// Whether the letters of `kept`, blanks aside, are those of an end of `text` that begins where a cluster begins.
pub fn is_whole_end(text: &str, kept: &str) -> bool {
    let want = bare(kept);
    if want.is_empty() {
        return true;
    }
    let mut seen: Vec<char> = Vec::new();
    for cluster in text.graphemes(true).rev() {
        let mut letters: Vec<char> = cluster.chars().filter(|ch| !ch.is_whitespace()).collect();
        letters.extend(seen);
        seen = letters;
        if seen.iter().collect::<String>() == want {
            return true;
        }
        if seen.len() > want.chars().count() {
            break;
        }
    }
    false
}

/// The letters of `kept`, blanks aside, are those of a start of `text` that ends where a cluster ends. A cut that falls inside a cluster
/// (after the first member of a family, between the two letters of a flag, between a letter and its accent) is told with the text.
pub fn assert_whole_start(text: &str, kept: &str) {
    assert!(
        is_whole_start(text, kept),
        "{kept:?} does not end where a cluster of {text:?} ends: a family, a flag or a letter with its accent was cut in two"
    );
}

/// The same for the end of a text (a cut that keeps the tail, or the tail of a cut in the middle): `kept` is what begins where a cluster of
/// `text` begins.
pub fn assert_whole_end(text: &str, kept: &str) {
    assert!(
        is_whole_end(text, kept),
        "{kept:?} does not begin where a cluster of {text:?} begins: a family, a flag or a letter with its accent was cut in two"
    );
}

/// What a cut of `text` in the middle (`start` then the ellipsis then `end`, as a path or a name is cut) owes: no more letters than `most`,
/// and, for some ellipsis of `out`, a `start` that ends where a cluster of `text` ends and an `end` that begins where one begins. A text that
/// was not cut is its own answer.
pub fn assert_cut_ends(text: &str, most: usize, out: &str) {
    let letters = out.chars().count();
    assert!(letters <= most.max(1), "{letters} letters in {out:?}, and {most} were asked for");
    if out == text {
        return;
    }
    let whole = out.match_indices('\u{2026}').any(|(at, mark)| is_whole_start(text, &out[..at]) && is_whole_end(text, &out[at + mark.len()..]));
    assert!(whole, "{out:?} is not a start and an end of {text:?}, each at the edge of a cluster: a family, a flag or a letter with its accent was cut in two");
}

/// What a cut that keeps the end of `text` (the ellipsis, then the tail, as the end of a long path is shown) owes: no more letters than
/// `most`, and a tail that begins where a cluster of `text` begins.
pub fn assert_cut_tail(text: &str, most: usize, out: &str) {
    let letters = out.chars().count();
    assert!(letters <= most.max(1), "{letters} letters in {out:?}, and {most} were asked for");
    if out == text {
        return;
    }
    let kept = out.strip_prefix('\u{2026}').unwrap_or_else(|| panic!("{out:?} is a cut that does not begin with the mark"));
    assert!(bare(text).ends_with(&bare(kept)), "{out:?} is not the end of the text");
    assert_whole_end(text, kept);
}

/// Runs `work` over `base` with each of the short hostile texts put in at each place where a letter of `base` ends: a file that was
/// written by hand and has a name in Russian, or a flag, somewhere in it. A panic is told with the text and the place.
pub fn each_splice(base: &str, mut work: impl FnMut(&str)) {
    for (name, piece) in texts().into_iter().filter(|(_, text)| text.len() <= 160) {
        for at in base.char_indices().map(|(at, _)| at).chain(std::iter::once(base.len())) {
            let text = format!("{}{piece}{}", &base[..at], &base[at..]);
            if let Err(panic) = catch_unwind(AssertUnwindSafe(|| work(&text))) {
                let said = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()));
                panic!("`{name}` put in at byte {at} of {base:?} made it panic: {}", said.unwrap_or_default());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_texts_are_what_they_are_called() {
        let all = texts();
        let named = |name: &str| all.iter().find(|(known, _)| *known == name).map(|(_, text)| text.as_str()).unwrap_or_else(|| panic!("no `{name}`"));
        assert_eq!(named("empty"), "");
        assert!(named("spaces").trim().is_empty() && !named("spaces").is_empty());
        assert!(named("cyrillic").len() > named("cyrillic").chars().count(), "letters of two bytes");
        assert!(named("cjk").chars().any(|ch| ch.len_utf8() == 3), "letters of three bytes");
        assert!(named("four_byte").chars().any(|ch| ch.len_utf8() == 4), "letters of four bytes");
        assert!(named("family").contains('\u{200d}'), "a family is joined");
        assert!(named("one_long_word").len() >= 600 && !named("one_long_word").contains(' '));
        assert!(named("lone_mark").starts_with('\u{301}'), "a mark with nothing before it");
        let names: std::collections::HashSet<&str> = all.iter().map(|(name, _)| *name).collect();
        assert_eq!(names.len(), all.len(), "each text has a name of its own");
    }

    #[test]
    fn every_cut_is_given_every_width_and_the_prefixes() {
        let mut seen = 0;
        let mut widths = std::collections::BTreeSet::new();
        each_cut(5, |_, width| {
            seen += 1;
            widths.insert(width);
        });
        assert!(seen > 300, "{seen} calls");
        assert_eq!(widths.iter().copied().collect::<Vec<_>>(), vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn a_panic_is_told_with_the_text_that_made_it() {
        let outcome = catch_unwind(|| each_cut(3, |text, _| assert!(!text.contains('日'), "found it")));
        let said = outcome.expect_err("a panic").downcast_ref::<String>().cloned().unwrap_or_default();
        assert!(said.contains("cjk") && said.contains("found it"), "{said}");
    }

    #[test]
    fn the_mutated_input_has_hostile_text_in_it_and_is_valid_where_the_input_was() {
        let mut rng = Rng::new(11);
        let base = br#"{"type":"text","text":"hello world","n":12}"#;
        let (mut not_ascii, mut valid) = (0, 0);
        for _ in 0..400 {
            let out = spliced(&mut rng, base);
            not_ascii += usize::from(!out.is_ascii());
            valid += usize::from(std::str::from_utf8(&out).is_ok());
        }
        assert!(not_ascii > 300, "{not_ascii} of 400 are not ASCII");
        assert_eq!(valid, 400, "a piece is put at a place where a letter ends");
    }

    #[test]
    fn a_cut_inside_a_cluster_is_told_and_one_at_the_edge_of_a_cluster_is_not() {
        let family = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466} \u{441}\u{435}\u{43c}\u{44c}\u{44f}";
        let whole = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
        for kept in ["", whole, "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466} \u{441}\u{435}\u{43c}"] {
            assert_whole_start(family, kept);
        }
        for torn in ["\u{1F468}", "\u{1F468}\u{200d}", "\u{1F468}\u{200d}\u{1F469}", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}"] {
            assert!(catch_unwind(|| assert_whole_start(family, torn)).is_err(), "{torn:?} is half a family");
        }
        // A flag is two letters, a letter with its accent is two chars.
        assert!(catch_unwind(|| assert_whole_start("\u{1F1F7}\u{1F1FA}\u{1F1FA}\u{1F1F8}", "\u{1F1F7}\u{1F1FA}\u{1F1FA}")).is_err());
        assert!(catch_unwind(|| assert_whole_start("e\u{301}e\u{301}", "ee")).is_err(), "the accent is part of the letter before it");
        assert_whole_start("e\u{301}e\u{301}", "e\u{301}");
        // Blanks are aside: a cut that trims the blank that came before the cut is at the edge as well.
        assert_whole_start("ab  cd", "ab");
        // The end of a text is the same from the other side.
        for kept in ["", "\u{44f}", "\u{441}\u{435}\u{43c}\u{44c}\u{44f}", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}\u{441}\u{435}\u{43c}\u{44c}\u{44f}"] {
            assert_whole_end(&family.replace(' ', ""), kept);
        }
        for torn in ["\u{1F466}\u{441}\u{435}\u{43c}\u{44c}\u{44f}", "\u{200d}\u{1F466}\u{441}\u{435}\u{43c}\u{44c}\u{44f}", "\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}\u{441}\u{435}\u{43c}\u{44c}\u{44f}"] {
            assert!(catch_unwind(|| assert_whole_end(&family.replace(' ', ""), torn)).is_err(), "{torn:?} is the end of a family");
        }
        assert!(catch_unwind(|| assert_whole_end("e\u{301}e\u{301}", "\u{301}e\u{301}")).is_err());
        // What `assert_cut` asked of any cut is still asked.
        assert!(catch_unwind(|| assert_cut_whole("abcdef", 3, "abcd")).is_err(), "more letters than asked for");
        assert_cut_whole("e\u{301}e\u{301}e\u{301}", 3, "e\u{301}\u{2026}");
        assert!(catch_unwind(|| assert_cut_whole("e\u{301}e\u{301}e\u{301}", 3, "ee")).is_err());
    }

    #[test]
    fn a_long_text_is_longer_than_asked_and_less_than_twice_that_longer() {
        for (name, text) in texts() {
            let own = text.chars().count();
            let letters = long_of(&text, 100).chars().count();
            assert!(letters == 0 && own == 0 || letters > 100 && letters <= 100 + 2 * own, "`{name}` of {own} letters made {letters}");
        }
    }

    #[test]
    fn a_line_with_a_cluster_at_the_cut_is_kept_by_whole_clusters_and_a_cut_by_letters_tears_it() {
        let mut seen = Vec::new();
        each_cluster_at_the_cut(20, "tail", |what, line, kept| {
            assert_eq!(crate::graphemes::head(line, 20), kept, "{what}: a cut between whole clusters keeps what is said");
            let by_letters: String = line.chars().take(20).collect();
            seen.push((what.to_string(), by_letters == kept));
        });
        // A flag is two letters, a family seven, a letter with its accent two, a key cap three: one case for each place the count can end in them.
        assert_eq!(seen.len(), 2 + 7 + 2 + 3);
        // Only where the count ends after the whole cluster is a cut by letters right; everywhere else it keeps part of one.
        assert_eq!(seen.iter().filter(|(_, same)| *same).count(), 4, "{seen:?}");
    }

    #[test]
    fn a_cut_in_the_middle_and_one_that_keeps_the_end_are_told_where_they_tear_a_cluster() {
        let family = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
        let text = format!("ab{family}cd{family}ef");
        assert_cut_ends(&text, 7, "ab\u{2026}ef");
        assert_cut_ends(&text, 17, &format!("ab{family}\u{2026}ef"));
        assert!(catch_unwind(|| assert_cut_ends(&text, 7, "ab\u{1F468}\u{2026}ef")).is_err(), "half a family at the start");
        assert!(catch_unwind(|| assert_cut_ends(&text, 7, "ab\u{2026}\u{1F466}ef")).is_err(), "the last member of a family at the end");
        assert!(catch_unwind(|| assert_cut_ends(&text, 3, "ab\u{2026}ef")).is_err(), "more letters than asked for");
        assert_cut_ends("short", 9, "short");
        assert_cut_tail(&text, 3, "\u{2026}ef");
        assert_cut_tail(&text, 12, &format!("\u{2026}cd{family}ef"));
        assert!(catch_unwind(|| assert_cut_tail(&text, 12, &format!("\u{2026}\u{1F466}cd{family}ef"))).is_err(), "the end of a family");
        assert!(catch_unwind(|| assert_cut_tail(&text, 12, "ef")).is_err(), "a cut says that it is one");
    }
}
