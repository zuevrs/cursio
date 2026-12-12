//! `cursio library import`: what the agents have, listed, and taken into the library only for what a pick names.
//!
//! With no pick it only reads: it lists what each agent has of commands (the library's prompts), skills and servers, and says how to pick. A pick is a kind and
//! a name as the list says them (`skill pdf`), taken from the one agent that has it (`--agent` says where to look when more than one does). What is taken in is
//! a copy in the library's own folder: the agent's folder is left as it is. `--give AGENT` then links the picked skills into that agent's folder, the one thing
//! here that writes outside the library, and `--dry-run` says every file either would write and writes none.

use super::*;
use crate::library_import::{Offer, Pick};

/// The picks that follow `import`: pairs of a kind and a name, each once, by the name the library keeps it under.
fn picks_of(opts: &Opts) -> Result<Vec<Pick>, (i32, String)> {
    let words = opts.words.get(1..).unwrap_or_default();
    if words.len() % 2 != 0 {
        return usage("pick what to take in as a kind and a name: skill NAME, prompt NAME or server NAME (cursio library --help)");
    }
    let mut picks: Vec<Pick> = Vec::new();
    for pair in words.chunks(2) {
        let kind = Kind::parse(&pair[0]).map_or_else(|| usage(format!("say prompt, skill or server, not `{}`", pair[0])), Ok)?;
        let name = crate::library::sanitize_name(&pair[1]);
        if name.is_empty() {
            return usage(format!("`{}` is not a name the library keeps", pair[1]));
        }
        let pick = Pick { kind, name };
        if !picks.contains(&pick) {
            picks.push(pick);
        }
    }
    Ok(picks)
}

/// What an agent offers, as the words of a pick: the same words that take it in.
fn found_in(offer: &Offer) -> Vec<String> {
    offer.everything().iter().map(|pick| format!("{} {}", pick.kind.word(), pick.name)).collect()
}

/// The agents are listed, and nothing is taken in, written or touched.
fn show_offers(offers: &[Offer], opts: &Opts, said: &mut Said) -> Done {
    if opts.has("--json") {
        let agents: Vec<Value> =
            offers.iter().map(|offer| json!({ "agent": offer.agent.word(), "found": found_in(offer), "notes": offer.notes, "lines": Vec::<Value>::new() })).collect();
        said.line(json!({ "dry_run": opts.has("--dry-run"), "agents": agents, "ok": true }).to_string());
        return Ok(0);
    }
    for offer in offers {
        let found = found_in(offer);
        said.line(format!("{}: {} found", offer.agent.title(), found.len()));
        for pick in offer.everything() {
            let at = offer.skills.iter().find(|skill| pick.kind == Kind::Skill && skill.name == pick.name);
            said.line(format!("  {} {}{}", pick.kind.word(), pick.name, at.map(|skill| format!("  ({})", crate::install::shown(&skill.path))).unwrap_or_default()));
        }
        for note in &offer.notes {
            said.line(format!("  ({note})"));
        }
    }
    said.line("nothing is taken in until you pick what: cursio library import skill NAME [prompt NAME] [server NAME] [--agent NAME] [--give AGENT] [--dry-run]");
    Ok(0)
}

/// What became of one pick.
struct Took {
    pick: Pick,
    from: Option<Agent>,
    lines: Vec<Line>,
}

fn lines_json(lines: &[Line]) -> Vec<Value> {
    lines.iter().map(|line| json!({ "text": line.text, "bad": line.bad })).collect()
}

fn titles(offers: &[&Offer]) -> String {
    offers.iter().map(|offer| offer.agent.title()).collect::<Vec<_>>().join(" and ")
}

pub(super) fn import(library: &Library, folders: &Folders, opts: &Opts, said: &mut Said) -> Done {
    let dry = opts.has("--dry-run");
    let explicit = !opts.all("--agent").is_empty();
    let picks = picks_of(opts)?;
    let gives = agents_named(opts.all("--give"))?;
    if picks.is_empty() && !gives.is_empty() {
        return usage("--give goes with a pick: cursio library import skill NAME --give AGENT");
    }
    let mut offers: Vec<Offer> = Vec::new();
    for agent in agents_of(opts)? {
        if explicit || folders.here(agent) {
            offers.push(library_import::scan(agent, folders, library));
        }
    }
    if picks.is_empty() {
        return show_offers(&offers, opts, said);
    }

    // A pick is taken from the one agent that has it as a thing of its own; where two do, which one is for the person to say.
    let mut took: Vec<Took> = Vec::new();
    for pick in &picks {
        let label = format!("{} {}", pick.kind.word(), pick.name);
        let having: Vec<&Offer> = offers.iter().filter(|offer| offer.holds(pick).is_some()).collect();
        let own: Vec<&Offer> = having.iter().copied().filter(|offer| offer.holds(pick) == Some(false)).collect();
        let (from, lines) = match own.as_slice() {
            [] if having.is_empty() => (None, vec![Line::failed(format!("{label}: none of the agents looked in has it"))]),
            [] => (None, vec![Line::failed(format!("{label}: is a link into the library already"))]),
            [offer] => {
                let one = std::slice::from_ref(pick);
                let lines = if dry { library_import::would_adopt(library, offer, one) } else { library_import::adopt(library, offer, one) };
                (Some(offer.agent), lines)
            }
            many => (None, vec![Line::failed(format!("{label}: {} have it: say which with --agent", titles(many)))]),
        };
        took.push(Took { pick: pick.clone(), from, lines });
    }

    // What was taken (or would be) is what is given on; a skill only, for it is the one thing that is a link in an agent's folder.
    let done: Vec<&Took> = took.iter().filter(|each| each.from.is_some() && !each.lines.iter().any(|line| line.bad)).collect();
    let skills: Vec<String> = done.iter().filter(|each| each.pick.kind == Kind::Skill).map(|each| each.pick.name.clone()).collect();
    let mut told: Vec<Told> = Vec::new();
    let mut notes: Vec<Line> = Vec::new();
    if !gives.is_empty() {
        for each in done.iter().filter(|each| each.pick.kind != Kind::Skill) {
            let word = each.pick.kind.word();
            notes.push(Line::said(format!("{word} {}: is given to an agent with cursio library install {word} {} --agent NAME", each.pick.name, each.pick.name)));
        }
        if !skills.is_empty() {
            // One agent after the other, each planned when the one before is done, as `install` does: OpenCode reads Claude Code's folder as well.
            for &agent in &gives {
                let pending: &[String] = if dry { &skills } else { &[] };
                let plan = library_skills::skills_plan_with(library, agent, folders, &skills, false, pending);
                let files = plan.touches();
                let lines = if dry { plan.text() } else { library_skills::apply(&plan) };
                told.push(Told { agent, lines, files });
            }
        }
    }

    let mut files: Vec<std::path::PathBuf> = Vec::new();
    if dry {
        files.extend(done.iter().map(|each| library_import::written_for(library, &each.pick)));
        files.extend(told.iter().flat_map(|item| item.files.iter().cloned()));
    }
    let bad = took.iter().any(|each| each.lines.iter().any(|line| line.bad)) || told.iter().any(|item| item.lines.iter().any(|line| line.bad));
    if opts.has("--json") {
        let picked: Vec<Value> = took
            .iter()
            .map(|each| json!({ "kind": each.pick.kind.word(), "name": each.pick.name, "from": each.from.map(Agent::word), "lines": lines_json(&each.lines) }))
            .collect();
        let gave: Vec<Value> =
            told.iter().map(|item| json!({ "agent": item.agent.word(), "lines": lines_json(&item.lines), "files": paths_json(&item.files) })).collect();
        said.line(json!({ "dry_run": dry, "picked": picked, "gave": gave, "notes": lines_json(&notes), "files": paths_json(&files), "ok": !bad }).to_string());
        return Ok(i32::from(bad));
    }
    if dry {
        said.line("dry run: nothing was taken in, and nothing of the agents' was touched");
    }
    let say = |said: &mut Said, line: &Line| said.line(format!("{}{}", if line.bad { "! " } else { "" }, line.text));
    for each in &took {
        each.lines.iter().for_each(|line| say(said, line));
    }
    for item in &told {
        item.lines.iter().for_each(|line| say(said, line));
    }
    notes.iter().for_each(|line| say(said, line));
    if dry {
        say_files(said, files.iter());
    }
    Ok(i32::from(bad))
}
