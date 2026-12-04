//! The brief that goes to the reviewer: ONE text made by ONE pure function from what a turn is. It holds the
//! person's request of that turn, the first part of the agent's answer, the files the turn changed with their diff, and ONE instruction. It holds nothing else:
//! not the person's environment, not a file the turn did not change, not the rest of the Thread. What the diff says is sent as it is (a line that looks like a key
//! is no business of this text to hide or to change: the reviewer is an agent the person chose, and a review of a changed diff would be a review of something
//! that was not done).

/// The one instruction, said last. It asks for what the reviewer finds and does not say what it is to find: the agent whose turn this is is not told to be wrong, and the
/// reviewer is not told that it is (a reviewer that is sent looking for a fault finds one). `Do not edit anything` is said in words as well as held by the way the
/// reviewer is started (`line`). What it finds goes on lines of the form `path:line: words`, which the review reads back (`findings::read`) so that each stands on the line it is about; what it
/// checked and found fine is asked for as sentences that do not begin with a path, so that none of it is taken for a finding.
pub(crate) const INSTRUCTION: &str = "Review this change, file by file. Say what you find that is risky or unclear, and what you checked and found fine. Write each thing you find that is risky or unclear on a line of its own, as `path:line: what you found`, with the path from the top of the project and the line in the file after the change; write what you checked and found fine as plain sentences that do not start with a path. If you find nothing, say so. Do not edit anything.";
/// How much of the agent's answer goes along: its first characters. The diff is the change; the answer says what the agent meant by it.
pub(crate) const ANSWER_CHARS: usize = 2_000;
/// How much of the diff goes along, in bytes: the first part of it, cut at a whole line, with the cut said in words.
pub(crate) const DIFF_BYTES: usize = 60 * 1024;

/// What a turn is, as far as a review is concerned. Data: the window reads it from the rows and the checkpoints of the turn (`gather`), and this text is made of
/// nothing else.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Turn {
    /// What the person asked, that began the turn.
    pub request: String,
    /// What the agent said in the turn, its messages joined.
    pub answer: String,
    /// The files the turn changed, by their paths from the top of the project.
    pub files: Vec<String>,
    /// Their change, as `git diff` writes it (the turn's own checkpoint), or what the rows of the turn say of each where it has no checkpoint. Empty where none is
    /// kept.
    pub diff: String,
}

/// The brief of a turn, in the order a reviewer reads it: the request, the answer's first part, the changed files with their diff, and last, the instruction.
pub(crate) fn review_brief(turn: &Turn) -> String {
    let mut brief = String::new();
    brief.push_str("What the person asked:\n");
    brief.push_str(turn.request.trim());
    brief.push_str("\n\n");
    let answer = turn.answer.trim();
    if !answer.is_empty() {
        let total = answer.chars().count();
        let first = crate::graphemes::head(answer, ANSWER_CHARS);
        if first.len() < answer.len() {
            brief.push_str(&format!("What the agent said (its first {} of {} characters):\n", first.chars().count(), total));
        } else {
            brief.push_str("What the agent said:\n");
        }
        brief.push_str(first);
        brief.push_str("\n\n");
    }
    if !turn.files.is_empty() {
        brief.push_str(&format!("The turn changed {}:\n", if turn.files.len() == 1 { "1 file".to_string() } else { format!("{} files", turn.files.len()) }));
        for file in &turn.files {
            brief.push_str(file);
            brief.push('\n');
        }
        brief.push('\n');
        brief.push_str(&diff_part(turn));
    }
    brief.push_str(INSTRUCTION);
    brief.push('\n');
    brief
}

/// The diff, fenced, cut at a whole line at `DIFF_BYTES` with the cut said in words, and the files that the cut left out entirely named. Where no diff is kept
/// it says so, so that the reviewer knows what it is not given.
fn diff_part(turn: &Turn) -> String {
    if turn.diff.trim().is_empty() {
        return "No diff of this turn is kept, only the names of its files.\n\n".to_string();
    }
    let (shown, cut) = cut_at_a_line(&turn.diff, DIFF_BYTES);
    let mut part = String::from("The diff:\n");
    let fence = fence_for(shown);
    part.push_str(&fence);
    part.push_str("diff\n");
    part.push_str(shown);
    if !shown.ends_with('\n') {
        part.push('\n');
    }
    part.push_str(&fence);
    part.push('\n');
    if cut {
        part.push_str(&format!("The diff goes on past this: only its first {} are here, cut at a whole line.", kilobytes(shown.len())));
        let missing: Vec<&str> = turn.files.iter().map(String::as_str).filter(|file| !mentions(shown, file)).collect();
        if !missing.is_empty() {
            part.push_str(&format!(" Nothing of the change of {} is here.", missing.join(", ")));
        }
        part.push('\n');
    }
    part.push('\n');
    part
}

/// The first part of `text` that is at most `most` bytes and ends at a whole line (or, where its first line is longer than that, at a character), and whether
/// anything was left out.
fn cut_at_a_line(text: &str, most: usize) -> (&str, bool) {
    if text.len() <= most {
        return (text, false);
    }
    let mut end = most;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let first = &text[..end];
    match first.rfind('\n') {
        Some(at) => (&text[..=at], true),
        None => (first, true),
    }
}

/// A fence of backticks longer than any run of them in `text`, so that nothing the diff holds ends the block.
fn fence_for(text: &str) -> String {
    let (mut longest, mut run) = (0usize, 0usize);
    for ch in text.chars() {
        run = if ch == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    "`".repeat((longest + 1).max(3))
}

/// Whether the diff `shown` has something of the file `path`: a header line of git's that names it (a path outside the project has no `a/` and `b/`).
fn mentions(shown: &str, path: &str) -> bool {
    let (minus, plus, tail) = (format!("--- a/{path}"), format!("+++ b/{path}"), format!(" b/{path}"));
    let (bare_minus, bare_plus) = (format!("--- {path}"), format!("+++ {path}"));
    shown.lines().any(|line| line == minus || line == plus || line == bare_minus || line == bare_plus || (line.starts_with("diff --git ") && line.ends_with(&tail)))
}

/// A size in kilobytes, rounded up, for the sentence that says a cut.
fn kilobytes(bytes: usize) -> String {
    format!("{} KB", bytes.div_ceil(1024))
}
