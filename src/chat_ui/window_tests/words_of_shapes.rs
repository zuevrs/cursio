//! The words of an answer in the window against the words that Copy and Find read (`chat_msgs::plain_of`), over the shapes of Markdown that models write and over answers made of them at random.
//! The window is read where a person reads it: a drag over the whole of the answer and what the bar over the selection holds (`answer_copy::selected_and_copied` has the way). Copy was
//! made to read nine shapes (`chat_msgs/shapes_tests.rs`); the rest were not looked at, and a shape that one of the two reads differently is a word that a person sees and cannot find, or
//! finds and cannot see. The two are compared as the words that are in them (their letters, one after the other, whatever bars, bullets, boxes and marks each puts about them): what
//! each adds to a text on purpose (the address that Copy writes after a link) is taken off before they are compared.
//! A failure says the seed, the shapes in the answer and the smallest answer that still fails, and the answer is a test of one line to write down.

use super::answer_copy::answered;
use super::*;
use crate::chat_msgs::copy_text;
use crate::testkit::mutate::Rng;

const WORDS: [&str; 12] = ["alpha", "beta", "gamma", "delta", "omega", "kiwi", "plum", "fern", "opal", "dune", "moss", "reef"];

/// The pieces of a line that a cell of a table, a heading, an item of a list and a quotation may hold: (what the shape is called, its Markdown). `{}` is a word of the vocabulary taken afresh each time.
const SIMPLE: &[(&str, &str)] = &[
    ("words", "{} {}"),
    ("bold", "**{}**"),
    ("emphasis", "*{}*"),
    ("emphasis with underscores", "_{}_"),
    ("strong with underscores", "__{}__"),
    ("strikethrough", "~~{}~~"),
    ("emphasis inside strong", "**{} *{}* {}**"),
    ("strong inside emphasis", "*{} **{}** {}*"),
    ("strong and emphasis", "***{}***"),
    ("strikethrough inside strong", "**{} ~~{}~~**"),
    ("emphasis inside strikethrough", "~~{} _{}_~~"),
    ("code", "`{}`"),
    ("code with a backtick", "`` {} ` {} ``"),
    ("link", "[{} {}](https://dest.test/p)"),
    ("link with a title", "[{}](https://dest.test/t \"the title\")"),
    ("link with marks", "[**{}** {}](https://dest.test/b)"),
    ("address in angle brackets", "<https://auto.test/a>"),
    ("bare address", "https://auto.test/bare"),
    ("entities", "{} &amp; {} &lt;{}&gt; &copy; &#35; &#x41;"),
    ("escapes", "\\*{}\\* and a\\_b"),
    ("formatting tags", "<b>{}</b> and <i>{}</i> and <u>{}</u> and <mark>{}</mark>"),
    ("look tags", "press <kbd>{}</kbd> in H<sub>2</sub>O and x<sup>{}</sup>"),
    ("comment", "{}<!-- hidden {} -->{}"),
    ("angle words", "Vec<String> and <your-key> and {}"),
    ("dollar signs", "costs $5 and $10 for {}"),
    ("line break tag", "{}<br>{}"),
];

/// The pieces that only a paragraph holds: a line that goes on, a note and a link that is told elsewhere. `{n}` is a number that was not used before.
const MORE: &[(&str, &str)] = &[
    ("reference link", "[{}][ref{n}]"),
    ("shortcut reference link", "[short{n}]"),
    ("footnote", "{}[^f{n}]"),
    ("soft line break", "{}\n{}"),
    ("hard break with spaces", "{}  \n{}"),
    ("hard break with a backslash", "{}\\\n{}"),
    ("line break tag at the end of a line", "{}<br>\n{}"),
];

struct Maker {
    rng: Rng,
    /// What the pieces so far ask to be told elsewhere (`[ref1]: https://dest.test/r`, `[^f2]: the note`): it stands before the last paragraph of the answer.
    defs: Vec<String>,
    count: usize,
    shapes: Vec<&'static str>,
}

impl Maker {
    fn new(seed: u64) -> Maker {
        Maker { rng: Rng::new(seed), defs: Vec::new(), count: 0, shapes: Vec::new() }
    }

    fn word(&mut self) -> &'static str {
        WORDS[self.rng.below(WORDS.len())]
    }

    /// `template` with each `{}` a word of the vocabulary and each `{n}` a number that was not used.
    fn fill(&mut self, template: &str) -> String {
        self.count += 1;
        let template = template.replace("{n}", &self.count.to_string());
        let mut out = String::new();
        let mut parts = template.split("{}").peekable();
        while let Some(part) = parts.next() {
            out.push_str(part);
            if parts.peek().is_some() {
                out.push_str(self.word());
            }
        }
        out
    }

    /// One piece of a line: of the simple ones where `simple`, and of all of them where not.
    fn piece(&mut self, simple: bool) -> String {
        let at = self.rng.below(if simple { SIMPLE.len() } else { SIMPLE.len() + MORE.len() });
        let (shape, template) = if at < SIMPLE.len() { SIMPLE[at] } else { MORE[at - SIMPLE.len()] };
        self.shapes.push(shape);
        let text = self.fill(template);
        let n = self.count;
        match shape {
            "reference link" => self.defs.push(format!("[ref{n}]: https://dest.test/r")),
            "shortcut reference link" => self.defs.push(format!("[short{n}]: https://dest.test/s")),
            "footnote" => {
                let word = self.word();
                self.defs.push(format!("[^f{n}]: the note {word}"));
            }
            _ => {}
        }
        text
    }

    fn line(&mut self, simple: bool) -> String {
        let pieces = 1 + self.rng.below(3);
        (0..pieces).map(|_| self.piece(simple)).collect::<Vec<_>>().join(" ")
    }

    fn cell(&mut self) -> String {
        self.piece(true)
    }

    fn shape(&mut self, shape: &'static str) {
        self.shapes.push(shape);
    }

    /// One block of an answer, that stands apart from the others by a blank line.
    fn block(&mut self) -> String {
        match self.rng.below(17) {
            0 | 1 => {
                self.shape("paragraph");
                let lines = 1 + self.rng.below(3);
                (0..lines).map(|_| self.line(false)).collect::<Vec<_>>().join("\n")
            }
            2 => {
                self.shape("heading");
                let level = "#".repeat(1 + self.rng.below(4));
                format!("{level} {}", self.line(true))
            }
            3 => {
                self.shape("heading shut with hashes");
                format!("## {} ##", self.line(true))
            }
            4 => {
                self.shape("heading underlined");
                let under = if self.rng.below(2) == 0 { "===" } else { "---" };
                format!("{}\n{under}", self.line(true))
            }
            5 | 6 => {
                self.shape("list");
                let marker = ["-", "*", "+"][self.rng.below(3)];
                let items = 2 + self.rng.below(3);
                let mut lines = Vec::new();
                for item in 0..items {
                    lines.push(format!("{marker} {}", self.line(true)));
                    if item == 0 && self.rng.below(2) == 0 {
                        self.shape("list inside a list");
                        lines.push(format!("  {marker} {}", self.line(true)));
                    }
                }
                lines.join("\n")
            }
            7 => {
                self.shape("numbered list");
                let shut = if self.rng.below(2) == 0 { "." } else { ")" };
                let items = 2 + self.rng.below(2);
                (1..=items).map(|n| format!("{n}{shut} {}", self.line(true))).collect::<Vec<_>>().join("\n")
            }
            8 => {
                self.shape("task list");
                let items = 2 + self.rng.below(2);
                (0..items).map(|n| format!("- [{}] {}", if n % 2 == 0 { " " } else { "x" }, self.line(true))).collect::<Vec<_>>().join("\n")
            }
            9 => {
                self.shape("quotation");
                let first = self.line(true);
                let second = self.line(true);
                if self.rng.below(2) == 0 {
                    format!("> {first}\n> {second}")
                } else {
                    self.shape("quotation inside a quotation");
                    format!("> {first}\n>\n> > {second}")
                }
            }
            // Code is drawn as lines that a drag does not take (`code_blocks.rs`: the block has a button of its own), so there are no words of it in the window to compare with Copy's: where the answers
            // would have a block of code they have a paragraph, made of the same draws, so that every other answer stays what the seed made it.
            10 => {
                self.shape("paragraph in the place of fenced code");
                let (one, two, three) = (self.word(), self.word(), self.word());
                let _ = self.rng.below(3);
                format!("{one} {two}\n{three}")
            }
            11 => {
                self.shape("paragraph in the place of indented code");
                let (one, two, three) = (self.word(), self.word(), self.word());
                format!("{one} {two}\n{three}")
            }
            12 | 13 => {
                self.shape("table");
                let (head_a, head_b) = (self.word(), self.word());
                let rows: Vec<(String, String)> = (0..2 + self.rng.below(2)).map(|_| (self.cell(), self.cell())).collect();
                if self.rng.below(3) == 0 {
                    self.shape("table with no bars at its ends");
                    let mut lines = vec![format!("{head_a} | {head_b}"), "---|---".to_string()];
                    lines.extend(rows.iter().map(|(a, b)| format!("{a} | {b}")));
                    lines.join("\n")
                } else {
                    let mut lines = vec![format!("| {head_a} | {head_b} |"), "|---|:---:|".to_string()];
                    lines.extend(rows.iter().map(|(a, b)| format!("| {a} | {b} |")));
                    lines.join("\n")
                }
            }
            14 => {
                self.shape("html block");
                let (one, two, three) = (self.word(), self.word(), self.word());
                match self.rng.below(3) {
                    // A fold is drawn with its summary as a bar that a drag does not take, so it stands as a paragraph here as code does.
                    0 => format!("{one}\n\n{two} {three}"),
                    1 => format!("<div>{one}</div>"),
                    _ => format!("<!-- hidden {one} -->"),
                }
            }
            15 => {
                self.shape("rule");
                ["---", "***", "___"][self.rng.below(3)].to_string()
            }
            _ => {
                self.shape("paragraph");
                self.line(false)
            }
        }
    }
}

/// An answer of the blocks, with what they ask to be told after them, between a first and a last paragraph that have no mark in them (the drag that selects all of it begins in the first and ends
/// in the last).
fn assemble(lead: &str, blocks: &[String], defs: &[String], tail: &str) -> String {
    let mut parts = vec![format!("Start {lead}.")];
    parts.extend(blocks.iter().cloned());
    parts.extend(defs.iter().cloned());
    parts.push(format!("End {tail}."));
    parts.join("\n\n")
}

/// What a drag over the whole of the answer holds in the window, the words that the bar over the selection has. None where the drag held nothing.
fn window_words(cx: &mut TestAppContext, markdown: &str) -> Option<String> {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, answered(markdown));
    cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(2400.0)));
            window.bounds_changed(cx);
            let row = frames_of(window, cx).get("chat-said-1").copied();
            if let Some(row) = row {
                window.drag(gpui_kit::point(px(row.0 + 1.0), px(row.1 + 2.0)), gpui_kit::point(px(row.0 + row.2 - 2.0), px(row.1 + row.3 - 2.0)), cx);
            }
            row
        })
        .ok()??;
    let held = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            view.read(cx).picked.as_ref().map(|picked| picked.text.to_string())
        })
        .ok()
        .flatten();
    let _ = cx.update_window(handle, |_, window, _| window.remove_window());
    held
}

/// The letters of a text as the words that they make, in order and in lower case: what two readings of one answer must agree on whatever each puts about the words.
pub(super) fn letters(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphabetic()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

/// What Copy writes on purpose and the window draws in another way: the address after the words of a link (`plain_of`; the window shows the words and keeps the address under them), and the box of an item
/// of a task list (`[ ]`, `[x]`; the window draws a box that has no letter in it).
pub(super) fn without_extras(copy: &str) -> String {
    const OPEN: &str = " (https://dest.test/";
    let mut out = String::new();
    let mut rest = copy;
    while let Some(at) = rest.find(OPEN) {
        out.push_str(&rest[..at]);
        let after = &rest[at + OPEN.len()..];
        rest = after.find(')').map_or("", |close| &after[close + 1..]);
    }
    out.push_str(rest);
    out.replace("[ ] ", "").replace("[x] ", "")
}

/// Why the window and Copy do not read `markdown` as the same words, or None where they do (and Find, which reads what Copy reads, finds the words of the window).
fn disagreement(cx: &mut TestAppContext, markdown: &str) -> Option<String> {
    let held = window_words(cx, markdown);
    let item = Item::Said(markdown.to_string());
    let copy = copy_text(&item).unwrap_or_default();
    let Some(held) = held else {
        return Some(format!("the drag over the answer held no words\n  copy:   {copy:?}"));
    };
    let (shown, written) = (letters(&held), letters(&without_extras(&copy)));
    if shown != written {
        let at = shown.iter().zip(&written).position(|(a, b)| a != b).unwrap_or(shown.len().min(written.len()));
        return Some(format!(
            "the window and Copy read different words, first apart at word {at} (window {:?}, copy {:?})\n  window: {held:?}\n  copy:   {copy:?}",
            shown.get(at),
            written.get(at)
        ));
    }
    let mut asked: Vec<&String> = shown.iter().collect();
    asked.sort();
    asked.dedup();
    for word in asked.into_iter().take(8) {
        if crate::chat_ui::find::matches(std::slice::from_ref(&item), word).is_empty() {
            return Some(format!("Find does not find {word:?}, which the window shows\n  window: {held:?}"));
        }
    }
    None
}

/// The answer cut down to the fewest blocks that still make the two disagree: each block is left out in turn, and an answer that still fails is the one that is cut again.
fn smallest(cx: &mut TestAppContext, lead: &str, mut blocks: Vec<String>, defs: &[String], tail: &str) -> (String, String) {
    let mut why = disagreement(cx, &assemble(lead, &blocks, defs, tail)).unwrap_or_default();
    let mut at = 0;
    while at < blocks.len() {
        let mut fewer = blocks.clone();
        fewer.remove(at);
        match disagreement(cx, &assemble(lead, &fewer, defs, tail)) {
            Some(still) => {
                blocks = fewer;
                why = still;
            }
            None => at += 1,
        }
    }
    (assemble(lead, &blocks, defs, tail), why)
}

/// Every shape once, in a paragraph or a cell or an item of a list that the shape may stand in, between the two paragraphs that the drag holds.
#[gpui_kit::test]
fn the_window_and_copy_read_each_shape_of_markdown_as_the_same_words(cx: &mut TestAppContext) {
    let mut seen = Vec::new();
    for (ix, (shape, template)) in SIMPLE.iter().chain(MORE.iter()).enumerate() {
        let mut maker = Maker::new(0x5ee0 + ix as u64);
        let piece = maker.fill(template);
        let n = maker.count;
        let mut defs = Vec::new();
        match *shape {
            "reference link" => defs.push(format!("[ref{n}]: https://dest.test/r")),
            "shortcut reference link" => defs.push(format!("[short{n}]: https://dest.test/s")),
            "footnote" => defs.push(format!("[^f{n}]: the note {}", maker.word())),
            _ => {}
        }
        let simple = SIMPLE.iter().any(|(name, _)| name == shape);
        // The shape in the places that it may stand in: a paragraph, and where it is simple an item of a list, a quotation and a cell of a table.
        let mut places = vec![("paragraph", piece.clone())];
        if simple {
            places.push(("list item", format!("- {piece}\n- {piece}")));
            places.push(("quotation", format!("> {piece}")));
            places.push(("table cell", format!("| a | b |\n|---|---|\n| {piece} | {piece} |")));
            places.push(("heading", format!("## {piece}")));
        }
        for (place, block) in places {
            let markdown = assemble("alpha", &[block], &defs, "omega");
            if let Some(why) = disagreement(cx, &markdown) {
                seen.push(format!("{shape} in a {place}: {why}\n  written: {markdown:?}"));
            }
        }
    }
    assert!(seen.is_empty(), "{} of the shapes are not read as the same words:\n{}", seen.len(), seen.join("\n"));
}

/// Answers of a few blocks made at random by seeds that are said, each cut down to what still fails when it does.
#[gpui_kit::test]
fn the_window_and_copy_read_answers_made_at_random_of_those_shapes_as_the_same_words(cx: &mut TestAppContext) {
    let mut seen = Vec::new();
    for seed in [0x5eed_0001_u64, 0x5eed_0002, 0x5eed_0003] {
        for sample in 0..12 {
            let mut maker = Maker::new(seed.wrapping_mul(1000).wrapping_add(sample));
            let (lead, tail) = (maker.word(), maker.word());
            let blocks: Vec<String> = (0..2 + maker.rng.below(4)).map(|_| maker.block()).collect();
            let defs = maker.defs.clone();
            // The window reads a link that a reference names only where its definition is in the same run of text as the link: a list or a table between the two leaves `[word][ref]` as it was written.
            // The shape has its own test above, where it stands with nothing between the link and its definition.
            if maker.shapes.contains(&"reference link") {
                continue;
            }
            let markdown = assemble(lead, &blocks, &defs, tail);
            if disagreement(cx, &markdown).is_some() {
                let (smallest, why) = smallest(cx, lead, blocks, &defs, tail);
                maker.shapes.sort();
                maker.shapes.dedup();
                seen.push(format!("seed {seed:#x} sample {sample} (shapes: {}): {why}\n  smallest: {smallest:?}", maker.shapes.join(", ")));
            }
        }
    }
    assert!(seen.is_empty(), "{} of the answers are not read as the same words:\n{}", seen.len(), seen.join("\n"));
}
