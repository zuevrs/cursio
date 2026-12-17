//! The voice of the pages that a person reads first (the owner's words of 2026-11-13: the docs "are not selling, not for the user").
//!
//! Two things are held, because both went wrong once and no test saw it. The words of the workshop (the role that runs the merges, the golden check, `round r52`, a pack,
//! `build104`, `fix90`, `design12`, `A767`; not `worker`, which is the window's own word for an agent that a Manager starts since his A1265 of 2026-12-05) mean nothing to somebody who has just downloaded the app, and a sentence of more than 45 words in the README or in the guide is not
//! read to its end (the old README had 18 of them, the old guide 17). Both are read from the PROSE of a page, so a command in a block of code may say `build` and a table may
//! be dense. A word that has to stay, or a sentence that has to stay long, gets a row in a table below with its reason, and a row that nothing needs any more is a fault: the tables only shrink.
//!
//! The pages that are read are `USER_PAGES`. `docs/REFERENCE.md` (the tables and the mechanics, read by looking a thing up), `docs/RELEASE.md` and `docs/WINDOWS_PC.md` (for the people
//! who make a release and who set up the PC that builds the Windows zip) are `LEFT_ALONE`, and a page of `docs/` that is in neither list fails, so a new page cannot slip past. `SECURITY.md`
//! and `NOTICES.md` are not read either: they are the project's own statements and wait for their owner. Only the length of the sentences of `SECURITY.md` is counted (the last test of the sentences).
//!
//! How the prose is read (the same rules as a script that measured the old pages, so the numbers of the audit and of this test agree): fenced code is dropped, a link keeps its words and loses
//! its address, an inline code span counts as ONE word, a table row is no sentence, a heading, a list item and a paragraph each end a sentence, and a full stop, `!` or `?` followed by a space and a
//! capital letter, a backtick, a bracket, a quote or a digit ends one too. The alt text of a picture is read as sentences of its own, because a person who cannot see the picture reads only that.
//! A word is a whitespace-separated piece with a letter or a digit in it.


/// The pages a person who uses Cursio reads: the README, the index of `docs/` and the pages for the people who use the app.
const USER_PAGES: [&str; 12] = [
    "README.md",
    "docs/README.md",
    "docs/GUIDE.md",
    "docs/INSTALL.md",
    "docs/agents.md",
    "docs/remote.md",
    "docs/scripts.md",
    "docs/tmux.md",
    "docs/WINDOWS.md",
    "docs/plugins.md",
    "docs/plugin_lists.md",
    "docs/plugin-blocks.md",
];

/// The pages of `docs/` that are not read, and why. Every page of the folder is in this table or in `USER_PAGES`.
const LEFT_ALONE: [(&str, &str); 3] = [
    ("docs/REFERENCE.md", "the tables and the mechanics live there, and a person looks a thing up in it instead of reading it from the top"),
    ("docs/RELEASE.md", "it is for the people who make a release"),
    ("docs/WINDOWS_PC.md", "it is for the people who set up the Windows PC that builds the zip"),
];

/// The pages whose sentences are counted: the two that a person reads from the top and to the end.
const SENTENCE_PAGES: [&str; 2] = ["README.md", "docs/GUIDE.md"];

/// The most words that a sentence of those pages may have.
const MOST_WORDS: usize = 45;

/// The words of the workshop that a page may keep, as `(page, the word found in lower case, why)`. None is needed now.
const WORD_PARDONS: [(&str, &str, &str); 0] = [];

/// The sentences that may stay longer than `MOST_WORDS`, as `(page, how the sentence begins, why)`. None is needed now.
const SENTENCE_PARDONS: [(&str, &str, &str); 0] = [];

// ---- reading ---------------------------------------------------------------------------------------------------------------------

/// The text of a page of the repository, with one kind of line end.
fn page(relative: &str) -> String {
    let path = crate::testkit::tree::root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{relative}: {error}")).replace("\r\n", "\n")
}

/// Whether a line is a heading: one to six `#` and a space.
fn is_a_heading(line: &str) -> bool {
    let hashes = line.chars().take_while(|ch| *ch == '#').count();
    (1..=6).contains(&hashes) && line[hashes..].starts_with(' ')
}

/// Whether a line begins a block of its own: a heading, an item of a list, or a line of HTML (a picture).
fn begins_a_block(line: &str) -> bool {
    if is_a_heading(line) {
        return true;
    }
    if line.starts_with("- ") || line.starts_with("* ") || line.starts_with('<') {
        return true;
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && (line[digits..].starts_with(". ") || line[digits..].starts_with(") "))
}

/// A line without the mark that begins its block (`## `, `- `, `3. `).
fn without_the_mark(line: &str) -> &str {
    let hashes = line.chars().take_while(|ch| *ch == '#').count();
    if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
        return &line[hashes + 1..];
    }
    if line.starts_with("- ") || line.starts_with("* ") {
        return &line[2..];
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && (line[digits..].starts_with(". ") || line[digits..].starts_with(") ")) {
        return &line[digits + 2..];
    }
    line
}

/// The blocks of prose of a page with the number of the line each begins at: a paragraph, an item of a list, a heading, a line of HTML. A table row and what is
/// in a fence are no prose, and a blank line ends a paragraph.
fn blocks(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let (mut block, mut begun, mut fenced): (Vec<&str>, usize, bool) = (Vec::new(), 0, false);
    fn end(found: &mut Vec<(usize, String)>, block: &mut Vec<&str>, begun: usize) {
        if !block.is_empty() {
            found.push((begun, block.join(" ")));
            block.clear();
        }
    }
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            end(&mut found, &mut block, begun);
            fenced = !fenced;
        } else if fenced {
            continue;
        } else if line.is_empty() || line.starts_with('|') {
            end(&mut found, &mut block, begun);
        } else {
            if begins_a_block(line) {
                end(&mut found, &mut block, begun);
            }
            if block.is_empty() {
                begun = index + 1;
            }
            block.push(without_the_mark(line));
            // A heading is a block by itself, so the line under it is another one even with no blank line between.
            if is_a_heading(line) {
                end(&mut found, &mut block, begun);
            }
        }
    }
    end(&mut found, &mut block, begun);
    found
}

/// What an `alt="..."` or `alt='...'` in a block says.
fn alts_of(block: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = block;
    while let Some(at) = rest.find("alt") {
        rest = &rest[at + 3..];
        let after = rest.trim_start();
        let Some(after) = after.strip_prefix('=') else { continue };
        let after = after.trim_start();
        let Some(quote) = after.chars().next().filter(|ch| *ch == '"' || *ch == '\'') else { continue };
        let inside = &after[1..];
        if let Some(end) = inside.find(quote) {
            found.push(inside[..end].to_string());
            rest = &inside[end + 1..];
        }
    }
    found
}

/// A block with its HTML tags, the addresses of its links and pictures, and its emphasis taken out, and every inline code span made one word, `CODE`.
fn plain(block: &str) -> String {
    // HTML tags: from `<` to the next `>`.
    let mut without_tags = String::new();
    let mut rest = block;
    while let Some(open) = rest.find('<') {
        match rest[open..].find('>') {
            Some(close) => {
                without_tags.push_str(&rest[..open]);
                without_tags.push(' ');
                rest = &rest[open + close + 1..];
            }
            None => break,
        }
    }
    without_tags.push_str(rest);
    // Links and pictures: `[words](address)` and `![words](address)` keep the words.
    let chars: Vec<char> = without_tags.chars().collect();
    let mut linked = String::new();
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == '[' {
            let close = (at + 1..chars.len()).find(|index| chars[*index] == ']');
            let words_end = close.filter(|close| !chars[at + 1..*close].contains(&'[') && chars.get(close + 1) == Some(&'('));
            if let Some(close) = words_end
                && let Some(end) = (close + 2..chars.len()).find(|index| chars[*index] == ')')
            {
                if linked.ends_with('!') {
                    linked.pop();
                }
                linked.extend(&chars[at + 1..close]);
                at = end + 1;
                continue;
            }
        }
        linked.push(chars[at]);
        at += 1;
    }
    // Inline code: from a backtick to the next one is one word. A backtick that is never closed stays as it is.
    let mut coded = String::new();
    let mut rest = linked.as_str();
    while let Some(open) = rest.find('`') {
        let Some(close) = rest[open + 1..].find('`') else { break };
        coded.push_str(&rest[..open]);
        coded.push_str(" CODE ");
        rest = &rest[open + close + 2..];
    }
    coded.push_str(rest);
    coded.replace("**", "").replace('*', " ")
}

/// The sentences of a text: it is cut after a full stop, `!` or `?` that is followed by white space and then a capital letter, a digit, a backtick, a bracket, a quote or the
/// mark of a modifier key (a sentence of these pages may begin with `⌘T`).
fn sentences(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut begun = 0;
    let indexed: Vec<(usize, char)> = text.char_indices().collect();
    for (at, (position, ch)) in indexed.iter().enumerate() {
        if !matches!(*ch, '.' | '!' | '?') {
            continue;
        }
        let spaces = indexed[at + 1..].iter().take_while(|(_, next)| next.is_whitespace()).count();
        let Some((next_at, next)) = indexed.get(at + 1 + spaces) else { continue };
        if spaces > 0 && (next.is_ascii_uppercase() || next.is_ascii_digit() || matches!(*next, '`' | '(' | '"' | '[' | '⌘' | '⌃' | '⌥' | '⇧')) {
            found.push(&text[begun..*position + ch.len_utf8()]);
            begun = *next_at;
        }
    }
    found.push(&text[begun..]);
    found.into_iter().filter(|sentence| !sentence.trim().is_empty()).collect()
}

/// How many words a sentence has: the pieces between white space that have a letter or a digit in them.
fn words_in(sentence: &str) -> usize {
    sentence.split_whitespace().filter(|piece| piece.chars().any(|ch| ch.is_ascii_alphanumeric())).count()
}

/// A sentence that is too long, with the line of its block and how it begins.
#[derive(Debug, PartialEq)]
struct Long {
    line: usize,
    words: usize,
    begins: String,
}

/// The sentences of `text` of more than `most` words.
fn long_sentences(text: &str, most: usize) -> Vec<Long> {
    let mut found = Vec::new();
    for (line, block) in blocks(text) {
        let body = plain(&block);
        let alt_sentences: Vec<String> = alts_of(&block).iter().flat_map(|alt| sentences(alt).into_iter().map(str::to_string).collect::<Vec<_>>()).collect();
        for sentence in sentences(&body).into_iter().map(str::to_string).chain(alt_sentences) {
            let words = words_in(&sentence);
            if words > most {
                found.push(Long { line, words, begins: sentence.trim().chars().take(60).collect() });
            }
        }
    }
    found
}

/// A word of the workshop found in a page: where, which kind, and what it was.
#[derive(Debug, PartialEq)]
struct Hit {
    line: usize,
    kind: &'static str,
    text: String,
}

/// The pieces of a line that are words: runs of letters, digits and `_`, with the byte where each begins.
fn pieces(line: &str) -> Vec<&str> {
    line.split(|ch: char| !(ch.is_alphanumeric() || ch == '_')).filter(|piece| !piece.is_empty()).collect()
}

/// Whether `piece` is `stem` and then at least one digit (`build104`).
fn stem_and_digits(piece: &str, stem: &str) -> bool {
    let lower = piece.to_ascii_lowercase();
    lower.strip_prefix(stem).is_some_and(|rest| rest.chars().next().is_some_and(|ch| ch.is_ascii_digit()))
}

/// The words of the workshop in the prose of a page (a fence is not read, and a link's address is, because a link to a file of the workshop would be a fault too).
fn workshop_words(text: &str) -> Vec<Hit> {
    // The role that merges is built from two pieces, as `tree_hygiene_tests` builds it: this file is a page of the repository too, and that test reads every one.
    let role = concat!("orchestr", "ator");
    let mut found = Vec::new();
    let mut fenced = false;
    for (index, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut before = "";
        for piece in pieces(line) {
            let lower = piece.to_ascii_lowercase();
            let kind = if lower == role || lower == format!("{role}s") {
                Some(role)
            } else if lower == "golden" {
                Some("golden")
            } else if lower == "pack" || lower == "packs" {
                Some("pack")
            } else if before.eq_ignore_ascii_case("round") && lower.strip_prefix('r').is_some_and(|rest| !rest.is_empty() && rest.chars().all(|ch| ch.is_ascii_digit())) {
                Some("round r")
            } else if stem_and_digits(piece, "build") {
                Some("build+digits")
            } else if stem_and_digits(piece, "fix") {
                Some("fix+digits")
            } else if stem_and_digits(piece, "design") {
                Some("design+digits")
            } else if piece.len() == 4 && piece.starts_with('A') && piece[1..].chars().all(|ch| ch.is_ascii_digit()) {
                Some("A+3 digits")
            } else {
                None
            };
            if let Some(kind) = kind {
                found.push(Hit { line: index + 1, kind, text: piece.to_string() });
            }
            before = piece;
        }
    }
    found
}

/// The rows of a table of pardons for `page` that nothing needs any more: `is_needed` is asked of each row's second cell.
fn unneeded<'a>(pardons: &[(&'a str, &'a str, &'a str)], page: &str, is_needed: impl Fn(&str) -> bool) -> Vec<&'a str> {
    pardons.iter().filter(|(file, what, _)| *file == page && !is_needed(what)).map(|(_, what, _)| *what).collect()
}

// ---- the pages -------------------------------------------------------------------------------------------------------------------

#[test]
fn the_pages_a_person_reads_do_not_use_the_words_of_the_workshop() {
    let mut told = Vec::new();
    for rel in USER_PAGES {
        let hits = workshop_words(&page(rel));
        for hit in &hits {
            let pardoned = WORD_PARDONS.iter().any(|(file, word, _)| *file == rel && *word == hit.text.to_ascii_lowercase());
            if !pardoned {
                told.push(format!("{rel}:{}: `{}` ({})", hit.line, hit.text, hit.kind));
            }
        }
        let gone = unneeded(&WORD_PARDONS, rel, |word| hits.iter().any(|hit| hit.text.eq_ignore_ascii_case(word)));
        assert!(gone.is_empty(), "{rel} no longer has {gone:?}: take the row out of WORD_PARDONS");
    }
    assert!(
        told.is_empty(),
        "these words are the workshop's, and mean nothing to a person who uses Cursio. Say what is meant in the words of the window (a Thread, a Task, a Worktree), or give the \
         word a row in WORD_PARDONS with its reason:\n{}",
        told.join("\n")
    );
}

#[test]
fn no_sentence_of_the_readme_or_the_guide_is_over_45_words() {
    let mut told = Vec::new();
    for rel in SENTENCE_PAGES {
        let longs = long_sentences(&page(rel), MOST_WORDS);
        for long in &longs {
            let pardoned = SENTENCE_PARDONS.iter().any(|(file, begins, _)| *file == rel && long.begins.starts_with(begins));
            if !pardoned {
                told.push(format!("{rel}:{}: {} words, \"{}...\"", long.line, long.words, long.begins));
            }
        }
        let gone = unneeded(&SENTENCE_PARDONS, rel, |begins| longs.iter().any(|long| long.begins.starts_with(begins)));
        assert!(gone.is_empty(), "{rel} no longer has a long sentence that begins {gone:?}: take the row out of SENTENCE_PARDONS");
    }
    assert!(
        told.is_empty(),
        "a sentence of more than {MOST_WORDS} words is not read to its end. Cut it in two, or give it a row in SENTENCE_PARDONS with its reason:\n{}",
        told.join("\n")
    );
}

/// `SECURITY.md` is not read for its words (it waits for its owner), but its sentences are counted: it had seven of more than 45 words (the plugin paragraph,
/// the copy of a folder with no git, the programs that are looked for on the PATH), each cut into two or three with no word of a promise changed.
#[test]
fn no_sentence_of_security_md_is_over_45_words() {
    let told: Vec<String> = long_sentences(&page("SECURITY.md"), MOST_WORDS)
        .iter()
        .map(|long| format!("SECURITY.md:{}: {} words, \"{}...\"", long.line, long.words, long.begins))
        .collect();
    assert!(told.is_empty(), "a sentence of more than {MOST_WORDS} words is not read to its end. Cut it in two:\n{}", told.join("\n"));
}

/// The rail's mark is a quiet rounded mark with a dot, as the reference says. The template of the config file, which a person opens to change the rail, went on saying "a circle
/// for every coding agent" after the pages had been mended, so the template and the row of the reference tell the mark in the same words.
#[test]
fn the_template_and_the_reference_tell_the_mark_of_the_rail_in_the_same_words() {
    let mark = "a quiet rounded mark and a dot for every coding agent";
    let reference = page("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `[rail]` |")).expect("docs/REFERENCE.md has a row for [rail]");
    assert!(row.contains(mark), "the [rail] row of docs/REFERENCE.md does not say {mark:?}: {row}");
    let lines: Vec<&str> = crate::config::TEMPLATE.lines().collect();
    let at = lines.iter().position(|line| line.starts_with("# The rail:")).expect("the template tells the rail");
    let paragraph = lines[at..].iter().take_while(|line| line.starts_with("# ") && !line.starts_with("# [")).map(|line| &line[2..]).collect::<Vec<_>>().join(" ");
    assert!(paragraph.contains(mark), "the paragraph of the template that tells the rail does not say {mark:?}: {paragraph}");
}

#[test]
fn every_page_of_the_docs_folder_is_read_or_left_alone_on_purpose() {
    let folder = crate::testkit::tree::root().join("docs");
    let mut listed: Vec<String> = std::fs::read_dir(&folder)
        .expect("docs/ is there")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| name.ends_with(".md"))
        .map(|name| format!("docs/{name}"))
        .collect();
    listed.sort();
    assert!(listed.len() >= 10, "{listed:?}: the folder has fewer pages than the lint knows of");
    let known = |name: &String| USER_PAGES.contains(&name.as_str()) || LEFT_ALONE.iter().any(|(left, _)| left == name);
    let unknown: Vec<&String> = listed.iter().filter(|name| !known(name)).collect();
    assert!(unknown.is_empty(), "{unknown:?} is a page of docs/ that the voice lint neither reads nor leaves alone: put it in USER_PAGES, or in LEFT_ALONE with a reason");
    for name in USER_PAGES.iter().filter(|name| name.starts_with("docs/")) {
        assert!(listed.iter().any(|have| have == name), "{name} is in USER_PAGES and is not in docs/ any more");
    }
    for (name, why) in LEFT_ALONE {
        assert!(listed.iter().any(|have| have == name), "{name} is in LEFT_ALONE and is not in docs/ any more");
        assert!(!why.is_empty() && !USER_PAGES.contains(&name), "{name}: a page that is left alone has a reason and is not also read");
    }
    for rel in SENTENCE_PAGES {
        assert!(USER_PAGES.contains(&rel), "{rel} has its sentences counted and is not a page that is read");
    }
}

#[test]
fn every_row_of_the_tables_of_pardons_says_why() {
    for (file, word, why) in WORD_PARDONS {
        assert!(USER_PAGES.contains(&file) && !word.is_empty() && !why.trim().is_empty(), "{file}: {word}: a pardon names a page that is read, a word, and a reason");
    }
    for (file, begins, why) in SENTENCE_PARDONS {
        assert!(SENTENCE_PAGES.contains(&file) && !begins.is_empty() && !why.trim().is_empty(), "{file}: {begins}: a pardon names a page whose sentences are counted, how the sentence begins, and a reason");
    }
}

// ---- the reading itself, with the hostile cases ----------------------------------------------------------------------------------

/// What the old README said of the switch between a Terminal and a Thread, as it was written before the README was made short (`25c52c2fe`).
const THE_OLD_PARAGRAPH: &str = "A pane is a Terminal, which is the agent's own screen, or a Thread, which Cursio draws: what the agent reads, edits and runs as rows, its questions as cards with Allow and Reject, and at the end of a turn what changed, with Review, Undo all and Keep all. The key ⌃⌘T switches between the two (so do a line of the palette, a line of the pane's `...` menu and the icon of the pane's head, Show Thread or Show Terminal, which the calm head leaves out until Customize view turns it on), and the agent goes back to the session it is in, so what was said is there. *New Thread* in the palette (⌥⌘N) starts a Thread.";

/// `n` plain words, `w1 w2 w3 ...`, ended with a full stop.
fn of_words(n: usize) -> String {
    let mut text = (1..=n).map(|index| format!("w{index}")).collect::<Vec<_>>().join(" ");
    text.push('.');
    text
}

#[test]
fn the_old_voice_is_caught_with_the_count_a_script_gave_it() {
    let longs = long_sentences(THE_OLD_PARAGRAPH, MOST_WORDS);
    assert_eq!(longs.iter().map(|long| (long.line, long.words)).collect::<Vec<_>>(), [(1, 50), (1, 62)], "{longs:?}");
    assert!(longs[0].begins.starts_with("A pane is a Terminal, which is the agent's own screen"), "{longs:?}");
    assert!(longs[1].begins.starts_with("The key ⌃⌘T switches between the two"), "{longs:?}");
}

#[test]
fn a_sentence_of_46_words_is_told_and_one_of_45_is_not() {
    assert!(long_sentences(&of_words(45), MOST_WORDS).is_empty());
    let told = long_sentences(&of_words(46), MOST_WORDS);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].words, 46);
    // Two sentences of 45 are two sentences, and not one of 90.
    let two = format!("{} {}", of_words(45).replace("w1 ", "W1 "), of_words(45).replace("w1 ", "X1 "));
    assert!(long_sentences(&two, MOST_WORDS).is_empty(), "{two}");
}

#[test]
fn a_sentence_that_begins_with_the_mark_of_a_key_is_a_sentence_of_its_own() {
    let text = format!("{} ⌘T opens a tab. ⌥⌘T opens a Terminal, and ⇧⌘D splits it down.", of_words(40));
    assert!(long_sentences(&text, MOST_WORDS).is_empty(), "{text}");
    assert_eq!(sentences(&text).len(), 3, "{text}");
}

#[test]
fn an_inline_code_span_is_one_word_and_a_link_keeps_its_words_and_not_its_address() {
    let span = format!("{} `a b c d e f g h i j k l m n o p`.", of_words(44).trim_end_matches('.'));
    assert!(long_sentences(&span, MOST_WORDS).is_empty(), "a span of 16 words is one word: {span}");
    let more = format!("{} `x` `y`.", of_words(44).trim_end_matches('.'));
    assert_eq!(long_sentences(&more, MOST_WORDS).len(), 1, "two spans after 44 words are 46");
    // 43 words and the two words of a link are 45; the address, and the words of a title that follows it, are not counted.
    let link = format!("{} [the guide](docs/GUIDE.md \"a title with seven more words in it\").", of_words(43).trim_end_matches('.'));
    assert!(long_sentences(&link, MOST_WORDS).is_empty(), "the words of a link count, its address and its title do not: {link}");
    let words = format!("{} [the whole guide](x).", of_words(44).trim_end_matches('.'));
    assert_eq!(long_sentences(&words, MOST_WORDS).len(), 1, "three words of a link after 44 are 47");
}

#[test]
fn a_table_row_is_no_sentence_and_a_list_item_a_heading_and_a_paragraph_each_end_one() {
    let long = of_words(40).trim_end_matches('.').to_string();
    let table = format!("| {long} | {long} | {long} |\n| --- | --- | --- |\n");
    assert!(long_sentences(&table, MOST_WORDS).is_empty());
    // Three items of 30 words with no full stop between them are three sentences, not one of 90.
    let items = format!("- {}\n- {}\n- {}\n", of_words(30).trim_end_matches('.'), of_words(30).trim_end_matches('.'), of_words(30).trim_end_matches('.'));
    assert!(long_sentences(&items, MOST_WORDS).is_empty(), "{items}");
    let numbered = "1. one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty twenty-one twenty-two\n2. one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty twenty-one twenty-two\n";
    assert!(long_sentences(numbered, MOST_WORDS).is_empty());
    // A heading and the paragraph under it with no blank line between are two blocks.
    let heading = format!("## {}\n{}\n", of_words(30).trim_end_matches('.'), of_words(30).trim_end_matches('.'));
    assert!(long_sentences(&heading, MOST_WORDS).is_empty(), "{heading}");
    // Lines of one paragraph are one block.
    let lines = format!("{}\n{}\n", of_words(30).trim_end_matches('.'), of_words(30));
    assert_eq!(long_sentences(&lines, MOST_WORDS).len(), 1, "{lines}");
}

#[test]
fn fenced_code_is_no_prose() {
    let text = format!("```sh\n{}\n```\nshort.\n", of_words(60));
    assert!(long_sentences(&text, MOST_WORDS).is_empty());
    let alone = format!("~~~\n{}\n~~~\n", of_words(60));
    assert!(long_sentences(&alone, MOST_WORDS).is_empty());
    let words = format!("```\nthe {} ran build104\n```\nA plain line.\n", concat!("orchestr", "ator"));
    assert!(workshop_words(&words).is_empty(), "{:?}", workshop_words(&words));
}

#[test]
fn the_alt_text_of_a_picture_is_read_as_sentences_of_its_own() {
    let long = format!("<img alt=\"{}\" src=\"docs/img/x.png\">\n", of_words(46));
    assert_eq!(long_sentences(&long, MOST_WORDS).len(), 1, "{long}");
    let quoted = format!("<img src=\"x.gif\" alt='{}'>\n", of_words(46));
    assert_eq!(long_sentences(&quoted, MOST_WORDS).len(), 1, "{quoted}");
    // Split in sentences, the same words are fine.
    let split = format!("<img alt=\"{} {}\" src=\"x.png\">\n", of_words(30).replace("w1 ", "A1 "), of_words(30).replace("w1 ", "B1 "));
    assert!(long_sentences(&split, MOST_WORDS).is_empty(), "{split}");
    // A picture in Markdown keeps its alt as words of the sentence.
    let markdown = format!("![{}](x.png)\n", of_words(46).trim_end_matches('.'));
    assert_eq!(long_sentences(&markdown, MOST_WORDS).len(), 1, "{markdown}");
}

#[test]
fn a_full_stop_ends_a_sentence_only_before_white_space_and_a_capital_a_quote_a_bracket_a_backtick_or_a_digit() {
    let one = |text: &str| sentences(text).len();
    assert_eq!(one("It is version 1.5 of the app."), 1, "a number with a point is no end");
    assert_eq!(one("Use it, e.g. in a pane."), 1, "a small letter after the point is no new sentence");
    assert_eq!(one("It ends. Next one."), 2);
    assert_eq!(one("It ends! `code` begins. (A bracket) begins. \"A quote\" begins. [A link] begins. 3 begins."), 6);
    assert_eq!(one("Is it? yes."), 1);
    assert_eq!(one("No end"), 1);
    assert_eq!(one(""), 0);
}

#[test]
fn the_words_of_the_workshop_are_found_whole_and_in_any_case() {
    let role = concat!("orchestr", "ator");
    let line = format!("The {role} ran the Golden check in round r52 with build104, fix90 and design12 (A767) in a pack of Packs and {role}s.");
    let kinds: Vec<&str> = workshop_words(&line).iter().map(|hit| hit.kind).collect();
    assert_eq!(kinds, [role, "golden", "round r", "build+digits", "fix+digits", "design+digits", "A+3 digits", "pack", "pack", role], "{:?}", workshop_words(&line));
    // Mended to the new fact (his A1265, 2026-12-05): `worker` is the window's own word for an agent that a Manager starts, so a page may say it.
    assert!(workshop_words("A Worker asks, and the workers end.").is_empty(), "{:?}", workshop_words("A Worker asks, and the workers end."));
    assert_eq!(workshop_words("a\nb\nA pack\n")[0].line, 3, "the line is the one of the file");
}

#[test]
fn a_word_that_only_begins_or_ends_like_a_workshop_word_is_not_one() {
    let role = concat!("orchestr", "ation");
    let line = format!(
        "The workflow, a network, the package, to unpack, a backpack, packaging, a rebuild, the builder, building 3, the {role}, it was fixed, the designs, A12, A1234, ABCD, a round of 3, round robin, the golden_ratio."
    );
    assert!(workshop_words(&line).is_empty(), "{:?}", workshop_words(&line));
    // The version of a tool with a digit after a plain word is not a build number.
    assert!(workshop_words("macOS 15, Windows 10, Rust 1.99.1, the A key, Claude Code 2.1.9").is_empty());
}

#[test]
fn a_pardon_that_nothing_needs_is_told_and_one_that_is_needed_is_not() {
    let table = [("README.md", "golden", "a dog"), ("docs/GUIDE.md", "pack", "a rucksack"), ("README.md", "fix90", "a bee")];
    let gone = unneeded(&table, "README.md", |word| word == "golden");
    assert_eq!(gone, ["fix90"]);
    assert!(unneeded(&table, "docs/GUIDE.md", |_| true).is_empty());
    assert!(unneeded(&[], "README.md", |_| false).is_empty());
}

#[test]
fn the_pages_that_are_read_are_there_and_say_something() {
    for rel in USER_PAGES {
        let text = page(rel);
        assert!(text.lines().count() > 5, "{rel} is nearly empty");
        assert!(blocks(&text).len() > 3, "{rel}: no prose was found in it: the lint would pass on a page that it cannot read");
    }
    // The reading finds the sentences of a real page: the README has more than thirty. Mended to the new fact (A881): the README is a calm first page of
    // one sentence, one picture and four short parts (43 sentences by this reading), and the floor was a hundred for the long page it replaced; the floor
    // still says that the reading finds sentences and does not pass on a page that it cannot read, and the guide, which is long, is held by the one above.
    let readme = page("README.md");
    let count: usize = blocks(&readme).iter().map(|(_, block)| sentences(&plain(block)).len()).sum();
    assert!(count > 30, "{count} sentences in the README");
}

// ---- the names of buttons ----------------------------------------------------------------------------------------------------------------

/// The buttons of Settings, Computers that were given other words, and the way to them that was written with the old name of the page, each with the words that stand now. A page that says the
/// old words sends a person to a button, or a page, that is not there.
const RETIRED_NAMES: [(&str, &str); 4] = [
    ("Install there", "Install Cursio"),
    ("Update there", "Update Cursio"),
    ("Settings, Other computers", "Settings, Computers"),
    ("settings of Other computers", "Settings, Computers"),
];

/// The files that say where a button is, for a person who uses Cursio and for the one who makes a release: the README, every page of `docs/`, the notes and the script of the Windows zip, the
/// script of the Mac app and the workflows that make a release. The record of what changed in each release is no such file: it says what a button was called then.
fn files_that_name_buttons() -> Vec<String> {
    let root = crate::testkit::tree::root();
    let mut files = vec!["README.md".to_string(), "bundle.sh".to_string()];
    for (folder, kinds) in [("docs", &["md"][..]), ("release/windows", &["md", "ps1"][..]), (".github/workflows", &["yml"][..])] {
        let mut names: Vec<String> = std::fs::read_dir(root.join(folder))
            .unwrap_or_else(|error| panic!("{folder}: {error}"))
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().extension().and_then(|kind| kind.to_str()).is_some_and(|kind| kinds.contains(&kind)))
            .map(|entry| format!("{folder}/{}", entry.file_name().to_string_lossy()))
            .collect();
        names.sort();
        files.extend(names);
    }
    files
}

/// The lines of `text` that say one of `retired` as it was: `(line, the old words, the words now)`.
fn stale_names<'a>(text: &str, retired: &[(&'a str, &'a str)]) -> Vec<(usize, &'a str, &'a str)> {
    let mut found = Vec::new();
    for (at, line) in text.lines().enumerate() {
        for (old, now) in retired {
            if line.contains(old) {
                found.push((at + 1, *old, *now));
            }
        }
    }
    found
}

#[test]
fn a_line_that_names_a_button_by_the_words_that_it_had_is_found_and_the_others_are_not() {
    let text = "Put Cursio there: **Install there**.\nThe button **Install Cursio** copies it.\n**Install there** then goes the way of **Update there**.\nIt is in (Settings, Other computers) or in the settings of Other computers.\n";
    assert_eq!(
        stale_names(text, &RETIRED_NAMES),
        [
            (1, "Install there", "Install Cursio"),
            (3, "Install there", "Install Cursio"),
            (3, "Update there", "Update Cursio"),
            (4, "Settings, Other computers", "Settings, Computers"),
            (4, "settings of Other computers", "Settings, Computers"),
        ]
    );
    assert!(stale_names("Install Cursio and Update Cursio in Settings, Computers, where the other computers are.\nOther computers, over ssh.", &RETIRED_NAMES).is_empty());
}

#[test]
fn no_page_names_a_button_of_a_computer_by_the_words_that_it_had() {
    let files = files_that_name_buttons();
    assert!(files.len() > 8, "{files:?}: the folders were read for too few files to say anything");
    let mut stale = Vec::new();
    for file in &files {
        for (line, old, now) in stale_names(&page(file), &RETIRED_NAMES) {
            stale.push(format!("{file}:{line} says `{old}`; it is `{now}` now"));
        }
    }
    assert!(stale.is_empty(), "A page that names a button, or the page of it, says the words that stand now: {stale:#?}");
}
