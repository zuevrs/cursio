//! The plan of an agent read as steps: the numbered or bulleted lines of its markdown, each with the lines that explain it, the heading
//! that stood over them and what was said after them. The card that asks to approve the plan draws these as rows on a rail with a count
//! in its head (`plan_body::steps_block`); a plan that is not read as steps is drawn as it always was, as words in a well.
//!
//! The reading is forgiving about how a list is written (`1.` or `1)` or `-` or `*`, an empty line between two steps, a step that goes
//! on in the next line, a list under a step) and strict about everything else: it must account for EVERY line of the plan, so that a
//! plan with a fence, a table, a quote, a second heading or a paragraph that is no part of a list is not made into rows that would hide it.
//! Pure: text in, rows out.

/// The most steps a plan is drawn as: the number in the tile of a step is two digits at the most. A longer list is a document.
pub(super) const MOST_STEPS: usize = 99;

/// One step of the plan and the lines that explain it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Step {
    /// What the step says, as markdown on one line (`Read `src/parse.rs``).
    pub(crate) text: String,
    /// The lines under it, in the order they were written: a list inside the step, or words that go on, each as one line of markdown.
    pub(crate) notes: Vec<String>,
}

/// A plan that was read as steps.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Steps {
    /// The one line that stood over the list: a heading or a sentence that leads to it.
    pub(crate) title: Option<String>,
    pub(crate) steps: Vec<Step>,
    /// What stood after the last step apart from the list: a list of another kind, or words (`- keep the output stable`).
    pub(crate) after: Vec<String>,
}

/// How far in a line must stand, in columns, past the step above to be under it and not a step of its own: two (a tab is four), the least that anybody who writes
/// markdown puts a list inside a list by.
const NEST: usize = 2;

/// What one line of the plan is, for the reading.
#[derive(Debug, PartialEq, Eq)]
enum Line<'a> {
    Blank,
    /// A heading (`# Plan`) and its words.
    Heading(&'a str),
    /// An item of a list: how far in it stands, whether it is numbered, its mark as it was written (`3.`; empty for a bullet) and its words.
    Item { indent: usize, numbered: bool, mark: &'a str, text: &'a str },
    /// Words that are no part of a list.
    Words(&'a str),
    /// A fence, a quote, a table, a rule or a tag: none of these is read here, so a plan that has one is not read either.
    Other,
}

/// What a line of the plan is.
fn classify(raw: &str) -> Line<'_> {
    let (mut indent, mut rest) = (0, raw);
    while let Some(c) = rest.chars().next().filter(|c| matches!(c, ' ' | '\t')) {
        indent += if c == '\t' { 4 } else { 1 };
        rest = &rest[1..];
    }
    let rest = rest.trim_end();
    let Some(first) = rest.chars().next() else { return Line::Blank };
    if matches!(first, '>' | '|' | '<') || rest.starts_with("```") || rest.starts_with("~~~") || is_rule(rest) {
        return Line::Other;
    }
    if first == '#' {
        let hashes = rest.chars().take_while(|&c| c == '#').count();
        let text = rest[hashes..].trim();
        let is_heading = hashes <= 6 && rest[hashes..].starts_with([' ', '\t']) && !text.is_empty();
        return if is_heading { Line::Heading(text) } else { Line::Words(rest) };
    }
    if let Some(text) = bullet(rest, first) {
        return Line::Item { indent, numbered: false, mark: "", text };
    }
    if let Some((mark, text)) = number(rest) {
        return Line::Item { indent, numbered: true, mark, text };
    }
    Line::Words(rest)
}

/// A line of three marks or more of one kind (`---`, `***`, `___`, `===`, or the same with spaces between): a rule or the underline of a title.
fn is_rule(rest: &str) -> bool {
    let marks: Vec<char> = rest.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3 && matches!(marks[0], '-' | '*' | '_' | '=') && marks.iter().all(|&c| c == marks[0])
}

/// The words of a bullet (`- `, `* `, `+ ` or a dot), the box of a list of boxes taken off, or `None` where the line is no bullet: a mark with no space after it
/// (`**bold**`, `-5 degrees`) or with nothing after it is words.
fn bullet(rest: &str, first: char) -> Option<&str> {
    if !matches!(first, '-' | '*' | '+' | '\u{2022}') {
        return None;
    }
    let after = &rest[first.len_utf8()..];
    if !after.starts_with([' ', '\t']) {
        return None;
    }
    let text = after.trim();
    let text = ["[ ]", "[x]", "[X]"].into_iter().find_map(|boxed| text.strip_prefix(boxed).filter(|left| left.starts_with(char::is_whitespace))).map_or(text, str::trim_start);
    (!text.is_empty()).then_some(text)
}

/// The mark (`3.`, `3)`) and the words of a numbered item, or `None` where the line is no such item (`1.5 million`, `1.` and nothing after it).
fn number(rest: &str) -> Option<(&str, &str)> {
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || digits > 9 || !matches!(rest[digits..].chars().next(), Some('.' | ')')) {
        return None;
    }
    let after = &rest[digits + 1..];
    if !after.starts_with([' ', '\t']) {
        return None;
    }
    let text = after.trim();
    (!text.is_empty()).then(|| (&rest[..=digits], text))
}

/// A line of a list that is no step, as one line of a note: a bullet's mark is dropped, a number is kept (the number says an order).
fn note_of(numbered: bool, mark: &str, text: &str) -> String {
    if numbered { format!("{mark} {text}") } else { text.to_string() }
}

/// A line of a step as the words of one paragraph of markdown. A line that would read as more than words (a heading, an item of a list, a quote, a fence, a rule or
/// a tag: the writer's own, after the mark of the list it stood in was taken off) has its first mark escaped, so that a step is never made a heading, a list or a quote
/// by what it says; words stay as they are, with their `**bold**` and `code`.
pub(crate) fn plain(line: &str) -> String {
    let line = line.trim();
    match classify(line) {
        Line::Words(_) | Line::Blank => line.to_string(),
        // An ordered item is one by the point or the bracket after its number.
        Line::Item { numbered: true, mark, .. } => format!("{}\\{}", &mark[..mark.len() - 1], &line[mark.len() - 1..]),
        _ if line.starts_with(|c: char| c.is_ascii_punctuation()) => format!("\\{line}"),
        _ => line.to_string(),
    }
}

/// The plan as steps, or `None` where it is not a list of steps (prose, sections, a fence, a table: the card sets those as words).
///
/// One line may lead to the list (a heading or a sentence: the title). The list is the first item and every item as far in as it, of its kind; what is further
/// in, at any depth, is a note of the step above, and so is a line of words that goes on from it. Words that stand apart after the last step, and a list
/// of the other kind, are said of the plan. Everything else (a second heading, a second line before the list, a fence, a quote, a table, a rule, a
/// list of more than `MOST_STEPS`) leaves the plan to the well, so that rows never hide a line.
pub(crate) fn read(plan: &str) -> Option<Steps> {
    let mut found = Steps::default();
    // The kind of the list that the steps are (numbered or not) and how far in it stands, once it has begun.
    let mut list: Option<(bool, usize)> = None;
    // Words that stood apart after a step: a word on it where another step follows, said of the plan where none does.
    let mut apart: Vec<String> = Vec::new();
    // A list of the other kind has begun: from there on everything is said of the plan.
    let mut closed = false;
    let mut gap = false;
    for raw in plan.lines() {
        let line = classify(raw);
        let after_gap = std::mem::take(&mut gap);
        let Some((numbered, top)) = list else {
            match line {
                Line::Blank => gap = true,
                Line::Heading(text) | Line::Words(text) => {
                    if found.title.replace(text.to_string()).is_some() {
                        return None;
                    }
                }
                Line::Item { indent, numbered, text, .. } => {
                    list = Some((numbered, indent));
                    found.steps.push(Step { text: text.to_string(), notes: Vec::new() });
                }
                Line::Other => return None,
            }
            continue;
        };
        match line {
            Line::Blank => gap = true,
            Line::Other | Line::Heading(_) => return None,
            Line::Words(text) if closed => found.after.push(text.to_string()),
            Line::Words(text) if after_gap || !apart.is_empty() => apart.push(text.to_string()),
            Line::Words(text) => found.steps.last_mut()?.notes.push(text.to_string()),
            Line::Item { indent, numbered: is_numbered, mark, text } => {
                let note = note_of(is_numbered, mark, text);
                if closed {
                    found.after.push(note);
                } else if indent >= top + NEST {
                    let last = found.steps.last_mut()?;
                    last.notes.append(&mut apart);
                    last.notes.push(note);
                } else if is_numbered == numbered {
                    found.steps.last_mut()?.notes.append(&mut apart);
                    found.steps.push(Step { text: text.to_string(), notes: Vec::new() });
                } else {
                    closed = true;
                    found.after.append(&mut apart);
                    found.after.push(note);
                }
            }
        }
    }
    found.after.append(&mut apart);
    (1..=MOST_STEPS).contains(&found.steps.len()).then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(steps: &Steps) -> Vec<&str> {
        steps.steps.iter().map(|step| step.text.as_str()).collect()
    }

    fn notes(steps: &Steps) -> Vec<Vec<&str>> {
        steps.steps.iter().map(|step| step.notes.iter().map(String::as_str).collect()).collect()
    }

    #[test]
    fn three_steps_with_notes_under_them_are_three_steps_and_their_notes() {
        let plan = "1. Read the parser\n   - it lives in `src/parse.rs`\n   - note the entry point\n2. Split it in two\n   keep the public name\n3. Run the tests";
        let steps = read(plan).expect("a numbered list is steps");
        assert_eq!(texts(&steps), ["Read the parser", "Split it in two", "Run the tests"]);
        assert_eq!(notes(&steps), [vec!["it lives in `src/parse.rs`", "note the entry point"], vec!["keep the public name"], vec![]]);
        assert_eq!((steps.title, steps.after), (None, Vec::<String>::new()));
    }

    #[test]
    fn seven_steps_are_seven_in_the_order_they_were_written() {
        let plan = (1..=7).map(|n| format!("{n}. Step number {n}")).collect::<Vec<_>>().join("\n");
        let steps = read(&plan).expect("seven numbered lines");
        assert_eq!(steps.steps.len(), 7);
        assert_eq!(steps.steps[6].text, "Step number 7");
        assert!(steps.steps.iter().all(|step| step.notes.is_empty()));
    }

    #[test]
    fn a_plan_that_is_prose_is_not_steps() {
        assert_eq!(read("I will look at the parser and then change it."), None);
        assert_eq!(read("I will look at the parser.\nThen I will change it.\n\nAnd run the tests."), None);
        assert_eq!(read(""), None);
        assert_eq!(read("  \n\n \t\n"), None);
        // A heading with words under it and no list is no steps either.
        assert_eq!(read("# Plan\n\nChange the parser and run the tests."), None);
    }

    #[test]
    fn a_list_inside_a_step_is_the_notes_of_that_step_however_deep_it_goes() {
        let plan = "1. Read the parser\n   - src/parse.rs\n     - the entry point `parse`\n   - tests/parse.rs\n2. Change it\n    1. first the types\n    2. then the calls";
        let steps = read(plan).expect("nested bullets under numbered steps");
        assert_eq!(texts(&steps), ["Read the parser", "Change it"]);
        assert_eq!(notes(&steps), [vec!["src/parse.rs", "the entry point `parse`", "tests/parse.rs"], vec!["1. first the types", "2. then the calls"]]);
    }

    #[test]
    fn an_empty_line_between_steps_changes_nothing() {
        let spread = read("1. One\n\n2. Two\n\n\n3. Three\n").expect("steps with empty lines between");
        let tight = read("1. One\n2. Two\n3. Three").expect("steps with none");
        assert_eq!(spread, tight);
        assert_eq!(texts(&spread), ["One", "Two", "Three"]);
    }

    #[test]
    fn a_heading_over_the_steps_is_their_title_and_a_list_of_bullets_after_them_is_said_after() {
        // The plan that Claude Code's stand-in makes at nine lines.
        let plan = "# Plan: count the words\n\n1. Read `src/main.rs` and find where the arguments are read\n2. Count each word in a `HashMap`\n3. Print the number of distinct words\n\n- add a test for an empty list\n- keep the output stable\n- no new dependency\n";
        let steps = read(plan).expect("a heading, three steps and three bullets");
        assert_eq!(steps.title.as_deref(), Some("Plan: count the words"));
        assert_eq!(texts(&steps), ["Read `src/main.rs` and find where the arguments are read", "Count each word in a `HashMap`", "Print the number of distinct words"]);
        assert!(steps.steps.iter().all(|step| step.notes.is_empty()), "the bullets are not notes of the third step: they stand apart");
        assert_eq!(steps.after, ["add a test for an empty list", "keep the output stable", "no new dependency"]);
    }

    #[test]
    fn the_plan_of_the_tests_of_the_card_is_a_title_and_two_steps() {
        let steps = read("# Tidy the parser\n\n1. Read `src/parse.rs`\n2. Split `parse` in two").expect("title and steps");
        assert_eq!(steps.title.as_deref(), Some("Tidy the parser"));
        assert_eq!(texts(&steps), ["Read `src/parse.rs`", "Split `parse` in two"]);
    }

    #[test]
    fn the_plan_codex_says_is_three_steps_with_no_title() {
        let steps = read("1. Open a terminal in the current folder.\n2. Run `printf 'ok\\n' > plan.txt`.\n3. Verify `plan.txt` contains `ok`.\n").expect("a bare numbered list");
        assert_eq!(steps.steps.len(), 3);
        assert_eq!(steps.title, None);
        assert_eq!(steps.steps[1].text, "Run `printf 'ok\\n' > plan.txt`.");
    }

    #[test]
    fn a_plan_with_sections_a_fence_a_table_or_a_quote_is_left_to_the_well() {
        // The long plan of the stand-in: a heading for each step, with bullets under it.
        assert_eq!(read("# Plan: move the parser\n\n## Step 1: Find what it uses\n\n- read the files\n- list what they use\n\n## Step 2: Cut it out\n\n- change one thing at a time\n"), None);
        // The plan of the engine's own tests: sections and a fence.
        assert_eq!(read("# Tidy the parser\n\n## Steps\n\n1. Read `src/parse.rs`\n2. Split `parse` in two\n\n```rust\nfn parse() {}\n```\n\n- keep the tests green\n"), None);
        // A fence, a table and a quote inside or after a list: each hides something that rows would not show.
        assert_eq!(read("1. Run\n```\ncargo test\n```\n2. Done"), None);
        assert_eq!(read("1. One\n2. Two\n\n| a | b |\n| - | - |\n| 1 | 2 |"), None);
        assert_eq!(read("1. One\n> a quote\n2. Two"), None);
        assert_eq!(read("1. One\n\n---\n\n2. Two"), None);
    }

    #[test]
    fn the_marks_of_a_list_are_forgiven() {
        let steps = read("- one\n* two\n+ three\n\u{2022} four").expect("four bullets are four steps");
        assert_eq!(texts(&steps), ["one", "two", "three", "four"]);
        let steps = read("1) one\n2) two").expect("a bracket after the number");
        assert_eq!(texts(&steps), ["one", "two"]);
        let steps = read("- [ ] one\n- [x] two\n- [X] three").expect("a list of boxes");
        assert_eq!(texts(&steps), ["one", "two", "three"]);
        // The numbers are the writer's: the rows are numbered by their order.
        let steps = read("3. one\n7. two").expect("any numbers");
        assert_eq!(texts(&steps), ["one", "two"]);
        // An indented list is the same list.
        let steps = read("  1. one\n  2. two").expect("a list that stands in");
        assert_eq!(texts(&steps), ["one", "two"]);
        // A line that begins with a mark that is no list's (bold, a hash tag, a minus sign) is words.
        assert_eq!(read("**Do it now**\n#nofilter\n-5 degrees"), None);
    }

    #[test]
    fn words_after_a_step_belong_to_it_when_they_go_on_and_to_the_plan_when_they_stand_apart() {
        // No empty line: the line goes on from the step above. With an empty line and a step after it: a word on the step above.
        let steps = read("1. One\ncontinues here\n\nA word on one.\n\n2. Two").expect("steps with words between");
        assert_eq!(texts(&steps), ["One", "Two"]);
        assert_eq!(notes(&steps), [vec!["continues here", "A word on one."], vec![]]);
        // With an empty line and nothing after it: said of the plan.
        let steps = read("1. One\n2. Two\n\nTell me if this is wrong.").expect("steps and a closing line");
        assert_eq!(steps.after, ["Tell me if this is wrong."]);
        assert!(steps.steps.iter().all(|step| step.notes.is_empty()));
    }

    #[test]
    fn a_list_of_a_hundred_steps_is_a_document_and_ninety_nine_are_steps() {
        let many = |count: usize| (1..=count).map(|n| format!("{n}. s")).collect::<Vec<_>>().join("\n");
        assert_eq!(read(&many(MOST_STEPS)).map(|steps| steps.steps.len()), Some(MOST_STEPS));
        assert_eq!(read(&many(MOST_STEPS + 1)), None);
    }

    #[test]
    fn one_line_of_a_sentence_over_the_list_is_its_title_and_two_are_not_a_list() {
        let steps = read("Here is what I will do:\n1. Look\n2. Change").expect("a sentence that leads to the list");
        assert_eq!(steps.title.as_deref(), Some("Here is what I will do:"));
        assert_eq!(read("I have read it.\nHere is what I will do:\n1. Look\n2. Change"), None);
        assert_eq!(read("# One\n# Two\n1. Look"), None);
    }

    #[test]
    fn a_line_that_a_step_says_is_words_and_never_a_mark_of_markdown() {
        assert_eq!(plain("  plain words "), "plain words");
        assert_eq!(plain("# not a heading"), "\\# not a heading");
        assert_eq!(plain("- not a list"), "\\- not a list");
        assert_eq!(plain("> not a quote"), "\\> not a quote");
        assert_eq!(plain("12. not a list"), "12\\. not a list");
        assert_eq!(plain("2) not either"), "2\\) not either");
        assert_eq!(plain("<Button> needs a label"), "\\<Button> needs a label");
        assert_eq!(plain("---"), "\\---");
        // What is words stays as it is: bold and code that open a line, a number that is no list's, a hash tag, a bullet that markdown does not know.
        assert_eq!(plain("**Parser**: split it"), "**Parser**: split it");
        assert_eq!(plain("`src/main.rs` needs a change"), "`src/main.rs` needs a change");
        assert_eq!(plain("2024 was a year"), "2024 was a year");
        assert_eq!(plain("#nofilter"), "#nofilter");
        assert_eq!(plain("\u{2022} a dot"), "\u{2022} a dot");
        assert_eq!(plain(""), "");
    }

    #[test]
    fn what_is_written_oddly_is_read_without_a_panic() {
        // A line of ten thousand letters, text that has no letters of a latin alphabet, a lone mark and tabs.
        let long = format!("1. {}\n2. b", "x".repeat(10_000));
        assert_eq!(read(&long).map(|steps| steps.steps[0].text.len()), Some(10_000));
        assert_eq!(read("1. \u{1f642}\u{1f642} \u{4e2d}\u{6587}\n2. \u{5b57}").map(|steps| steps.steps.len()), Some(2));
        assert_eq!(read("-\n1.\n#"), None);
        assert_eq!(read("1. one\n\t- tabbed\n2. two").map(|steps| steps.steps[0].notes.clone()), Some(vec!["tabbed".to_string()]));
        // Windows line ends are line ends.
        assert_eq!(read("1. one\r\n2. two\r\n").map(|steps| steps.steps.len()), Some(2));
    }
}
