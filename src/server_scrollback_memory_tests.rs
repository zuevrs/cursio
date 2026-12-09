//! What the server holds for panes with a long history: a measurement made on purpose and not a check, so each of these tests ends at once, saying `SKIPPED`, unless `CURSIO_MEASURE_SCROLLBACK` is set (the
//! count of tests that are ignored only goes down, so they are not `#[ignore]`d). Each is run by itself, one after the other, because the memory of a program is not given back to the system when a pane
//! is dropped and a second measure in the same run would start from the first one's high-water mark:
//!
//! `CURSIO_MEASURE_SCROLLBACK=1 cargo test --locked --release --features offscreen server::scrollback_memory::NAME -- --nocapture --test-threads=1`
//!
//! Ten panes of 100,000 lines at 110 columns hold about 3 GB while they are whole, so run it on a computer with room. Each reads the memory that this program holds before the panes are made and after
//! they are fed (`project::proc_stat_of`) and says it beside what the cells of the history should cost (24 bytes for each column of each row, the figure that `server_light.rs` is made on): the one thing
//! that is asserted is that the history really is held that way, in terminals that are fed through the server's own parse (`PaneInner::parse_output`).

use super::light::Cold;
use super::light_tests::{cell_bytes, feed, lighten, numbers, pane_of, snapshot_of, varied};
use super::*;

const MB: f64 = 1024.0 * 1024.0;

/// Whether the measurements are asked for (`CURSIO_MEASURE_SCROLLBACK` is set). They take seconds and up to 3 GB, so a test that is not asked says so and ends.
fn asked(what: &str) -> bool {
    let asked = std::env::var_os("CURSIO_MEASURE_SCROLLBACK").is_some();
    if !asked {
        eprintln!("SKIPPED: {what} is a measurement: run it by itself with CURSIO_MEASURE_SCROLLBACK=1 and --nocapture");
    }
    asked
}

/// What this program holds in memory now, in bytes (the resident size the system tells); 0 where it cannot be told.
fn resident() -> u64 {
    crate::project::proc_stat_of(std::process::id(), 0).map_or(0, |stat| stat.rss_bytes)
}

fn mb(bytes: f64) -> f64 {
    bytes / MB
}

/// The lines of an agent's log as a person scrolls back through them: a path and a line number, then a sentence of four to seventeen words, no colour. The shape of the text, not what it says, is
/// what the pack of the lightening works on.
fn agent_log(lines: usize) -> Vec<u8> {
    const WORDS: [&str; 16] = [
        "compiling", "warning", "unused", "variable", "error", "expected", "found", "function", "returns", "pane", "server", "window", "thread", "session", "token", "output",
    ];
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut out = Vec::with_capacity(lines * 90);
    for number in 0..lines {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let mut line = format!("src/module_{}/part_{}.rs:{}: ", seed % 97, (seed >> 8) % 31, number % 5000);
        for at in 0..4 + (seed % 14) as usize {
            line.push_str(WORDS[((seed >> (at * 3)) % 16) as usize]);
            line.push(' ');
        }
        out.extend_from_slice(line.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    out
}

/// What was measured of `count` panes of the server, each fed `lines` lines at `columns` columns with room for `scrollback` rows of history.
struct Measured {
    history: usize,
    fed_in: Duration,
    whole: u64,
    estimate: usize,
    snapshot: usize,
    snapshot_in: Duration,
    packed: usize,
    packed_in: Duration,
    after_pack: u64,
}

/// Makes `count` panes, feeds each the same `bytes`, and says what they hold whole, what a window that attaches to one is sent, and what is left once the server has let go of the old rows of every pane
/// (the pack, and what the program holds after it, which is not what the pack is: freed memory is kept by the allocator for the next use).
fn measure(count: usize, scrollback: usize, columns: u16, bytes: &[u8]) -> Measured {
    let server = Server::new_test_server();
    let base = resident();
    let began = Instant::now();
    let panes: Vec<_> = (1..=count as u32).map(|id| pane_of(&server, id, scrollback, columns, 32)).collect();
    for (pane, _) in &panes {
        feed(pane, bytes);
    }
    let fed_in = began.elapsed();
    let whole = resident().saturating_sub(base);
    let history: usize = panes.iter().map(|(pane, _)| lock(&pane.inner).term.history_size()).sum();
    let at = Instant::now();
    let snapshot = snapshot_of(&panes[0].0).len();
    let snapshot_in = at.elapsed();
    let at = Instant::now();
    let _let_go: usize = panes.iter().map(|(pane, _)| lighten(pane)).sum();
    let packed_in = at.elapsed();
    let packed: usize = panes.iter().map(|(pane, _)| lock(&pane.inner).light.cold.as_ref().map_or(0, Cold::bytes)).sum();
    let after_pack = resident().saturating_sub(base);
    Measured { history, fed_in, whole, estimate: cell_bytes(history, columns as usize), snapshot, snapshot_in, packed, packed_in, after_pack }
}

/// One row of the table that is read from the output.
fn said(what: &str, count: usize, columns: u16, measured: &Measured) {
    let per_pane = measured.history / count.max(1);
    eprintln!(
        "{what}: {count} panes x {per_pane} history rows x {columns} columns | fed in {:.1} s | whole: held {:.0} MB (cells {:.0} MB, {:.2} of it) | a window attaching to one is sent {:.1} MB, made in {:.2} s | \
         lightened: pack {:.0} MB, built in {:.1} s, program holds {:.0} MB",
        measured.fed_in.as_secs_f64(),
        mb(measured.whole as f64),
        mb(measured.estimate as f64),
        measured.whole as f64 / measured.estimate.max(1) as f64,
        mb(measured.snapshot as f64),
        measured.snapshot_in.as_secs_f64(),
        mb(measured.packed as f64),
        measured.packed_in.as_secs_f64(),
        mb(measured.after_pack as f64),
    );
}

/// The reference case: ten panes that each have the whole of the 100,000 rows that Settings lets the history be.
#[test]
fn ten_panes_of_a_hundred_thousand_lines() {
    if !asked("ten panes of 100,000 lines") {
        return;
    }
    let measured = measure(10, 100_000, 110, &agent_log(100_500));
    said("agent log", 10, 110, &measured);
    assert!(measured.history >= 10 * 99_000, "the history is the 100,000 rows that the panes were given room for: {}", measured.history);
    if measured.whole > 0 {
        assert!(measured.whole as f64 > 0.5 * measured.estimate as f64, "the cells are held and not shared: {} of {}", measured.whole, measured.estimate);
    }
}

/// The default: ten panes with the 10,000 rows that a new person has, for the table to be set beside.
#[test]
fn ten_panes_of_the_default_ten_thousand_lines() {
    if !asked("ten panes of 10,000 lines") {
        return;
    }
    let measured = measure(10, 10_000, 110, &agent_log(10_500));
    said("agent log", 10, 110, &measured);
    assert!(measured.history >= 10 * 9_900, "{}", measured.history);
}

/// A wide window: the width is the other half of the cost of a row.
#[test]
fn one_pane_of_a_hundred_thousand_lines_at_200_columns() {
    if !asked("one pane of 100,000 lines at 200 columns") {
        return;
    }
    let measured = measure(1, 100_000, 200, &agent_log(100_500));
    said("agent log", 1, 200, &measured);
    assert!(measured.history >= 99_000, "{}", measured.history);
}

/// What the rows of 100,000 lines pack to when the server lets go of them, for three kinds of output: a number on each line (the best case), the lines of a log, and every kind of style at once (the hard
/// case of the tests of the pack). Logical sizes, which no allocator changes.
#[test]
fn what_a_hundred_thousand_lines_of_each_kind_pack_to() {
    if !asked("what 100,000 lines pack to") {
        return;
    }
    for (what, bytes) in [("numbers", numbers(100_500)), ("agent log", agent_log(100_500)), ("every style", varied(100_500, 7))] {
        let server = Server::new_test_server();
        let (pane, _inputs) = pane_of(&server, 1, 100_000, 110, 32);
        feed(&pane, &bytes);
        let held = lock(&pane.inner).term.history_size();
        let at = Instant::now();
        let let_go = lighten(&pane);
        let took = at.elapsed();
        let packed = lock(&pane.inner).light.cold.as_ref().map_or(0, Cold::bytes);
        eprintln!(
            "{what}: {held} history rows x 110 columns: cells {:.0} MB, pack of {let_go} rows {:.1} MB ({:.0} to 1), built in {:.2} s",
            mb(cell_bytes(let_go, 110) as f64),
            mb(packed as f64),
            cell_bytes(let_go, 110) as f64 / packed.max(1) as f64,
            took.as_secs_f64()
        );
        assert!(held >= 99_000, "{what}: {held}");
        assert!(packed < cell_bytes(let_go, 110), "{what}: the pack is smaller than the rows it holds");
    }
}
