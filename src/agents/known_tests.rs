//! The table of the agents Cursio knows by name is made from the cards (`build121_one_card_per_agent`, C8) and must come out as the table that was
//! written out by hand: every row in its place, the screens first and the chats after, and the same words.

use super::*;
use crate::vendors::with_tenth;

/// The table as it stood before it was made from the cards, word for word.
const OLD_KNOWN: &[(&str, &str)] = &[
    ("Claude Code", "claude"),
    ("Codex", "codex"),
    ("omp", "omp"),
    ("pi", "pi"),
    ("OpenCode", "opencode"),
    ("dsh", "dsh"),
    ("Gemini CLI", "gemini"),
    ("Cursor Agent", "cursor-agent"),
    ("GitHub Copilot", "copilot"),
    ("Qwen Code", "qwen"),
    ("Kimi CLI", "kimi"),
    ("Kilo", "kilo"),
    ("Cline", "cline"),
    ("Auggie", "auggie"),
    ("Mistral Vibe", "vibe"),
    ("Qoder", "qodercli"),
    ("CodeBuddy", "codebuddy"),
    ("Junie", "junie"),
    ("Devin", "devin"),
    // Mended to the new fact: the card is named Grok Build (Cursor is Grok Build), and its key stays grok.
    ("Grok Build", "grok"),
    // Mended to the new fact: Hermes Agent is a card with a row of its own after Grok's, for its screen and (below) for its chat.
    ("Hermes Agent", "hermes"),
    ("OpenHands", "openhands"),
    ("Kiro", "kiro-cli"),
    ("Aider", "aider"),
    ("Amp", "amp"),
    ("Droid", "droid"),
    ("Crush", "crush"),
    ("Goose", "goose"),
    ("Qodo Command", "qodo"),
    ("Trae Agent", "trae-cli"),
    ("Letta Code", "letta"),
    ("Continue", "cn"),
    ("Plandex", "plandex"),
    ("gptme", "gptme"),
    ("Open Interpreter", "interpreter"),
    ("Tabnine", "tabnine"),
    ("Blackbox", "blackbox"),
    ("Kode", "kode"),
    ("Antigravity", "agy"),
    ("Autohand Code", "autohand"),
    ("Cortex Code", "cortex"),
    ("DimCode", "dimcode"),
    ("Dirac", "dirac"),
    ("fast-agent", "fast-agent"),
    ("Kimchi", "kimchi"),
    ("Minion Code", "minion-code"),
    ("Stakpak", "stakpak"),
    ("VT Code", "vtcode"),
    ("siGit Code", "sigit"),
    ("Harn", "harn"),
    ("DeepAgents", "deepagents"),
    ("Claude Code (ACP)", acp!("Claude Code", "npx -y @agentclientprotocol/claude-agent-acp@0.115.1")),
    ("Codex (ACP)", acp!("Codex", "npx -y @agentclientprotocol/codex-acp@2.13.0")),
    ("omp (ACP)", acp!("omp", "omp --mode rpc")),
    ("pi (ACP)", acp!("pi", "npx -y pi-acp@0.0.35")),
    ("OpenCode (ACP)", acp!("OpenCode", "opencode acp")),
    ("dsh (ACP)", acp!("dsh", "dsh --profile acp")),
    ("Gemini CLI (ACP)", acp!("Gemini CLI", "gemini --acp")),
    ("Cursor Agent (ACP)", acp!("Cursor Agent", "cursor-agent acp")),
    ("GitHub Copilot (ACP)", acp!("GitHub Copilot", "copilot --acp")),
    ("Qwen Code (ACP)", acp!("Qwen Code", "qwen --acp")),
    ("Kimi CLI (ACP)", acp!("Kimi CLI", "kimi acp")),
    ("Kilo (ACP)", acp!("Kilo", "kilo acp")),
    ("Cline (ACP)", acp!("Cline", "cline --acp")),
    ("Auggie (ACP)", acp!("Auggie", "auggie --acp")),
    ("Mistral Vibe (ACP)", acp!("Mistral Vibe", "vibe-acp")),
    ("Qoder (ACP)", acp!("Qoder", "qodercli --acp")),
    ("CodeBuddy (ACP)", acp!("CodeBuddy", "codebuddy --acp")),
    ("Junie (ACP)", acp!("Junie", "junie --acp=true")),
    ("Devin (ACP)", acp!("Devin", "devin acp")),
    // Mended to a deliberate change (2026-11-19): a Thread of Grok is started with `--no-auto-update`, as Grok's headless page says a program that drives it
    // should (a check for a newer version in the background can stall the start). Its own screen, the row above, is still the plain `grok`.
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    // Mended to a deliberate change (2026-12-11): the line of a Thread also has `--no-leader` after `agent`, so that it is never attached to the process that a person's own screen shares.
    ("Grok Build (ACP)", acp!("Grok Build", "grok --no-auto-update agent --no-leader stdio")),
    ("Hermes Agent (ACP)", acp!("Hermes Agent", "hermes acp")),
    ("Droid (ACP)", acp!("Droid", "droid exec --output-format acp-daemon")),
    ("Goose (ACP)", acp!("Goose", "goose acp")),
    // Antigravity became a card (its row was a screen only): its chat is the one new row, `agy acp` as the program says it.
    ("Antigravity (ACP)", acp!("Antigravity", "agy acp")),
    ("Cortex Code (ACP)", acp!("Cortex Code", "cortex acp serve")),
    ("DimCode (ACP)", acp!("DimCode", "dimcode acp")),
    ("Harn (ACP)", acp!("Harn", "harn serve acp")),
    ("Kimchi (ACP)", acp!("Kimchi", "kimchi --mode acp")),
    ("Minion Code (ACP)", acp!("Minion Code", "minion-code acp")),
    ("Stakpak (ACP)", acp!("Stakpak", "stakpak acp")),
    ("VT Code (ACP)", acp!("VT Code", "vtcode acp")),
];

#[test]
fn the_table_made_from_the_cards_is_the_table_that_was_written_out_by_hand() {
    assert_eq!(known(), OLD_KNOWN);
}

#[test]
fn a_card_that_no_row_names_stands_after_the_others_of_its_form() {
    with_tenth(|| {
        let table = known();
        let first_chat = OLD_KNOWN.iter().position(|(name, _)| name.ends_with(" (ACP)")).expect("the table has chats");
        assert_eq!(table.len(), OLD_KNOWN.len() + 2, "one row for its screen and one for its chat");
        assert_eq!(table[first_chat], ("Tenth Agent", "tenth-agent"), "its screen is the last of the screens");
        assert_eq!(table[..first_chat], OLD_KNOWN[..first_chat], "and the screens before it are the old ones");
        assert_eq!(
            table.last(),
            Some(&("Tenth Agent (ACP)", "\"$CURSIO_BIN\" acp --name \"Tenth Agent\" -- tenth-agent acp")),
            "its chat is the last of the chats"
        );
    });
}
