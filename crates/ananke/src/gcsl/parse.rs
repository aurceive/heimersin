//! Парсер gcsl: строки описания и программа ротации.
//!
//! Выражения — разбор по приоритетам; после каждого выражения свёртка констант по правилам
//! gcsim. Особенности gcsim повторены и отмечены: незнакомые слова в строке `char`
//! пропускаются; в параметрах `+params` дробное число даёт 0; `1 + 2 + x` не сворачивается.

use std::collections::BTreeMap;
use std::mem::discriminant;

use super::ast::{BinOp, Block, Expr, Func, Stmt, Type, UnOp};
use super::config::{Character, Config, Target};
use super::lex::{Kind, Kw, Token, lex};
use super::names::{Element, RESIST_ELEMENTS, Stat, TABLES};
use super::{Error, Result};

// Приоритеты операций, от низшего.
const LOWEST: u8 = 1;
const OR: u8 = 2;
const AND: u8 = 3;
const EQUALS: u8 = 4;
const COMPARE: u8 = 5;
const SUM: u8 = 6;
const PRODUCT: u8 = 7;
const PREFIX: u8 = 8;
const CALL: u8 = 9;

fn precedence(k: &Kind) -> u8 {
    match k {
        Kind::Or => OR,
        Kind::And => AND,
        Kind::Eq | Kind::Ne => EQUALS,
        Kind::Lt | Kind::Gt | Kind::Le | Kind::Ge => COMPARE,
        Kind::Plus | Kind::Minus => SUM,
        Kind::Slash | Kind::Star => PRODUCT,
        Kind::LParen => CALL,
        _ => LOWEST,
    }
}

fn binop(k: &Kind) -> Option<BinOp> {
    Some(match k {
        Kind::Or => BinOp::Or,
        Kind::And => BinOp::And,
        Kind::Eq => BinOp::Eq,
        Kind::Ne => BinOp::Ne,
        Kind::Lt => BinOp::Lt,
        Kind::Gt => BinOp::Gt,
        Kind::Le => BinOp::Le,
        Kind::Ge => BinOp::Ge,
        Kind::Plus => BinOp::Add,
        Kind::Minus => BinOp::Sub,
        Kind::Slash => BinOp::Div,
        Kind::Star => BinOp::Mul,
        _ => return None,
    })
}

/// Целое как у gcsim (strconv.Atoi).
fn atoi(t: &Token) -> Result<i64> {
    t.text.parse::<i64>().map_err(|_| Error {
        line: t.line,
        msg: format!("{} is not an integer", t.text),
    })
}

/// Дробное как у gcsim (strconv.ParseFloat): переполнение — ошибка.
fn atof(t: &Token) -> Result<f64> {
    match t.text.parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        _ => Err(Error {
            line: t.line,
            msg: format!("cannot parse {} to number", t.text),
        }),
    }
}

/// Значение константы при свёртке.
#[derive(Clone, Copy)]
enum Const {
    Int(i64),
    Float(f64),
    Str,
}

impl Const {
    fn truthy(self) -> bool {
        match self {
            Const::Int(i) => i != 0,
            Const::Float(f) => f != 0.0,
            Const::Str => true,
        }
    }
    fn float(self) -> f64 {
        match self {
            Const::Int(i) => i as f64,
            Const::Float(f) => f,
            Const::Str => unreachable!(),
        }
    }
}

fn bool_const(b: bool) -> Const {
    Const::Int(b as i64)
}

/// Значение константного выражения (литералы и операции над ними); None — не константа.
/// Ошибки в подвыражениях всплывают, даже если всё выражение не константа, как у gcsim.
fn const_value(e: &Expr) -> std::result::Result<Option<Const>, String> {
    match e {
        Expr::Int(i) => Ok(Some(Const::Int(*i))),
        Expr::Float(f) => Ok(Some(Const::Float(*f))),
        Expr::Str(_) => Ok(Some(Const::Str)),
        Expr::Unary { op, right } => {
            let Some(r) = const_value(right)? else {
                return Ok(None);
            };
            Ok(Some(match (op, r) {
                (UnOp::Not, r) => bool_const(!r.truthy()),
                (UnOp::Neg, Const::Int(i)) => Const::Int(0i64.wrapping_sub(i)),
                (UnOp::Neg, Const::Float(f)) => Const::Float(0.0 - f),
                (UnOp::Neg, Const::Str) => return Err("invalid unary operator".into()),
            }))
        }
        Expr::Binary { op, left, right } => {
            let l = const_value(left)?;
            let r = const_value(right)?;
            let (Some(l), Some(r)) = (l, r) else {
                return Ok(None);
            };
            if matches!(l, Const::Str) || matches!(r, Const::Str) {
                return Err("invalid binary operator".into());
            }
            let float = matches!(l, Const::Float(_)) || matches!(r, Const::Float(_));
            let arith = |fi: fn(i64, i64) -> i64, ff: fn(f64, f64) -> f64| match (l, r) {
                (Const::Int(a), Const::Int(b)) if !float => Const::Int(fi(a, b)),
                _ => Const::Float(ff(l.float(), r.float())),
            };
            Ok(Some(match op {
                BinOp::Add => arith(i64::wrapping_add, |a, b| a + b),
                BinOp::Sub => arith(i64::wrapping_sub, |a, b| a - b),
                BinOp::Mul => arith(i64::wrapping_mul, |a, b| a * b),
                BinOp::Div => {
                    if matches!(r, Const::Int(0)) {
                        return Err("division by zero".into());
                    }
                    arith(i64::wrapping_div, |a, b| a / b)
                }
                BinOp::Gt => bool_const(l.float() > r.float()),
                BinOp::Ge => bool_const(l.float() >= r.float()),
                BinOp::Lt => bool_const(l.float() < r.float()),
                BinOp::Le => bool_const(l.float() <= r.float()),
                BinOp::Eq => bool_const(l.float() == r.float()),
                BinOp::Ne => bool_const(l.float() != r.float()),
                BinOp::And => bool_const(l.truthy() && r.truthy()),
                BinOp::Or => bool_const(l.truthy() || r.truthy()),
            }))
        }
        _ => Ok(None),
    }
}

/// Значение константной операции (для исполнения программы): целое или дробное.
pub(crate) fn eval_const(e: &Expr) -> std::result::Result<Expr, String> {
    match const_value(e)? {
        Some(Const::Int(i)) => Ok(Expr::Int(i)),
        Some(Const::Float(f)) => Ok(Expr::Float(f)),
        _ => unreachable!("operation does not give a number"),
    }
}

/// Свёртка: константная операция заменяется значением, иначе выражение остаётся как было.
fn fold(e: Expr, line: usize) -> Result<Expr> {
    if !matches!(e, Expr::Unary { .. } | Expr::Binary { .. }) {
        return Ok(e);
    }
    match const_value(&e).map_err(|msg| Error { line, msg })? {
        Some(Const::Int(i)) => Ok(Expr::Int(i)),
        Some(Const::Float(f)) => Ok(Expr::Float(f)),
        // Унарная и бинарная операции не дают строку.
        Some(Const::Str) => unreachable!(),
        None => Ok(e),
    }
}

/// Параметры `type=имя[...]` у цели.
struct TargetParams {
    hp_mult: f64,
    particles: bool,
}

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
    cfg: Config,
    prog: Block,
    cur: usize,
}

impl Parser {
    pub fn new(src: &str) -> Result<Parser> {
        Ok(Parser {
            toks: lex(src)?,
            pos: 0,
            cfg: Config::default(),
            prog: Block::default(),
            cur: 0,
        })
    }

    // Поток лексем.

    fn next(&mut self) -> Token {
        let t = self.toks[self.pos.min(self.toks.len() - 1)].clone();
        self.pos += 1;
        t
    }
    fn backup(&mut self) {
        self.pos -= 1;
    }
    fn peek(&self) -> &Token {
        &self.toks[self.pos.min(self.toks.len() - 1)]
    }
    fn peek2(&self) -> &Token {
        &self.toks[(self.pos + 1).min(self.toks.len() - 1)]
    }
    fn err<T>(&self, t: &Token, msg: impl Into<String>) -> Result<T> {
        Err(Error {
            line: t.line,
            msg: msg.into(),
        })
    }
    /// Следующая лексема должна быть этого вида (значение внутри вида не важно).
    fn expect(&mut self, k: Kind, what: &str) -> Result<Token> {
        let t = self.next();
        if discriminant(&t.kind) != discriminant(&k) {
            return self.err(&t, format!("expecting {what}, got {}", t.text));
        }
        Ok(t)
    }
    fn expect_number(&mut self) -> Result<Token> {
        self.expect(Kind::Assign, "=")?;
        self.expect(Kind::Number, "number")
    }

    // Строки описания.

    pub fn parse(mut self) -> Result<(Config, Block)> {
        loop {
            let t = self.peek().clone();
            match &t.kind {
                Kind::Char(key) => {
                    self.next();
                    if matches!(self.peek().kind, Kind::Action(_)) {
                        self.backup();
                        let s = self.statement()?;
                        self.prog.0.push(s);
                    } else {
                        self.select_char(key, &t)?;
                        self.character()?;
                    }
                }
                Kind::Kw(Kw::Active) => {
                    self.next();
                    let c = self.next();
                    let Kind::Char(key) = c.kind else {
                        return self
                            .err(&c, format!("setting active char: invalid char {}", c.text));
                    };
                    self.cfg.initial_char = key;
                    self.expect(Kind::Semi, "; after active <char>")?;
                }
                Kind::Kw(Kw::Target) => {
                    self.next();
                    self.target()?;
                }
                Kind::Kw(Kw::Energy) => {
                    self.next();
                    self.energy()?;
                }
                Kind::Kw(Kw::Hurt) => {
                    self.next();
                    self.hurt()?;
                }
                Kind::Kw(Kw::Options) => {
                    self.next();
                    self.options()?;
                }
                Kind::Eof => break,
                Kind::Action(_) => return self.err(&t, "unexpected line starts with an action"),
                _ => {
                    let s = self.statement()?;
                    self.prog.0.push(s);
                }
            }
        }
        self.finish();
        Ok((self.cfg, self.prog))
    }

    /// Проверки после разбора: gcsim не запускает конфиг с такими ошибками.
    fn finish(&mut self) {
        let c = &mut self.cfg;
        if c.characters.len() > 4 {
            c.errors.push(format!(
                "config contains a total of {} characters; cannot exceed 4",
                c.characters.len()
            ));
        }
        if c.initial_char.is_empty() {
            c.errors.push("config does not contain active char".into());
        }
        let mut found = false;
        for ch in &c.characters {
            found |= ch.key == c.initial_char;
            if ch.sets.values().sum::<i64>() > 5 {
                c.errors.push(format!(
                    "character {} has more than 5 total set items",
                    ch.key
                ));
            }
        }
        if !found && !c.initial_char.is_empty() {
            c.errors
                .push(format!("active char {} not found in team", c.initial_char));
        }
        if c.targets.is_empty() {
            c.errors.push("config does not contain any targets".into());
        }
        for t in &mut c.targets {
            if t.pos[2] == 0.0 {
                t.pos[2] = 1.0;
            }
        }
        if c.settings.damage_mode {
            for (i, t) in c.targets.iter().enumerate() {
                if t.hp == 0.0 {
                    c.errors.push(format!(
                        "damage mode is activated; target #{} does not have hp set",
                        i + 1
                    ));
                }
            }
        }
    }

    fn select_char(&mut self, key: &str, t: &Token) -> Result<()> {
        if let Some(i) = self.cfg.characters.iter().position(|c| c.key == key) {
            self.cur = i;
            return Ok(());
        }
        let Some(&element) = TABLES.char_elements.get(key) else {
            return self.err(t, format!("no data for character {key}"));
        };
        self.cfg
            .characters
            .push(Character::new(key.to_string(), element));
        self.cur = self.cfg.characters.len() - 1;
        Ok(())
    }

    fn character(&mut self) -> Result<()> {
        let t = self.next();
        match t.kind {
            Kind::Kw(Kw::Char) => self.char_details(),
            Kind::Kw(Kw::Add) => {
                let t = self.next();
                match t.kind {
                    Kind::Kw(Kw::Weapon) => self.add_weapon(),
                    Kind::Kw(Kw::Set) => self.add_set(),
                    Kind::Kw(Kw::Stats) => self.add_stats(),
                    _ => self.err(
                        &t,
                        format!("unexpected token after <character> add: {}", t.text),
                    ),
                }
            }
            _ => self.err(
                &t,
                format!("unexpected token after <character>: {}", t.text),
            ),
        }
    }

    /// `lvl=A/B`.
    fn level(&mut self) -> Result<(i64, i64)> {
        let base = atoi(&self.expect_number()?)?;
        self.expect(Kind::Slash, "/ separator for lvl")?;
        let t = self.expect(Kind::Number, "number for max lvl")?;
        let max = atoi(&t)?;
        if max < base {
            return self.err(
                &t,
                format!("max level {max} cannot be less than base level {base}"),
            );
        }
        Ok((base, max))
    }

    /// `+params=[k=v,...]` после `+`: значения — числа, дробные дают 0 (особенность gcsim).
    fn plus_params(&mut self) -> Result<BTreeMap<String, i64>> {
        let t = self.next();
        if !matches!(t.kind, Kind::Kw(Kw::Params)) {
            return self.err(&t, format!("unexpected token after +: {}", t.text));
        }
        self.expect(Kind::Assign, "=")?;
        self.expect(Kind::LBrack, "[")?;
        self.backup();
        self.int_map()
    }

    fn int_map(&mut self) -> Result<BTreeMap<String, i64>> {
        let mut r = BTreeMap::new();
        if !matches!(self.peek().kind, Kind::LBrack) {
            return Ok(r);
        }
        let line = self.peek().line;
        for (k, v) in self.map_fields()? {
            let v = match v {
                Expr::Int(i) => i,
                Expr::Float(_) => 0,
                _ => {
                    return Err(Error {
                        line,
                        msg: "expected number in the map".into(),
                    });
                }
            };
            r.insert(k, v);
        }
        Ok(r)
    }

    fn char_details(&mut self) -> Result<()> {
        loop {
            let t = self.next();
            match t.kind {
                Kind::Eof => return self.err(&t, "unexpected end of line while parsing character"),
                Kind::Kw(Kw::Lvl) => {
                    let (b, m) = self.level()?;
                    let c = &mut self.cfg.characters[self.cur];
                    c.level = b;
                    c.max_level = m;
                }
                Kind::Kw(Kw::Cons) => {
                    let v = atoi(&self.expect_number()?)?;
                    self.cfg.characters[self.cur].cons = v;
                }
                Kind::Kw(Kw::Talent) => {
                    let a = atoi(&self.expect_number()?)?;
                    self.expect(Kind::Comma, ",")?;
                    let s = atoi(&self.expect(Kind::Number, "number")?)?;
                    self.expect(Kind::Comma, ",")?;
                    let b = atoi(&self.expect(Kind::Number, "number")?)?;
                    self.cfg.characters[self.cur].talents = [a, s, b];
                }
                Kind::Plus => {
                    let p = self.plus_params()?;
                    self.cfg.characters[self.cur].params = p;
                }
                Kind::Semi => return Ok(()),
                // Остальное gcsim молча пропускает.
                _ => {}
            }
        }
    }

    /// `="имя"`: кавычки снимаются.
    fn quoted_name(&mut self) -> Result<(String, Token)> {
        self.expect(Kind::Assign, "=")?;
        let t = self.expect(Kind::Str, "string")?;
        let s = t.text.strip_prefix('"').unwrap_or(&t.text);
        let s = s.strip_suffix('"').unwrap_or(s).to_string();
        Ok((s, t))
    }

    fn add_weapon(&mut self) -> Result<()> {
        let (name, t) = self.quoted_name()?;
        let Some(key) = TABLES.weapons.get(&name) else {
            return self.err(&t, format!("invalid weapon {name}"));
        };
        self.cfg.characters[self.cur].weapon.key = key.clone();
        let (mut lvl_ok, mut refine_ok) = (false, false);
        loop {
            let t = self.next();
            match t.kind {
                Kind::Eof => {
                    return self.err(
                        &t,
                        "unexpected end of line while parsing character add weapon",
                    );
                }
                Kind::Kw(Kw::Lvl) => {
                    let (b, m) = self.level()?;
                    let w = &mut self.cfg.characters[self.cur].weapon;
                    w.level = b;
                    w.max_level = m;
                    lvl_ok = true;
                }
                Kind::Kw(Kw::Refine) => {
                    let v = atoi(&self.expect_number()?)?;
                    self.cfg.characters[self.cur].weapon.refine = v;
                    refine_ok = true;
                }
                Kind::Plus => {
                    let p = self.plus_params()?;
                    self.cfg.characters[self.cur].weapon.params = p;
                }
                Kind::Semi => {
                    if !lvl_ok {
                        return self.err(&t, format!("weapon {name} missing lvl"));
                    }
                    if !refine_ok {
                        return self.err(&t, format!("weapon {name} missing refine"));
                    }
                    return Ok(());
                }
                _ => {
                    return self.err(
                        &t,
                        format!("unrecognized token parsing add weapon: {}", t.text),
                    );
                }
            }
        }
    }

    fn add_set(&mut self) -> Result<()> {
        let (name, t) = self.quoted_name()?;
        let Some(key) = TABLES.sets.get(&name).cloned() else {
            return self.err(&t, format!("invalid set {name}"));
        };
        let mut count = 0;
        loop {
            let t = self.next();
            match t.kind {
                Kind::Eof => {
                    return self.err(&t, "unexpected end of line while parsing character add set");
                }
                Kind::Kw(Kw::Count) => count = atoi(&self.expect_number()?)?,
                Kind::Plus => {
                    let p = self.plus_params()?;
                    self.cfg.characters[self.cur]
                        .set_params
                        .insert(key.clone(), p);
                }
                Kind::Semi => {
                    self.cfg.characters[self.cur].sets.insert(key, count);
                    return Ok(());
                }
                _ => return self.err(&t, format!("unexpected token in parsing sets: {}", t.text)),
            }
        }
    }

    /// Число-константа: выражение, свёрнутое в число.
    fn float_const(&mut self) -> Result<f64> {
        let line = self.peek().line;
        match self.expr(LOWEST)? {
            Expr::Int(i) => Ok(i as f64),
            Expr::Float(f) => Ok(f),
            _ => Err(Error {
                line,
                msg: "expecting number".into(),
            }),
        }
    }

    fn add_stats(&mut self) -> Result<()> {
        let mut line = [0.0; super::names::STATS.len()];
        let mut react: BTreeMap<&'static str, f64> = BTreeMap::new();
        let mut label = String::new();
        loop {
            let t = self.next();
            match t.kind {
                Kind::Eof => {
                    return self.err(
                        &t,
                        "unexpected end of line while parsing character add stats",
                    );
                }
                Kind::Stat(s) => {
                    self.expect(Kind::Assign, "=")?;
                    line[s.0 as usize] += self.float_const()?;
                }
                Kind::React(r) => {
                    self.expect(Kind::Assign, "=")?;
                    let v = self.float_const()?;
                    *react.entry(r).or_insert(0.0) += v;
                }
                Kind::Kw(Kw::Label) => {
                    self.expect(Kind::Assign, "=")?;
                    label = self.expect(Kind::Ident, "identifier")?.text;
                }
                Kind::Semi => {
                    let c = &mut self.cfg.characters[self.cur];
                    let m = c
                        .stats_by_label
                        .entry(label)
                        .or_insert([0.0; super::names::STATS.len()]);
                    for (i, v) in line.iter().enumerate() {
                        c.stats[i] += v;
                        m[i] += v;
                    }
                    for (r, v) in react {
                        *c.react_bonus.entry(r).or_insert(0.0) += v;
                    }
                    return Ok(());
                }
                Kind::Ident if t.text == "random" => return self.random_stats(),
                _ => {
                    return self.err(
                        &t,
                        format!("unrecognized token parsing add stats: {}", t.text),
                    );
                }
            }
        }
    }

    fn random_stats(&mut self) -> Result<()> {
        let (mut rarity, mut sand, mut goblet, mut circlet) = (5, None, None, None);
        loop {
            let t = self.next();
            match &t.kind {
                Kind::Eof => {
                    return self.err(&t, "unexpected end of line while parsing add stats random");
                }
                Kind::Semi => {
                    let st = |s: &str| Stat::from_name(s).unwrap();
                    let ok = |v: Option<Stat>, allowed: &[&str]| {
                        v.is_some_and(|v| allowed.iter().any(|a| st(a) == v))
                    };
                    if rarity != 5 {
                        return self.err(&t, format!("unsupported rarity: {rarity}"));
                    }
                    let (Some(s), Some(g), Some(c)) = (sand, goblet, circlet) else {
                        return self.err(&t, "main stat not specified");
                    };
                    if !ok(sand, &["hp%", "atk%", "def%", "em", "er"])
                        || !ok(
                            goblet,
                            &[
                                "hp%", "atk%", "def%", "em", "pyro%", "hydro%", "cryo%",
                                "electro%", "anemo%", "geo%", "dendro%", "phys%",
                            ],
                        )
                        || !ok(circlet, &["hp%", "atk%", "def%", "em", "cr", "cd", "heal"])
                    {
                        return self.err(&t, "not a valid main stat");
                    }
                    self.cfg.characters[self.cur].random_substats =
                        Some(super::config::RandomSubstats {
                            rarity,
                            sand: s,
                            goblet: g,
                            circlet: c,
                        });
                    return Ok(());
                }
                Kind::Ident => match t.text.as_str() {
                    "rarity" => rarity = atoi(&self.expect_number()?)?,
                    "sand" | "goblet" | "circlet" => {
                        self.expect(Kind::Assign, "=")?;
                        let x = self.next();
                        let Kind::Stat(s) = x.kind else {
                            return self.err(&x, format!("expecting stat, got {}", x.text));
                        };
                        match t.text.as_str() {
                            "sand" => sand = Some(s),
                            "goblet" => goblet = Some(s),
                            _ => circlet = Some(s),
                        }
                    }
                    _ => {
                        return self.err(
                            &t,
                            format!("unrecognized token parsing add stats random: {}", t.text),
                        );
                    }
                },
                _ => {
                    return self.err(
                        &t,
                        format!("unrecognized token parsing add stats random: {}", t.text),
                    );
                }
            }
        }
    }

    fn target(&mut self) -> Result<()> {
        let mut r = Target::default();
        loop {
            let t = self.next();
            match &t.kind {
                Kind::Eof => return self.err(&t, "unexpected end of line while parsing target"),
                Kind::Ident => match t.text.as_str() {
                    "pos" => {
                        self.expect(Kind::Assign, "=")?;
                        let x = self.float_const()?;
                        self.expect(Kind::Comma, ",")?;
                        let y = self.float_const()?;
                        r.pos[0] = x;
                        r.pos[1] = y;
                    }
                    "radius" => r.pos[2] = atof(&self.expect_number()?)?,
                    "type" => {
                        self.expect(Kind::Assign, "=")?;
                        let name = self.expect(Kind::Ident, "identifier")?;
                        let params = self.target_params()?;
                        configure_target(&mut r, &name, params)?;
                        self.cfg.settings.damage_mode = true;
                    }
                    "freeze_resist" => {
                        self.expect(Kind::Assign, "=")?;
                        r.freeze_resist = self.float_const()?;
                        r.modified = true;
                    }
                    _ => return self.err(&t, format!("<target> bad token {}", t.text)),
                },
                Kind::Kw(Kw::Lvl) => r.level = atoi(&self.expect_number()?)?,
                Kind::Stat(s) => {
                    if s.name() != "hp" {
                        return self.err(&t, format!("<target> bad token {}", t.text));
                    }
                    r.hp = atof(&self.expect_number()?)?;
                    self.cfg.settings.damage_mode = true;
                    r.modified = true;
                }
                Kind::Kw(Kw::Resist) => {
                    self.expect(Kind::Assign, "=")?;
                    let v = self.float_const()?;
                    for e in RESIST_ELEMENTS {
                        *r.resist.entry(e).or_insert(0.0) += v;
                    }
                    r.modified = true;
                }
                Kind::Kw(Kw::ParticleThreshold) => {
                    r.particle_threshold = atof(&self.expect_number()?)?;
                    r.hp_drops.clear();
                    r.particle_element = Element::None;
                    r.modified = true;
                }
                Kind::Kw(Kw::ParticleDropCount) => {
                    r.particle_drop_count = atof(&self.expect_number()?)?;
                    r.modified = true;
                }
                Kind::Kw(Kw::ParticleElement) => {
                    self.expect(Kind::Assign, "=")?;
                    let x = self.next();
                    let Kind::Element(e) = x.kind else {
                        return self.err(&x, format!("expecting element, got {}", x.text));
                    };
                    r.particle_element = e;
                    r.modified = true;
                }
                Kind::Element(e) => {
                    let e = *e;
                    self.expect(Kind::Assign, "=")?;
                    let v = self.float_const()?;
                    *r.resist.entry(e).or_insert(0.0) += v;
                    r.modified = true;
                }
                Kind::Semi => {
                    self.cfg.targets.push(r);
                    return Ok(());
                }
                _ => return self.err(&t, format!("<target> bad token {}", t.text)),
            }
        }
    }

    fn target_params(&mut self) -> Result<TargetParams> {
        let mut p = TargetParams {
            hp_mult: 0.0,
            particles: true,
        };
        if !matches!(self.peek().kind, Kind::LBrack) {
            return Ok(p);
        }
        self.next();
        loop {
            let k = self.expect(Kind::Ident, "identifier")?;
            let v = self.expect_number()?;
            match k.text.as_str() {
                "hp_mult" => p.hp_mult = atof(&v)?,
                "particles" => p.particles = atoi(&v)? != 0,
                _ => {}
            }
            let t = self.next();
            match t.kind {
                Kind::RBrack => return Ok(p),
                Kind::Comma => {}
                _ => return self.err(&t, format!("bad token {}", t.text)),
            }
        }
    }

    fn energy(&mut self) -> Result<()> {
        let t = self.next();
        let once = match (&t.kind, t.text.as_str()) {
            (Kind::Ident, "once") => true,
            (Kind::Ident, "every") => false,
            (Kind::Semi, _) => return Ok(()),
            _ => return self.err(&t, format!("unrecognized option specified: {}", t.text)),
        };
        let e = &mut self.cfg.energy;
        e.active = true;
        e.once = once;
        loop {
            let t = self.next();
            match (&t.kind, t.text.as_str()) {
                (Kind::Eof, _) => {
                    return self.err(&t, "unexpected end of line while parsing energy event");
                }
                (Kind::Ident, "interval") => {
                    self.cfg.energy.start = atoi(&self.expect_number()?)?;
                    if !once {
                        self.expect(Kind::Comma, ",")?;
                        self.cfg.energy.end = atoi(&self.expect(Kind::Number, "number")?)?;
                    }
                }
                (Kind::Ident, "amount") => self.cfg.energy.amount = atoi(&self.expect_number()?)?,
                (Kind::Semi, _) => return Ok(()),
                _ => {
                    return self.err(
                        &t,
                        format!("unrecognized energy event specified: {}", t.text),
                    );
                }
            }
        }
    }

    fn hurt(&mut self) -> Result<()> {
        let t = self.next();
        let once = match (&t.kind, t.text.as_str()) {
            (Kind::Ident, "once") => true,
            (Kind::Ident, "every") => false,
            (Kind::Semi, _) => return Ok(()),
            _ => return self.err(&t, format!("unrecognized option specified: {}", t.text)),
        };
        let h = &mut self.cfg.hurt;
        h.active = true;
        h.once = once;
        h.element = Element::None;
        loop {
            let t = self.next();
            match (&t.kind, t.text.as_str()) {
                (Kind::Eof, _) => {
                    return self.err(&t, "unexpected end of line while parsing hurt event");
                }
                (Kind::Ident, "interval") => {
                    self.cfg.hurt.start = atoi(&self.expect_number()?)?;
                    if !once {
                        self.expect(Kind::Comma, ",")?;
                        self.cfg.hurt.end = atoi(&self.expect(Kind::Number, "number")?)?;
                    }
                }
                (Kind::Ident, "amount") => {
                    let min = atof(&self.expect_number()?)?;
                    self.expect(Kind::Comma, ",")?;
                    let max = atof(&self.expect(Kind::Number, "number")?)?;
                    self.cfg.hurt.min = min;
                    self.cfg.hurt.max = max;
                }
                (Kind::Ident, "element") => {
                    self.expect(Kind::Assign, "=")?;
                    let x = self.next();
                    let Kind::Element(e) = x.kind else {
                        return self.err(&x, format!("<hurt> bad token {}", x.text));
                    };
                    self.cfg.hurt.element = e;
                }
                (Kind::Semi, _) => return Ok(()),
                _ => return self.err(&t, format!("unrecognized hurt event specified: {}", t.text)),
            }
        }
    }

    fn options(&mut self) -> Result<()> {
        loop {
            let t = self.next();
            match t.kind {
                Kind::Eof => return self.err(&t, "unexpected end of line while parsing options"),
                Kind::Semi => return Ok(()),
                Kind::Ident => {}
                _ => {
                    return self.err(
                        &t,
                        format!("unrecognized token parsing options: {}", t.text),
                    );
                }
            }
            let bool_value = |p: &mut Parser| -> Result<bool> {
                p.expect(Kind::Assign, "=")?;
                Ok(p.expect(Kind::Bool, "bool")?.text == "true")
            };
            match t.text.as_str() {
                "debug" => {
                    bool_value(self)?;
                }
                "defhalt" => self.cfg.settings.defhalt = bool_value(self)?,
                "hitlag" => self.cfg.settings.hitlag = bool_value(self)?,
                "ignore_burst_energy" => self.cfg.settings.ignore_burst_energy = bool_value(self)?,
                "iteration" => self.cfg.settings.iterations = atoi(&self.expect_number()?)?,
                "duration" => self.cfg.settings.duration = atof(&self.expect_number()?)?,
                "workers" => self.cfg.settings.workers = atoi(&self.expect_number()?)?,
                "game" => {
                    let (name, t) = self.quoted_name()?;
                    self.cfg.settings.game = match name.parse() {
                        Ok(g) => Some(g),
                        Err(e) => return self.err(&t, e),
                    };
                }
                "mode" => {
                    self.expect(Kind::Assign, "=")?;
                    self.expect(Kind::Ident, "identifier")?;
                }
                "frame_defaults" => {
                    self.expect(Kind::Assign, "=")?;
                    let v = self.expect(Kind::Ident, "identifier")?;
                    if v.text != "human" {
                        return self.err(
                            &v,
                            format!(
                                "unrecognized option for frame_defaults specified: {}",
                                v.text
                            ),
                        );
                    }
                    let d = &mut self.cfg.settings.delays;
                    d.swap = 8;
                    d.attack = 5;
                    d.charge = 5;
                    d.skill = 5;
                    d.burst = 5;
                    d.dash = 5;
                    d.jump = 5;
                    d.aim = 5;
                }
                name => {
                    let v = match name {
                        "swap_delay" | "attack_delay" | "charge_delay" | "skill_delay"
                        | "burst_delay" | "jump_delay" | "dash_delay" | "aim_delay" => {
                            atoi(&self.expect_number()?)?
                        }
                        _ => return self.err(&t, format!("unrecognized option specified: {name}")),
                    };
                    let d = &mut self.cfg.settings.delays;
                    *match name {
                        "swap_delay" => &mut d.swap,
                        "attack_delay" => &mut d.attack,
                        "charge_delay" => &mut d.charge,
                        "skill_delay" => &mut d.skill,
                        "burst_delay" => &mut d.burst,
                        "jump_delay" => &mut d.jump,
                        "dash_delay" => &mut d.dash,
                        _ => &mut d.aim,
                    } = v;
                }
            }
        }
    }

    // Программа.

    fn statement(&mut self) -> Result<Stmt> {
        let t = self.peek().clone();
        let (s, semi) = match &t.kind {
            Kind::Kw(Kw::Break | Kw::Continue | Kw::Fallthrough) => {
                self.next();
                let s = match t.kind {
                    Kind::Kw(Kw::Break) => Stmt::Break,
                    Kind::Kw(Kw::Continue) => Stmt::Continue,
                    _ => Stmt::Fallthrough,
                };
                (s, true)
            }
            Kind::Kw(Kw::Let) => (self.let_stmt()?, true),
            Kind::Char(_) => (self.action()?, true),
            Kind::Kw(Kw::Return) => {
                self.next();
                (Stmt::Return(self.expr(LOWEST)?), true)
            }
            Kind::Kw(Kw::If) => (self.if_stmt()?, false),
            Kind::Kw(Kw::Switch) => (self.switch()?, false),
            Kind::Kw(Kw::Fn) => {
                self.next();
                let name = self.expect(Kind::Ident, "identifier after fn")?.text;
                (
                    Stmt::Fn {
                        name,
                        func: self.func()?,
                    },
                    false,
                )
            }
            Kind::Kw(Kw::While) => {
                self.next();
                let cond = self.expr(LOWEST)?;
                self.need_brace("while")?;
                (
                    Stmt::While {
                        cond,
                        body: self.block()?,
                    },
                    false,
                )
            }
            Kind::Kw(Kw::For) => (self.for_stmt()?, false),
            Kind::LBrace => (Stmt::Block(self.block()?), false),
            Kind::Ident if matches!(self.peek2().kind, Kind::Assign) => (self.assign()?, true),
            _ => (Stmt::Expr(self.expr(LOWEST)?), true),
        };
        if semi {
            self.expect(Kind::Semi, "; at end of statement")?;
        }
        Ok(s)
    }

    fn need_brace(&self, after: &str) -> Result<()> {
        let t = self.peek();
        if !matches!(t.kind, Kind::LBrace) {
            return self.err(t, format!("expecting {{ after {after}, got {}", t.text));
        }
        Ok(())
    }

    fn assign(&mut self) -> Result<Stmt> {
        let name = self.expect(Kind::Ident, "identifier")?.text;
        self.expect(Kind::Assign, "=")?;
        Ok(Stmt::Assign {
            name,
            val: self.expr(LOWEST)?,
        })
    }

    fn let_stmt(&mut self) -> Result<Stmt> {
        self.next();
        let name = self.expect(Kind::Ident, "identifier after let")?.text;
        let ty = if matches!(self.peek().kind, Kind::Assign) {
            Type::Number
        } else {
            self.typing()?
        };
        self.expect(Kind::Assign, "= in let statement")?;
        Ok(Stmt::Let {
            name,
            ty,
            val: self.expr(LOWEST)?,
        })
    }

    fn if_stmt(&mut self) -> Result<Stmt> {
        self.next();
        let cond = self.expr(LOWEST)?;
        self.need_brace("if")?;
        let then = self.block()?;
        if !matches!(self.peek().kind, Kind::Kw(Kw::Else)) {
            return Ok(Stmt::If {
                cond,
                then,
                els: None,
            });
        }
        let t = self.next();
        let els = self.statement()?;
        if !matches!(els, Stmt::If { .. } | Stmt::Block(_)) {
            return self.err(&t, "expecting either if or normal block after else");
        }
        Ok(Stmt::If {
            cond,
            then,
            els: Some(Box::new(els)),
        })
    }

    fn switch(&mut self) -> Result<Stmt> {
        self.next();
        let cond = if matches!(self.peek().kind, Kind::LBrace) {
            None
        } else {
            Some(self.expr(LOWEST)?)
        };
        self.expect(Kind::LBrace, "{ after switch")?;
        let (mut cases, mut default) = (Vec::new(), None);
        loop {
            let t = self.next();
            match t.kind {
                Kind::RBrace => break,
                Kind::Kw(Kw::Case) => {
                    let c = self.expr(LOWEST)?;
                    if !matches!(self.peek().kind, Kind::Colon) {
                        return self.err(&t, "expecting : after case");
                    }
                    cases.push((c, self.case_body()?));
                }
                Kind::Kw(Kw::Default) => {
                    if !matches!(self.peek().kind, Kind::Colon) {
                        return self.err(&t, "expecting : after default");
                    }
                    default = Some(self.case_body()?);
                }
                _ => {
                    return self.err(
                        &t,
                        format!("expecting case or default token, got {}", t.text),
                    );
                }
            }
        }
        Ok(Stmt::Switch {
            cond,
            cases,
            default,
        })
    }

    /// Проверка внутри блока: за именем персонажа должно идти действие.
    fn check_char_action(&self) -> Result<()> {
        if matches!(self.peek().kind, Kind::Char(_))
            && !matches!(self.peek2().kind, Kind::Action(_))
        {
            let t = self.peek2();
            return self.err(
                t,
                format!("expecting action after character token, got {}", t.text),
            );
        }
        Ok(())
    }

    fn case_body(&mut self) -> Result<Block> {
        self.next(); // :
        let mut b = Block::default();
        loop {
            self.check_char_action()?;
            match self.peek().kind {
                Kind::Kw(Kw::Default | Kw::Case) | Kind::RBrace => return Ok(b),
                Kind::Eof => return self.err(self.peek(), "reached end of file without closing }"),
                _ => {}
            }
            b.0.push(self.statement()?);
        }
    }

    fn block(&mut self) -> Result<Block> {
        self.expect(Kind::LBrace, "{")?;
        let mut b = Block::default();
        loop {
            self.check_char_action()?;
            match self.peek().kind {
                Kind::RBrace => {
                    self.next();
                    return Ok(b);
                }
                Kind::Eof => return self.err(self.peek(), "reached end of file without closing }"),
                _ => {}
            }
            b.0.push(self.statement()?);
        }
    }

    fn for_stmt(&mut self) -> Result<Stmt> {
        self.next();
        if matches!(self.peek().kind, Kind::LBrace) {
            return Ok(Stmt::For {
                init: None,
                cond: None,
                post: None,
                body: self.block()?,
            });
        }
        let mut init = None;
        let decl = match self.peek().kind {
            Kind::Kw(Kw::Let) => true,
            Kind::Ident => matches!(self.peek2().kind, Kind::Assign),
            _ => false,
        };
        if decl {
            let s = if matches!(self.peek().kind, Kind::Kw(Kw::Let)) {
                self.let_stmt()?
            } else {
                self.assign()?
            };
            init = Some(Box::new(s));
            self.expect(Kind::Semi, "; after statement")?;
        }
        let cond = Some(self.expr(LOWEST)?);
        let mut post = None;
        if matches!(self.peek().kind, Kind::Semi) {
            self.next();
            if !matches!(self.peek().kind, Kind::LBrace) {
                post = Some(Box::new(self.assign()?));
            }
        }
        self.need_brace("for")?;
        Ok(Stmt::For {
            init,
            cond,
            post,
            body: self.block()?,
        })
    }

    /// Строка действий: `xq skill[k=v]:2, attack;`.
    fn action(&mut self) -> Result<Stmt> {
        let c = self.next();
        let Kind::Char(char) = c.kind.clone() else {
            unreachable!()
        };
        if !matches!(self.peek().kind, Kind::Action(_)) {
            let t = self.peek();
            return self.err(
                t,
                format!("expecting actions for character {}, got {}", c.text, t.text),
            );
        }
        let mut b = Block::default();
        loop {
            let t = self.next();
            match t.kind {
                Kind::Semi => break,
                Kind::Action(action) => {
                    let params = if matches!(self.peek().kind, Kind::LBrack) {
                        self.map_fields()?
                    } else {
                        BTreeMap::new()
                    };
                    let mut count = 1;
                    if matches!(self.peek().kind, Kind::Colon) {
                        self.next();
                        count = atoi(&self.expect(Kind::Number, "a number after :")?)?;
                    }
                    for _ in 0..count {
                        b.0.push(Stmt::Expr(Expr::Action {
                            char: char.clone(),
                            action,
                            params: params.clone(),
                        }));
                    }
                    if !matches!(self.next().kind, Kind::Comma) {
                        self.backup();
                        break;
                    }
                }
                _ => {
                    return self.err(
                        &t,
                        format!("expecting actions for character {}, got {}", c.text, t.text),
                    );
                }
            }
        }
        Ok(Stmt::Block(b))
    }

    fn typing(&mut self) -> Result<Type> {
        let t = self.next();
        match t.kind {
            Kind::Ident => match t.text.as_str() {
                "string" => Ok(Type::String),
                "number" => Ok(Type::Number),
                "map" => Ok(Type::Map),
                _ => self.err(
                    &t,
                    format!("unexpected basic type parsing type info; got {}", t.text),
                ),
            },
            Kind::Kw(Kw::Fn) => {
                self.expect(Kind::LParen, "( after fn")?;
                let mut args = Vec::new();
                if matches!(self.peek().kind, Kind::RParen) {
                    self.next();
                } else {
                    loop {
                        args.push(self.typing()?);
                        let n = self.next();
                        match n.kind {
                            Kind::RParen => break,
                            Kind::Comma => {}
                            _ => {
                                return self.err(
                                    &n,
                                    format!("unexpected token parsing fn type: {}", n.text),
                                );
                            }
                        }
                    }
                }
                let result = self.optional_type()?.unwrap_or(Type::Number);
                Ok(Type::Fn {
                    args,
                    result: Box::new(result),
                })
            }
            _ => self.err(&t, format!("error parsing type info, got {}", t.text)),
        }
    }

    fn optional_type(&mut self) -> Result<Option<Type>> {
        match self.peek().kind {
            Kind::Ident | Kind::Kw(Kw::Fn) => Ok(Some(self.typing()?)),
            _ => Ok(None),
        }
    }

    /// `(аргументы) [тип] {тело}`.
    fn func(&mut self) -> Result<Func> {
        let open = self.peek().clone();
        if !matches!(open.kind, Kind::LParen) {
            return self.err(
                &open,
                format!("expecting ( after identifier, got {}", open.text),
            );
        }
        self.next();
        let mut args: Vec<(String, Type)> = Vec::new();
        loop {
            let n = self.next();
            match n.kind {
                Kind::RParen => break,
                Kind::Ident => {}
                _ => {
                    return self.err(
                        &n,
                        format!("expecting identifier in param list, got {}", n.text),
                    );
                }
            }
            let ty = self.optional_type()?.unwrap_or(Type::Number);
            args.push((n.text.clone(), ty));
            // Запятая между параметрами необязательна (особенность gcsim), но после неё — имя.
            if matches!(self.peek().kind, Kind::Comma) {
                self.next();
                if !matches!(self.peek().kind, Kind::Ident) {
                    return self.err(&n, "expecting another identifier after comma in param list");
                }
            }
        }
        for (i, (a, _)) in args.iter().enumerate() {
            if args[..i].iter().any(|(b, _)| a == b) {
                return self.err(&open, format!("fn contains duplicated param name {a}"));
            }
        }
        let result = if matches!(self.peek().kind, Kind::LBrace) {
            Type::Number
        } else {
            self.typing()?
        };
        Ok(Func {
            args,
            result,
            body: self.block()?,
        })
    }

    /// `[k=v, ...]`; повтор ключа — побеждает последний.
    fn map_fields(&mut self) -> Result<BTreeMap<String, Expr>> {
        self.next(); // [
        let mut m = BTreeMap::new();
        if matches!(self.peek().kind, Kind::RBrack) {
            self.next();
            return Ok(m);
        }
        loop {
            let k = self.expect(Kind::Ident, "identifier in map expression")?;
            self.expect(Kind::Assign, "= after identifier in map expression")?;
            let v = self.expr(LOWEST)?;
            m.insert(k.text, v);
            let t = self.next();
            match t.kind {
                Kind::RBrack => return Ok(m),
                Kind::Comma => {}
                _ => return self.err(&t, format!("bad token in map: {}", t.text)),
            }
        }
    }

    fn expr(&mut self, pre: u8) -> Result<Expr> {
        let t = self.next();
        let mut left = match t.kind {
            Kind::Ident => Expr::Ident(t.text.clone()),
            Kind::Field => {
                let mut path = vec![t.text.trim_matches('.').to_string()];
                while matches!(self.peek().kind, Kind::Field) {
                    path.push(self.next().text.trim_matches('.').to_string());
                }
                Expr::Field(path)
            }
            Kind::Number => match t.text.parse::<i64>() {
                Ok(i) => Expr::Int(i),
                Err(_) => Expr::Float(atof(&t)?),
            },
            Kind::Bool => Expr::Int((t.text == "true") as i64),
            Kind::Str => Expr::Str(t.text.clone()),
            Kind::Kw(Kw::Fn) => Expr::Lambda(self.func()?),
            Kind::Not | Kind::Minus => {
                let op = if t.kind == Kind::Not {
                    UnOp::Not
                } else {
                    UnOp::Neg
                };
                Expr::Unary {
                    op,
                    right: Box::new(self.expr(PREFIX)?),
                }
            }
            Kind::LParen => {
                let e = self.expr(LOWEST)?;
                // gcsim здесь молча даёт пустое выражение; пустое выражение всё равно не
                // вычислить, поэтому — ошибка.
                self.expect(Kind::RParen, ")")?;
                e
            }
            Kind::LBrack => {
                self.backup();
                Expr::Map(self.map_fields()?)
            }
            _ => return self.err(&t, format!("no prefix parse function for {}", t.text)),
        };
        loop {
            let n = self.peek().clone();
            if n.kind == Kind::Semi || pre >= precedence(&n.kind) {
                break;
            }
            if n.kind == Kind::LParen {
                self.next();
                let mut args = Vec::new();
                if matches!(self.peek().kind, Kind::RParen) {
                    self.next();
                } else {
                    args.push(self.expr(LOWEST)?);
                    while matches!(self.peek().kind, Kind::Comma) {
                        self.next();
                        args.push(self.expr(LOWEST)?);
                    }
                    self.expect(Kind::RParen, ") at end of function call")?;
                }
                left = Expr::Call {
                    fun: Box::new(left),
                    args,
                };
                continue;
            }
            let Some(op) = binop(&n.kind) else { break };
            self.next();
            let right = self.expr(precedence(&n.kind))?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        fold(left, t.line)
    }
}

/// `type=имя` у цели: болванка или монстр из данных.
fn configure_target(r: &mut Target, name: &Token, p: TargetParams) -> Result<()> {
    let err = |msg: String| {
        Err(Error {
            line: name.line,
            msg,
        })
    };
    if !(1..=100).contains(&r.level) {
        return err("invalid target level: must be between 1 and 100".into());
    }
    if name.text == "dummy" {
        r.modified = true;
        r.particle_threshold = 0.0;
        r.particle_drop_count = 0.0;
        r.particle_element = Element::None;
        r.hp_drops.clear();
        r.hp = 562949953421311.0;
        for e in RESIST_ELEMENTS {
            r.resist.insert(e, 0.1);
        }
        return Ok(());
    }
    let Some(m) = TABLES.monsters.get(&name.text) else {
        return err(format!("invalid target name `{}`", name.text));
    };
    let Some(curve) = TABLES.hp_curves.get(&m.hp_curve) else {
        return err(format!("no hp curve {} for {}", m.hp_curve, name.text));
    };
    let mut t = Target {
        level: r.level,
        pos: r.pos,
        resist: m.resist.iter().copied().collect(),
        freeze_resist: m.freeze_resist,
        hp_drops: m.hp_drops.clone(),
        hp_base: m.base_hp,
        hp_curve: m.hp_curve.clone(),
        monster_id: m.id,
        monster_name: m.key.clone(),
        ..Target::default()
    };
    t.hp = t.hp_base * curve[(t.level - 1) as usize];
    t.hp *= if p.hp_mult != 0.0 { p.hp_mult } else { 2.5 };
    if !p.particles {
        t.particle_threshold = r.particle_threshold;
        t.particle_drop_count = r.particle_drop_count;
        t.particle_element = r.particle_element;
        t.hp_drops.clear();
    }
    *r = t;
    Ok(())
}
