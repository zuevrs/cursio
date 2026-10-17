mod cursio_plugin;

use cursio_plugin::{AgentStartOpts, CommandSpec, Ctx, Error, Init, InitReply, Plugin, Tone};
use serde_json::Value;
use std::collections::BTreeMap;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

unsafe extern "C" { fn kill(pid: i32, sig: i32) -> i32; }

pub const MAX_DIFF_BYTES: usize = 32 * 1024;
const GIT_TIMEOUT: Duration = Duration::from_secs(5);
const DEFAULT_FOCUS: &str = "bugs, regressions, missing edge cases, and security";

pub const CHECKLIST_TEXT: &str = "Review the current changes against this checklist:\n\
- [ ] Logic bugs, off-by-one errors, or unhandled error paths\n\
- [ ] Regressions in existing behavior or public APIs\n\
- [ ] Missing unit or integration test coverage for edge cases\n\
- [ ] Security, injection, path traversal, or permission boundary issues";

pub fn count_changed_files(status: &str, diff: &str) -> usize {
    let from_status = status.lines().filter(|l| !l.trim().is_empty()).count();
    if from_status > 0 {
        from_status
    } else {
        diff.lines().filter(|l| l.starts_with("diff --git ")).count().max(usize::from(!diff.trim().is_empty()))
    }
}

pub fn truncate_diff(diff: &str, total_files: usize) -> String {
    if diff.len() <= MAX_DIFF_BYTES {
        return diff.to_string();
    }
    let mut end = MAX_DIFF_BYTES;
    while end > 0 && !diff.is_char_boundary(end) {
        end -= 1;
    }
    format!(
        "{}\n… (diff truncated at 32 KiB; {total_files} files changed in total)",
        &diff[..end]
    )
}

pub fn build_review_prompt(status: &str, diff: &str, focus: &str, total_files: usize) -> String {
    let focus_clean = if focus.trim().is_empty() { DEFAULT_FOCUS } else { focus.trim() };
    let bounded_diff = truncate_diff(diff, total_files);
    let status_block = if status.trim().is_empty() { "(no status lines)" } else { status.trim() };
    format!(
        "Perform a read-only code review of the uncommitted git changes below.\n\
         Do NOT modify, stage, or commit any files.\n\
         Focus on: {focus_clean}.\n\
         Report each concrete finding as `file:line — [severity] — issue and minimal fix`.\n\n\
         ## git status --porcelain ({total_files} file(s))\n\
         ```text\n{status_block}\n```\n\n\
         ## git diff HEAD\n\
         ```diff\n{bounded_diff}\n```"
    )
}

pub fn prepare_review(status: &str, diff: &str, focus: &str) -> Option<(usize, String)> {
    if status.trim().is_empty() && diff.trim().is_empty() {
        return None;
    }
    let files = count_changed_files(status, diff);
    Some((files, build_review_prompt(status, diff, focus, files)))
}

fn run_git(cwd: &str, args: &[&str]) -> Result<String, String> {
    let mut child = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|e| format!("failed to run git: {e}"))?;
    let (pid, deadline) = (child.id() as i32, Instant::now() + GIT_TIMEOUT);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let out = child.wait_with_output().map_err(|e| e.to_string())?;
                if !out.status.success() {
                    return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
                }
                return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
            }
            Ok(None) if Instant::now() >= deadline => {
                unsafe { let _ = kill(-pid, 9); }
                let _ = (child.kill(), child.wait());
                return Err("git command timed out".to_string());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

#[derive(Default)]
struct Reviewer {
    settings: BTreeMap<String, Value>,
}

impl Reviewer {
    fn resolve_cwd(&self, ctx: &mut Ctx<'_>, pane: Option<u32>) -> String {
        let focused = pane.or_else(|| ctx.panes_focused().ok().flatten());
        let panes = ctx.panes_list().unwrap_or_default();
        focused
            .and_then(|id| panes.iter().find(|p| p.id == id).and_then(|p| p.cwd.clone()))
            .or_else(|| panes.into_iter().find_map(|p| p.cwd))
            .or_else(|| std::env::var("REVIEWER_CWD").ok().filter(|s| !s.trim().is_empty()))
            .or_else(|| std::env::current_dir().ok().map(|p| p.to_string_lossy().into_owned()))
            .unwrap_or_else(|| ".".to_string())
    }

    fn review_diff(&mut self, ctx: &mut Ctx<'_>, pane: Option<u32>) -> Result<(), Error> {
        if let Ok(s) = ctx.settings() { self.settings = s; }
        let cwd = self.resolve_cwd(ctx, pane);
        if !Path::new(&cwd).is_dir() {
            let _ = ctx.toast(Tone::Warn, "Review failed", Some("No valid working directory found"));
            return Ok(());
        }
        let status = match run_git(&cwd, &["status", "--porcelain", "--"]) {
            Ok(s) => s,
            Err(e) => {
                let _ = ctx.toast(Tone::Warn, "Not a git repository", Some(&e));
                return Ok(());
            }
        };
        let diff = run_git(&cwd, &["diff", "HEAD", "--"])
            .or_else(|_| run_git(&cwd, &["diff", "--"]))
            .unwrap_or_default();
        let focus = self.settings.get("focus").and_then(Value::as_str).unwrap_or(DEFAULT_FOCUS);
        let Some((files, prompt)) = prepare_review(&status, &diff, focus) else {
            let _ = ctx.toast(Tone::Neutral, "Working tree is clean — nothing to review", None);
            return Ok(());
        };
        let agent = self.settings.get("agent").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("claude");
        let mut opts = AgentStartOpts::new(agent, prompt);
        opts.name = Some("Review".to_string());
        opts.cwd = Some(cwd);
        opts.parent = pane.or_else(|| ctx.panes_focused().ok().flatten());
        match ctx.agents_start(opts) {
            Ok(_) => { let _ = ctx.toast(Tone::Good, "Started review agent", Some(&format!("{files} file(s) in uncommitted diff"))); }
            Err(e) => { let _ = ctx.toast(Tone::Bad, "Failed to start review agent", Some(&e.message)); }
        }
        Ok(())
    }

    fn insert_checklist(&mut self, ctx: &mut Ctx<'_>, pane: Option<u32>) -> Result<(), Error> {
        let Some(target) = pane.or_else(|| ctx.panes_focused().ok().flatten()) else {
            let _ = ctx.toast(Tone::Warn, "No active Thread pane", None);
            return Ok(());
        };
        if let Err(e) = ctx.compose_insert(target, CHECKLIST_TEXT) {
            let _ = ctx.toast(Tone::Warn, "Could not insert review checklist", Some(&e.message));
        }
        Ok(())
    }
}

impl Plugin for Reviewer {
    fn init(&mut self, _ctx: &mut Ctx<'_>, init: Init) -> Result<InitReply, Error> {
        self.settings = init.settings;
        Ok(InitReply::new()
            .with_command(CommandSpec::new("review-diff", "Review Uncommitted Diff"))
            .with_command(CommandSpec::new("insert-checklist", "Insert Review Checklist")))
    }

    fn command(&mut self, ctx: &mut Ctx<'_>, id: &str, pane: Option<u32>) -> Result<(), Error> {
        match id {
            "review-diff" => self.review_diff(ctx, pane),
            "insert-checklist" => self.insert_checklist(ctx, pane),
            _ => Ok(()),
        }
    }
}

fn main() {
    cursio_plugin::run(Reviewer::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_large_diffs_at_32_kib_and_reports_total_files() {
        let small = "diff --git a/src/a.rs b/src/a.rs\n+let x = 1;\n";
        assert_eq!(truncate_diff(small, 1), small);

        let large = "a".repeat(MAX_DIFF_BYTES + 500);
        let truncated = truncate_diff(&large, 4);
        assert!(truncated.starts_with(&"a".repeat(MAX_DIFF_BYTES)));
        assert!(truncated.ends_with("… (diff truncated at 32 KiB; 4 files changed in total)"));
    }

    #[test]
    fn refuses_clean_working_tree_and_builds_structured_prompt_when_dirty() {
        assert!(prepare_review("", "", DEFAULT_FOCUS).is_none());
        assert!(prepare_review("   \n  ", "\n", DEFAULT_FOCUS).is_none());

        let status = " M src/main.rs\n?? src/new.rs\n";
        let diff = "diff --git a/src/main.rs b/src/main.rs\n@@ -1 +1 @@\n-old\n+new\n";
        let (files, prompt) = prepare_review(status, diff, "race conditions and panics").expect("dirty tree");
        assert_eq!(files, 2);
        assert!(prompt.contains("Focus on: race conditions and panics."));
        assert!(prompt.contains("M src/main.rs"));
        assert!(prompt.contains("+new"));
        assert!(prompt.contains("Do NOT modify, stage, or commit any files."));
    }
}
