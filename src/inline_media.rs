//! Pictures that stand beside the words they belong to.
//!
//! A picture that is pasted, dropped or picked while the caret is in the words of a message is put THERE: the field holds one chip for it (an inline token whose id is
//! `attach:` and the picture's own file), and the chip's place in the words is where the picture was meant to be. The files that go along with the message stay what they were
//! (`ChatView::files`); whether a file is placed is read from the chips that the words hold, so a file whose chip was taken out of the words is simply a file of the row again, and
//! nothing is kept in two places that could part. This file is the plain part of that, with no window in it, so that the engine uses it too:
//!
//! - `said` turns the words with their chips into what is told to the agent: the chips become `[Attachment 1]`, `[Attachment 2]` ... in the order they stand in, and the files are put in
//!   that same order, the files that no chip names after them. That is the whole of what is stored and sent (the Thread's own record, a queue, a retry): words and an ordered list
//!   of files, with the number that joins them. Nothing about a picture is kept by its place on the screen.
//! - `pieces` reads such words back: where an agent takes text and pictures in the order they were sent (`dialect::interleaves`) the prompt is cut at the labels, and for every other
//!   agent the labels stay in the words and the files follow, in the order that the labels count.
//! - `back_to_draft` is the way back, for a message that is taken back to be changed.
//! - `in_order` counts the labels again for a message whose paragraphs changed places while its words were edited, so that each picture stays with the paragraph it stood in.
//! - `put_back` writes the labels again into the words of a message that an agent told from its record of it, where that agent keeps the order of the blocks: each picture goes back to the
//!   paragraph it stood in, and a picture whose place the record does not tell stays a file of the message.
//! - `Anchors` keeps where a picture that is still on its way is to go, through whatever is typed meanwhile.

use std::ops::Range;

#[cfg(test)]
mod same_name_tests;

/// What the id of the chip of a placed file begins with; the rest is the file's path, which is what names a file among the files of a message (two files with the same name are two paths).
pub const TAG: &str = "attach:";

/// What a chip stands for in the words of the field. It has no number: the number is the chip's place among the others (`said`), so that a chip put in front of another does not leave
/// the words with a number that is no longer true.
pub const CHIP_WORDS: &str = "[Attachment]";

/// The id of the chip of the file at `path`.
pub fn token_id(path: &str) -> String {
    format!("{TAG}{path}")
}

/// The path that a chip's id names, when it is the chip of a placed file.
pub fn path_of(id: &str) -> Option<&str> {
    id.strip_prefix(TAG).filter(|path| !path.is_empty())
}

/// The label of the `n`th file of a message (counted from 1), as the agent reads it in the words.
pub fn label(n: usize) -> String {
    format!("[Attachment {n}]")
}

/// A chip of the field as `said` reads it: the bytes of the words that it stands in, and the file it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub range: Range<usize>,
    pub path: String,
}

/// What a message says: the words (with a label where a picture stands), and the files in the order that the labels count. `placed` is how many of the files come first because the
/// words name them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    pub files: Vec<String>,
    pub placed: usize,
}

/// The words of a field and its files as they are said to the agent. A chip that names a file that is not among the files (it went when its chip stayed) is left out of the words, and a
/// file named twice is placed once, where it was first: a picture is never in two places.
pub fn said(text: &str, places: &[Place], files: &[String]) -> Said {
    let mut order: Vec<&Place> = places.iter().filter(|place| place.range.start <= place.range.end && place.range.end <= text.len()).collect();
    order.sort_by_key(|place| place.range.start);
    let mut out = String::with_capacity(text.len() + 16 * order.len());
    let mut placed: Vec<String> = Vec::new();
    let mut at = 0;
    for place in order {
        if place.range.start < at {
            // A chip over another is no chip: the words are what they are.
            continue;
        }
        out.push_str(&text[at..place.range.start]);
        at = place.range.end;
        if files.contains(&place.path) && !placed.contains(&place.path) {
            placed.push(place.path.clone());
            out.push_str(&label(placed.len()));
        }
    }
    out.push_str(&text[at..]);
    let count = placed.len();
    let rest: Vec<String> = files.iter().filter(|file| !placed.contains(file)).cloned().collect();
    let mut ordered = placed;
    ordered.extend(rest);
    Said { text: out, files: ordered, placed: count }
}

/// A part of a message that has labels: words, or the file that a label names (counted from 0, as the files are).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece<'a> {
    Words(&'a str),
    File(usize),
}

/// Where the labels are in `text` and which file each one counts: `[Attachment ` and a number and `]`. Whether they all make sense is the caller's to judge (`pieces`).
fn labels(text: &str) -> Vec<(Range<usize>, &str)> {
    const OPEN: &str = "[Attachment ";
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(rel) = text[from..].find(OPEN) {
        let start = from + rel;
        let digits = start + OPEN.len();
        let width = text[digits..].bytes().take_while(u8::is_ascii_digit).count();
        if width > 0 && text[digits + width..].starts_with(']') {
            let end = digits + width + 1;
            found.push((start..end, &text[digits..digits + width]));
            from = end;
        } else {
            from = digits;
        }
    }
    found
}

/// The labels of `text` that each name a file of the `files` that the message has, the numbers growing from the first to the last: none where any of them does not (a number that is no
/// file's, one that is said twice or goes back, a number with a nought in front), and none where there are no labels at all. A text with words that look like labels and are not one
/// is not guessed at: it stays words, and its files go along after them as files always did.
fn valid_labels(text: &str, files: usize) -> Option<Vec<(Range<usize>, usize)>> {
    let found = labels(text);
    if found.is_empty() {
        return None;
    }
    let mut last = 0;
    let mut out = Vec::with_capacity(found.len());
    for (range, digits) in found {
        if digits.starts_with('0') {
            return None;
        }
        let number: usize = digits.parse().ok()?;
        if number <= last || number > files {
            return None;
        }
        last = number;
        out.push((range, number - 1));
    }
    Some(out)
}

/// The words of a message cut where its labels are, with the file that each label names between the parts. None where the words have no labels that make sense for `files`
/// files, and then the message is told as it ever was: words, then files.
pub fn pieces(text: &str, files: usize) -> Option<Vec<Piece<'_>>> {
    let found = valid_labels(text, files)?;
    let mut out = Vec::with_capacity(found.len() * 2 + 1);
    let mut at = 0;
    for (range, file) in found {
        if range.start > at {
            out.push(Piece::Words(&text[at..range.start]));
        }
        out.push(Piece::File(file));
        at = range.end;
    }
    if at < text.len() {
        out.push(Piece::Words(&text[at..]));
    }
    Some(out)
}

/// Where each label is in `text` and the file that it names (counted from 0), in the order they stand in: the places that an agent that keeps the order of what it is sent is given the
/// pictures at. Empty where the words have no labels that make sense for `files` files.
pub fn spots(text: &str, files: usize) -> Vec<(Range<usize>, usize)> {
    valid_labels(text, files).unwrap_or_default()
}

/// What stands where a picture that was placed did not go (the agent takes none, or the file is gone or too large): the words do not say that it reached the agent.
pub const NOT_SENT: &str = "[Attachment was not sent]";

/// `text` told for an agent that is given the words whole and the files after them, where the files counted from 0 in `left` do not go (the agent takes no such file, or the file is gone or too
/// large): their labels say so (`NOT_SENT`), and the labels of the files that do go count them again, so that the label `n` is the `n`th file that reached the agent.
pub fn not_sent(text: &str, files: usize, left: &[usize]) -> String {
    let Some(found) = valid_labels(text, files) else { return text.to_string() };
    if !found.iter().any(|(_, file)| left.contains(file)) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut at = 0;
    for (range, file) in found {
        out.push_str(&text[at..range.start]);
        if left.contains(&file) {
            out.push_str(NOT_SENT);
        } else {
            // What goes counts the files before it that do not.
            let before = (0..file).filter(|earlier| left.contains(earlier)).count();
            out.push_str(&label(file + 1 - before));
        }
        at = range.end;
    }
    out.push_str(&text[at..]);
    out
}

/// The labels of `text` counted on from `by` files: the words of a message that comes after a message with `by` files in a message that holds both, where the files of
/// the one follow the files of the other (`joined.rs`). Words with no labels that make sense for `files` files are left as they are.
pub fn shifted(text: &str, files: usize, by: usize) -> String {
    let Some(found) = valid_labels(text, files) else { return text.to_string() };
    if by == 0 {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 4 * found.len());
    let mut at = 0;
    for (range, file) in found {
        out.push_str(&text[at..range.start]);
        out.push_str(&label(file + by + 1));
        at = range.end;
    }
    out.push_str(&text[at..]);
    out
}

/// `text` as it stands after the file counted from 0 as `file` was taken off a message that had `files` files: its label is taken out of the words, with one of the spaces that stood round it,
/// and the labels of the files after it count one less, so that every label still names the file it did. Words with no labels that make sense are left as they are.
pub fn without_label(text: &str, files: usize, file: usize) -> String {
    let Some(found) = valid_labels(text, files) else { return text.to_string() };
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (range, number) in found {
        out.push_str(&text[at..range.start]);
        at = range.end;
        if number == file {
            if out.ends_with(' ') && text[at..].starts_with(' ') {
                at += 1;
            }
        } else if number > file {
            out.push_str(&label(number));
        } else {
            out.push_str(&text[range]);
        }
    }
    out.push_str(&text[at..]);
    out
}

/// The labels of `text` when the paragraphs that hold them were moved about: there are at least two, each names a file of the message and is said once, and the numbers do not grow from the
/// first to the last (what a cut and a paste of two paragraphs leaves, in the box that edits a message). None for any other words: no labels, one label, labels that grow (they are as they
/// should be), a number that is no file's, one said twice, one with a nought in front. Those are not guessed at.
fn moved_labels(text: &str, files: usize) -> Option<Vec<(Range<usize>, usize)>> {
    let found = labels(text);
    if found.len() < 2 {
        return None;
    }
    let mut named: Vec<usize> = Vec::with_capacity(found.len());
    let (mut grows, mut last) = (true, 0usize);
    let mut out = Vec::with_capacity(found.len());
    for (range, digits) in found {
        if digits.starts_with('0') {
            return None;
        }
        let number: usize = digits.parse().ok()?;
        if number > files || named.contains(&number) {
            return None;
        }
        grows &= number > last;
        last = number;
        named.push(number);
        out.push((range, number - 1));
    }
    (!grows).then_some(out)
}

/// The words and the files of a message whose labels were moved about (`moved_labels`), said as the order they now stand in makes them: the labels count again from the first to the last, and
/// the files that they name come first in that order, the files that no label names after them as they were, which is what `said` makes of a field whose chips stand where these labels do. So a
/// picture stays with the paragraph that its label stands in when the paragraphs change places, and the number of each label is still the place of its file. None where there is nothing to put in order.
pub fn in_order(text: &str, files: &[String]) -> Option<Said> {
    let found = moved_labels(text, files.len())?;
    let mut out = String::with_capacity(text.len());
    let mut named: Vec<usize> = Vec::with_capacity(found.len());
    let mut at = 0;
    for (range, file) in found {
        out.push_str(&text[at..range.start]);
        named.push(file);
        out.push_str(&label(named.len()));
        at = range.end;
    }
    out.push_str(&text[at..]);
    let mut ordered: Vec<String> = named.iter().map(|file| files[*file].clone()).collect();
    ordered.extend(files.iter().enumerate().filter(|(file, _)| !named.contains(file)).map(|(_, path)| path.clone()));
    Some(Said { text: out, files: ordered, placed: named.len() })
}

/// Whether a piece of text that an agent tells of a message is what its adapter writes for a file that came along (the link `[@name](file:///path)`, the text of the file under its
/// address `<context ref="...">`, or the link and the text together), and so is no word of the person's: a picture that only such text follows has no words after it.
pub fn is_file_text(piece: &str) -> bool {
    let piece = piece.trim();
    let link = |part: &str| part.starts_with("[@") && part.contains("](") && part.ends_with(')') && !part.contains('\n');
    let context = |part: &str| part.starts_with("<context ref=\"") && part.ends_with("</context>");
    match piece.split_once('\n') {
        Some((head, rest)) if link(head) => context(rest.trim_start()),
        _ => link(piece) || context(piece),
    }
}

/// The words of a message that an agent which keeps the order of the blocks it was given (`dialect::interleaves_media`) told again from the record that it kept, with the label of each picture put
/// back where the picture stood among them. `stood` has the pictures in the order they came: how many bytes of `words` came before each and which of the message's `files` it is (from 0, in the order
/// the files came, the label counts from 1). `words_end` is how many bytes of `words` come before the last of the person's own words (`is_file_text` is none). `blocks` has each block of passages that was
/// sent from this computer (`cited::sent`) as it came: how many bytes of `words` and how many of the pictures came before it. The engine puts such a block right after the pictures that stand in the
/// words of its message, and the files that only came along after the block, so that a block is where a picture is told to have stood or to have come along.
///
/// A picture stood in the words where words come after it, or where a block comes after it with no word between. A picture that comes right after a block, before any word, came along and is a file
/// of the message, whatever words follow. A picture that comes last, with neither, may as well have been attached after the words as placed at their end, and it stays a file: where the record
/// does not tell, nothing is said. (Two messages that were sent as one request, the first with a file attached and no passages, cannot be told from one message with the picture in its words:
/// the blocks are the same, and the picture is put where the words of the second begin.) None where nothing is put back: the words hold labels of their own, no picture stood in them, or the places do
/// not go (one before the place of the picture before it, one inside a letter, a file that goes back, one that the message does not have).
pub fn put_back(words: &str, stood: &[(usize, usize)], words_end: usize, blocks: &[(usize, usize)], files: usize) -> Option<String> {
    if stood.is_empty() || !labels(words).is_empty() {
        return None;
    }
    let mut out = String::with_capacity(words.len() + 16 * stood.len());
    let (mut at, mut next, mut put) = (0, 0, 0);
    for (n, &(offset, file)) in stood.iter().enumerate() {
        let at_block = |came_before: bool| blocks.iter().any(|&(spot, pictures)| spot == offset && (pictures <= n) == came_before);
        if at_block(true) || (offset >= words_end && !at_block(false)) {
            continue;
        }
        if file < next || file >= files || offset < at || !words.is_char_boundary(offset) {
            return None;
        }
        out.push_str(&words[at..offset]);
        out.push_str(&label(file + 1));
        (at, next, put) = (offset, file + 1, put + 1);
    }
    if put == 0 {
        return None;
    }
    out.push_str(&words[at..]);
    Some(out)
}

/// A message taken back into the field: the words with a chip's words in the place of each label, and where the chips stand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Back {
    pub text: String,
    pub places: Vec<Place>,
}

/// The way back from `said`: a message that holds labels is written again with the chips that it had. Words with no labels that make sense come back as they are.
pub fn back_to_draft(text: &str, files: &[String]) -> Back {
    let Some(parts) = pieces(text, files.len()) else { return Back { text: text.to_string(), places: Vec::new() } };
    let mut out = String::with_capacity(text.len());
    let mut places = Vec::new();
    for part in parts {
        match part {
            Piece::Words(words) => out.push_str(words),
            Piece::File(file) => {
                let start = out.len();
                out.push_str(CHIP_WORDS);
                places.push(Place { range: start..out.len(), path: files[file].clone() });
            }
        }
    }
    Back { text: out, places }
}

/// Where a place that was named is, as the words were changed since: `replaced` of the old words (a range of bytes) is `now` bytes long in the new. A place before the change stays, one after
/// it moves by what the change added, and one inside what was taken out goes to where it was taken out.
fn moved(at: usize, replaced: &Range<usize>, now: usize) -> usize {
    if at <= replaced.start {
        at
    } else if at >= replaced.end {
        at - replaced.len() + now
    } else {
        replaced.start
    }
}

/// What one change did to a text, as far as two texts say: the part of the old that was replaced, and how long what replaced it is. The longest start and end that the two share are
/// left out, at the edges of whole letters. None where they are the same.
pub fn change_between(old: &str, new: &str) -> Option<(Range<usize>, usize)> {
    if old == new {
        return None;
    }
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let mut start = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    while start > 0 && !(old.is_char_boundary(start) && new.is_char_boundary(start)) {
        start -= 1;
    }
    let most = a.len().min(b.len()) - start;
    let mut end = a.iter().rev().zip(b.iter().rev()).take(most).take_while(|(x, y)| x == y).count();
    while end > 0 && !(old.is_char_boundary(a.len() - end) && new.is_char_boundary(b.len() - end)) {
        end -= 1;
    }
    Some((start..a.len() - end, b.len() - end - start))
}

/// What a change that rewrites some words (`old` become `new`) has to write when the chips that stand in them (`kept`, ranges of `old`) are not to be touched: only the words between the
/// chips, and of those only what differs, each as the range of `old` it replaces and what takes its place, from the start. A chip's words are found again in `new` by their number: the
/// n-th time they stand in `old` is the n-th time they stand in `new`, which holds while the change only writes marks, leads and links round words. None where they are not found again
/// in that order, or the pieces would not make `new`: the change is then written whole, as one piece, and the chips in it go to plain words.
pub fn pieces_around(old: &str, new: &str, kept: &[Range<usize>]) -> Option<Vec<(Range<usize>, String)>> {
    let mut found: Vec<Range<usize>> = Vec::with_capacity(kept.len());
    let (mut from, mut stood) = (0, 0);
    for chip in kept {
        let words = old.get(chip.clone()).filter(|words| !words.is_empty())?;
        let number = old.match_indices(words).take_while(|(at, _)| *at < chip.start).count();
        let (at, _) = new.match_indices(words).nth(number)?;
        if at < from || chip.start < stood {
            return None;
        }
        (from, stood) = (at + words.len(), chip.end);
        found.push(at..from);
    }
    let mut pieces = Vec::new();
    let (mut was, mut now) = (0, 0);
    let gaps = kept.iter().zip(&found).map(|(chip, at)| (chip.start, at.start, chip.end, at.end)).chain(std::iter::once((old.len(), new.len(), old.len(), new.len())));
    for (gap_end_old, gap_end_new, next_old, next_new) in gaps {
        let (before, after) = (&old[was..gap_end_old], &new[now..gap_end_new]);
        if let Some((replaced, len)) = change_between(before, after) {
            pieces.push((was + replaced.start..was + replaced.end, after[replaced.start..replaced.start + len].to_string()));
        }
        (was, now) = (next_old, next_new);
    }
    // A change is made of these and nothing else.
    let mut written = String::with_capacity(new.len());
    let mut at = 0;
    for (range, words) in &pieces {
        written.push_str(&old[at..range.start]);
        written.push_str(words);
        at = range.end;
    }
    written.push_str(&old[at..]);
    (written == new).then_some(pieces)
}

/// The nearest place at or before `at` where `text` may be cut or a chip may stand without tearing a letter (a family of emoji, a flag, a letter with its accents): never past the end.
pub fn snap(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while at > 0 && !crate::graphemes::is_edge(text, at) {
        at -= 1;
    }
    at
}

/// A place in the words that something that is still on its way is to go to: the picture that a slow admission (a picker that is open, a photo that is being made into a picture that
/// agents take) brings is put where the person's caret stood when it was asked for, whatever was typed or put there since.
#[derive(Clone, Debug, Default)]
pub struct Anchors {
    next: u64,
    held: Vec<Held>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    id: u64,
    at: usize,
}

impl Anchors {
    /// Whether nothing waits for a place.
    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// A place at byte `at` is held, and its name is returned. Names grow: of two places at one spot the one that was asked for first stays first.
    pub fn hold(&mut self, at: usize) -> u64 {
        self.next += 1;
        self.held.push(Held { id: self.next, at });
        self.next
    }

    /// The words were changed: `replaced` of the old became `now` bytes. A place at the start of the change stays in front of what was written there: the picture is where the caret was
    /// and not after what was typed since.
    pub fn changed(&mut self, replaced: Range<usize>, now: usize) {
        for held in &mut self.held {
            held.at = moved(held.at, &replaced, now);
        }
    }

    /// Where the place `id` is now, snapped to whole letters of `text`. None where there is no such place.
    pub fn place_of(&self, id: u64, text: &str) -> Option<usize> {
        self.held.iter().find(|held| held.id == id).map(|held| snap(text, held.at))
    }

    /// The place `id` was written to, `inserted` bytes at `at`, and is let go of. What is held at the same spot but was asked for later moves on by what was written, and what is held after
    /// it, so that two pictures that were asked for one after the other stand one after the other whichever is ready first.
    pub fn settle(&mut self, id: u64, at: usize, inserted: usize) {
        self.held.retain(|held| held.id != id);
        for other in &mut self.held {
            if other.at > at || (other.at == at && other.id > id) {
                other.at += inserted;
            }
        }
    }

    /// The place `id` is let go of, the admission it was for having failed or been given up.
    pub fn release(&mut self, id: u64) {
        self.held.retain(|held| held.id != id);
    }

    /// Every place is let go of: the words they were for are gone.
    pub fn clear(&mut self) {
        self.held.clear();
    }

    /// Where the place `id` is, for a test to read.
    #[cfg(test)]
    pub fn at(&self, id: u64) -> Option<usize> {
        self.held.iter().find(|held| held.id == id).map(|held| held.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(range: Range<usize>, path: &str) -> Place {
        Place { range, path: path.to_string() }
    }

    fn files(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn the_id_of_a_chip_names_the_path_and_nothing_else_does() {
        assert_eq!(path_of(&token_id("/tmp/a b.png")), Some("/tmp/a b.png"));
        assert_eq!(path_of("file:src/main.rs"), None, "a mention's chip is no placed file");
        assert_eq!(path_of("attach:"), None);
    }

    #[test]
    fn chips_become_numbered_labels_and_their_files_come_first() {
        let words = "first [Attachment] then\nmore [Attachment] end";
        let (one, two) = (words.find("[Att").unwrap(), words.rfind("[Att").unwrap());
        let said = said(words, &[place(one..one + 12, "/b.png"), place(two..two + 12, "/a.png")], &files(&["/a.png", "/doc.txt", "/b.png"]));
        assert_eq!(said.text, "first [Attachment 1] then\nmore [Attachment 2] end");
        assert_eq!(said.files, files(&["/b.png", "/a.png", "/doc.txt"]), "the file that stands first in the words is first, the rest keep their order");
        assert_eq!(said.placed, 2);
    }

    #[test]
    fn a_chip_for_a_file_that_is_gone_is_left_out_of_the_words_and_a_file_is_placed_once() {
        let words = "a [Attachment] b [Attachment] c [Attachment]";
        let at = |n: usize| words.match_indices("[Attachment]").nth(n).unwrap().0;
        let said = said(words, &[place(at(0)..at(0) + 12, "/x.png"), place(at(1)..at(1) + 12, "/gone.png"), place(at(2)..at(2) + 12, "/x.png")], &files(&["/x.png"]));
        assert_eq!(said.text, "a [Attachment 1] b  c ");
        assert_eq!(said.files, files(&["/x.png"]));
    }

    #[test]
    fn words_with_no_chips_are_what_they_were() {
        let said = said("hello", &[], &files(&["/a.png", "/b.png"]));
        assert_eq!(said, Said { text: "hello".into(), files: files(&["/a.png", "/b.png"]), placed: 0 });
    }

    #[test]
    fn labels_cut_the_words_into_parts_with_the_files_between_them() {
        let parts = pieces("look [Attachment 1] and then [Attachment 2]", 3).unwrap();
        assert_eq!(parts, [Piece::Words("look "), Piece::File(0), Piece::Words(" and then "), Piece::File(1)]);
        assert_eq!(pieces("[Attachment 2]\n\nx", 2).unwrap(), [Piece::File(1), Piece::Words("\n\nx")], "the numbers may skip: a file of the row is not named");
    }

    #[test]
    fn labels_that_make_no_sense_are_words_and_nothing_is_guessed() {
        assert_eq!(pieces("no labels here", 2), None);
        assert_eq!(pieces("[Attachment 3] but two files", 2), None, "a number that is no file's");
        assert_eq!(pieces("[Attachment 1] [Attachment 1]", 2), None, "a file is placed once");
        assert_eq!(pieces("[Attachment 2] [Attachment 1]", 2), None, "the numbers grow");
        assert_eq!(pieces("[Attachment 01]", 2), None);
        assert_eq!(pieces("[Attachment x] [Attachment 1", 2), None);
        assert_eq!(pieces("[Attachment 1] and a typed [Attachment 9]", 2), None, "one that is no file's spoils them all");
    }

    #[test]
    fn labels_of_files_that_did_not_go_say_so() {
        let text = "a [Attachment 1] b [Attachment 2] c";
        assert_eq!(not_sent(text, 2, &[1]), "a [Attachment 1] b [Attachment was not sent] c");
        assert_eq!(not_sent(text, 2, &[]), text);
        assert_eq!(not_sent("plain", 2, &[0]), "plain");
        // The label of a file that goes counts the files before it that do not, so that label 1 is the first file that reached the agent.
        assert_eq!(not_sent(text, 2, &[0]), "a [Attachment was not sent] b [Attachment 1] c");
    }

    #[test]
    fn a_file_that_is_taken_off_takes_its_label_and_the_labels_after_it_count_less() {
        let text = "a [Attachment 1] b [Attachment 2] c [Attachment 3] d";
        assert_eq!(without_label(text, 3, 1), "a [Attachment 1] b c [Attachment 2] d");
        assert_eq!(without_label(text, 3, 0), "a b [Attachment 1] c [Attachment 2] d");
        assert_eq!(without_label(text, 3, 2), "a [Attachment 1] b [Attachment 2] c d");
        assert_eq!(without_label("no labels", 3, 0), "no labels");
        assert_eq!(without_label("[Attachment 7]", 3, 0), "[Attachment 7]", "words that name a file that is not there are not touched");
    }

    #[test]
    fn a_message_that_follows_another_counts_its_files_on() {
        assert_eq!(shifted("x [Attachment 1] y [Attachment 2]", 2, 3), "x [Attachment 4] y [Attachment 5]");
        assert_eq!(shifted("x [Attachment 1]", 1, 0), "x [Attachment 1]");
        assert_eq!(shifted("x [Attachment 7]", 1, 3), "x [Attachment 7]", "words that name no file of the message are left alone");
    }

    #[test]
    fn a_message_comes_back_to_the_field_with_its_chips() {
        let back = back_to_draft("one [Attachment 2] two [Attachment 1]x", &files(&["/a.png", "/b.png"]));
        assert_eq!(back, Back { text: "one [Attachment 2] two [Attachment 1]x".into(), places: vec![] }, "the numbers go back: this is not a sequence, and is not guessed at");
        let back = back_to_draft("one [Attachment 1] two [Attachment 2]x", &files(&["/a.png", "/b.png", "/c.txt"]));
        assert_eq!(back.text, "one [Attachment] two [Attachment]x");
        assert_eq!(back.places, vec![place(4..16, "/a.png"), place(21..33, "/b.png")]);
        let again = said(&back.text, &back.places, &files(&["/a.png", "/b.png", "/c.txt"]));
        assert_eq!(again.text, "one [Attachment 1] two [Attachment 2]x");
        assert_eq!(again.files, files(&["/a.png", "/b.png", "/c.txt"]));
    }

    #[test]
    fn labels_that_were_moved_about_are_counted_again_in_the_order_they_stand_in_and_their_files_follow() {
        let (a, b, c) = ("/a.png", "/b.png", "/c.txt");
        // Two paragraphs changed places with their labels: the picture that stands first is the first one.
        let put = in_order("Wanted:\n\n[Attachment 2]\n\nNow:\n\n[Attachment 1]\n\nWhich?", &files(&[a, b, c])).unwrap();
        assert_eq!(put.text, "Wanted:\n\n[Attachment 1]\n\nNow:\n\n[Attachment 2]\n\nWhich?");
        assert_eq!(put.files, files(&[b, a, c]), "each file goes where its label went, and the file that no label names stays after them");
        assert_eq!(put.placed, 2);
        // A file that no label names stays after the ones that the words place, in the order it had among the others.
        let put = in_order("x [Attachment 3] y [Attachment 1]", &files(&[a, b, c])).unwrap();
        assert_eq!(put.text, "x [Attachment 1] y [Attachment 2]");
        assert_eq!(put.files, files(&[c, a, b]));
        // What is put in order is labels that grow, and there is nothing left to put in order.
        assert!(pieces(&put.text, put.files.len()).is_some());
        assert_eq!(in_order(&put.text, &put.files), None);
    }

    #[test]
    fn labels_that_were_not_moved_about_are_left_to_the_words_they_are() {
        let two = files(&["/a.png", "/b.png"]);
        for text in [
            "no labels",
            "one [Attachment 1] only",
            "grow [Attachment 1] [Attachment 2]",
            "gone [Attachment 2] [Attachment 3]",
            "twice [Attachment 2] [Attachment 2]",
            "nought [Attachment 2] [Attachment 01]",
            "unclosed [Attachment 2] [Attachment 1",
            "no file [Attachment 2] [Attachment 9]",
        ] {
            assert_eq!(in_order(text, &two), None, "{text}");
        }
    }

    #[test]
    fn a_picture_whose_paragraph_moved_goes_back_to_the_field_in_that_paragraph() {
        let put = in_order("Wanted:\n\n[Attachment 2]\n\nNow:\n\n[Attachment 1]", &files(&["/a.png", "/b.png", "/p.json"])).unwrap();
        let back = back_to_draft(&put.text, &put.files);
        assert_eq!(back.text, "Wanted:\n\n[Attachment]\n\nNow:\n\n[Attachment]");
        assert_eq!(back.places.iter().map(|place| place.path.as_str()).collect::<Vec<_>>(), ["/b.png", "/a.png"], "the picture of the first paragraph is the one that stood in it");
        // Said again from the field it is the same words and the same files.
        assert_eq!(said(&back.text, &back.places, &put.files), put);
    }

    #[test]
    fn words_told_again_get_a_label_at_each_picture_that_words_come_after() {
        // What the prompt of `Now:`, a picture, `Wanted:`, a picture and `Which?` tells again: the pieces of words run together, and each picture knows how much of them came before it.
        let told = "Now:\n\n\n\nWanted:\n\n\n\nWhich?";
        let put = put_back(told, &[(6, 0), (17, 1)], told.len(), &[], 2).unwrap();
        assert_eq!(put, "Now:\n\n[Attachment 1]\n\nWanted:\n\n[Attachment 2]\n\nWhich?");
        // The labels count the files as the words say them, so that said again they are the message that was sent.
        let back = back_to_draft(&put, &files(&["/a.png", "/b.png", "/p.json"]));
        assert_eq!(back.places.iter().map(|place| place.path.as_str()).collect::<Vec<_>>(), ["/a.png", "/b.png"]);
        // A picture before the first word and two pictures in one place keep the order they came in.
        assert_eq!(put_back("go", &[(0, 0), (0, 1)], 2, &[], 2).as_deref(), Some("[Attachment 1][Attachment 2]go"));
    }

    #[test]
    fn a_picture_that_comes_last_is_only_put_back_where_the_passages_that_came_after_it_say_it_stood() {
        let told = "Look at this: ";
        // No word after it and no passages: it may as well have been attached after the words. Nothing is said.
        assert_eq!(put_back(told, &[(14, 0)], 14, &[], 1), None);
        // The passages were sent after the pictures that stand in the words, so a picture right before them stood there.
        assert_eq!(put_back(told, &[(14, 0)], 14, &[(14, 1)], 1).as_deref(), Some("Look at this: [Attachment 1]"));
        // A picture right after the passages is one that came along.
        assert_eq!(put_back("Look", &[(4, 0), (4, 1)], 4, &[(4, 1)], 2).as_deref(), Some("Look[Attachment 1]"));
        // Words that follow only some of the pictures put back those.
        assert_eq!(put_back("a b", &[(1, 0), (3, 1)], 3, &[], 2).as_deref(), Some("a[Attachment 1] b"));
    }

    #[test]
    fn two_messages_that_were_told_as_one_have_each_picture_in_its_paragraph_by_the_number_of_its_file() {
        // `Now:`, a picture, its passages, `Wanted:`, a picture, its passages: the files are the pictures and the chips of the passages, in the order they came in.
        let told = "Now:\n\nWanted:\n\n";
        assert_eq!(put_back(told, &[(6, 0), (15, 2)], 15, &[(6, 1), (15, 2)], 4).as_deref(), Some("Now:\n\n[Attachment 1]Wanted:\n\n[Attachment 3]"));
        // A file that came along with the first message, right after its passages, is not put back though words follow it. The picture of the second message is.
        assert_eq!(put_back(told, &[(6, 0), (6, 2), (15, 3)], 15, &[(6, 1), (15, 3)], 5).as_deref(), Some("Now:\n\n[Attachment 1]Wanted:\n\n[Attachment 4]"));
        // Taken back to the field, each picture is the chip of its paragraph, and said again the passages follow the pictures, as `said` puts the files of any field.
        let put = put_back(told, &[(6, 0), (15, 2)], 15, &[(6, 1), (15, 2)], 4).unwrap();
        let all = files(&["/a.png", "/one.json", "/b.png", "/two.json"]);
        let back = back_to_draft(&put, &all);
        assert_eq!(back.places.iter().map(|place| place.path.as_str()).collect::<Vec<_>>(), ["/a.png", "/b.png"]);
        assert_eq!(said(&back.text, &back.places, &all[..]).files, files(&["/a.png", "/b.png", "/one.json", "/two.json"]));
    }

    #[test]
    fn nothing_is_put_back_where_the_words_or_the_places_do_not_say_where_it_was() {
        // Words that hold a label of their own are not guessed at, and no picture is no label.
        assert_eq!(put_back("see [Attachment 1] and go", &[(4, 0)], 25, &[], 1), None);
        assert_eq!(put_back("words", &[], 5, &[(5, 0)], 1), None);
        // A place that goes back, a file that goes back, a file that is not there, a place inside a letter.
        assert_eq!(put_back("one two", &[(4, 0), (2, 1)], 7, &[], 2), None);
        assert_eq!(put_back("one two", &[(2, 1), (3, 0)], 7, &[], 2), None);
        assert_eq!(put_back("one two", &[(2, 0)], 7, &[], 0), None);
        assert_eq!(put_back("a\u{e9}b", &[(2, 0)], 4, &[], 1), None);
        // A place that is past the words is no place.
        assert_eq!(put_back("one", &[(9, 0)], 12, &[], 1), None);
    }

    #[test]
    fn the_text_an_adapter_writes_for_a_file_that_came_along_is_no_word_of_the_person() {
        for piece in [
            "[@notes.txt](file:///work/notes.txt)",
            "\n<context ref=\"file:///work/notes.txt\">\nthe notes\n</context>",
            "[@notes.txt](file:///work/notes.txt)\n<context ref=\"file:///work/notes.txt\">\nthe notes\n</context>",
        ] {
            assert!(is_file_text(piece), "{piece}");
        }
        for piece in ["Which?", "", "  ", "see [@notes.txt](file:///work/notes.txt) now", "[Attachment 1]", "[notes.txt]", "<context>x</context>", "[@a](b)\nand words"] {
            assert!(!is_file_text(piece), "{piece}");
        }
    }

    #[test]
    fn the_change_between_two_texts_is_found_at_whole_letters() {
        assert_eq!(change_between("hello world", "hello brave world"), Some((6..6, 6)));
        assert_eq!(change_between("hello world", "hello"), Some((5..11, 0)));
        assert_eq!(change_between("same", "same"), None);
        // A letter that shares its first byte with another is changed whole.
        assert_eq!(change_between("a\u{e9}b", "a\u{e8}b"), Some((1..3, 2)));
        assert_eq!(change_between("", "abc"), Some((0..0, 3)));
    }

    #[test]
    fn a_place_is_snapped_to_whole_letters() {
        let family = "a\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}b";
        assert_eq!(snap(family, 5), 1, "inside a family of emoji the place is before it");
        assert_eq!(snap(family, family.len() - 1), family.len() - 1);
        assert_eq!(snap(family, 1000), family.len());
        assert_eq!(snap("e\u{301}x", 1), 0, "a letter and its accent are one");
    }

    #[test]
    fn a_place_stays_where_the_caret_was_through_what_is_typed() {
        let mut places = Anchors::default();
        let id = places.hold(10);
        places.changed(2..2, 3);
        assert_eq!(places.at(id), Some(13), "typed in front: the place moves on");
        places.changed(13..13, 4);
        assert_eq!(places.at(id), Some(13), "typed at the place: the picture is before it, where the caret was");
        places.changed(20..25, 0);
        assert_eq!(places.at(id), Some(13), "after it: nothing moves");
        places.changed(8..16, 1);
        assert_eq!(places.at(id), Some(8), "taken out with what stood round it: it is where the words were taken out");
    }

    #[test]
    fn two_pictures_that_were_asked_for_at_one_spot_stand_in_the_order_they_were_asked_for() {
        let text = "hello world";
        let text_now = "hello[Attachment] world";
        // The second to be asked for is ready first.
        let mut places = Anchors::default();
        let (first, second) = (places.hold(5), places.hold(5));
        assert_eq!(places.place_of(second, text), Some(5));
        places.settle(second, 5, 12);
        assert_eq!(places.place_of(first, text_now), Some(5), "the first is before the second, at the spot that it was asked for");
        // The first to be asked for is ready first.
        let mut places = Anchors::default();
        let (first, second) = (places.hold(5), places.hold(5));
        assert_eq!(places.place_of(first, text), Some(5));
        places.settle(first, 5, 12);
        assert_eq!(places.place_of(second, text_now), Some(17), "the second goes after what was written for the first");
    }

    #[test]
    fn a_place_after_the_one_that_was_written_moves_on_by_what_was_written() {
        let mut places = Anchors::default();
        let (early, late) = (places.hold(2), places.hold(9));
        places.settle(early, 2, 12);
        assert_eq!(places.at(late), Some(21));
        assert_eq!(places.at(early), None, "a place that was written is let go of");
    }

    #[test]
    fn a_place_that_is_given_up_leaves_the_others_alone() {
        let mut places = Anchors::default();
        let (a, b) = (places.hold(3), places.hold(7));
        places.release(a);
        assert_eq!(places.at(b), Some(7));
        assert_eq!(places.place_of(a, "abcdefghij"), None, "a place that was let go of is not asked for again");
        places.clear();
        assert!(places.is_empty());
    }

    #[test]
    fn a_place_inside_a_letter_is_asked_for_before_it() {
        let mut places = Anchors::default();
        let id = places.hold(5);
        assert_eq!(places.place_of(id, "a\u{1f1fa}\u{1f1f8}b"), Some(1), "a flag is two letters of one: the place is not between them");
    }

    /// The text that `pieces` make of `old`.
    fn written(old: &str, pieces: &[(Range<usize>, String)]) -> String {
        let (mut out, mut at) = (String::new(), 0);
        for (range, words) in pieces {
            out.push_str(&old[at..range.start]);
            out.push_str(words);
            at = range.end;
        }
        out.push_str(&old[at..]);
        out
    }

    #[test]
    fn a_mark_round_words_that_hold_a_chip_is_written_as_the_two_ends_and_leaves_the_chip_alone() {
        let old = "Look here,[Attachment] then there.";
        let chip = old.find("[Att").unwrap();
        let new = format!("*{old}*");
        let pieces = pieces_around(old, &new, &[chip..chip + CHIP_WORDS.len()]).unwrap();
        assert_eq!(pieces, [(0..0, "*".to_string()), (old.len()..old.len(), "*".to_string())], "a mark before and a mark after, and nothing over the chip");
        assert_eq!(written(old, &pieces), new);
    }

    #[test]
    fn a_mark_that_is_taken_off_and_a_lead_that_is_written_on_each_line_leave_every_chip_alone() {
        let old = "*a [Attachment] b*";
        let chip = old.find("[Att").unwrap();
        let pieces = pieces_around(old, "a [Attachment] b", &[chip..chip + 12]).unwrap();
        assert_eq!(pieces, [(0..1, String::new()), (old.len() - 1..old.len(), String::new())]);
        let old = "one [Attachment]\ntwo [Attachment]";
        let (first, second) = (old.find("[Att").unwrap(), old.rfind("[Att").unwrap());
        let new = "- one [Attachment]\n- two [Attachment]";
        let pieces = pieces_around(old, new, &[first..first + 12, second..second + 12]).unwrap();
        assert_eq!(pieces, [(0..0, "- ".to_string()), (17..17, "- ".to_string())], "a lead for each line, in the old words' places");
        assert_eq!(written(old, &pieces), new);
    }

    #[test]
    fn the_chip_is_found_again_by_its_number_when_the_same_words_were_typed_before_it() {
        // The first `[Attachment]` is typed, the second is the chip.
        let old = "a [Attachment] b [Attachment] c";
        let chip = old.rfind("[Att").unwrap();
        let new = "**a [Attachment] b [Attachment] c**";
        let pieces = pieces_around(old, new, &[chip..chip + 12]).unwrap();
        assert_eq!(written(old, &pieces), new);
        assert_eq!(pieces[0].0, 0..0, "the typed words are words: the mark goes in front of them, and the chip is the second of the two in the new words as it was in the old");
        assert!(pieces.iter().all(|(range, _)| range.end <= chip || range.start >= chip + 12), "no piece reaches into the chip");
    }

    #[test]
    fn words_with_letters_of_many_bytes_and_a_chip_that_cannot_be_found_again() {
        let old = "\u{e9} [Attachment] \u{fc}";
        let chip = old.find("[Att").unwrap();
        let new = "~~\u{e9} [Attachment] \u{fc}~~";
        let pieces = pieces_around(old, new, &[chip..chip + 12]).unwrap();
        assert_eq!(written(old, &pieces), new);
        assert!(pieces_around(old, "\u{e9}  \u{fc}", &[chip..chip + 12]).is_none(), "words that came out of the new text leave nothing to keep: the change is written whole");
        assert!(pieces_around(old, new, &[chip..chip + 12, chip..chip + 12]).is_none(), "two chips cannot stand in one place");
    }
}
