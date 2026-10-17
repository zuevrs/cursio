mod cursio_plugin;

use cursio_plugin::{CliResult, CommandSpec, Ctx, Doc, Error, Event, Init, InitReply, Node, PanelSpec, Plugin, RailChip, Tone, ToolResult};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io::{self, BufRead, Read}, os::unix::process::CommandExt, path::Path, process::{Command, Stdio}, time::{Duration, Instant}};

unsafe extern "C" { fn kill(pid: i32, sig: i32) -> i32; }
const REFRESH_TTL: Duration = Duration::from_secs(120);
const GH_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckState { Ok, Pending, Failing, Draft }

impl CheckState {
    pub fn label(self) -> &'static str { match self { Self::Ok => "ok", Self::Pending => "pending", Self::Failing => "failing", Self::Draft => "draft" } }
    pub fn tone(self) -> Tone { match self { Self::Ok => Tone::Good, Self::Pending => Tone::Warn, Self::Failing => Tone::Bad, Self::Draft => Tone::Neutral } }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequest { pub number: u64, pub title: String, pub branch: String, pub author: String, pub check: CheckState, pub url: String }

pub fn map_status_rollup(is_draft: bool, rollup: Option<&[Value]>) -> CheckState {
    if is_draft { return CheckState::Draft; }
    let Some(items) = rollup else { return CheckState::Ok };
    let mut pending = false;
    for item in items {
        let state = item.get("state").and_then(Value::as_str).unwrap_or("").to_ascii_uppercase();
        let status = item.get("status").and_then(Value::as_str).unwrap_or("").to_ascii_uppercase();
        let concl = item.get("conclusion").and_then(Value::as_str).unwrap_or("").to_ascii_uppercase();
        if matches!(concl.as_str(), "FAILURE" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE" | "ERROR")
            || matches!(state.as_str(), "FAILURE" | "ERROR") { return CheckState::Failing; }
        if matches!(status.as_str(), "IN_PROGRESS" | "QUEUED" | "PENDING" | "WAITING" | "REQUESTED")
            || state == "PENDING" || (!status.is_empty() && status != "COMPLETED" && concl.is_empty()) { pending = true; }
    }
    if pending { CheckState::Pending } else { CheckState::Ok }
}

pub fn parse_gh_prs(raw: &str) -> Result<Vec<PullRequest>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() { return Ok(Vec::new()); }
    if let Some(rest) = trimmed.strip_prefix("ERROR:") { return Err(classify_gh_error(rest.trim())); }
    let val: Value = serde_json::from_str(trimmed).map_err(|_| classify_gh_error(trimmed))?;
    if let Some(err) = val.get("error").and_then(Value::as_str) { return Err(classify_gh_error(err)); }
    let arr = val.as_array().ok_or_else(|| "unexpected gh pr list output".to_string())?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let number = item.get("number").and_then(Value::as_u64).unwrap_or(0);
        if number == 0 { continue; }
        let sf = |k: &str, d: &str| item.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
        let author = item.get("author").and_then(|a| a.get("login")).and_then(Value::as_str).unwrap_or("unknown").to_string();
        let is_draft = item.get("isDraft").and_then(Value::as_bool).unwrap_or(false);
        let rollup = item.get("statusCheckRollup").and_then(Value::as_array).map(Vec::as_slice);
        out.push(PullRequest {
            number, title: sf("title", "(untitled)"), branch: sf("headRefName", "HEAD"),
            author, check: map_status_rollup(is_draft, rollup), url: sf("url", ""),
        });
    }
    Ok(out)
}

pub fn classify_gh_error(stderr: &str) -> String {
    let lower = stderr.to_ascii_lowercase();
    if ["auth login", "not logged in", "authentication", "not signed in"].iter().any(|p| lower.contains(p)) {
        "gh is not signed in — run gh auth login".to_string()
    } else {
        stderr.lines().next().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("gh pr list failed").to_string()
    }
}

pub fn chip_for_prs(res: &Result<Vec<PullRequest>, String>) -> RailChip {
    match res {
        Err(_) => RailChip::new("prs", "PRs · auth").tone(Tone::Warn).command("refresh"),
        Ok(prs) if prs.is_empty() => RailChip::new("prs", "0 PRs").tone(Tone::Neutral).command("refresh"),
        Ok(prs) => {
            let failing = prs.iter().filter(|p| p.check == CheckState::Failing).count();
            let pending = prs.iter().filter(|p| p.check == CheckState::Pending).count();
            let noun = if prs.len() == 1 { "PR" } else { "PRs" };
            let (label, tone) = if failing > 0 { (format!("{} {noun} · {failing} failing", prs.len()), Tone::Bad) }
                else if pending > 0 { (format!("{} {noun} · {pending} pending", prs.len()), Tone::Good) }
                else { (format!("{} {noun}", prs.len()), Tone::Good) };
            RailChip::new("prs", label).tone(tone).command("refresh")
        }
    }
}

pub fn build_panel_doc(res: &Result<Vec<PullRequest>, String>, filter: &str) -> Doc {
    let head = Node::row(vec![Node::text("Open pull requests").id("title"), Node::spacer(true).id("sp"), Node::button("Refresh", "refresh").id("refresh")]).id("header").prop("gap", "sm");
    let input = Node::input("filter", filter, "Filter pull requests…");
    let q = filter.trim().to_ascii_lowercase();
    let body = match res {
        Err(msg) => Node::card("", vec![Node::text(msg.clone()).id("error-text").tone(Tone::Warn)]).id("error-card"),
        Ok(prs) => {
            let shown: Vec<&PullRequest> = prs.iter().filter(|p| q.is_empty() || format!("#{} {} {}", p.number, p.title, p.branch).to_ascii_lowercase().contains(&q)).collect();
            if shown.is_empty() {
                Node::text("No open pull requests").id("empty-text").tone(Tone::Neutral)
            } else {
                let rows: Vec<Node> = shown.into_iter().map(|pr| {
                    let n = pr.number;
                    Node::row(vec![
                        Node::text(format!("#{n} {}", pr.title)).id(format!("pr-title-{n}")),
                        Node::text(pr.branch.clone()).id(format!("pr-branch-{n}")).tone(Tone::Neutral),
                        Node::badge(pr.check.label(), pr.check.tone()).id(format!("pr-badge-{n}")),
                        Node::button("Open", format!("open:{n}")).id(format!("open-{n}")),
                    ]).id(format!("pr-row-{n}"))
                }).collect();
                Node::table(["PR", "Branch", "Checks", ""]).id("prs-table")
                    .prop("cols", json!([{"label":"PR"},{"label":"Branch","width":58.0},{"label":"Checks","width":52.0},{"label":"","width":46.0,"align":"end"}]))
                    .children(rows)
            }
        }
    };
    Doc::new(Node::col(vec![head, input, body]).prop("gap", "sm"))
}

#[derive(Default)]
struct OpenPrs {
    dir: String, settings: BTreeMap<String, Value>, filter: String, last_cwd: Option<String>,
    last: Option<(Instant, Result<Vec<PullRequest>, String>)>,
}

impl OpenPrs {
    fn fetch(&mut self, ctx: &mut Ctx<'_>) -> Result<Vec<PullRequest>, String> {
        if let Ok(s) = ctx.settings() { self.settings = s; }
        let repo = self.settings.get("repo").and_then(Value::as_str).unwrap_or("").trim().to_string();
        let fixture = std::env::var("GH_MOCK_JSON").ok().filter(|s| !s.trim().is_empty())
            .or_else(|| self.settings.get("fixture").and_then(Value::as_str).map(str::to_string).filter(|s| !s.trim().is_empty()))
            .or_else(|| repo.ends_with(".json").then(|| repo.clone()))
            .or_else(|| { let p = Path::new(&self.dir).join("mock_prs.json"); p.is_file().then(|| p.to_string_lossy().into_owned()) });
        if let Some(path) = fixture {
            return parse_gh_prs(&std::fs::read_to_string(&path).map_err(|e| format!("failed to read fixture {path}: {e}"))?);
        }
        let cwd = (!repo.is_empty() && Path::new(&repo).is_dir()).then(|| repo.clone()).or_else(|| {
            let (focused, panes) = (ctx.panes_focused().ok().flatten(), ctx.panes_list().unwrap_or_default());
            focused.and_then(|id| panes.iter().find(|p| p.id == id).and_then(|p| p.cwd.clone()))
                .or_else(|| panes.into_iter().find_map(|p| p.cwd)).or_else(|| self.last_cwd.clone())
        });
        let limit = self.settings.get("limit").and_then(Value::as_u64).unwrap_or(20).clamp(5, 50).to_string();
        let mut cmd = Command::new("gh");
        cmd.args(["pr", "list", "--json", "number,title,headRefName,author,isDraft,reviewDecision,statusCheckRollup,updatedAt,url", "--limit", &limit])
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
        if let Some(dir) = cwd.as_deref().filter(|d| Path::new(d).is_dir()) { cmd.current_dir(dir); }
        else if !repo.is_empty() { cmd.args(["--repo", &repo]); }
        let mut child = cmd.spawn().map_err(|e| format!("gh is not installed ({e})"))?;
        let (pid, deadline) = (child.id() as i32, Instant::now() + GH_TIMEOUT);
        loop {
            match child.try_wait() {
                Ok(Some(_)) => {
                    let out = child.wait_with_output().map_err(|e| e.to_string())?;
                    return if out.status.success() { parse_gh_prs(&String::from_utf8_lossy(&out.stdout)) }
                    else { Err(classify_gh_error(&String::from_utf8_lossy(&out.stderr))) };
                }
                Ok(None) if Instant::now() >= deadline => {
                    unsafe { let _ = kill(-pid, 9); }
                    let _ = (child.kill(), child.wait());
                    return Err("gh pr list timed out after 10s".to_string());
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(25)),
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    fn refresh(&mut self, ctx: &mut Ctx<'_>, force: bool) {
        if !force && self.last.as_ref().is_some_and(|(at, _)| at.elapsed() < REFRESH_TTL) { return; }
        let res = self.fetch(ctx);
        let _ = ctx.rail_set(chip_for_prs(&res));
        let _ = ctx.panel_set("prs", Some("PRs"), build_panel_doc(&res, &self.filter));
        self.last = Some((Instant::now(), res));
    }
}

impl Plugin for OpenPrs {
    fn init(&mut self, ctx: &mut Ctx<'_>, init: Init) -> Result<InitReply, Error> {
        (self.dir, self.settings) = (init.dir, init.settings);
        self.refresh(ctx, true);
        let chip = self.last.as_ref().map(|(_, r)| chip_for_prs(r)).unwrap_or_else(|| RailChip::new("prs", "0 PRs"));
        Ok(InitReply::new().with_command(CommandSpec::new("refresh", "Refresh Pull Requests")).with_rail_chip(chip).with_panel(PanelSpec::new("prs", "PRs")).with_events(["cwd_changed"]))
    }

    fn command(&mut self, ctx: &mut Ctx<'_>, id: &str, _pane: Option<u32>) -> Result<(), Error> {
        if id == "refresh" { self.refresh(ctx, true); }
        Ok(())
    }

    fn event(&mut self, ctx: &mut Ctx<'_>, event: Event) {
        if let Event::CwdChanged { pane, cwd, .. } = event {
            if pane == 0 && let Some(raw) = cwd.strip_prefix("__input:") && let Ok(inp) = serde_json::from_str::<Value>(raw) {
                if inp.get("ev").and_then(Value::as_str) == Some("edit") && inp.get("id").and_then(Value::as_str) == Some("filter") {
                    self.filter = inp.get("text").and_then(Value::as_str).unwrap_or("").to_string();
                    if let Some((_, ref res)) = self.last { let _ = ctx.panel_set("prs", Some("PRs"), build_panel_doc(res, &self.filter)); }
                    return;
                }
                let act = inp.get("do").and_then(Value::as_str).unwrap_or("");
                if act == "refresh" { self.refresh(ctx, true); }
                else if let Some(n) = act.strip_prefix("open:").and_then(|s| s.parse::<u64>().ok())
                    && let Some((_, Ok(prs))) = &self.last && let Some(pr) = prs.iter().find(|p| p.number == n)
                {
                    let _ = ctx.open(&pr.url);
                    let _ = ctx.toast(Tone::Good, &format!("Opening #{}", pr.number), Some(&pr.url));
                }
                return;
            }
            self.last_cwd = Some(cwd);
            self.refresh(ctx, false);
        }
    }

    fn tool(&mut self, ctx: &mut Ctx<'_>, _name: &str, args: Value) -> Result<ToolResult, Error> {
        self.refresh(ctx, false);
        let q = args.get("filter").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
        match self.last.as_ref().map(|(_, r)| r) {
            Some(Ok(prs)) => {
                let list: Vec<&PullRequest> = prs.iter().filter(|p| q.is_empty() || format!("{} {}", p.title, p.branch).to_ascii_lowercase().contains(&q)).collect();
                Ok(ToolResult::text(serde_json::to_string_pretty(&list).unwrap_or_default()))
            }
            Some(Err(e)) => Ok(ToolResult::error(e.clone())),
            None => Ok(ToolResult::text("[]")),
        }
    }

    fn cli(&mut self, ctx: &mut Ctx<'_>, _name: &str, _args: Vec<String>) -> Result<CliResult, Error> {
        self.refresh(ctx, false);
        match self.last.as_ref().map(|(_, r)| r) {
            Some(Ok(prs)) if !prs.is_empty() => Ok(CliResult::ok(prs.iter().map(|p| format!("#{}\t{}\t{}\t{}\t{}\n", p.number, p.check.label(), p.branch, p.title, p.url)).collect::<String>())),
            Some(Err(e)) => Ok(CliResult::err(1, format!("{e}\n"))),
            _ => Ok(CliResult::ok("No open pull requests\n")),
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
                self.inited = 2; std::thread::sleep(Duration::from_millis(120));
                self.buf = format!("{}\n", json!({ "method": "event", "params": { "kind": "cwd_changed", "pane": 0, "ts": 0, "cwd": "__input:{\"ev\":\"pointer\",\"do\":\"refresh\"}" } })).into_bytes();
            } else if self.inner.read_line(&mut line)? > 0 {
                if self.inited == 0 && line.contains("\"init\"") { self.inited = 1; }
                if line.contains("\"method\":\"input\"") && let Ok(v) = serde_json::from_str::<Value>(&line)
                    && v.get("method").and_then(Value::as_str) == Some("input") && let Some(inp) = v.get("params").and_then(|p| p.get("input")) {
                    line = format!("{}\n", json!({ "method": "event", "params": { "kind": "cwd_changed", "pane": 0, "ts": 0, "cwd": format!("__input:{inp}") } }));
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
    let _ = cursio_plugin::serve(OpenPrs::default(), &mut stdin, &mut stdout);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gh_json_and_maps_status_rollup_to_badges() {
        let raw = r#"[
            {"number":142,"title":"Fix PTY hangup","headRefName":"par/panicfix","author":{"login":"roman"},"isDraft":false,"statusCheckRollup":[{"status":"COMPLETED","conclusion":"SUCCESS"}],"url":"https://github.com/example/cursio/pull/142"},
            {"number":143,"title":"Add plugin host","headRefName":"par/plugins","author":{"login":"roman"},"isDraft":false,"statusCheckRollup":[{"status":"IN_PROGRESS","conclusion":null}],"url":"https://github.com/example/cursio/pull/143"},
            {"number":144,"title":"Broken CI","headRefName":"par/broken","author":{"login":"roman"},"isDraft":false,"statusCheckRollup":[{"status":"COMPLETED","conclusion":"FAILURE"}],"url":"https://github.com/example/cursio/pull/144"},
            {"number":145,"title":"WIP docs","headRefName":"par/wip","author":{"login":"roman"},"isDraft":true,"statusCheckRollup":[],"url":"https://github.com/example/cursio/pull/145"}
        ]"#;
        let prs = parse_gh_prs(raw).expect("valid gh json");
        assert_eq!((prs[0].check, prs[1].check, prs[2].check, prs[3].check), (CheckState::Ok, CheckState::Pending, CheckState::Failing, CheckState::Draft));
        let chip = chip_for_prs(&Ok(prs));
        assert_eq!((chip.label.as_str(), chip.tone), ("4 PRs · 1 failing", Some(Tone::Bad)));
    }

    #[test]
    fn empty_and_unauthenticated_states_produce_clear_messages_and_chips() {
        let empty = parse_gh_prs("[]").expect("empty");
        assert_eq!(chip_for_prs(&Ok(empty.clone())).label, "0 PRs");
        assert!(build_panel_doc(&Ok(empty), "").to_value().to_string().contains("No open pull requests"));
        let err = classify_gh_error("To get started with GitHub CLI, please run:  gh auth login");
        assert_eq!(err, "gh is not signed in — run gh auth login");
        assert!(build_panel_doc(&Err(err), "").to_value().to_string().contains("gh is not signed in — run gh auth login"));
    }
}
