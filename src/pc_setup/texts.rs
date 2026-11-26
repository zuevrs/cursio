//! The texts that the page puts on the clipboard: what a person pastes into a PowerShell that they opened as an administrator, and what they type on the Mac. They are written for the person to read before
//! they use them (the page shows each one where it offers `Copy`), so each is plain commands of Windows, one to a line, and none runs by itself: Cursio only puts them on the clipboard.

use super::{Facts, KeyNeeds, SshNeeds};

/// The name that Windows gives the capability of OpenSSH Server.
const CAPABILITY: &str = "OpenSSH.Server~~~~0.0.1.0";
/// The firewall rule that Windows makes with that capability, and the one the commands mend or make.
const RULE: &str = "OpenSSH-Server-In-TCP";
/// What stands where the Mac's public key goes, until the person puts it there.
pub const KEY_PLACEHOLDER: &str = "PASTE-THE-LINE-OF-THE-MACS-PUBLIC-KEY-HERE";

/// A string of PowerShell with nothing in it that PowerShell reads: between single quotes, and each single quote inside doubled. PowerShell takes the curly quotes of a text for single quotes too, so they are
/// doubled as well; a path that has one (a folder named by a person) would end the string early otherwise.
pub(super) fn ps_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('\'');
    for c in text.chars() {
        out.push(c);
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}') {
            out.push(c);
        }
    }
    out.push('\'');
    out
}

/// A string of the settings file (TOML): a path of Windows has backslashes, so it is written between single quotes, where nothing is an escape, unless it has a single quote or a control character in it,
/// and then between double quotes with the escapes that those need.
pub(super) fn toml_string(text: &str) -> String {
    if !text.chars().any(|c| c == '\'' || c.is_control()) {
        return format!("'{text}'");
    }
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What goes in the box of `Add a computer`: the account and the PC, or its address.
pub(super) fn host(user: &str, to: &str) -> String {
    format!("{user}@{to}")
}

/// The line of the Computer's entry in the settings file that says where Cursio is on the PC.
pub(super) fn command_line(path: &str) -> String {
    format!("command = {}", toml_string(path))
}

/// The commands of the second step, only those that the look found to be needed. Every one is safe to run again: a capability that is there is left, a service that runs is not started twice, and a rule that was
/// made is changed and not made again.
pub(super) fn ssh_commands(needs: &SshNeeds) -> String {
    let mut lines: Vec<String> = Vec::new();
    if needs.install {
        lines.push(format!("Add-WindowsCapability -Online -Name {CAPABILITY}"));
    }
    if needs.start || needs.automatic {
        lines.push("Set-Service -Name sshd -StartupType Automatic".to_string());
    }
    if needs.start {
        lines.push("Start-Service -Name sshd".to_string());
    }
    if needs.make_rule {
        lines.push(format!(
            "New-NetFirewallRule -Name {RULE} -DisplayName 'OpenSSH Server (sshd)' -Enabled True -Direction Inbound -Protocol TCP -Action Allow -LocalPort 22 -Profile Private,Domain"
        ));
    }
    if needs.enable_rule {
        lines.push(format!("Enable-NetFirewallRule -Name {RULE}"));
    }
    if needs.widen_rule {
        lines.push(format!("Set-NetFirewallRule -Name {RULE} -Profile Private,Domain"));
    }
    for index in &needs.private {
        lines.push(format!("Set-NetConnectionProfile -InterfaceIndex {index} -NetworkCategory Private"));
    }
    lines.join("\n")
}

/// The commands of the third step: the folder, the key and the access list. The groups of the access list are given by their numbers (Administrators `S-1-5-32-544`, SYSTEM `S-1-5-18`), which no language of
/// Windows changes; a person's own file has the person's number too. The key is the line that the Mac prints (`cat ~/.ssh/id_ed25519.pub`), which this PC cannot know, so a word stands where it goes.
pub(super) fn key_commands(facts: &Facts, needs: &KeyNeeds) -> String {
    let file = ps_literal(&facts.key_path);
    let mut lines: Vec<String> = Vec::new();
    if needs.add_key {
        if let Some(folder) = folder_of(&facts.key_path) {
            lines.push(format!("New-Item -ItemType Directory -Force -Path {} | Out-Null", ps_literal(folder)));
        }
        lines.push(format!("Add-Content -Path {file} -Value {} -Encoding ascii", ps_literal(KEY_PLACEHOLDER)));
    }
    // The shared file takes its access list whenever a key is put in it (a file that is made in that folder has the folder's list, which is open to every account); a person's own file has the right list
    // from its folder, and only a list that was read as open is mended.
    if needs.close_access || (needs.add_key && facts.key_shared) {
        let mut line = format!("icacls.exe {file} /inheritance:r /grant '*S-1-5-32-544:F' /grant '*S-1-5-18:F'");
        if !facts.key_shared {
            match &facts.sid {
                Some(sid) => line.push_str(&format!(" /grant {}", ps_literal(&format!("*{sid}:F")))),
                None => line.push_str(" /grant ($env:USERNAME + ':F')"),
            }
        }
        lines.push(line);
    }
    lines.join("\n")
}

/// The folder of a path of Windows: what stands before its last backslash.
fn folder_of(path: &str) -> Option<&str> {
    path.rsplit_once('\\').map(|(folder, _)| folder).filter(|folder| !folder.is_empty())
}
