//! A probe: each test reads one recording, prints what the Thread made of it by failing, and is taken out again once the tables below it are written.

use super::kit::*;
use super::*;
use crate::vendors::VendorId;

macro_rules! probe {
    ($name:ident, $agent:expr, $file:expr) => {
        #[test]
        fn $name() {
            let rec = Recording::read($file);
            panic!("\nPROBE\n{}", facts($agent, &rec));
        }
    };
}

probe!(probe_claude, VendorId::Claude, "src/acp/tests/captures/claude-2026-12-10-history.jsonl");
probe!(probe_codex, VendorId::Codex, "src/acp/tests/captures/codex-2026-12-10-history.jsonl");
probe!(probe_omp, VendorId::Omp, "src/acp/tests/wires/omp-18.13.3-acp-handshake.jsonl");
probe!(probe_pi, VendorId::Pi, "src/vendors/traces/pi/pi_first.jsonl");
probe!(probe_cursor, VendorId::Cursor, "src/acp/tests/captures/cursor-2026-11-25-long-command.jsonl");
probe!(probe_opencode, VendorId::OpenCode, "src/acp/tests/captures/opencode-2026-12-11-history.jsonl");
probe!(probe_dsh, VendorId::Dsh, "src/acp/tests/wires/dsh-0.0.1-handshake.jsonl");
probe!(probe_droid, VendorId::Droid, "src/acp/tests/captures/droid-2026-12-10-history.jsonl");
probe!(probe_hermes, VendorId::Hermes, "src/acp/tests/captures/hermes-1.0.0-history.jsonl");
probe!(probe_antigravity, VendorId::Antigravity, "src/acp/tests/captures/antigravity-2026-12-10-history.jsonl");
probe!(probe_devin, VendorId::Devin, "src/acp/tests/captures/devin-2026-12-11-history.jsonl");
probe!(probe_gemini, VendorId::Gemini, "src/acp/tests/captures/gemini-2026-12-11-history.jsonl");
probe!(probe_grok, VendorId::Grok, "src/acp/tests/captures/grok-2026-12-11-history.jsonl");

// The same agents when a session was gone back to.
probe!(reopen_claude, VendorId::Claude, "src/acp/tests/captures/claude-2026-12-10-history-reopen.jsonl");
probe!(reopen_codex, VendorId::Codex, "src/acp/tests/captures/codex-2026-12-10-history-reopen.jsonl");
probe!(reopen_antigravity, VendorId::Antigravity, "src/acp/tests/captures/antigravity-2026-12-10-history-reopen.jsonl");
probe!(reopen_devin, VendorId::Devin, "src/acp/tests/captures/devin-2026-12-11-history-reopen.jsonl");
probe!(reopen_droid, VendorId::Droid, "src/acp/tests/captures/droid-2026-12-10-history-reopen.jsonl");
probe!(reopen_gemini, VendorId::Gemini, "src/acp/tests/captures/gemini-2026-12-11-history-reopen.jsonl");
probe!(reopen_grok, VendorId::Grok, "src/acp/tests/captures/grok-2026-12-11-history-reopen.jsonl");
probe!(reopen_hermes, VendorId::Hermes, "src/acp/tests/captures/hermes-1.0.0-history-reopen.jsonl");
probe!(reopen_opencode, VendorId::OpenCode, "src/acp/tests/captures/opencode-2026-12-11-history-reopen.jsonl");
probe!(reopen_dsh, VendorId::Dsh, "src/acp/tests/captures/dsh-0.0.1-history-reopen.jsonl");

// Older shapes of the same agents, and the recordings in which a setting was changed.
probe!(older_claude_0_99, VendorId::Claude, "src/acp/tests/wires/claude-0.99.0-handshake.jsonl");
probe!(older_codex_2_3, VendorId::Codex, "src/acp/tests/wires/codex-2.3.0-handshake.jsonl");
probe!(older_opencode_1_19, VendorId::OpenCode, "src/acp/tests/captures/opencode-1.19.5-long-command.jsonl");
probe!(older_hermes_0_23, VendorId::Hermes, "src/acp/tests/captures/hermes-0.23.2-tool-search.jsonl");
probe!(older_gemini_0_68, VendorId::Gemini, "src/acp/tests/captures/gemini-0.68.0-edit-permission.jsonl");
probe!(older_dsh_model_only, VendorId::Dsh, "src/acp/tests/captures/dsh-0.0.1-history.jsonl");
probe!(changed_devin_plan, VendorId::Devin, "src/acp/tests/captures/devin-2026-12-11-plan-mode-approve.jsonl");
probe!(changed_droid, VendorId::Droid, "src/acp/tests/captures/droid-1.25.0-helper-task.jsonl");
probe!(changed_claude_permission, VendorId::Claude, "src/acp/tests/captures/claude-2026-12-10-permission.jsonl");
probe!(changed_antigravity_plan, VendorId::Antigravity, "src/acp/tests/captures/antigravity-1.5.14-plan-file.jsonl");
