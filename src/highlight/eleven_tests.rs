//! The eleven languages that came after the first twenty-three (b4280): PowerShell, Protocol Buffers, Scala, Groovy, Gradle, CMake, INI, `.properties`, R, Perl and LaTeX. Tables of
//! what a short sample of each is read as (a keyword, a string, a comment, a number, whatever the language has), the names that a fence calls them by, and the hostile
//! input: a string that is never closed and a comment that never ends stop where their language says (the line, or the block) and the time stays linear in 100,000 characters.

use super::tests::{assert_tiles, golden, show};
use super::*;
use std::time::{Duration, Instant};

/// The eleven, with the word that a fence names each by.
const ELEVEN: [(&str, Lang); 11] = [
    ("powershell", Lang::PowerShell),
    ("protobuf", Lang::Protobuf),
    ("scala", Lang::Scala),
    ("groovy", Lang::Groovy),
    ("gradle", Lang::Gradle),
    ("cmake", Lang::CMake),
    ("ini", Lang::Ini),
    ("properties", Lang::Properties),
    ("r", Lang::R),
    ("perl", Lang::Perl),
    ("latex", Lang::Latex),
];

#[test]
fn the_names_that_people_write_in_a_fence_are_the_eleven_languages_and_the_others_stay_plain() {
    let known = [
        ("ps1", Lang::PowerShell),
        ("powershell", Lang::PowerShell),
        ("PowerShell", Lang::PowerShell),
        ("pwsh", Lang::PowerShell),
        ("proto", Lang::Protobuf),
        ("protobuf", Lang::Protobuf),
        ("scala", Lang::Scala),
        ("groovy", Lang::Groovy),
        ("gradle", Lang::Gradle),
        ("cmake", Lang::CMake),
        ("ini", Lang::Ini),
        ("properties", Lang::Properties),
        ("r", Lang::R),
        ("R", Lang::R),
        ("perl", Lang::Perl),
        ("pl", Lang::Perl),
        ("latex", Lang::Latex),
        ("tex", Lang::Latex),
        ("{.powershell}", Lang::PowerShell),
        ("scala title=\"Main.scala\"", Lang::Scala),
        ("perl,ignore", Lang::Perl),
    ];
    for (word, lang) in known {
        assert_eq!(Lang::from_fence(word), Some(lang), "{word:?}");
    }
    for (word, lang) in ELEVEN {
        assert_eq!(Lang::from_fence(word), Some(lang), "{word:?}");
    }
    // A name that is only like one of them is none, and neither is what each one is not (`Gradle` is not Groovy's name, nor `R` the name of every word that begins with it).
    for unknown in ["ra", "rscript2", "perlish", "powershell5", "protocol", "scalar", "texinfo", "inifile", "props", "cmakelists"] {
        assert_eq!(Lang::from_fence(unknown), None, "{unknown:?}");
    }
    assert_ne!(Lang::from_fence("gradle"), Lang::from_fence("groovy"), "a build script has the words of the build");
}

#[test]
fn powershell_golden() {
    golden(Lang::PowerShell, &[
        ("function Get-Thing { param([string]$Name, $N = 42) }", "function/Keyword Get-Thing/Function param/Keyword string/Type $Name/Variable $N/Variable 42/Number"),
        ("Write-Host \"Hello $Name\" -ForegroundColor Green # note", "Write-Host/Function \"Hello /String $Name/Variable \"/String -ForegroundColor/Property # note/Comment"),
        ("if ($x -eq 1) { $y = $true } elseif ($z -match 'a') { }", "if/Control $x/Variable 1/Number $y/Variable $true/Variable elseif/Control $z/Variable 'a'/String"),
        ("<# help\n more #> Get-Item", "<# help/Comment  more #>/Comment Get-Item/Function"),
        ("Function Foo { If ($a) { foreach ($i in 1..3) { } } }", "Function/Keyword Foo/Function If/Control $a/Variable foreach/Control $i/Variable in/Keyword 1/Number 3/Number"),
        ("Get-ChildItem -Path . -Recurse | ForEach-Object { $_.Name }", "Get-ChildItem/Function -Path/Property -Recurse/Property ForEach-Object/Function $_/Variable"),
        ("$a = $b-1; $c = 5 -gt 2", "$a/Variable $b/Variable 1/Number $c/Variable 5/Number 2/Number"),
        ("'it''s' + \"C:\\Temp\\\" # x", "'it''s'/String \"C:\\Temp\\\"/String # x/Comment"),
    ]);
}

#[test]
fn protobuf_golden() {
    golden(Lang::Protobuf, &[
        (
            "syntax = \"proto3\";\nmessage User {\n  string name = 1; // who\n  repeated int32 ids = 2;\n}\nservice S { rpc Get(Req) returns (Res); }\nenum Kind { UNKNOWN = 0; }",
            "syntax/Keyword \"proto3\"/String message/Keyword User/Type string/Type 1/Number // who/Comment repeated/Keyword int32/Type 2/Number service/Keyword S/Type rpc/Keyword Get/Function Req/Type returns/Keyword Res/Type enum/Keyword Kind/Type UNKNOWN/Constant 0/Number",
        ),
        ("/** doc */ import \"a.proto\"; /* c */ option java_package = \"x\"; bool b = true;", "/** doc *//DocComment import/Keyword \"a.proto\"/String /* c *//Comment option/Keyword \"x\"/String bool/Type true/Constant"),
        ("map<string, Foo> m = 3 [deprecated = true];", "map/Keyword string/Type Foo/Type 3/Number true/Constant"),
    ]);
}

#[test]
fn scala_golden() {
    golden(Lang::Scala, &[
        (
            "object Main extends App {\n  val xs: List[Int] = List(1, 2) // c\n  def f(n: Int): String = s\"n=$n\"\n}",
            "object/Keyword Main/Type extends/Keyword App/Type val/Keyword List/Type Int/Type List/Type 1/Number 2/Number // c/Comment def/Keyword f/Function Int/Type String/Type \"n=/String $n/Variable \"/String",
        ),
        ("/* a /* b */ c */ val x = 1", "/* a /* b */ c *//Comment val/Keyword 1/Number"),
        ("val s = \"\"\"a\nb\"\"\"", "val/Keyword \"\"\"a/String b\"\"\"/String"),
        ("sealed trait T; case class A(x: Int) extends T; @tailrec def g = true", "sealed/Keyword trait/Keyword T/Type case/Control class/Keyword A/Type Int/Type extends/Keyword T/Type @tailrec/Attribute def/Keyword g/Function true/Constant"),
    ]);
}

#[test]
fn groovy_golden() {
    golden(Lang::Groovy, &[
        (
            "def x = \"hi ${name}\" // c\nclass A { String s = 'a'; static void main(String[] args) { println(1) } }",
            "def/Keyword \"hi /String \"/String // c/Comment class/Keyword A/Type String/Type 'a'/String static/Keyword void/Type main/Function String/Type println/Function 1/Number",
        ),
        ("/* one */ @Grab('x:y:1') import groovy.json.JsonSlurper; def n = 0x1F", "/* one *//Comment @Grab/Attribute 'x:y:1'/String import/Keyword JsonSlurper/Type def/Keyword 0x1F/Number"),
    ]);
}

#[test]
fn gradle_golden() {
    golden(Lang::Gradle, &[
        (
            "plugins { id 'java' }\ndependencies {\n  implementation \"org.x:lib:1.0\"\n  testImplementation('junit:junit:4.13')\n}",
            "plugins/Keyword id/Keyword 'java'/String dependencies/Keyword implementation/Keyword \"org.x:lib:1.0\"/String testImplementation/Keyword 'junit:junit:4.13'/String",
        ),
        ("// the build\ntask hello(type: Copy) { doLast { println 'hi' } }", "// the build/Comment task/Keyword hello/Function Copy/Type 'hi'/String"),
    ]);
}

#[test]
fn cmake_golden() {
    golden(Lang::CMake, &[
        (
            "cmake_minimum_required(VERSION 3.20)\nproject(App LANGUAGES CXX)\nif(WIN32)\n  set(SRC \"a.cpp\") # sources\nendif()\nadd_executable(app ${SRC})",
            "cmake_minimum_required/Function VERSION/Keyword 3.20/Number project/Function LANGUAGES/Keyword if/Control set/Function \"a.cpp\"/String # sources/Comment endif/Control add_executable/Function ${SRC}/Variable",
        ),
        ("IF(NOT ON) message(\"in ${DIR}/x\") ENDIF() # end", "IF/Control NOT/Keyword ON/Constant message/Function \"in /String ${DIR}/Variable /x\"/String ENDIF/Control # end/Comment"),
        ("target_link_libraries(app PRIVATE fmt::fmt a#b)", "target_link_libraries/Function PRIVATE/Keyword"),
    ]);
}

#[test]
fn r_golden() {
    golden(Lang::R, &[
        (
            "f <- function(x, n = 10L) {\n  if (x %in% c(1, 2)) TRUE else NA # c\n  s <- \"a\\n\"\n  read.csv('d.csv')\n}",
            "function/Keyword 10L/Number if/Control c/Function 1/Number 2/Number TRUE/Constant else/Control NA/Constant # c/Comment \"a/String \\n/Escape \"/String read.csv/Function 'd.csv'/String",
        ),
        ("x |> head(3) %>% is.na() ; y <- 1e-3 + .5 + 0x1F", "head/Function 3/Number is.na/Function 1e-3/Number .5/Number 0x1F/Number"),
        ("library(dplyr); df$col[1] <- NULL; for (i in 1:10) next", "library/Keyword 1/Number NULL/Constant for/Control in/Control 1/Number 10/Number next/Control"),
    ]);
}

#[test]
fn perl_golden() {
    golden(Lang::Perl, &[
        (
            "use strict;\nmy $x = \"a $name\\n\"; # c\nsub run { my @l = (1, 2); return scalar(@l) if $x; }\nprint \"ok\\n\" unless 0;\n=pod\ndoc\n=cut\nmy %h = (a => 1);",
            "use/Keyword my/Keyword $x/Variable \"a /String $name/Variable \\n/Escape \"/String # c/Comment sub/Keyword run/Function my/Keyword @l/Variable 1/Number 2/Number return/Control scalar/Keyword @l/Variable if/Control $x/Variable print/Keyword \"ok/String \\n/Escape \"/String unless/Control 0/Number =pod/Comment doc/Comment =cut/Comment my/Keyword %h/Variable 1/Number",
        ),
        ("print <<\"EOT\";\nhello $user\nEOT\nprint 1;", "print/Keyword \"EOT\"/Constant hello $user/String EOT/Constant print/Keyword 1/Number"),
        ("my $r = $a % $b; my $s = $a%2; printf('%d', $#list);", "my/Keyword $r/Variable $a/Variable $b/Variable my/Keyword $s/Variable $a/Variable 2/Number printf/Keyword '%d'/String $#/Variable"),
        ("package Foo::Bar; our @ISA = ('Base'); die \"x\" if $ENV{DEBUG};", "package/Keyword Foo/Type Bar/Type our/Keyword @ISA/Variable 'Base'/String die/Keyword \"x\"/String if/Control $ENV/Variable DEBUG/Constant"),
    ]);
}

#[test]
fn latex_golden() {
    golden(Lang::Latex, &[
        (
            "\\documentclass{article}\n% a comment\n\\begin{document}\nText $x^2 + \\alpha$ and \\textbf{bold} \\\\\n100\\% done\n\\end{document}",
            "\\documentclass/Keyword % a comment/Comment \\begin/Keyword document/Type $x^2 + /Constant \\alpha/Keyword $/Constant \\textbf/Keyword \\\\/Escape \\%/Escape \\end/Keyword document/Type",
        ),
        ("\\section*{Intro} \\[ a = b \\] and $$ c $$ \\(d\\) \\& e", "\\section*/Keyword \\[ a = b \\]/Constant $$ c $$/Constant \\(d\\)/Constant \\&/Escape"),
        ("\\newcommand{\\R}{\\mathbb{R}} % 50\\% of it", "\\newcommand/Keyword \\R/Keyword \\mathbb/Keyword % 50\\% of it/Comment"),
    ]);
}

#[test]
fn ini_golden() {
    golden(Lang::Ini, &[
        (
            "; comment\n[core]\nname = Cursio\nretries=3\nenabled: true\npath = \"C:\\x\"\nurl = ${base}/x",
            "; comment/Comment [core]/Tag name/Property retries/Property 3/Number enabled/Property true/Constant path/Property \"C:\\x\"/String url/Property ${base}/Variable",
        ),
        ("# also a comment\n  [ spaced ]  \nratio = 0.75\nmsg = %(name)s is %(age)s\nflag\n= orphan", "# also a comment/Comment [ spaced ]/Tag ratio/Property 0.75/Number msg/Property %(name)s/Variable %(age)s/Variable flag/Property"),
    ]);
}

#[test]
fn properties_golden() {
    golden(Lang::Properties, &[
        (
            "# c\n! c2\nspring.datasource.url=jdbc:x\nkey\\ with\\ space = v\\u00e9\nport: 8080\nfeature = true\nurl=${base}/x",
            "# c/Comment ! c2/Comment spring.datasource.url/Property key\\ with\\ space/Property \\u00e9/Escape port/Property 8080/Number feature/Property true/Constant url/Property ${base}/Variable",
        ),
        ("; not a comment here\nname value with spaces\nend=\\", ";/Property name/Property end/Property \\/Escape"),
    ]);
}

// ---- what never ends -------------------------------------------------------------------------------

#[test]
fn a_string_that_is_not_closed_ends_with_its_line_where_the_language_says_so_and_the_next_line_is_read_as_code() {
    let cases = [
        (Lang::Protobuf, "message X { string s = \"never", "message Y {}", "message/Keyword Y/Type"),
        (Lang::Scala, "val s = \"never", "def f = 1", "def/Keyword f/Function 1/Number"),
        (Lang::Groovy, "def s = 'never", "def f = 1", "def/Keyword 1/Number"),
        (Lang::Gradle, "id 'never", "dependencies { }", "dependencies/Keyword"),
        (Lang::Ini, "key = \"never", "[next]", "[next]/Tag"),
        (Lang::Properties, "key = \\u12 \\", "other = 5", "other/Property 5/Number"),
        (Lang::Latex, "$ math that is never closed", "plain text", ""),
    ];
    for (lang, open, next, want_last) in cases {
        let text = format!("{open}\n{next}");
        let spans = spans(lang, &text);
        assert_tiles(&spans, &text, &format!("{lang:?}"));
        let shown = show(lang, &text);
        let last = show(lang, next);
        assert_eq!(last, want_last, "{lang:?}: the line read alone");
        assert!(shown.ends_with(want_last), "{lang:?}: the line after an unclosed string is read as it is read alone: {shown:?}");
        // And no span that is a string or a math goes over the end of the first line.
        let first_end = open.len();
        assert!(
            spans.iter().filter(|span| matches!(span.kind, Kind::String | Kind::Constant) && span.range.start < first_end).all(|span| span.range.end <= first_end),
            "{lang:?}: {spans:?}"
        );
    }
}

#[test]
fn a_string_that_goes_over_lines_is_closed_by_the_end_of_the_block_and_goes_no_further() {
    // PowerShell, CMake, R and Perl let a string run over lines: one that is never closed is a string to the end of its block, and a block is a text.
    let cases = [
        (Lang::PowerShell, "Write-Host \"never closed", "still inside $x", "back"),
        (Lang::CMake, "message(\"never closed", "still inside ${X}", "back"),
        (Lang::R, "x <- 'never closed", "still inside", "back"),
        (Lang::Perl, "print \"never closed", "still inside $x", "back"),
    ];
    for (lang, open, middle, last) in cases {
        let text = format!("{open}\n{middle}\n{last}");
        let spans = spans(lang, &text);
        assert_tiles(&spans, &text, &format!("{lang:?}"));
        let shown = show(lang, &text);
        assert!(shown.contains("back/String"), "{lang:?}: the last line is inside the string: {shown:?}");
        assert!(spans.last().is_some_and(|span| span.range.end == text.len()), "{lang:?}: {spans:?}");
        // The same text with the quote closed on the second line reads the last line as code again.
        let closed = format!("{open}\n{middle}{quote}\n{last}", quote = if open.contains('"') { "\"" } else { "'" });
        let shown = show(lang, &closed);
        assert!(!shown.contains("back/String"), "{lang:?}: {shown:?}");
    }
}

#[test]
fn a_comment_that_never_ends_is_a_comment_to_the_end_of_the_block_and_no_further() {
    let cases = [
        (Lang::Protobuf, "/* never closed"),
        (Lang::Scala, "/* never /* nested"),
        (Lang::Groovy, "/** never closed"),
        (Lang::Gradle, "/* never closed"),
        (Lang::PowerShell, "<# never closed"),
        (Lang::Perl, "=pod"),
    ];
    for (lang, open) in cases {
        let text = format!("{open}\nsecond line\nthird line");
        let spans = spans(lang, &text);
        assert_tiles(&spans, &text, &format!("{lang:?}"));
        let words: Vec<&Span> = spans.iter().filter(|span| span.kind != Kind::Plain).collect();
        assert_eq!(words.len(), 3, "{lang:?}: one comment span for each line: {spans:?}");
        assert!(words.iter().all(|span| matches!(span.kind, Kind::Comment | Kind::DocComment)), "{lang:?}: {spans:?}");
        assert_eq!(words.last().map(|span| span.range.end), Some(text.len()), "{lang:?}");
        // A comment that is closed gives the lines after it back.
        let closed_text = match lang {
            Lang::PowerShell => format!("{open}\nsecond line #>\nGet-Item"),
            Lang::Perl => format!("{open}\nsecond line\n=cut\nmy $x;"),
            // A comment of Scala nests, so the one that opened twice is closed twice.
            Lang::Scala => format!("{open}\nsecond line */ */\nfoo(1)"),
            _ => format!("{open}\nsecond line */\nfoo(1)"),
        };
        let shown = show(lang, &closed_text);
        assert!(!shown.ends_with("Comment"), "{lang:?}: the line after the comment is code again: {shown:?}");
    }
}

#[test]
fn a_hostile_line_in_each_of_the_eleven_is_tiled_whole_and_cut_nowhere_in_a_letter() {
    let hostile = [
        "\"\"\"\\\\\"", "'''", "<# \"", "#>", "=pod", "=cut", "$$", "\\begin{", "\\(", "[[", "%(", "%%", "@{", "%{", "-Name-", "Get-", "A-B-C-", "\u{e9}\u{301}", "\u{1f600}", "\u{0}", "\r",
        "${", "$(", "\\u12", "\\", "/*", "*/", "//", "--", "<<EOT", "EOT",
    ];
    for (_, lang) in ELEVEN {
        for piece in hostile {
            for text in [piece.to_string(), format!("a {piece} b"), format!("{piece}\n{piece}"), piece.repeat(50)] {
                assert_tiles(&spans(lang, &text), &text, &format!("{lang:?} {piece:?}"));
            }
        }
    }
}

#[test]
fn a_hundred_thousand_characters_of_what_each_of_the_eleven_has_a_rule_that_looks_ahead_for_are_read_in_a_blink() {
    let patterns = ["\"", "'", "/*", "<#", "=pod\n", "\\begin{", "$$", "${", "%a%", "@x", "Get-", "-Name ", "\\", "<<EOT\n"];
    let slow = Duration::from_secs(2);
    for (_, lang) in ELEVEN {
        for pattern in patterns {
            // The characters are cut into lines of every length that a lexer is handed (a line over `MAX_LINE` is plain), one line to a pattern's repeat and many to the block.
            for width in [24, MAX_LINE - 1] {
                let mut text = String::new();
                while text.len() < 100_000 {
                    let mut line = String::new();
                    while line.len() < width {
                        line.push_str(pattern);
                    }
                    text.push_str(&line);
                    text.push('\n');
                }
                let began = Instant::now();
                let found = spans(lang, &text);
                let took = began.elapsed();
                assert!(took < crate::testkit::slack_for(slow), "{lang:?} took {took:?} for {} characters of {pattern:?} in lines of {width}", text.len());
                if text.len() <= MAX_BYTES && text.bytes().filter(|byte| *byte == b'\n').count() < MAX_LINES {
                    assert_tiles(&found, &text, &format!("{lang:?} {pattern:?} {width}"));
                }
            }
        }
    }
}
