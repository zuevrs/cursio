//! omp's mount facts (`build225`, item 2). omp mounts the tools of its MCP servers as devices (`xd://`) and says so in words of the device:
//! `xd://: mounted mcp__hindsight_capture_initiative, mcp__hindsight_diagnose, ...`, one fact for each server, at every start of a session and
//! so at every load of one. Nothing in a Thread asks for the words: what a person wants to know is that the servers are there, and that is
//! ONE quiet note, `Connected to MCP servers: hindsight, node_repl, context7`, with what each server brought behind `Details` (`ChatLog::mounted`).
//! The same device says `unmounted` when it takes the tools back, and that is neither a row nor a note: it is the device's housekeeping, which is read here
//! by no rule of its own but is one row of the table of machine speech (`quiet`: `<scheme>://: <verb> <names>`), kept in the file of the session.
//!
//! A real omp sends the fact as one `notice` frame (measured on 2026-11-25 with omp 19.0.0, 19.1.0 and 19.2.0 and one stub MCP server): 19.0.0 with the
//! words of the device (source `xdev`), 19.1.0 and later with the roster of the tool commands, `Tool commands: added mcp__a_x` (source `toolCommands`),
//! because 19.1.0 replaced the devices with commands. Every other way that a line of omp's can come to the Thread as words is read here as well: a note,
//! and a thought in brackets (the bridge words a status of an extension so). The tests that say what each way did before this reading are
//! `acp::tests::omp_mounts`.

/// What a Thread's note of the servers begins with, as the note of one server and of several (`Connected to MCP server: a`, `... servers: a, b`).
pub(super) const HEAD: &str = "Connected to MCP server";

/// How the device is written before the word `mounted`.
const DEVICE: &str = "xd://";
/// How omp 19.1.0 and later begin the same fact, which they word as the roster of the tool commands (`Tool commands: added mcp__a_x, mcp__a_y; removed mcp__b_z`): the
/// `notice` that a real omp 19.1.0 and 19.2.0 sent for one stub MCP server had the source `toolCommands`, where 19.0.0 had `xdev` and the words of the device.
pub(super) const COMMANDS: &str = "Tool commands:";
/// The names of the tools of an MCP server begin so, in omp: `mcp__<server>_<tool>`.
const MCP: &str = "mcp__";

/// The tools that a fact says were mounted, when `text` is a fact of that kind: `xd://: mounted mcp__a_x, mcp__a_y` as a note says it, the same in brackets
/// and on lines of its own as a status that was worded as a thought, and `mounted mcp__a_x, mcp__a_y` where the notice kept its source apart. A list that omp
/// itself cut with an ellipsis is read as far as it goes. Anything else is no fact: words that only begin like one, a device that mounted what is no tool of an
/// MCP server, or a list with a word in it that is no name. What the device says besides (`unmounted`, and every other fact of every other device) is machine
/// speech, and `quiet` decides it by its form. The roster of omp 19.1.0 and later says it as `Tool commands: added mcp__a_x, mcp__a_y`: the `added` part is the
/// fact (with `; removed ...` after it when some were taken back), and a roster that only takes tools back, or adds what is no tool of an MCP server, is no fact.
pub(super) fn read(text: &str) -> Option<Vec<String>> {
    let text = text.trim();
    let text = text.strip_prefix('[').and_then(|inner| inner.strip_suffix(']')).map_or(text, str::trim);
    if let Some(roster) = text.strip_prefix(COMMANDS) {
        return tools_in(roster.split(';').find_map(|part| part.trim().strip_prefix("added "))?);
    }
    let text = text.strip_prefix(DEVICE).map_or(text, |after| after.trim_start_matches(':').trim_start());
    let list = text.strip_prefix("mounted")?;
    // `mounted` is a word of its own: `mountedness` and `mounted:` are not it.
    if !list.starts_with(char::is_whitespace) {
        return None;
    }
    tools_in(list)
}

/// The tools of a list of names (`mcp__a_x, mcp__a_y`, cut with an ellipsis where omp cut it), when it has one and every name is that of an MCP server's tool.
fn tools_in(list: &str) -> Option<Vec<String>> {
    let list = list.trim().trim_end_matches('\u{2026}').trim_end_matches("...").trim_end();
    let tools: Vec<String> = list.split(',').map(str::trim).filter(|tool| !tool.is_empty()).map(str::to_string).collect();
    let names = |tool: &String| tool.strip_prefix(MCP).is_some_and(|rest| !rest.is_empty()) && !tool.contains(char::is_whitespace);
    (!tools.is_empty() && tools.iter().all(names)).then_some(tools)
}

/// The leading words of a tool's name after `mcp__`: `mcp__node_repl_js_reset` is `node`, `repl`, `js`, `reset`.
fn words_of(tool: &str) -> Vec<&str> {
    tool.strip_prefix(MCP).unwrap_or(tool).split('_').filter(|word| !word.is_empty()).collect()
}

/// The servers that `tools` belong to, each with the names of its tools as the server's own, in the order the servers first appear. A tool's name
/// is the server's name and the tool's own, joined by an underscore, and the server's may have underscores in it (`node_repl`), so where one
/// ends is read from what the tools of a server share: tools are grouped by their first word, and the words that ALL of a group share are the
/// server's, except that a tool that is nothing but those words (the first tool of `node_repl` is `js`, so `mcp__node_repl_js` is all that
/// the group shares) gave its own last word to them, and the server is what stands before that word. A name of one word is its own server.
pub(super) fn servers_of(tools: &[&str]) -> Vec<(String, Vec<String>)> {
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for &tool in tools {
        let Some(first) = words_of(tool).first().copied() else { continue };
        match groups.iter_mut().find(|(head, _)| *head == first) {
            Some((_, of)) => of.push(tool),
            None => groups.push((first, vec![tool])),
        }
    }
    groups
        .into_iter()
        .map(|(_, of)| {
            let words: Vec<Vec<&str>> = of.iter().map(|tool| words_of(tool)).collect();
            let shared = words.iter().skip(1).fold(words[0].len(), |shared, other| shared.min(words[0].iter().zip(other).take_while(|(a, b)| a == b).count()));
            let server = if words.iter().any(|tool| tool.len() == shared) { shared.saturating_sub(1).max(1) } else { shared };
            let name = words[0][..server.min(words[0].len())].join("_");
            let own: Vec<String> = words.iter().map(|tool| if tool.len() > server { tool[server..].join("_") } else { tool.join("_") }).collect();
            (name, own)
        })
        .collect()
}

/// What omp said of the servers it mounted in this Thread: each server with its tools, in the order they were first said, and where the note of
/// them stands among the items while it does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Mounts {
    servers: Vec<(String, Vec<String>)>,
    // The presentation groups by common prefixes, which cannot identify a permission.
    roster: super::toolbox_roster::Roster,
    /// The place of the note among the items: looked at again before it is used, for a note that goes at the first `Hello` is no longer there.
    at: Option<usize>,
}

impl Mounts {
    pub(crate) fn toolbox_wire_names(&self) -> impl Iterator<Item = &str> {
        self.roster.names()
    }

    pub(crate) fn toolbox_entries(&self) -> Vec<(String, Vec<String>)> {
        servers_of(&self.toolbox_wire_names().collect::<Vec<_>>())
    }

    pub(crate) fn toolbox_withdrawn(&self) -> impl Iterator<Item = &str> {
        self.roster.withdrawn()
    }

    pub(super) fn clear_toolbox(&mut self) {
        self.roster = Default::default();
    }

    pub(crate) fn toolbox_mounted(&mut self, tools: &[String]) {
        self.roster.add(tools);
    }

    // Keep the connection notice historical. Only the selectable inventory
    // follows withdrawals, including a combined add/remove notice.
    pub(crate) fn toolbox_removed(&mut self, text: &str) {
        self.roster.removed(text, COMMANDS, DEVICE);
    }

    /// A server's tools are taken in. Whether any of them was not known.
    fn add_server(&mut self, server: String, own: Vec<String>) -> bool {
        match self.servers.iter_mut().find(|(known, _)| *known == server) {
            Some((_, kept)) => {
                let mut news = false;
                for tool in own {
                    if !kept.contains(&tool) {
                        kept.push(tool);
                        news = true;
                    }
                }
                news
            }
            None => {
                self.servers.push((server, own));
                true
            }
        }
    }

    /// One fact is taken in. Whether it said anything that was not known: a fact that comes again changes nothing.
    pub(super) fn take(&mut self, tools: &[String]) -> bool {
        self.roster.add(tools);
        let tools: Vec<&str> = tools.iter().map(String::as_str).collect();
        servers_of(&tools).into_iter().fold(false, |news, (server, own)| self.add_server(server, own) | news)
    }

    /// What another Thread's log said is taken in as well (the rows that the replay is told behind a preview have their own log). Whether anything was new.
    pub(super) fn merge(&mut self, other: Mounts) -> bool {
        self.roster.merge(other.roster);
        other.servers.into_iter().fold(false, |news, (server, own)| self.add_server(server, own) | news)
    }

    /// The names of the servers, in the order they were said.
    pub fn servers(&self) -> impl Iterator<Item = &str> {
        self.servers.iter().map(|(server, _)| server.as_str())
    }

    /// The first line of the note in the language of the window (`Connected to MCP servers: a, b`): what the window's notice says, where `note` is what the Thread keeps in its
    /// log. None while nothing was said.
    pub(super) fn head_words(&self) -> Option<String> {
        let names = self.servers().collect::<Vec<_>>().join(", ");
        match self.servers.len() {
            0 => None,
            1 => Some(tr_f!("Connected to MCP server: {names}", names = names)),
            _ => Some(tr_f!("Connected to MCP servers: {names}", names = names)),
        }
    }

    /// The words of the note: the servers on the first line, and each server's tools on a line of its own (what the Thread keeps behind `Details`).
    /// None while nothing was said.
    pub(super) fn note(&self) -> Option<String> {
        if self.servers.is_empty() {
            return None;
        }
        let names: Vec<&str> = self.servers().collect();
        let mut words = format!("{HEAD}{}: {}", if names.len() == 1 { "" } else { "s" }, names.join(", "));
        for (server, tools) in &self.servers {
            words.push_str(&format!("\n{server}: {}", tools.join(", ")));
        }
        Some(words)
    }
}

impl super::ChatLog {
    /// What a line of omp's says of the tools that its servers mounted is taken in: one quiet note for the Thread (`Mounts::note`), and never the words of
    /// the device as a row. `text` is that line, as a note or as a thought in brackets, and has been read as a fact (`read`) already.
    pub(super) fn mounted_by(&mut self, text: &str) {
        let Some(tools) = read(text) else { return };
        let news = self.mounts.take(&tools);
        self.mounts.toolbox_removed(text);
        self.show_mounts(news);
    }

    /// Whether nothing has been said in this Thread yet, by the person or by an agent: what stands among its items is only notes, no session's rows
    /// stand (a preview, or a replay that was told), and a Thread that went on with another agent has nothing of the old one above.
    fn nothing_said(&self) -> bool {
        self.history == 0 && self.preview.is_none() && self.seam.is_none() && self.items.iter().all(|item| matches!(item, super::Item::Note { .. }))
    }

    /// The note of the servers is put where it belongs. Where it stands already it takes the new words in place (`news`); where it does not it comes at the end
    /// of a Thread in which nothing has been said, which is its top: a note that came after the conversation (a session that was gone back to has its replay
    /// first, and omp says its mounts after it) has no place that would not move the rows that the tables of the window are keyed by, and it is not a row at
    /// all: it was said before, at the start of the session, and is no part of what was said since.
    pub(super) fn show_mounts(&mut self, news: bool) {
        let Some(words) = self.mounts.note() else { return };
        let standing = self.mounts.at.filter(|at| matches!(self.items.get(*at), Some(super::Item::Note { text, bad: false }) if text.starts_with(HEAD)));
        match standing {
            Some(at) if news => {
                self.touch(at);
                self.items[at] = super::Item::Note { text: words, bad: false };
            }
            Some(_) => {}
            None if self.nothing_said() => {
                self.add(super::Item::Note { text: words, bad: false });
                self.mounts.at = self.items.iter().rposition(|item| matches!(item, super::Item::Note { text, bad: false } if text.starts_with(HEAD)));
            }
            None => self.mounts.at = None,
        }
    }
}
