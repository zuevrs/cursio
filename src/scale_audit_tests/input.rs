//! What the rows are made of: text with the shapes that a person's day holds (prose, Markdown with code and tables, code, paths, the lines of an
//! agent's session file), made from a seed. No line is copied a thousand times: a cache or a fast path would turn such an input into a lie about
//! what a real folder or a real Thread costs, so every line has its own number and its own words.

use crate::testkit::mutate::Rng;

const WORDS: &[&str] = &[
    "the", "file", "agent", "thread", "session", "row", "tool", "output", "diff", "change", "folder", "window", "pane", "tab", "scroll", "list", "find",
    "match", "line", "block", "answer", "question", "token", "stream", "frame", "cache", "index", "parse", "build", "check", "test", "branch", "commit",
    "review", "patch", "hunk", "path", "name", "size", "count", "step", "turn", "plan", "note", "ask", "reply", "state", "model", "effort", "queue", "mark",
    "read", "write", "open", "close", "start", "stop", "wait", "load", "save", "undo", "redo", "swap", "fold", "blend",
];

const EXTENSIONS: &[&str] = &["rs", "toml", "md", "json", "sh", "py", "ts", "txt"];

const FOLDERS: &[&str] = &["src", "chat_ui", "workspace", "acp", "docs", "tests", "assets", "vendors", "palette", "gitops", "card", "settings"];

/// `count` words of the list, in an order of the seed's.
pub fn words(rng: &mut Rng, count: usize) -> String {
    let mut out = String::new();
    for at in 0..count {
        if at > 0 {
            out.push(' ');
        }
        out.push_str(WORDS[rng.below(WORDS.len())]);
    }
    out
}

/// A sentence of 6 to 16 words that ends with a full stop and a number of its own.
pub fn sentence(rng: &mut Rng, number: usize) -> String {
    let count = 6 + rng.below(11);
    let mut text = words(rng, count);
    if let Some(first) = text.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    format!("{text} {number}.")
}

/// A line of code, of one of nine shapes, with the number in it.
pub fn code_line(rng: &mut Rng, number: usize) -> String {
    let (a, b) = (WORDS[rng.below(WORDS.len())], WORDS[rng.below(WORDS.len())]);
    match rng.below(9) {
        0 => format!("fn {a}_{b}_{number}(input: &str, limit: usize) -> Result<Vec<u8>, Error> {{"),
        1 => format!("    let {a} = {b}.get({number}).copied().unwrap_or_default();"),
        2 => format!("    // {} {number}", words(rng, 5)),
        3 => "}".to_string(),
        4 => format!("    if {a}.len() > {number} && {b}.is_empty() {{ return None; }}"),
        5 => format!("    for ({a}, {b}) in self.{a}s.iter().enumerate().take({number}) {{"),
        6 => format!("    let text = format!(\"{a}: {{}} of {{}}\\n\", {number}, \"{b}\");"),
        7 => format!("struct {}{number} {{ {a}: u64, {b}: Vec<String> }}", a.to_uppercase()),
        _ => format!("        self.{a}.insert(\"{b}-{number}\".to_string(), {number} as f64 * 0.5);"),
    }
}

/// A path of one to four folders and a file of the project.
pub fn path(rng: &mut Rng, number: usize) -> String {
    let depth = 1 + rng.below(4);
    let mut out = String::new();
    for _ in 0..depth {
        out.push_str(FOLDERS[rng.below(FOLDERS.len())]);
        out.push('/');
    }
    out.push_str(&format!("{}_{number}.{}", WORDS[rng.below(WORDS.len())], EXTENSIONS[rng.below(EXTENSIONS.len())]));
    out
}

/// An answer of `blocks` blocks of Markdown: paragraphs, lists, fenced code, a table, a heading and a quote, in an order of the seed's.
pub fn markdown(rng: &mut Rng, blocks: usize) -> String {
    let mut out = String::new();
    for block in 0..blocks {
        if block > 0 {
            out.push_str("\n\n");
        }
        match rng.below(7) {
            0 | 1 => {
                for at in 0..2 + rng.below(3) {
                    if at > 0 {
                        out.push(' ');
                    }
                    out.push_str(&sentence(rng, block));
                }
            }
            2 => {
                for item in 0..3 + rng.below(5) {
                    out.push_str(&format!("- {}\n", sentence(rng, item)));
                }
                out.pop();
            }
            3 => {
                out.push_str("```rust\n");
                for line in 0..5 + rng.below(25) {
                    out.push_str(&code_line(rng, line));
                    out.push('\n');
                }
                out.push_str("```");
            }
            4 => out.push_str(&format!("## {}", sentence(rng, block))),
            5 => {
                out.push_str("| name | size | note |\n| --- | --- | --- |\n");
                for row in 0..3 {
                    out.push_str(&format!("| {} | {} | {} |\n", path(rng, row), rng.below(100_000), words(rng, 3)));
                }
                out.pop();
            }
            _ => out.push_str(&format!("> {}", sentence(rng, block))),
        }
    }
    out
}

/// The lines of what a tool printed, as the lines of a compiler or a search print them: `n` of them, each with its own place.
pub fn output_lines(rng: &mut Rng, n: usize) -> Vec<String> {
    (0..n).map(|line| format!("{}:{}:{}: {}", path(rng, line), 1 + rng.below(900), 1 + rng.below(80), sentence(rng, line))).collect()
}

/// `size` bytes of text that is prose, in sentences that each have a number of their own: what a person wrote, or an agent said, or a tool printed.
pub fn payload(rng: &mut Rng, size: usize, number: usize) -> String {
    let mut text = String::with_capacity(size + 100);
    while text.len() < size {
        text.push_str(&sentence(rng, number));
        text.push(' ');
    }
    text.truncate(size.max(1));
    text
}

/// One line of a Claude Code session file, in its shape: `kind` is `user`, `answer`, `tool_use` or `tool_result`; `text` is what the line carries
/// (the words are letters, digits and full stops, so they are JSON as they stand). The lines are JSON whole, each with an id and a time of its own.
pub fn claude_line(rng: &mut Rng, kind: &str, number: usize, text: &str) -> String {
    let time = format!("2026-10-{:02}T{:02}:{:02}:{:02}.000Z", 1 + number % 28, number % 24, number % 60, (number / 7) % 60);
    match kind {
        "user" => format!(
            "{{\"type\":\"user\",\"uuid\":\"u-{number}\",\"timestamp\":\"{time}\",\"cwd\":\"/work/project\",\"message\":{{\"role\":\"user\",\"content\":\"{text}\"}}}}"
        ),
        "answer" => format!(
            "{{\"type\":\"assistant\",\"uuid\":\"a-{number}\",\"timestamp\":\"{time}\",\"message\":{{\"role\":\"assistant\",\"content\":[{{\"type\":\"text\",\"text\":\"{text}\"}}]}}}}"
        ),
        "tool_use" => format!(
            "{{\"type\":\"assistant\",\"uuid\":\"t-{number}\",\"timestamp\":\"{time}\",\"message\":{{\"role\":\"assistant\",\"content\":[{{\"type\":\"tool_use\",\"id\":\"toolu_{number}\",\"name\":\"Read\",\"input\":{{\"file_path\":\"/work/project/{}\"}}}}]}}}}",
            path(rng, number)
        ),
        _ => format!(
            "{{\"type\":\"user\",\"uuid\":\"r-{number}\",\"timestamp\":\"{time}\",\"message\":{{\"role\":\"user\",\"content\":[{{\"type\":\"tool_result\",\"tool_use_id\":\"toolu_{number}\",\"content\":\"{text}\"}}]}}}}"
        ),
    }
}

/// A Claude Code session file of about `bytes` bytes: a person's message, an answer, and then tool calls with their results of 20 to 60 KB, over
/// and over, the way a long day of an agent reads. Returns the text and how many lines it has. The results come from a pool of 24 texts that are
/// all different (making each of them afresh would cost minutes at the size of a real file); every line has its own id and its own time.
pub fn claude_session(rng: &mut Rng, bytes: usize) -> (String, usize) {
    let pool: Vec<String> = (0..24)
        .map(|at| {
            let size = 20_000 + rng.below(40_000);
            payload(rng, size, at)
        })
        .collect();
    let mut out = String::with_capacity(bytes + (128 << 10));
    let mut number = 0;
    while out.len() < bytes {
        number += 1;
        let (a, b, c) = (200 + rng.below(600), 400 + rng.below(1500), 100 + rng.below(500));
        let (asked, said, after) = (payload(rng, a, number), payload(rng, b, number), payload(rng, c, number));
        let lines = [
            claude_line(rng, "user", number, &asked),
            claude_line(rng, "answer", number, &said),
            claude_line(rng, "tool_use", number, ""),
            claude_line(rng, "tool_result", number, &pool[number % pool.len()]),
            claude_line(rng, "answer", number, &after),
        ];
        for line in lines {
            out.push_str(&line);
            out.push('\n');
        }
    }
    (out, number * 5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_inputs_are_of_the_seed_and_never_one_line_copied() {
        let (mut one, mut other) = (Rng::new(7), Rng::new(7));
        assert_eq!(markdown(&mut one, 30), markdown(&mut other, 30));
        let mut rng = Rng::new(3);
        let lines = output_lines(&mut rng, 500);
        let mut once = lines.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), lines.len(), "every line has a place and a number of its own");
        let mut rng = Rng::new(9);
        let (text, count) = claude_session(&mut rng, 1 << 20);
        assert_eq!(text.lines().count(), count);
        assert!(text.len() >= 1 << 20 && text.len() < (1 << 20) + (200 << 10));
        for line in text.lines().take(40) {
            serde_json::from_str::<serde_json::Value>(line).unwrap_or_else(|why| panic!("{why}: {}", &line[..200.min(line.len())]));
        }
    }
}
