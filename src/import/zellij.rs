//! zellij: `~/.config/zellij/config.kdl`, a document of KDL (nodes with arguments and a block of nodes in braces; `//` and `/* */` are comments and `/-`
//! takes out the node, the argument or the block after it). Nothing is run and only the `keybinds` block is read, and in it only the binds that the
//! file itself writes, never zellij's own default keys.
//!
//! zellij has modes (`normal`, `locked`, `pane`, `tab`, `resize`, `move`, `scroll`, `search`, `session`) and a key of a mode is pressed after the key that
//! enters it. The keys of `normal` (and of `shared`, `shared_except` and `shared_among` blocks that reach it) are plain keys and have counterparts; a key
//! of any other mode is listed with the reason, for Cursio has one prefix and no key modes. A bind that runs an action and then `SwitchToMode "Normal"` is that
//! action; a bind that runs more than one action is listed.

use super::keys::{self, Gather, KeyPlan, KeyRead, Rule, Stroke};

/// zellij's actions, with the words that tell a kind of one from another, and the command of Cursio's that does the same.
pub(crate) const RULES: &[Rule] = &[
    Rule { theirs: "NewTab", ours: "new-tab" },
    Rule { theirs: "CloseTab", ours: "close-tab" },
    Rule { theirs: "GoToNextTab", ours: "next-tab" },
    Rule { theirs: "GoToPreviousTab", ours: "previous-tab" },
    Rule { theirs: "NewPane Right", ours: "split-right" },
    Rule { theirs: "NewPane Down", ours: "split-down" },
    Rule { theirs: "MoveFocus|MoveFocusOrTab Left", ours: "focus-pane-left" },
    Rule { theirs: "MoveFocus|MoveFocusOrTab Right", ours: "focus-pane-right" },
    Rule { theirs: "MoveFocus|MoveFocusOrTab Up", ours: "focus-pane-up" },
    Rule { theirs: "MoveFocus|MoveFocusOrTab Down", ours: "focus-pane-down" },
    Rule { theirs: "MoveTab Left", ours: "move-tab-left" },
    Rule { theirs: "MoveTab Right", ours: "move-tab-right" },
    Rule { theirs: "MovePane Left", ours: "move-pane-left" },
    Rule { theirs: "MovePane Right", ours: "move-pane-right" },
    Rule { theirs: "MovePane Up", ours: "move-pane-up" },
    Rule { theirs: "MovePane Down", ours: "move-pane-down" },
    Rule { theirs: "CloseFocus", ours: "close-pane" },
    Rule { theirs: "ToggleFocusFullscreen", ours: "zoom-pane" },
    Rule { theirs: "TogglePaneEmbedOrFloating", ours: "pop-out-pane" },
    Rule { theirs: "FocusNextPane", ours: "next-pane" },
    Rule { theirs: "FocusPreviousPane", ours: "previous-pane" },
];

// ---- KDL --------------------------------------------------------------------------------------------------------------------

/// The most nodes read, and the deepest a block goes: a hostile file ends here and not at the end of the memory.
const MOST_NODES: usize = 50_000;
const MOST_DEPTH: usize = 32;
/// The most tokens made of a text: what is past them is not read.
const MOST_TOKENS: usize = 500_000;

#[derive(Clone, Debug, PartialEq)]
enum Tk {
    Word(String),
    Str(String),
    Eq,
    Open,
    Close,
    /// A newline or a `;`.
    End,
    /// `/-`: the node, the argument or the block after it is left out.
    Skip,
}

fn lex(text: &str) -> Vec<Tk> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < chars.len() && out.len() < MOST_TOKENS {
        let ch = chars[at];
        match ch {
            '\n' => {
                if out.last() != Some(&Tk::End) {
                    out.push(Tk::End);
                }
                at += 1;
            }
            c if c.is_whitespace() || c == '\u{feff}' => at += 1,
            ';' => {
                if out.last() != Some(&Tk::End) {
                    out.push(Tk::End);
                }
                at += 1;
            }
            '{' => {
                out.push(Tk::Open);
                at += 1;
            }
            '}' => {
                out.push(Tk::Close);
                at += 1;
            }
            '=' => {
                out.push(Tk::Eq);
                at += 1;
            }
            '/' if chars.get(at + 1) == Some(&'/') => {
                while at < chars.len() && chars[at] != '\n' {
                    at += 1;
                }
            }
            '/' if chars.get(at + 1) == Some(&'*') => {
                let mut depth = 1;
                at += 2;
                while at < chars.len() && depth > 0 {
                    if chars[at] == '/' && chars.get(at + 1) == Some(&'*') {
                        depth += 1;
                        at += 2;
                    } else if chars[at] == '*' && chars.get(at + 1) == Some(&'/') {
                        depth -= 1;
                        at += 2;
                    } else {
                        at += 1;
                    }
                }
            }
            '/' if chars.get(at + 1) == Some(&'-') => {
                out.push(Tk::Skip);
                at += 2;
            }
            '\\' => {
                // A backslash that ends a line joins it to the next.
                at += 1;
                while at < chars.len() && chars[at] != '\n' && chars[at].is_whitespace() {
                    at += 1;
                }
                if chars.get(at) == Some(&'\n') {
                    at += 1;
                }
            }
            '"' => {
                at += 1;
                let mut text = String::new();
                while at < chars.len() && chars[at] != '"' {
                    if chars[at] == '\\' && at + 1 < chars.len() {
                        at += 1;
                        text.push(match chars[at] {
                            'n' => '\n',
                            't' => '\t',
                            'r' => '\r',
                            other => other,
                        });
                    } else {
                        text.push(chars[at]);
                    }
                    at += 1;
                }
                at += 1;
                out.push(Tk::Str(text));
            }
            'r' if matches!(chars.get(at + 1), Some('"' | '#')) && raw_open(&chars, at + 1).is_some() => {
                let (hashes, begins) = raw_open(&chars, at + 1).unwrap_or((0, at + 2));
                let mut end = begins;
                while end < chars.len() && !(chars[end] == '"' && (1..=hashes).all(|offset| chars.get(end + offset) == Some(&'#'))) {
                    end += 1;
                }
                out.push(Tk::Str(chars[begins..end.min(chars.len())].iter().collect()));
                at = end + 1 + hashes;
            }
            '(' => {
                // A type annotation, `(u8)5`: it is left out.
                while at < chars.len() && chars[at] != ')' {
                    at += 1;
                }
                at += 1;
            }
            _ => {
                let begins = at;
                while at < chars.len() && !chars[at].is_whitespace() && !matches!(chars[at], '{' | '}' | '=' | ';' | '"' | '(' | ')') {
                    if chars[at] == '/' && matches!(chars.get(at + 1), Some('/' | '*')) {
                        break;
                    }
                    at += 1;
                }
                if at == begins {
                    at += 1;
                } else {
                    out.push(Tk::Word(chars[begins..at].iter().collect()));
                }
            }
        }
    }
    out
}

/// `#"` of a raw string at `from`: how many `#` it opens with, and where its text begins.
fn raw_open(chars: &[char], from: usize) -> Option<(usize, usize)> {
    let mut hashes = 0;
    while chars.get(from + hashes) == Some(&'#') {
        hashes += 1;
    }
    (chars.get(from + hashes) == Some(&'"')).then_some((hashes, from + hashes + 1))
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Node {
    name: String,
    args: Vec<String>,
    props: Vec<(String, String)>,
    children: Vec<Node>,
}

struct Parser {
    tokens: Vec<Tk>,
    at: usize,
    nodes: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tk> {
        self.tokens.get(self.at)
    }

    /// Past the `}` of a block that was opened just before, whatever is inside.
    fn pass_block(&mut self) {
        let mut open = 1usize;
        while let Some(next) = self.peek() {
            match next {
                Tk::Open => open += 1,
                Tk::Close => open -= 1,
                _ => {}
            }
            self.at += 1;
            if open == 0 {
                break;
            }
        }
    }

    /// The nodes up to the `}` that ends the block (or the end of the text).
    fn block(&mut self, depth: usize) -> Vec<Node> {
        let mut out = Vec::new();
        let mut leave_next = false;
        while let Some(token) = self.peek().cloned() {
            match token {
                Tk::End => self.at += 1,
                Tk::Close => {
                    self.at += 1;
                    break;
                }
                Tk::Skip => {
                    leave_next = true;
                    self.at += 1;
                }
                Tk::Word(name) | Tk::Str(name) => {
                    self.at += 1;
                    self.nodes += 1;
                    if self.nodes > MOST_NODES {
                        self.at = self.tokens.len();
                        break;
                    }
                    let node = self.node(name, depth);
                    if !std::mem::take(&mut leave_next) {
                        out.push(node);
                    }
                }
                Tk::Eq | Tk::Open => {
                    // Something that is no node: a block with no name, or a stray sign. A block is passed over whole.
                    self.at += 1;
                    if token == Tk::Open {
                        self.pass_block();
                    }
                }
            }
        }
        out
    }

    /// What follows a node's name on its line: arguments, properties (`name=value`) and a block.
    fn node(&mut self, name: String, depth: usize) -> Node {
        let mut node = Node { name, ..Node::default() };
        let mut leave_next = false;
        while let Some(token) = self.peek().cloned() {
            match token {
                Tk::End | Tk::Close => break,
                Tk::Skip => {
                    leave_next = true;
                    self.at += 1;
                }
                Tk::Open => {
                    self.at += 1;
                    if depth >= MOST_DEPTH {
                        // Past what is read: the block is passed over by its braces.
                        self.pass_block();
                    } else {
                        let children = self.block(depth + 1);
                        if !std::mem::take(&mut leave_next) {
                            node.children = children;
                        }
                    }
                }
                Tk::Eq => self.at += 1,
                Tk::Word(first) | Tk::Str(first) => {
                    self.at += 1;
                    if self.peek() == Some(&Tk::Eq) {
                        self.at += 1;
                        let value = match self.peek().cloned() {
                            Some(Tk::Word(value) | Tk::Str(value)) => {
                                self.at += 1;
                                value
                            }
                            _ => String::new(),
                        };
                        if !std::mem::take(&mut leave_next) {
                            node.props.push((first, value));
                        }
                    } else if !std::mem::take(&mut leave_next) {
                        node.args.push(first);
                    }
                }
            }
        }
        node
    }
}

/// The nodes of a document, and whether it had more than `MOST_NODES` of them.
fn parse(text: &str) -> (Vec<Node>, bool) {
    let mut parser = Parser { tokens: lex(text), at: 0, nodes: 0 };
    let mut out = Vec::new();
    while parser.at < parser.tokens.len() {
        let before = parser.at;
        out.extend(parser.block(0));
        if parser.at == before {
            parser.at += 1;
        }
    }
    (out, parser.nodes > MOST_NODES || parser.tokens.len() >= MOST_TOKENS)
}

// ---- the keys ---------------------------------------------------------------------------------------------------------------------

/// A key of zellij's, as the file writes it: `Ctrl g`, `Alt Left`, `Alt +`, `F5`.
fn stroke_of(text: &str) -> Result<Stroke, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let Some((key, mods)) = words.split_last() else { return Err("It names no key".to_string()) };
    let mut stroke = Stroke::default();
    for word in mods {
        match keys::modifier(word) {
            Some(Ok(modifier)) => stroke.hold(modifier),
            Some(Err(why)) => return Err(why),
            None => return Err(format!("Cursio does not know the modifier {}", keys::shown(word))),
        }
    }
    stroke.key = keys::key_word(key)?;
    Ok(stroke)
}

/// What the actions of a bind come to: a command of Cursio's, or why there is none. `None` when the bind runs nothing.
fn actions_of(actions: &[Node]) -> Option<Result<&'static str, String>> {
    // A bind that goes back to the normal mode after its action is that action.
    let mut real: Vec<&Node> = actions.iter().collect();
    let goes_back = |node: &Node| node.name == "SwitchToMode" && node.args.first().is_some_and(|mode| mode.eq_ignore_ascii_case("normal"));
    if real.len() > 1 && real.last().is_some_and(|last| goes_back(last)) {
        real.pop();
    }
    match real.as_slice() {
        [] => None,
        [one] => Some(action_of(one)),
        _ => Some(Err("It runs more than one action in a row, and a key of Cursio runs one".to_string())),
    }
}

fn action_of(action: &Node) -> Result<&'static str, String> {
    match action.name.as_str() {
        "SwitchToMode" => {
            let mode = action.args.first().map_or("another mode", String::as_str);
            return Err(format!("It enters zellij's {} mode, and Cursio has no key modes", keys::shown(mode)));
        }
        "GoToTab" => {
            let number = action.args.first().and_then(|word| word.parse::<i64>().ok());
            return number.and_then(keys::tab_id).ok_or_else(|| "Cursio goes to a tab by its number from one to nine".to_string());
        }
        "NewPane" if action.args.is_empty() => {
            return Err("zellij puts the new pane where there is room, and Cursio splits to the right or below: set the one you want".to_string());
        }
        _ => {}
    }
    match keys::best(RULES, &action.name, &action.args) {
        Some(rule) => Ok(rule.ours),
        None => Err(tr_f!("Cursio has no command for {source}'s {name}", source = "zellij", name = keys::shown(&action.name))),
    }
}

/// The keys of a `config.kdl`.
pub fn keys(text: &str) -> KeyRead {
    let mut gather = Gather::default();
    let (nodes, too_many) = parse(text);
    if too_many {
        gather.note("The file has more entries than are read, and the rest are not");
    }
    let mut seen_move_or_tab = false;
    for keybinds in nodes.iter().filter(|node| node.name == "keybinds") {
        let clears = keybinds.props.iter().any(|(name, value)| name == "clear-defaults" && value == "true");
        gather.note(if clears {
            "The file clears zellij's own keys: only the keys it writes exist"
        } else {
            "The file keeps zellij's own keys beside its own: only the keys it writes are read"
        });
        for block in &keybinds.children {
            // The modes that the block's binds are for.
            let modes: Vec<String> = match block.name.as_str() {
                "shared" => vec!["normal".to_string()],
                "shared_among" => block.args.iter().map(|mode| mode.to_ascii_lowercase()).collect(),
                "shared_except" => {
                    if block.args.iter().any(|mode| mode.eq_ignore_ascii_case("normal")) {
                        Vec::new()
                    } else {
                        vec!["normal".to_string()]
                    }
                }
                other => vec![other.to_ascii_lowercase()],
            };
            for bind in &block.children {
                if bind.name != "bind" && bind.name != "unbind" {
                    continue;
                }
                for key in bind.args.iter().filter(|key| !key.trim().is_empty()) {
                    for mode in &modes {
                        let id = format!("{mode}:{}", key.to_ascii_lowercase());
                        if bind.name == "unbind" {
                            gather.unbind(&id);
                            continue;
                        }
                        let Some(outcome) = actions_of(&bind.children) else { continue };
                        let does = bind.children.iter().map(|action| format!("{} {}", action.name, action.args.join(" "))).collect::<Vec<_>>().join("; ");
                        let does = does.trim().to_string();
                        if mode != "normal" {
                            gather.add(id, KeyPlan::left(key, &does, format!("A key of zellij's {} mode, and Cursio has no key modes", keys::shown(mode))));
                            continue;
                        }
                        let plan = match (stroke_of(key), outcome) {
                            (Ok(stroke), Ok(command)) => match stroke.chord() {
                                Ok(word) => KeyPlan::mapped(key, &does, command, word),
                                Err(why) => KeyPlan::left(key, &does, why),
                            },
                            (Err(why), _) | (_, Err(why)) => KeyPlan::left(key, &does, why),
                        };
                        seen_move_or_tab |= bind.children.iter().any(|action| action.name == "MoveFocusOrTab") && plan.is_mapped();
                        gather.add(id, plan);
                    }
                }
            }
        }
    }
    if seen_move_or_tab {
        gather.note("zellij's MoveFocusOrTab also goes to the next tab at the edge; Cursio's key only moves between panes");
    }
    gather.finish()
}
