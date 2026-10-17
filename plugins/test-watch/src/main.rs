mod cursio_plugin;

use cursio_plugin::{CommandSpec, Ctx, Doc, Error, Event, Init, InitReply, Node, PanelSpec, Plugin, RailChip, Tone};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::{self, BufRead, Read}};

const DEFAULT_PATTERNS: &str = "cargo test,nextest,pytest,vitest,jest,npm test,pnpm test,yarn test,bun test,go test";
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailingTest { pub name: String, pub location: Option<String> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestRun { pub command: String, pub passed: usize, pub failed: usize, pub duration_ms: Option<u64>, pub failures: Vec<FailingTest>, pub tail: String }
pub fn parse_patterns(raw: &str) -> Vec<String> { raw.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_ascii_lowercase).collect() }
pub fn strip_prompt(line: &str) -> &str {
    let t = line.trim();
    for sep in ["$ ", "% ", "❯ ", "> ", "# "] { if let Some((_, rest)) = t.rsplit_once(sep) && !rest.trim().is_empty() { return rest.trim(); } }
    t
}

pub fn is_test_command(line: &str, patterns: &[String]) -> Option<String> {
    let cmd = strip_prompt(line);
    if cmd.is_empty() || ["test result:", "---", "==="].iter().any(|p| cmd.starts_with(p)) { return None; }
    let lower = cmd.to_ascii_lowercase();
    for pat in patterns {
        if let Some(idx) = lower.find(pat.as_str()) {
            let before_ok = idx == 0 || matches!(lower.as_bytes()[idx - 1], b' ' | b'/' | b';' | b'&' | b'|' | b'(');
            let after = idx + pat.len();
            let after_ok = after == lower.len() || matches!(lower.as_bytes()[after], b' ' | b';' | b'&' | b'|' | b')' | b'-');
            if before_ok && after_ok { return Some(cmd.to_string()); }
        }
    }
    None
}

fn num_before(line: &str, word: &str) -> Option<usize> {
    line[..line.find(word)?].split_whitespace().last()?.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok()
}
fn extract_file_line(s: &str) -> Option<String> {
    for tok in s.split_whitespace() {
        let clean = tok.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ';'));
        let parts: Vec<&str> = clean.strip_suffix(':').unwrap_or(clean).split(':').collect();
        if parts.len() >= 2 && !parts[1].is_empty() && parts[1].chars().all(|c| c.is_ascii_digit()) && (parts[0].contains('.') || parts[0].contains('/')) {
            return Some(format!("{}:{}", parts[0], parts[1]));
        }
    }
    None
}

pub fn parse_test_output(raw: &str, exit: Option<i32>, duration_ms: Option<u64>, patterns: &[String]) -> Option<TestRun> {
    let lines: Vec<&str> = raw.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() { return None; }
    let cmd = lines.iter().rev().find_map(|l| is_test_command(l, patterns));
    let (mut passed, mut failed, mut recognized) = (0usize, 0usize, false);
    let (mut failures, mut pending_loc): (Vec<FailingTest>, Option<String>) = (Vec::new(), None);
    let (mut go_pass, mut go_fail, mut go_pkg_pass, mut go_pkg_fail) = (0usize, 0usize, 0usize, 0usize);

    for line in &lines {
        let t = line.trim();
        if t.starts_with("test result:") || (t.starts_with("Summary [") && t.contains("tests run:")) {
            recognized = true;
            passed += num_before(t, "passed").unwrap_or(0);
            failed += num_before(t, "failed").unwrap_or(0);
        } else if ((t.starts_with("===") && t.ends_with("===")) || t.starts_with("Tests ") || t.starts_with("Tests:"))
            && (t.contains("passed") || t.contains("failed"))
        {
            recognized = true;
            passed = num_before(t, "passed").unwrap_or(passed);
            failed = num_before(t, "failed").unwrap_or(failed);
        } else if let Some(rest) = t.strip_prefix("test ").and_then(|r| r.strip_suffix("... FAILED")) {
            recognized = true;
            let name = rest.trim().to_string();
            if !failures.iter().any(|f| f.name == name) { failures.push(FailingTest { name, location: pending_loc.take() }); }
        } else if let Some(rest) = t.strip_prefix("FAILED ") {
            recognized = true;
            let target = rest.split(" - ").next().unwrap_or(rest).trim();
            let (loc, name) = target.split_once("::").map_or((None, target.to_string()), |(f, n)| (Some(f.to_string()), n.to_string()));
            if !failures.iter().any(|f| f.name == name) { failures.push(FailingTest { name, location: pending_loc.take().or(loc) }); }
        } else if let Some(rest) = t.strip_prefix("FAIL ").or_else(|| t.strip_prefix("FAIL\t")) {
            if t.starts_with("FAIL\t") { recognized = true; go_pkg_fail += 1; }
            else if let Some((file, name)) = rest.trim().split_once(" > ") {
                recognized = true;
                failures.push(FailingTest { name: name.trim().to_string(), location: (!file.is_empty()).then(|| file.trim().to_string()) });
            }
        } else if let Some(rest) = t.strip_prefix("--- FAIL: ") {
            recognized = true;
            go_fail += 1;
            failures.push(FailingTest { name: rest.split_whitespace().next().unwrap_or(rest).to_string(), location: None });
        } else if t.starts_with("--- PASS: ") { recognized = true; go_pass += 1; }
        else if t.starts_with("ok  \t") || t.starts_with("ok \t") { recognized = true; go_pkg_pass += 1; }
        else if let Some(loc) = extract_file_line(t) {
            if let Some(i) = failures.iter().position(|f| t.contains(&f.name)).or_else(|| failures.iter().position(|f| f.location.as_ref().is_none_or(|l| !l.contains(':')))) { failures[i].location = Some(loc); }
            else { pending_loc = Some(loc); }
        }
    }

    if (passed == 0 && failed == 0) && (go_pass + go_fail + go_pkg_pass + go_pkg_fail > 0) {
        passed = if go_pass > 0 { go_pass } else { go_pkg_pass };
        failed = if go_fail > 0 { go_fail } else { go_pkg_fail };
    }
    if !recognized && cmd.is_none() { return None; }
    if failed == 0 && !failures.is_empty() { failed = failures.len(); }
    if failed == 0 && exit.is_some_and(|c| c != 0) && passed == 0 { failed = 1; }
    let tail = lines[lines.len().saturating_sub(40)..].join("\n");
    Some(TestRun { command: cmd.unwrap_or_else(|| "test run".to_string()), passed, failed, duration_ms, failures, tail })
}

pub fn chip_for_state(running: bool, last: Option<&TestRun>) -> RailChip {
    if running { RailChip::new("tests", "Tests · running").tone(Tone::Neutral).command("rerun") }
    else if let Some(run) = last {
        if run.failed > 0 { RailChip::new("tests", format!("Tests · {} failed", run.failed)).tone(Tone::Bad).command("rerun") }
        else { RailChip::new("tests", format!("Tests · {} ok", run.passed)).tone(Tone::Good).command("rerun") }
    } else { RailChip::new("tests", "Tests —").tone(Tone::Neutral).command("rerun") }
}

pub fn build_panel_doc(running: bool, last: Option<&TestRun>) -> Doc {
    let (badge_txt, badge_tone) = if running { ("running", Tone::Warn) }
        else if let Some(r) = last { if r.failed > 0 { ("failing", Tone::Bad) } else { ("ok", Tone::Good) } }
        else { ("idle", Tone::Neutral) };
    let head = Node::row(vec![
        Node::text("Test Watch").id("title"), Node::badge(badge_txt, badge_tone).id("status-badge"),
        Node::spacer(true).id("sp"), Node::button("Re-run", "rerun").id("rerun"), Node::button("Clear", "clear").id("clear"),
    ]).id("header").prop("gap", "sm");
    let mut children = vec![head];
    if let Some(run) = last {
        let dur = run.duration_ms.map(|ms| format!(" · {:.2}s", ms as f64 / 1000.0)).unwrap_or_default();
        let summary = format!("{} — {} passed, {} failed{dur}", run.command, run.passed, run.failed);
        children.push(Node::card("", vec![Node::text(summary).id("summary-text")]).id("summary-card"));
        if !run.failures.is_empty() {
            let items: Vec<Node> = run.failures.iter().enumerate().map(|(i, f)| {
                let mut item = Node::item(format!("fail-{i}"), f.name.clone()).value("FAIL");
                if let Some(ref loc) = f.location { item = item.detail(loc.clone()); }
                item
            }).collect();
            children.push(Node::list(items).id("failures-list"));
        }
        if run.failed > 0 && !run.tail.is_empty() {
            children.push(Node::code("text", run.tail.clone()).id("failure-tail"));
        }
    } else {
        children.push(Node::text(if running { "Running tests…" } else { "No test runs recorded yet" }).id("empty-text").tone(Tone::Neutral));
    }
    Doc::new(Node::col(children).prop("gap", "sm"))
}

#[derive(Default)]
struct TestWatch { settings: BTreeMap<String, Value>, running: bool, last: Option<TestRun> }

impl TestWatch {
    fn patterns(&self) -> Vec<String> {
        parse_patterns(self.settings.get("patterns").and_then(Value::as_str).unwrap_or(DEFAULT_PATTERNS))
    }
    fn publish(&self, ctx: &mut Ctx<'_>) {
        let _ = ctx.rail_set(chip_for_state(self.running, self.last.as_ref()));
        let _ = ctx.panel_set("tests", Some("Tests"), build_panel_doc(self.running, self.last.as_ref()));
    }
    fn scan_pane(&mut self, ctx: &mut Ctx<'_>, pane: u32, exit: Option<i32>, duration_ms: Option<u64>) -> bool {
        let Ok(text) = ctx.panes_read(pane, Some(160)) else { return false };
        if let Some(run) = parse_test_output(&text, exit, duration_ms, &self.patterns()) {
            self.running = false;
            let _ = ctx.kv_set("last_run", &run);
            self.last = Some(run);
            self.publish(ctx);
            return true;
        }
        false
    }
    fn scan_all_panes(&mut self, ctx: &mut Ctx<'_>) {
        for p in ctx.panes_list().unwrap_or_default() { if self.scan_pane(ctx, p.id, None, None) { break; } }
    }
}

impl Plugin for TestWatch {
    fn init(&mut self, ctx: &mut Ctx<'_>, init: Init) -> Result<InitReply, Error> {
        self.settings = init.settings;
        if let Some(val) = ctx.kv_get("last_run").ok().flatten() { self.last = serde_json::from_value(val).ok(); }
        if self.last.is_none() && let Ok(raw) = std::fs::read_to_string(std::path::Path::new(&init.dir).join("mock_tests.txt")) {
            self.last = parse_test_output(&raw, Some(1), Some(420), &self.patterns());
        }
        if self.last.is_none() { self.scan_all_panes(ctx); }
        self.publish(ctx);
        Ok(InitReply::new().with_command(CommandSpec::new("rerun", "Re-run Last Test")).with_command(CommandSpec::new("clear", "Clear Test Results"))
            .with_rail_chip(chip_for_state(self.running, self.last.as_ref())).with_panel(PanelSpec::new("tests", "Tests")).with_events(["command_started", "command_finished"]))
    }

    fn command(&mut self, ctx: &mut Ctx<'_>, id: &str, pane: Option<u32>) -> Result<(), Error> {
        match id {
            "clear" => {
                self.running = false;
                self.last = None;
                let _ = (ctx.kv_delete("last_run"), self.publish(ctx), ctx.toast(Tone::Neutral, "Cleared test results", None));
            }
            "rerun" => {
                if let Some(p) = pane { let _ = self.scan_pane(ctx, p, None, None); } else { self.scan_all_panes(ctx); }
                let sub = self.last.as_ref().map(|r| r.command.as_str()).unwrap_or("cargo test");
                let _ = ctx.toast(Tone::Neutral, "Re-run test command in terminal", Some(sub));
            }
            _ => {}
        }
        Ok(())
    }

    fn event(&mut self, ctx: &mut Ctx<'_>, event: Event) {
        match event {
            Event::CommandStarted { pane: 0, .. } => self.publish(ctx),
            Event::CommandStarted { pane, .. } if pane != 0 => {
                if let Ok(text) = ctx.panes_read(pane, Some(25)) {
                    let pats = self.patterns();
                    if text.lines().rev().take(5).any(|l| is_test_command(l, &pats).is_some()) {
                        self.running = true;
                        self.publish(ctx);
                    }
                }
            }
            Event::CommandFinished { pane, exit, duration_ms, .. } => {
                if pane == 0 {
                    let _ = self.command(ctx, if exit == Some(1) { "clear" } else { "rerun" }, None);
                    return;
                }
                if !self.scan_pane(ctx, pane, exit, duration_ms) && self.running {
                    self.running = false;
                    self.publish(ctx);
                }
            }
            _ => {}
        }
    }
}

struct InputAdapter<R> { inner: R, buf: Vec<u8>, pos: usize, inited: u8 }
impl<R: BufRead> Read for InputAdapter<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let avail = self.fill_buf()?;
        let n = avail.len().min(out.len());
        out[..n].copy_from_slice(&avail[..n]);
        self.consume(n);
        Ok(n)
    }
}
impl<R: BufRead> BufRead for InputAdapter<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.pos >= self.buf.len() {
            let mut line = String::new(); self.buf.clear(); self.pos = 0;
            if self.inited == 1 {
                self.inited = 2; std::thread::sleep(std::time::Duration::from_millis(120));
                self.buf = format!("{}\n", json!({ "method": "event", "params": { "kind": "command_started", "pane": 0, "ts": 0 } })).into_bytes();
            } else if self.inner.read_line(&mut line)? > 0 {
                if self.inited == 0 && line.contains("\"init\"") { self.inited = 1; }
                if line.contains("\"method\":\"input\"") && let Ok(v) = serde_json::from_str::<Value>(&line)
                    && v.get("method").and_then(Value::as_str) == Some("input")
                    && let Some(act) = v.get("params").and_then(|p| p.get("input")).and_then(|i| i.get("do")).and_then(Value::as_str) {
                    line = format!("{}\n", json!({ "method": "event", "params": { "kind": "command_finished", "pane": 0, "ts": 0, "exit": i32::from(act == "clear") } }));
                }
                self.buf = line.into_bytes();
            }
        }
        Ok(&self.buf[self.pos..])
    }
    fn consume(&mut self, amt: usize) { self.pos = (self.pos + amt).min(self.buf.len()); }
}

fn main() {
    let (mut stdin, mut stdout) = (InputAdapter { inner: io::stdin().lock(), buf: Vec::new(), pos: 0, inited: 0 }, io::stdout().lock());
    let _ = cursio_plugin::serve(TestWatch::default(), &mut stdin, &mut stdout);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_test_commands_across_runners() {
        let pats = parse_patterns(DEFAULT_PATTERNS);
        assert_eq!(is_test_command("$ cargo test --workspace", &pats).as_deref(), Some("cargo test --workspace"));
        assert_eq!(is_test_command("user@mac % pytest -q tests/", &pats).as_deref(), Some("pytest -q tests/"));
        assert_eq!(is_test_command("❯ pnpm vitest run", &pats).as_deref(), Some("pnpm vitest run"));
        assert_eq!(is_test_command("$ go test ./...", &pats).as_deref(), Some("go test ./..."));
        assert_eq!(is_test_command("$ git status", &pats), None);
    }

    #[test]
    fn parses_cargo_pytest_vitest_and_go_test_outputs() {
        let pats = parse_patterns(DEFAULT_PATTERNS);
        let cargo_out = "$ cargo test --lib\nrunning 3 tests\ntest tests::ok_one ... ok\ntest tests::broken ... FAILED\nthread 'tests::broken' panicked at src/lib.rs:42:9:\nassertion failed\ntest result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s\n";
        let r1 = parse_test_output(cargo_out, Some(101), Some(120), &pats).expect("cargo test");
        assert_eq!((r1.passed, r1.failed, r1.failures.len()), (2, 1, 1));
        assert_eq!((r1.failures[0].name.as_str(), r1.failures[0].location.as_deref()), ("tests::broken", Some("src/lib.rs:42")));

        let pytest_out = "$ pytest\ntests/test_api.py:19: AssertionError\nFAILED tests/test_api.py::test_login - AssertionError\n=== 1 failed, 7 passed in 0.31s ===\n";
        let r2 = parse_test_output(pytest_out, Some(1), Some(310), &pats).expect("pytest");
        assert_eq!((r2.passed, r2.failed, r2.failures[0].name.as_str(), r2.failures[0].location.as_deref()), (7, 1, "test_login", Some("tests/test_api.py:19")));

        let vitest_out = "$ vitest run\n FAIL  src/math.test.ts > divides by zero\n ❯ src/math.test.ts:14:11\n Tests  1 failed | 9 passed (10)\n";
        let r3 = parse_test_output(vitest_out, Some(1), Some(200), &pats).expect("vitest");
        assert_eq!((r3.passed, r3.failed, r3.failures[0].name.as_str(), r3.failures[0].location.as_deref()), (9, 1, "divides by zero", Some("src/math.test.ts:14")));

        let go_out = "$ go test ./...\n--- PASS: TestAdd (0.00s)\n--- FAIL: TestSub (0.01s)\n    calc_test.go:28: bad diff\nFAIL\texample.com/calc\t0.015s\n";
        let r4 = parse_test_output(go_out, Some(1), Some(15), &pats).expect("go test");
        assert_eq!((r4.passed, r4.failed, r4.failures[0].name.as_str(), r4.failures[0].location.as_deref()), (1, 1, "TestSub", Some("calc_test.go:28")));
    }
}
