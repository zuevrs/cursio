//! The states of a Thread that the lints of its gaps and edges draw (`thread_dump`): each is the events that a window is told, as the program of
//! a pane tells them, with the few things that the window puts in by hand. No agent runs. The names are the ones that the report and the lists of
//! known gaps use, so a state is renamed nowhere but here.

use super::follow_and_line::began;
use super::mentions_and_drafts::permission;
use super::thought_line::message;
use super::*;
use crate::acp::{Detail, Step, StepStatus};
use crate::chat::{How, Item};

/// One state of the Thread.
pub(super) struct Scene {
    pub name: &'static str,
    /// What the window is told, from its beginning.
    pub said: Vec<Event>,
    /// The work of a turn is set as a person's Thread has it (a run of two or more rows is one line), and not a row for each call.
    pub grouped: bool,
    /// What is put into the window's log by hand after it was told: what the window makes itself (a note of a switch of agent).
    pub put: Vec<Item>,
    /// What the window is told after that.
    pub later: Vec<Event>,
    /// A card that asks is open over the field (`ask_sync`).
    pub ask: bool,
    /// What else is done to the window before it is read (`thread_dump::open`).
    pub setup: Setup,
    /// The rows of work that are open when the window is read (the item of the list of each): a search of the web and a page that was fetched open to a card.
    pub open: Vec<usize>,
}

/// How a state is brought about besides the events that the window is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Setup {
    /// The window is told `said`, has `put` put into its log, is told `later`, and has a card open over the field where the state `ask`s.
    Plain,
    /// The reader is above the end of a long Thread while `later` comes, and then reads down to it: the New line stands over the first of it.
    Away,
    /// A night goes by (a day and an hour of the window's clock) before `later` is told: the first message of it has the line of its day over it.
    NextDay,
    /// A turn that changed a file, and a review of it by another agent that has answered: the card of the review stands under the answer. `said` is not used.
    Review,
}

impl Scene {
    pub(super) fn new(name: &'static str, said: Vec<Event>) -> Self {
        Scene { name, said, grouped: false, put: Vec::new(), later: Vec::new(), ask: false, setup: Setup::Plain, open: Vec::new() }
    }

    fn grouped(mut self) -> Self {
        self.grouped = true;
        self
    }

    fn put(mut self, item: Item) -> Self {
        self.put.push(item);
        self
    }

    fn later(mut self, told: Vec<Event>) -> Self {
        self.later = told;
        self
    }

    fn asking(mut self) -> Self {
        self.ask = true;
        self
    }

    fn opened(mut self, rows: &[usize]) -> Self {
        self.open = rows.to_vec();
        self
    }

    fn away(mut self) -> Self {
        self.setup = Setup::Away;
        self
    }

    fn next_day(mut self) -> Self {
        self.setup = Setup::NextDay;
        self
    }

    fn review(mut self) -> Self {
        self.setup = Setup::Review;
        self
    }
}

fn say(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn think(text: &str) -> Event {
    Event::Thought { text: text.into() }
}

fn done() -> Event {
    Event::Done { how: How::Fine, words: "done".into(), secs: 3 }
}

/// A call that begins and ends, with what it printed.
fn call(id: &str, title: &str, kind: &str, details: Vec<Detail>) -> Vec<Event> {
    vec![began(id, title, kind), Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details, stopped: false }]
}

/// `count` reads of files, as one turn does them, the first of them the `first`th.
fn reads(first: usize, count: usize) -> Vec<Event> {
    (first..first + count).flat_map(|n| call(&format!("r{n}"), &format!("Read src/file{n}.rs"), "read", Vec::new())).collect()
}

/// A command and what it printed.
fn run(id: &str, command: &str, lines: &[&str]) -> Vec<Event> {
    call(id, &format!("Run {command}"), "execute", lines.iter().map(|line| Detail::Output((*line).into())).collect())
}

fn turn(first: &str, rest: Vec<Vec<Event>>) -> Vec<Event> {
    let mut said = vec![message(first), Event::Started];
    said.extend(rest.into_iter().flatten());
    said
}

/// An answer of forty blocks (a heading, a paragraph, a list and a rule, ten times): more than the list keeps as one row.
fn forty_blocks() -> String {
    (0..10)
        .map(|n| {
            format!(
                "## Part {n}\n\nWhat part {n} does, in a sentence or two, so that the paragraph has a body that is long enough to wrap in a narrow pane.\n\n- the first point of part {n}\n- the second point of part {n}\n\n---\n\n"
            )
        })
        .collect()
}

/// An answer that has every pair of blocks that a heading makes, short enough to be one row of the list: a heading under a heading, a paragraph and a
/// list under one, and a heading after a list (`block_pairs` reads the room of each pair, `thread_gaps_lint` holds it to the set).
pub(super) const HEADINGS: &str = "## What it does\n\n### In short\n\nThe loader reads the file whole.\n\nThe steps:\n\n- open it\n- read it\n\n## What it needs\n\n- a path\n- a reader\n\n## The rest\n\nThat is all.";

const NESTED: &str = "The steps:\n\n- build\n  - cargo build\n  - cargo test\n    - the unit tests\n    - the window tests\n- ship\n\n1. one\n   - a bullet in it\n   - another\n2. two\n\nThat is all of them.";

const TABLE: &str = "What each part does:\n\n| part | what it does |\n|---|---|\n| lexer | cuts the text into words |\n| parser | builds the tree from the words |\n| printer | writes the tree back as text |\n\nThe printer is the one that was added last.";

const CODE: &str = "The lexer first:\n\n```rust\nfn lex(text: &str) -> Vec<Token> {\n    text.split_whitespace().map(Token::from).collect()\n}\n```\n\nThen the parser:\n\n```rust\nfn parse(tokens: &[Token]) -> Tree {\n    Tree::from(tokens)\n}\n```\n\nAnd the way to run them:\n\n```sh\ncargo test lexer\n```\n\nThat is the whole change.";

/// What an edit of a file prints: the file and the lines that went and came.
fn edit(id: &str, path: &str) -> Vec<Event> {
    call(
        id,
        &format!("Edit {path}"),
        "edit",
        vec![
            Detail::File(path.into()),
            Detail::Same("fn parse(text: &str) -> Tree {".into()),
            Detail::Removed("    let tokens = lex(text).unwrap();".into()),
            Detail::Added("    let tokens = lex(text).unwrap_or_default();".into()),
            Detail::Added("    log::debug!(\"{} tokens\", tokens.len());".into()),
            Detail::Same("    Tree::from(tokens)".into()),
        ],
    )
}

/// A real picture in a folder of this run's own, which a tool sends: what a call of a screen tool gives back.
fn picture(name: &str, width: u32, height: u32) -> Detail {
    let dir = crate::testkit::scratch::dir("thread-scenes");
    let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
    let path = dir.join(name);
    std::fs::write(&path, crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap()).unwrap();
    Detail::Output(format!("![image]({})", crate::testkit::file_address(&path)))
}

/// What a search of the web printed: a line of words, and the places in the one line that Claude Code prints them in.
fn places(count: usize) -> Vec<Detail> {
    let found: Vec<serde_json::Value> = (0..count).map(|at| serde_json::json!({"title": format!("Page {at}"), "url": format!("https://example.com/docs/p{at}")})).collect();
    vec![
        Detail::Output("Web search results for query: \"rust gpui table layout\"".into()),
        Detail::Output(String::new()),
        Detail::Output(format!("Links: {}", serde_json::Value::Array(found))),
        Detail::Output(String::new()),
        Detail::Output("GPUI lays tables out with flex.".into()),
    ]
}

/// The states, in the order that the report lists them.
pub(super) fn scenes() -> Vec<Scene> {
    let long_question = "walk me through how the loader, the parser and the printer work together when a file has an error in it";
    vec![
        Scene::new("empty", Vec::new()),
        Scene::new(
            "one_answer",
            vec![
                message("How does the loader read a file?"),
                Event::Started,
                say("The loader opens the file once and reads it whole. The parser gets the text and the path, so that its messages can name the file.\n\nIf the file is missing it says so, with the path."),
                done(),
            ],
        ),
        Scene::new("long_answer_40_blocks", vec![message("explain every part"), Event::Started, say(&forty_blocks()), done()]),
        Scene::new("headings", vec![message("what does it do?"), Event::Started, say(HEADINGS), done()]),
        Scene::new("list_in_list", vec![message("what are the steps?"), Event::Started, say(NESTED), done()]),
        Scene::new("table", vec![message("what does each part do?"), Event::Started, say(TABLE), done()]),
        Scene::new("three_code_blocks", vec![message("show me the change"), Event::Started, say(CODE), done()]),
        // The turn of a run of calls is not over, so that each call is its own row (a turn that has ended folds them into one line).
        Scene::new("tools_1", {
            let mut said = turn("read the loader", vec![reads(1, 1)]);
            said.push(say("Read it, going on."));
            said
        }),
        Scene::new("tools_3", {
            let mut said = turn("read the loader", vec![reads(1, 3)]);
            said.push(say("Read them, going on."));
            said
        }),
        Scene::new("tools_12", {
            let mut said = turn("read the loader", vec![reads(1, 12)]);
            said.push(say("Read them all, going on."));
            said
        }),
        Scene::new("explored_n_files", {
            let mut said = turn("read the loader", vec![vec![think("**Mapping the loader**\n\nI should read how a line is taken by the parser.")], reads(1, 6)]);
            said.extend([say("Read the six files."), done()]);
            said
        })
        .grouped(),
        Scene::new("ask_card", {
            vec![
                message("choose"),
                Event::Started,
                Event::Ask {
                    id: 21,
                    what: AskKind::Question,
                    title: "Which parser?".into(),
                    details: vec![],
                    offers: vec!["Hand-written".into(), "nom".into(), "pest".into()],
                    shape: chat::Shape::default(),
                },
            ]
        })
        .asking(),
        Scene::new("plan_card", {
            let mut said = turn("plan the change", vec![]);
            said.push(Event::Plan {
                steps: vec![
                    Step { what: "Read the lexer".into(), status: StepStatus::Done },
                    Step { what: "Make the parser go on after an error".into(), status: StepStatus::Doing },
                    Step { what: "Run the tests".into(), status: StepStatus::Pending },
                ],
            });
            said.extend([say("The plan is above."), done()]);
            said
        }),
        Scene::new("permission_card", {
            let mut said = turn("run the tests", vec![]);
            said.extend(permission(1, "cargo test", "execute", vec![Detail::Output("$ cargo test --release".into())]));
            said.push(Event::Answered { id: 1, label: Some("Allow once".into()), ok: true });
            said.extend(call("c2", "Run cargo test", "execute", vec![Detail::Output("test result: ok. 12 passed".into())]));
            said.extend(permission(2, "cargo clippy", "execute", vec![Detail::Output("$ cargo clippy".into())]));
            said
        })
        .asking(),
        Scene::new("error_row", {
            let mut said = turn("fix the parser", vec![]);
            said.extend([say("Working on it."), Event::Note { text: "Could not reach the model: the connection was reset".into(), bad: true }, Event::Done { how: How::Failed, words: "failed".into(), secs: 3 }]);
            said
        }),
        Scene::new("diff_row", {
            let mut said = turn("make the parser go on after an error", vec![reads(1, 1), edit("e1", "src/parser.rs")]);
            said.extend([say("The parser goes on after an error now."), done()]);
            said
        }),
        Scene::new("picture", {
            let mut said = turn("look at the screen", vec![call("p1", "mcp__cursio__screen_screenshot", "other", vec![Detail::Output("window 12, 720x450".into()), picture("screen.png", 720, 450)])]);
            said.extend([say("I looked."), done()]);
            said
        }),
        Scene::new("omp_blank_steps", {
            let mut said = turn(
                "fix the parser",
                vec![
                    vec![think("Checking the loader."), say(" ")],
                    reads(1, 1),
                    vec![say("\n\n")],
                    run("x1", "cargo test", &["test result: ok. 12 passed"]),
                    vec![say(" "), think("Done reading."), say("The tests pass.")],
                ],
            );
            said.push(done());
            said
        })
        .grouped(),
        Scene::new("opencode_shape", {
            let mut said = turn(
                "run the checks",
                vec![
                    call("o1", "bash", "execute", vec![Detail::Output("cargo build".into()), Detail::Output("error[E0432]: unresolved import".into()), Detail::Exit(101)]),
                    call("o2", "read", "read", Vec::new()),
                    edit("o3", "src/lib.rs"),
                    run("o4", "cargo build", &["Finished dev [unoptimized] in 2.1s"]),
                ],
            );
            said.extend([say("The build passes now."), done()]);
            said
        })
        .grouped(),
        Scene::new("claude_thoughts", {
            let mut said = turn(
                long_question,
                vec![
                    vec![think("**Planning**\n\nI will look at the lexer first and then the parser."), say("I will start with the lexer.")],
                    reads(1, 2),
                    vec![think("**Reading the parser**\n\nThe loop ends at the first error."), say("The parser stops at the first error.")],
                    reads(3, 1),
                    edit("e1", "src/parser.rs"),
                    vec![say("Done: the parser keeps going after an error now.")],
                ],
            );
            said.push(done());
            said
        })
        .grouped(),
        Scene::new("codex_commands", {
            let mut said = turn(
                "check the build",
                vec![
                    vec![say("Running the checks.")],
                    run("k1", "cargo test", &["running 12 tests", "test result: ok. 12 passed; 0 failed"]),
                    run("k2", "cargo clippy", &["Finished dev profile in 3.0s"]),
                    vec![say("Everything is green.")],
                ],
            );
            said.push(done());
            said
        })
        .grouped(),
        Scene::new("loaded_back", {
            let mut said = vec![message("how can it be used in agentic development?"), say("I have enough: it has a client and a bridge. I will check the prices.")];
            said.extend((0..3).flat_map(|n| call(&format!("f{n}"), &format!("Fetch page {n}"), "fetch", Vec::new())));
            said.extend((0..8).flat_map(|n| call(&format!("x{n}"), &format!("Run step {n}"), "execute", Vec::new())));
            said.push(say("Understood. Here is the picture of where it fits in the agent's cycle."));
            let told = said.len() as u64;
            said.push(Event::Resumed { loaded: true, told });
            said
        }),
        // MENDED to the new fact (b2493, his A987a «Writing нет»): this scene had `Reading on.` as its last row, under which the line said `Writing` and stood 28 under the answer's text;
        // the line is silent under the agent's own text now, so the scene ends with the result of the second read, under which the line says `Planning next moves`, `AIR` (a step of the rows) under the row.
        Scene::new("live_line", {
            let mut said = turn("read the loader", vec![reads(1, 2)]);
            said.push(Event::Working { doing: Some("Reading src/lexer.rs".into()), secs: 12 });
            said
        }),
        Scene::new("queued_strip", {
            vec![
                message("start the long job"),
                Event::Started,
                say("Working on it."),
                Event::User { text: "and when it is done, run the tests".into(), queued: true, files: Vec::new() },
                Event::User { text: "then tell me what changed".into(), queued: true, files: Vec::new() },
            ]
        }),
        Scene::new("switched_agent", {
            vec![message("Refactor the parser so it keeps going after an error"), Event::Started, say("Done."), done()]
        })
        .put(Item::Note { text: "Continued with Beta \u{b7} Summary".into(), bad: false })
        .later({
            let pointer = crate::handoff::first_prompt("Alpha", "/w", crate::handoff::Where::File(std::path::Path::new("/data/handoffs/brief.md")));
            vec![Event::User { text: pointer, queued: false, files: Vec::new() }, Event::Started, say("Continuing with the parser."), done()]
        }),
        // Four states that the scenes before them did not have: the line that says New over what came while the reader was above (a long Thread, an answer
        // told while it is scrolled up, and read down to), the quiet line of a new day, the card of a review under its answer, and what a search of the web and a page
        // fetched draw.
        Scene::new("new_line", {
            let mut said = Vec::new();
            for n in 0..8 {
                said.extend([message(&format!("Loaded turn {n}")), Event::Started, say(&format!("History paragraph {n}: {}", "word ".repeat(24))), done()]);
            }
            said
        })
        .away()
        .later(vec![Event::Started, say("An answer that came while the reader was above."), done()]),
        Scene::new("day_line", turn("fix the build", vec![vec![say("It is fixed, and the tests pass."), done()]]))
            .next_day()
            .later(vec![message("and what about the docs?"), Event::Started, say("They are next."), done()]),
        Scene::new("review_card", Vec::new()).review(),
        Scene::new(
            "browser_card",
            turn(
                "look it up",
                vec![
                    call("w1", "\"rust gpui table layout\"", "web_search", places(3)),
                    call("f1", "Fetch https://example.com/docs", "fetch", vec![Detail::Output("<title>Docs</title>".into())]),
                    // The turn goes on: the work of a turn that is over is folded into one line (`chat-fold-N`), and the rows of the web are what is to be read.
                    vec![say("Found it.")],
                ],
            ),
        )
        .opened(&[1, 2]),
    ]
}
