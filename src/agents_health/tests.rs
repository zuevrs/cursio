//! The six facts of each agent: judged from what was found (a table over every card), and found in a home that a test made. No agent is run:
//! the program that a test stages leaves a mark when it is run, and the test looks for the mark.

use super::found;
// `Where`, `AgentLook` and `Path` are read only by `on_disk`, which stages a program in a home and is for a Unix only, so they are imported there only.
#[cfg(unix)]
use super::found::Where;
use super::*;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::update_check::agents::AgentLook;
use crate::update_check::give::{Cause, Give, Reason, Source};
use crate::vendors::{self, VendorId};
use crate::welcome::Standing as Hooks;
#[cfg(unix)]
use std::path::Path;

fn cards() -> Vec<&'static VendorSpec> {
    vendors::all().iter().map(|id| id.spec()).collect()
}

/// What a computer that has everything of this card in place is found to have.
fn fine(card: &VendorSpec) -> Found {
    let pin = adapters::known().into_iter().find(|adapter| adapter.name == card.key).and_then(|adapter| adapter.pin);
    Found {
        here: true,
        broken: None,
        version: Some("1.2.3".into()),
        place: None,
        signed_in: Some(true),
        no_sign_in_needed: false,
        hooks: Some(if card.hooks.is_some() { Hooks::Done } else { Hooks::Itself }),
        adapter: Some(AdapterFound { disk: OnDisk::Installed { version: pin.or(Some("1.0.0".into())), trial: false }, cached: None }),
        sessions: Some(Sessions::Counted { n: 3, more: false }),
        update: Some(Newest { installed: "1.2.3".into(), newest: "1.2.3".into(), give: Give::Quiet(Reason::Nothing) }),
        folder: Some(PathBuf::from("/agent")),
    }
}

fn newer() -> Option<Newest> {
    Some(Newest { installed: "2.1.2".into(), newest: "2.1.310".into(), give: Give::Update })
}

fn fact_of(card: &VendorSpec, found: Found, kind: Kind) -> Fact {
    judge(card, &found, false).fact(kind).clone()
}

#[test]
fn a_computer_with_everything_in_place_has_nothing_to_say_of_any_card() {
    let all = cards();
    assert!(all.len() >= 9, "one card for each agent");
    for card in all {
        let health = judge(card, &fine(card), false);
        assert_eq!(health.vendor, card.id);
        let kinds: Vec<Kind> = health.facts.iter().map(|fact| fact.kind).collect();
        assert_eq!(kinds, Kind::ALL.to_vec(), "{}: six facts, in the order that `fact` indexes by", card.key);
        assert_eq!(health.worst(), None, "{}: {:?}", card.key, health.facts);
        for kind in [Kind::Installed, Kind::SignedIn, Kind::Hooks, Kind::Adapter, Kind::Update] {
            assert_eq!(health.fact(kind).grade, Grade::Ok, "{} {kind:?}", card.key);
        }
        let reads_sessions = card.sessions.is_some() || card.asked_sessions.is_some();
        assert_eq!(health.fact(Kind::Sessions).grade, if reads_sessions { Grade::Ok } else { Grade::Unknown }, "{}", card.key);
        assert!(health.facts.iter().all(|fact| fact.fix.is_none()), "{}: nothing is wrong, so nothing is offered", card.key);
    }
}

#[test]
fn an_agent_that_is_not_installed_is_missing_and_what_depends_on_its_program_is_not_told() {
    for card in cards() {
        let health = judge(card, &Found { here: false, ..fine(card) }, false);
        assert_eq!(health.fact(Kind::Installed).grade, Grade::Missing("Not installed".into()), "{}", card.key);
        assert_eq!(health.fact(Kind::Installed).fix, None, "{}: the row's own Install step is the way, not a fix", card.key);
        for kind in [Kind::SignedIn, Kind::Hooks, Kind::Update] {
            assert_eq!(health.fact(kind).grade, Grade::Unknown, "{} {kind:?} is moot with no program", card.key);
        }
        assert_eq!(health.worst().map(|fact| fact.kind), Some(Kind::Installed), "{}", card.key);
    }
}

#[test]
fn what_is_not_installed_says_on_windows_what_the_cards_slice_says() {
    for card in cards() {
        // Item 5 moved what the slice says from the note to the line, which is what a person reads where a fact is wrong (the note is read only where it is not).
        let missing = Found { here: false, ..fine(card) };
        let elsewhere = judge(card, &missing, false).fact(Kind::Installed).line().to_string();
        assert_eq!(elsewhere, "Not installed", "{}", card.key);
        let on_windows = judge(card, &missing, true).fact(Kind::Installed).line().to_string();
        let wanted = match (card.windows.words(), card.windows.needs) {
            (Some(words), _) => words.to_string(),
            (None, Some(needs)) => format!("Not installed. It needs {needs}"),
            (None, None) => elsewhere.clone(),
        };
        assert_eq!(on_windows, wanted, "{}", card.key);
        assert_eq!(judge(card, &fine(card), true).worst(), None, "{}: an agent that is there is there on Windows too", card.key);
    }
}

#[test]
fn signed_out_is_missing_with_the_cards_sign_in_and_nothing_found_is_unknown_and_not_a_fault() {
    for card in cards() {
        let out = fact_of(card, Found { signed_in: Some(false), ..fine(card) }, Kind::SignedIn);
        assert_eq!(out.grade, Grade::Missing("Signed out".into()), "{}", card.key);
        assert_eq!(out.fix, (!card.sign_in.is_empty()).then_some(Fix::SignIn), "{}", card.key);
        let silent = judge(card, &Found { signed_in: None, ..fine(card) }, false);
        assert_eq!(silent.fact(Kind::SignedIn).grade, Grade::Unknown, "{}: a file that is not there does not say signed out", card.key);
        assert_eq!(silent.worst(), None, "{}", card.key);
    }
}

#[test]
fn an_agent_that_needs_no_sign_in_does_not_claim_that_one_was_found() {
    for card in cards() {
        let said = |found: Found| {
            let fact = fact_of(card, found, Kind::SignedIn);
            (fact.grade.clone(), fact.details())
        };
        // A file or a variable of the card says it, or the agent said that it is signed in: a sign-in was found.
        assert_eq!(said(fine(card)), (Grade::Ok, "A sign-in was found".to_string()), "{}", card.key);
        // The agent said that none is needed (`not_required`, or it lists no way to sign in): nothing is left to do, and nothing was found.
        assert_eq!(said(Found { no_sign_in_needed: true, ..fine(card) }), (Grade::Ok, "No sign-in is needed".to_string()), "{}", card.key);
        // What it said when it was asked that it is signed OUT is still the fact, and a card that has nothing that says it still does not guess.
        assert_eq!(said(Found { signed_in: Some(false), no_sign_in_needed: true, ..fine(card) }).0, Grade::Missing("Signed out".into()), "{}", card.key);
        assert_eq!(said(Found { signed_in: None, ..fine(card) }).0, Grade::Unknown, "{}", card.key);
    }
}

#[test]
fn hooks_say_how_far_they_are_in_the_words_of_their_kind_and_offer_to_put_them_in() {
    let (claude, pi, omp) = (VendorId::Claude.spec(), VendorId::Pi.spec(), VendorId::Omp.spec());
    let said = |card: &VendorSpec, standing: Hooks| fact_of(card, Found { hooks: Some(standing), ..fine(card) }, Kind::Hooks);
    let open = said(claude, Hooks::Open);
    assert_eq!(open.grade, Grade::Missing("Hooks are not installed".into()));
    assert_eq!(open.fix, Some(Fix::InstallHooks));
    assert_eq!(said(pi, Hooks::Open).grade, Grade::Missing("The extension is not installed".into()), "pi and OpenCode have an extension");
    let part = said(claude, Hooks::Some(3, 5));
    assert_eq!((part.grade, part.note.as_str(), part.fix), (Grade::Attention("Hooks are partly installed".into()), "3 of 5", Some(Fix::InstallHooks)));
    assert_eq!(said(claude, Hooks::Untrusted).grade, Grade::Attention("Hooks are installed and not trusted yet".into()));
    assert_eq!(said(pi, Hooks::Old).grade, Grade::Attention("An older Cursio's extension is installed".into()));
    let trouble = said(claude, Hooks::Trouble("settings.json is not valid JSON".into()));
    assert_eq!(trouble.grade, Grade::Attention("Its settings file cannot be read".into()));
    assert_eq!(trouble.fix, Some(Fix::OpenFolder(PathBuf::from("/agent"))), "the one thing to do is look at the folder");
    assert_eq!(said(claude, Hooks::Done).grade, Grade::Ok);
    assert_eq!(said(omp, Hooks::Itself).grade, Grade::Ok, "omp tells Cursio by itself");
    assert_eq!(said(claude, Hooks::Absent).grade, Grade::Unknown);
    assert_eq!(fact_of(claude, Found { hooks: None, ..fine(claude) }, Kind::Hooks).grade, Grade::Unknown, "not looked at is not told");
}

#[test]
fn every_line_that_the_hooks_can_say_has_its_own_words_in_a_russian_window_and_english_says_it_as_it_is() {
    let (claude, pi) = (VendorId::Claude.spec(), VendorId::Pi.spec());
    let mut lines: Vec<String> = Vec::new();
    for card in [claude, pi] {
        for standing in [Hooks::Absent, Hooks::Open, Hooks::Some(1, 3), Hooks::Untrusted, Hooks::Old, Hooks::Done, Hooks::Itself, Hooks::Trouble("not JSON".into())] {
            lines.push(fact_of(card, Found { hooks: Some(standing), ..fine(card) }, Kind::Hooks).details());
        }
    }
    lines.push(fact_of(claude, Found { hooks: None, ..fine(claude) }, Kind::Hooks).details());
    lines.push(fact_of(claude, Found { here: false, ..fine(claude) }, Kind::Hooks).details());
    lines.push(fact_of(claude, Found { signed_in: Some(false), no_sign_in_needed: true, ..fine(claude) }, Kind::SignedIn).details());
    for line in &lines {
        assert_eq!(&window_words(line), line, "English says what the fact says");
    }
    let _speaking = crate::i18n::forced::speak(crate::i18n::Lang::Ru);
    for line in &lines {
        let said = window_words(line);
        assert_ne!(&said, line, "{line}: the window has no words for it");
        assert!(!said.replace("Cursio", "").chars().any(|c| c.is_ascii_alphabetic()), "{line}: {said}");
    }
}

#[test]
fn an_adapter_is_needed_by_the_cards_that_start_through_a_package_and_is_judged_against_the_pin() {
    for card in cards() {
        let wanted = adapters::known().into_iter().any(|adapter| adapter.name == card.key);
        let fact = fact_of(card, fine(card), Kind::Adapter);
        assert_eq!(fact.grade, Grade::Ok, "{}", card.key);
        assert_eq!(fact.note.starts_with("Not needed"), !wanted, "{}: {}", card.key, fact.note);
    }
    let claude = VendorId::Claude.spec();
    let pin = adapters::known().into_iter().find(|adapter| adapter.name == "claude").and_then(|adapter| adapter.pin).expect("the card of Claude Code pins its adapter");
    let judged = |disk: OnDisk, cached: Option<&str>| {
        fact_of(claude, Found { adapter: Some(AdapterFound { disk, cached: cached.map(str::to_string) }), ..fine(claude) }, Kind::Adapter).grade
    };
    assert_eq!(judged(OnDisk::Installed { version: Some("0.0.1".into()), trial: false }, None), Grade::Attention(format!("The adapter is 0.0.1, this Cursio uses {pin}")));
    assert_eq!(judged(OnDisk::Installed { version: Some(pin.clone()), trial: false }, None), Grade::Ok);
    assert_eq!(judged(OnDisk::DidNotStart, None), Grade::Attention("The adapter that was installed did not start".into()));
    assert_eq!(judged(OnDisk::Nothing, Some("0.3.0")), Grade::Ok, "npx finds it in its own cache");
    assert_eq!(judged(OnDisk::Nothing, None), Grade::Ok, "every agent stands so until its first Thread: that is no fault");
    assert_eq!(fact_of(claude, Found { adapter: None, ..fine(claude) }, Kind::Adapter).grade, Grade::Unknown);

    // A version that is not the pin has `Move now`, which puts the pinned one in place (the owner's A741: the row said that they differ and had nothing to press;
    // fix365's first answer typed a line into a tab and is gone), and the details say why the two differ; a fact that no button mends has no fix, and one that says
    // all in its words has no clause after them.
    let fact = |disk: OnDisk| fact_of(claude, Found { adapter: Some(AdapterFound { disk, cached: None }), ..fine(claude) }, Kind::Adapter);
    let off = fact(OnDisk::Installed { version: Some("0.0.1".into()), trial: false });
    assert_eq!(off.fix, Some(Fix::MoveAdapter));
    assert_eq!(off.note, "It moves to the pinned one a moment after a window starts");
    assert_eq!(off.details(), format!("The adapter is 0.0.1, this Cursio uses {pin}: another release of Cursio put it here, and each release uses the adapter it was tried with"));
    let did_not_start = fact(OnDisk::DidNotStart);
    assert_eq!((did_not_start.fix.as_ref(), did_not_start.details().as_str()), (None, "The adapter that was installed did not start"), "no line puts an adapter in again that did not start");
    assert_eq!(fact(OnDisk::Installed { version: Some(pin.clone()), trial: false }).details(), format!("Version {pin}"));
}

#[test]
fn sessions_are_counted_from_files_asked_for_or_not_read_and_a_folder_that_cannot_be_listed_says_why() {
    let claude = VendorId::Claude.spec();
    let counted = |n: usize, more: bool| fact_of(claude, Found { sessions: Some(Sessions::Counted { n, more }), ..fine(claude) }, Kind::Sessions).note;
    assert_eq!(counted(124, false), "124 session files");
    // Mended to the new fact: the count has its thousands told apart, as every count of the window has (the lines are English, so the commas are English).
    assert_eq!(counted(5000, true), "5,000+ session files");
    assert_eq!(counted(1_234_567, false), "1,234,567 session files");
    assert_eq!(counted(999, false), "999 session files");
    assert_eq!(counted(1, false), "1 session file");
    assert_eq!(counted(0, false), "None yet");
    let denied = fact_of(
        claude,
        Found { sessions: Some(Sessions::Unreadable { why: "permission was denied".into(), folder: PathBuf::from("/s") }), ..fine(claude) },
        Kind::Sessions,
    );
    assert_eq!(denied.grade, Grade::Attention("Its sessions cannot be read: permission was denied".into()));
    assert_eq!(denied.fix, Some(Fix::OpenFolder(PathBuf::from("/s"))));
    let cursor = VendorId::Cursor.spec();
    assert_eq!(fact_of(cursor, fine(cursor), Kind::Sessions).note, "It lists them when Cursio asks", "Cursor Agent says what it has when it is asked");
    // Mended to the new fact (the door of Grok): Grok says what it has when it is asked, as Cursor Agent does, so it is no longer the card with no way that Cursio reads; Hermes Agent was.
    let grok = VendorId::Grok.spec();
    assert_eq!(fact_of(grok, fine(grok), Kind::Sessions).note, "It lists them when Cursio asks", "Grok says what it has when it is asked");
    // Mended to the new fact (the door of Hermes Agent): Hermes Agent says what it has when it is asked too (`session/list`), so every card has a way that Cursio reads now. The pin said that Hermes Agent
    // was the card with none, and that it was graded Unknown.
    let hermes = VendorId::Hermes.spec();
    assert_eq!(fact_of(hermes, fine(hermes), Kind::Sessions).note, "It lists them when Cursio asks", "Hermes Agent says what it has when it is asked");
    assert_eq!(fact_of(claude, Found { sessions: None, ..fine(claude) }, Kind::Sessions).grade, Grade::Unknown);
}

#[test]
fn a_newer_version_is_attention_with_the_cards_update_line_only_where_the_card_has_one() {
    for card in cards() {
        let fact = fact_of(card, Found { update: newer(), ..fine(card) }, Kind::Update);
        assert_eq!(fact.grade, Grade::Attention("2.1.310 is out".into()), "{}", card.key);
        assert_eq!(fact.note, "2.1.310 is out, you have 2.1.2", "{}", card.key);
        assert_eq!(fact.fix, card.update_line.map(|_| Fix::ShowUpdateLine), "{}", card.key);
        assert_eq!(fact_of(card, Found { update: None, ..fine(card) }, Kind::Update).grade, Grade::Unknown, "{}: not asked is not told", card.key);
    }
    let claude = VendorId::Claude.spec();
    let current = Found { update: Some(Newest { installed: "2.1.310".into(), newest: "2.1.310".into(), give: Give::Quiet(Reason::Nothing) }), ..fine(claude) };
    assert_eq!(fact_of(claude, current, Kind::Update).grade, Grade::Ok, "the same version is not newer");
}

#[test]
fn a_newer_version_that_the_way_of_the_copy_has_not_got_is_no_fault_and_says_where_it_stands() {
    let claude = VendorId::Claude.spec();
    let held = Give::Quiet(Reason::Behind { source: Source::Channel("stable"), have: "2.1.300".into(), newest: "2.1.310".into() });
    let found = Found { update: Some(Newest { installed: "2.1.300".into(), newest: "2.1.310".into(), give: held }), ..fine(claude) };
    let fact = fact_of(claude, found, Kind::Update);
    assert_eq!(fact.grade, Grade::Ok, "nothing is asked of the person for a version that the way cannot bring yet");
    assert!(fact.note.contains("2.1.300") && fact.note.contains("2.1.310"), "it says where the copy stands: {}", fact.note);
    assert_eq!(fact.fix, None);
    // A copy that no line of its card reaches is told as an update that is out, with the card's own line to show.
    let no_line = Found { update: Some(Newest { installed: "2.1.2".into(), newest: "2.1.310".into(), give: Give::Terminal(Cause::Way) }), ..fine(claude) };
    let fact = fact_of(claude, no_line, Kind::Update);
    assert_eq!(fact.grade, Grade::Attention("2.1.310 is out".into()));
    assert_eq!(fact.fix, claude.update_line.map(|_| Fix::ShowUpdateLine));
}

#[test]
fn the_worst_fact_is_the_first_that_is_missing_and_else_the_first_that_needs_attention() {
    let card = VendorId::Claude.spec();
    let mut found = Found { signed_in: Some(false), hooks: Some(Hooks::Some(1, 2)), update: newer(), ..fine(card) };
    assert_eq!(judge(card, &found, false).worst().map(|fact| fact.kind), Some(Kind::SignedIn), "missing comes before attention");
    found.signed_in = Some(true);
    assert_eq!(judge(card, &found, false).worst().map(|fact| fact.kind), Some(Kind::Hooks), "then the first of the facts that need attention");
    found.hooks = Some(Hooks::Done);
    assert_eq!(judge(card, &found, false).worst().map(|fact| fact.kind), Some(Kind::Update));
    found.update = None;
    assert_eq!(judge(card, &found, false).worst(), None, "unknown is not a fault: a row with nothing wrong has no line");
}

#[test]
fn a_fix_says_in_the_cards_own_words_what_to_do_by_hand() {
    let claude = VendorId::Claude.spec();
    assert_eq!(Fix::SignIn.says(claude), "sign in with `claude auth login`");
    assert_eq!(Fix::InstallHooks.says(claude), "run `cursio hooks install claude`");
    assert_eq!(Fix::ShowUpdateLine.says(claude), "run `claude update`");
    assert_eq!(Fix::OpenFolder(PathBuf::from("/s")).says(claude), "look at its folder");
    // What the doctor says by hand is the command that `Move now` does for a person who has a window.
    assert_eq!(Fix::MoveAdapter.says(claude), "run `cursio adapters update claude`");
    assert_eq!(Fix::MoveAdapter.label(claude), "Move now");
    let keys: Vec<&str> = [Fix::SignIn, Fix::InstallHooks, Fix::ShowUpdateLine, Fix::OpenFolder(PathBuf::new()), Fix::MoveAdapter].iter().map(Fix::key).collect();
    assert_eq!(keys, ["sign_in", "install_hooks", "show_update_line", "open_folder", "move_adapter"]);
}

/// The place of a program: the folder that is read, and the other copies each with its version.
fn lies(folder: &str, others: &[(&str, Option<&str>)]) -> Option<Place> {
    let others = others.iter().map(|(folder, version)| Another { folder: PathBuf::from(folder), version: version.map(str::to_string) }).collect();
    Some(Place { folder: PathBuf::from(folder), others })
}

#[test]
fn the_installed_fact_says_the_folder_it_was_read_in_and_a_second_copy_is_a_fact_with_no_fault_and_no_fix() {
    // The owner's A741: Claude Code stood on his Mac twice (npm 2.1.284 and its own installer 2.1.295) and the line said `Installed` and one version.
    for card in cards() {
        let one = fact_of(card, Found { place: lies("/opt/agent/bin", &[]), ..fine(card) }, Kind::Installed);
        assert_eq!(one.details(), "1.2.3 in /opt/agent/bin", "{}: the folder that was read", card.key);
        let two = Found { place: lies("/opt/agent/bin", &[("/usr/local/bin", Some("2.1.284"))]), ..fine(card) };
        let health = judge(card, &two, false);
        let fact = health.fact(Kind::Installed);
        // MENDED to the new fact: two copies that say two versions are told in one clause that says which one runs and which one stands (it was `... in ...; another copy: ..., 2.1.284`).
        assert_eq!(fact.details(), "1.2.3 runs from /opt/agent/bin, 2.1.284 stands in /usr/local/bin", "{}", card.key);
        assert_eq!((fact.grade.clone(), fact.fix.clone()), (Grade::Ok, None), "{}: a second copy is a fact and not a fault: no red, no button", card.key);
        assert_eq!(health.worst(), None, "{}: and it never becomes the line under the row", card.key);
        // The doctor's table and JSON say the line and not the details: no folder of the person's is printed there.
        assert_eq!(fact.line(), "1.2.3", "{}", card.key);
    }
    let claude = VendorId::Claude.spec();
    // A copy whose place says no version, a program that says none either, and more than one other copy.
    let bare = Found { version: None, place: lies("/a", &[("/b", None), ("/c", Some("0.1.0"))]), ..fine(claude) };
    assert_eq!(fact_of(claude, bare, Kind::Installed).details(), "Found in /a; another copy: /b; another copy: /c, 0.1.0");
    // The page may know that a program is here when the look at the folders found none: there is no folder to say.
    assert_eq!(fact_of(claude, Found { place: None, ..fine(claude) }, Kind::Installed).details(), "1.2.3");
    assert_eq!(fact_of(claude, Found { here: false, place: lies("/a", &[]), ..fine(claude) }, Kind::Installed).details(), "Not installed", "a program that is not here lies nowhere");
}

#[test]
fn two_copies_are_told_as_which_runs_and_which_stands_only_where_their_two_versions_differ() {
    let claude = VendorId::Claude.spec();
    let says = |place: Option<Place>| fact_of(claude, Found { place, ..fine(claude) }, Kind::Installed).details();
    assert_eq!(says(lies("/a", &[("/b", Some("1.2.3"))])), "1.2.3 in /a; another copy: /b, 1.2.3", "the same version twice is no news: the plain words");
    assert_eq!(says(lies("/a", &[("/b", None)])), "1.2.3 in /a; another copy: /b", "a copy whose place says no version cannot be said to differ");
    assert_eq!(
        says(lies("/a", &[("/b", Some("0.9.0")), ("/c", Some("0.8.0"))])),
        "1.2.3 runs from /a, 0.9.0 stands in /b; another copy: /c, 0.8.0",
        "the first other copy is told with the one that runs, and the rest as they were"
    );
    let bare = Found { version: None, place: lies("/a", &[("/b", Some("0.9.0"))]), ..fine(claude) };
    assert_eq!(fact_of(claude, bare, Kind::Installed).details(), "Found in /a; another copy: /b, 0.9.0", "a copy that is read with no version has none to set against the other");
}

#[test]
fn an_omp_update_follows_the_checked_copy_across_a_path_change_replacement_and_removal() {
    use crate::atomic_file::{Mode, write};
    use crate::update_check::reread::Stamp;

    let scratch = Scratch::new("health-omp-copies");
    let home = scratch.create();
    let mut place = found::Where::under(home);
    let card = VendorId::Omp.spec();
    let first = home.join("Старая копия");
    let second = home.join("Другой путь");
    let name = if cfg!(windows) { "omp.exe" } else { "omp" };
    let (old, next) = (first.join(name), second.join(name));
    for program in [&old, &next] {
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        write(program, b"stand-in", Mode::Exact(0o755)).unwrap();
    }
    place.dirs = vec![first.clone(), second.clone()];
    place.looks.push(crate::update_check::agents::AgentLook { key: card.key.into(), installed: "1.0.0".into(), newest: "1.1.0".into() });
    place.record.keep_file(card.key, Stamp::of(&old).unwrap().word());
    let before = found::read(card, &place);
    assert_eq!(before.place.unwrap().folder, first);
    assert!(before.update.is_some());

    place.dirs.reverse();
    let moved = found::read(card, &place);
    assert_eq!(moved.place.unwrap().folder, second);
    assert!(moved.here && moved.update.is_none());
    place.dirs.reverse();
    assert!(found::read(card, &place).update.is_some());

    write(&old, b"replacement stand-in", Mode::Exact(0o755)).unwrap();
    assert!(found::read(card, &place).update.is_none());
    std::fs::remove_file(&old).unwrap();
    let remaining = found::read(card, &place);
    assert_eq!(remaining.place.unwrap().folder, second);
    assert!(remaining.here && remaining.update.is_none());
    place.record.keep_file(card.key, Stamp::of(&next).unwrap().word());
    assert!(found::read(card, &place).update.is_some());
    std::fs::remove_file(&next).unwrap();
    let gone = found::read(card, &place);
    assert!(!gone.here && gone.place.is_none() && gone.update.is_none());
}

#[cfg(unix)]
mod on_disk {
    use super::*;
    use crate::testkit::stage;

    /// A home with Claude Code in it as the native install lies on a Mac: a link to a file that is named for its version. The file is a script
    /// that leaves a mark when it is run, and nothing here ever runs it.
    fn claude_home(scratch: &Scratch) -> (PathBuf, PathBuf) {
        let home = scratch.create().to_path_buf();
        let versions = home.join("share/claude/versions");
        std::fs::create_dir_all(&versions).unwrap();
        let mark = home.join("it-ran");
        let program = stage::executable(&versions.join("2.1.310"), format!("#!/bin/sh\ntouch '{}'\n", mark.display()));
        std::fs::create_dir_all(home.join("bin")).unwrap();
        std::os::unix::fs::symlink(&program, home.join("bin/claude")).unwrap();
        (home, mark)
    }

    /// The sign-in file, three files of sessions, the hooks put in by the card's own installer, and the adapter of the card's pin.
    fn put_everything_in(home: &Path) {
        let claude = VendorId::Claude.spec();
        std::fs::create_dir_all(home.join(".claude/projects/app")).unwrap();
        std::fs::write(home.join(".claude/.credentials.json"), b"{\"token\":1}").unwrap();
        for name in ["a", "b", "c"] {
            std::fs::write(home.join(format!(".claude/projects/app/{name}.jsonl")), b"{}\n").unwrap();
        }
        let (_, trouble) = claude.hooks.expect("Claude Code has hooks").install_or_remove_in(&home.join(".claude"), "install", false, true);
        assert_eq!(trouble, None);
        let wanted = adapters::known().into_iter().find(|adapter| adapter.name == "claude").expect("Claude Code has an adapter");
        let version = wanted.pin.clone().unwrap_or_else(|| "1.0.0".to_string());
        let folder = home.join("adapters").join(format!("claude-{version}"));
        let package = wanted.package.split('/').fold(folder.join("node_modules"), |path, part| path.join(part));
        std::fs::create_dir_all(&package).unwrap();
        std::fs::write(package.join("package.json"), format!("{{\"name\":\"{}\",\"version\":\"{version}\",\"bin\":\"index.js\"}}", wanted.package)).unwrap();
        std::fs::write(package.join("index.js"), b"// the adapter\n").unwrap();
        std::fs::write(home.join("adapters/claude.current"), format!("claude-{version}\n")).unwrap();
    }

    #[test]
    fn a_home_with_everything_in_place_is_found_as_it_is_and_has_nothing_to_say_and_nothing_is_run() {
        let scratch = Scratch::new("health-read");
        let (home, mark) = claude_home(&scratch);
        put_everything_in(&home);
        let card = VendorId::Claude.spec();
        let found = found::read(card, &Where::under(&home));
        assert!(found.here);
        assert_eq!(found.version.as_deref(), Some("2.1.310"), "the name of the file that the link leads to");
        assert_eq!(found.signed_in, Some(true));
        assert_eq!(found.hooks, Some(Hooks::Done));
        assert_eq!(found.sessions, Some(Sessions::Counted { n: 3, more: false }));
        assert!(matches!(found.adapter, Some(AdapterFound { disk: OnDisk::Installed { .. }, .. })), "{:?}", found.adapter);
        assert_eq!(found.update, None);
        let health = judge(card, &found, false);
        assert_eq!(health.worst(), None, "{:?}", health.facts);
        assert_eq!(health.fact(Kind::Installed).note, "2.1.310");
        assert!(!mark.exists(), "the agent is never run");
    }

    /// The copy that npm leaves: a link in `npm/bin` to the script of a package whose file says its version.
    fn npm_copy(home: &Path, version: &str) -> PathBuf {
        let package = home.join("lib/node_modules/@anthropic-ai/claude-code");
        std::fs::create_dir_all(&package).unwrap();
        std::fs::write(package.join("package.json"), format!("{{\"name\":\"@anthropic-ai/claude-code\",\"version\":\"{version}\"}}")).unwrap();
        let script = stage::executable(&package.join("cli.js"), "#!/bin/sh\n");
        std::fs::create_dir_all(home.join("npm/bin")).unwrap();
        std::os::unix::fs::symlink(&script, home.join("npm/bin/claude")).unwrap();
        home.join("npm/bin")
    }

    #[test]
    fn a_second_copy_in_another_folder_is_found_with_its_own_version_and_the_same_file_twice_is_no_second_copy() {
        let scratch = Scratch::new("health-copies");
        let (home, mark) = claude_home(&scratch);
        let npm = npm_copy(&home, "2.1.284");
        let card = VendorId::Claude.spec();
        let bin = home.join("bin");
        // The copy that a start finds is the first folder's; the folder that comes after has the other, and says its own version.
        let mut place = Where::under(&home);
        place.dirs = vec![bin.clone(), npm.clone()];
        let found = found::read(card, &place);
        assert_eq!(found.version.as_deref(), Some("2.1.310"));
        assert_eq!(found.place, Some(Place { folder: bin.clone(), others: vec![Another { folder: npm.clone(), version: Some("2.1.284".into()) }] }));
        let shown = |folder: &Path| crate::os_paths::shown(folder);
        // MENDED to the new fact: the two versions differ, so the line says which copy runs and which stands.
        let wanted = format!("2.1.310 runs from {}, 2.1.284 stands in {}", shown(&bin), shown(&npm));
        assert_eq!(judge(card, &found, false).fact(Kind::Installed).details(), wanted, "what the page's details say of it");
        // The order of the folders is the order of the start: with npm's folder first, it is the one that is read.
        place.dirs = vec![npm.clone(), bin.clone()];
        let found = found::read(card, &place);
        assert_eq!(found.version.as_deref(), Some("2.1.284"));
        assert_eq!(found.place, Some(Place { folder: npm.clone(), others: vec![Another { folder: bin.clone(), version: Some("2.1.310".into()) }] }));
        // The same folder named twice (the search path has `~/.local/bin` and the places that tools install to name it again), and a link to the same file in another folder,
        // are one copy and not two.
        std::fs::create_dir_all(home.join("alias")).unwrap();
        std::os::unix::fs::symlink(home.join("share/claude/versions/2.1.310"), home.join("alias/claude")).unwrap();
        place.dirs = vec![bin.clone(), bin.clone(), home.join("alias")];
        let found = found::read(card, &place);
        assert_eq!(found.place, Some(Place { folder: bin.clone(), others: Vec::new() }), "{:?}", found.place);
        // No program, no place; and a program whose folder is not named from the root is nobody's.
        place.dirs = vec![home.join("nothing-here"), PathBuf::from("relative/bin")];
        let found = found::read(card, &place);
        assert!(!found.here && found.place.is_none());
        assert!(!mark.exists(), "the agent is never run");
    }

    #[test]
    fn an_earlier_link_to_the_selected_omp_keeps_one_copy_and_the_update_for_the_path_that_runs() {
        let scratch = Scratch::new("health-omp-link");
        let home = scratch.create();
        let mut place = Where::under(home);
        let card = VendorId::Omp.spec();
        let alias = home.join("other bin");
        let chosen = home.join("Мой путь");
        std::fs::create_dir_all(&alias).unwrap();
        std::fs::create_dir_all(&chosen).unwrap();
        let program = stage::executable(&chosen.join("omp"), "#!/bin/sh\nexit 1\n");
        std::os::unix::fs::symlink(&program, alias.join("omp")).unwrap();
        place.dirs = vec![alias, chosen.clone()];
        let _shell = crate::agents::copies::say(&[("omp", &program)]);
        assert_eq!(crate::agents::find("omp", &place.dirs).as_ref(), Some(&program));
        place.looks.push(AgentLook { key: card.key.into(), installed: "1.0.0".into(), newest: "1.1.0".into() });
        place.record.keep_file(card.key, crate::update_check::reread::Stamp::of(&program).unwrap().word());
        let current = found::read(card, &place);
        assert_eq!(current.place, Some(Place { folder: chosen, others: Vec::new() }));
        assert!(current.update.is_some());
    }

    #[test]
    fn a_copy_whose_place_says_no_version_is_told_by_what_was_read_out_of_this_very_file_where_the_other_copy_says_another() {
        let scratch = Scratch::new("health-ran");
        let (home, mark) = claude_home(&scratch);
        let npm = npm_copy(&home, "2.1.284");
        let card = VendorId::Claude.spec();
        // The copy of the person's own installer: a plain file in a folder of its own, whose place says no version.
        let own_folder = home.join("own");
        std::fs::create_dir_all(&own_folder).unwrap();
        let own = stage::executable(&own_folder.join("claude"), "#!/bin/sh\n");
        let mut place = Where::under(&home);
        place.dirs = vec![own_folder.clone(), npm.clone()];
        assert_eq!(found::read(card, &place).version, None, "nothing says its version, and nothing was kept");
        // The look at the updates read 2.1.310 out of this very file and kept the file beside it.
        place.looks = vec![AgentLook { key: "claude".into(), installed: "2.1.310".into(), newest: "2.1.310".into() }];
        place.record.keep_file("claude", crate::update_check::reread::Stamp::of(&own).expect("a file has a stamp").word());
        let found = found::read(card, &place);
        assert_eq!(found.version.as_deref(), Some("2.1.310"));
        assert_eq!(found.place, Some(Place { folder: own_folder.clone(), others: vec![Another { folder: npm.clone(), version: Some("2.1.284".into()) }] }));
        // A version that was read out of another file is not told for this one, and nor is one that the other copy says too.
        let mut elsewhere = place.clone();
        elsewhere.record.keep_file("claude", crate::update_check::reread::Stamp::of(&npm.join("claude")).expect("a file has a stamp").word());
        assert_eq!(found::read(card, &elsewhere).version, None);
        let mut same = place.clone();
        same.looks[0].installed = "2.1.284".into();
        assert_eq!(found::read(card, &same).version, None);
        assert!(!mark.exists(), "the agent is never run");
    }

    #[test]
    fn a_kept_version_is_told_for_the_file_it_was_read_from_as_it_is_now_by_the_rule_that_the_pass_reads_again_by() {
        use crate::testkit::file_changes::Change;
        let card = VendorId::Claude.spec();
        for change in Change::ALL {
            let scratch = Scratch::new("health-kept-file");
            let (home, mark) = claude_home(&scratch);
            let npm = npm_copy(&home, "2.1.284");
            let (own_folder, elsewhere) = (home.join("own"), home.join("elsewhere"));
            std::fs::create_dir_all(&own_folder).unwrap();
            std::fs::create_dir_all(&elsewhere).unwrap();
            let own = stage::executable(&own_folder.join("claude"), "#!/bin/sh\n");
            // The look at the updates read 2.1.310 out of this file and kept the file beside it; then the file was changed as `change` says (put in another folder, grown, touched), and the other copy says another version.
            let mut place = Where::under(&home);
            place.looks = vec![AgentLook { key: "claude".into(), installed: "2.1.310".into(), newest: "2.1.310".into() }];
            place.record.keep_file("claude", crate::update_check::reread::Stamp::of(&own).expect("a file has a stamp").word());
            let now = change.make(&own, &elsewhere);
            place.dirs = vec![now.parent().expect("a file has a folder").to_path_buf(), npm.clone()];
            let told = found::read(card, &place).version;
            assert_eq!(told.as_deref(), change.is_the_same_file().then_some("2.1.310"), "{change:?}: the version is told for the very file it was read from, as it is now, and for no other");
            assert!(!mark.exists(), "the agent is never run");
        }
    }

    #[test]
    fn the_same_home_without_its_hooks_has_them_missing_with_the_one_thing_to_do_about_it() {
        let scratch = Scratch::new("health-read-open");
        let (home, mark) = claude_home(&scratch);
        put_everything_in(&home);
        std::fs::remove_file(home.join(".claude/settings.json")).unwrap();
        let card = VendorId::Claude.spec();
        let health = judge(card, &found::read(card, &Where::under(&home)), false);
        let worst = health.worst().expect("something is missing");
        assert_eq!((worst.kind, worst.fix.clone()), (Kind::Hooks, Some(Fix::InstallHooks)));
        assert_eq!(worst.grade, Grade::Missing("Hooks are not installed".into()));
        assert!(!mark.exists(), "the agent is never run");
    }

    #[test]
    fn a_home_with_no_program_has_the_agent_not_installed_and_what_the_last_check_kept_is_told_for_one_that_is() {
        let scratch = Scratch::new("health-read-none");
        let home = scratch.create().to_path_buf();
        std::fs::create_dir_all(home.join("bin")).unwrap();
        let card = VendorId::Claude.spec();
        let found = found::read(card, &Where::under(&home));
        assert!(!found.here && found.version.is_none() && found.signed_in.is_none());
        assert_eq!(judge(card, &found, false).worst().map(|fact| fact.kind), Some(Kind::Installed));
        // A look that the check kept is told for an agent that is there, and only for the card whose key it names.
        let again = Scratch::new("health-read-looks");
        let (home, _) = claude_home(&again);
        let mut place = Where::under(&home);
        place.looks = vec![AgentLook { key: "claude".into(), installed: "2.1.2".into(), newest: "2.1.310".into() }, AgentLook { key: "codex".into(), installed: String::new(), newest: "1.0.0".into() }];
        assert_eq!(found::read(card, &place).update, newer());
        assert_eq!(found::read(VendorId::Codex.spec(), &place).update, None, "a look with no version that ran says nothing");
    }

    #[test]
    fn the_version_is_what_the_place_of_the_program_says_and_a_bare_place_says_nothing() {
        let scratch = Scratch::new("health-version");
        let home = scratch.create().to_path_buf();
        // Homebrew's cask: a folder named for the version above the program.
        let cask = home.join("Caskroom/codex/0.162.0");
        std::fs::create_dir_all(&cask).unwrap();
        let program = stage::executable(&cask.join("codex-aarch64-apple-darwin"), "#!/bin/sh\n");
        assert_eq!(found::version_at(&program).as_deref(), Some("0.162.0"));
        // npm: the package file above the program, and a link to it is followed.
        let package = home.join("lib/node_modules/@openai/codex");
        std::fs::create_dir_all(package.join("bin")).unwrap();
        std::fs::write(package.join("package.json"), b"{\"name\":\"@openai/codex\",\"version\":\"0.164.1\"}").unwrap();
        let script = stage::executable(&package.join("bin/codex.js"), "#!/bin/sh\n");
        std::fs::create_dir_all(home.join("bin")).unwrap();
        std::os::unix::fs::symlink(&script, home.join("bin/codex")).unwrap();
        assert_eq!(found::version_at(&home.join("bin/codex")).as_deref(), Some("0.164.1"));
        // A program in a bare folder says nothing, and a package file that is not JSON says nothing either.
        std::fs::create_dir_all(home.join("tools")).unwrap();
        assert_eq!(found::version_at(&stage::executable(&home.join("tools/dsh"), "#!/bin/sh\n")), None);
        std::fs::create_dir_all(home.join("broken/pkg")).unwrap();
        std::fs::write(home.join("broken/pkg/package.json"), b"not json").unwrap();
        assert_eq!(found::version_at(&stage::executable(&home.join("broken/pkg/tool"), "#!/bin/sh\n")), None);
    }
}

#[test]
fn sessions_are_counted_by_their_files_a_helpers_folder_is_left_out_and_a_folder_that_is_not_there_has_none() {
    let scratch = Scratch::new("health-count");
    let dir = scratch.create().to_path_buf();
    for path in ["a/1.jsonl", "a/2.jsonl", "b/3.jsonl", "b/3/subagents/agent-x.jsonl", "b/notes.txt", "2026/11/09/rollout-1.jsonl.zst"] {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, b"{}\n").unwrap();
    }
    assert_eq!(found::count_sessions(&dir), Sessions::Counted { n: 4, more: false }, "three files and the compressed one, not the helper's and not the notes");
    assert_eq!(found::count_sessions(&dir.join("not-there")), Sessions::Counted { n: 0, more: false });
}

#[cfg(unix)]
#[test]
fn a_folder_of_sessions_that_cannot_be_listed_says_why_in_the_words_of_the_system() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("health-denied");
    let locked = scratch.create().join("sessions");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let counted = found::count_sessions(&locked);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if std::fs::read_dir(&locked).is_ok() && matches!(counted, Sessions::Counted { .. }) {
        return; // a user that no permission stops (root) cannot make the folder unreadable
    }
    assert_eq!(counted, Sessions::Unreadable { why: "permission was denied".into(), folder: locked });
}

#[test]
fn the_highest_version_in_npms_cache_is_what_a_thread_that_starts_through_npx_finds() {
    let scratch = Scratch::new("health-npx");
    let cache = scratch.create().to_path_buf();
    for (hash, version) in [("aaa", "0.30.0"), ("bbb", "0.31.2"), ("ccc", "0.9.9")] {
        let package = cache.join("_npx").join(hash).join("node_modules/@agentclientprotocol/claude-agent-acp");
        std::fs::create_dir_all(&package).unwrap();
        std::fs::write(package.join("package.json"), format!("{{\"version\":\"{version}\"}}")).unwrap();
    }
    assert_eq!(found::in_npm_cache(&cache, "@agentclientprotocol/claude-agent-acp").as_deref(), Some("0.31.2"), "0.9.9 is lower than 0.30.0, as a version and not as a word");
    assert_eq!(found::in_npm_cache(&cache, "@openai/codex"), None);
    assert_eq!(found::in_npm_cache(&cache.join("nothing"), "@openai/codex"), None);
}

#[test]
fn the_look_that_the_check_kept_is_read_as_it_is_and_a_file_that_is_not_ours_is_not_moved_aside() {
    let scratch = Scratch::new("health-looks");
    let dir = scratch.create().to_path_buf();
    let file = dir.join("update.json");
    std::fs::write(&file, r#"{"agents":[{"key":"claude","installed":"2.1.2","newest":"2.1.310"}],"answered":7}"#).unwrap();
    let looks = found::kept_record(&file).agents;
    assert_eq!((looks.len(), looks[0].key.as_str(), looks[0].newest.as_str()), (1, "claude", "2.1.310"));
    std::fs::write(&file, b"this is not json").unwrap();
    assert!(found::kept_record(&file).agents.is_empty());
    assert!(file.exists() && !dir.join("update.json.bad").exists(), "a look that changes nothing: the file stays where it is");
    assert!(found::kept_record(&dir.join("absent.json")).agents.is_empty());
}
