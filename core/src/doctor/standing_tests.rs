//! What the Diagnostics page tells (`standing.rs`, b2609): each agent by its version against the newest one Cursio knows and by the word for its hooks, the plugins as
//! `cursio plugin doctor` tells them, and the report that the page's button copies, which has the doctor's words, no secret, and the home folder as `~`. Nothing here reads
//! the computer or runs a program: what was found is given.

use super::standing::{AgentStanding, Hooks, Look, PluginLine, away, report_text, sample_look};
use crate::agents_health::{Found, Kind, Newest};
use crate::plugin_proto::{PluginStatus, PluginSummary};
use crate::update_check::give::{Give, Reason};
use crate::vendors::VendorId;
use crate::welcome::Standing as Is;

fn agent(id: VendorId, found: Found) -> AgentStanding {
    AgentStanding::of(id.spec(), &found, false)
}

fn here(version: &str, hooks: Option<Is>, update: Option<(&str, &str)>) -> Found {
    Found {
        here: true,
        version: Some(version.to_string()),
        hooks,
        update: update.map(|(installed, newest)| {
            let give = if crate::update_version::is_newer(installed, newest) { Give::Update } else { Give::Quiet(Reason::Nothing) };
            Newest { installed: installed.to_string(), newest: newest.to_string(), give }
        }),
        ..Found::default()
    }
}

#[test]
fn every_state_of_the_first_runs_reading_has_a_word_for_the_hooks_and_the_ones_that_need_a_look_are_told_apart() {
    let table = [
        (Is::Done, Hooks::Installed, "installed", false),
        (Is::Untrusted, Hooks::Silent, "silent", true),
        (Is::Some(6, 9), Hooks::Stale, "stale", true),
        (Is::Old, Hooks::Stale, "stale", true),
        (Is::Open, Hooks::Missing, "not installed", true),
        (Is::Itself, Hooks::Itself, "tells itself", false),
        (Is::Absent, Hooks::Absent, "not here", false),
        (Is::Trouble("cannot read it".to_string()), Hooks::Unreadable, "unreadable", true),
    ];
    for (standing, hooks, word, look) in table {
        assert_eq!(Hooks::of(&standing), hooks, "{standing:?}");
        assert_eq!(hooks.word(), word);
        assert_eq!(hooks.needs_a_look(), look, "{word}");
    }
    // What Cursio puts into pi and OpenCode is an extension and not hooks, and the row says the noun of each.
    // MENDED to the new words: the row is read by Settings and says how the hooks stand as the facts under it do (`out of date`, `not trusted yet`), where it said the report's `stale` and `silent`.
    assert_eq!(Hooks::Stale.phrase(false), "Hooks out of date");
    assert_eq!(Hooks::Silent.phrase(false), "Hooks not trusted yet");
    assert_eq!(Hooks::Installed.phrase(true), "Extension installed");
}

#[test]
fn the_row_of_an_agent_says_every_state_of_its_hooks_in_the_words_of_the_facts_under_it_and_not_in_the_reports() {
    let table = [
        (Hooks::Installed, "Hooks installed", "Extension installed"),
        (Hooks::Silent, "Hooks not trusted yet", "Extension not trusted yet"),
        (Hooks::Stale, "Hooks out of date", "Extension out of date"),
        (Hooks::Missing, "Hooks not installed", "Extension not installed"),
        (Hooks::Itself, "Tells Cursio by itself", "Tells Cursio by itself"),
        (Hooks::Absent, "No folder yet", "No folder yet"),
        (Hooks::Unreadable, "Settings file cannot be read", "Settings file cannot be read"),
    ];
    for (hooks, with_hooks, with_extension) in table {
        assert_eq!(hooks.phrase(false), with_hooks);
        assert_eq!(hooks.phrase(true), with_extension);
        // The report's words for a state (`silent`, `stale`, `tells itself`, `unreadable`) are a developer's, and a person does not read them in the row.
        for jargon in ["silent", "stale", "tells itself", "unreadable"] {
            assert!(!with_hooks.to_lowercase().contains(jargon) && !with_extension.to_lowercase().contains(jargon), "{with_hooks} says `{jargon}`");
        }
    }
}

#[test]
fn an_agent_is_told_by_its_version_against_the_newest_and_by_how_its_hooks_stand() {
    let claude = agent(VendorId::Claude, here("2.1.2", Some(Is::Some(6, 9)), Some(("2.1.2", "2.1.9"))));
    assert!(claude.here());
    assert_eq!(claude.name(), "Claude Code");
    assert_eq!(claude.hooks, Some(Hooks::Stale));
    assert_eq!(claude.hooks_phrase().as_deref(), Some("Hooks out of date"), "mended to the new words, as above");
    assert_eq!(claude.lines(), ["2.1.9 is out, you have 2.1.2", "Hooks are partly installed: 6 of 9"]);
    assert!(claude.needs_a_look());

    // The newest that Cursio knows is the version that runs: it says so, and a hook that is not trusted yet is silent.
    let codex = agent(VendorId::Codex, here("0.5.1", Some(Is::Untrusted), Some(("0.5.1", "0.5.1"))));
    assert_eq!(codex.hooks, Some(Hooks::Silent));
    assert_eq!(codex.lines()[0], "0.5.1 is the newest");
    assert!(codex.lines()[1].starts_with("Hooks are installed and not trusted yet"), "{:?}", codex.lines());
    assert!(codex.needs_a_look());

    // Nothing is told of the newest one before the check of updates has looked: the version is said with that.
    let quiet = agent(VendorId::Codex, here("0.5.1", Some(Is::Done), None));
    assert_eq!(quiet.lines()[0], "Version 0.5.1");
    assert_eq!(quiet.hooks, Some(Hooks::Installed));
    assert!(!quiet.needs_a_look(), "hooks in place and nothing newer known: nothing to look at");
    let unread = agent(VendorId::Codex, Found { here: true, ..Found::default() });
    assert_eq!(unread.lines()[0], "Version not known");
    assert_eq!(unread.hooks, None, "a look that did not read the hooks says nothing of them");
    assert_eq!(unread.hooks_phrase(), None);
}

#[test]
fn under_its_word_a_row_says_what_follows_from_the_hooks_and_not_how_they_stand_a_second_time() {
    // The row of the Diagnostics page has how the hooks stand for its word (`hooks_phrase`), so the sentence under it that began with the same state is left with what follows from it.
    // Where the word is a shorter name for a state that the sentence tells more of (`Hooks out of date` over `partly installed: 6 of 9`) the sentence stays whole, and the report
    // and `cursio doctor`, which have no word beside the lines, keep `lines` as it was.
    let table = [
        (Is::Open, true),
        (Is::Untrusted, true),
        (Is::Trouble("cannot read it".to_string()), true),
        (Is::Some(6, 9), false),
        (Is::Old, false),
        (Is::Done, false),
        (Is::Itself, false),
    ];
    for (standing, drops_the_state) in table {
        let row = agent(VendorId::Codex, here("0.5.1", Some(standing.clone()), Some(("0.5.1", "0.5.1"))));
        let (whole, under) = (row.lines(), row.lines_under_word());
        assert_eq!(whole[0], under[0], "the version is said the same under the word: {standing:?}");
        let note = row.health.fact(Kind::Hooks).note.clone();
        if matches!(standing, Is::Open) {
            // Hooks that are not installed are the word's alone: what follows from it is on the agent's own page, and a column of agents does not say it under every name.
            assert_eq!(under.len() + 1, whole.len(), "{standing:?}: {under:?} {whole:?}");
            assert!(whole.last().is_some_and(|line| line.ends_with(&note)), "{standing:?}: the whole lines still say it: {whole:?}");
            continue;
        }
        assert_eq!(whole.len(), under.len(), "no line goes, a sentence only loses what the word has said: {standing:?}");
        if drops_the_state {
            assert_eq!(under.last(), Some(&note), "{standing:?}: {under:?}");
            assert!(whole.last().is_some_and(|line| line.ends_with(&note) && line.len() > note.len()), "{standing:?}: the whole sentence is the state and then what follows: {whole:?}");
        } else {
            assert_eq!(under, whole, "{standing:?}");
        }
    }
    // A row with no word (the look did not read the hooks) is the whole of the lines too.
    let unread = agent(VendorId::Codex, Found { here: true, ..Found::default() });
    assert_eq!(unread.lines_under_word(), unread.lines());
}

#[test]
fn an_agent_that_is_not_on_the_computer_is_named_and_told_nothing_of() {
    let look = sample_look();
    let here_now: Vec<&str> = look.agents.iter().filter(|agent| agent.here()).map(AgentStanding::name).collect();
    assert_eq!(here_now, ["Claude Code", "Codex"]);
    let gone = away(&look);
    assert_eq!(gone.len(), VendorId::ALL.len() - 2, "every other card is named once: {gone:?}");
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    assert!(!gone.contains(&"Claude Code") && gone.contains(&"Grok Build"), "{gone:?}");
    assert!(look.agents.iter().filter(|agent| !agent.here()).all(|agent| agent.hooks.is_none() && !agent.needs_a_look()), "nothing is said of what is not here");
}

#[test]
fn a_plugin_is_told_as_the_plugin_doctor_tells_it_with_its_status_and_diagnosis() {
    let waiting = PluginSummary { id: "tidy".to_string(), name: "Tidy".to_string(), status: PluginStatus::NeedsApproval, ..PluginSummary::default() };
    let line = PluginLine::of(&waiting);
    assert_eq!((line.id.as_str(), line.title(), line.status.as_str(), line.ok), ("tidy", "Tidy", "needs approval", false));
    assert!(line.diagnosis.starts_with("needs approval: plugin.toml or the program it runs"), "{}", line.diagnosis);
    assert!(line.diagnosis.contains("cursio plugin enable tidy"), "the doctor's own advice: {}", line.diagnosis);
    let off = PluginSummary { id: "quiet".to_string(), ..PluginSummary::default() };
    let line = PluginLine::of(&off);
    assert_eq!((line.title(), line.status.as_str(), line.ok), ("quiet", "off", true), "a plugin with no name is told by its id");
    let running = PluginSummary { id: "busy".to_string(), status: PluginStatus::Running, ..PluginSummary::default() };
    assert_eq!(PluginLine::of(&running).diagnosis, "running");
}

#[test]
fn the_report_has_the_doctors_words_and_no_secret_and_writes_the_home_folder_as_a_tilde() {
    let look = sample_look();
    let hostile = [
        // What a plugin said when it stopped: a key that is the shape of a service's key, with a path in the person's home beside it.
        PluginLine {
            id: "leaky".to_string(),
            name: String::new(),
            status: "failed".to_string(),
            ok: false,
            diagnosis: "stopped after repeated failures (token sk-ant-api03-ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789; see /Users/zed/.config/cursio/leaky.log)".to_string(),
        },
        PluginLine { id: "tidy".to_string(), name: "Tidy".to_string(), status: "running".to_string(), ok: true, diagnosis: "running".to_string() },
    ];
    let text = report_text(&look, &hostile, true, "/Users/zed");
    // The header says what a report is first read for.
    assert!(text.starts_with("Cursio diagnostics\ncursio "), "{text}");
    assert!(text.contains("\nsystem macOS 15.1 (Darwin 24.1.0 arm64)\nmade 20231114T221320Z (UTC)\n"), "{text}");
    // The doctor's own words for each part.
    assert!(text.contains("Claude Code: 2.1.9 is out, you have 2.1.2; Hooks are partly installed: 6 of 9\n"), "{text}");
    assert!(text.contains("Codex: 0.5.1 is the newest; Hooks are installed and not trusted yet"), "{text}");
    assert!(text.contains("not on this computer: "), "{text}");
    assert!(text.contains("\nSession server\nrunning, with 3 panes\nfolder: ~/Library/Application Support/Cursio\n"), "{text}");
    assert!(text.contains("~/Library/Application Support/Cursio/window.log (13 KB)"), "{text}");
    assert!(text.contains("leaky: failed: stopped after repeated failures"), "{text}");
    assert!(text.contains("tidy: running: running\n"), "{text}");
    // No secret, and no person's name in a path: the key is taken out, and the home is a tilde.
    assert!(!text.contains("sk-ant"), "the key is gone: {text}");
    assert!(text.contains("<removed>"), "and it says that something was taken out: {text}");
    assert!(!text.contains("/Users/"), "the home folder is `~`: {text}");
    assert!(text.contains("~/.config/cursio/leaky.log"), "{text}");
    // Nothing of the environment: no variable of it is spelled out, and the house of the process is not named.
    for line in text.lines() {
        assert!(!line.contains("PATH=") && !line.contains("HOME=") && !line.contains("TOKEN") && !line.contains("API_KEY"), "{line}");
    }
}

#[test]
fn the_report_says_that_plugins_are_not_hosted_and_that_none_are_installed_where_that_is_so() {
    let look: Look = sample_look();
    assert!(report_text(&look, &[], true, "/Users/zed").ends_with("\nPlugins\nnone installed\n"));
    // A server that is older than the window tells nothing of plugins: a list it was given is not told as if it were true.
    let one = [PluginLine { id: "tidy".to_string(), name: String::new(), status: "running".to_string(), ok: true, diagnosis: "running".to_string() }];
    let text = report_text(&look, &one, false, "/Users/zed");
    assert!(text.ends_with("\nPlugins\nnot hosted by this session server\n"), "{text}");
    assert!(!text.contains("tidy"), "{text}");
}
