//! The blocks of an answer that a plugin of Luau code draws: what `[[blocks]]` of `plugin.toml` may say, which plugin draws which language, and what the plugin is given.
//!
//! A block is a fenced block of an answer whose language is a word that a plugin named, as ```` ```metrics ````. The match is the WORD of the fence (the first word after the opening mark, in lower case) and
//! nothing else: a text that is no fence is never matched, and what lies inside a fence is never read to find out what it is. The words that Cursio draws itself (`OWN`) are never a plugin's. The source of the
//! block goes to the plugin's function as DATA, a string in a table with the language and the status of the block (`request_of`), and never as something to run: the plugin's code runs in its own sandbox
//! (`luau_host`), which has no file, no network and no process, and answers with a document of the nodes that the window draws (`tsp_view`); nothing else of the conversation is given to it, and a source
//! of more than `SOURCE_MOST` bytes is not given at all.
//!
//! Who draws a language is ONE plugin: the one that is on, runs and names it. When two do (two plugins that name the same word, or one that does in `[[blocks]]` and a program that declares it in
//! `[[fences]]`), no plugin draws it and every block of that language stays what it was written as, code, until one of the two is turned off (`claims`). A plugin that is not running draws nothing, and a
//! block that is still being written, or whose fence was never closed, is not asked of anyone: only a whole block is drawn.
//!
//! The permission is the word `blocks` of `capabilities` (`PERMISSION`), the second word that Cursio keeps and does not only show (`needs::ENFORCED_WORDS`): a manifest that has `[[blocks]]` and does not
//! declare it is refused (`check`), and so is one that does not name `BLOCKS_SINCE` in `engines.cursio`, so that no manifest this Cursio accepts can slip past an older one that would show the blocks as code
//! with no word of why (the way `[[backgrounds]]` and `kind = "luau"` do it: `backgrounds`, `luau_kind`). A manifest of a program is refused the table: a program draws its blocks with `[[fences]]`.

use super::*;

/// The word of `capabilities` that lets a plugin of code draw the blocks of an answer.
pub const PERMISSION: &str = "blocks";

/// The words of fences that Cursio draws itself: no plugin takes them over, whatever it names (`chat_ui::visual::Visual::of_fence`, which a test holds to this list).
pub const OWN: [&str; 7] = ["mermaid", "mmd", "svg", "csv", "tsv", "table", "visual"];

/// The most languages that one plugin draws, as many as the languages that a program may declare.
pub const MAX_BLOCKS: usize = MAX_FENCES;

/// The most letters of a language, and of the name of a function.
pub const LANG_LONGEST: usize = 24;
pub const CALL_LONGEST: usize = 64;

/// The most bytes of source that a plugin is given for one block (the same limit as a program's fence, `tsp::panel::FENCE_CODE`): a block that is longer is not asked of anyone and stays code.
pub const SOURCE_MOST: usize = crate::tsp::panel::FENCE_CODE;

/// What the status of a block says to the plugin that draws it. Only a whole block is asked, so it is the one word; a plugin that is written for a newer Cursio is told others, and ignores the ones it
/// does not know.
pub const STATUS_CLOSED: &str = "closed";

/// Whether `word` is a fence language that a plugin may name: lower-case letters and digits with `_`, `+`, `.` and `-` after the first, at most `LANG_LONGEST` long. It is the word of a fence as an agent writes it
/// (`c++`, `objective-c`, `vega-lite`), and a word that Cursio draws itself is no plugin's (`OWN`).
pub fn is_lang(word: &str) -> bool {
    let bytes = word.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= LANG_LONGEST
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes.iter().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'+' | b'.' | b'-'))
        && !OWN.contains(&word)
}

/// Whether `name` is a name that Luau code can give a function: letters, digits and `_` from a letter or `_`, at most `CALL_LONGEST` long.
pub fn is_call(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= CALL_LONGEST
        && (bytes[0].is_ascii_alphabetic() || bytes[0] == b'_')
        && bytes.iter().all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
}

/// The function of the plugin's code that draws a block of the language: the name that the manifest gives it, or `block_` and the language with every letter that a name cannot hold turned to `_`
/// (`vega-lite` is drawn by `block_vega_lite`), as a command's function is its id with `-` as `_`.
pub fn call_of(spec: &PluginBlockSpec) -> String {
    match &spec.call {
        Some(call) => call.clone(),
        None => format!("block_{}", spec.lang.chars().map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' }).collect::<String>()),
    }
}

/// Whether the words that a plugin declares have the one that lets it draw the blocks of an answer.
pub fn declares(words: &[String]) -> bool {
    words.iter().any(|word| word == PERMISSION)
}

/// The line of the turn-on that says which blocks of an answer a plugin may draw, or none when it names none or did not declare `blocks`: `Blocks: metrics, test-table`.
pub fn line(manifest: &PluginManifest) -> Option<String> {
    (declares(&manifest.capabilities) && !manifest.blocks.is_empty()).then(|| format!("Blocks: {}", manifest.blocks.iter().map(|spec| spec.lang.as_str()).collect::<Vec<_>>().join(", ")))
}

/// What a manifest that has `[[blocks]]` may say, in the words of its other tables (`line N: ...`). A manifest with no table is not looked at.
pub(super) fn check(manifest: &PluginManifest, raw: &str) -> Result<(), String> {
    if manifest.blocks.is_empty() {
        return Ok(());
    }
    let line = line_of(raw, "[[blocks]]");
    if manifest.kind != PluginKind::Luau {
        return Err(format!("line {line}: `[[blocks]]` is for a plugin of kind `luau`, whose code draws the blocks in the window (a program draws its blocks with `[[fences]]`)"));
    }
    if !declares(&manifest.capabilities) {
        return Err(format!("line {line}: `[[blocks]]` needs `capabilities = [\"{PERMISSION}\"]`: a plugin draws the blocks of an answer only when it says so, and the person who turns it on is told"));
    }
    let named = manifest.engines.cursio.as_deref();
    if named.is_none_or(|needs| crate::update_version::is_newer(needs, BLOCKS_SINCE)) {
        let said = named.map(|needs| format!(" (it names {})", shown(needs, 40))).unwrap_or_default();
        return Err(format!(
            "line {line}: `[[blocks]]` needs `engines.cursio = \"{BLOCKS_SINCE}\"` or newer: a Cursio that does not know the table would show every block as code and say nothing of why{said}"
        ));
    }
    if manifest.blocks.len() > MAX_BLOCKS {
        return Err(format!("line {line}: plugin declares {} blocks (at most {MAX_BLOCKS} allowed)", manifest.blocks.len()));
    }
    let mut seen = HashSet::new();
    for spec in &manifest.blocks {
        let at = line_of(raw, &format!("\"{}\"", spec.lang));
        if OWN.contains(&spec.lang.as_str()) {
            return Err(format!("line {at}: block `lang` `{}` is drawn by Cursio itself and no plugin takes it over: name another word", spec.lang));
        }
        if !is_lang(&spec.lang) {
            return Err(format!(
                "line {at}: block `lang` `{}` is not a word of a fence (lower-case letters and digits with `_`, `+`, `.` and `-` after the first, at most {LANG_LONGEST} long)",
                shown(&spec.lang, 40)
            ));
        }
        if !seen.insert(spec.lang.as_str()) {
            return Err(format!("line {at}: duplicate block lang `{}`", spec.lang));
        }
        if manifest.fences.iter().any(|fence| fence.lang.trim().eq_ignore_ascii_case(&spec.lang)) {
            return Err(format!("line {at}: block lang `{}` is also in `[[fences]]`: a language has one way to be drawn", spec.lang));
        }
        if let Some(call) = &spec.call
            && !is_call(call)
        {
            return Err(format!("line {at}: block `call` `{}` is not the name of a function (letters, digits and `_`, at most {CALL_LONGEST} long)", shown(call, 40)));
        }
    }
    Ok(())
}

/// Who draws a block, and in what way: a plugin of code is called in the window, a program is asked over its own channel (`[[fences]]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Code,
    Program,
}

/// A language that one running plugin draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub lang: String,
    pub plugin: String,
    pub way: Way,
}

/// The languages that plugins draw now: each with the one plugin that draws it, and the languages that more than one plugin names, which none draws (`contested`: the language, then the plugins in the
/// order of their ids).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Claims {
    pub drawn: Vec<Claim>,
    pub contested: Vec<(String, Vec<String>)>,
}

impl Claims {
    /// The plugin that draws the language, and how.
    pub fn of(&self, lang: &str) -> Option<&Claim> {
        let lang = lower(lang);
        self.drawn.iter().find(|claim| claim.lang == lang)
    }

    /// What the card of a plugin says when the language is one that it names and no plugin draws: the others that name it too. None for a language that is drawn, or that nobody names.
    pub fn others(&self, lang: &str, plugin: &str) -> Option<Vec<&str>> {
        let lang = lower(lang);
        let (_, named) = self.contested.iter().find(|(word, _)| *word == lang)?;
        Some(named.iter().map(String::as_str).filter(|other| *other != plugin).collect())
    }
}

/// A language as a plugin names it and a fence is written: without the blanks at its ends, in lower case.
pub fn lower(lang: &str) -> String {
    lang.trim().to_ascii_lowercase()
}

/// The languages that the plugins of `list` draw. A plugin counts while it runs; a plugin of code counts its `[[blocks]]` only when it declares the word that lets it (a list that came from another
/// computer is not trusted to have checked), and a program counts its `[[fences]]`. A word that Cursio draws itself, or that is no word of a fence, is nobody's.
pub fn claims(list: &[PluginSummary]) -> Claims {
    let mut named: Vec<(String, String, Way)> = Vec::new();
    for plugin in list.iter().filter(|plugin| plugin.status == PluginStatus::Running) {
        let mut mine: Vec<(String, Way)> = Vec::new();
        if plugin.kind == PluginKind::Luau {
            if declares(&plugin.capabilities) {
                mine.extend(plugin.blocks.iter().map(|spec| (lower(&spec.lang), Way::Code)));
            }
        } else {
            mine.extend(plugin.fences.iter().map(|fence| (lower(&fence.lang), Way::Program)));
        }
        for (lang, way) in mine {
            if (way == Way::Code && !is_lang(&lang)) || lang.is_empty() || OWN.contains(&lang.as_str()) {
                continue;
            }
            if !named.iter().any(|(word, id, _)| *word == lang && *id == plugin.id) {
                named.push((lang, plugin.id.clone(), way));
            }
        }
    }
    let mut out = Claims::default();
    let mut words: Vec<&String> = named.iter().map(|(lang, _, _)| lang).collect();
    words.sort();
    words.dedup();
    for lang in words {
        let mut by: Vec<&(String, String, Way)> = named.iter().filter(|(word, _, _)| word == lang).collect();
        by.sort_by(|a, b| a.1.cmp(&b.1));
        match by.as_slice() {
            [(_, plugin, way)] => out.drawn.push(Claim { lang: lang.clone(), plugin: plugin.clone(), way: *way }),
            many => out.contested.push((lang.clone(), many.iter().map(|(_, plugin, _)| plugin.clone()).collect())),
        }
    }
    out
}

/// Why a block is not given to a plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The source is more than `SOURCE_MOST` bytes.
    TooLong,
}

impl Refusal {
    /// The words that the card says (the English of the window's own words, which the card translates).
    pub fn words(self) -> &'static str {
        match self {
            Refusal::TooLong => "the block is too long to draw",
        }
    }
}

/// What the function of the plugin is given for one block, and all that it is given: `{ lang, source, status }`. The source is the text between the fences, exactly as it was written; nothing of the
/// message it stands in, nor of the conversation, goes with it.
pub fn request_of(lang: &str, source: &str) -> Result<Value, Refusal> {
    if source.len() > SOURCE_MOST {
        return Err(Refusal::TooLong);
    }
    Ok(json!({ "lang": lower(lang), "source": source, "status": STATUS_CLOSED }))
}

#[cfg(test)]
#[path = "blocks_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "blocks_guide_tests.rs"]
mod guide_tests;
