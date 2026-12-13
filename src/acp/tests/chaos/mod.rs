//! The recorded wires of the agents, made bad by machine.
//!
//! A hand-written test of a bad agent (`hostile.rs`) finds what its author thought of. Here every wire of `src/vendors/traces/` is taken, from a seed one
//! to three kinds of damage are done to it (a line dropped, said twice, swapped with its neighbour, held back to the next turn, cut short, read in two
//! parts in the middle of a character, a text of a megabyte, a reused id, another session, an update nobody knows, a null where a word is read, a status in
//! another case, the end of the stream), and the result is played through the engine of its card the way `trace_cells_tests` plays it. What every Thread
//! must keep to is in `holds.rs`; the generator is in `mutate.rs`; the wires and the cards that read them are in `corpus.rs`.
//!
//! Run (20 seeds for each wire; a failure names the seed, the wire, the damage and the hold):
//!   `cargo test --locked --release --features offscreen acp::tests::chaos`
//! Replay one failure exactly (the damaged wire is printed, a line to a row):
//!   `CURSIO_CHAOS_SEED=17 CURSIO_CHAOS_TRACE=grok/grok_helper cargo test --locked --release --features offscreen acp::tests::chaos::damaged`
//! Widen it (`CURSIO_CHAOS_SEEDS=2000` is a night's run), shrink each failure to the fewest lines that still break the same hold (`CURSIO_CHAOS_SHRINK=1`)
//! and keep the whole list of failures in a file (`CURSIO_CHAOS_REPORT=path`).

use super::*;
use corpus::{Item, Wire};
use holds::{Broken, End, Hold};
use std::cell::{Cell, RefCell};
use std::panic::AssertUnwindSafe;

mod corpus;
mod holds;
mod mutate;

thread_local! {
    /// Whether this thread is playing a wire: only then is a panic's place kept (a test that is meant to panic elsewhere is left to the usual hook).
    static PLAYING: Cell<bool> = const { Cell::new(false) };
    static PANICKED_AT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Keeps where a panic of a wire that is played came from, so that a batch goes on and each panic site is named.
fn keep_panic_places() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if PLAYING.with(Cell::get) {
                let place = info.location().map(|at| format!("{}:{}", at.file(), at.line())).unwrap_or_else(|| "(no place)".to_string());
                let payload = info.payload();
                let words = payload.downcast_ref::<&str>().map(|text| text.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_default();
                PANICKED_AT.with(|at| *at.borrow_mut() = Some(format!("{place}: {}", words.chars().take(160).collect::<String>())));
            } else {
                usual(info);
            }
        }));
    });
}

/// A wire played and ended: what it broke of the holds, a panic included.
fn attempt(wire: &Wire, items: &[Item], how: End) -> Result<(), Broken> {
    keep_panic_places();
    PLAYING.with(|playing| playing.set(true));
    PANICKED_AT.with(|at| *at.borrow_mut() = None);
    let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| holds::run(wire, items, how)));
    PLAYING.with(|playing| playing.set(false));
    match outcome {
        Ok(result) => result,
        Err(_) => Err(Broken { hold: Hold::Panic, detail: PANICKED_AT.with(|at| at.borrow_mut().take()).unwrap_or_else(|| "(no place)".to_string()) }),
    }
}

/// How a seed ends the turns that are left open: by the agent for an even seed, by Stop for an odd one.
fn ending(seed: u64) -> End {
    if seed.is_multiple_of(2) { End::Agent } else { End::Stop }
}

struct Failure {
    wire: String,
    agent: &'static str,
    seed: u64,
    how: End,
    damage: Vec<String>,
    broken: Broken,
    /// The fewest items of the damaged wire that still break the same hold, when it was asked for.
    least: Option<Vec<Item>>,
}

impl Failure {
    fn one_line(&self) -> String {
        format!("{} seed {} ({:?}): {}: {}", self.wire, self.seed, self.how, self.broken.hold.name(), self.broken.detail)
    }
}

fn env_number(name: &str) -> Option<u64> {
    std::env::var(name).ok()?.trim().parse().ok()
}

fn seeds() -> std::ops::Range<u64> {
    match env_number("CURSIO_CHAOS_SEED") {
        Some(seed) => seed..seed + 1,
        None => 0..env_number("CURSIO_CHAOS_SEEDS").unwrap_or(20),
    }
}

/// The wires to damage: all, or the one that `CURSIO_CHAOS_TRACE` names (`grok/grok_helper`, or `grok_helper`).
fn chosen_wires() -> Vec<Wire> {
    let only = std::env::var("CURSIO_CHAOS_TRACE").ok().filter(|name| !name.trim().is_empty());
    let wires: Vec<Wire> = corpus::corpus().into_iter().filter(|wire| only.as_deref().is_none_or(|name| wire.name == name || wire.name.ends_with(&format!("/{name}")))).collect();
    assert!(!wires.is_empty(), "CURSIO_CHAOS_TRACE={only:?} names no wire of the tables");
    wires
}

/// The fewest items of a damaged wire that still break the hold `hold`: pieces of the wire are taken out, the large first, while it does.
fn least_of(wire: &Wire, items: Vec<Item>, how: End, hold: Hold) -> Vec<Item> {
    let mut items = items;
    let mut piece = items.len().div_ceil(2).max(1);
    loop {
        let mut at = 0;
        while at < items.len() {
            let mut candidate = items.clone();
            candidate.drain(at..(at + piece).min(items.len()));
            if matches!(attempt(wire, &candidate, how), Err(broken) if broken.hold == hold) {
                items = candidate;
            } else {
                at += piece;
            }
        }
        if piece == 1 {
            return items;
        }
        piece = piece.div_ceil(2);
    }
}

fn batch(wires: &[Wire], seeds: std::ops::Range<u64>, shrink: bool) -> Vec<Failure> {
    let mut failures = Vec::new();
    for wire in wires {
        for seed in seeds.clone() {
            let (items, damage) = mutate::damage(&wire.items, &wire.name, seed);
            let how = ending(seed);
            if let Err(broken) = attempt(wire, &items, how) {
                let least = shrink.then(|| least_of(wire, items, how, broken.hold));
                failures.push(Failure { wire: wire.name.clone(), agent: wire.vendor.spec().key, seed, how, damage, broken, least });
            }
        }
    }
    failures
}

/// The failures as a person reads them: how many by hold and by agent, then each with the damage and the line that replays it.
fn report(failures: &[Failure], runs: usize) -> String {
    let mut by_hold: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    let mut by_agent: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for failure in failures {
        *by_hold.entry(failure.broken.hold.name()).or_default() += 1;
        *by_agent.entry(failure.agent).or_default() += 1;
    }
    let mut text = format!("{} of {runs} damaged wires broke a hold.\n  by hold: {by_hold:?}\n  by agent: {by_agent:?}\n", failures.len());
    for failure in failures {
        text.push_str(&format!("\n{}\n", failure.one_line()));
        for done in &failure.damage {
            text.push_str(&format!("    damage: {done}\n"));
        }
        text.push_str(&format!(
            "    replay: CURSIO_CHAOS_SEED={} CURSIO_CHAOS_TRACE={} cargo test --locked --release --features offscreen acp::tests::chaos::damaged\n",
            failure.seed, failure.wire
        ));
        if let Some(least) = &failure.least {
            text.push_str(&format!("    the fewest items that break it ({}):\n", least.len()));
            for item in least {
                text.push_str(&format!("      {}\n", item.short()));
            }
        }
    }
    text
}

#[test]
fn every_recorded_wire_is_named_by_a_table_or_listed_as_read_elsewhere() {
    let left = corpus::unnamed();
    assert!(
        left.is_empty(),
        "these files of src/vendors/traces/ are named by neither table of the replays (`CELLS` of trace_cells_tests, `ACP_WIRE_TRACES` of trace_tests) and are not listed as read \
         elsewhere in chaos/corpus.rs, so no card has them damaged: {left:?}"
    );
    let gone = corpus::read_elsewhere_gone();
    assert!(gone.is_empty(), "chaos/corpus.rs lists as read elsewhere files that are not in the folder: {gone:?}");
}

#[test]
fn the_wires_with_no_damage_keep_every_hold() {
    let mut said = Vec::new();
    let wires = corpus::corpus();
    for wire in &wires {
        for how in [End::Agent, End::Stop] {
            if let Err(broken) = attempt(wire, &wire.items, how) {
                said.push(format!("{} ({how:?}): {}: {}", wire.name, broken.hold.name(), broken.detail));
            }
        }
    }
    assert!(said.is_empty(), "{} of {} replays of a wire as it was recorded broke a hold:\n{}", said.len(), wires.len() * 2, said.join("\n"));
}

#[test]
fn the_same_seed_makes_the_same_damage_and_other_seeds_other() {
    let wires = corpus::corpus();
    let mut changed = 0;
    for wire in &wires {
        for seed in 0..6 {
            let first = mutate::damage(&wire.items, &wire.name, seed);
            assert!(first == mutate::damage(&wire.items, &wire.name, seed), "{} seed {seed}: the damage of one seed is not the same twice", wire.name);
            if first.0 != wire.items {
                changed += 1;
            }
        }
    }
    assert!(changed * 10 >= wires.len() * 6 * 9, "{changed} of {} damaged wires differ from the recording", wires.len() * 6);
}

#[test]
fn every_kind_of_damage_changes_a_wire_that_it_fits() {
    let wires = corpus::corpus();
    for kind in mutate::ALL {
        let mut found = false;
        'wires: for wire in &wires {
            for seed in 0..40 {
                let mut items = wire.items.clone();
                let mut rng = mutate::Rng::new(seed, &wire.name);
                if kind.apply(&mut items, &mut rng).is_some() && items != wire.items {
                    found = true;
                    break 'wires;
                }
            }
        }
        assert!(found, "{kind:?} changed no wire of the corpus in 40 seeds of each");
    }
}

#[test]
fn damaged_wires_keep_every_hold() {
    let wires = chosen_wires();
    let seeds = seeds();
    let runs = wires.len() * seeds.clone().count();
    let failures = batch(&wires, seeds.clone(), std::env::var_os("CURSIO_CHAOS_SHRINK").is_some_and(|value| value == "1"));
    let mut said = report(&failures, runs);
    if wires.len() == 1 && seeds.end - seeds.start == 1 {
        let (items, _) = mutate::damage(&wires[0].items, &wires[0].name, seeds.start);
        said.push_str("\nthe damaged wire:\n");
        for item in &items {
            said.push_str(&format!("  {}\n", item.short()));
        }
    }
    if let Some(path) = std::env::var_os("CURSIO_CHAOS_REPORT") {
        std::fs::write(&path, &said).unwrap_or_else(|e| panic!("could not write {}: {e}", std::path::Path::new(&path).display()));
    }
    assert!(failures.is_empty(), "{said}");
}
