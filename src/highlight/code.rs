//! The lexer that most of the languages share: comments, strings (with their escapes and what is put into them), numbers, words
//! and the signs between them, with a table for each language of the words it gives a meaning to and a few switches for what
//! it does that the others do not (a lifetime and a character in Rust, a regular expression in JavaScript, an f-string in
//! Python, a heredoc in a shell). It reads a line at a time; what has to be remembered from one line to the next is a `State`.
//!
//! It is a lexer and not a parser: it colours a word by the table it is in and by the sign that follows it, and where that is
//! a guess (a `/` that may divide or begin a regular expression, a CamelCase word that may be a type) the guess is the usual
//! one. Everything it does not understand is plain.

use super::{Kind, State, Tiler};

// The switches of a `Spec`: what a language does that the others do not.
/// Block comments nest (Rust, Kotlin, Swift).
const NESTED: u32 = 1 << 0;
/// Words are known in any case (SQL).
const FOLD: u32 = 1 << 1;
/// `'a` is a lifetime and `'a'` a character (Rust).
const LIFETIMES: u32 = 1 << 2;
/// A `/` that does not follow a value begins a regular expression (JavaScript).
const REGEX: u32 = 1 << 3;
/// `"""` and `'''` strings.
const TRIPLE: u32 = 1 << 4;
/// Letters before a quote say what the string is: `r".."`, `b".."`, `f".."`.
const PREFIX: u32 = 1 << 5;
/// `r#".."#` (Rust).
const RAW_HASH: u32 = 1 << 6;
/// `$name` is a variable (shells).
const DOLLAR: u32 = 1 << 7;
/// `<<TAG` begins the lines of a heredoc.
const HEREDOC: u32 = 1 << 8;
/// `name!(` is a macro called (Rust).
const MACROS: u32 = 1 << 9;
/// A CamelCase word is a type and a SCREAMING one a constant.
const CAPS: u32 = 1 << 10;
/// A `#` begins a comment only at the start of a word (shells).
const WORD_HASH: u32 = 1 << 11;
/// A string that a colon follows is a key (JSON).
const KEYS: u32 = 1 << 12;
/// `@name` is an attribute (a decorator, an annotation).
const ANNOT: u32 = 1 << 13;
/// `#[..]` is an attribute (Rust).
const HASH_ATTR: u32 = 1 << 14;
/// `#include` and the like, at the start of a line (C).
const PREPROC: u32 = 1 << 15;
/// Backtick strings with `${..}` in them (JavaScript).
const TEMPLATE: u32 = 1 << 16;
/// `f"{x}"` (Python).
const I_F: u32 = 1 << 17;
/// `"#{x}"` (Ruby).
const I_HASH: u32 = 1 << 18;
/// `"${x}"` and `"$x"` (Kotlin).
const I_KOTLIN: u32 = 1 << 19;
/// `"\(x)"` (Swift).
const I_SWIFT: u32 = 1 << 20;
/// `$x`, `${x}` and `$(x)` in double quotes (shells).
const I_SHELL: u32 = 1 << 21;
/// A word is what is between spaces and signs, and a command comes first in a line (shells).
const SHELLISH: u32 = 1 << 22;
/// `Name(` is a call, though `Name` looks like a type (Go, C).
const CALL_FIRST: u32 = 1 << 23;
/// A `$` is a letter in a name (JavaScript).
const DOLLAR_IDENT: u32 = 1 << 24;
/// `--[[ ]]` and `[[ ]]` (Lua).
const F_LUA: u32 = 1 << 25;
/// `:symbol`, `@ivar`, `$gvar` and `=begin` (Ruby).
const F_RUBY: u32 = 1 << 26;
/// `Get-ChildItem` is one name, a `-Name` after a space is a parameter and `-eq` an operator (PowerShell).
const F_PS: u32 = 1 << 27;
/// A `.` is a letter in a name (`read.csv`), and `%in%` is one operator (R).
const F_R: u32 = 1 << 28;
/// `@list` and `%hash` are variables, and a line that begins `=pod` (or any `=word`) is documentation up to `=cut` (Perl).
const F_PERL: u32 = 1 << 29;

/// What is known of a language: its words, how a comment and a string begin, and its switches.
pub(super) struct Spec {
    /// The words are in one string, with a space between each, and looked for one by one: the tables are short and the lexer is
    /// not where the time goes.
    keywords: &'static str,
    control: &'static str,
    types: &'static str,
    constants: &'static str,
    /// The words after which the next word is the name of a function, and of a type.
    fn_intro: &'static str,
    type_intro: &'static str,
    line_comments: &'static [&'static str],
    doc_line: &'static [&'static str],
    block: Option<(&'static str, &'static str)>,
    doc_block: &'static [&'static str],
    /// The quotes that begin a string, those of them whose strings have no escapes, and those whose strings go over lines.
    quotes: &'static str,
    raw_quotes: &'static str,
    more_lines: &'static str,
    f: u32,
}

const BASE: Spec = Spec {
    keywords: "",
    control: "",
    types: "",
    constants: "",
    fn_intro: "",
    type_intro: "",
    line_comments: &[],
    doc_line: &[],
    block: None,
    doc_block: &[],
    quotes: "\"'",
    raw_quotes: "",
    more_lines: "",
    f: 0,
};

const C_COMMENTS: Option<(&str, &str)> = Some(("/*", "*/"));

pub(super) static RUST: Spec = Spec {
    keywords: "as async await const crate dyn enum extern fn impl in let mod move mut pub ref self static struct super trait type union unsafe use where macro_rules",
    control: "if else match loop while for break continue return yield",
    types: "i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64 bool char str String Vec Option Result Box Self",
    constants: "true false None Some Ok Err",
    fn_intro: "fn",
    type_intro: "struct enum trait type union",
    line_comments: &["//"],
    doc_line: &["///", "//!"],
    block: C_COMMENTS,
    doc_block: &["/**", "/*!"],
    more_lines: "\"",
    f: NESTED | LIFETIMES | PREFIX | RAW_HASH | MACROS | CAPS | HASH_ATTR,
    ..BASE
};

const JS_WORDS: &str = "async await class const debugger delete export extends function import in instanceof let new of static typeof var void with yield this super as from";
const JS_CONTROL: &str = "if else for while do switch case default break continue return throw try catch finally";

pub(super) static JAVASCRIPT: Spec = Spec {
    keywords: JS_WORDS,
    control: JS_CONTROL,
    constants: "true false null undefined NaN Infinity",
    fn_intro: "function",
    type_intro: "class",
    line_comments: &["//"],
    block: C_COMMENTS,
    doc_block: &["/**"],
    quotes: "\"'`",
    more_lines: "`",
    f: REGEX | CAPS | ANNOT | DOLLAR_IDENT | TEMPLATE,
    ..BASE
};

pub(super) static TYPESCRIPT: Spec = Spec {
    keywords: "async await class const debugger delete export extends function import in instanceof let new of static typeof var void with yield this super as from abstract declare enum implements interface keyof namespace private protected public readonly type is infer satisfies asserts override module",
    control: JS_CONTROL,
    types: "string number boolean any unknown never void object symbol bigint",
    constants: "true false null undefined NaN Infinity",
    fn_intro: "function",
    type_intro: "class interface type enum namespace",
    line_comments: &["//"],
    block: C_COMMENTS,
    doc_block: &["/**"],
    quotes: "\"'`",
    more_lines: "`",
    f: REGEX | CAPS | ANNOT | DOLLAR_IDENT | TEMPLATE,
    ..BASE
};

pub(super) static JSON: Spec = Spec {
    constants: "true false null",
    line_comments: &["//"],
    block: C_COMMENTS,
    quotes: "\"",
    f: KEYS,
    ..BASE
};

pub(super) static PYTHON: Spec = Spec {
    keywords: "and as assert async await class def del from global import in is lambda nonlocal not or pass raise with yield",
    control: "if elif else for while try except finally return break continue",
    types: "int str float bool list dict set tuple bytes object type bytearray complex frozenset",
    constants: "True False None",
    fn_intro: "def",
    type_intro: "class",
    line_comments: &["#"],
    f: TRIPLE | PREFIX | CAPS | ANNOT | I_F,
    ..BASE
};

pub(super) static SHELL: Spec = Spec {
    keywords: "function export local readonly declare typeset unset alias unalias source return exit break continue shift trap eval exec",
    control: "if then else elif fi for while until do done case esac in",
    line_comments: &["#"],
    raw_quotes: "'",
    more_lines: "\"'",
    f: DOLLAR | HEREDOC | WORD_HASH | I_SHELL | SHELLISH,
    ..BASE
};

pub(super) static GO: Spec = Spec {
    keywords: "chan const func import interface map package struct type var",
    control: "if else for range switch case default break continue return goto fallthrough select defer go",
    types: "int int8 int16 int32 int64 uint uint8 uint16 uint32 uint64 uintptr float32 float64 complex64 complex128 string bool byte rune error any",
    constants: "true false nil iota",
    fn_intro: "func",
    type_intro: "type",
    line_comments: &["//"],
    block: C_COMMENTS,
    quotes: "\"'`",
    raw_quotes: "`",
    more_lines: "`",
    f: CAPS | CALL_FIRST,
    ..BASE
};

const C_CONTROL: &str = "if else for while do switch case default break continue return goto";

pub(super) static C: Spec = Spec {
    keywords: "const enum extern inline register restrict sizeof static struct typedef union volatile",
    control: C_CONTROL,
    types: "void char short int long float double signed unsigned bool size_t ssize_t uint8_t uint16_t uint32_t uint64_t int8_t int16_t int32_t int64_t FILE",
    constants: "true false NULL",
    type_intro: "struct enum union",
    line_comments: &["//"],
    block: C_COMMENTS,
    doc_block: &["/**"],
    f: PREPROC | CALL_FIRST | CAPS,
    ..BASE
};

pub(super) static CPP: Spec = Spec {
    keywords: "const enum extern inline register restrict sizeof static struct typedef union volatile class namespace template typename using virtual override final public private protected explicit friend operator new delete this constexpr noexcept auto static_cast dynamic_cast reinterpret_cast const_cast mutable",
    control: "if else for while do switch case default break continue return goto try catch throw",
    types: "void char short int long float double signed unsigned bool size_t string vector map set unique_ptr shared_ptr optional wchar_t int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t",
    constants: "true false nullptr NULL",
    type_intro: "struct enum union class namespace",
    line_comments: &["//"],
    block: C_COMMENTS,
    doc_block: &["/**"],
    f: PREPROC | CAPS | CALL_FIRST,
    ..BASE
};

pub(super) static JAVA: Spec = Spec {
    keywords: "abstract assert class enum extends final implements import instanceof interface native new package private protected public static strictfp super synchronized this throws transient volatile record var sealed permits",
    control: "if else for while do switch case default break continue return throw try catch finally yield",
    types: "boolean byte char double float int long short void",
    constants: "true false null",
    type_intro: "class interface enum record",
    line_comments: &["//"],
    block: C_COMMENTS,
    doc_block: &["/**"],
    f: ANNOT | CAPS | TRIPLE,
    ..BASE
};

pub(super) static KOTLIN: Spec = Spec {
    keywords: "abstract actual annotation as by class companion const constructor crossinline data delegate dynamic enum expect external final fun get import in infix init inline inner interface internal is lateinit noinline object open operator out override package private protected public reified sealed set super suspend tailrec this typealias val var vararg where",
    control: "if else for while do when break continue return throw try catch finally",
    types: "Int Long Short Byte Float Double Boolean Char String Unit Any Nothing Array List Map Set",
    constants: "true false null",
    fn_intro: "fun",
    type_intro: "class interface object enum typealias",
    line_comments: &["//"],
    block: C_COMMENTS,
    doc_block: &["/**"],
    f: NESTED | ANNOT | CAPS | TRIPLE | I_KOTLIN,
    ..BASE
};

pub(super) static SWIFT: Spec = Spec {
    keywords: "actor associatedtype async await class convenience deinit enum extension fileprivate final func import indirect infix init inout internal lazy let mutating nonmutating open operator override postfix precedencegroup prefix private protocol public required rethrows self static struct subscript super throws typealias unowned var weak where",
    control: "if else guard for while repeat switch case default break continue return throw try catch defer do fallthrough in",
    types: "Int Double Float Bool String Character Array Dictionary Set Optional Any AnyObject Void Self",
    constants: "true false nil",
    fn_intro: "func",
    type_intro: "class struct enum protocol extension actor typealias",
    line_comments: &["//"],
    doc_line: &["///"],
    block: C_COMMENTS,
    doc_block: &["/**"],
    f: NESTED | ANNOT | CAPS | TRIPLE | I_SWIFT,
    ..BASE
};

pub(super) static RUBY: Spec = Spec {
    keywords: "alias and begin class def do end module not or self super then undef in require require_relative include extend attr_accessor attr_reader attr_writer private public protected lambda proc raise",
    control: "if elsif else unless case when while until for break next redo retry return rescue ensure yield",
    constants: "true false nil",
    fn_intro: "def",
    type_intro: "class module",
    line_comments: &["#"],
    raw_quotes: "'",
    more_lines: "\"'",
    f: CAPS | F_RUBY | HEREDOC | I_HASH,
    ..BASE
};

pub(super) static LUA: Spec = Spec {
    keywords: "and end function in local not or",
    control: "if then else elseif for while do repeat until break return goto",
    constants: "true false nil",
    fn_intro: "function",
    line_comments: &["--"],
    f: F_LUA,
    ..BASE
};

pub(super) static SQL: Spec = Spec {
    keywords: "select from where group by order having limit offset join inner left right full outer cross on as and or not in is distinct union all insert into values update set delete create alter drop table index view database schema column primary key foreign references unique default check constraint add rename to with recursive case when then else end begin commit rollback transaction grant revoke truncate explain returning using over partition asc desc like between exists",
    types: "int integer bigint smallint tinyint serial bigserial decimal numeric float double real boolean bool char varchar text date time timestamp timestamptz datetime blob json jsonb uuid",
    constants: "null true false",
    line_comments: &["--"],
    block: C_COMMENTS,
    quotes: "'\"`",
    raw_quotes: "'",
    more_lines: "'\"",
    f: FOLD,
    ..BASE
};

/// PowerShell: words in any case, `$name` variables (also inside double quotes), `<# #>` comments, and strings that go over lines and have no backslash (its escape is the backtick, which is
/// not read: a `` `" `` ends the string here).
pub(super) static POWERSHELL: Spec = Spec {
    keywords: "begin class data dynamicparam end enum filter from function hidden in param process static using workflow parallel sequence",
    control: "if elseif else switch for foreach while do until break continue return throw try catch finally trap exit",
    types: "string int long bool byte char decimal double float array hashtable object pscustomobject datetime timespan guid regex xml scriptblock securestring void",
    fn_intro: "function filter workflow",
    type_intro: "class enum",
    line_comments: &["#"],
    block: Some(("<#", "#>")),
    quotes: "\"'",
    raw_quotes: "\"'",
    more_lines: "\"'",
    f: FOLD | DOLLAR | I_SHELL | F_PS,
    ..BASE
};

/// Protocol Buffers: the `.proto` words, `message Name` and `rpc Name` as types and functions, field types, and CamelCase and SCREAMING names by shape.
pub(super) static PROTOBUF: Spec = Spec {
    keywords: "syntax edition package import option message enum service rpc returns stream extend extensions reserved oneof map optional required repeated group to max public weak",
    types: "double float int32 int64 uint32 uint64 sint32 sint64 fixed32 fixed64 sfixed32 sfixed64 bool string bytes",
    constants: "true false inf nan",
    fn_intro: "rpc",
    type_intro: "message enum service extend",
    line_comments: &["//"],
    block: C_COMMENTS,
    doc_block: &["/**"],
    f: CAPS,
    ..BASE
};

// Scala, Groovy and Gradle are read by one lexer of the C family (`//` and `/* */`, `"` and `"""` strings with `$name` put in them, `@Annotations`, CamelCase names as types); each has its own words.
const C_FAMILY: u32 = ANNOT | CAPS | TRIPLE | I_KOTLIN;

// `Option` is not in the list of types on purpose: the CamelCase rule of the family colours it as a type all the same, and the table of Windows words (`win_rules`) allows that word once in this
// file, for the list of Rust.
pub(super) static SCALA: Spec = Spec {
    keywords: "abstract case catch class def do else enum export extends extension final finally for forSome given if implicit import inline lazy match new object opaque override package private protected return sealed super then this throw trait transparent try type using val var while with yield end",
    control: "if else match case for while do try catch finally return throw yield",
    types: "Int Long Short Byte Float Double Boolean Char String Unit Any AnyVal AnyRef Nothing Null Either List Map Set Seq Vector Array Try Future",
    constants: "true false null None Nil",
    fn_intro: "def",
    type_intro: "class trait object type enum",
    line_comments: &["//"],
    block: C_COMMENTS,
    doc_block: &["/**"],
    f: NESTED | C_FAMILY,
    ..BASE
};

const GROOVY_KEYWORDS: &str = "abstract as assert class def enum extends final implements import in instanceof interface native new package private protected public static super synchronized this threadsafe throws trait transient volatile var";
const GROOVY_CONTROL: &str = "if else for while do switch case default break continue return throw try catch finally";
const GROOVY_TYPES: &str = "boolean byte char double float int long short void String Integer Long Double Boolean List Map Set Object Closure Date File";

pub(super) static GROOVY: Spec = Spec {
    keywords: GROOVY_KEYWORDS,
    control: GROOVY_CONTROL,
    types: GROOVY_TYPES,
    constants: "true false null",
    type_intro: "class interface enum trait",
    line_comments: &["//"],
    block: C_COMMENTS,
    doc_block: &["/**"],
    f: C_FAMILY,
    ..BASE
};

/// A `build.gradle`: Groovy, with the words of the build (`plugins`, `dependencies`, the names of the configurations that a dependency is given to).
pub(super) static GRADLE: Spec = Spec {
    keywords: "abstract as assert class def enum extends final implements import in instanceof interface native new package private protected public static super synchronized this threadsafe throws trait transient volatile var plugins apply dependencies repositories allprojects subprojects buildscript task tasks sourceSets android configurations ext project include rootProject pluginManagement dependencyResolutionManagement implementation api compileOnly runtimeOnly testImplementation testRuntimeOnly annotationProcessor classpath id version",
    control: GROOVY_CONTROL,
    types: "boolean byte char double float int long short void String Integer Long Double Boolean List Map Set Object Closure Date File Copy Delete Exec Jar Test JavaCompile",
    constants: "true false null",
    type_intro: "class interface enum trait",
    line_comments: &["//"],
    block: C_COMMENTS,
    doc_block: &["/**"],
    f: C_FAMILY,
    ..BASE
};

/// CMake: commands in any case (a word that a parenthesis follows is a command), `${VAR}` in and out of quotes, `#` comments at the start of a word, and the words that the arguments are made of.
/// A `#[[ ]]` comment is read as a line comment: its next lines are not.
pub(super) static CMAKE: Spec = Spec {
    keywords: "private public interface static shared module object imported alias required components optional config quiet exact cache internal force parent_scope version languages destination target files programs directory name_we absolute realpath append prepend output_variable result_variable working_directory command depends comment verbatim and or not strequal equal less greater matches defined exists",
    control: "if elseif else endif foreach endforeach while endwhile function endfunction macro endmacro return break continue block endblock",
    constants: "on off true false yes no",
    line_comments: &["#"],
    quotes: "\"",
    more_lines: "\"",
    f: FOLD | DOLLAR | I_SHELL | WORD_HASH,
    ..BASE
};

/// R: `<-` and `%in%`, names with dots in them, `NA` and `TRUE`, strings (a backtick makes a name, and is read as a string) and `#` comments.
pub(super) static R: Spec = Spec {
    keywords: "function library require requireNamespace source",
    control: "if else for while repeat break next return switch in stop tryCatch",
    constants: "TRUE FALSE NULL NA NA_integer_ NA_real_ NA_character_ NA_complex_ Inf NaN T F",
    line_comments: &["#"],
    quotes: "\"'`",
    more_lines: "\"'",
    f: F_R,
    ..BASE
};

/// Perl: `$scalar`, `@list` and `%hash`, `=pod` to `=cut`, heredocs, strings with `$name` in them, the words of the language and of its first-line builtins. No regular expression is read: a `/` is a sign.
pub(super) static PERL: Spec = Spec {
    keywords: "my our local state use no package sub require eval do defined ref bless print printf say die warn exit open close binmode chomp push pop shift unshift splice keys values each delete exists scalar wantarray join split sort reverse map grep sprintf lc uc length substr index",
    control: "if elsif else unless while until for foreach last next redo goto return given when default",
    constants: "undef __PACKAGE__ __FILE__ __LINE__ STDIN STDOUT STDERR",
    fn_intro: "sub",
    type_intro: "package",
    line_comments: &["#"],
    raw_quotes: "'",
    more_lines: "\"'",
    f: DOLLAR | HEREDOC | I_SHELL | CAPS | F_PERL,
    ..BASE
};

/// The words that PowerShell's comparison and logic are written in after a dash (`-eq`, `-and`, `-match`), with their case-sensitive and case-insensitive forms (`-ceq`, `-ieq`).
const PS_OPERATORS: &str = "eq ne gt ge lt le like notlike match notmatch contains notcontains in notin is isnot as and or xor not band bor bxor bnot shl shr replace split join f ieq ine igt ige ilt ile ilike inotlike imatch inotmatch ireplace isplit ceq cne cgt cge clt cle clike cnotlike cmatch cnotmatch creplace csplit ccontains icontains cin iin";

/// How a string ends.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Close {
    Quote(u8),
    Triple(u8),
    /// A raw string of Rust: a quote and this many `#`.
    Hashes(u8),
    /// A long bracket of Lua: `]`, this many `=`, `]`.
    Long(u8),
    /// It does not end by itself (the lines of a heredoc end by their tag).
    Never,
}

/// What a string has in it that is not the string's: where the program's own words are put into it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Interp {
    None,
    /// `{x}` in an f-string.
    Brace,
    /// `${x}`.
    Dollar,
    /// `${x}` and `$x` (Kotlin).
    DollarName,
    /// `#{x}`.
    Hash,
    /// `\(x)` (Swift).
    Paren,
    /// `$x`, `${x}`, `$(`.
    Shell,
}

/// A string (or a comment that is written as one) that did not end on its line: how it ends and what it is made of.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Open {
    close: Close,
    esc: bool,
    interp: Interp,
    kind: Kind,
}

/// A heredoc that is being read: the line that ends it, whether that line may be indented, and whether `$x` is put in its lines.
#[derive(Clone, Debug)]
pub(crate) struct Heredoc {
    tag: String,
    indented: bool,
    expand: bool,
}

/// What the word before says the next word is.
#[derive(Clone, Copy, PartialEq)]
enum Intro {
    No,
    Func,
    Type,
}

pub(super) fn run(spec: &'static Spec, line: &str, state: &mut State, t: &mut Tiler) {
    run_from(spec, line, 0, true, state, t);
}

/// Reads `line` from `from` on (what is before it was read by another lexer: a Dockerfile's instruction, a console's prompt).
/// `command` says whether a shell's first word there is a command (after a prompt it is; after `COPY` it is not).
pub(super) fn run_from(spec: &'static Spec, line: &str, from: usize, command: bool, state: &mut State, t: &mut Tiler) {
    let mut lexer = Lexer {
        spec,
        s: line,
        b: line.as_bytes(),
        at: from,
        t,
        next: State::Code,
        value: false,
        intro: Intro::No,
        cmd: command,
        first: from == 0,
        heredoc: None,
        depth: 0,
        parens: 0,
    };
    let carried = std::mem::take(state);
    let mut goes_on = true;
    match carried {
        State::Comment { depth, doc } => goes_on = lexer.carry_comment(depth, doc),
        State::Str(open) => goes_on = lexer.carry_string(open),
        State::Heredoc(heredoc) => goes_on = lexer.carry_heredoc(heredoc),
        _ => {}
    }
    if goes_on && spec.f & F_RUBY != 0 && from == 0 && line.starts_with("=begin") {
        lexer.t.put(0, line.len(), Kind::Comment);
        lexer.next = State::Comment { depth: 0, doc: false };
        goes_on = false;
    }
    // Perl's documentation: a line that begins `=` and a letter (`=pod`, `=head1`) and the lines after it, up to the one that begins `=cut`.
    if goes_on && spec.f & F_PERL != 0 && from == 0 && line.as_bytes().first() == Some(&b'=') && line.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic) {
        lexer.t.put(0, line.len(), Kind::Comment);
        if !line.starts_with("=cut") {
            lexer.next = State::Comment { depth: 0, doc: false };
        }
        goes_on = false;
    }
    if goes_on {
        lexer.main();
    }
    *state = lexer.next;
}

struct Lexer<'a, 't> {
    spec: &'static Spec,
    s: &'a str,
    b: &'a [u8],
    at: usize,
    t: &'t mut Tiler,
    /// What the next line begins in, when this one ends inside something.
    next: State,
    /// Whether the last thing read is a value (a word, a number, a string, a closing bracket): a `/` after it divides.
    value: bool,
    intro: Intro,
    /// Whether the next word of a shell's line is a command.
    cmd: bool,
    /// Whether only spaces have been read of the line.
    first: bool,
    heredoc: Option<Heredoc>,
    /// How deep inside the things put into strings this lexer is (they are read by a lexer of their own).
    depth: u8,
    /// The parentheses of a shell's line that are open: a `)` with none open ends the pattern of a `case`, and a command follows.
    parens: u32,
}

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_alphabetic()
}

fn is_ident_char(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

fn is_op_byte(byte: u8) -> bool {
    matches!(byte, b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'<' | b'>' | b'!' | b'&' | b'|' | b'^' | b'~' | b'?' | b':')
}

/// Whether a word of a shell is a flag of a command: one dash or two and a letter after them (`-j`, `-euo`, `--release`). A dash alone (the standard input), the `--` that ends the flags
/// and a negative number are none.
fn is_shell_flag(word: &str) -> bool {
    let rest = word.strip_prefix("--").or_else(|| word.strip_prefix('-'));
    rest.and_then(|rest| rest.chars().next()).is_some_and(char::is_alphabetic)
}

/// The signs that end a word of a shell.
fn is_shell_special(byte: u8) -> bool {
    matches!(byte, b'|' | b'&' | b';' | b'<' | b'>' | b'(' | b')' | b'{' | b'}' | b'[' | b']' | b'=' | b'$' | b'`' | b'"' | b'\'' | b'\\' | b'!')
}

/// Whether the word is one of those of the table.
fn has(table: &str, word: &str, fold: bool) -> bool {
    if word.is_empty() || word.len() > 24 || table.is_empty() {
        return false;
    }
    if fold {
        return table.split(' ').any(|known| known.eq_ignore_ascii_case(word));
    }
    // A search for the word in the whole table (which is a string of words with single spaces, and ASCII) is a good deal faster than
    // comparing it with each word: it is done for every word of a text, and for six tables.
    let (bytes, mut from) = (table.as_bytes(), 0);
    while let Some(found) = table[from..].find(word) {
        let (start, end) = (from + found, from + found + word.len());
        if (start == 0 || bytes[start - 1] == b' ') && (end == bytes.len() || bytes[end] == b' ') {
            return true;
        }
        from = start + 1;
    }
    false
}

/// `Name`, `HttpServer`: a capital first, and some small letters. A single capital (`T`) is a type too.
fn is_camel(word: &str) -> bool {
    let mut chars = word.chars();
    let Some(first) = chars.next() else { return false };
    first.is_uppercase() && (word.chars().count() == 1 || word.chars().any(char::is_lowercase))
}

/// `MAX_SIZE`: capitals, digits and underscores, at least two of them, and a capital.
fn is_screaming(word: &str) -> bool {
    word.chars().count() >= 2 && word.chars().any(char::is_uppercase) && word.chars().all(|ch| ch.is_uppercase() || ch.is_ascii_digit() || ch == '_')
}

/// Where the escape that begins at the backslash at `i` of `s` ends: `\n`, `\x41`, `\u00e9`, `\u{1F600}`, `\U0001F600`, and a backslash
/// before any character (which may be more than a byte) is that character's.
pub(super) fn escape_end(s: &str, i: usize) -> usize {
    let b = s.as_bytes();
    let n = i + 1;
    let Some(&c) = b.get(n) else { return b.len() };
    let hex = |from: usize, most: usize| {
        let mut end = from;
        while end < b.len() && end - from < most && b[end].is_ascii_hexdigit() {
            end += 1;
        }
        end
    };
    match c {
        b'x' => hex(n + 1, 2),
        b'u' if b.get(n + 1) == Some(&b'{') => b[n + 2..].iter().position(|byte| *byte == b'}').map_or(n + 2, |at| n + 2 + at + 1),
        b'u' => hex(n + 1, 4),
        b'U' => hex(n + 1, 8),
        _ => n + s.get(n..).and_then(|rest| rest.chars().next()).map_or(1, char::len_utf8),
    }
}

fn close_len(close: Close) -> usize {
    match close {
        Close::Quote(_) => 1,
        Close::Triple(_) => 3,
        Close::Hashes(n) => n as usize + 1,
        Close::Long(n) => n as usize + 2,
        Close::Never => 0,
    }
}

impl<'a> Lexer<'a, '_> {
    fn starts(&self, pattern: &str) -> bool {
        self.starts_at(self.at, pattern)
    }

    fn starts_at(&self, at: usize, pattern: &str) -> bool {
        self.b.get(at..).is_some_and(|rest| rest.starts_with(pattern.as_bytes()))
    }

    fn char_at(&self, at: usize) -> char {
        self.s.get(at..).and_then(|rest| rest.chars().next()).unwrap_or('\0')
    }

    fn flag(&self, flag: u32) -> bool {
        self.spec.f & flag != 0
    }

    /// The next byte after spaces is an opening parenthesis.
    fn call_after(&self, from: usize) -> bool {
        let mut at = from;
        while self.b.get(at).is_some_and(|byte| matches!(byte, b' ' | b'\t')) {
            at += 1;
        }
        self.b.get(at) == Some(&b'(')
    }

    fn main(&mut self) {
        let len = self.b.len();
        while self.at < len {
            let at = self.at;
            let c = self.b[at];
            if matches!(c, b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c) {
                self.at += 1;
                continue;
            }
            let first = std::mem::replace(&mut self.first, false);
            if self.comment() {
                continue;
            }
            if c == b'#' && self.flag(HASH_ATTR) && self.attribute() {
                continue;
            }
            if c == b'#' && first && self.flag(PREPROC) && self.directive() {
                continue;
            }
            if self.string() || self.sigil(c) {
                continue;
            }
            if self.flag(SHELLISH) && !is_shell_special(c) {
                self.shell_word();
                continue;
            }
            // A dot that follows a dot is the second of a range (`1..3` of PowerShell, Groovy and Perl, `0..5` of Rust), never the start of the number `.3`.
            let after_dot = at > 0 && self.b[at - 1] == b'.';
            if c.is_ascii_digit() || (c == b'.' && !self.value && !after_dot && self.b.get(at + 1).is_some_and(u8::is_ascii_digit)) {
                self.number();
                continue;
            }
            let ch = self.char_at(at);
            let r_dot = c == b'.' && self.flag(F_R) && self.b.get(at + 1).is_some_and(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'_' | b'.'));
            if is_ident_start(ch) || (c == b'$' && self.flag(DOLLAR_IDENT)) || r_dot {
                self.word();
                continue;
            }
            self.symbol(ch);
        }
        if let Some(heredoc) = self.heredoc.take()
            && matches!(self.next, State::Code)
        {
            self.next = State::Heredoc(heredoc);
        }
    }

    // ---- comments --------------------------------------------------------------------------------

    fn comment(&mut self) -> bool {
        let (at, len) = (self.at, self.b.len());
        for marker in self.spec.doc_line {
            if self.starts(marker) && !(marker.ends_with('/') && self.b.get(at + marker.len()) == Some(&b'/')) {
                self.t.put(at, len, Kind::DocComment);
                self.at = len;
                return true;
            }
        }
        if self.flag(F_LUA)
            && self.starts("--")
            && let Some(level) = self.long_open(at + 2)
        {
            self.open_long(at, at + level + 4, level, Kind::Comment);
            return true;
        }
        for marker in self.spec.line_comments {
            let word_start = at == 0 || self.b[at - 1].is_ascii_whitespace();
            if self.starts(marker) && (*marker != "#" || !self.flag(WORD_HASH) || word_start) {
                self.t.put(at, len, Kind::Comment);
                self.at = len;
                return true;
            }
        }
        if let Some((open, _)) = self.spec.block
            && self.starts(open)
        {
            let doc = self.spec.doc_block.iter().any(|marker| self.starts(marker)) && !self.starts("/**/");
            self.at = at + open.len();
            self.block_body(at, 1, doc);
            return true;
        }
        false
    }

    /// Whether a comment begins at `at` (an operator does not run into one).
    fn comment_at(&self, at: usize) -> bool {
        self.spec.line_comments.iter().any(|marker| *marker != "#" && self.starts_at(at, marker)) || self.spec.block.is_some_and(|(open, _)| self.starts_at(at, open))
    }

    /// The inside of a block comment, from where the lexer is, `depth` deep. The comment began at `begin` of this line (or at 0, if it
    /// goes on from the line before). Says whether the line goes on as code.
    fn block_body(&mut self, begin: usize, depth: u32, doc: bool) -> bool {
        let Some((open, close)) = self.spec.block else { return true };
        let kind = if doc { Kind::DocComment } else { Kind::Comment };
        let nested = self.flag(NESTED);
        let (mut depth, mut i) = (depth, self.at);
        while i < self.b.len() {
            if nested && self.starts_at(i, open) {
                depth += 1;
                i += open.len();
            } else if self.starts_at(i, close) {
                i += close.len();
                depth -= 1;
                if depth == 0 {
                    self.t.put(begin, i, kind);
                    self.at = i;
                    return true;
                }
            } else {
                i += 1;
            }
        }
        self.t.put(begin, self.b.len(), kind);
        self.at = self.b.len();
        self.next = State::Comment { depth, doc };
        false
    }

    fn carry_comment(&mut self, depth: u32, doc: bool) -> bool {
        if depth == 0 {
            // Ruby's `=begin` to `=end`.
            let kind = if doc { Kind::DocComment } else { Kind::Comment };
            self.t.put(0, self.b.len(), kind);
            self.at = self.b.len();
            if !(self.s.starts_with("=end") || (self.flag(F_PERL) && self.s.starts_with("=cut"))) {
                self.next = State::Comment { depth: 0, doc };
            }
            return false;
        }
        self.at = 0;
        self.block_body(0, depth, doc)
    }

    // ---- strings ---------------------------------------------------------------------------------

    /// Reads a string, a character or a regular expression where the lexer is, if there is one.
    fn string(&mut self) -> bool {
        let (at, len) = (self.at, self.b.len());
        let c = self.b[at];
        let spec = self.spec;
        if c == b'/' && self.flag(REGEX) && !self.value && self.regex() {
            return true;
        }
        if c == b'[' && self.flag(F_LUA)
            && let Some(level) = self.long_open(at)
        {
            self.open_long(at, at + level + 2, level, Kind::String);
            return true;
        }
        // Letters before the quote: what kind of string it is.
        let (mut quote_at, mut raw, mut fmt) = (at, false, false);
        if self.flag(PREFIX) && c.is_ascii_alphabetic() {
            let mut end = at;
            while end < len && (self.b[end].is_ascii_alphanumeric() || self.b[end] == b'_') {
                end += 1;
            }
            let word = &self.s[at..end];
            let letters = word.len() <= 3 && word.chars().all(|ch| "rRbBuUfFcCL8".contains(ch));
            let raw_hash = self.flag(RAW_HASH) && word.contains('r') && self.b.get(end) == Some(&b'#');
            if !letters || !(raw_hash || self.b.get(end).is_some_and(|byte| spec.quotes.as_bytes().contains(byte))) {
                return false;
            }
            (quote_at, raw, fmt) = (end, word.contains(['r', 'R']), word.contains(['f', 'F']));
        } else if !spec.quotes.as_bytes().contains(&c) {
            return false;
        }
        let q = self.b[quote_at];
        if q == b'#' {
            // r#".."#
            let hashes = self.b[quote_at..].iter().take_while(|byte| **byte == b'#').count();
            if self.b.get(quote_at + hashes) != Some(&b'"') {
                return false;
            }
            let open = Open { close: Close::Hashes(hashes.min(255) as u8), esc: false, interp: Interp::None, kind: Kind::String };
            self.begin(at, quote_at + hashes + 1, open);
            return true;
        }
        if q == b'\'' && self.flag(LIFETIMES) {
            self.t.put(at, quote_at, Kind::String);
            return self.tick(quote_at);
        }
        if self.flag(KEYS) && q == b'"' && self.key(at) {
            return true;
        }
        let esc = !raw && !spec.raw_quotes.as_bytes().contains(&q);
        let interp = if q == b'`' && self.flag(TEMPLATE) {
            Interp::Dollar
        } else if fmt && self.flag(I_F) {
            Interp::Brace
        } else if q == b'"' && self.flag(I_SHELL) {
            Interp::Shell
        } else if q == b'"' && self.flag(I_HASH) {
            Interp::Hash
        } else if q == b'"' && self.flag(I_KOTLIN) {
            Interp::DollarName
        } else if q == b'"' && self.flag(I_SWIFT) {
            Interp::Paren
        } else {
            Interp::None
        };
        let (close, delimiter) = if self.flag(TRIPLE) && matches!(q, b'"' | b'\'') && self.b.get(quote_at + 1) == Some(&q) && self.b.get(quote_at + 2) == Some(&q) {
            (Close::Triple(q), 3)
        } else {
            (Close::Quote(q), 1)
        };
        let open = Open { close, esc, interp, kind: Kind::String };
        self.begin(at, quote_at + delimiter, open);
        true
    }

    /// Starts a string whose opening (with what is before it) is `start..body`, and reads on to its end or the line's.
    fn begin(&mut self, start: usize, body: usize, open: Open) {
        self.t.put(start, body, open.kind);
        self.at = body;
        self.value = true;
        if !self.string_body(open, body) {
            let goes_on = match open.close {
                Close::Quote(q) => self.spec.more_lines.as_bytes().contains(&q),
                _ => true,
            };
            if goes_on {
                self.next = State::Str(open);
            }
        }
    }

    fn open_long(&mut self, start: usize, body: usize, level: usize, kind: Kind) {
        let open = Open { close: Close::Long(level.min(255) as u8), esc: false, interp: Interp::None, kind };
        self.begin(start, body, open);
    }

    /// `[`, any number of `=`, `[`: how many `=`.
    fn long_open(&self, at: usize) -> Option<usize> {
        if self.b.get(at) != Some(&b'[') {
            return None;
        }
        let level = self.b[at + 1..].iter().take_while(|byte| **byte == b'=').count();
        (self.b.get(at + 1 + level) == Some(&b'[')).then_some(level)
    }

    fn carry_string(&mut self, open: Open) -> bool {
        self.at = 0;
        self.value = true;
        if self.string_body(open, 0) {
            return true;
        }
        let goes_on = match open.close {
            Close::Quote(q) => self.spec.more_lines.as_bytes().contains(&q),
            _ => true,
        };
        if goes_on {
            self.next = State::Str(open);
        }
        false
    }

    fn closes(&self, close: Close, i: usize) -> bool {
        let b = self.b;
        match close {
            Close::Quote(q) => b[i] == q,
            Close::Triple(q) => b[i] == q && b.get(i + 1) == Some(&q) && b.get(i + 2) == Some(&q),
            Close::Hashes(n) => b[i] == b'"' && (1..=n as usize).all(|k| b.get(i + k) == Some(&b'#')),
            Close::Long(n) => b[i] == b']' && (1..=n as usize).all(|k| b.get(i + k) == Some(&b'=')) && b.get(i + n as usize + 1) == Some(&b']'),
            Close::Never => false,
        }
    }

    /// Reads the inside of a string from `from` to its end or the line's: the string in its kind, the escapes, and what is put into
    /// it by the program. Says whether the string ended on this line.
    fn string_body(&mut self, open: Open, from: usize) -> bool {
        let len = self.b.len();
        let (mut seg, mut i) = (from, from);
        while i < len {
            let c = self.b[i];
            if open.esc && c == b'\\' {
                self.t.put(seg, i, open.kind);
                if open.interp == Interp::Paren && self.b.get(i + 1) == Some(&b'(') && self.depth < 6 {
                    i = self.interpolate(open.interp, i);
                } else {
                    let end = self.escape_end(i);
                    self.t.put(i, end, Kind::Escape);
                    i = end;
                }
                seg = i;
                continue;
            }
            if self.closes(open.close, i) {
                let end = i + close_len(open.close);
                self.t.put(seg, end, open.kind);
                self.at = end;
                return true;
            }
            if open.interp == Interp::Brace && c == b'{' && self.b.get(i + 1) == Some(&b'{') {
                i += 2;
                continue;
            }
            if open.interp != Interp::None && open.interp != Interp::Paren && self.depth < 6 && self.interpolates(open.interp, i) {
                self.t.put(seg, i, open.kind);
                i = self.interpolate(open.interp, i);
                seg = i;
                continue;
            }
            i += 1;
        }
        self.t.put(seg, len, open.kind);
        self.at = len;
        false
    }

    /// Where the escape that begins at the backslash at `i` ends.
    fn escape_end(&self, i: usize) -> usize {
        escape_end(self.s, i)
    }

    /// Whether the program puts something into the string at `i`.
    fn interpolates(&self, interp: Interp, i: usize) -> bool {
        let next = self.b.get(i + 1).copied();
        match interp {
            Interp::Brace => self.b[i] == b'{',
            Interp::Dollar => self.b[i] == b'$' && next == Some(b'{'),
            Interp::DollarName => self.b[i] == b'$' && (next == Some(b'{') || next.is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')),
            Interp::Hash => self.b[i] == b'#' && next == Some(b'{'),
            Interp::Shell => self.b[i] == b'$',
            Interp::Paren | Interp::None => false,
        }
    }

    /// Reads what is put into a string at `i` (the string before it is already put): the program's words in their own colours.
    /// Gives where the string goes on.
    fn interpolate(&mut self, interp: Interp, i: usize) -> usize {
        let len = self.b.len();
        match interp {
            Interp::Shell if self.b.get(i + 1) == Some(&b'(') && self.b.get(i + 2) != Some(&b'(') && self.matching(i + 2, b'(', b')').is_some() => {
                // `$(date)` inside a string is a command, in its own colours.
                let close = self.matching(i + 2, b'(', b')').unwrap_or(len);
                self.t.put(i, i + 2, Kind::Variable);
                self.inside(i + 2, close);
                self.t.put(close, close + 1, Kind::Variable);
                close + 1
            }
            Interp::Shell => {
                let end = self.dollar(i);
                self.t.put(i, end, Kind::Variable);
                end
            }
            Interp::DollarName if self.b.get(i + 1) != Some(&b'{') => {
                let mut end = i + 1;
                while end < len && (self.b[end].is_ascii_alphanumeric() || self.b[end] == b'_') {
                    end += 1;
                }
                self.t.put(i, end, Kind::Variable);
                end
            }
            Interp::Paren => match self.matching(i + 2, b'(', b')') {
                Some(close) => {
                    self.t.put(i, i + 2, Kind::Punct);
                    self.inside(i + 2, close);
                    self.t.put(close, close + 1, Kind::Punct);
                    close + 1
                }
                None => {
                    self.t.put(i, i + 2, Kind::Escape);
                    i + 2
                }
            },
            Interp::Brace | Interp::Dollar | Interp::DollarName | Interp::Hash => {
                let open_len = if interp == Interp::Brace { 1 } else { 2 };
                match self.matching(i + open_len, b'{', b'}') {
                    Some(close) => {
                        self.t.put(i, i + open_len, Kind::Punct);
                        self.inside(i + open_len, close);
                        self.t.put(close, close + 1, Kind::Punct);
                        close + 1
                    }
                    None => {
                        self.t.put(i, i + open_len, Kind::Punct);
                        i + open_len
                    }
                }
            }
            Interp::None => i + 1,
        }
    }

    /// The index of the bracket that closes the one before `from`, on this line, if it is within a thousand bytes (what is put into
    /// a string is short, and a line of openers that never close would else be read to its end by each of them).
    fn matching(&self, from: usize, open: u8, close: u8) -> Option<usize> {
        let mut depth = 1;
        for (offset, byte) in self.b.get(from..)?.iter().take(1000).enumerate() {
            if *byte == open {
                depth += 1;
            } else if *byte == close {
                depth -= 1;
                if depth == 0 {
                    return Some(from + offset);
                }
            }
        }
        None
    }

    /// Reads `from..to` of the line as code of the language, the way a string's inside is read: a lexer of its own that ends at `to`.
    fn inside(&mut self, from: usize, to: usize) {
        let s: &'a str = self.s;
        let mut lexer = Lexer {
            spec: self.spec,
            s: &s[..to],
            b: &s.as_bytes()[..to],
            at: from,
            t: &mut *self.t,
            next: State::Code,
            value: false,
            intro: Intro::No,
            cmd: true,
            first: false,
            heredoc: None,
            depth: self.depth + 1,
            parens: 0,
        };
        lexer.main();
    }

    /// A string of JSON that is a key (a colon follows it): all of it is a property, escapes and all.
    fn key(&mut self, at: usize) -> bool {
        let mut i = at + 1;
        while i < self.b.len() && self.b[i] != b'"' {
            i += if self.b[i] == b'\\' { 2 } else { 1 };
        }
        if i >= self.b.len() {
            return false;
        }
        let end = i + 1;
        let mut colon = end;
        while self.b.get(colon).is_some_and(|byte| matches!(byte, b' ' | b'\t')) {
            colon += 1;
        }
        if self.b.get(colon) != Some(&b':') {
            return false;
        }
        self.t.put(at, end, Kind::Property);
        self.at = end;
        self.value = true;
        true
    }

    /// A `'` of Rust: a character, a lifetime, or nothing that is known.
    fn tick(&mut self, at: usize) -> bool {
        let Some(rest) = self.s.get(at + 1..) else { return false };
        let mut chars = rest.chars();
        match chars.next() {
            Some('\\') => {
                let end = self.escape_end(at + 1);
                if self.b.get(end) == Some(&b'\'') {
                    self.t.put(at, at + 1, Kind::String);
                    self.t.put(at + 1, end, Kind::Escape);
                    self.t.put(end, end + 1, Kind::String);
                    self.at = end + 1;
                    self.value = true;
                    return true;
                }
                false
            }
            Some(first) if chars.next() == Some('\'') => {
                let end = at + 1 + first.len_utf8() + 1;
                self.t.put(at, end, Kind::String);
                self.at = end;
                self.value = true;
                true
            }
            Some(first) if is_ident_start(first) => {
                let mut end = at + 1;
                while end < self.b.len() && is_ident_char(self.char_at(end)) {
                    end += self.char_at(end).len_utf8();
                }
                self.t.put(at, end, Kind::Attribute);
                self.at = end;
                self.value = false;
                true
            }
            _ => false,
        }
    }

    /// A regular expression of JavaScript: from the slash to the slash that ends it and the letters after. None when there is no
    /// slash to end it on the line (then it was a division).
    fn regex(&mut self) -> bool {
        let at = self.at;
        let mut class = false;
        let mut i = at + 1;
        while i < self.b.len() {
            match self.b[i] {
                b'\\' => i += 1,
                b'[' => class = true,
                b']' => class = false,
                b'/' if !class => {
                    i += 1;
                    while i < self.b.len() && self.b[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    self.t.put(at, i, Kind::String);
                    self.at = i;
                    self.value = true;
                    return true;
                }
                _ => {}
            }
            i += 1;
        }
        false
    }

    // ---- what stands before something: attributes, variables, heredocs -------------------------------

    /// `#[derive(Debug)]` and `#![allow(..)]` of Rust: to the bracket that closes it, or the line's end.
    fn attribute(&mut self) -> bool {
        let at = self.at;
        let open = if self.starts("#![") {
            at + 2
        } else if self.starts("#[") {
            at + 1
        } else {
            return false;
        };
        let (mut depth, mut i) = (0i32, open);
        while i < self.b.len() {
            match self.b[i] {
                b'[' => depth += 1,
                b']' => {
                    depth -= 1;
                    if depth == 0 {
                        i += 1;
                        break;
                    }
                }
                b'"' => {
                    i += 1;
                    while i < self.b.len() && self.b[i] != b'"' {
                        i += if self.b[i] == b'\\' { 2 } else { 1 };
                    }
                }
                _ => {}
            }
            i += 1;
        }
        let end = i.min(self.b.len());
        self.t.put(at, end, Kind::Attribute);
        self.at = end;
        self.value = false;
        true
    }

    /// `#include <stdio.h>`, `#define X`: the directive, and the header's name if it is in angle brackets.
    fn directive(&mut self) -> bool {
        let at = self.at;
        let mut i = at + 1;
        while self.b.get(i).is_some_and(|byte| matches!(byte, b' ' | b'\t')) {
            i += 1;
        }
        let start = i;
        while self.b.get(i).is_some_and(u8::is_ascii_alphabetic) {
            i += 1;
        }
        if i == start {
            return false;
        }
        let word = &self.s[start..i];
        self.t.put(at, i, Kind::Attribute);
        self.at = i;
        if matches!(word, "include" | "import") {
            let mut j = i;
            while self.b.get(j).is_some_and(|byte| matches!(byte, b' ' | b'\t')) {
                j += 1;
            }
            if self.b.get(j) == Some(&b'<')
                && let Some(close) = self.b[j..].iter().position(|byte| *byte == b'>')
            {
                self.t.put(j, j + close + 1, Kind::String);
                self.at = j + close + 1;
            }
        }
        true
    }

    /// The signs that stand before a name and make it what it is: `$x` of a shell, `@x` of Ruby and of the languages that have
    /// attributes, a Ruby symbol, `<<EOF`.
    fn sigil(&mut self, c: u8) -> bool {
        let at = self.at;
        let next = self.b.get(at + 1).copied();
        let name_next = next.is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_');
        if c == b'$' && self.flag(DOLLAR) {
            let end = self.dollar(at);
            self.t.put(at, end, Kind::Variable);
            self.at = end;
            self.value = true;
            // `$(date)`: what follows the parenthesis is a command.
            self.cmd = end == at + 2 && next == Some(b'(');
            if next == Some(b'(') {
                self.parens += if end == at + 3 { 2 } else { 1 };
            }
            return true;
        }
        // `-Path` of PowerShell is a parameter and `-eq` an operator; a dash after a name is a minus.
        if c == b'-' && self.flag(F_PS) && next.is_some_and(|byte| byte.is_ascii_alphabetic()) && self.ps_dash_begins_a_word(at) {
            let mut end = at + 1;
            while end < self.b.len() && (self.b[end].is_ascii_alphanumeric() || self.b[end] == b'_') {
                end += 1;
            }
            self.t.put(at, end, if has(PS_OPERATORS, &self.s[at + 1..end], true) { Kind::Operator } else { Kind::Property });
            self.at = end;
            self.value = false;
            return true;
        }
        if c == b'%'
            && self.flag(F_R)
            && let Some(end) = self.percent_operator(at)
        {
            self.t.put(at, end, Kind::Operator);
            self.at = end;
            self.value = false;
            return true;
        }
        if self.flag(F_PERL) && matches!(c, b'@' | b'%') {
            // `%` is also the remainder: with a name right after it and no name or bracket right before it, it is a hash.
            let after_value = at > 0 && (self.b[at - 1].is_ascii_alphanumeric() || matches!(self.b[at - 1], b'_' | b')' | b']' | b'}'));
            let bracketed = c == b'@' && matches!(next, Some(b'{' | b'$'));
            if (name_next || bracketed) && !(c == b'%' && after_value) {
                let mut end = at + 1;
                while !bracketed && end < self.b.len() && (self.b[end].is_ascii_alphanumeric() || self.b[end] == b'_') {
                    end += 1;
                }
                self.t.put(at, end, Kind::Variable);
                self.at = end;
                self.value = true;
                return true;
            }
        }
        if self.flag(F_RUBY) {
            let ruby_name = |lexer: &Self, from: usize| {
                let mut end = from;
                while end < lexer.b.len() && (lexer.b[end].is_ascii_alphanumeric() || lexer.b[end] == b'_') {
                    end += 1;
                }
                end
            };
            let variable = match (c, next) {
                (b'@', Some(b'@')) if self.b.get(at + 2).is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_') => Some(ruby_name(self, at + 2)),
                (b'@' | b'$', _) if name_next => Some(ruby_name(self, at + 1)),
                _ => None,
            };
            if let Some(end) = variable {
                self.t.put(at, end, Kind::Variable);
                self.at = end;
                self.value = true;
                return true;
            }
            let after_value = at > 0 && (self.b[at - 1].is_ascii_alphanumeric() || matches!(self.b[at - 1], b':' | b'_'));
            if c == b':' && name_next && !after_value {
                let end = ruby_name(self, at + 1);
                self.t.put(at, end, Kind::Constant);
                self.at = end;
                self.value = true;
                return true;
            }
        }
        if c == b'@' && self.flag(ANNOT) && name_next {
            let mut end = at + 1;
            while end < self.b.len() && (self.b[end].is_ascii_alphanumeric() || matches!(self.b[end], b'_' | b'.')) {
                end += 1;
            }
            self.t.put(at, end, Kind::Attribute);
            self.at = end;
            self.value = false;
            return true;
        }
        if c == b'<' && self.flag(HEREDOC) && self.heredoc_start() {
            return true;
        }
        false
    }

    /// Where the name of a PowerShell cmdlet that begins at `at` ends (`end` is where its first word ended): `Get-ChildItem` and `ConvertTo-Json` are one name, a capital before each dash and after it.
    /// None for a word that is no cmdlet's.
    fn cmdlet_end(&self, at: usize, end: usize) -> Option<usize> {
        if !self.b[at].is_ascii_uppercase() {
            return None;
        }
        let (mut stop, mut parts) = (end, 0);
        while self.b.get(stop) == Some(&b'-') && self.b.get(stop + 1).is_some_and(u8::is_ascii_uppercase) {
            stop += 1;
            while self.b.get(stop).is_some_and(u8::is_ascii_alphanumeric) {
                stop += 1;
            }
            parts += 1;
        }
        (parts > 0).then_some(stop)
    }

    /// Whether a dash of PowerShell at `at` begins a parameter or an operator (`-Path`, `-eq`): it is not right behind a name, a number or a closing bracket, where it is a minus.
    fn ps_dash_begins_a_word(&self, at: usize) -> bool {
        at == 0 || !(self.b[at - 1].is_ascii_alphanumeric() || matches!(self.b[at - 1], b'_' | b')' | b']' | b'}' | b'$' | b'-'))
    }

    /// R's `%in%`, `%%`, `%o%` and `%>%`: from the percent sign to the one that ends the operator on this line (no space in it, and not far).
    fn percent_operator(&self, at: usize) -> Option<usize> {
        let rest = self.b.get(at + 1..)?;
        let close = rest.iter().take(25).position(|byte| *byte == b'%')?;
        rest[..close].iter().all(|byte| !byte.is_ascii_whitespace()).then_some(at + close + 2)
    }

    /// `$name`, `${name}`, `$(`, `$1`, `$?`: where the variable of a shell ends. `$(` ends after the parenthesis, the command inside it
    /// is read as code.
    fn dollar(&self, at: usize) -> usize {
        let b = self.b;
        match b.get(at + 1) {
            Some(b'{') => b[at..].iter().position(|byte| *byte == b'}').map_or(b.len(), |end| at + end + 1),
            Some(b'(') => if b.get(at + 2) == Some(&b'(') { at + 3 } else { at + 2 },
            Some(byte) if byte.is_ascii_alphabetic() || *byte == b'_' => {
                let mut end = at + 1;
                while end < b.len() && (b[end].is_ascii_alphanumeric() || b[end] == b'_') {
                    end += 1;
                }
                end
            }
            Some(byte) if byte.is_ascii_digit() || b"?@#$!*-".contains(byte) => at + 2,
            _ => at + 1,
        }
    }

    // ---- heredocs --------------------------------------------------------------------------------

    /// `<<EOF`, `<<-EOF`, `<<~EOF`, `<<'EOF'`: the lines that follow are the heredoc's. Not `<<<`, nor a shift.
    fn heredoc_start(&mut self) -> bool {
        let at = self.at;
        if !self.starts("<<") || self.starts("<<<") || self.heredoc.is_some() {
            return false;
        }
        let mut i = at + 2;
        let indented = matches!(self.b.get(i), Some(b'-' | b'~'));
        if indented {
            i += 1;
        }
        if self.flag(SHELLISH) {
            while self.b.get(i) == Some(&b' ') {
                i += 1;
            }
        }
        let quote = self.b.get(i).copied().filter(|byte| matches!(byte, b'\'' | b'"'));
        let tag_start = i + usize::from(quote.is_some());
        let mut end = tag_start;
        while self.b.get(end).is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_') {
            end += 1;
        }
        if end == tag_start {
            return false;
        }
        let tag = &self.s[tag_start..end];
        if quote.is_none() && !indented && !self.b[tag_start].is_ascii_uppercase() {
            return false;
        }
        let mut stop = end;
        if let Some(q) = quote {
            if self.b.get(end) != Some(&q) {
                return false;
            }
            stop += 1;
        }
        self.t.put(at, tag_start - usize::from(quote.is_some()), Kind::Operator);
        self.t.put(tag_start - usize::from(quote.is_some()), stop, Kind::Constant);
        self.heredoc = Some(Heredoc { tag: tag.to_string(), indented, expand: quote.is_none() });
        self.at = stop;
        self.value = false;
        true
    }

    fn carry_heredoc(&mut self, heredoc: Heredoc) -> bool {
        let len = self.b.len();
        self.at = len;
        let probe = if heredoc.indented { self.s.trim_start() } else { self.s };
        if probe.trim_end() == heredoc.tag {
            self.t.put(0, len, Kind::Constant);
            return false;
        }
        if heredoc.expand {
            let interp = if self.flag(F_RUBY) { Interp::Hash } else { Interp::Shell };
            let open = Open { close: Close::Never, esc: false, interp, kind: Kind::String };
            self.string_body(open, 0);
        } else {
            self.t.put(0, len, Kind::String);
        }
        self.next = State::Heredoc(heredoc);
        false
    }

    // ---- numbers and words -----------------------------------------------------------------------

    fn number(&mut self) {
        let (at, b) = (self.at, self.b);
        let mut i = at;
        let hex = b[i] == b'0' && matches!(b.get(i + 1), Some(b'x' | b'X'));
        let radix = hex || (b[i] == b'0' && matches!(b.get(i + 1), Some(b'b' | b'B' | b'o' | b'O')));
        if radix {
            i += 2;
        }
        while let Some(&c) = b.get(i) {
            if c.is_ascii_alphanumeric() || c == b'_' {
                // The sign of an exponent belongs to the number.
                if !hex && matches!(c, b'e' | b'E') && matches!(b.get(i + 1), Some(b'+' | b'-')) && b.get(i + 2).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
                i += 1;
            } else if c == b'.' && !radix && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
                i += 1;
            } else {
                break;
            }
        }
        self.t.put(at, i, Kind::Number);
        self.at = i;
        self.value = true;
        self.intro = Intro::No;
    }

    fn word(&mut self) {
        let at = self.at;
        let mut end = at;
        while end < self.b.len() {
            let ch = self.char_at(end);
            if is_ident_char(ch) || (ch == '$' && self.flag(DOLLAR_IDENT)) || (ch == '.' && self.flag(F_R)) {
                end += ch.len_utf8();
            } else {
                break;
            }
        }
        if self.flag(F_PS)
            && let Some(stop) = self.cmdlet_end(at, end)
        {
            self.t.put(at, stop, Kind::Function);
            self.at = stop;
            self.value = true;
            self.intro = Intro::No;
            return;
        }
        let word = &self.s[at..end];
        if self.flag(MACROS) && self.b.get(end) == Some(&b'!') && matches!(self.b.get(end + 1), Some(b'(' | b'[' | b'{')) {
            self.t.put(at, end + 1, Kind::Function);
            self.at = end + 1;
            self.value = false;
            self.intro = Intro::No;
            return;
        }
        let kind = self.classify(word, end);
        self.t.put(at, end, kind);
        self.at = end;
        self.value = !matches!(word, "return" | "typeof" | "instanceof" | "in" | "of" | "new" | "delete" | "void" | "throw" | "case" | "do" | "else" | "yield" | "await");
    }

    fn classify(&mut self, word: &str, end: usize) -> Kind {
        let spec = self.spec;
        let fold = self.flag(FOLD);
        let intro = std::mem::replace(&mut self.intro, Intro::No);
        if has(spec.fn_intro, word, fold) {
            self.intro = Intro::Func;
            return Kind::Keyword;
        }
        if has(spec.type_intro, word, fold) {
            self.intro = Intro::Type;
            return Kind::Keyword;
        }
        if has(spec.control, word, fold) {
            return Kind::Control;
        }
        if has(spec.keywords, word, fold) {
            return Kind::Keyword;
        }
        if has(spec.constants, word, fold) {
            return Kind::Constant;
        }
        if has(spec.types, word, fold) {
            return Kind::Type;
        }
        match intro {
            Intro::Func => return Kind::Function,
            Intro::Type => return Kind::Type,
            Intro::No => {}
        }
        let caps = self.flag(CAPS);
        let call = self.call_after(end);
        if call && self.flag(CALL_FIRST) {
            return Kind::Function;
        }
        if caps && is_camel(word) {
            return Kind::Type;
        }
        if call {
            return Kind::Function;
        }
        if caps && is_screaming(word) {
            return Kind::Constant;
        }
        Kind::Plain
    }

    /// A word of a shell: what is between spaces and signs, so that `fix-the-if-case` is one word and no keyword is in it.
    fn shell_word(&mut self) {
        let at = self.at;
        let mut end = at;
        while end < self.b.len() && !is_shell_special(self.b[end]) && !self.b[end].is_ascii_whitespace() {
            end += 1;
        }
        if end == at {
            end = at + self.char_at(at).len_utf8();
        }
        let word = &self.s[at..end];
        let assignment = self.b.get(end) == Some(&b'=') && word.chars().next().is_some_and(is_ident_start) && word.chars().all(is_ident_char);
        let fold = false;
        if assignment {
            self.t.put(at, end, Kind::Variable);
        } else if at > 0 && self.b[at - 1] == b'=' {
            // What follows an equals sign (`A=b cmd`, `--flag=1`) is a value: the command, if there is one, comes after it.
            if word.bytes().all(|byte| byte.is_ascii_digit()) {
                self.t.put(at, end, Kind::Number);
            }
        } else if has(self.spec.control, word, fold) {
            self.t.put(at, end, Kind::Control);
            self.cmd = matches!(word, "if" | "then" | "else" | "elif" | "while" | "until" | "do");
        } else if has(self.spec.keywords, word, fold) {
            self.t.put(at, end, Kind::Keyword);
            self.cmd = false;
        } else if self.cmd && word.chars().next().is_some_and(|first| first.is_alphanumeric() || matches!(first, '_' | '.' | '/' | '~')) {
            // (A pattern of a `case` such as `*` is no command.)
            self.t.put(at, end, Kind::Function);
            self.cmd = false;
        } else if is_shell_flag(word) {
            // A flag (`--release`, `-j`) is told from the command and from the values after it, as a key is told from its value (b3794).
            self.t.put(at, end, Kind::Property);
        } else if word.bytes().all(|byte| byte.is_ascii_digit()) {
            self.t.put(at, end, Kind::Number);
        }
        self.at = end;
        self.value = true;
    }

    /// The signs: brackets, operators (a run of them is one), and what is not known, which is plain.
    fn symbol(&mut self, ch: char) {
        let (at, len) = (self.at, self.b.len());
        let c = self.b[at];
        let (kind, mut end) = match c {
            b'(' | b')' | b'[' | b']' | b'{' | b'}' | b',' | b';' | b'.' | b'`' | b'@' => (Kind::Punct, at + 1),
            b'\\' if self.flag(SHELLISH) => {
                let end = (at + 1 + self.char_at(at + 1).len_utf8()).min(len);
                (if end > at + 1 { Kind::Escape } else { Kind::Punct }, end.max(at + 1))
            }
            _ if is_op_byte(c) => (Kind::Operator, at + 1),
            _ => (Kind::Plain, at + ch.len_utf8()),
        };
        if kind == Kind::Operator {
            while end < len && is_op_byte(self.b[end]) && !self.comment_at(end) {
                end += 1;
            }
        }
        self.t.put(at, end, kind);
        self.at = end;
        self.value = matches!(c, b')' | b']' | b'}');
        self.intro = Intro::No;
        if self.flag(SHELLISH) && c == b'(' {
            self.parens += 1;
        } else if self.flag(SHELLISH) && c == b')' {
            if self.parens == 0 {
                self.cmd = true;
            } else {
                self.parens -= 1;
            }
        }
        if self.flag(SHELLISH) && matches!(c, b'|' | b'&' | b';' | b'(' | b'{' | b'`') {
            self.cmd = true;
        } else if self.flag(SHELLISH) && c == b'[' {
            // `[ -f x ]` is a command already, and what follows it is not one.
            self.cmd = false;
        }
    }
}
