//! What each card says, side by side (his A1027f of 2026-11-20: go through every agent and check that they are alike where they should be).
//!
//! One row for each card of `VendorId::ALL` and one cell for each thing a card can say, READ FROM THE CARD wherever the card has the field. Two kinds of fact are not a field of any card
//! and so are typed here, each in its own table with its reason beside it: the ways to sign in inside a Thread that an agent's `initialize` offers (`SIGN_IN`, with where each row comes
//! from), and why a card leaves a cell empty where it keeps that reason in a comment and not in a field (`OWED`). A card that is added has no line in either table, and the tests below fail for
//! it until it has: `a_card_that_is_added_without_a_row_is_found` runs the same check on the stand-in card of the tests.
//!
//! The tests do NOT say that the cells are alike across cards: they are not meant to be (omp has no hooks to install). They say that no card is without a row,
//! that every cell that is empty says why, and that the list of owed cells only shrinks. The table is printed as markdown (`cargo test parity -- --nocapture`) and written to the file that the
//! variable `PARITY_TABLE_OUT` names where it is set, for whoever reads the sweep.

use super::effort_look_tests::ON_THE_DEFAULT_LOOK;
use super::wake::Wake;
use super::{DEFAULT_EFFORT_LOOK, MarkInk, SignInRoute, VendorId, settings_door};
use std::fmt::Write as _;

/// The columns of the table, in the order of the cells that `cells` makes.
const COLUMNS: [&str; 13] = [
    "door",
    "mark",
    "ink",
    "sign_in",
    "effort",
    "power",
    "hooks",
    "sessions",
    "settings_sheet",
    "update_feed",
    "question_tool",
    "wake",
    "install",
];

/// What a card that has no way from its Thread to its own screen says for it for now. The doors are being made by another change that keeps its own table of them (with the reason for each
/// card that has none), so this column says what the card holds (`session.resume_words`) and does not ask for a reason of its own: it is `pending`, and not `owed`.
const PENDING_DOOR: &str = "pending: the doors between a Thread and the agent's own screen are being made in another change, whose table says why a card has none";

/// Words that a mark's source has when the mark is the project's own drawing and not the provider's: the card's source says so (`mark.source`).
const STAND_IN_WORDS: [&str; 4] = ["drawn", "drawing", "original", "stand-in"];

/// How a person signs in to an agent without leaving its Thread, as the agent's `initialize` offers it (`acp::auth::Login`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// The agent drives it: a way with no `type` (`Login::Agent`). Cursio sends `authenticate` with the id and shows what the agent then asks, such as a link to open.
    AgentDrives,
    /// Cursio opens a terminal pane and runs the agent's own program in it (`type: "terminal"` or `_meta["terminal-auth"]`, `Login::Terminal`), and begins the Thread again when it ends.
    TerminalOpened,
    /// A key of the person's own: the agent reads it from its own settings or environment, and Cursio never reads or writes it.
    OwnKey,
    /// No way was seen: nothing saved says how a login of this agent goes in a Thread, or nobody ran one. Never a guess: the row's source says what is known.
    NotSeen,
}

impl Way {
    fn words(self) -> &'static str {
        match self {
            Way::AgentDrives => "agent drives",
            Way::TerminalOpened => "terminal opened",
            Way::OwnKey => "key of his own",
            Way::NotSeen => "not seen",
        }
    }
}

/// One row of the table of ways to sign in inside a Thread.
struct SignIn {
    id: VendorId,
    /// The ways that its `initialize` offers, by kind; `[NotSeen]` alone where none is known.
    ways: &'static [Way],
    /// Where the row comes from: a probe, a saved page or the code, and what was and was not run. A row that is `NotSeen` says here what is known instead.
    source: &'static str,
    /// Where `Sign in` of a Thread goes for this card (`VendorSpec::sign_in_route`): the agent drives the browser (`InThread`), or the card's own `sign_in` line runs at the terminal of the pane
    /// for the ways that are named by their ids (`AtTerminal`), which is where a page that ends in a code to paste can be finished. A way that is not named is the agent's own.
    route: SignInRoute,
    /// Why the card has that route, and for which ways: what was seen, by whom and when, what was not, or that the card is kept as it was.
    route_why: &'static str,
}

/// The ways to sign in inside a Thread, one row for each card. A way that was only OFFERED by an `initialize` has not been carried through unless its source says so: until now one was
/// (Droid's `device-pairing`, by the owner, on 2026-11-20).
static SIGN_IN: [SignIn; 13] = [
    SignIn {
        id: VendorId::Claude,
        ways: &[Way::NotSeen],
        route: SignInRoute::InThread,
        route_why: "its two ways are terminal ways already (`Login::Terminal`), run at the terminal of the pane; the route is not asked of them",
        source: "its saved handshake (`acp/tests/wires/claude-0.99.0-handshake.jsonl`) offers two terminal ways, `claude-ai-login` and `console-login`; no login of it was run in a Thread and the real checks have no row for it",
    },
    SignIn {
        id: VendorId::Codex,
        ways: &[Way::AgentDrives, Way::OwnKey],
        route: SignInRoute::InThread,
        route_why: "kept as it was: the agent drives `chat-gpt`; a page that asks for a code is the case of the Thread's `Sign in at the terminal` (`codex login`)",
        source: "its saved handshake (`acp/tests/wires/codex-2.3.0-handshake.jsonl`): `chat-gpt` and `chat-gpt-device-code` have no type, `api-key` is a key of the person's own; only frames were run, in tests",
    },
    SignIn {
        id: VendorId::Omp,
        ways: &[Way::NotSeen],
        route: SignInRoute::InThread,
        route_why: "kept as it was: no page of it was seen to end in a code",
        source: "its saved handshake (`acp/tests/wires/omp-18.13.3-acp-handshake.jsonl`) offers `agent` (the credentials already under `~/.omp`) and a terminal way (`--acp-terminal-auth`), and omp also signs in over its own `login` calls (`acp/tests/omp_login.rs`, typed frames); no real login was seen",
    },
    SignIn {
        id: VendorId::Pi,
        ways: &[Way::TerminalOpened],
        route: SignInRoute::InThread,
        route_why: "kept as it was: its way is a terminal way already, run at the terminal of the pane",
        source: "its saved handshake of a pi that was not signed in (`acp/tests/wires/pi-0.0.34-handshake-unsigned.jsonl`): `pi_terminal_login`, type `terminal`, args `--terminal-login`",
    },
    SignIn {
        id: VendorId::Cursor,
        ways: &[Way::NotSeen],
        route: SignInRoute::InThread,
        route_why: "kept as it was: no page of it was seen to end in a code",
        source: "the way `cursor_login` (\"Run 'agent login' first\") is a typed frame of `acp/tests/auth.rs` and the note of `acp::auth::AuthMethod::about`; no handshake of a Cursor that is signed out is saved and no real login was seen",
    },
    SignIn {
        id: VendorId::OpenCode,
        ways: &[Way::NotSeen],
        route: SignInRoute::InThread,
        route_why: "kept as it was: its way is a terminal way already (`opencode auth login`), run at the terminal of the pane",
        source: "read in OpenCode's own source, 1.19.0 and 2.2.7 (a way named by `_meta[\"terminal-auth\"]`, `opencode auth login`; the tests of `acp/auth.rs`); never run",
    },
    SignIn {
        id: VendorId::Gemini,
        ways: &[Way::AgentDrives, Way::OwnKey],
        route: SignInRoute::AtTerminal(&["oauth-personal"]),
        route_why: "only its Google way, `oauth-personal`, goes to the terminal, as Antigravity's does, whose page ended in a code (the owner, 2026-11-21); that Gemini's own page ends in a code is NOT SEEN: its own screen says that its Google sign-in normally ends by a redirect to localhost, and what it shows where the browser cannot open was never run. Its key, Vertex AI and the gateway have no page and stay with the agent: the real Gemini CLI 0.68.0 answered `authenticate` of `gemini-api-key` with `{}` and the Thread went on (a run of 2026-11-21, `acp/tests/gemini_dialect.rs`)",
        // Mended to the new fact (the real run of 2026-11-21): this said that the probe of 2026-11-18 read `initialize` only and the ids, and the row's own `route_why` already cites the answer of an `authenticate` of the real program.
        source: "the real `initialize` of `gemini --acp` 0.68.0 (the run of 2026-11-21, `acp/tests/gemini_dialect.rs`): four ways, none with a `type`: `oauth-personal` (a Google account), `gemini-api-key` (an API key of the Gemini Developer API; its `_meta` names the provider), `vertex-ai` and `gateway`; an `authenticate` of `gemini-api-key` was answered `{}`; the pages of the other three ways were not run",
    },
    SignIn {
        id: VendorId::Grok,
        ways: &[Way::AgentDrives, Way::OwnKey],
        route: SignInRoute::AtTerminal(&["grok.com"]),
        route_why: "the owner signed in to Grok in a Thread on 2026-11-21 and the last page of the browser gave a code to paste, which a Thread has no place for: that is the way `grok.com`. Mended to the new fact: `grok login` of 1.0.106 is a device flow (a real run of 2026-12-08: it prints a link and `Confirm this code in your browser`), so nothing is pasted any more; the code to confirm is printed at the terminal, and the route stays there. Its other way, `xai.api_key`, reads a key of the person's own and has no page, so it stays with the agent",
        // Mended to the NEW fact (pack_grok_real_look_card_m): the real `initialize` of 1.0.89 offers two ways, not the one that the first probe of 2026-11-18 was taken to say.
        source: "the real `initialize` of `grok agent stdio` 1.0.89 (the run of 2026-11-21, typed in `acp/tests/grok_real_wire.rs`): `xai.api_key` is a key of the person's own and `grok.com`, named `Grok`, has no type; a sign-in that was carried through was not run (`acp/tests/grok_dialect.rs` still holds the older shape with the one way)",
    },
    SignIn {
        id: VendorId::Dsh,
        ways: &[Way::NotSeen],
        route: SignInRoute::InThread,
        route_why: "kept as it was: it offers no way and signs in on its own first screen",
        source: "its saved handshake (`acp/tests/wires/dsh-0.0.1-handshake.jsonl`) offers no way at all (`authMethods: []`); what a dsh that is signed out does in a Thread was not recorded, it signs in on its own first screen",
    },
    SignIn {
        id: VendorId::Droid,
        ways: &[Way::AgentDrives, Way::OwnKey],
        route: SignInRoute::InThread,
        route_why: "kept as it was: `device-pairing` was carried through in a Thread by the owner on 2026-11-20 and needs no pasted code",
        source: "the probe of Droid 1.14.0 on 2026-11-18 (`initialize` only): `device-pairing` (named `Login`) and `factory-api-key`; `device-pairing` was carried through by the owner on 2026-11-20: the agent asked to open a link and the Thread showed `Open auth.factory.ai in your browser?`",
    },
    SignIn {
        id: VendorId::Hermes,
        ways: &[Way::TerminalOpened, Way::AgentDrives],
        route: SignInRoute::InThread,
        route_why: "kept as it was: `hermes-setup` is a terminal way already, run at the terminal of the pane",
        source: "`hermes-setup` (type `terminal`, args `--setup`) and `custom` (the credentials of the configured provider) from the real handshake that the recording `vendors/traces/hermes/hermes_read.jsonl` keeps (`acp/tests/hermes_wire.rs`); no real login was seen",
    },
    SignIn {
        id: VendorId::Antigravity,
        ways: &[Way::AgentDrives, Way::OwnKey],
        route: SignInRoute::AtTerminal(&["oauth-personal"]),
        route_why: "the owner on 2026-11-21: the browser page of Antigravity ended in a Google code to paste, which a Thread has no place for (its own screen prints the Google link and asks for the authorization code, which was seen on 2026-11-21); that is `oauth-personal`. The other three ways, `oauth-business`, `agent-platform` and the key, were not seen to open a page that ends in a code and stay with the agent",
        source: "the real `initialize` of `agy acp` 1.5.11 (`acp/tests/antigravity.rs`): `oauth-personal`, `oauth-business` and `agent-platform` have no type, `gemini-api-key` is a key of the person's own; no login was run",
    },
    SignIn {
        id: VendorId::Devin,
        ways: &[Way::AgentDrives],
        route: SignInRoute::AtTerminal(&["devin-browser"]),
        route_why: "the owner on 2026-11-21: the browser page of Devin gave a one-time code to paste, which a Thread has no place for; its one way, `devin-browser`, is that page",
        source: "what `devin acp` answered to `initialize` (`acp/tests/devin_terminals.rs`): one way, `devin-browser`, named `Log in with browser`, with no type",
    },
];

/// Why a cell is empty, and whether something is owed for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Something is owed: a fact to find, a reader to write. These only go down (`MOST_OWED`).
    Owed,
    /// The card is right to be empty there and has nothing to owe.
    ByDesign,
}

/// The reasons of the cells that a card leaves empty and that the card does not keep in a field of its own: `(card, column, kind, why)`. The `wake` column's reason is `Wake::Never`'s own
/// words, the `mark` and `ink` columns' is the mark's `source`, and the `sign_in` column's is the row of `SIGN_IN`, so none of those is here. A card that gets a thing that fills a cell
/// takes its line out (a line for a cell that is not empty fails), and a card that is added with an empty cell has to add a line.
const OWED: &[(VendorId, &str, Kind, &str)] = &[
    // Mended to the new fact (the real look of 2026-11-21, item 6): the reason was that no page lists the names; the help of the real program says where they are, and that none could be seen without an account.
    (VendorId::Droid, "effort", Kind::Owed, "the names of its effort levels are the account's: `droid exec --help` ends with a block `Model details:` of one line for each model (`- NAME: supports reasoning: Yes|No; supported: [LEVELS]; default: LEVEL`), and with no account it shows only `Auto Model: supports reasoning: No; supported: [none]; default: none`, so no level is named and it has no word of its own for a top stop and no art"),
    (VendorId::Antigravity, "effort", Kind::Owed, "no page lists the efforts of its models (`--effort` is `low` to `max`, and which model takes which is not said)"),
    (VendorId::Dsh, "power", Kind::Owed, "its own `--help` names no flag of power and the profile that was read sends no modes, so its card has no floor and no start word (it keeps two rows for the modes a newer dsh may send, and only `plan` is known to be read-only)"),
    (VendorId::Omp, "hooks", Kind::ByDesign, "it speaks Warp's protocol by itself: there is nothing to install and its Thread is told by the agent"),
    // Mended to the new fact (the door of Hermes Agent): its sessions are asked of it (`session/list`) now, so the cell has something and its line of OWED is gone; `MOST_OWED` goes down by one.
    (VendorId::Codex, "question_tool", Kind::ByDesign, "it has `request_user_input` in its Plan mode only, so Cursio gives it its own `ask_user_question` for every other mode"),
    (VendorId::Cursor, "question_tool", Kind::ByDesign, "its own `AskQuestion` is not in its ACP toolset (a real turn of 2026-11-20 said so in both modes), so Cursio gives it its own `ask_user_question` at the address of `--tools all`"),
    (VendorId::Dsh, "question_tool", Kind::ByDesign, "its ACP profile has no tool that asks the person: a call of `ask_user_question` ended in `unknown tool`, so Cursio gives it its own"),
    // Mended to the new fact (b4733): OpenCode's card says `lacks_question_tool` now, so its cell is `Cursio's own` and says why, as the three above do.
    (VendorId::OpenCode, "question_tool", Kind::ByDesign, "its own question tool is switched off for `opencode acp` (ACP cannot answer it, and the agent would wait for ever), so Cursio gives it its own `ask_user_question` at the address of the Thread"),
    // Mended to the new fact (2026-12-06): Gemini CLI's card says `lacks_question_tool` now, so its cell is `Cursio's own` and says why, as the four above do.
    (VendorId::Gemini, "question_tool", Kind::ByDesign, "a real run said that it has no question tool of its own in any mode and asked in plain text, so Cursio gives it its own `ask_user_question` at the address of the Thread, which its `initialize` allows"),
    // Mended to the new fact (its question tool): Hermes Agent's card says `lacks_question_tool` now, so its cell is `Cursio's own` and says why, as the five above do.
    (VendorId::Hermes, "question_tool", Kind::ByDesign, "a real run searched its tools twice and found no question tool among its 24, so Cursio gives it its own `ask_user_question` at the address of the Thread, which its `session/new` takes though its `initialize` does not say so"),
];

/// How many cells are owed (`Kind::Owed`) at the time of this sweep. It only goes DOWN: a line that is mended takes this number down with it, and a line that is added is a card that was
/// added with a hole that nobody has said is owed. Mend the number, never raise it.
// Mended to the new fact (the real Droid 1.17.0, 2026-11-21: its hooks are seen and the card writes them, `droid_hooks_tests`; a real `agy` 1.5.11: `antigravity_hooks_tests`; and the real look
// of Devin's card: its hooks are set up now, six events of a run were seen): the `hooks` lines of Droid, Antigravity and Devin are all out of `OWED`, so eighteen cells are owed and not twenty-one; and the door of Hermes Agent
// (its sessions are asked of it) takes its `sessions` line out too: seventeen; and the table of power that the card of Grok Build carries takes its `power` line out: sixteen; and the feeds that were read on 2026-11-21
// (Hermes Agent's repository, dsh's npm package and Droid's page) take their three `update_feed` lines out: thirteen; and the two manifests of the same day (Devin's file and Antigravity's file for each kind
// of computer) take the last two out: eleven; and the installers that the same look read (the npm package of dsh, the script at Hermes Agent's own address) take the two `install` lines out: nine;
// and the help of the real Hermes Agent that says what `--yolo` does lets its card name that word, so its `power` line goes out: eight.
// Mended to the new fact (the hooks of Hermes Agent, 2026-11-22, `hermes_hooks_tests`): its card has a hooks slice now, so its `hooks` line is out of `OWED` (a line for a cell that has
// something fails): seven.
// Mended to the new fact (the settings sheet of Droid): its card has a sheet now, so its `settings_sheet` line is out of `OWED`: six.
// Mended to the new fact (the settings sheet of Devin): the same, so its `settings_sheet` line is out too: five.
// Mended to the new fact (the settings sheet of Grok): the same, so its `settings_sheet` line is out too: four.
// Mended to the new fact (the settings sheet of Hermes Agent): the same, so its `settings_sheet` line is out too: three.
  const MOST_OWED: usize = 3;

/// What the card says in one cell, and, where it says nothing, why.
struct Cell {
    text: String,
    /// Set where the cell is empty: the reason in words. An empty reason is what the tests are for.
    hole: Option<String>,
}

impl Cell {
    fn has(text: impl Into<String>) -> Cell {
        Cell { text: text.into(), hole: None }
    }

    fn empty(text: &str, why: impl Into<String>) -> Cell {
        Cell { text: text.to_string(), hole: Some(why.into()) }
    }
}

/// The empty cell of a column whose reasons are typed in `OWED`: the reason of the card, or none (which the tests find) where nobody wrote one.
fn typed(id: VendorId, column: &str, text: &str) -> Cell {
    let why = OWED
        .iter()
        .find(|(card, name, ..)| *card == id && *name == column)
        .map(|(_, _, kind, why)| format!("{}: {why}", if *kind == Kind::Owed { "owed" } else { "by design" }))
        .unwrap_or_default();
    Cell::empty(text, why)
}

/// The cells of one card, in the order of `COLUMNS`.
fn cells(id: VendorId) -> Vec<Cell> {
    let spec = id.spec();
    let words = spec.session.resume_words;
    let door = if words.is_empty() { Cell::empty("none", PENDING_DOOR) } else { Cell::has(words.join(" ")) };
    let source = spec.mark.source.to_lowercase();
    let mark = if STAND_IN_WORDS.iter().any(|word| source.contains(word)) { Cell::empty("stand-in", spec.mark.source) } else { Cell::has("real") };
    let ink = match spec.mark.ink {
        MarkInk::Solid(rgb) => Cell::has(format!("#{rgb:06X}")),
        MarkInk::Gradient(stops) => Cell::has(format!("gradient of {}", stops.len())),
        MarkInk::Mono => Cell::empty("mono", spec.mark.source),
    };
    let sign_in = match SIGN_IN.iter().find(|row| row.id == id) {
        Some(SignIn { ways: [Way::NotSeen], source, .. }) => Cell::empty(&format!("`{}`: not seen", spec.sign_in), *source),
        Some(row) => Cell::has(format!("`{}`: {}", spec.sign_in, row.ways.iter().map(|way| way.words()).collect::<Vec<_>>().join(", "))),
        None => Cell::empty(&format!("`{}`: no row", spec.sign_in), ""),
    };
    // The cards that have no show of their own are on one list, with the reason for each (`effort_look_tests::ON_THE_DEFAULT_LOOK`). The value of a look cannot say it: dsh and Devin name the calm
    // comet on a knob themselves, and with the agents' colours gone that is the default look too, so a card is empty here where the list says so and not where its look happens to equal the default.
    let effort = if ON_THE_DEFAULT_LOOK.contains(&id) { typed(id, "effort", "default") } else { Cell::has("own look") };
    let power = if spec.power.is_known() {
        // The floor is a part of what a card knows (pi has no word and no mode and still says it is always at the top), so it is said in the cell.
        Cell::has(format!("floor {:?}, {} words, {} modes", spec.power.floor, spec.power.words.len(), spec.power.mode_power.len()))
    } else {
        typed(id, "power", "none")
    };
    let hooks = if spec.hooks.is_some() { Cell::has("yes") } else { typed(id, "hooks", "none") };
    let sessions = match (spec.sessions.is_some(), spec.asked_sessions.is_some()) {
        (true, false) => Cell::has("files"),
        (false, true) => Cell::has("asked"),
        (true, true) => Cell::has("files and asked"),
        (false, false) => typed(id, "sessions", "none"),
    };
    let sheet = match settings_door(id) {
        Some(label) => Cell::has(label),
        None => typed(id, "settings_sheet", "none"),
    };
    let feed = if spec.update_feed.is_told() { Cell::has(spec.update_feed.place()) } else { typed(id, "update_feed", "none") };
    let question = if spec.lacks_question_tool { typed(id, "question_tool", "Cursio's own") } else { Cell::has("own") };
    let wake = match spec.wake {
        Wake::Load => Cell::has("load"),
        Wake::Resume => Cell::has("resume"),
        Wake::Never(why) => Cell::empty("never", why),
    };
    let install = if spec.install.is_empty() { typed(id, "install", "none") } else { Cell::has(spec.install.iter().map(|way| way.label).collect::<Vec<_>>().join(" + ")) };
    vec![door, mark, ink, sign_in, effort, power, hooks, sessions, sheet, feed, question, wake, install]
}

/// What is wrong with the table for `cards`: a card with no row of ways to sign in, a cell that is empty and says no reason, and a line of `OWED` for a cell that is not empty.
fn problems(cards: &[VendorId]) -> Vec<String> {
    let mut found = Vec::new();
    for &id in cards {
        let name = id.spec().display_name;
        if !SIGN_IN.iter().any(|row| row.id == id) {
            found.push(format!("{name}: no row in SIGN_IN (the ways to sign in that its `initialize` offers, and where they were read)"));
        }
        for (column, cell) in COLUMNS.iter().zip(cells(id)) {
            match &cell.hole {
                Some(why) if why.trim().is_empty() => found.push(format!("{name}: `{column}` is empty and no reason says why (a line of OWED, or for `sign_in` a row of SIGN_IN)")),
                None if OWED.iter().any(|(card, owed_column, ..)| *card == id && owed_column == column) => {
                    found.push(format!("{name}: `{column}` has something now, so its line of OWED is stale: take it out and lower MOST_OWED"));
                }
                _ => {}
            }
        }
    }
    found
}

/// The table as markdown, then the reason of each empty cell and the cells that are empty on four or more cards (a hole of a class, not of a card), then the ways to sign in.
fn markdown(cards: &[VendorId]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "| card | {} |", COLUMNS.join(" | "));
    let _ = writeln!(out, "|---|{}", "---|".repeat(COLUMNS.len()));
    let rows: Vec<(&str, Vec<Cell>)> = cards.iter().map(|id| (id.spec().display_name, cells(*id))).collect();
    for (name, row) in &rows {
        let shown: Vec<String> = row.iter().map(|cell| cell.text.replace('|', "\\|")).collect();
        let _ = writeln!(out, "| {name} | {} |", shown.join(" | "));
    }
    let _ = writeln!(out, "\nWhy each empty cell is empty:\n");
    for (name, row) in &rows {
        for (column, cell) in COLUMNS.iter().zip(row) {
            if let Some(why) = &cell.hole {
                let _ = writeln!(out, "- {name} / {column}: {why}");
            }
        }
    }
    let _ = writeln!(out, "\nEmpty on four or more cards:\n");
    for (at, column) in COLUMNS.iter().enumerate() {
        let empty: Vec<&str> = rows.iter().filter(|(_, row)| row[at].hole.is_some()).map(|(name, _)| *name).collect();
        if empty.len() >= 4 {
            let _ = writeln!(out, "- {column}: empty on {} of {} cards ({})", empty.len(), rows.len(), empty.join(", "));
        }
    }
    let _ = writeln!(out, "\n| agent | way to sign in inside the Thread | where `Sign in` goes | source | why that route |\n|---|---|---|---|---|");
    for &id in cards {
        let name = id.spec().display_name;
        match SIGN_IN.iter().find(|row| row.id == id) {
            Some(row) => {
                let route = if row.route.any_at_terminal() { "at the terminal" } else { "in the Thread" };
                let _ = writeln!(
                    out,
                    "| {name} | {} | {route} | {} | {} |",
                    row.ways.iter().map(|way| way.words()).collect::<Vec<_>>().join(", "),
                    row.source.replace('|', "\\|"),
                    row.route_why.replace('|', "\\|")
                );
            }
            None => {
                let _ = writeln!(out, "| {name} | no row | | | |");
            }
        }
    }
    out
}

#[test]
fn every_card_has_a_row_and_every_cell_that_is_empty_says_why() {
    let found = problems(&VendorId::ALL);
    assert!(found.is_empty(), "the table of what the cards say has holes that nobody explained:\n{}", found.join("\n"));
    let table = markdown(&VendorId::ALL);
    println!("{table}");
    if let Some(place) = std::env::var_os("PARITY_TABLE_OUT") {
        std::fs::write(&place, &table).unwrap_or_else(|why| panic!("the table could not be written to {}: {why}", std::path::Path::new(&place).display()));
    }
}

/// Droid's effort row says what the real program was seen to say and where the names would be read, and its card writes no word and no art for it.
#[test]
fn droids_effort_is_owed_for_the_reason_that_was_seen_and_the_card_writes_no_word_and_no_art() {
    let (_, _, kind, why) = OWED.iter().find(|(card, column, ..)| *card == VendorId::Droid && *column == "effort").expect("Droid's effort is owed");
    assert_eq!(*kind, Kind::Owed, "the names are the account's: the row stays until a signed-in account's block is looked at");
    assert!(why.contains("droid exec --help") && why.contains("Model details:") && why.contains("supported: [LEVELS]"), "{why}");
    assert!(why.contains("Auto Model") && why.contains("supported: [none]"), "what a home with no account shows: {why}");
    assert!(!why.contains("no saved page"), "the old reason said that no page lists the names, and the help says where they are: {why}");
    assert!(VendorId::Droid.spec().effort_look == DEFAULT_EFFORT_LOOK, "no word of its own for a top stop and no art of its own");
    assert!(VendorId::Droid.spec().forced_effort.is_none(), "and no setting that forces a level is named");
}

/// The effort cell is empty for the cards that have no show of their own and for no other. dsh and Devin name the calm comet themselves, which is the default look too since the agents' colours
/// are one accent: that made their two cells empty with no reason. Neither agent lacks effort (the levels of each come with the model that a session is on, `effort_support_tests`), so no reason
/// is written for them and their cells say the look that they name. What the test does not say is what a look is: only whether the cell is empty.
#[test]
fn the_effort_cell_is_empty_only_for_the_cards_that_have_no_show_of_their_own_and_says_why_for_each() {
    let at = COLUMNS.iter().position(|column| *column == "effort").expect("the table has an effort column");
    for id in VendorId::ALL {
        let name = id.spec().display_name;
        let cell = &cells(id)[at];
        let line = OWED.iter().find(|(card, column, ..)| *card == id && *column == "effort");
        if ON_THE_DEFAULT_LOOK.contains(&id) {
            let why = cell.hole.as_deref().unwrap_or_else(|| panic!("{name} has no show of its own, so its effort cell is empty"));
            assert!(line.is_some() && why.len() > 40, "{name}: the empty effort cell says why: {why}");
        } else {
            assert!(cell.hole.is_none() && cell.text == "own look", "{name}: a card that names a look is not empty because the look equals the default: {:?}", cell.hole);
            assert!(line.is_none(), "{name}: a card with a look of its own has no line of OWED for its effort");
        }
    }
    for id in [VendorId::Dsh, VendorId::Devin] {
        assert!(cells(id)[at].hole.is_none(), "{}: its effort cell is not empty", id.spec().display_name);
    }
}

#[test]
fn a_card_that_is_added_without_a_row_is_found() {
    super::with_tenth(|| {
        let found = problems(super::all());
        assert!(found.iter().any(|line| line.starts_with("Tenth Agent") && line.contains("no row in SIGN_IN")), "the stand-in card has no row of ways to sign in: {found:?}");
    });
}

#[test]
fn the_table_of_ways_to_sign_in_has_one_row_for_each_card_and_a_source_for_every_row() {
    assert_eq!(SIGN_IN.len(), VendorId::ALL.len());
    for id in VendorId::ALL {
        let rows: Vec<&SignIn> = SIGN_IN.iter().filter(|row| row.id == id).collect();
        assert_eq!(rows.len(), 1, "{}: exactly one row", id.spec().display_name);
        let row = rows[0];
        assert!(!row.ways.is_empty(), "{}: a row names a way, or says it was not seen", id.spec().display_name);
        assert!(row.ways.len() == 1 || !row.ways.contains(&Way::NotSeen), "{}: not seen stands alone, a card with a way seen has no other that was not", id.spec().display_name);
        assert!(row.source.trim().len() > 20, "{}: a row says where it was read, or what is known instead of a way", id.spec().display_name);
    }
}

#[test]
fn the_route_of_each_row_is_the_cards_own_and_a_card_that_signs_in_at_the_terminal_has_a_line_to_run_and_a_way_that_the_agent_drives() {
    for row in &SIGN_IN {
        let card = row.id.spec();
        assert_eq!(card.sign_in_route, row.route, "{}: the table and the card say where `Sign in` of a Thread goes", card.display_name);
        assert!(row.route_why.trim().len() > 20, "{}: the route says why it is the one it is", card.display_name);
        if let SignInRoute::AtTerminal(ids) = row.route {
            assert!(!card.sign_in.trim().is_empty(), "{}: a card that signs in at the terminal has the line to run there", card.display_name);
            assert!(row.ways.contains(&Way::AgentDrives), "{}: the route turns the ways that the agent drives into its line, and a card with none has nothing to turn", card.display_name);
            // The ways that go there are named by their ids, which the card's own source names (the handshake that was read), and the key of the person's own is never among them.
            assert!(!ids.is_empty(), "{}: a card that signs in at the terminal names the ways that go there", card.display_name);
            for id in ids {
                assert!(row.source.contains(&format!("`{id}`")), "{}: the way `{id}` is one that the row's source names", card.display_name);
                assert!(!id.contains("key"), "{}: `{id}` is a key of the person's own, which has no page", card.display_name);
            }
        }
    }
    // The four whose page was seen to end in a code, or follows one that was (Gemini), and no other.
    let at_terminal: Vec<VendorId> = SIGN_IN.iter().filter(|row| row.route.any_at_terminal()).map(|row| row.id).collect();
    assert_eq!(at_terminal, [VendorId::Gemini, VendorId::Grok, VendorId::Antigravity, VendorId::Devin]);
}

#[test]
fn the_list_of_owed_cells_is_clean_and_only_shrinks() {
    for (at, (card, column, _, why)) in OWED.iter().enumerate() {
        assert!(VendorId::ALL.contains(card), "line {at}: {card:?} is not one of the cards");
        assert!(COLUMNS.contains(column) && !["door", "mark", "ink", "sign_in", "wake"].contains(column), "line {at}: `{column}` is not a column whose reasons are typed here");
        assert!(why.trim().len() > 20, "line {at}: {card:?} / {column} gives its reason in words");
        assert_eq!(OWED.iter().filter(|(other, name, ..)| other == card && name == column).count(), 1, "line {at}: {card:?} / {column} is there twice");
    }
    let owed = OWED.iter().filter(|(_, _, kind, _)| *kind == Kind::Owed).count();
    assert!(owed <= MOST_OWED, "{owed} cells are owed and the sweep found {MOST_OWED}: a hole that is new is a reason to say, and a number that goes up is not");
    assert!(owed >= MOST_OWED, "{owed} cells are owed and MOST_OWED says {MOST_OWED}: lower it (the list only shrinks)");
}
