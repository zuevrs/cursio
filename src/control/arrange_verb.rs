//! `cursio pane split|focus|zoom|move|swap|resize` and `cursio tab rename`: the panes of a window arranged from a command line, by a script, or by an agent that started them.
//!
//! The arrangement (which tab a pane is in, how its tab is split, which pane is zoomed) is the window's, so nothing here can do the work: a line asks the session server
//! (`Request::Arrange`), which looks at who asks, offers the work to the windows (`server_arrange.rs`, `workspace/arrange.rs`) and answers with what the window did or why it
//! would not. What a line asks (`read`), which panes it means (`resolve`) and what the answer is printed as (`told`) are pure, so a test holds the words, the JSON and the
//! codes with no server and no window. A refusal whose words begin `refused:` is a rule (a person's setting, the power of an agent) and ends 5; a fact of the layout (no room,
//! nothing to move) is plain words and ends 2; a window that is not open to arrange in ends 3.

use super::*;
use crate::wire::{Arrange, Edge, Goes, READS_ARRANGE, Resizing, ZoomTo};

/// What is said where `pane` is given no verb, or one that it has not.
const SUBS: &str = "pane wants one of split, focus, zoom, move, swap or resize: cursio pane split [PANE] [--right|--left|--up|--down] [--run COMMAND] (`cursio pane --help` has the rest)";

/// The most steps one `resize --toward` takes: a step is a twentieth of the room of the split, so twenty cross all of it.
const MOST_STEPS: u32 = 20;

/// The smallest and the largest share of a tab that a split or a resize may ask for, in per cent. A pane keeps at least 140 points whatever is asked (the window says so when
/// that is what held a share back), so these only keep a typo (`--share 500`) from reaching a window.
const LEAST_PERCENT: u32 = 5;
const MOST_PERCENT: u32 = 95;

/// What these commands say to a server that was started by a build before them: that server cannot read the word and would hang up (it said no `arrange` in its welcome). That is
/// told in words, the server is not broken: it is old.
const OLDER_SERVER_FOR_ARRANGE: &str = "the session server was started by an older Cursio that does not know how to arrange panes. \
     Quit Cursio with \u{201c}Quit and End All Panes\u{201d} and open it again";

/// What they say when no window carried the work out: the tabs and the splits are a window's, and a session server that runs alone has none. It is no success to hide, so the
/// command ends 3, as `notify` does.
const NO_WINDOW_FOR_ARRANGE: &str = "no window is open to arrange panes in (the tabs and splits are a window's, and a session server with no window has none: \
     open Cursio on that computer, or quit it and open it again if it is an older build)";

/// The four flags that say a side, in the order that a refusal names them.
const SIDES: [(&str, Edge); 4] = [("--right", Edge::Right), ("--left", Edge::Left), ("--up", Edge::Up), ("--down", Edge::Down)];

/// What one line asked, before any pane is looked for: the panes are the words that were typed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    /// The pane the line is about as it was typed (a number, or a name): none where none was typed and the pane that the command runs in is meant.
    pane: Option<String>,
    what: Wants,
    /// Whether the answer is printed as JSON (`split` only: it is the one that makes something to name).
    json: bool,
}

/// What the line wants done.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Wants {
    /// A new pane at `edge` of the pane, running `input` (a line, without its Return) where there is one, called `name`, in `cwd`, taking `share` per cent.
    Split { edge: Edge, input: Option<String>, name: Option<String>, cwd: Option<String>, share: Option<u32>, same_folder: bool },
    Focus,
    Zoom(ZoomTo),
    Move(Place),
    /// The other pane of a swap, as it was typed.
    Swap { with: String },
    Resize(Resizing),
    /// The new name of the tab, or none to give it its own back.
    Rename { name: Option<String> },
}

/// Where `move` puts a pane, with the other pane as it was typed.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Place {
    Beside { other: String, edge: Edge },
    Alone,
}

/// The words after a verb that name one pane at most.
fn one_pane(sub: &str, args: &Args) -> Result<Option<String>, String> {
    match args.words.as_slice() {
        [] => Ok(None),
        [pane] => Ok(Some(pane.clone())),
        _ => Err(format!("pane {sub} takes one pane: cursio pane {sub} [PANE] ... (a name with a space in it is one word, in quotes)")),
    }
}

/// A share of a tab in per cent, as `30` or `30%`: whole, from 5 to 95.
fn percent(text: &str, flag: &str) -> Result<u32, String> {
    text.trim()
        .trim_end_matches('%')
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|share| (LEAST_PERCENT..=MOST_PERCENT).contains(share))
        .ok_or_else(|| format!("{flag} wants a whole number of per cent from {LEAST_PERCENT} to {MOST_PERCENT}, not {}", text.trim()))
}

/// A side as a word: `left`, `right`, `up` or `down` (`above` and `below` too).
fn side(word: &str) -> Result<Edge, String> {
    Edge::parse(word).ok_or_else(|| format!("{} is no side: left, right, up or down", word.trim()))
}

/// What the words after the verb ask. `sub` is the verb (`rename` is the one of `tab`).
fn read(sub: &str, rest: &[String]) -> Result<Asked, String> {
    let asked = |pane: Option<String>, what: Wants| Ok(Asked { pane, what, json: false });
    match sub {
        "split" => {
            let args = Args::read(rest, &["--right", "--left", "--up", "--down", "--same-folder", "--json"], &["--run", "--name", "--cwd", "--share"])?;
            let said: Vec<Edge> = SIDES.iter().filter(|(flag, _)| args.flag(&[*flag])).map(|(_, edge)| *edge).collect();
            if said.len() > 1 {
                return Err("a pane is split to one side: --right, --left, --up or --down".into());
            }
            let share = args.option(&["--share"]).map(|text| percent(text, "--share")).transpose()?;
            let typed_folder = args.option(&["--cwd"]).map(str::trim).filter(|typed| !typed.is_empty());
            let what = Wants::Split {
                edge: said.first().copied().unwrap_or(Edge::Right),
                input: args.option(&["--run"]).map(str::trim).filter(|line| !line.is_empty()).map(str::to_string),
                name: args.option(&["--name"]).map(str::to_string),
                cwd: typed_folder.and_then(|_| folder_given(&args, machine())),
                share,
                same_folder: args.flag(&["--same-folder"]),
            };
            Ok(Asked { pane: one_pane(sub, &args)?, what, json: args.flag(&["--json"]) })
        }
        "focus" => {
            let args = Args::read(rest, &[], &[])?;
            asked(one_pane(sub, &args)?, Wants::Focus)
        }
        "zoom" => {
            let args = Args::read(rest, &["--on", "--off"], &[])?;
            let to = match (args.flag(&["--on"]), args.flag(&["--off"])) {
                (true, true) => return Err("a pane is zoomed (--on) or put back (--off), not both".into()),
                (true, false) => ZoomTo::On,
                (false, true) => ZoomTo::Off,
                (false, false) => ZoomTo::Toggle,
            };
            asked(one_pane(sub, &args)?, Wants::Zoom(to))
        }
        "move" => {
            let args = Args::read(rest, &["--alone"], &["--beside", "--edge"])?;
            let beside = args.option(&["--beside"]).map(str::trim).filter(|word| !word.is_empty());
            let place = match (args.flag(&["--alone"]), beside) {
                (true, Some(_)) => return Err("a pane goes beside another pane (--beside OTHER) or into a tab of its own (--alone), not both".into()),
                (false, None) => return Err("pane move wants a place: cursio pane move [PANE] --beside OTHER [--edge SIDE], or --alone".into()),
                (true, None) if args.option(&["--edge"]).is_some() => return Err("--edge says which side of the other pane the pane goes to, so it goes with --beside".into()),
                (true, None) => Place::Alone,
                (false, Some(other)) => Place::Beside { other: other.to_string(), edge: args.option(&["--edge"]).map_or(Ok(Edge::Right), side)? },
            };
            asked(one_pane(sub, &args)?, Wants::Move(place))
        }
        "swap" => {
            let args = Args::read(rest, &[], &[])?;
            match args.words.as_slice() {
                [with] => asked(None, Wants::Swap { with: with.clone() }),
                [pane, with] => asked(Some(pane.clone()), Wants::Swap { with: with.clone() }),
                _ => Err("pane swap takes two panes: cursio pane swap [PANE] OTHER (the pane that the command runs in when only one is named)".into()),
            }
        }
        "resize" => {
            let args = Args::read(rest, &[], &["--toward", "--steps", "--width", "--height"])?;
            let size = match (args.option(&["--toward"]), args.option(&["--width"]), args.option(&["--height"])) {
                (Some(toward), None, None) => {
                    let steps = match args.option(&["--steps"]) {
                        None => 1,
                        Some(text) => text
                            .trim()
                            .parse::<u32>()
                            .ok()
                            .filter(|steps| (1..=MOST_STEPS).contains(steps))
                            .ok_or_else(|| format!("--steps wants a whole number from 1 to {MOST_STEPS}, not {}", text.trim()))?,
                    };
                    Resizing::Step { toward: side(toward)?, steps }
                }
                (None, Some(width), None) => Resizing::Share { wide: true, percent: percent(width, "--width")? },
                (None, None, Some(height)) => Resizing::Share { wide: false, percent: percent(height, "--height")? },
                (None, None, None) => return Err("pane resize wants a size: --toward SIDE [--steps N], or --width PERCENT, or --height PERCENT".into()),
                _ => return Err("say the size one way: --toward SIDE, --width PERCENT or --height PERCENT".into()),
            };
            if args.option(&["--steps"]).is_some() && !matches!(size, Resizing::Step { .. }) {
                return Err("--steps counts the steps of --toward, so it goes with --toward".into());
            }
            asked(one_pane(sub, &args)?, Wants::Resize(size))
        }
        "rename" => {
            let (pane, name) = super::tab_rename_words(rest)?;
            asked(pane, Wants::Rename { name })
        }
        other => Err(format!("pane {other}? {SUBS}")),
    }
}

/// What the line asks of the windows, with the panes it names found among `panes` (the server's list) and the pane that it means where it names none: `own`, the pane the command
/// runs in when the server knows it. A pane that is not there, or a name that is none or too many, is said before any window is asked.
fn resolve(asked: &Asked, panes: &[PaneInfo], own: Option<u32>) -> Result<Arrange, String> {
    let found = |word: &str| find(panes, word).map(|pane| pane.id);
    let subject = |how: &str| -> Result<u32, String> {
        match asked.pane.as_deref() {
            Some(word) => found(word),
            None => own.ok_or_else(|| {
                format!("which pane? name it: {how} (`cursio ps` lists them; this command runs in no pane of Cursio, so there is none to take)")
            }),
        }
    };
    Ok(match &asked.what {
        Wants::Split { edge, input, name, cwd, share, .. } => Arrange::Split {
            pane: subject("cursio pane split PANE ...")?,
            edge: *edge,
            // A line is typed with its Return, as `spawn --run` types it.
            input: input.as_ref().map(|line| format!("{line}\r")),
            name: name.clone(),
            cwd: cwd.clone(),
            share: *share,
        },
        Wants::Focus => Arrange::Focus { pane: subject("cursio pane focus PANE")? },
        Wants::Zoom(to) => Arrange::Zoom { pane: subject("cursio pane zoom PANE")?, to: *to },
        Wants::Move(place) => {
            let pane = subject("cursio pane move PANE ...")?;
            let goes = match place {
                Place::Alone => Goes::Alone,
                Place::Beside { other, edge } => {
                    let other = found(other)?;
                    if other == pane {
                        return Err("a pane cannot go beside itself".into());
                    }
                    Goes::Beside { pane: other, edge: *edge }
                }
            };
            Arrange::Move { pane, goes }
        }
        Wants::Swap { with } => {
            let pane = subject("cursio pane swap PANE OTHER")?;
            let with = found(with)?;
            if with == pane {
                return Err("a pane cannot change places with itself".into());
            }
            Arrange::Swap { pane, with }
        }
        Wants::Resize(size) => Arrange::Resize { pane: subject("cursio pane resize PANE ...")?, size: *size },
        Wants::Rename { name } => Arrange::RenameTab { pane: subject("cursio tab rename --pane PANE NAME...")?, name: name.clone() },
    })
}

/// Where the new pane of a split works, as the command line settled it before a pane was asked for: how it was placed (a Worktree of its own, or the Folder and why) and the folder that
/// it starts in where it shares one. `--json` says it with the keys of `spawn --json`, so that a script that reads standard output sees why a split went where it went.
#[derive(Debug)]
struct Settled {
    placed: Placed,
    folder: String,
}

/// What `--json` of `split` prints: the pane that was made (none where no window did it), how many windows carried the work out, what the window said of it, where the pane works and
/// why (`folder`, its `worktree` or none, whether it `shares_folder` and `why`: the keys and the words that `spawn --json` and `agent start --json` use, from the same `Placed::json`), and
/// the notes. The keys never depend on the data: where no pane was made, what says where it works is `null`.
fn arranged_json(pane: Option<u32>, windows: u32, said: Option<&str>, settled: Option<&Settled>, notes: &[String]) -> Value {
    let placement = pane.zip(settled).map(|(pane, settled)| settled.placed.json(pane, &settled.folder));
    let of = |key: &str| placement.as_ref().and_then(|placement| placement.get(key)).cloned().unwrap_or(Value::Null);
    json!({
        "pane": pane,
        "windows": windows,
        "said": said,
        "folder": of("folder"),
        "worktree": of("worktree"),
        "shares_folder": of("shares_folder"),
        "why": of("why"),
        "notes": notes,
    })
}

/// What the command says and ends with once the server has answered: the words for standard output, the lines for standard error, and the code.
#[derive(Debug, PartialEq, Eq)]
struct Told {
    out: Option<String>,
    lines: Vec<String>,
    code: i32,
}

/// What the answer of the server comes to. A window that did it says in `said` what it did; a split prints the number of the new pane alone (as `spawn` does) and puts what the
/// window said, and where the Worktree of a worker is, on the error stream as notes, which `--json` says in the document it prints instead (`arranged_json`: the notes and where the pane
/// works and why). With no window to arrange in the JSON (when asked for) is printed first, then the way out, and the code is 3. A refusal is the words of the server or the window,
/// which begin `refused:` when it is a rule.
fn told(what: &Arrange, reply: Reply, json: bool, settled: Option<&Settled>) -> Result<Told, String> {
    let (windows, pane, said) = match reply {
        Reply::Arranged { windows, pane, said } => (windows, pane, said),
        Reply::Error { message, .. } => return Err(message),
        _ => return Err("the server answered something else".into()),
    };
    let pretty = |value: Value| serde_json::to_string_pretty(&value).unwrap_or_default();
    if windows == 0 {
        return Ok(Told { out: json.then(|| pretty(arranged_json(None, 0, None, None, &[]))), lines: vec![format!("cursio: {NO_WINDOW_FOR_ARRANGE}")], code: 3 });
    }
    let notes = |pane: u32| settled.map(|settled| settled.placed.words(pane)).unwrap_or_default();
    if let Arrange::Split { .. } = what {
        let made = pane.ok_or("the server told no pane for the split")?;
        if json {
            return Ok(Told { out: Some(pretty(arranged_json(Some(made), windows, said.as_deref(), settled, &notes(made)))), lines: Vec::new(), code: 0 });
        }
        let lines = said.iter().cloned().chain(notes(made)).map(|note| format!("note: {note}")).collect();
        return Ok(Told { out: Some(made.to_string()), lines, code: 0 });
    }
    let first = what.panes().first().copied().unwrap_or_default();
    let words = said.unwrap_or_else(|| format!("pane {first}: {} done", what.verb()));
    Ok(Told { out: Some(words), lines: Vec::new(), code: 0 })
}

/// A split whose `--run` starts a worker that may write is placed as `spawn` places it: in a Worktree of its own, from a Manager in a git repository, unless `--same-folder` says the
/// Folder. The command line judges it here, before a pane is asked for, because it is the one that knows the Folder as the person typed it and can make the Worktree; the server
/// starts the pane there. A line that is no agent's, or no line, shares the Folder as a shell does, and `spawn` says it the same way (`Why::Person`). Where the placement moved the start
/// the arrangement is told the folder and the name. What is not a split settles nothing.
fn place_split(what: &mut Arrange, same_folder: bool, caller: Option<u32>, panes: &[PaneInfo]) -> Result<Option<Settled>, String> {
    let Arrange::Split { pane, input, name, cwd, .. } = what else { return Ok(None) };
    // Where the new pane starts when nothing moves it: the folder that was said, else the folder of the pane that is split.
    let folder = cwd.clone().or_else(|| panes.iter().find(|candidate| candidate.id == *pane).and_then(|target| target.cwd.clone())).unwrap_or_default();
    let Some(line) = input else { return Ok(Some(Settled { placed: Placed::Shares(helper_worktree::Why::Person), folder })) };
    let command = line.trim_end_matches('\r').to_string();
    let config = Config::load().0;
    let agent = helper_worktree::agent_word(&command);
    let called = Called { name: name.as_deref(), agent: agent.as_deref(), ..Called::default() };
    let placed = placer_for(&config, caller, same_folder, &folder).place(&command, &called)?;
    if let Some(inside) = placed.start_in() {
        *cwd = Some(inside.to_string_lossy().into_owned());
        *name = placed.named(name.take());
    }
    Ok(Some(Settled { placed, folder }))
}

/// Asks the server to have the work done, and prints what came of it (`Request::Arrange`). `from` is the pane the command runs in, as the environment says it, and `agent` that the
/// MCP server runs it for an agent whatever its pane is: the server reads both to say whose panes it may arrange, never the command line.
fn send(asked: Asked) -> Done {
    let caller = env_pane();
    let splits = matches!(asked.what, Wants::Split { .. });
    if let Wants::Split { input, .. } = &asked.what {
        check_machine_parent_caps(caller)?;
        check_machine_power(caller, input.as_deref().as_slice())?;
    }
    let mut line = connect(false)?;
    if !line.serves(READS_ARRANGE) {
        return Err(OLDER_SERVER_FOR_ARRANGE.into());
    }
    let panes = panes_of(&mut line)?;
    let own = mine().filter(|own| panes.iter().any(|pane| pane.id == *own));
    let mut what = resolve(&asked, &panes, own)?;
    let settled = match &asked.what {
        Wants::Split { same_folder, .. } => place_split(&mut what, *same_folder, caller, &panes)?,
        _ => None,
    };
    let agent = std::env::var(CALLER_VARIABLE).is_ok_and(|value| value == CALLER_IS_AGENT);
    let answered = line.call(&Request::Arrange { what: what.clone(), from: mine(), agent }).map_err(io).and_then(|reply| told(&what, reply, asked.json, settled.as_ref()));
    match answered {
        Ok(said) if said.code == 0 => {
            print_told(&said);
            Ok(0)
        }
        other => {
            // A pane that was not made leaves no Worktree behind.
            if splits && let Some(settled) = &settled {
                put_away_placed(std::slice::from_ref(&settled.placed));
            }
            let said = other?;
            print_told(&said);
            Ok(said.code)
        }
    }
}

fn print_told(said: &Told) {
    if let Some(out) = &said.out {
        println!("{out}");
    }
    for line in &said.lines {
        eprintln!("{line}");
    }
}

/// `cursio pane split|focus|zoom|move|swap|resize ...`.
pub(super) fn pane(rest: &[String]) -> Done {
    let Some((sub, rest)) = rest.split_first() else { return Err(SUBS.into()) };
    if !matches!(sub.as_str(), "split" | "focus" | "zoom" | "move" | "swap" | "resize") {
        return Err(format!("pane {sub}? {SUBS}"));
    }
    send(read(sub, rest)?)
}

/// `cursio tab rename [--pane PANE] NAME...` (or `--clear`).
pub(super) fn tab_rename(rest: &[String]) -> Done {
    send(read("rename", rest)?)
}

#[cfg(test)]
mod tests;
