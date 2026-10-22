//! The palette twin of dsh: `dsh --profile tui` when the profile exists, and none when it does not.

use super::{candidates, terminal_twin_command};
use crate::config::Config;
use crate::vendors::dsh::TestHome;

#[test]
fn the_palette_twin_of_dsh_is_the_screen_command_or_absent() {
    let _home = TestHome::new("twin-none");
    assert_eq!(terminal_twin_command("dsh", "dsh"), None);
    let agents = candidates(&Config::default());
    let dsh = agents.iter().find(|agent| agent.name == "dsh").expect("dsh is offered");
    assert!(dsh.twin.is_none(), "no ⌥↵ Terminal twin without a screen: {:?}", dsh.twin);
    assert!(dsh.command.contains("--profile acp"), "Thread form stays: {}", dsh.command);

    let home = TestHome::new("twin-tui");
    home.make_the_screen();
    assert_eq!(terminal_twin_command("dsh", "dsh").as_deref(), Some("dsh --profile tui"));
    let agents = candidates(&Config::default());
    let dsh = agents.iter().find(|agent| agent.name == "dsh").unwrap();
    assert_eq!(dsh.twin.as_deref(), Some("dsh --profile tui"));
    assert_ne!(dsh.twin.as_deref(), Some("dsh"), "bare dsh is never the twin");
}

#[test]
fn the_palette_twin_of_codex_is_unchanged() {
    assert_eq!(terminal_twin_command("Codex", "codex").as_deref(), Some("codex"));
}
