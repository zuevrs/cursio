//! The Pascal Script of the installer (`[Code]` of `release/windows/cursio.iss`), read and run in memory. Inno Setup's compiler is on no computer that runs these tests, so the model of the setup
//! (`setup_model`) runs the text of the script itself and not a copy of it that a person wrote beside it: this file reads and runs the part of the language that the script uses, and nothing else.
//! A word that the script uses and that this file does not know stops the reading and is said by its name, so a script that grows a function that the model lacks is never run wrong: the model is
//! taught the function. What Inno's own functions do to the PC (a file, a value of the registry, a box on the screen) is asked of `World`; the language is here. The part that reads where an entry of the
//! Start menu leads is `try ... except ... end` and the one object that the script opens, `CreateOleObject('WScript.Shell')`, with its `CreateShortcut(file)` and the `TargetPath` and `Arguments` of what that gives: a
//! failure that the PC raises (a file that is no shortcut) is taken by an `except`, and a fault of the script itself (a name it does not have) never is.
//!
//! Held to what the engine does and this file cannot check: `and` and `or` stop at the part that settles them (the script has `(Length(Result) > 3) and (Result[Length(Result)] = '\')`), a string is
//! counted from 1, and a letter that is not there is a failure (`Out of string range`) and never an empty word.

use std::collections::{HashMap, HashSet};

/// A value of the script: Pascal's `String` (a letter is a string of one), `Integer` and `Boolean`, and Inno's `TArrayOfString`.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Val {
    Text(String),
    Number(i64),
    Flag(bool),
    List(Vec<String>),
    /// The object that `CreateOleObject('WScript.Shell')` gives, which opens shortcuts.
    Shell,
    /// A shortcut that `CreateShortcut(file)` of that object opened: where it leads is asked of the PC when `TargetPath` is read.
    Link(String),
    /// What `FindFirst` gives a `TFindRec`: the names that `FindNext` still has to give, and the name that the search stands at (`.Name`).
    Found(Vec<String>, String),
}

/// What Inno Setup's functions do to the PC; the PC of the model answers (`setup_model::Session`).
pub(super) trait World {
    /// `ExpandConstant`: the constants of Inno Setup (`{app}`) written out; an error for one that the model does not know.
    fn expand(&self, text: &str) -> Result<String, String>;
    /// `LoadStringsFromFile`: the lines of a file, none where it cannot be read.
    fn lines_of(&self, file: &str) -> Option<Vec<String>>;
    /// LoadStringFromFile preserves line endings and trailing bytes.
    fn contents(&self, file: &str) -> Option<String>;
    /// `SaveStringToFile`: whether the file was written.
    fn save(&mut self, file: &str, text: &str, append: bool) -> bool;
    /// `RegQueryStringValue`: the text of a value of the registry, none where there is no such value.
    fn read_value(&self, root: &str, key: &str, name: &str) -> Option<String>;
    /// `RegWriteExpandStringValue`.
    fn write_expandable(&mut self, root: &str, key: &str, name: &str, text: &str);
    /// `RegDeleteValue`: whether there was a value to delete.
    fn delete_value(&mut self, root: &str, key: &str, name: &str) -> bool;
    /// `FileSearch`: the path of the first folder of the list (separated by `;`) that holds the file, or nothing.
    fn search(&self, file: &str, folders: &str) -> String;
    /// `GetEnv`.
    fn variable(&self, name: &str) -> String;
    /// `WizardIsTaskSelected`.
    fn task_is_on(&self, name: &str) -> bool;
    /// `SuppressibleMsgBox`: the box says this, and is answered with OK.
    fn box_says(&mut self, text: &str);
    /// `DelTree`: whether all that was asked for is gone.
    fn delete_tree(&mut self, folder: &str, files: bool, subfolders: bool, itself: bool) -> bool;
    /// `FileExists`.
    fn file_exists(&self, file: &str) -> bool;
    /// `DirExists`.
    fn folder_exists(&self, folder: &str) -> bool;
    /// `FindFirst` and `FindNext`: the names of what is directly in a folder, files and folders, in no order that the script may count on.
    fn names_in(&self, folder: &str) -> Vec<String>;
    /// `RegDeleteKeyIfEmpty`: whether the key is gone now. A key that holds a value or another key is not deleted, and one that is not there is not either, and that says false.
    fn delete_key_if_empty(&mut self, root: &str, key: &str) -> bool;
    /// `DeleteFile`: whether the file is gone now. A file that is not there and a file that a program holds are not deleted, and that says false.
    fn delete_file(&mut self, file: &str) -> bool;
    /// `Log`: a line for the log of the setup or of the uninstaller (what `/LOG` writes).
    fn log(&mut self, text: &str);
    /// `CreateShortcut(file).TargetPath` of `WScript.Shell`: where the shortcut leads, as it was written into it, and nothing where it leads nowhere. What Windows cannot open as a shortcut raises an error,
    /// which is the `Err`.
    fn shortcut_target(&self, file: &str) -> Result<String, String>;
    /// `CreateShortcut(file).Arguments` of `WScript.Shell`: the words after the program, as they were written into the shortcut, and nothing where it has none. What Windows cannot open as a shortcut
    /// raises an error, which is the `Err`.
    fn shortcut_arguments(&self, file: &str) -> Result<String, String>;
}

/// The words that Inno Setup gives a script as constants, with the values that the model gives them (`CurStep = ssInstall` compares two of them, and a step of the uninstaller is never one of the setup).
pub(super) fn constant(name: &str) -> Option<Val> {
    Some(match name {
        "true" => Val::Flag(true),
        "false" => Val::Flag(false),
        "hkey_current_user" => Val::Text("HKCU".to_string()),
        "hkey_local_machine" => Val::Text("HKLM".to_string()),
        "ssinstall" => Val::Number(10),
        "sspostinstall" => Val::Number(11),
        "ssdone" => Val::Number(12),
        "usuninstall" => Val::Number(21),
        "uspostuninstall" => Val::Number(22),
        "usdone" => Val::Number(23),
        "mbinformation" => Val::Number(1),
        "mberror" => Val::Number(2),
        "mb_ok" => Val::Number(0),
        "idok" => Val::Number(1),
        _ => return None,
    })
}

/// The functions of Inno Setup that the model knows, with the number of values each is given.
const BUILTINS: &[(&str, usize)] = &[
    ("length", 1),
    ("copy", 3),
    ("pos", 2),
    ("delete", 3),
    ("trim", 1),
    ("comparetext", 2),
    ("getarraylength", 1),
    ("expandconstant", 1),
    ("loadstringfromfile", 2),
    ("loadstringsfromfile", 2),
    ("savestringtofile", 3),
    ("writepointer", 2),
    ("regquerystringvalue", 4),
    ("regwriteexpandstringvalue", 4),
    ("regdeletevalue", 3),
    ("regdeletekeyifempty", 2),
    ("filesearch", 2),
    ("getenv", 1),
    ("wizardistaskselected", 1),
    ("suppressiblemsgbox", 4),
    ("deltree", 4),
    ("fileexists", 1),
    ("direxists", 1),
    ("findfirst", 2),
    ("findnext", 1),
    ("findclose", 1),
    ("deletefile", 1),
    ("log", 1),
    ("createoleobject", 1),
];

/// The members of the objects that the script opens (`WScript.Shell`, the shortcut it gives and the record of a search of a folder), which are the ones that the model reads.
const MEMBERS: &[&str] = &["createshortcut", "targetpath", "arguments", "name"];

/// What the words of an error begin with where it is one that the PC raised (what a call of Inno Setup raises, and an `except` takes): an error of the script itself does not begin with it.
const RAISED: &str = "an error of the PC: ";

fn raised(why: &str) -> String {
    format!("{RAISED}{why}")
}

// ---- the words of the text -------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    /// A name or a keyword, in lower case: Pascal does not tell `Result` from `result`.
    Word(String),
    /// A string between quotes, or a letter written as its number (`#13`).
    Text(String),
    Number(i64),
    Sign(&'static str),
}

const SIGNS: &[&str] = &[":=", "<>", "<=", ">=", "(", ")", "[", "]", ";", ",", ":", "=", "<", ">", "+", "-", "*", "."];

fn lex(code: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = code.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let letter = chars[at];
        if letter.is_whitespace() {
            at += 1;
        } else if letter == '/' && chars.get(at + 1) == Some(&'/') {
            while at < chars.len() && chars[at] != '\n' {
                at += 1;
            }
        } else if letter == '\'' {
            let mut text = String::new();
            at += 1;
            loop {
                match chars.get(at) {
                    None => return Err("a string is not closed".to_string()),
                    Some('\'') if chars.get(at + 1) == Some(&'\'') => {
                        text.push('\'');
                        at += 2;
                    }
                    Some('\'') => {
                        at += 1;
                        break;
                    }
                    Some(&inside) => {
                        text.push(inside);
                        at += 1;
                    }
                }
            }
            tokens.push(Tok::Text(text));
        } else if letter == '#' {
            let digits: String = chars[at + 1..].iter().take_while(|digit| digit.is_ascii_digit()).collect();
            let code: u32 = digits.parse().map_err(|_| "a # with no number after it".to_string())?;
            tokens.push(Tok::Text(char::from_u32(code).ok_or("a # that names no letter")?.to_string()));
            at += 1 + digits.len();
        } else if letter.is_ascii_digit() {
            let digits: String = chars[at..].iter().take_while(|digit| digit.is_ascii_digit()).collect();
            tokens.push(Tok::Number(digits.parse().map_err(|_| format!("the number {digits} is too big"))?));
            at += digits.len();
        } else if letter.is_alphabetic() || letter == '_' {
            let word: String = chars[at..].iter().take_while(|inside| inside.is_alphanumeric() || **inside == '_').collect();
            at += word.chars().count();
            tokens.push(Tok::Word(word.to_lowercase()));
        } else {
            let pair: String = chars[at..].iter().take(2).collect();
            let Some(sign) = SIGNS.iter().find(|sign| pair.starts_with(**sign)) else { return Err(format!("the letter {letter:?} is in no word of the script")) };
            at += sign.len();
            tokens.push(Tok::Sign(sign));
        }
    }
    Ok(tokens)
}

// ---- the tree of the text --------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Expr {
    Lit(Val),
    Name(String),
    Call(String, Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    /// `Object.Member` or `Object.Member(values)`, the name in lower case.
    Member(Box<Expr>, String, Vec<Expr>),
    Not(Box<Expr>),
    Minus(Box<Expr>),
    Binary(&'static str, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug)]
enum Stmt {
    Assign(String, Expr),
    Call(String, Vec<Expr>),
    If(Expr, Box<Stmt>, Option<Box<Stmt>>),
    While(Expr, Box<Stmt>),
    Block(Vec<Stmt>),
    /// `try ... except ... end`: the first is run, and the second where the first stops with an error that the PC raised.
    Try(Box<Stmt>, Box<Stmt>),
    Exit,
}

#[derive(Clone, Debug)]
struct Routine {
    params: Vec<String>,
    locals: Vec<(String, String)>,
    /// The type of what a function gives back, none for a procedure.
    returns: Option<String>,
    body: Stmt,
}

/// The routines of a `[Code]` section, by their names in lower case.
#[derive(Debug)]
pub(super) struct Script {
    routines: HashMap<String, Routine>,
}

struct Parser {
    tokens: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.at)
    }

    fn at_word(&self, word: &str) -> bool {
        matches!(self.peek(), Some(Tok::Word(found)) if found == word)
    }

    fn word(&mut self, word: &str) -> bool {
        let found = self.at_word(word);
        if found {
            self.at += 1;
        }
        found
    }

    fn sign(&mut self, sign: &str) -> bool {
        let found = matches!(self.peek(), Some(Tok::Sign(found)) if *found == sign);
        if found {
            self.at += 1;
        }
        found
    }

    fn fail(&self, wanted: &str) -> String {
        let from = self.at.saturating_sub(5);
        let near: Vec<&Tok> = self.tokens[from..(self.at + 3).min(self.tokens.len())].iter().collect();
        format!("the script wants {wanted} at its word {} and has {:?}, near {near:?}", self.at, self.peek())
    }

    fn expect_sign(&mut self, sign: &str) -> Result<(), String> {
        if self.sign(sign) { Ok(()) } else { Err(self.fail(&format!("`{sign}`"))) }
    }

    fn expect_word(&mut self, word: &str) -> Result<(), String> {
        if self.word(word) { Ok(()) } else { Err(self.fail(&format!("`{word}`"))) }
    }

    fn name(&mut self) -> Result<String, String> {
        match self.peek() {
            Some(Tok::Word(word)) => {
                let word = word.clone();
                self.at += 1;
                Ok(word)
            }
            _ => Err(self.fail("a name")),
        }
    }

    fn program(&mut self) -> Result<HashMap<String, Routine>, String> {
        let mut routines = HashMap::new();
        while self.peek().is_some() {
            let (name, routine) = self.routine()?;
            routines.insert(name, routine);
        }
        Ok(routines)
    }

    fn routine(&mut self) -> Result<(String, Routine), String> {
        let function = self.word("function");
        if !function {
            self.expect_word("procedure")?;
        }
        let name = self.name()?;
        let mut params = Vec::new();
        // `function InitializeUninstall(): Boolean;` has brackets with nothing in them, as the manual of Inno Setup writes its events.
        if self.sign("(") && !self.sign(")") {
            loop {
                if self.at_word("var") || self.at_word("const") {
                    return Err(format!("{name} has a value that is given by reference, which the model does not read"));
                }
                let mut names = vec![self.name()?];
                while self.sign(",") {
                    names.push(self.name()?);
                }
                self.expect_sign(":")?;
                self.name()?;
                params.extend(names);
                if self.sign(";") {
                    continue;
                }
                self.expect_sign(")")?;
                break;
            }
        }
        let returns = if function {
            self.expect_sign(":")?;
            Some(self.name()?)
        } else {
            None
        };
        self.expect_sign(";")?;
        let mut locals = Vec::new();
        if self.word("var") {
            while !self.at_word("begin") {
                let mut names = vec![self.name()?];
                while self.sign(",") {
                    names.push(self.name()?);
                }
                self.expect_sign(":")?;
                let kind = self.name()?;
                self.expect_sign(";")?;
                locals.extend(names.into_iter().map(|local| (local, kind.clone())));
            }
        }
        let body = self.block()?;
        self.expect_sign(";")?;
        Ok((name, Routine { params, locals, returns, body }))
    }

    fn block(&mut self) -> Result<Stmt, String> {
        self.expect_word("begin")?;
        let mut list = Vec::new();
        while !self.word("end") {
            list.push(self.statement()?);
            if !self.sign(";") {
                self.expect_word("end")?;
                break;
            }
        }
        Ok(Stmt::Block(list))
    }

    fn statement(&mut self) -> Result<Stmt, String> {
        if self.at_word("begin") {
            return self.block();
        }
        if self.word("if") {
            let test = self.expression()?;
            self.expect_word("then")?;
            let yes = Box::new(self.statement()?);
            let no = if self.word("else") { Some(Box::new(self.statement()?)) } else { None };
            return Ok(Stmt::If(test, yes, no));
        }
        if self.word("while") {
            let test = self.expression()?;
            self.expect_word("do")?;
            return Ok(Stmt::While(test, Box::new(self.statement()?)));
        }
        if self.word("try") {
            let body = self.statements_until("except")?;
            self.expect_word("except")?;
            let handler = self.statements_until("end")?;
            self.expect_word("end")?;
            return Ok(Stmt::Try(Box::new(Stmt::Block(body)), Box::new(Stmt::Block(handler))));
        }
        if self.word("exit") {
            return Ok(Stmt::Exit);
        }
        let name = self.name()?;
        if self.sign(":=") {
            return Ok(Stmt::Assign(name, self.expression()?));
        }
        let args = if self.sign("(") { self.arguments()? } else { Vec::new() };
        Ok(Stmt::Call(name, args))
    }

    /// The statements up to the word `stop` (which is not read): what stands between `try` and `except`, and between `except` and `end`.
    fn statements_until(&mut self, stop: &str) -> Result<Vec<Stmt>, String> {
        let mut list = Vec::new();
        while !self.at_word(stop) {
            list.push(self.statement()?);
            if !self.sign(";") {
                break;
            }
        }
        Ok(list)
    }

    fn arguments(&mut self) -> Result<Vec<Expr>, String> {
        let mut args = Vec::new();
        if self.sign(")") {
            return Ok(args);
        }
        loop {
            args.push(self.expression()?);
            if self.sign(",") {
                continue;
            }
            self.expect_sign(")")?;
            return Ok(args);
        }
    }

    /// Pascal's order: a comparison is the loosest (so the script puts its parts in brackets), then `+`, `-` and `or`, then `*`, `div`, `mod` and `and`, and `not` binds the tightest.
    fn expression(&mut self) -> Result<Expr, String> {
        let left = self.simple()?;
        for op in ["=", "<>", "<=", ">=", "<", ">"] {
            if self.sign(op) {
                let right = self.simple()?;
                return Ok(Expr::Binary(op, Box::new(left), Box::new(right)));
            }
        }
        Ok(left)
    }

    fn simple(&mut self) -> Result<Expr, String> {
        let mut left = self.term()?;
        loop {
            let op = if self.sign("+") {
                "+"
            } else if self.sign("-") {
                "-"
            } else if self.word("or") {
                "or"
            } else {
                return Ok(left);
            };
            let right = self.term()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
    }

    fn term(&mut self) -> Result<Expr, String> {
        let mut left = self.factor()?;
        loop {
            let op = if self.sign("*") {
                "*"
            } else if self.word("and") {
                "and"
            } else if self.word("div") {
                "div"
            } else if self.word("mod") {
                "mod"
            } else {
                return Ok(left);
            };
            let right = self.factor()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
    }

    fn factor(&mut self) -> Result<Expr, String> {
        if self.word("not") {
            return Ok(Expr::Not(Box::new(self.factor()?)));
        }
        if self.sign("-") {
            return Ok(Expr::Minus(Box::new(self.factor()?)));
        }
        let mut base = self.primary()?;
        loop {
            if self.sign("[") {
                let at = self.expression()?;
                self.expect_sign("]")?;
                base = Expr::Index(Box::new(base), Box::new(at));
            } else if self.sign(".") {
                // `Shell.CreateShortcut(file)` and `Link.TargetPath`: a member of an object, with the values in brackets where it takes some.
                let member = self.name()?;
                let args = if self.sign("(") { self.arguments()? } else { Vec::new() };
                base = Expr::Member(Box::new(base), member, args);
            } else {
                return Ok(base);
            }
        }
    }

    fn primary(&mut self) -> Result<Expr, String> {
        match self.peek().cloned() {
            Some(Tok::Text(mut text)) => {
                self.at += 1;
                // `'a'#13#10'b'` is one string.
                while let Some(Tok::Text(more)) = self.peek() {
                    text.push_str(more);
                    self.at += 1;
                }
                Ok(Expr::Lit(Val::Text(text)))
            }
            Some(Tok::Number(number)) => {
                self.at += 1;
                Ok(Expr::Lit(Val::Number(number)))
            }
            Some(Tok::Sign("(")) => {
                self.at += 1;
                let inside = self.expression()?;
                self.expect_sign(")")?;
                Ok(inside)
            }
            Some(Tok::Word(word)) => {
                self.at += 1;
                if self.sign("(") {
                    return Ok(Expr::Call(word, self.arguments()?));
                }
                Ok(Expr::Name(word))
            }
            _ => Err(self.fail("a value")),
        }
    }
}

// ---- the reading of the whole ----------------------------------------------------------------------------------------------------------

impl Script {
    /// The routines of the text of a `[Code]` section, or what is wrong with it.
    pub(super) fn parse(code: &str) -> Result<Script, String> {
        let mut parser = Parser { tokens: lex(code)?, at: 0 };
        Ok(Script { routines: parser.program()? })
    }

    /// Whether the script has a routine of that name.
    pub(super) fn has(&self, name: &str) -> bool {
        self.routines.contains_key(&name.to_lowercase())
    }

    /// What a compiler would refuse and this reading can tell: a name that is declared nowhere and is no function of Inno Setup that the model knows, a call with the wrong number of values and a
    /// value given to a name that is not declared. Sorted, each once.
    pub(super) fn unknown_words(&self) -> Vec<String> {
        let mut unknown = Vec::new();
        for (name, routine) in &self.routines {
            let mut scope: HashSet<&str> = routine.params.iter().map(String::as_str).chain(routine.locals.iter().map(|(local, _)| local.as_str())).collect();
            if routine.returns.is_some() {
                scope.insert("result");
            }
            self.scan_statement(name, &routine.body, &scope, &mut unknown);
        }
        unknown.sort();
        unknown.dedup();
        unknown
    }

    fn scan_statement(&self, within: &str, stmt: &Stmt, scope: &HashSet<&str>, unknown: &mut Vec<String>) {
        match stmt {
            Stmt::Block(list) => list.iter().for_each(|inner| self.scan_statement(within, inner, scope, unknown)),
            Stmt::If(test, yes, no) => {
                self.scan_expression(within, test, scope, unknown);
                self.scan_statement(within, yes, scope, unknown);
                if let Some(no) = no {
                    self.scan_statement(within, no, scope, unknown);
                }
            }
            Stmt::While(test, body) => {
                self.scan_expression(within, test, scope, unknown);
                self.scan_statement(within, body, scope, unknown);
            }
            Stmt::Try(body, handler) => {
                self.scan_statement(within, body, scope, unknown);
                self.scan_statement(within, handler, scope, unknown);
            }
            Stmt::Exit => {}
            Stmt::Assign(name, value) => {
                if !scope.contains(name.as_str()) {
                    unknown.push(format!("{within}: `{name}` is given a value and is declared nowhere"));
                }
                self.scan_expression(within, value, scope, unknown);
            }
            Stmt::Call(name, args) => {
                self.scan_call(within, name, args.len(), unknown);
                args.iter().for_each(|arg| self.scan_expression(within, arg, scope, unknown));
            }
        }
    }

    fn scan_expression(&self, within: &str, expr: &Expr, scope: &HashSet<&str>, unknown: &mut Vec<String>) {
        match expr {
            Expr::Lit(_) => {}
            Expr::Name(name) => {
                if !scope.contains(name.as_str()) && constant(name).is_none() {
                    self.scan_call(within, name, 0, unknown);
                }
            }
            Expr::Call(name, args) => {
                self.scan_call(within, name, args.len(), unknown);
                args.iter().for_each(|arg| self.scan_expression(within, arg, scope, unknown));
            }
            Expr::Index(base, at) | Expr::Binary(_, base, at) => {
                self.scan_expression(within, base, scope, unknown);
                self.scan_expression(within, at, scope, unknown);
            }
            Expr::Member(base, member, args) => {
                if !MEMBERS.contains(&member.as_str()) {
                    unknown.push(format!("{within}: `{member}` is a member of an object that the model does not know"));
                }
                self.scan_expression(within, base, scope, unknown);
                args.iter().for_each(|arg| self.scan_expression(within, arg, scope, unknown));
            }
            Expr::Not(inner) | Expr::Minus(inner) => self.scan_expression(within, inner, scope, unknown),
        }
    }

    fn scan_call(&self, within: &str, name: &str, given: usize, unknown: &mut Vec<String>) {
        let wanted = match self.routines.get(name) {
            Some(routine) => routine.params.len(),
            None => match BUILTINS.iter().find(|(known, _)| *known == name) {
                Some((_, count)) => *count,
                None => {
                    unknown.push(format!("{within}: `{name}` is declared nowhere and is no function that the model knows"));
                    return;
                }
            },
        };
        if wanted != given {
            unknown.push(format!("{within}: `{name}` is given {given} values and takes {wanted}"));
        }
    }

    /// Runs the routine `name` of the script with `args`, over `world`; what a function gives back is the value, and a procedure gives a flag that says nothing. An error is a failure of the script
    /// itself (a name it does not have, a letter that is not there), not of the PC.
    pub(super) fn call(&self, name: &str, args: Vec<Val>, world: &mut dyn World) -> Result<Val, String> {
        Run { script: self, world, depth: 0 }.routine(&name.to_lowercase(), args)
    }
}

// ---- the run ---------------------------------------------------------------------------------------------------------------------------

type Frame = HashMap<String, Val>;

/// What a statement leaves to the one that holds it: go on, or leave the routine (`exit`).
enum Flow {
    Go,
    Exit,
}

struct Run<'a> {
    script: &'a Script,
    world: &'a mut dyn World,
    depth: usize,
}

/// What a variable of a type holds before the script gives it anything: Pascal Script starts strings empty and numbers at nothing.
fn blank(kind: &str) -> Result<Val, String> {
    match kind {
        "string" | "ansistring" => Ok(Val::Text(String::new())),
        "integer" => Ok(Val::Number(0)),
        "boolean" => Ok(Val::Flag(false)),
        "tarrayofstring" => Ok(Val::List(Vec::new())),
        // A `Variant` is empty until the script gives it something, and the script gives it an object.
        "variant" => Ok(Val::Text(String::new())),
        // The record that a search of a folder fills in, with nothing found in it yet.
        "tfindrec" => Ok(Val::Found(Vec::new(), String::new())),
        other => Err(format!("a variable of the type {other}, which the model does not know")),
    }
}

fn number_of(count: usize) -> Val {
    Val::Number(i64::try_from(count).unwrap_or(i64::MAX))
}

/// The letters of a string as `Copy` and `Delete` count them: from 1, a start before it is the start, and a count below nothing is nothing.
fn span(from: i64, count: i64) -> (usize, usize) {
    (usize::try_from(from.max(1) - 1).unwrap_or(0), usize::try_from(count.max(0)).unwrap_or(0))
}

fn apply(op: &str, left: Val, right: Val) -> Result<Val, String> {
    use Val::{Flag, Number, Text};
    Ok(match (op, left, right) {
        ("+", Text(a), Text(b)) => Text(a + &b),
        ("+", Number(a), Number(b)) => Number(a + b),
        ("-", Number(a), Number(b)) => Number(a - b),
        ("*", Number(a), Number(b)) => Number(a * b),
        ("div", Number(a), Number(b)) if b != 0 => Number(a / b),
        ("mod", Number(a), Number(b)) if b != 0 => Number(a % b),
        ("=", a, b) => Flag(a == b),
        ("<>", a, b) => Flag(a != b),
        ("<", Number(a), Number(b)) => Flag(a < b),
        (">", Number(a), Number(b)) => Flag(a > b),
        ("<=", Number(a), Number(b)) => Flag(a <= b),
        (">=", Number(a), Number(b)) => Flag(a >= b),
        (op, a, b) => return Err(format!("`{op}` is asked of {a:?} and {b:?}")),
    })
}

impl Run<'_> {
    fn routine(&mut self, name: &str, args: Vec<Val>) -> Result<Val, String> {
        let script = self.script;
        let routine = script.routines.get(name).ok_or_else(|| format!("the script has no routine {name}"))?;
        if routine.params.len() != args.len() {
            return Err(format!("{name} takes {} values and is given {}", routine.params.len(), args.len()));
        }
        if self.depth >= 20 {
            return Err(format!("{name} is called {} deep: a script that does not end", self.depth));
        }
        let mut frame: Frame = routine.params.iter().cloned().zip(args).collect();
        for (local, kind) in &routine.locals {
            frame.insert(local.clone(), blank(kind)?);
        }
        if let Some(kind) = &routine.returns {
            frame.insert("result".to_string(), blank(kind)?);
        }
        self.depth += 1;
        let ran = self.run(&routine.body, &mut frame);
        self.depth -= 1;
        ran?;
        Ok(frame.remove("result").unwrap_or(Val::Flag(false)))
    }

    fn run(&mut self, stmt: &Stmt, frame: &mut Frame) -> Result<Flow, String> {
        match stmt {
            Stmt::Block(list) => {
                for inner in list {
                    if let Flow::Exit = self.run(inner, frame)? {
                        return Ok(Flow::Exit);
                    }
                }
                Ok(Flow::Go)
            }
            Stmt::If(test, yes, no) => {
                if self.truth(test, frame)? {
                    self.run(yes, frame)
                } else if let Some(no) = no {
                    self.run(no, frame)
                } else {
                    Ok(Flow::Go)
                }
            }
            Stmt::While(test, body) => {
                let mut turns = 0;
                while self.truth(test, frame)? {
                    turns += 1;
                    if turns > 10_000 {
                        return Err("a loop that does not end".to_string());
                    }
                    if let Flow::Exit = self.run(body, frame)? {
                        return Ok(Flow::Exit);
                    }
                }
                Ok(Flow::Go)
            }
            // What the PC raises in the first part is taken by the second; a fault of the script itself is not (a script that hides its own mistakes in an `except` is not one that the model has run).
            Stmt::Try(body, handler) => match self.run(body, frame) {
                Err(why) if why.starts_with(RAISED) => self.run(handler, frame),
                other => other,
            },
            Stmt::Exit => Ok(Flow::Exit),
            Stmt::Assign(name, value) => {
                let value = self.eval(value, frame)?;
                store(frame, name, value)?;
                Ok(Flow::Go)
            }
            Stmt::Call(name, args) => {
                self.call(name, args, frame)?;
                Ok(Flow::Go)
            }
        }
    }

    fn truth(&mut self, expr: &Expr, frame: &mut Frame) -> Result<bool, String> {
        match self.eval(expr, frame)? {
            Val::Flag(flag) => Ok(flag),
            other => Err(format!("{other:?} is asked to be true or false")),
        }
    }

    fn eval(&mut self, expr: &Expr, frame: &mut Frame) -> Result<Val, String> {
        match expr {
            Expr::Lit(value) => Ok(value.clone()),
            Expr::Name(name) => {
                if let Some(value) = frame.get(name) {
                    return Ok(value.clone());
                }
                if let Some(value) = constant(name) {
                    return Ok(value);
                }
                // A function or a procedure written with no brackets.
                self.call(name, &[], frame)
            }
            Expr::Call(name, args) => self.call(name, args, frame),
            Expr::Index(base, at) => {
                let base = self.eval(base, frame)?;
                let at = match self.eval(at, frame)? {
                    Val::Number(number) => number,
                    other => return Err(format!("{other:?} is used as a place in a string")),
                };
                match base {
                    Val::Text(text) => usize::try_from(at - 1)
                        .ok()
                        .and_then(|place| text.chars().nth(place))
                        .map(|letter| Val::Text(letter.to_string()))
                        .ok_or_else(|| format!("Out of string range: letter {at} of a string of {}", text.chars().count())),
                    Val::List(items) => usize::try_from(at).ok().and_then(|place| items.get(place)).map(|item| Val::Text(item.clone())).ok_or_else(|| format!("Out of list range: item {at} of {}", items.len())),
                    other => Err(format!("{other:?} has no places")),
                }
            }
            Expr::Member(base, member, args) => {
                let base = self.eval(base, frame)?;
                let mut given = Vec::new();
                for arg in args {
                    given.push(self.eval(arg, frame)?);
                }
                match (base, member.as_str(), given.as_slice()) {
                    (Val::Shell, "createshortcut", [Val::Text(file)]) => Ok(Val::Link(file.clone())),
                    (Val::Link(file), "targetpath", []) => self.world.shortcut_target(&file).map(Val::Text).map_err(|why| raised(&why)),
                    (Val::Link(file), "arguments", []) => self.world.shortcut_arguments(&file).map(Val::Text).map_err(|why| raised(&why)),
                    (Val::Found(_, name), "name", []) => Ok(Val::Text(name)),
                    (other, member, given) => Err(format!("{other:?} has no member `{member}` that the model reads with {} values", given.len())),
                }
            }
            Expr::Not(inner) => Ok(Val::Flag(!self.truth(inner, frame)?)),
            Expr::Minus(inner) => match self.eval(inner, frame)? {
                Val::Number(number) => Ok(Val::Number(-number)),
                other => Err(format!("{other:?} is made negative")),
            },
            // Both sides are read, as a compiler that does not stop at the left side would read them: the manual of Inno Setup does not say which it is, and a script that is right only where the left side
            // keeps the right one from being read (`(Command <> '') and (Command[1] = '"')`) stops with an error where that is not so.
            Expr::Binary("and", left, right) => {
                let (left, right) = (self.truth(left, frame)?, self.truth(right, frame)?);
                Ok(Val::Flag(left && right))
            }
            Expr::Binary("or", left, right) => {
                let (left, right) = (self.truth(left, frame)?, self.truth(right, frame)?);
                Ok(Val::Flag(left || right))
            }
            Expr::Binary(op, left, right) => {
                let left = self.eval(left, frame)?;
                let right = self.eval(right, frame)?;
                apply(op, left, right)
            }
        }
    }

    /// A call of a routine of the script, or of a function of Inno Setup.
    fn call(&mut self, name: &str, args: &[Expr], frame: &mut Frame) -> Result<Val, String> {
        if self.script.routines.contains_key(name) {
            let mut values = Vec::new();
            for arg in args {
                values.push(self.eval(arg, frame)?);
            }
            return self.routine(name, values);
        }
        self.builtin(name, args, frame)
    }

    fn arg(&mut self, args: &[Expr], at: usize, frame: &mut Frame) -> Result<Val, String> {
        self.eval(&args[at], frame)
    }

    fn text(&mut self, args: &[Expr], at: usize, frame: &mut Frame) -> Result<String, String> {
        match self.arg(args, at, frame)? {
            Val::Text(text) => Ok(text),
            other => Err(format!("{other:?} is given where a string is wanted")),
        }
    }

    fn int(&mut self, args: &[Expr], at: usize, frame: &mut Frame) -> Result<i64, String> {
        match self.arg(args, at, frame)? {
            Val::Number(number) => Ok(number),
            other => Err(format!("{other:?} is given where a number is wanted")),
        }
    }

    fn flag(&mut self, args: &[Expr], at: usize, frame: &mut Frame) -> Result<bool, String> {
        match self.arg(args, at, frame)? {
            Val::Flag(flag) => Ok(flag),
            other => Err(format!("{other:?} is given where true or false is wanted")),
        }
    }

    /// Gives a value to the variable that an argument of a call names (`Delete(Result, ...)`, `RegQueryStringValue(..., Old)`).
    fn keep(&mut self, args: &[Expr], at: usize, value: Val, frame: &mut Frame) -> Result<(), String> {
        match &args[at] {
            Expr::Name(name) => store(frame, name, value),
            _ => Err(format!("value {} of a call is to be given something and is no variable", at + 1)),
        }
    }

    fn builtin(&mut self, name: &str, args: &[Expr], frame: &mut Frame) -> Result<Val, String> {
        let wanted = BUILTINS.iter().find(|(known, _)| *known == name).map(|(_, count)| *count).ok_or_else(|| format!("`{name}` is no routine of the script and no function that the model knows"))?;
        if args.len() != wanted {
            return Err(format!("`{name}` is given {} values and the model knows it with {wanted}", args.len()));
        }
        match name {
            "length" => Ok(number_of(self.text(args, 0, frame)?.chars().count())),
            "copy" => {
                let (text, from, count) = (self.text(args, 0, frame)?, self.int(args, 1, frame)?, self.int(args, 2, frame)?);
                let (from, count) = span(from, count);
                Ok(Val::Text(text.chars().skip(from).take(count).collect()))
            }
            "pos" => {
                let (needle, text) = (self.text(args, 0, frame)?, self.text(args, 1, frame)?);
                let found = if needle.is_empty() { None } else { text.find(&needle) };
                Ok(number_of(found.map_or(0, |byte| text[..byte].chars().count() + 1)))
            }
            "delete" => {
                let (text, from, count) = (self.text(args, 0, frame)?, self.int(args, 1, frame)?, self.int(args, 2, frame)?);
                let (from, count) = span(from, count);
                let kept: String = text.chars().take(from).chain(text.chars().skip(from + count)).collect();
                self.keep(args, 0, Val::Text(kept), frame)?;
                Ok(Val::Flag(true))
            }
            "trim" => Ok(Val::Text(self.text(args, 0, frame)?.trim().to_string())),
            "comparetext" => {
                let (one, other) = (self.text(args, 0, frame)?, self.text(args, 1, frame)?);
                Ok(Val::Number(one.to_lowercase().cmp(&other.to_lowercase()) as i64))
            }
            "getarraylength" => match self.arg(args, 0, frame)? {
                Val::List(items) => Ok(number_of(items.len())),
                other => Err(format!("{other:?} is no array of strings")),
            },
            "expandconstant" => {
                let text = self.text(args, 0, frame)?;
                self.world.expand(&text).map(Val::Text)
            }
            "loadstringfromfile" => {
                let file = self.text(args, 0, frame)?;
                let Some(contents) = self.world.contents(&file) else {
                    return Ok(Val::Flag(false));
                };
                self.keep(args, 1, Val::Text(contents), frame)?;
                Ok(Val::Flag(true))
            }
            "loadstringsfromfile" => {
                let file = self.text(args, 0, frame)?;
                match self.world.lines_of(&file) {
                    Some(lines) => {
                        self.keep(args, 1, Val::List(lines), frame)?;
                        Ok(Val::Flag(true))
                    }
                    None => Ok(Val::Flag(false)),
                }
            }
            "writepointer" => {
                let (target, bytes) = (self.text(args, 0, frame)?, self.text(args, 1, frame)?);
                if !self.world.save(&target, &bytes, false) {
                    return Err(format!("cannot replace {target}"));
                }
                Ok(Val::Flag(true))
            }
            "savestringtofile" => {
                let (file, text, append) = (self.text(args, 0, frame)?, self.text(args, 1, frame)?, self.flag(args, 2, frame)?);
                Ok(Val::Flag(self.world.save(&file, &text, append)))
            }
            "regquerystringvalue" => {
                let (root, key, value) = (self.text(args, 0, frame)?, self.text(args, 1, frame)?, self.text(args, 2, frame)?);
                match self.world.read_value(&root, &key, &value) {
                    Some(text) => {
                        self.keep(args, 3, Val::Text(text), frame)?;
                        Ok(Val::Flag(true))
                    }
                    None => Ok(Val::Flag(false)),
                }
            }
            "regwriteexpandstringvalue" => {
                let (root, key, value, text) = (self.text(args, 0, frame)?, self.text(args, 1, frame)?, self.text(args, 2, frame)?, self.text(args, 3, frame)?);
                self.world.write_expandable(&root, &key, &value, &text);
                Ok(Val::Flag(true))
            }
            "regdeletevalue" => {
                let (root, key, value) = (self.text(args, 0, frame)?, self.text(args, 1, frame)?, self.text(args, 2, frame)?);
                Ok(Val::Flag(self.world.delete_value(&root, &key, &value)))
            }
            "regdeletekeyifempty" => {
                let (root, key) = (self.text(args, 0, frame)?, self.text(args, 1, frame)?);
                Ok(Val::Flag(self.world.delete_key_if_empty(&root, &key)))
            }
            "filesearch" => {
                let (file, folders) = (self.text(args, 0, frame)?, self.text(args, 1, frame)?);
                Ok(Val::Text(self.world.search(&file, &folders)))
            }
            "getenv" => {
                let variable = self.text(args, 0, frame)?;
                Ok(Val::Text(self.world.variable(&variable)))
            }
            "wizardistaskselected" => {
                let task = self.text(args, 0, frame)?;
                Ok(Val::Flag(self.world.task_is_on(&task)))
            }
            "suppressiblemsgbox" => {
                let text = self.text(args, 0, frame)?;
                for at in 1..4 {
                    self.arg(args, at, frame)?;
                }
                self.world.box_says(&text);
                Ok(Val::Number(1))
            }
            "deltree" => {
                let (folder, is_folder, files, subfolders) = (self.text(args, 0, frame)?, self.flag(args, 1, frame)?, self.flag(args, 2, frame)?, self.flag(args, 3, frame)?);
                Ok(Val::Flag(self.world.delete_tree(&folder, files, subfolders, is_folder)))
            }
            "fileexists" => {
                let file = self.text(args, 0, frame)?;
                Ok(Val::Flag(self.world.file_exists(&file)))
            }
            "direxists" => {
                let folder = self.text(args, 0, frame)?;
                Ok(Val::Flag(self.world.folder_exists(&folder)))
            }
            // `FindFirst(Folder + '\*', Found)` gives `.` and `..` first, as Windows does, and then what is in the folder; any other pattern is a word that the model lacks.
            "findfirst" => {
                let pattern = self.text(args, 0, frame)?;
                let Some(folder) = pattern.strip_suffix("\\*") else {
                    return Err(format!("`FindFirst` is given {pattern:?}, and the model reads only a folder with `\\*` after it"));
                };
                if !self.world.folder_exists(folder) {
                    return Ok(Val::Flag(false));
                }
                let mut names = self.world.names_in(folder);
                names.sort_by_key(|name| name.to_lowercase());
                let mut rest: Vec<String> = [".", ".."].iter().map(ToString::to_string).chain(names).collect();
                let first = rest.remove(0);
                self.keep(args, 1, Val::Found(rest, first), frame)?;
                Ok(Val::Flag(true))
            }
            "findnext" => match self.arg(args, 0, frame)? {
                Val::Found(mut rest, _) if !rest.is_empty() => {
                    let next = rest.remove(0);
                    self.keep(args, 0, Val::Found(rest, next), frame)?;
                    Ok(Val::Flag(true))
                }
                Val::Found(..) => Ok(Val::Flag(false)),
                other => Err(format!("{other:?} is given to FindNext, and FindFirst did not fill it")),
            },
            "findclose" => {
                self.arg(args, 0, frame)?;
                Ok(Val::Flag(true))
            }
            "deletefile" => {
                let file = self.text(args, 0, frame)?;
                Ok(Val::Flag(self.world.delete_file(&file)))
            }
            "log" => {
                let text = self.text(args, 0, frame)?;
                self.world.log(&text);
                Ok(Val::Flag(true))
            }
            // The one object that the script opens. A class that the model does not know is a word that it lacks, said by its name, and not an error of the PC that an `except` would take.
            "createoleobject" => {
                let class = self.text(args, 0, frame)?;
                if class.eq_ignore_ascii_case("WScript.Shell") { Ok(Val::Shell) } else { Err(format!("`CreateOleObject` is given the class {class}, which the model does not know")) }
            }
            other => Err(format!("`{other}` is in the table of the model and has no body")),
        }
    }
}

fn store(frame: &mut Frame, name: &str, value: Val) -> Result<(), String> {
    match frame.get_mut(name) {
        Some(slot) => {
            *slot = value;
            Ok(())
        }
        None => Err(format!("`{name}` is given a value and is not declared in the routine")),
    }
}
