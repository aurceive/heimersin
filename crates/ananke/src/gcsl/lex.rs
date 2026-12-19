//! Лексер gcsl. Разбивает весь текст на лексемы сразу, как gcsim.

use super::names::{Action, Element, REACTIONS, Stat, TABLES};
use super::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kw {
    Let,
    While,
    If,
    Else,
    Fn,
    Switch,
    Case,
    Default,
    Break,
    Continue,
    Fallthrough,
    Return,
    For,
    Options,
    Add,
    Char,
    Stats,
    Weapon,
    Set,
    Lvl,
    Refine,
    Cons,
    Talent,
    Count,
    Params,
    Label,
    Until,
    Active,
    Target,
    Resist,
    Energy,
    ParticleThreshold,
    ParticleDropCount,
    ParticleElement,
    Hurt,
}

impl Kw {
    fn from_word(s: &str) -> Option<Kw> {
        Some(match s {
            "let" => Kw::Let,
            "while" => Kw::While,
            "if" => Kw::If,
            "else" => Kw::Else,
            "fn" => Kw::Fn,
            "switch" => Kw::Switch,
            "case" => Kw::Case,
            "default" => Kw::Default,
            "break" => Kw::Break,
            "continue" => Kw::Continue,
            "fallthrough" => Kw::Fallthrough,
            "return" => Kw::Return,
            "for" => Kw::For,
            "options" => Kw::Options,
            "add" => Kw::Add,
            "char" => Kw::Char,
            "stats" => Kw::Stats,
            "weapon" => Kw::Weapon,
            "set" => Kw::Set,
            "lvl" => Kw::Lvl,
            "refine" => Kw::Refine,
            "cons" => Kw::Cons,
            "talent" => Kw::Talent,
            "count" => Kw::Count,
            "params" => Kw::Params,
            "label" => Kw::Label,
            "until" => Kw::Until,
            "active" => Kw::Active,
            "target" => Kw::Target,
            "resist" => Kw::Resist,
            "energy" => Kw::Energy,
            "particle_threshold" => Kw::ParticleThreshold,
            "particle_drop_count" => Kw::ParticleDropCount,
            "particle_element" => Kw::ParticleElement,
            "hurt" => Kw::Hurt,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Eof,
    Semi,
    Colon,
    Assign,
    Comma,
    LParen,
    RParen,
    LBrack,
    RBrack,
    LBrace,
    RBrace,
    Plus,
    Minus,
    Star,
    Slash,
    Not,
    And,
    Or,
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
    /// Одинокая точка.
    Dot,
    /// `.имя`; текст лексемы — с точкой.
    Field,
    Ident,
    Number,
    Bool,
    /// Строка; текст лексемы — с кавычками и экранированием как в исходнике.
    Str,
    Kw(Kw),
    Stat(Stat),
    Element(Element),
    /// Имя персонажа; значение — ключ.
    Char(String),
    Action(Action),
    React(&'static str),
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: Kind,
    pub text: String,
    pub line: usize,
}

/// Буквы и цифры по Unicode (у gcsim — категории L и Nd; здесь — Alphabetic и Numeric,
/// расхождение только на редких символах), плюс `_`, `-`, `%`.
fn is_alnum(c: char) -> bool {
    c == '_' || c == '-' || c == '%' || c.is_alphabetic() || c.is_numeric()
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// Может ли за словом стоять этот символ (None — конец текста).
fn is_terminator(c: Option<char>) -> bool {
    match c {
        None => true,
        Some(c) => {
            is_space(c)
                || matches!(
                    c,
                    '.' | ','
                        | '|'
                        | ':'
                        | ')'
                        | '('
                        | '+'
                        | '='
                        | '>'
                        | '<'
                        | '&'
                        | '!'
                        | ';'
                        | '['
                        | ']'
                        | '{'
                        | '}'
                        | '/'
                        | '*'
                )
        }
    }
}

fn classify(word: &str) -> Kind {
    if let Some(k) = Kw::from_word(word) {
        return Kind::Kw(k);
    }
    if word == "true" || word == "false" {
        return Kind::Bool;
    }
    if let Some(s) = Stat::from_name(word) {
        return Kind::Stat(s);
    }
    if let Some(e) = Element::from_name(word) {
        return Kind::Element(e);
    }
    if let Some(c) = TABLES.chars.get(word) {
        return Kind::Char(c.clone());
    }
    if let Some(a) = Action::from_name(word) {
        return Kind::Action(a);
    }
    if let Some(r) = REACTIONS.iter().find(|&&r| r == word) {
        return Kind::React(r);
    }
    Kind::Ident
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    start: usize,
    line: usize,
    start_line: usize,
    out: Vec<Token>,
    depth: [i32; 3],
}

impl<'a> Lexer<'a> {
    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }
    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }
    fn accept(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.next();
            true
        } else {
            false
        }
    }
    fn emit(&mut self, kind: Kind) {
        self.out.push(Token {
            kind,
            text: self.src[self.start..self.pos].to_string(),
            line: self.start_line,
        });
        self.ignore();
    }
    fn ignore(&mut self) {
        self.start = self.pos;
        self.start_line = self.line;
    }
    fn err<T>(&self, msg: String) -> Result<T> {
        Err(Error {
            line: self.line,
            msg,
        })
    }
    fn comment(&mut self) {
        while let Some(c) = self.peek() {
            if c == '\n' {
                break;
            }
            self.next();
        }
        self.ignore();
    }
    fn number(&mut self) {
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.next();
        }
        if self.accept('.') {
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.next();
            }
        }
        self.emit(Kind::Number);
    }
    fn word(&mut self) -> Result<()> {
        while self.peek().is_some_and(is_alnum) {
            self.next();
        }
        if !is_terminator(self.peek()) {
            return self.err(format!("bad character {:?}", self.peek().unwrap()));
        }
        let kind = classify(&self.src[self.start..self.pos]);
        self.emit(kind);
        Ok(())
    }
    /// После точки: `.имя` или одинокая точка.
    fn field(&mut self) -> Result<()> {
        if is_terminator(self.peek()) {
            self.emit(Kind::Dot);
            return Ok(());
        }
        while self.peek().is_some_and(is_alnum) {
            self.next();
        }
        if !is_terminator(self.peek()) {
            return self.err(format!("bad character {:?}", self.peek().unwrap()));
        }
        self.emit(Kind::Field);
        Ok(())
    }
    fn quote(&mut self) -> Result<()> {
        loop {
            match self.next() {
                Some('\\') => match self.next() {
                    Some(c) if c != '\n' => {}
                    _ => return self.err("unterminated quoted string".into()),
                },
                None | Some('\n') => return self.err("unterminated quoted string".into()),
                Some('"') => break,
                Some(_) => {}
            }
        }
        self.emit(Kind::Str);
        Ok(())
    }
    fn bracket(&mut self, kind: Kind, i: usize, d: i32) -> Result<()> {
        self.emit(kind);
        self.depth[i] += d;
        if self.depth[i] < 0 {
            return self.err("unexpected closing bracket".into());
        }
        Ok(())
    }
    fn run(&mut self) -> Result<()> {
        loop {
            let Some(c) = self.next() else {
                self.emit(Kind::Eof);
                return Ok(());
            };
            match c {
                ';' => self.emit(Kind::Semi),
                ':' => self.emit(Kind::Colon),
                c if is_space(c) => self.ignore(),
                '#' => self.comment(),
                '=' => {
                    let k = if self.accept('=') {
                        Kind::Eq
                    } else {
                        Kind::Assign
                    };
                    self.emit(k)
                }
                ',' => self.emit(Kind::Comma),
                '*' => self.emit(Kind::Star),
                '+' => self.emit(Kind::Plus),
                '/' => {
                    if self.accept('/') {
                        self.comment()
                    } else {
                        self.emit(Kind::Slash)
                    }
                }
                '.' if self.peek().is_some_and(|c| !c.is_ascii_digit()) => self.field()?,
                '.' => {
                    // Число вида .5 (или одинокая точка в конце текста).
                    self.pos -= 1;
                    self.number()
                }
                '0'..='9' => {
                    self.pos -= 1;
                    self.number()
                }
                '-' => self.emit(Kind::Minus),
                '>' => {
                    let k = if self.accept('=') { Kind::Ge } else { Kind::Gt };
                    self.emit(k)
                }
                '<' => {
                    let k = if self.accept('=') {
                        Kind::Le
                    } else if self.accept('>') {
                        Kind::Ne
                    } else {
                        Kind::Lt
                    };
                    self.emit(k)
                }
                '|' => {
                    if !self.accept('|') {
                        return self.err("unrecognized character '|'".into());
                    }
                    self.emit(Kind::Or)
                }
                '!' => {
                    let k = if self.accept('=') {
                        Kind::Ne
                    } else {
                        Kind::Not
                    };
                    self.emit(k)
                }
                '"' => self.quote()?,
                '&' => {
                    if !self.accept('&') {
                        return self.err("unrecognized character '&'".into());
                    }
                    self.emit(Kind::And)
                }
                '(' => self.bracket(Kind::LParen, 0, 1)?,
                ')' => self.bracket(Kind::RParen, 0, -1)?,
                '[' => self.bracket(Kind::LBrack, 1, 1)?,
                ']' => self.bracket(Kind::RBrack, 1, -1)?,
                '{' => self.bracket(Kind::LBrace, 2, 1)?,
                '}' => self.bracket(Kind::RBrace, 2, -1)?,
                c if is_alnum(c) => {
                    self.pos -= c.len_utf8();
                    self.word()?
                }
                c => return self.err(format!("unrecognized character {c:?}")),
            }
        }
    }
}

/// Разбивает текст на лексемы; последняя — [`Kind::Eof`].
pub fn lex(src: &str) -> Result<Vec<Token>> {
    let mut l = Lexer {
        src,
        pos: 0,
        start: 0,
        line: 1,
        start_line: 1,
        out: Vec::new(),
        depth: [0; 3],
    };
    l.run()?;
    Ok(l.out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(s: &str) -> Vec<Kind> {
        lex(s).unwrap().into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn words_and_numbers() {
        assert_eq!(
            kinds("x-1 .5 1. a.b"),
            vec![
                Kind::Ident,
                Kind::Number,
                Kind::Number,
                Kind::Ident,
                Kind::Field,
                Kind::Eof
            ]
        );
        assert_eq!(kinds("12abc"), vec![Kind::Number, Kind::Ident, Kind::Eof]);
        assert_eq!(
            kinds("a <> b // c\n# d"),
            vec![Kind::Ident, Kind::Ne, Kind::Ident, Kind::Eof]
        );
        assert!(lex("foo#bar").is_err());
        assert!(lex("\"abc").is_err());
        assert!(lex(")").is_err());
    }

    #[test]
    fn keys() {
        assert_eq!(
            kinds("xq skill atk% pyro lvl true"),
            vec![
                Kind::Char("xingqiu".into()),
                Kind::Action(Action::Skill),
                Kind::Stat(Stat::from_name("atk%").unwrap()),
                Kind::Element(Element::Pyro),
                Kind::Kw(Kw::Lvl),
                Kind::Bool,
                Kind::Eof
            ]
        );
    }
}
