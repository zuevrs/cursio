//! What a registration of a surface of the window is asked at the manifest, said once for the surfaces that have one: the list of Threads at the side (`sidebar_list`) and the sections of the Board
//! (`board_sections`). Each surface is a separate feature with its own table, its own word to declare and its own contract number, and each is a choice of the person that nothing turns on by itself;
//! what they share is only how a manifest is read for them, so that two features that are separate refuse a manifest in the same words.
//!
//! A registration is an entry of a table of `plugin.toml` (`[[sidebar_lists]]`, `[[board_sections]]`): an `id` that is a plain word, a `title` for the person, and the contract (`api`) that the entry is
//! written for. The code that answers it is a function of the plugin's own Luau code whose name is made from the surface and the id (`function_of`), so the plugin does not name a function that the host
//! then trusts to be what it says. A manifest that has the table is refused unless the plugin is Luau code (nothing but the window's own engine answers, under the limits that hold every Luau plugin),
//! declares the word that Cursio keeps for the surface, and names, in `engines.cursio`, the Cursio that first reads the table, so that an older Cursio refuses the plugin at the turn-on in words that say
//! which Cursio it needs and does not turn on a plugin whose list it would never draw.

use super::*;

/// What a surface is: how its table is called, the word that a plugin declares to be given it, the first Cursio that reads the table, the contract that this Cursio speaks and how many
/// registrations one plugin may have.
#[derive(Clone, Copy, Debug)]
pub struct Surface {
    /// The table, as `plugin.toml` names it.
    pub table: &'static str,
    /// The word of `capabilities` that a plugin must declare to be given the surface. Cursio keeps it (`needs::ENFORCED_WORDS`).
    pub permission: &'static str,
    /// The first Cursio that reads the table.
    pub since: &'static str,
    /// The contract that this Cursio speaks for the surface: what the function is given and what it gives back.
    pub api: u32,
    /// The most registrations that one plugin may have.
    pub most: usize,
    /// What one registration is called in the words that refuse a manifest: `list`, `section`.
    pub noun: &'static str,
    /// What the name of the function that answers one starts with: `sidebar` for `sidebar_waiting_first`.
    pub prefix: &'static str,
}

/// One registration as the check reads it.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub api: u32,
}

/// The most letters of a title that a registration shows: more is cut where it is drawn, and the manifest is not refused for it.
pub const TITLE_LETTERS: usize = 40;
/// The same for the sentence that says what the registration is for.
pub const ABOUT_LETTERS: usize = 120;

/// Whether `id` is a plain id for a registration: lower-case letters and digits with dashes among them, from a letter or a digit, at most forty. An underscore is not one, because the function that answers an
/// entry is named from its id with the dashes made underscores (`function_of`), and two ids must not make one name.
pub fn is_plain_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 40
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes[1..].iter().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

/// The name of the function of a plugin's code that answers the registration `id` of a surface: its prefix, an underscore and the id with its dashes made underscores (`sidebar_waiting_first`).
pub fn function_of(surface: &Surface, id: &str) -> String {
    format!("{}_{}", surface.prefix, id.replace('-', "_"))
}

/// Whether the manifest declares the word that `surface` asks for.
pub fn declares(surface: &Surface, manifest: &PluginManifest) -> bool {
    manifest.capabilities.iter().any(|word| word == surface.permission)
}

/// Whether `manifest` registers `id` for `surface` and may be given it: the table has the entry, the code is Luau and the word is declared. What a window asks again before it calls the code, so
/// that a plugin that was changed under it, or a call that names a registration that is not there, is refused where it is made.
pub fn allows(surface: &Surface, manifest: &PluginManifest, ids: &[&str], id: &str) -> bool {
    manifest.is_luau() && declares(surface, manifest) && ids.contains(&id)
}

/// What the manifest's table for `surface` is asked: it is Luau code, it declares the word, it names the Cursio that reads the table, there are not too many entries and each has a plain
/// `id` that no other has, a title, and the contract of this Cursio. A manifest with no entry is not asked anything.
pub fn check(surface: &Surface, manifest: &PluginManifest, raw: &str, entries: &[Entry<'_>]) -> Result<(), String> {
    if entries.is_empty() {
        return Ok(());
    }
    let table = format!("[[{}]]", surface.table);
    let line = line_of(raw, &table);
    let (noun, word, since) = (surface.noun, surface.permission, surface.since);
    if manifest.kind != PluginKind::Luau {
        return Err(format!(
            "line {line}: `{table}` is for a plugin of kind `luau`: the code that makes the {noun} runs in the window, and no program is asked for it (make the plugin `kind = \"luau\"`, or take the table out)"
        ));
    }
    if entries.len() > surface.most {
        return Err(format!("line {line}: plugin declares {} entries in `{table}` (at most {} allowed)", entries.len(), surface.most));
    }
    if !declares(surface, manifest) {
        let line = line_of(raw, "capabilities");
        return Err(format!(
            "line {line}: `{table}` needs `capabilities = [\"{word}\"]`: Cursio keeps that word, and a plugin that did not declare it is given no {noun} (add it, and the person who turns the plugin on is told)"
        ));
    }
    let named = manifest.engines.cursio.as_deref();
    if named.is_none_or(|needs| crate::update_version::is_newer(needs, since)) {
        let line = line_of(raw, &table);
        let said = named.map(|needs| format!(" (it names {})", shown(needs, 40))).unwrap_or_default();
        return Err(format!(
            "line {line}: `{table}` needs `engines.cursio = \"{since}\"` or newer: a Cursio that does not know the table would ignore it, and turn the plugin on without the {noun}{said}"
        ));
    }
    let mut seen: Vec<&str> = Vec::new();
    for entry in entries {
        let line = line_of(raw, &format!("\"{}\"", entry.id)).max(line);
        if !is_plain_id(entry.id) {
            return Err(format!("line {line}: {noun} id `{}` must match [a-z0-9][a-z0-9-]{{0,39}}", shown(entry.id, 40)));
        }
        if seen.contains(&entry.id) {
            return Err(format!("line {line}: duplicate {noun} id `{}` in `{table}`", entry.id));
        }
        seen.push(entry.id);
        if entry.title.trim().is_empty() {
            return Err(format!("line {line}: {noun} `{}` has no `title`", entry.id));
        }
        if entry.api == 0 {
            return Err(format!("line {line}: {noun} `{}` says no `api`: write `api = {}`, the contract of this Cursio", entry.id, surface.api));
        }
        if entry.api != surface.api {
            return Err(format!(
                "line {line}: {noun} `{}` is written for api {}, and this Cursio speaks api {} for `{table}`: update Cursio, or write the {noun} for api {}",
                entry.id, entry.api, surface.api, surface.api
            ));
        }
    }
    Ok(())
}
