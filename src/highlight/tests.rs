//! Tests of the lexers: tables of what each language's code is read as (read through by a person, then kept), properties over text
//! that is random, cut and corrupted (a lexer never fails and never cuts a character), the caps, the cost of a block that comes
//! in pieces, and the time.

use super::*;
use std::time::{Duration, Instant};

const LANGS: [Lang; 34] = [
    Lang::Rust,
    Lang::JavaScript,
    Lang::TypeScript,
    Lang::Json,
    Lang::Toml,
    Lang::Yaml,
    Lang::Python,
    Lang::Shell,
    Lang::Console,
    Lang::Go,
    Lang::C,
    Lang::Cpp,
    Lang::Java,
    Lang::Kotlin,
    Lang::Swift,
    Lang::Html,
    Lang::Css,
    Lang::Sql,
    Lang::Diff,
    Lang::Dockerfile,
    Lang::Ruby,
    Lang::Lua,
    Lang::Markdown,
    Lang::PowerShell,
    Lang::Protobuf,
    Lang::Scala,
    Lang::Groovy,
    Lang::Gradle,
    Lang::CMake,
    Lang::Ini,
    Lang::Properties,
    Lang::R,
    Lang::Perl,
    Lang::Latex,
];

/// The coloured words of a text, in order, as `text/Kind`. Plain words are left out, and so are the signs (operators and
/// brackets), which would fill the tables with what they do not test.
pub(super) fn show(lang: Lang, text: &str) -> String {
    marks(lang, text, false)
}

fn marks(lang: Lang, text: &str, signs: bool) -> String {
    let mut out = Vec::new();
    for span in spans(lang, text) {
        if span.kind == Kind::Plain || (!signs && matches!(span.kind, Kind::Operator | Kind::Punct)) {
            continue;
        }
        out.push(format!("{}/{:?}", &text[span.range], span.kind));
    }
    out.join(" ")
}

/// Each text of a table read as the language, and said as `show` says.
pub(super) fn golden(lang: Lang, cases: &[(&str, &str)]) {
    for (text, want) in cases {
        assert_eq!(&show(lang, text), want, "{lang:?}: {text:?}");
    }
}

/// A random number generator with a fixed seed (xorshift), so that a failure of a property is the same on every machine.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// What random text is made of: the beginnings and ends of the things that go over lines, the signs a lexer has a rule for, a
/// few words, and characters of more than one byte (a lexer that steps by bytes into the middle of one would panic).
const PIECES: &[&str] = &[
    "\n", "\n", "\n", "\r\n", " ", " ", "  ", "\t", "a", "b", "x1", "_y", "fn", "let", "if", "else", "for", "in", "return", "class", "def", "import", "SELECT", "true", "null", "None",
    "0", "42", "0x1F", "1e-3", "3.14", "1_000", "\"", "\"", "'", "'", "`", "\"\"\"", "'''", "r#\"", "\"#", "\\", "\\n", "\\u{1F600}", "\\x41", "/*", "*/", "//", "///", "/**", "#", "##", "#!", "--",
    "--[[", "]]", "[[", "<!--", "-->", "<", ">", "</", "/>", "<<EOF", "EOF", "<<-", "$", "${", "$(", "$((", ")", "(", "((", "{", "}", "{{", "[", "]", "=", "==", "=>", "->", ":", "::", ";", ",", ".",
    "..", "...", "@", "@@ -1,2 +1,2 @@", "+", "-", "---", "+++", "- ", "+ ", "> ", "$ ", "% ", "&", "&amp;", "&#x41;", "|", "||", "*", "**", "?", "!", "~", "^", "%%", "=begin", "=end", "```",
    "```rust", "<div class=\"a\">", "key: value", "- item", "[table]", "[[bin]]", "FROM x", "RUN y", "\u{e9}", "\u{65e5}\u{672c}", "\u{1f600}", "\u{a0}", "\u{200b}", "\u{0}",
];

fn random_text(rng: &mut Rng, pieces: usize) -> String {
    let mut text = String::new();
    for _ in 0..pieces {
        text.push_str(PIECES[rng.below(PIECES.len())]);
    }
    text
}

/// The text cut at a random character's edge.
fn cut(rng: &mut Rng, text: &str) -> String {
    let mut at = rng.below(text.len() + 1);
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    text[..at].to_string()
}

/// The text with a few things taken out of it and a few put into it, as if it had been damaged on its way.
fn corrupt(rng: &mut Rng, text: &str) -> String {
    let mut text = text.to_string();
    for _ in 0..1 + rng.below(3) {
        let mut at = rng.below(text.len() + 1);
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        if rng.below(2) == 0 {
            let mut end = (at + rng.below(12)).min(text.len());
            while !text.is_char_boundary(end) {
                end += 1;
            }
            text.replace_range(at..end, "");
        } else {
            text.insert_str(at, PIECES[rng.below(PIECES.len())]);
        }
    }
    text
}

/// That spans tile `0..len` of the text: from the start, each one beginning where the one before ended, none empty, each on the
/// edges of characters, the last at the end.
pub(super) fn assert_tiles(spans: &[Span], text: &str, what: &str) {
    let mut at = 0;
    for span in spans {
        assert_eq!(span.range.start, at, "{what}: a gap or an overlap at {at} in {text:?}: {spans:?}");
        assert!(span.range.end > span.range.start, "{what}: an empty span in {text:?}: {spans:?}");
        assert!(span.range.end <= text.len(), "{what}: a span past the end of {text:?}: {spans:?}");
        assert!(text.is_char_boundary(span.range.start) && text.is_char_boundary(span.range.end), "{what}: a span cuts a character of {text:?}: {spans:?}");
        at = span.range.end;
    }
    assert_eq!(at, text.len(), "{what}: the spans stop short of the end of {text:?}: {spans:?}");
}

/// The lines of a text as `Growing` cuts them, each with its spans from a lexer that was given the lines before it: the
/// reading that `Growing` must come to whatever way the text came.
fn lines_of(lang: Lang, text: &str) -> Vec<(String, Vec<Span>)> {
    let mut highlighter = Highlighter::new(lang);
    text.split_inclusive('\n')
        .map(|piece| {
            let line = piece.strip_suffix('\n').unwrap_or(piece);
            let line = line.strip_suffix('\r').unwrap_or(line);
            (line.to_string(), highlighter.line(line))
        })
        .collect()
}

fn rows(growing: &Growing) -> Vec<(String, Vec<Span>)> {
    (0..growing.len())
        .map(|ix| {
            let (line, spans) = growing.line(ix).unwrap();
            (line.to_string(), spans.to_vec())
        })
        .collect()
}

// ---- what each language is read as (tables) --------------------------------------------------------

#[test]
fn rust_golden() {
    golden(Lang::Rust, &[
        ("fn main() { let x: u32 = 0x1F + 2_000; println!(\"hi {x}\\n\"); } // done", "fn/Keyword main/Function let/Keyword u32/Type 0x1F/Number 2_000/Number println!/Function \"hi {x}/String \\n/Escape \"/String // done/Comment"),
        ("/// Doc here\n#[derive(Debug, Clone)]\npub struct Point<'a> { x: &'a str }", "/// Doc here/DocComment #[derive(Debug, Clone)]/Attribute pub/Keyword struct/Keyword Point/Type 'a/Attribute 'a/Attribute str/Type"),
        ("let c = 'a'; let n = b'\\n'; let s = \"tab\\t\";", "let/Keyword 'a'/String let/Keyword b'/String \\n/Escape '/String let/Keyword \"tab/String \\t/Escape \"/String"),
        ("let s = r#\"raw \"quoted\" text\"#; let t = true;", "let/Keyword r#\"raw \"quoted\" text\"#/String let/Keyword true/Constant"),
        ("/* block /* nested */ still */ let t = None;", "/* block /* nested */ still *//Comment let/Keyword None/Constant"),
        ("/* open\nmiddle\nclose */ fn x() {}", "/* open/Comment middle/Comment close *//Comment fn/Keyword x/Function"),
        ("impl<T: Clone> Foo for Bar<T> where T: Send { fn go(&self) -> Option<Self> { None } }", "impl/Keyword T/Type Clone/Type Foo/Type for/Control Bar/Type T/Type where/Keyword T/Type Send/Type fn/Keyword go/Function self/Keyword Option/Type Self/Type None/Constant"),
        ("fn f<'a>(x: &'a u8) -> char { 'x' }", "fn/Keyword f/Function 'a/Attribute 'a/Attribute u8/Type char/Type 'x'/String"),
        ("let a = 1.5e-3f32 + 0b1010 + 1_000u64 + 0o17;", "let/Keyword 1.5e-3f32/Number 0b1010/Number 1_000u64/Number 0o17/Number"),
        ("match x { Some(n) if n > 0 => n, _ => 0 }", "match/Control Some/Constant if/Control 0/Number 0/Number"),
        ("//! crate doc\nuse std::collections::HashMap;", "//! crate doc/DocComment use/Keyword HashMap/Type"),
        ("let s = \"first\nsecond\"; let n = 1;", "let/Keyword \"first/String second\"/String let/Keyword 1/Number"),
        ("pub async fn run() -> Result<(), Box<dyn Error>> { loop { break; } }", "pub/Keyword async/Keyword fn/Keyword run/Function Result/Type Box/Type dyn/Keyword Error/Type loop/Control break/Control"),
        ("let v = vec![1, 2]; assert_eq!(v.len(), 2); let r: Vec<u8> = Vec::new();", "let/Keyword vec!/Function 1/Number 2/Number assert_eq!/Function len/Function 2/Number let/Keyword Vec/Type u8/Type Vec/Type new/Function"),
        ("unsafe impl Send for X {} const N: usize = 4; static S: &str = \"s\"; type A = u8;", "unsafe/Keyword impl/Keyword Send/Type for/Control X/Type const/Keyword N/Type usize/Type 4/Number static/Keyword S/Type str/Type \"s\"/String type/Keyword A/Type u8/Type"),
    ]);
}

#[test]
fn typescript_golden() {
    golden(Lang::TypeScript, &[
        ("export async function f<T>(a: number, b?: string): Promise<T> { return await g(`x ${a + 1} y`); }", "export/Keyword async/Keyword function/Keyword f/Function T/Type number/Type string/Type Promise/Type T/Type return/Control await/Keyword g/Function `x /String 1/Number  y`/String"),
        ("interface User { id: number; name: string } type Id = string | number; enum E { A, B }", "interface/Keyword User/Type number/Type string/Type type/Keyword Id/Type string/Type number/Type enum/Keyword E/Type A/Type B/Type"),
        ("let x: Array<string> | undefined = undefined as any; function g(...r: number[]): void {}", "let/Keyword Array/Type string/Type undefined/Constant undefined/Constant as/Keyword any/Type function/Keyword g/Function number/Type void/Keyword"),
        ("type Fn = (a: number) => void; declare module \"x\" { export const y: number }", "type/Keyword Fn/Type number/Type void/Keyword declare/Keyword module/Keyword \"x\"/String export/Keyword const/Keyword number/Type"),
        ("class A extends B { constructor() { super(); this.x = () => 1; } }", "class/Keyword A/Type extends/Keyword B/Type constructor/Function super/Keyword this/Keyword 1/Number"),
        ("const s = 'it\\'s' + \"q\\\"x\";", "const/Keyword 'it/String \\'/Escape s'/String \"q/String \\\"/Escape x\"/String"),
        ("// line\n/* block */\n/** doc */ function f() {}", "// line/Comment /* block *//Comment /** doc *//DocComment function/Keyword f/Function"),
        ("const n = [0xFF, 1_000, 3.14, .5, 1e3, 10n];", "const/Keyword 0xFF/Number 1_000/Number 3.14/Number .5/Number 1e3/Number 10n/Number"),
        ("import { a } from 'x'; export default async () => await y;", "import/Keyword from/Keyword 'x'/String export/Keyword default/Control async/Keyword await/Keyword"),
        ("const o = { key: \"v\", n: 1, ok: true, no: null, u: undefined };", "const/Keyword \"v\"/String 1/Number true/Constant null/Constant undefined/Constant"),
        ("const t = `line ${a} and ${b.c(`inner ${d}`)}`;", "const/Keyword `line /String  and /String c/Function `inner /String `/String `/String"),
        ("for (const k of Object.keys(o)) { if (!k) continue; else break; }", "for/Control const/Keyword of/Keyword Object/Type keys/Function if/Control continue/Control else/Control break/Control"),
        ("const el = `multi\nline ${x}\nend`;", "const/Keyword `multi/String line /String end`/String"),
    ]);
}

#[test]
fn javascript_golden() {
    golden(Lang::JavaScript, &[
        ("const re = /ab+c/gi; const q = a / b / c; if (x) { return /x/.test(y); }", "const/Keyword /ab+c/gi/String const/Keyword if/Control return/Control /x//String test/Function"),
        ("const half = (a + b) / 2 / c; const r = x.replace(/\\s+/g, ' ');", "const/Keyword 2/Number const/Keyword replace/Function /\\s+/g/String ' '/String"),
    ]);
}

#[test]
fn python_golden() {
    golden(Lang::Python, &[
        ("def f(x: int, *args, **kw) -> str:\n    \"\"\"Doc\n    more\"\"\"\n    return f\"{x!r:>10} done\" # c", "def/Keyword f/Function int/Type str/Type \"\"\"Doc/String     more\"\"\"/String return/Control f\"/String 10/Number  done\"/String # c/Comment"),
        ("@decorator\nclass A(B): pass", "@decorator/Attribute class/Keyword A/Type B/Type pass/Keyword"),
        ("import os\nfrom a import b as c\nif x is not None and y in z: print(0x1f, 1e-3, 3.14j, None, True)", "import/Keyword from/Keyword import/Keyword as/Keyword if/Control is/Keyword not/Keyword None/Constant and/Keyword in/Keyword print/Function 0x1f/Number 1e-3/Number 3.14j/Number None/Constant True/Constant"),
        ("x = 1  # note", "1/Number # note/Comment"),
        ("squares = [n * n for n in range(10) if n % 2 == 0]", "for/Control in/Keyword range/Function 10/Number if/Control 2/Number 0/Number"),
        ("async def go():\n    await asyncio.sleep(1)", "async/Keyword def/Keyword go/Function await/Keyword sleep/Function 1/Number"),
        ("'''multi\nline''' + r'\\d+' + b\"x\\n\"", "'''multi/String line'''/String r'\\d+'/String b\"x/String \\n/Escape \"/String"),
        ("try:\n    pass\nexcept ValueError as e:\n    raise\nfinally:\n    pass", "try/Control pass/Keyword except/Control ValueError/Type as/Keyword raise/Keyword finally/Control pass/Keyword"),
        ("with open(\"f\") as fh:\n    yield from fh", "with/Keyword open/Function \"f\"/String as/Keyword yield/Keyword from/Keyword"),
        ("x = {\"a\": 1, 'b': [1, 2]}; self.x = lambda y: not y", "\"a\"/String 1/Number 'b'/String 1/Number 2/Number lambda/Keyword not/Keyword"),
        ("def g():\n    return \"a\\tb\" 'c' \"\"", "def/Keyword g/Function return/Control \"a/String \\t/Escape b\"/String 'c'/String \"\"/String"),
    ]);
}

// Mended to the new fact (b3794): the flags of a command (`-euo`, `-la`, `--flag`) are marked as a class of their own, which they were not.
#[cfg(unix)]
#[test]
fn shell_golden() {
    golden(Lang::Shell, &[
        ("#!/bin/bash\nset -euo pipefail", "#!/bin/bash/Comment set/Function -euo/Property"),
        ("for f in *.rs; do echo \"$f is ${HOME}/x $(date)\"; done # trailing", "for/Control in/Control do/Control echo/Function \"/String $f/Variable  is /String ${HOME}/Variable /x /String $(/Variable date/Function )/Variable \"/String done/Control # trailing/Comment"),
        ("export PATH=\"$HOME/bin:$PATH\"", "export/Keyword PATH/Variable \"/String $HOME/Variable /bin:/String $PATH/Variable \"/String"),
        ("cat <<EOF\nhello $USER\nEOF\necho after", "cat/Function EOF/Constant hello /String $USER/Variable EOF/Constant echo/Function"),
        ("if [ -f x ] && ls -la | grep 'a b'; then exit 1; fi", "if/Control -f/Property ls/Function -la/Property grep/Function 'a b'/String then/Control exit/Keyword 1/Number fi/Control"),
        ("echo 'single $quoted' \"dbl $v\" \\$escaped", "echo/Function 'single $quoted'/String \"dbl /String $v/Variable \"/String \\$/Escape"),
        ("cat file.txt | sort -u > out.txt 2>&1 &", "cat/Function sort/Function -u/Property 2/Number 1/Number"),
        ("case $1 in start) run;; *) usage;; esac", "case/Control $1/Variable in/Control run/Function usage/Function esac/Control"),
        ("foo() { local x=1; echo \"${x:-default}\"; }", "foo/Function local/Keyword x/Variable 1/Number echo/Function \"/String ${x:-default}/Variable \"/String"),
        ("while read -r line; do echo \"$line\"; done < input.txt", "while/Control read/Function -r/Property do/Control echo/Function \"/String $line/Variable \"/String done/Control"),
        ("VAR=value cmd --flag=1 arg # comment", "VAR/Variable cmd/Function --flag/Property 1/Number # comment/Comment"),
        ("echo \"a\nb\" && cd \"$(dirname \"$0\")\"", "echo/Function \"a/String b\"/String cd/Function \"/String $(/Variable dirname/Function \"/String $0/Variable \"/String )/Variable \"/String"),
    ]);
}

/// The class of the stretch of `text` that holds `word` (its first appearance): what the highlighter says it is.
pub(super) fn kind_at(lang: Lang, text: &str, word: &str) -> Kind {
    let at = text.find(word).expect("the word is in the text");
    spans(lang, text).into_iter().find(|span| span.range.contains(&at)).map_or(Kind::Plain, |span| span.kind)
}

/// b3794: the flags of a command are told from the words round them, as a key is told from its value elsewhere: `--release` and `-j` are one class that is neither the command's nor a value's,
/// and a dash that is no flag (the end of the flags, the standard input, a negative number) is not made one. The class is the highlighter's; the hue is the palette's.
#[test]
fn the_flags_of_a_shell_command_are_a_class_of_their_own_and_the_words_round_them_keep_theirs() {
    let line = "cargo build --release -j 4";
    let (long, short) = (kind_at(Lang::Shell, line, "--release"), kind_at(Lang::Shell, line, "-j"));
    assert_eq!(long, Kind::Property, "a long flag is told from the words round it: {}", show(Lang::Shell, line));
    assert_eq!(long, short, "a short flag is the same kind of word: {}", show(Lang::Shell, line));
    assert_eq!(kind_at(Lang::Shell, line, "cargo"), Kind::Function, "the command is the command");
    assert_eq!(kind_at(Lang::Shell, line, "build"), Kind::Plain, "its subcommand has no class of its own");
    assert_eq!(kind_at(Lang::Shell, line, "4"), Kind::Number, "and a value is a value");
    assert_eq!(show(Lang::Shell, "echo - -- -1"), "echo/Function", "a dash alone, the end of the flags and a negative number are no flags");
}

#[test]
fn json_golden() {
    golden(Lang::Json, &[
        ("{\"a\": 1, \"b\": [true, null, 2.5e3], \"c\": {\"d\": \"e\\n\"}}", "\"a\"/Property 1/Number \"b\"/Property true/Constant null/Constant 2.5e3/Number \"c\"/Property \"d\"/Property \"e/String \\n/Escape \"/String"),
        ("[\n  {\"id\": 1, \"name\": \"a\\u00e9\"},\n  {\"id\": -2.5e+3, \"ok\": false}\n]", "\"id\"/Property 1/Number \"name\"/Property \"a/String \\u00e9/Escape \"/String \"id\"/Property 2.5e+3/Number \"ok\"/Property false/Constant"),
        ("// c\n{/* c */ \"k\": 1}", "// c/Comment /* c *//Comment \"k\"/Property 1/Number"),
        ("{\"url\": \"http://x:80/a\", \"k\": \"v\"}", "\"url\"/Property \"http://x:80/a\"/String \"k\"/Property \"v\"/String"),
        ("{\"a\": \"b", "\"a\"/Property \"b/String"),
    ]);
}

#[test]
fn toml_golden() {
    golden(Lang::Toml, &[
        ("[package]\nname = \"x\"\nversion = \"0.1.0\"\n[dependencies]\nserde = { version = \"1\", features = [\"derive\"] }\nn = 12 # c\nd = 1979-05-27", "[package]/Tag name/Property \"x\"/String version/Property \"0.1.0\"/String [dependencies]/Tag serde/Property version/Property \"1\"/String features/Property \"derive\"/String n/Property 12/Number # c/Comment d/Property 1979-05-27/Number"),
        ("[[bin]]\nname = 'a'\npath = \"src/main.rs\"", "[[bin]]/Tag name/Property 'a'/String path/Property \"src/main.rs\"/String"),
        ("a.b = true\nc = [1, 2.5, -3]\ne = 0xff", "a.b/Property true/Constant c/Property 1/Number 2.5/Number -3/Number e/Property 0xff/Number"),
        ("s = \"\"\"\nmulti\nline\"\"\"\nafter = 1", "s/Property \"\"\"/String multi/String line\"\"\"/String after/Property 1/Number"),
    ]);
}

#[test]
fn yaml_golden() {
    golden(Lang::Yaml, &[
        ("name: build\non:\n  push:\n    branches: [main]\njobs:\n  - name: a\n    run: |\n      echo hi\n      echo there\n    x: 1 # c\n", "name/Property on/Property push/Property branches/Property jobs/Property name/Property run/Property echo hi/String echo there/String x/Property 1/Number # c/Comment"),
        ("---\nanchor: &a {k: v}\nref: *a\nq: \"quoted: yes\"\nb: true\nn: null\n", "anchor/Property &a/Attribute k/Property ref/Property *a/Attribute q/Property \"quoted: yes\"/String b/Property true/Constant n/Property null/Constant"),
        ("- one\n- two: 2\n  three: 'x'\n", "two/Property 2/Number three/Property 'x'/String"),
        ("key: >\n  folded\n  text\nnext: 1\n", "key/Property folded/String text/String next/Property 1/Number"),
    ]);
}

#[test]
fn go_golden() {
    golden(Lang::Go, &[
        ("package main\nfunc (s *S) Go(a int) (string, error) { go f(); return \"x\", nil }", "package/Keyword func/Keyword S/Type Go/Function int/Type string/Type error/Type go/Control f/Function return/Control \"x\"/String nil/Constant"),
        ("type T struct { A int `json:\"a\"` }", "type/Keyword T/Type struct/Keyword A/Type int/Type `json:\"a\"`/String"),
        ("x := map[string]int{\"a\": 1}; defer f(); // c", "map/Keyword string/Type int/Type \"a\"/String 1/Number defer/Control f/Function // c/Comment"),
        ("const raw = `multi\nline`; var r = 'x'", "const/Keyword `multi/String line`/String var/Keyword 'x'/String"),
    ]);
}

#[test]
fn c_golden() {
    golden(Lang::C, &[
        ("#include <stdio.h>\n#define MAX 10", "#include/Attribute <stdio.h>/String #define/Attribute MAX/Constant 10/Number"),
        ("int main(void) { char *s = \"a\\n\"; return 0x10 + 'c'; } /* c */", "int/Type main/Function void/Type char/Type \"a/String \\n/Escape \"/String return/Control 0x10/Number 'c'/String /* c *//Comment"),
        ("static const unsigned long n = 10UL; struct s { int x; } v;", "static/Keyword const/Keyword unsigned/Type long/Type 10UL/Number struct/Keyword s/Type int/Type"),
        ("#if defined(X)\n// c\n#endif", "#if/Attribute defined/Function X/Type // c/Comment #endif/Attribute"),
    ]);
}

#[test]
fn cpp_golden() {
    golden(Lang::Cpp, &[
        ("template<typename T> class Foo : public Bar { std::vector<int> v; auto f() -> void { nullptr; } };", "template/Keyword typename/Keyword T/Type class/Keyword Foo/Type public/Keyword Bar/Type vector/Type int/Type auto/Keyword f/Function void/Type nullptr/Constant"),
        ("auto l = [&](int x) { return x * 2; }; // c", "auto/Keyword int/Type return/Control 2/Number // c/Comment"),
        ("namespace a { constexpr int n = 42; } using namespace std;", "namespace/Keyword a/Type constexpr/Keyword int/Type 42/Number using/Keyword namespace/Keyword std/Type"),
        ("const char* s = \"a\"; new int[3]; delete p; bool b = x ? true : false;", "const/Keyword char/Type \"a\"/String new/Keyword int/Type 3/Number delete/Keyword bool/Type true/Constant false/Constant"),
    ]);
}

#[test]
fn java_golden() {
    golden(Lang::Java, &[
        ("@Override public static void main(String[] args) { final int x = 10; System.out.println(\"hi\"); }", "@Override/Attribute public/Keyword static/Keyword void/Type main/Function String/Type final/Keyword int/Type 10/Number System/Type println/Function \"hi\"/String"),
        ("public class A extends B implements C { private final List<String> l = new ArrayList<>(); }", "public/Keyword class/Keyword A/Type extends/Keyword B/Type implements/Keyword C/Type private/Keyword final/Keyword List/Type String/Type new/Keyword ArrayList/Type"),
        ("/** doc */ int x = 0xFF; long y = 10L; // c", "/** doc *//DocComment int/Type 0xFF/Number long/Type 10L/Number // c/Comment"),
        ("String t = \"\"\"\n  text\n  \"\"\"; boolean b = true || false;", "String/Type \"\"\"/String   text/String   \"\"\"/String boolean/Type true/Constant false/Constant"),
    ]);
}

#[test]
fn kotlin_golden() {
    golden(Lang::Kotlin, &[
        ("fun main(args: Array<String>) { val x = 1; println(\"hi $x ${x + 1}\") }", "fun/Keyword main/Function Array/Type String/Type val/Keyword 1/Number println/Function \"hi /String $x/Variable  /String 1/Number \"/String"),
        ("data class P(val a: Int, var b: String?) : Base()", "data/Keyword class/Keyword P/Type val/Keyword Int/Type var/Keyword String/Type Base/Type"),
        ("when (x) { 1 -> \"one\" else -> null } // c", "when/Control 1/Number \"one\"/String else/Control null/Constant // c/Comment"),
        ("val s = \"\"\"\n raw $x\n\"\"\"", "val/Keyword \"\"\"/String  raw /String $x/Variable \"\"\"/String"),
    ]);
}

#[test]
fn swift_golden() {
    golden(Lang::Swift, &[
        ("func f(_ a: Int) -> String { let s = \"x \\(a)\"; guard let b = c else { return \"\" }; return s }", "func/Keyword f/Function Int/Type String/Type let/Keyword \"x /String \"/String guard/Control let/Keyword else/Control return/Control \"\"/String return/Control"),
        ("struct P: Codable { var x: Int = 0; let y: String? }", "struct/Keyword P/Type Codable/Type var/Keyword Int/Type 0/Number let/Keyword String/Type"),
        ("// c\nclass A { init() {} } /* b */", "// c/Comment class/Keyword A/Type init/Keyword /* b *//Comment"),
        ("@available(iOS 13, *) func g() async throws { try await h() }", "@available/Attribute 13/Number func/Keyword g/Function async/Keyword throws/Keyword try/Control await/Keyword h/Function"),
    ]);
}

#[test]
fn html_golden() {
    golden(Lang::Html, &[
        ("<!DOCTYPE html>\n<div class=\"a\" id='b'>Hi &amp; bye <!-- c --></div>\n<br/>", "<!DOCTYPE html>/Attribute div/Tag class/Property \"a\"/String id/Property 'b'/String &amp;/Escape <!-- c -->/Comment div/Tag br/Tag"),
        ("<a href=\"x?y=1&z=2\" disabled>link</a>", "a/Tag href/Property \"x?y=1&z=2\"/String disabled/Property a/Tag"),
        ("<!-- multi\nline -->\n<p>x</p>", "<!-- multi/Comment line -->/Comment p/Tag p/Tag"),
        ("<input\n  type=\"text\"\n  value='v'\n/>", "input/Tag type/Property \"text\"/String value/Property 'v'/String"),
    ]);
}

#[test]
fn css_golden() {
    golden(Lang::Css, &[
        (".a:hover, #b > p { color: #fff; margin: 0 auto; width: calc(100% - 2px); } @media (min-width: 10px) { a { b: c } }", ".a/Type :hover/Attribute #b/Type p/Tag color/Property #fff/Number margin/Property 0/Number width/Property calc/Function 100%/Number 2px/Number @media/Keyword min-width/Property 10px/Number a/Tag b/Property"),
        ("a {\n  color: red; /* c */\n  background: url(x.png) no-repeat;\n}", "a/Tag color/Property /* c *//Comment background/Property url/Function x.png/String"),
        ("@import \"x.css\";\n:root { --main: 10px; font: 12px/1.5 \"A\", serif !important; }", "@import/Keyword \"x.css\"/String :root/Attribute --main/Property 10px/Number font/Property 12px/Number 1.5/Number \"A\"/String !important/Keyword"),
        ("/* multi\nline */\n.b::after { content: \"x\"; }", "/* multi/Comment line *//Comment .b/Type ::after/Attribute content/Property \"x\"/String"),
    ]);
}

#[test]
fn sql_golden() {
    golden(Lang::Sql, &[
        ("SELECT id, name FROM users WHERE age > 18 AND name LIKE 'a%' ORDER BY id; -- c", "SELECT/Keyword FROM/Keyword WHERE/Keyword 18/Number AND/Keyword LIKE/Keyword 'a%'/String ORDER/Keyword BY/Keyword -- c/Comment"),
        ("select count(*) from t group by x having count(*) > 1;", "select/Keyword count/Function from/Keyword group/Keyword by/Keyword having/Keyword count/Function 1/Number"),
        ("INSERT INTO t (a, b) VALUES (1, 'x''y'), (NULL, \"z\");", "INSERT/Keyword INTO/Keyword t/Function VALUES/Keyword 1/Number 'x''y'/String NULL/Constant \"z\"/String"),
        ("/* c */ CREATE TABLE t (id INT PRIMARY KEY, n VARCHAR(10) NOT NULL);", "/* c *//Comment CREATE/Keyword TABLE/Keyword t/Function INT/Type PRIMARY/Keyword KEY/Keyword VARCHAR/Type 10/Number NOT/Keyword NULL/Constant"),
    ]);
}

#[test]
fn diff_golden() {
    golden(Lang::Diff, &[
        ("diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@ fn x\n-old\n+new\n ctx\n", "diff --git a/x b/x/Comment --- a/x/Attribute +++ b/x/Attribute @@ -1,2 +1,2 @@/Tag -old/Removed +new/Added"),
        ("+added\n-removed\n plain\n\\ No newline at end of file\n", "+added/Added -removed/Removed \\ No newline at end of file/Comment"),
        ("index 1..2 100644\n@@ -0,0 +1 @@\n+x", "index 1..2 100644/Comment @@ -0,0 +1 @@/Tag +x/Added"),
        ("--- a\n+++ b\n+++x\n---y", "--- a/Attribute +++ b/Attribute +++x/Added ---y/Removed"),
    ]);
}

// Mended to the new fact (b3794): the flags of the commands of a `RUN` (`--release`, `-y`) are marked as the shell's are.
#[test]
fn dockerfile_golden() {
    golden(Lang::Dockerfile, &[
        ("FROM rust:1.80 AS build\nRUN cargo build --release && echo \"$X\"\nCOPY . /app\n# c", "FROM/Keyword AS/Keyword RUN/Keyword cargo/Function --release/Property echo/Function \"/String $X/Variable \"/String COPY/Keyword # c/Comment"),
        ("ENV A=1 \\\n    B=2\nWORKDIR /app", "ENV/Keyword A/Variable 1/Number B/Variable 2/Number WORKDIR/Keyword"),
        ("RUN apt-get update \\\n && apt-get install -y curl", "RUN/Keyword apt-get/Function apt-get/Function -y/Property"),
        ("CMD [\"a\", \"b\"]\nEXPOSE 80", "CMD/Keyword \"a\"/String \"b\"/String EXPOSE/Keyword 80/Number"),
    ]);
}

#[test]
fn ruby_golden() {
    golden(Lang::Ruby, &[
        ("def hi(name = \"x\")\n  puts \"hi #{name}\" if name\nend", "def/Keyword hi/Function \"x\"/String \"hi /String \"/String if/Control end/Keyword"),
        ("class A < B; attr_reader :x; end # c", "class/Keyword A/Type B/Type attr_reader/Keyword :x/Constant end/Keyword # c/Comment"),
        ("=begin\ncomment\n=end\nx = nil", "=begin/Comment comment/Comment =end/Comment nil/Constant"),
        ("h = { a: 1, \"b\" => 2.5 }; @i = $g; foo&.bar", "1/Number \"b\"/String 2.5/Number @i/Variable $g/Variable"),
    ]);
}

#[test]
fn lua_golden() {
    golden(Lang::Lua, &[
        ("local function f(a, b) return a .. \"x\" end -- c", "local/Keyword function/Keyword f/Function return/Control \"x\"/String end/Keyword -- c/Comment"),
        ("local s = [[long\nstring]] local t = {1, 2}", "local/Keyword [[long/String string]]/String local/Keyword 1/Number 2/Number"),
        ("--[[ block\ncomment ]] if x == nil then print(0x10) end", "--[[ block/Comment comment ]]/Comment if/Control nil/Constant then/Control print/Function 0x10/Number end/Keyword"),
        ("for i = 1, 10 do local n = #t; end", "for/Control 1/Number 10/Number do/Control local/Keyword end/Keyword"),
    ]);
}

#[test]
fn markdown_golden() {
    golden(Lang::Markdown, &[
        ("# Title\n\nSome `code` and **bold**.", "# Title/Keyword `code`/String"),
        ("```rust\nfn x() {}\n```\nafter", "rust/Attribute fn/Keyword x/Function"),
        ("Intro\n\n1. one `x`\n2. two", "`x`/String"),
        ("[link](http://x.y) and <http://z>", "(http://x.y)/Property <http://z>/Property"),
    ]);
}

// Mended to the new fact (b3794): the flags after the commands of a session (`--release`, `-la`) are marked as the shell's are.
#[test]
fn console_golden() {
    golden(Lang::Console, &[
        ("$ cargo test --release\n   Compiling x v0.1\nuser@host:~$ ls -la", "cargo/Function --release/Property ls/Function -la/Property"),
        ("$ echo \"a\" \\\n> b\nout", "echo/Function \"a\"/String"),
        ("% git status # c\nOn branch main", "git/Function # c/Comment"),
        ("# make install\n$ x=1", "make/Function x/Variable 1/Number"),
    ]);
}


// ---- the signs, which the tables leave out -------------------------------------------------------

#[test]
fn signs_are_operators_and_punctuation_and_nothing_is_lost() {
    assert_eq!(marks(Lang::Rust, "let a = b + 1;", true), "let/Keyword =/Operator +/Operator 1/Number ;/Punct");
    assert_eq!(marks(Lang::Json, "{\"a\": [1, 2]}", true), "{/Punct \"a\"/Property :/Operator [/Punct 1/Number ,/Punct 2/Number ]}/Punct");
    // Mended to the new fact (b3794): `-l` is a flag, a class of its own.
    assert_eq!(marks(Lang::Shell, "ls | wc -l > f", true), "ls/Function |/Operator wc/Function -l/Property >/Operator");
    assert_eq!(marks(Lang::Css, "a { b: c; }", true), "a/Tag {/Punct b/Property :/Punct ;/Punct }/Punct");
}

#[test]
fn a_line_that_is_nothing_has_no_spans_and_a_text_that_is_nothing_has_none() {
    for lang in LANGS {
        assert!(spans(lang, "").is_empty(), "{lang:?}");
        assert!(Highlighter::new(lang).line("").is_empty(), "{lang:?}");
    }
}

// ---- the names of languages --------------------------------------------------------------------

#[test]
fn a_fence_names_a_language_as_people_write_it() {
    let known = [
        ("rust", Lang::Rust),
        ("rs", Lang::Rust),
        ("Rust", Lang::Rust),
        ("rust,ignore", Lang::Rust),
        ("rust no_run", Lang::Rust),
        ("{.python}", Lang::Python),
        ("python title=\"x.py\"", Lang::Python),
        ("ts", Lang::TypeScript),
        ("tsx", Lang::TypeScript),
        ("typescript", Lang::TypeScript),
        ("js", Lang::JavaScript),
        ("jsx", Lang::JavaScript),
        ("javascript", Lang::JavaScript),
        ("json", Lang::Json),
        ("jsonc", Lang::Json),
        ("toml", Lang::Toml),
        ("yaml", Lang::Yaml),
        ("yml", Lang::Yaml),
        ("py", Lang::Python),
        ("python", Lang::Python),
        ("sh", Lang::Shell),
        ("bash", Lang::Shell),
        ("zsh", Lang::Shell),
        ("shell", Lang::Shell),
        ("console", Lang::Console),
        ("go", Lang::Go),
        ("c", Lang::C),
        ("h", Lang::C),
        ("cpp", Lang::Cpp),
        ("c++", Lang::Cpp),
        ("java", Lang::Java),
        ("kotlin", Lang::Kotlin),
        ("swift", Lang::Swift),
        ("html", Lang::Html),
        ("xml", Lang::Html),
        ("css", Lang::Css),
        ("scss", Lang::Css),
        ("sql", Lang::Sql),
        ("diff", Lang::Diff),
        ("patch", Lang::Diff),
        ("dockerfile", Lang::Dockerfile),
        ("ruby", Lang::Ruby),
        ("lua", Lang::Lua),
        ("md", Lang::Markdown),
    ];
    for (word, lang) in known {
        assert_eq!(Lang::from_fence(word), Some(lang), "{word:?}");
    }
    for unknown in ["", " ", "text", "txt", "log", "mermaid", "plaintext", "rustacean", "c#", "```", "{}", "diffs"] {
        assert_eq!(Lang::from_fence(unknown), None, "{unknown:?}");
    }
}

#[test]
fn a_path_names_a_language_by_its_name_and_then_by_its_extension() {
    let known = [
        ("src/main.rs", Lang::Rust),
        ("a/b/c.tsx", Lang::TypeScript),
        ("x.JS", Lang::JavaScript),
        ("data.json", Lang::Json),
        ("Cargo.toml", Lang::Toml),
        ("Cargo.lock", Lang::Toml),
        ("ci.yml", Lang::Yaml),
        ("run.py", Lang::Python),
        ("deploy.sh", Lang::Shell),
        (".zshrc", Lang::Shell),
        ("Dockerfile", Lang::Dockerfile),
        ("docker/Dockerfile.dev", Lang::Dockerfile),
        ("README.md", Lang::Markdown),
        ("Rakefile", Lang::Ruby),
        ("main.go", Lang::Go),
        ("a.hpp", Lang::Cpp),
        ("a.h", Lang::C),
        ("style.css", Lang::Css),
        ("q.sql", Lang::Sql),
        ("x.patch", Lang::Diff),
        ("index.html", Lang::Html),
    ];
    for (path, lang) in known {
        assert_eq!(Lang::from_path(Path::new(path)), Some(lang), "{path:?}");
    }
    for unknown in ["noextension", "a.unknown", "archive.tar.gz", "", "dir/", "x.txt", ".gitignore"] {
        assert_eq!(Lang::from_path(Path::new(unknown)), None, "{unknown:?}");
    }
}

// ---- the caps ------------------------------------------------------------------------------------

#[test]
fn a_text_that_is_too_big_is_left_plain() {
    let by_bytes = "let a = 1;\n".repeat(MAX_BYTES / 11 + 1);
    assert!(by_bytes.len() > MAX_BYTES && too_big(&by_bytes));
    assert_eq!(spans(Lang::Rust, &by_bytes), vec![Span { range: 0..by_bytes.len(), kind: Kind::Plain }]);
    let by_lines = "a\n".repeat(MAX_LINES);
    assert!(by_lines.len() < MAX_BYTES && too_big(&by_lines));
    assert_eq!(spans(Lang::Python, &by_lines).len(), 1);
    // One line fewer is read.
    let fine = "let a = 1;\n".repeat(MAX_LINES - 1);
    assert!(!too_big(&fine));
    assert!(spans(Lang::Rust, &fine).iter().any(|span| span.kind == Kind::Keyword));
    // The size itself is the limit and not one byte less.
    let edge = format!("{}\n", "a".repeat(100)).repeat(MAX_BYTES / 101);
    assert!(edge.len() <= MAX_BYTES && !too_big(&edge));
    assert!(too_big(&format!("{edge}{}", "b".repeat(MAX_BYTES - edge.len() + 1))));
}

#[test]
fn a_line_that_is_too_long_is_plain_and_the_lines_around_it_are_not() {
    let long = "x".repeat(MAX_LINE + 1);
    let text = format!("let a = 1;\n{long}\nlet b = 2;");
    let found = spans(Lang::Rust, &text);
    assert_tiles(&found, &text, "long line");
    let long_at = 11..11 + long.len();
    assert!(found.iter().filter(|span| span.range.start < long_at.end && span.range.end > long_at.start).all(|span| span.kind == Kind::Plain));
    assert_eq!(found.iter().filter(|span| span.kind == Kind::Keyword).count(), 2);
    // What a long line does not read does not end what was begun before it: the comment goes on to its end.
    let text = format!("/*\n{long}\n*/ let c = 3;");
    let found = spans(Lang::Rust, &text);
    let comment_end = text.find("*/").unwrap() + 2;
    assert!(found.iter().any(|span| span.kind == Kind::Comment && span.range.end == comment_end), "{found:?}");
    assert!(found.iter().any(|span| span.kind == Kind::Keyword && span.range.start > comment_end));
    // A line that is exactly the limit is read.
    let edge = format!("let a = \"{}\";", "x".repeat(MAX_LINE - 11));
    assert_eq!(edge.len(), MAX_LINE);
    assert!(spans(Lang::Rust, &edge).iter().any(|span| span.kind == Kind::Keyword));
    assert_eq!(spans(Lang::Rust, &format!("{edge} "))[0].kind, Kind::Plain);
}

// ---- properties ----------------------------------------------------------------------------------

#[test]
fn random_text_is_tiled_by_spans_in_every_language() {
    for (index, lang) in LANGS.into_iter().enumerate() {
        for seed in 0..120u64 {
            let mut rng = Rng::new(0x5EED + seed * 977 + index as u64 * 1_000_003);
            let pieces = rng.below(160);
            let text = random_text(&mut rng, pieces);
            let found = spans(lang, &text);
            assert_tiles(&found, &text, &format!("{lang:?} seed {seed}"));
            assert!(found.iter().filter(|span| span.kind != Kind::Plain).all(|span| !text[span.range.clone()].contains('\n')), "{lang:?}: a span crosses a line in {text:?}");
        }
    }
}

#[test]
fn text_that_is_cut_or_damaged_is_still_tiled_and_never_panics() {
    for (index, lang) in LANGS.into_iter().enumerate() {
        for seed in 0..60u64 {
            let mut rng = Rng::new(0xC0FFEE + seed * 7919 + index as u64 * 104_729);
            let pieces = 20 + rng.below(120);
            let whole = random_text(&mut rng, pieces);
            for _ in 0..4 {
                let cut = cut(&mut rng, &whole);
                assert_tiles(&spans(lang, &cut), &cut, &format!("{lang:?} cut, seed {seed}"));
            }
            for _ in 0..3 {
                let damaged = corrupt(&mut rng, &whole);
                assert_tiles(&spans(lang, &damaged), &damaged, &format!("{lang:?} damaged, seed {seed}"));
            }
        }
    }
}

#[test]
fn every_line_of_code_a_lexer_reads_is_tiled_whatever_came_before_it() {
    for (index, lang) in LANGS.into_iter().enumerate() {
        let mut rng = Rng::new(0xBEEF + index as u64);
        let mut highlighter = Highlighter::new(lang);
        for _ in 0..400 {
            let pieces = rng.below(40);
            let line = random_text(&mut rng, pieces).replace(['\n', '\r'], "");
            let found = highlighter.line(&line);
            assert_tiles(&found, &line, &format!("{lang:?} line"));
        }
    }
}

#[test]
fn real_code_cut_at_every_character_does_not_panic() {
    // Every prefix of a few honest samples (a lexer that looks one character ahead is found out at the cut).
    let samples = [
        (Lang::Rust, "fn main() { let s = r#\"a\"#; /* c /* d */ */ println!(\"\\u{1F600} {x}\"); } // \u{e9}\n'a' b'\\n' 'static"),
        (Lang::Python, "def f(x):\n    \"\"\"d\"\"\"\n    return f\"{x!r:>{w}}\" + b'\\x41' + r'\\d'  # \u{65e5}\n"),
        (Lang::Shell, "cat <<-EOF\n  $(date) ${a:-b} \"$x\"\nEOF\necho 'a'\"b\" \\\n  c | wc -l # c\n"),
        (Lang::JavaScript, "const r = /a[/]b/g; const t = `a${`b${c}`}d`; x = a / b / c; // \u{1f600}\n"),
        (Lang::Html, "<!DOCTYPE html><a href=\"x\" b='y'>&amp; <!-- c --></a><br/>\n"),
        (Lang::Css, "a:hover, .b { color: #fff; width: calc(1px + 2%); } /* c */ @media (min-width: 1px) { }\n"),
        (Lang::Yaml, "a: &x [1, 2]\nb: |\n  text\nc: \"q\" # c\n- d: 'e'\n"),
        (Lang::Markdown, "# T\n```rust\nfn x() {}\n```\n`c` **b** [l](u)\n"),
    ];
    for (lang, text) in samples {
        for at in 0..=text.len() {
            if text.is_char_boundary(at) {
                assert_tiles(&spans(lang, &text[..at]), &text[..at], &format!("{lang:?} cut at {at}"));
            }
        }
    }
}

// ---- a block that is still being said ----------------------------------------------------------

/// The text in pieces of random sizes (cut inside lines and inside characters' edges only at their edges).
fn pieces_of(rng: &mut Rng, text: &str, most: usize) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let mut end = (at + 1 + rng.below(most)).min(text.len());
        while !text.is_char_boundary(end) {
            end += 1;
        }
        pieces.push(text[at..end].to_string());
        at = end;
    }
    pieces
}

#[test]
fn a_growing_text_is_read_as_if_it_had_come_whole_at_every_step() {
    for (index, lang) in LANGS.into_iter().enumerate() {
        for seed in 0..25u64 {
            let mut rng = Rng::new(0xF00D + seed * 31 + index as u64 * 65_537);
            let pieces = 30 + rng.below(100);
            let text = random_text(&mut rng, pieces);
            let mut growing = Growing::new(lang);
            let mut so_far = String::new();
            let mut before: Vec<(String, Vec<Span>)> = Vec::new();
            for piece in pieces_of(&mut rng, &text, 24) {
                so_far.push_str(&piece);
                growing.update(&so_far);
                assert_eq!(growing.text(), so_far);
                let now = rows(&growing);
                assert_eq!(now, lines_of(lang, &so_far), "{lang:?} seed {seed}, after {so_far:?}");
                // Nothing flickers: the lines that were finished before are the same lines with the same colours.
                let finished = before.len().saturating_sub(1);
                assert_eq!(&now[..finished], &before[..finished], "{lang:?} seed {seed}: a finished line changed");
                before = now;
            }
        }
    }
}

#[test]
fn a_growing_text_that_is_replaced_is_read_again_from_its_start() {
    let mut growing = Growing::new(Lang::Rust);
    growing.update("let a = 1;\nlet b");
    growing.update("let a = 1;\nlet b = 2;\n");
    assert_eq!(rows(&growing), lines_of(Lang::Rust, "let a = 1;\nlet b = 2;\n"));
    growing.update("fn x() {}\n");
    assert_eq!(rows(&growing), lines_of(Lang::Rust, "fn x() {}\n"));
    growing.update("");
    assert!(growing.is_empty());
    growing.update("/* open\n");
    growing.update("/* open\nstill */ let c = 1;");
    assert_eq!(rows(&growing), lines_of(Lang::Rust, "/* open\nstill */ let c = 1;"));
    assert_eq!(growing.line(5), None);
}

#[test]
fn a_block_that_comes_in_pieces_costs_what_it_costs_to_read_it_once() {
    // 2,000 lines, a few hundred pieces: each line is read once when it is finished and the unfinished one again with each piece.
    let line = "    let value = compute(\"text\", 0x1F, &items[i]); // note\n";
    let text = line.repeat(2000);
    let mut rng = Rng::new(7);
    let pieces = pieces_of(&mut rng, &text, 400);
    let mut growing = Growing::new(Lang::Rust);
    let mut so_far = String::new();
    // What it costs is the work of this thread, which is its CPU clock and not the wall's: a process that is not run for seconds moves the
    // wall clock for nothing.
    let start = crate::testkit::mutate::thread_cpu_time();
    for piece in &pieces {
        so_far.push_str(piece);
        growing.update(&so_far);
    }
    let took = crate::testkit::mutate::thread_cpu_time().saturating_sub(start);
    assert_eq!(growing.len(), 2000);
    assert!(growing.lexed() <= 2000 + pieces.len() + 1, "{} lines read for 2000 lines in {} pieces", growing.lexed(), pieces.len());
    assert_eq!(rows(&growing), lines_of(Lang::Rust, &text));
    eprintln!("2,000 lines in {} pieces: {} lines read, {took:?} of CPU time", pieces.len(), growing.lexed());
    assert!(took < Duration::from_secs(2), "{took:?} of CPU time");
}

#[test]
fn a_growing_text_that_gets_too_big_goes_plain_and_stays_plain() {
    let mut growing = Growing::new(Lang::Rust);
    let mut so_far = String::new();
    for _ in 0..MAX_LINES + 50 {
        so_far.push_str("let a = 1;\n");
        growing.update(&so_far);
    }
    assert!(growing.is_plain());
    assert_eq!(growing.len(), MAX_LINES + 50);
    assert!(growing.line(MAX_LINES).unwrap().1.is_empty());
    assert_eq!(growing.line(MAX_LINES).unwrap().0, "let a = 1;");
    // Something else begins again, and is coloured.
    growing.update("let a = 1;\n");
    assert!(!growing.is_plain() && !growing.line(0).unwrap().1.is_empty());
}

// ---- time ----------------------------------------------------------------------------------------

#[test]
fn a_megabyte_of_code_is_read_in_a_blink() {
    let sample = "fn main() { let s = \"x\\n\"; /* c */ println!(\"{}\", 0x1F + 2); } // end\n";
    let text = sample.repeat(1_000_000 / sample.len() + 1);
    let start = Instant::now();
    let mut highlighter = Highlighter::new(Lang::Rust);
    let mut count = 0;
    for line in text.lines() {
        count += highlighter.line(line).len();
    }
    let took = start.elapsed();
    eprintln!("1 MB of Rust, line by line: {count} spans in {took:?}");
    assert!(count > 100_000 && took < crate::testkit::slack_for(Duration::from_secs(5)), "{count} spans in {took:?}");
}

#[test]
fn nothing_that_a_line_can_hold_makes_a_lexer_slow() {
    // Lines of the longest size that is read, made of what each lexer has a rule that looks ahead for: its cost per byte must not
    // grow with the length of the line.
    let patterns = ["\"", "'", "`", "/*", "${", "$(", "<<", "(((", "\\", "<!--", "[[", "a:a:", "\"\":", "- "];
    let mut slowest = (Duration::ZERO, String::new());
    let start = Instant::now();
    for lang in LANGS {
        for pattern in patterns {
            let line = pattern.repeat(MAX_LINE / pattern.len());
            let text = format!("{line}\n").repeat(16);
            let began = Instant::now();
            let mut highlighter = Highlighter::new(lang);
            for line in text.lines() {
                let found = highlighter.line(line);
                assert_tiles(&found, line, &format!("{lang:?} {pattern:?}"));
            }
            let took = began.elapsed();
            if took > slowest.0 {
                slowest = (took, format!("{lang:?} {pattern:?}"));
            }
            assert!(took < crate::testkit::slack_for(Duration::from_secs(5)), "{lang:?} took {took:?} for 16 lines of {pattern:?}");
        }
    }
    eprintln!("every language, {} patterns, 64 KB each: {:?} in all, the slowest {:?} ({})", patterns.len(), start.elapsed(), slowest.0, slowest.1);
}

#[test]
fn a_growing_text_says_how_many_of_its_first_lines_are_as_they_were() {
    let mut growing = Growing::new(Lang::Rust);
    growing.update("let a = 1;\nlet b = 2;\nlet c");
    assert_eq!(growing.len(), 3);
    assert_eq!(growing.kept(), 0, "nothing was there before");
    // The same text again changes nothing: all of it is as it was.
    growing.update("let a = 1;\nlet b = 2;\nlet c");
    assert_eq!(growing.kept(), 3);
    // The text goes on: the two lines that were finished are as they were, the one that was not is read again.
    growing.update("let a = 1;\nlet b = 2;\nlet c = 3;\nlet d");
    assert_eq!((growing.len(), growing.kept()), (4, 2));
    growing.update("let a = 1;\nlet b = 2;\nlet c = 3;\nlet d = 4;\n");
    assert_eq!((growing.len(), growing.kept()), (4, 3));
    // Another text is read from its start, and nothing of the one before is kept.
    growing.update("fn main() {}\n");
    assert_eq!((growing.len(), growing.kept()), (1, 0));
}

#[test]
fn a_growing_text_of_no_language_has_its_lines_and_no_colours() {
    let mut growing = Growing::unlit();
    growing.update("graph TD\n  A --> B\n");
    assert_eq!(growing.len(), 2);
    assert_eq!(growing.line(1), Some(("  A --> B", &[][..])));
    growing.update("graph TD\n  A --> B\n  B --> C");
    assert_eq!((growing.len(), growing.kept()), (3, 2));
    assert!((0..growing.len()).all(|ix| growing.line(ix).unwrap().1.is_empty()));
    // Replaced, it is still a text of no language.
    growing.update("a quite different text");
    assert_eq!((growing.len(), growing.kept()), (1, 0));
    assert!(growing.line(0).unwrap().1.is_empty());
    assert_eq!(growing.lexed(), 0, "nothing is ever read by a lexer");
}

#[test]
fn span_cache_hits_on_unchanged_lines_invalidates_on_edits_and_evicts_lru_entries() {
    let mut cache = SpanCache::new(3);
    assert!(cache.is_empty());
    let first = cache.spans_for_line(Lang::Rust, "let alpha = 42;");
    assert_eq!(cache.stats(), (0, 1));
    let again = cache.spans_for_line(Lang::Rust, "let alpha = 42;");
    assert_eq!(cache.stats(), (1, 1), "second lookup of identical line is a cache hit");
    assert!(std::sync::Arc::ptr_eq(&first, &again));

    // Content change invalidates and produces fresh spans.
    let edited = cache.spans_for_line(Lang::Rust, "let alpha = \"changed\";");
    assert_eq!(cache.stats(), (1, 2));
    assert_ne!(&*first, &*edited);

    // Fill to capacity (3 entries: alpha=42, alpha="changed", beta=1).
    let _ = cache.spans_for_line(Lang::Rust, "let beta = 1;");
    assert_eq!(cache.len(), 3);
    assert_eq!(cache.stats(), (1, 3));

    // Touch "let alpha = 42;" so "let alpha = \"changed\";" becomes the LRU entry.
    let _ = cache.spans_for_line(Lang::Rust, "let alpha = 42;");
    assert_eq!(cache.stats(), (2, 3));

    // Insert a 4th line: evicts "let alpha = \"changed\";" while keeping "let alpha = 42;".
    let _ = cache.spans_for_line(Lang::Rust, "let gamma = 2;");
    assert_eq!(cache.len(), 3);
    assert_eq!(cache.stats(), (2, 4));

    // "let alpha = 42;" is still a hit; "let alpha = \"changed\";" was evicted and misses.
    let _ = cache.spans_for_line(Lang::Rust, "let alpha = 42;");
    assert_eq!(cache.stats(), (3, 4));
    let _ = cache.spans_for_line(Lang::Rust, "let alpha = \"changed\";");
    assert_eq!(cache.stats(), (3, 5));

    // Global cached_spans helper also returns consistent spans across languages.
    let sh1 = cached_spans(Lang::Shell, "cargo test --release");
    let sh2 = cached_spans(Lang::Shell, "cargo test --release");
    assert!(std::sync::Arc::ptr_eq(&sh1, &sh2));

    // Overwriting an existing key on a hash collision cleans up the old order entry instead of accumulating duplicates.
    let mut collision_cache = SpanCache::new(2);
    let shared_key = (Lang::Rust, 999, 6);
    collision_cache.insert(shared_key, "line_a", std::sync::Arc::from(plain(6)));
    collision_cache.insert(shared_key, "line_b", std::sync::Arc::from(plain(6)));
    assert_eq!(collision_cache.len(), 1);
    assert_eq!(
        collision_cache.order.iter().filter(|(k, _)| *k == shared_key).count(),
        1,
        "overwriting an existing key must not leave duplicate order entries"
    );
}
