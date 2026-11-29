//! LaTeX (and plain TeX), read a line at a time with nothing kept between lines: a `%` begins a comment that goes to the end of the line, a backslash and
//! letters make a control sequence (`\section`, `\textbf`), `\begin{name}` and `\end{name}` name an environment, and what stands between `$` and `$`
//! (or `$$`, or `\(` and `\)`, or `\[` and `\]`) on one line is mathematics. A math that is not closed on its line ends with the line, and a `$$` that
//! is closed on another line is read as the two halves it is. A text is plain.

use super::{Kind, Tiler};

/// Colours one line.
pub(super) fn run(line: &str, t: &mut Tiler) {
    let b = line.as_bytes();
    let mut math = false;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                t.put(i, b.len(), Kind::Comment);
                return;
            }
            b'\\' => i = control_sequence(line, i, &mut math, t),
            b'$' => {
                // `$$` opens and closes display math as `$` does inline math.
                let end = if b.get(i + 1) == Some(&b'$') { i + 2 } else { i + 1 };
                math = !math;
                t.put(i, end, Kind::Constant);
                i = end;
            }
            b'{' | b'}' | b'[' | b']' => {
                t.put(i, i + 1, Kind::Punct);
                i += 1;
            }
            _ => {
                let width = line[i..].chars().next().map_or(1, char::len_utf8);
                if math {
                    t.put(i, i + width, Kind::Constant);
                }
                i += width;
            }
        }
    }
}

/// The control sequence that begins at the backslash at `i`: its end. `\\`, `\%`, `\&` and the other backslashes before a sign are escapes, and `\(`, `\)`, `\[` and `\]`
/// open and close mathematics.
fn control_sequence(line: &str, i: usize, math: &mut bool, t: &mut Tiler) -> usize {
    let b = line.as_bytes();
    let Some(&next) = b.get(i + 1) else {
        t.put(i, i + 1, Kind::Escape);
        return i + 1;
    };
    if !(next.is_ascii_alphabetic() || next == b'@') {
        let width = line[i + 1..].chars().next().map_or(1, char::len_utf8);
        let end = i + 1 + width;
        match next {
            b'(' | b'[' => {
                *math = true;
                t.put(i, end, Kind::Constant);
            }
            b')' | b']' => {
                *math = false;
                t.put(i, end, Kind::Constant);
            }
            _ => t.put(i, end, Kind::Escape),
        }
        return end;
    }
    let mut end = i + 1;
    while b.get(end).is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'@') {
        end += 1;
    }
    let name = &line[i + 1..end];
    // A starred form (`\section*`) is the same command.
    if b.get(end) == Some(&b'*') {
        end += 1;
    }
    t.put(i, end, Kind::Keyword);
    if matches!(name, "begin" | "end") && b.get(end) == Some(&b'{') {
        // `\begin{document}`: the name of the environment is a type, the braces are signs.
        if let Some(close) = b[end + 1..].iter().position(|byte| *byte == b'}') {
            t.put(end, end + 1, Kind::Punct);
            t.put(end + 1, end + 1 + close, Kind::Type);
            t.put(end + 1 + close, end + 2 + close, Kind::Punct);
            return end + 2 + close;
        }
    }
    end
}
