//! What the repository must not carry: the workshop's files and the workshop's words (`fix291_repo_has_no_workshop_files` and `fix296_workshop_words_out_of_the_repo`, the owner's A678 of 2026-11-09).
//!
//! The workshop is the folder `.par` of the workspace ABOVE this repository: the tools of whoever runs the builds, the scripts of the checks, the notes and the run folders. It is not in git. On
//! 2026-10-29 one commit (`7ea08996a`) put a script of it into the repository, and it stayed there eleven days, because nothing looked at what the tree HOLDS under that name (`tree_tests` looks at
//! build folders and big files). The repository is read by strangers one day. They have no workshop, so a comment that says "see <a path of the workshop>" tells them nothing, and a line that says
//! what one role of the workshop does names a person that they do not have. Two tests, with no switch:
//! - `no_tracked_path_is_a_workshop_file`: a tracked path whose first part is `.par` is a fault; the way out is to keep the file in the run folder and to `git rm --cached` it from the commit.
//! - `no_line_names_a_tool_of_the_workshop_but_in_the_places_of_the_product`: the tracked text of `src`, `docs`, `release`, `.github` and `README.md` is read line by line, and a line that carries one of
//!   the five words below must stand in a place of the table `PRODUCT_PLACES`, which says how many such lines the place has and why they are the product's own. A line that is not in the table is a
//!   fault, and so is a row that has more lines than its place has: the table only goes down.
//!
//! The five words are those of the count that fix291 made, copied here as rules and not called: the path of the workshop with its slash, the name of the file of rules that the workshop's agents read, the
//! role that runs the merges, the build machine and the maintainer's own laptop. The last three are matched without regard to case and as whole words at the start (a longer word that
//! only begins like the build machine is not it). They are built from pieces so that this file, which is read by its own test like every other, does not carry them itself.
//!
//! Both tests are skipped where there is no `git`, no git folder (a source archive) or no way to start git, and say so.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

const THE_PATH: &str = concat!(".pa", "r/");
const THE_RULES_FILE: &str = concat!("AGENTS", ".md");
const THE_ROLE: &str = concat!("orchestr", "ator");
const THE_BUILD_MACHINE: &str = concat!("the m", "ini");
const THE_LAPTOP: &str = concat!("the lap", "top");

/// Where a stranger reads: the folders of the product and its documents, and the README.
fn strangers_read(path: &str) -> bool {
    path == "README.md" || ["src/", "core/", "crates/", "testkit/", "docs/", "release/", ".github/"].iter().any(|folder| path.starts_with(folder))
}

/// The folders that hold recordings of what real agents wrote, byte for byte (a scrub of a recording takes out a person's paths and secrets and nothing else). The name that an agent gives the file of
/// rules that it reads is the agent's own word for its own file, and the recordings of more agents come with every pack that tests one, so it is not counted there: a recording is read for the other
/// four words only, and a note that stands beside one (`.md`) is read like any text.
const RECORDINGS: &[&str] = &["core/src/acp/tests/captures/", "core/src/acp/tests/real_signed_out/", "core/src/acp/tests/wires/", "core/src/vendors/real_screens/", "core/src/vendors/traces/"];

/// Whether `path` is a recording (`RECORDINGS`).
fn is_a_recording(path: &str) -> bool {
    RECORDINGS.iter().any(|folder| path.starts_with(folder)) && !path.ends_with(".md")
}

/// Whether `needle` stands in `lowered` at the start of a word, and, with `whole`, ends a word too (the way a word is `\w+`: letters, digits and `_`).
fn has_word(lowered: &str, needle: &str, whole: bool) -> bool {
    let in_word = |c: char| c.is_alphanumeric() || c == '_';
    lowered.match_indices(needle).any(|(at, found)| {
        let before = lowered[..at].chars().next_back();
        let after = lowered[at + found.len()..].chars().next();
        !before.is_some_and(in_word) && (!whole || !after.is_some_and(in_word))
    })
}

/// Whether the line names the workshop: the path and the file of rules as they are written, the three words of prose without regard to case. In a recording (`recorded`) the file of rules is not
/// counted: it is what the agent said.
fn names_the_workshop(line: &str, recorded: bool) -> bool {
    if line.contains(THE_PATH) || (!recorded && line.contains(THE_RULES_FILE)) {
        return true;
    }
    let lowered = line.to_lowercase();
    has_word(&lowered, THE_ROLE, false) || has_word(&lowered, THE_BUILD_MACHINE, true) || has_word(&lowered, THE_LAPTOP, true)
}

/// The tracked paths that git lists for `selection` (from the root of the repository, `-z` so that no name is quoted), with the root; `None`, after a line that says why, where git cannot say.
fn tracked(selection: &[&str]) -> Option<(PathBuf, Vec<String>)> {
    let Some(binary) = crate::disk::git() else {
        println!("SKIPPED: git is not here");
        return None;
    };
    let root = crate::testkit::tree::root().to_path_buf();
    if !root.join(".git").exists() {
        println!("SKIPPED: {} has no git folder", root.display());
        return None;
    }
    // `ls-files` reads the index and asks for no identity; the settings of whoever runs the test and the variables that would point git at another repository are left out.
    let mut command = Command::new(binary);
    crate::testkit::git::hermetic(&mut command);
    let Ok(ran) = command.arg("-C").arg(&root).args(["ls-files", "-z", "--"]).args(selection).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE").output() else {
        println!("SKIPPED: git could not be started in {}", root.display());
        return None;
    };
    if !ran.status.success() {
        println!("SKIPPED: git could not list the files of {}", root.display());
        return None;
    }
    let names = String::from_utf8_lossy(&ran.stdout).split('\0').filter(|name| !name.is_empty()).map(str::to_string).collect();
    Some((root, names))
}

#[test]
fn no_tracked_path_is_a_workshop_file() {
    let Some((_, listed)) = tracked(&[".par"]) else {
        return;
    };
    assert!(
        listed.is_empty(),
        "a path under the folder of the workshop is a workshop file: it belongs to the workspace folder above the repository, not to the product\n{}\n`git rm --cached PATH` takes it out of the commit and keeps it on the disk",
        listed.join("\n")
    );
}

/// The places of the product where a line may name one of the five words, as `(place, lines, why)`. A place is one file, or a folder when it ends with `/` (its files are counted together). The count
/// is how many lines of the place carry a word, not how many words. It only goes down: a line that is mended takes the row down with it, and a row that is empty goes. A new line is never put in.
/// Nearly all of them are one word of the product, the file of rules that an agent reads in a project (the Customize page, the agent sheet, the note that it changed and the card of each agent say which
/// agent reads which file), so that a stranger finds what is said of it in the place of the agent it is about.
const PRODUCT_PLACES: &[(&str, usize, &str)] = &[
    // Mended to the new fact, one line less each (the settings sheet of a card no longer carries a sentence of its own that says which rules file the agent reads: its `rules_hint` was drawn by no page and is
    // gone, and the Customize slice and the sheet's list of files still name them): `agent_sheet/newer_cards_tests.rs` and the cards of Antigravity, Claude Code, Codex, Cursor Agent, Devin, Droid, Grok, Hermes Agent, OpenCode and pi.
    ("docs/REFERENCE.md", 1, "the manual names the rules files that a Thread watches for a change"),
    ("core/src/acp/engine/instructions.rs", 2, "the list of the rules files that a session watches"),
    ("core/src/acp/tests/failures_told.rs", 1, "the text that pi prints at its start lists the rules file it read"),
    ("core/src/acp/tests/instruction_files.rs", 58, "the tests of the note that a rules file changed write and name that file"),
    ("core/src/agent_sheet/newer_cards_tests.rs", 12, "the tests of the settings sheets of Droid, Devin, Grok and Hermes Agent: the rules files that each reads, and the files that the tests make"),
    ("core/src/agent_sheet/test_home.rs", 1, "a project with a rules file, for the agent sheet's tests"),
    ("core/src/agent_sheet/tests.rs", 25, "the agent sheet says which rules file each agent reads, and its tests make the files"),
    ("core/src/chat/instruction_note_tests.rs", 13, "the words of the note that a rules file changed"),
    ("core/src/chat/new_tab_note_tests.rs", 1, "a note that a rules file changed is not the note of a new tab"),
    ("src/chat_ui/window_tests/instruction_note.rs", 1, "the words of the note that a rules file changed, in the window"),
    ("core/src/checkpoint/visible_tests.rs", 22, "an undo must not put back an older rules file that an agent had read: the project's file is that one"),
    ("core/src/customize.rs", 2, "the Customize page names a rule by its file"),
    ("core/src/customize/tests.rs", 5, "the Customize page's tests make a project's rules file"),
    ("src/gitignore_tests.rs", 3, "the test of the ignore file names the folder that it keeps out of the repository"),
    ("core/src/handoff.rs", 2, "the opening lines of a session that are not the person's words: an agent's paste of the rules file"),
    ("core/src/library.rs", 2, "a project's rules file is one of the places that the library reads"),
    ("src/machines.rs", 1, "the icon of a computer says whether it is a server or a laptop"),
    ("src/palette.rs", 2, "the search words of the two commands that make a Manager (one of an agent that is there, one of a new Thread) hold the other names of that role"),
    ("core/src/sessions.rs", 4, "what an agent pastes as a first message is not the title of a session: the rules file is one such paste"),
    ("core/src/sessions/prompts.rs", 1, "what an agent pastes in the place of words: the rules file is one such paste"),
    ("core/src/sessions/tail_tests.rs", 1, "a first line that is an agent's paste of the rules file is not a person's words"),
    ("src/settings_ui/customize/empty.rs", 2, "the empty Customize page says which agent reads which rules file"),
    ("src/tree_tests.rs", 6, "the rule that a folder of build results is not tracked names that folder, in its code and its test data"),
    ("core/src/vendors/antigravity.rs", 3, "a fact about the agent: which rules files it reads"),
    ("core/src/vendors/antigravity_files_tests.rs", 3, "the tests of that fact: the rules files that its Customize page lists"),
    ("core/src/vendors/antigravity_slices_tests.rs", 1, "the test of its settings sheet: how many rules files it reads"),
    ("core/src/vendors/claude.rs", 3, "a fact about the agent: which rules file it reads, and in what order"),
    ("core/src/vendors/codex.rs", 4, "a fact about the agent: which rules file it reads, and in what order"),
    ("core/src/vendors/cursor.rs", 1, "a fact about the agent: which rules file it reads"),
    ("core/src/vendors/customize.rs", 3, "the places that several agents read, of which the rules file of a project is one"),
    ("core/src/vendors/customize_tests.rs", 6, "which agent reads the rules file of a project and which does not, and the files that a stand-in home lays for dsh to read"),
    // Mended to the new fact (the settings sheets of Devin, Droid, Grok and Hermes Agent): the sheet of a card names the rules files that its Customize slice lists, and says in a line what the agent reads.
    ("core/src/vendors/devin.rs", 2, "a fact about the agent: which rules files it reads (its Customize slice and its settings sheet)"),
    ("core/src/vendors/devin_files_tests.rs", 3, "the tests of that fact: the rules files that its Customize page lists"),
    ("core/src/vendors/droid.rs", 3, "a fact about the agent: which rules files it reads (its Customize slice and its settings sheet)"),
    ("core/src/vendors/droid_slices_tests.rs", 4, "the tests of that fact: the rules files that its Customize page lists"),
    ("core/src/vendors/dsh.rs", 1, "a fact about the agent: which rules files it reads"),
    ("core/src/vendors/grok.rs", 1, "a fact about the agent: which rules file it reads (its settings sheet)"),
    ("core/src/vendors/hermes.rs", 1, "a fact about the agent: which rules files it reads (its settings sheet)"),
    ("core/src/vendors/hermes_tests/home.rs", 2, "the tests of that fact: the rules files that its Customize page lists"),
    ("core/src/vendors/opencode.rs", 5, "a fact about the agent: which rules file it reads, and in what order"),
    ("core/src/vendors/pi.rs", 6, "a fact about the agent: which rules file it reads, and in what order"),
    ("core/src/vendors/rules_file.rs", 2, "a fact about the agent: which rules file Codex reads, and the test that says it"),
    ("core/src/vendors/settings_sheet.rs", 1, "the rules file that every agent that reads it has in a project"),
    ("src/workspace/card/preview/front_matter_tests.rs", 1, "a rules file with a header, shown as a page"),
    ("src/workspace/card/preview/lines.rs", 1, "a rules file with a header, shown as a page: the code that draws it"),
];

#[test]
fn no_line_names_a_tool_of_the_workshop_but_in_the_places_of_the_product() {
    let Some((root, names)) = tracked(&[]) else {
        return;
    };
    // What each tracked text file of the places that strangers read says: the lines (number and text) that name the workshop.
    let mut found: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
    for name in names.iter().filter(|name| strangers_read(name)) {
        let Ok(bytes) = std::fs::read(root.join(name)) else {
            continue; // listed and gone from the disk, or a folder behind a link: nothing to read
        };
        if bytes[..bytes.len().min(8192)].contains(&0) {
            continue; // a picture, a font, a recording: not text
        }
        let text = String::from_utf8_lossy(&bytes);
        let recorded = is_a_recording(name);
        let lines: Vec<(usize, String)> = text.lines().enumerate().filter(|(_, line)| names_the_workshop(line, recorded)).map(|(at, line)| (at + 1, crate::graphemes::head(line.trim(), 140).to_string())).collect();
        if !lines.is_empty() {
            found.insert(name.clone(), lines);
        }
    }
    let row_of = |name: &str| PRODUCT_PLACES.iter().position(|(place, _, _)| name == *place || (place.ends_with('/') && name.starts_with(place)));
    let mut counted = vec![0usize; PRODUCT_PLACES.len()];
    let mut faults = Vec::new();
    for (name, lines) in &found {
        match row_of(name) {
            Some(row) => counted[row] += lines.len(),
            None => faults.extend(lines.iter().map(|(at, text)| format!("{name}:{at}: {text}"))),
        }
    }
    for (row, (place, allowed, why)) in PRODUCT_PLACES.iter().enumerate() {
        let (here, allowed) = (counted[row], *allowed);
        if here > allowed {
            faults.push(format!("{place} has {here} such lines and its row allows {allowed} ({why}); the lines are:"));
            for (name, lines) in found.iter().filter(|(name, _)| row_of(name) == Some(row)) {
                faults.extend(lines.iter().map(|(at, text)| format!("    {name}:{at}: {text}")));
            }
        } else if here < allowed {
            faults.push(format!("{place} has {here} such lines and its row says {allowed}: take the row down to {here} (the table only goes down), or out when it is 0"));
        }
    }
    assert!(
        faults.is_empty(),
        "the repository is read by strangers: say the reason, name no tool of ours\n{}",
        faults.join("\n")
    );
}
