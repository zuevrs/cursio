use super::{Family, is_identifier};

pub(super) fn manifest(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or("").to_ascii_lowercase();
    matches!(name.as_str(),
        "cargo.toml" | "cargo.lock" | "package.json" | "package-lock.json" | "pnpm-lock.yaml" | "yarn.lock"
        | "go.sum" | "poetry.lock" | "uv.lock" | "go.mod" | "go.work" | "pyproject.toml" | "setup.py" | "setup.cfg"
        | "pom.xml" | "build.gradle" | "build.gradle.kts" | "package.swift" | "composer.json" | "gemfile" | "pubspec.yaml"
        | "requirements.txt" | "deno.json" | "deno.jsonc" | "mix.exs" | "cmakelists.txt"
    ) || name.ends_with(".csproj")
}

pub(super) fn generated(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or("").to_ascii_lowercase();
    name.contains(".generated.")
        || [".g.cs", ".pb.go", ".pb.cc", ".pb.h", ".min.js", ".min.mjs", ".min.cjs", ".designer.cs", ".gen.ts", ".gen.js"]
            .iter().any(|suffix| name.ends_with(suffix))
}

// Hide literals and trailing comments before matching calls. Preserve quote
// delimiters for attribute parsing and keep adjacent identifiers separate.
pub(super) fn code(family: Family, text: &str) -> (String, String) {
    let hash = matches!(family, Family::Python | Family::Ruby);
    let mut chars = text.trim().chars().peekable();
    let mut out = String::new();
    let mut literals = String::new();
    let mut space = false;
    while let Some(ch) = chars.next() {
        if hash && ch == '#' || !hash && ch == '/' && chars.peek() == Some(&'/') {
            break;
        }
        if !hash && ch == '/' && chars.peek() == Some(&'*') {
            chars.next();
            while let Some(c) = chars.next() {
                if c == '*' && chars.next_if_eq(&'/').is_some() {
                    break;
                }
            }
            space = true;
            continue;
        }
        if ch.is_whitespace() {
            space = true;
            continue;
        }
        if space && !matches!(ch, '.' | '(' | '[' | '=' | ':') && !out.ends_with(['.', '[', '(', '=', ':']) {
            out.push(' ');
        }
        space = false;
        out.push(ch);
        if matches!(ch, '"' | '\'' | '`') {
            while let Some(c) = chars.next() {
                literals.push(c);
                if c == ch {
                    out.push(ch);
                    break;
                }
                if c == '\\' {
                    literals.extend(chars.next());
                }
            }
        }
    }
    (out, literals)
}

pub(super) fn has_mark(line: &str, mark: &str) -> bool {
    let word = mark.starts_with(is_identifier);
    line.match_indices(mark).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let tail = &line[at + mark.len()..];
        (!word || before.is_none_or(|ch| !is_identifier(ch) && ch != '.'))
            && (!mark.ends_with(is_identifier) || mark.ends_with('_') || !tail.starts_with(is_identifier))
    })
}

/// Join only consecutive changed lines. A zero-context diff cannot tell
/// what a gap contained. A new hunk must not complete an earlier attribute.
pub(super) fn joined<'a>(family: Family, lines: &[(u32, &'a str)]) -> Vec<(u32, std::borrow::Cow<'a, str>)> {
    let mut result = Vec::new();
    let mut input = lines.iter().copied().peekable();
    while let Some((number, text)) = input.next() {
        let start = text.trim();
        let end = match family {
            Family::Rust if start.starts_with("#[") && !start.contains(']') => ']',
            Family::Script if matches!(start, "test" | "it" | "describe") => '(',
            _ => {
                result.push((number, text.into()));
                continue;
            }
        };
        let mut combined = text.to_owned();
        let mut last = number;
        while let Some(&(next, more)) = input.peek() {
            if next != last.saturating_add(1) || combined.len() > 4096 || more.trim_start().starts_with("#[")
                || end == '(' && !more.trim_start().starts_with('.') {
                break;
            }
            input.next();
            combined.push(' ');
            combined.push_str(more.trim());
            last = next;
            if more.contains(end) {
                break;
            }
        }
        result.push((number, combined.into()));
    }
    result
}
