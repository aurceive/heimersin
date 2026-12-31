//! Исполнение программы gcsl, как у gcsim: программа идёт до действия; действие уходит в бой,
//! и бой идёт до места, где ему нужно следующее. Бой кончился — программа останавливается.
//! Значения, области видимости и проверки — те же, что у gcsim, в том числе его странности:
//! `return` внутри цикла цикл не прерывает, ошибки в `init` и `post` у `for` молча пропускаются,
//! `&&` и `||` вычисляют обе стороны.
//!
//! Программа переводится в байткод ([`Code`]); исполняет его [`Vm`] с явным состоянием: стек
//! значений, кадры вызовов, арена окружений. Состояние программы — данные: его можно копировать
//! посреди боя и сравнивать в каноническом виде. Недостижимые окружения убирает сборка мусора.

use crate::num::Real;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use super::character::Value;
use super::data::{Canon, Words};
use super::event::{Args, Ev};
use super::geom::pt;
use super::mods::{self, Kind};
use super::run::{ActionEval, Place, Step};
use super::types::{Action, AuraMod, Element, Params, TargetRef, ZERO_DUR};
use super::{Sim, SimResult};
use crate::gcsl::ast::{BinOp, Block, Expr, Func, Stmt, Type, UnOp};
use crate::gcsl::names::{self, STATS, TABLES};

type R<T> = Result<T, String>;

#[derive(Clone, Copy)]
struct Num {
    i: i64,
    f: f64,
    float: bool,
}

crate::canon_struct!(Num { i, f, float });

impl Num {
    fn int(i: i64) -> Num {
        Num { i, f: 0.0, float: false }
    }
    fn float(f: f64) -> Num {
        Num { i: 0, f, float: true }
    }
    fn truthy(self) -> bool {
        if self.float { self.f != 0.0 } else { self.i != 0 }
    }
    fn to_f(self) -> f64 {
        if self.float { self.f } else { self.i as f64 }
    }
    /// Как `int64(float)` в Go (за пределами диапазона — как на amd64).
    fn to_i(self) -> i64 {
        if self.float { go_f2i(self.f) } else { self.i }
    }
}

fn go_f2i(f: f64) -> i64 {
    if f.is_nan() || f >= 9.223372036854775807e18 || f < -9.223372036854775808e18 {
        i64::MIN
    } else {
        f as i64
    }
}

fn bton(b: bool) -> Num {
    if b { Num { i: 1, f: 1.0, float: false } } else { Num::int(0) }
}

/// Управляющее слово, вышедшее из тела функции (у gcsim — ошибка с его именем).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ctrl {
    Break,
    Continue,
    Fallthrough,
}

impl Ctrl {
    fn name(self) -> &'static str {
        match self {
            Ctrl::Break => "break",
            Ctrl::Continue => "continue",
            Ctrl::Fallthrough => "fallthrough",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Bif {
    F,
    Rand,
    RandNorm,
    Print,
    Wait,
    Delay,
    Type,
    ExecuteAction,
    SetTargetPos,
    SetPlayerPos,
    SetDefaultTarget,
    SetSwapIcd,
    SetParticleDelay,
    KillTarget,
    IsTargetDead,
    PickUpCrystallize,
    SetStartingVerdantDew,
    Movement,
    Sin,
    Cos,
    Asin,
    Acos,
    IsEven,
    SetOnTick,
}

crate::canon_enum!(Bif);

const BIFS: [(&str, Bif); 25] = [
    ("f", Bif::F),
    ("rand", Bif::Rand),
    ("randnorm", Bif::RandNorm),
    ("print", Bif::Print),
    ("wait", Bif::Wait),
    ("sleep", Bif::Wait),
    ("delay", Bif::Delay),
    ("type", Bif::Type),
    ("execute_action", Bif::ExecuteAction),
    ("set_target_pos", Bif::SetTargetPos),
    ("set_player_pos", Bif::SetPlayerPos),
    ("set_default_target", Bif::SetDefaultTarget),
    ("set_swap_icd", Bif::SetSwapIcd),
    ("set_particle_delay", Bif::SetParticleDelay),
    ("kill_target", Bif::KillTarget),
    ("is_target_dead", Bif::IsTargetDead),
    ("pick_up_crystallize", Bif::PickUpCrystallize),
    ("set_starting_verdant_dew", Bif::SetStartingVerdantDew),
    ("movement", Bif::Movement),
    ("sin", Bif::Sin),
    ("cos", Bif::Cos),
    ("asin", Bif::Asin),
    ("acos", Bif::Acos),
    ("is_even", Bif::IsEven),
    ("set_on_tick", Bif::SetOnTick),
];

/// Типы аргументов встроенной функции с проверкой каждого аргумента.
fn bif_types(b: Bif) -> &'static [&'static str] {
    match b {
        Bif::Wait | Bif::Delay | Bif::SetSwapIcd | Bif::SetStartingVerdantDew | Bif::SetDefaultTarget | Bif::Movement | Bif::IsEven => &["number"],
        Bif::Sin | Bif::Cos | Bif::Asin | Bif::Acos => &["number"],
        Bif::SetPlayerPos => &["number", "number"],
        Bif::SetTargetPos => &["number", "number", "number"],
        Bif::SetParticleDelay => &["string", "number"],
        Bif::PickUpCrystallize => &["string"],
        _ => &[],
    }
}

/// Значение. `Nil` — пустой результат (пустой блок), у gcsim это nil, а не null. Функция —
/// номер её кода и окружение, где она объявлена.
#[derive(Clone)]
enum Val {
    Nil,
    Null,
    Num(Num),
    Str(Arc<str>),
    Fun { func: u32, env: u32 },
    Bif(Bif),
    Map(Arc<BTreeMap<String, Val>>),
}

impl Val {
    fn typ(&self) -> R<&'static str> {
        Ok(match self {
            Val::Nil => return Err("panic: nil value".into()),
            Val::Null => "null",
            Val::Num(_) => "number",
            Val::Str(_) => "string",
            Val::Fun { .. } => "function",
            Val::Bif(_) => "builtin_function",
            Val::Map(_) => "map",
        })
    }
    fn inspect(&self) -> R<String> {
        Ok(match self {
            Val::Nil => return Err("panic: nil value".into()),
            Val::Null => "null".into(),
            Val::Num(n) if n.float => go_float(n.f),
            Val::Num(n) => n.i.to_string(),
            Val::Str(s) => s.to_string(),
            Val::Fun { .. } => "function".into(),
            Val::Bif(_) => "built-in function".into(),
            Val::Map(m) => {
                let mut s = String::from("[");
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 {
                        s += ", ";
                    }
                    s += &format!("{k} = {}", v.inspect()?);
                }
                s + "]"
            }
        })
    }
    fn truthy(&self) -> bool {
        match self {
            Val::Num(n) => n.truthy(),
            Val::Str(_) => true,
            _ => false,
        }
    }
    /// Окружения, на которые ссылается значение.
    fn envs(&self, out: &mut Vec<u32>) {
        match self {
            Val::Fun { env, .. } => out.push(*env),
            Val::Map(m) => m.values().for_each(|v| v.envs(out)),
            _ => {}
        }
    }
    fn has_fun(&self) -> bool {
        match self {
            Val::Fun { .. } => true,
            Val::Map(m) => m.values().any(Val::has_fun),
            _ => false,
        }
    }
    fn remap(&mut self, map: &[u32]) {
        match self {
            Val::Fun { env, .. } => *env = map[*env as usize],
            Val::Map(m) if m.values().any(Val::has_fun) => {
                Arc::make_mut(m).values_mut().for_each(|v| v.remap(map));
            }
            _ => {}
        }
    }
}

impl Canon for Val {
    fn canon(&self, w: &mut Words) {
        match self {
            Val::Nil => w.word(0),
            Val::Null => w.word(1),
            Val::Num(n) => {
                w.word(2);
                n.canon(w);
            }
            Val::Str(s) => {
                w.word(3);
                s.canon(w);
            }
            Val::Fun { func, env } => {
                w.word(4);
                func.canon(w);
                env.canon(w);
            }
            Val::Bif(b) => {
                w.word(5);
                b.canon(w);
            }
            Val::Map(m) => {
                w.word(6);
                w.word(m.len() as u64);
                for (k, v) in m.iter() {
                    k.canon(w);
                    v.canon(w);
                }
            }
        }
    }
}

/// Число как `strconv.FormatFloat(f, 'f', -1, 64)`.
fn go_float(f: f64) -> String {
    if f.is_nan() {
        "NaN".into()
    } else if f.is_infinite() {
        if f > 0.0 { "+Inf".into() } else { "-Inf".into() }
    } else {
        format!("{f}")
    }
}

/// Двоичная операция над значениями — та же, что при свёртке констант в разборе.
fn bin(op: BinOp, l: &Val, r: &Val) -> R<Num> {
    let c = |o: &Val| -> R<Expr> {
        match o {
            Val::Num(n) if n.float => Ok(Expr::Float(n.f)),
            Val::Num(n) => Ok(Expr::Int(n.i)),
            Val::Str(_) => Ok(Expr::Str(String::new())),
            o => Err(format!("binary expression does not evaluate to a comparable variable, got {} ", o.inspect()?)),
        }
    };
    let e = Expr::Binary { op, left: Box::new(c(l)?), right: Box::new(c(r)?) };
    const_num(&e)
}

fn un(op: UnOp, r: &Val) -> R<Num> {
    let right = match r {
        Val::Num(n) if n.float => Expr::Float(n.f),
        Val::Num(n) => Expr::Int(n.i),
        Val::Str(_) => Expr::Str(String::new()),
        o => {
            return Err(format!("unary expression does not evaluate to a comparable variable, got {} ", o.inspect()?));
        }
    };
    const_num(&Expr::Unary { op, right: Box::new(right) })
}

fn const_num(e: &Expr) -> R<Num> {
    match crate::gcsl::parse::eval_const(e)? {
        Expr::Int(i) => Ok(Num::int(i)),
        Expr::Float(f) => Ok(Num::float(f)),
        _ => unreachable!(),
    }
}

fn char_key(name: &str) -> Option<&'static str> {
    TABLES.chars.get(name).map(|s| s.as_str())
}

// ---------------------------------------------------------------------------------------------
// Байткод

/// Команда. Высоты стека и глубины окружений — от начала кадра вызова; переходы — номера команд.
#[derive(Clone, Copy, Debug)]
enum Op {
    Const(u32),
    Nil,
    Null,
    Load(u32),
    /// Снять значение, объявить переменную, положить `null`.
    Let(u32),
    /// Снять значение, присвоить, положить его же.
    Store(u32),
    DeclFn(u32, u32),
    Lambda(u32),
    Unary(UnOp),
    Binary(BinOp),
    Pop,
    /// Оставить верхнее значение, убрать `n` под ним.
    Slide(u32),
    Jump(u32),
    JumpIfNot(u32),
    Enter,
    Exit,
    /// Выход из конструкций: окружения и стек — до данных глубин.
    Unwind { envs: u32, stack: u32 },
    Return,
    /// Конец тела функции: значение блока проверяется по типу результата.
    FnEnd,
    FnCtrl(Ctrl),
    End,
    /// Проверка вызываемого до вычисления аргументов; `skip` — для `f()`, которой они не нужны.
    CallPrep { n: u32, skip: u32 },
    CallArg(u32),
    Call(u32),
    ActCheck,
    Act(u32),
    Field(u32),
    MakeMap(u32),
    TryBegin(u32),
    TryEnd,
    /// Условие `switch` → три ячейки: условие, «сквозной» переход, «было совпадение».
    SwitchCond,
    CaseTest { base: u32, miss: u32 },
    SetFt(u32),
    SwitchTail { base: u32, dflt: u32 },
}

struct ActCode {
    char: String,
    action: Action,
    keys: Vec<String>,
}

struct FuncCode {
    entry: u32,
    args: Vec<u32>,
    number: bool,
}

/// Байткод программы: неизменен, общий для всех копий боя.
pub struct Code {
    ops: Vec<Op>,
    consts: Vec<Val>,
    syms: Vec<String>,
    funcs: Vec<FuncCode>,
    acts: Vec<ActCode>,
    paths: Vec<Vec<String>>,
    keys: Vec<Vec<String>>,
    exec_sym: u32,
    bif_syms: Vec<(u32, Bif)>,
}

#[derive(Clone, Copy)]
enum Ctx {
    Top,
    Fn,
    Loop { cont: u32, brk: u32, envs: u32, stack: u32 },
    Case { next: u32, exit: u32, base: u32, envs: u32 },
}

#[derive(Clone, Copy)]
enum Leave {
    Ret,
    Ctrl(Ctrl),
}

struct Compiler<'a> {
    code: Code,
    sym_ids: HashMap<String, u32>,
    labels: Vec<u32>,
    ctx: Vec<Ctx>,
    envs: u32,
    stack: u32,
    pending: Vec<(u32, &'a Func)>,
}

const UNSET: u32 = u32::MAX;

/// Перевод программы в байткод.
pub fn compile(prog: &Block) -> Arc<Code> {
    let mut c = Compiler {
        code: Code {
            ops: Vec::new(),
            consts: Vec::new(),
            syms: Vec::new(),
            funcs: Vec::new(),
            acts: Vec::new(),
            paths: Vec::new(),
            keys: Vec::new(),
            exec_sym: 0,
            bif_syms: Vec::new(),
        },
        sym_ids: HashMap::new(),
        labels: Vec::new(),
        ctx: vec![Ctx::Top],
        envs: 1,
        stack: 0,
        pending: Vec::new(),
    };
    for (name, b) in BIFS {
        let s = c.sym(name);
        c.code.bif_syms.push((s, b));
    }
    c.code.exec_sym = c.sym("execute_action");
    c.block(prog);
    c.emit(Op::End);
    while let Some((id, f)) = c.pending.pop() {
        c.body(id, f);
    }
    c.patch();
    Arc::new(c.code)
}

impl<'a> Compiler<'a> {
    fn sym(&mut self, s: &str) -> u32 {
        if let Some(&i) = self.sym_ids.get(s) {
            return i;
        }
        let i = self.code.syms.len() as u32;
        self.code.syms.push(s.to_string());
        self.sym_ids.insert(s.to_string(), i);
        i
    }
    fn label(&mut self) -> u32 {
        self.labels.push(UNSET);
        self.labels.len() as u32 - 1
    }
    fn place(&mut self, l: u32) {
        self.labels[l as usize] = self.code.ops.len() as u32;
    }
    fn konst(&mut self, v: Val) {
        self.code.consts.push(v);
        let i = self.code.consts.len() as u32 - 1;
        self.emit(Op::Const(i));
    }

    /// Команда и её действие на высоту стека.
    fn emit(&mut self, op: Op) {
        let d: i64 = match op {
            Op::Const(_) | Op::Nil | Op::Null | Op::Load(_) | Op::Lambda(_) | Op::Field(_) | Op::DeclFn(..) => 1,
            Op::Binary(_) | Op::Pop | Op::JumpIfNot(_) | Op::CaseTest { .. } => -1,
            Op::Slide(n) => -(n as i64),
            Op::Call(n) => -(n as i64),
            Op::Act(i) => 1 - self.code.acts[i as usize].keys.len() as i64,
            Op::MakeMap(i) => 1 - self.code.keys[i as usize].len() as i64,
            Op::SwitchCond => 2,
            Op::Unwind { stack, .. } => stack as i64 - self.stack as i64,
            Op::SwitchTail { base, .. } => base as i64 - self.stack as i64,
            _ => 0,
        };
        self.stack = (self.stack as i64 + d) as u32;
        self.code.ops.push(op);
    }

    fn patch(&mut self) {
        let l = |x: &mut u32, labels: &[u32]| {
            *x = labels[*x as usize];
            debug_assert!(*x != UNSET);
        };
        for op in self.code.ops.iter_mut() {
            match op {
                Op::Jump(t) | Op::JumpIfNot(t) | Op::TryBegin(t) => l(t, &self.labels),
                Op::CallPrep { skip, .. } => l(skip, &self.labels),
                Op::CaseTest { miss, .. } => l(miss, &self.labels),
                Op::SwitchTail { dflt, .. } => l(dflt, &self.labels),
                _ => {}
            }
        }
        for f in self.code.funcs.iter_mut() {
            f.entry = self.labels[f.entry as usize];
        }
    }

    fn func(&mut self, f: &'a Func) -> u32 {
        let entry = self.label();
        let args = f.args.iter().map(|(n, _)| self.sym(n)).collect();
        self.code.funcs.push(FuncCode { entry, args, number: matches!(f.result, Type::Number) });
        let id = self.code.funcs.len() as u32 - 1;
        self.pending.push((id, f));
        id
    }

    /// Тело функции: свой кадр, окружение аргументов в нём первое.
    fn body(&mut self, id: u32, f: &'a Func) {
        let entry = self.code.funcs[id as usize].entry;
        self.place(entry);
        let saved = (std::mem::replace(&mut self.ctx, vec![Ctx::Fn]), self.envs, self.stack);
        self.envs = 1;
        self.stack = 0;
        self.block(&f.body);
        self.emit(Op::FnEnd);
        (self.ctx, self.envs, self.stack) = saved;
    }

    fn block(&mut self, b: &'a Block) {
        self.emit(Op::Enter);
        self.envs += 1;
        if b.0.is_empty() {
            self.emit(Op::Nil);
        }
        for (i, s) in b.0.iter().enumerate() {
            if i > 0 {
                self.emit(Op::Pop);
            }
            self.stmt(s);
        }
        self.emit(Op::Exit);
        self.envs -= 1;
    }

    /// Выход по `return` или управляющему слову: к ближайшей конструкции, что его ловит.
    fn leave(&mut self, how: Leave) {
        for i in (0..self.ctx.len()).rev() {
            match (self.ctx[i], how) {
                (Ctx::Top, _) => return self.emit(Op::End),
                (Ctx::Fn, Leave::Ret) => return self.emit(Op::Return),
                (Ctx::Fn, Leave::Ctrl(k)) => return self.emit(Op::FnCtrl(k)),
                (Ctx::Loop { brk, envs, stack, .. }, Leave::Ctrl(Ctrl::Break)) => {
                    self.emit(Op::Unwind { envs, stack });
                    return self.emit(Op::Jump(brk));
                }
                (Ctx::Loop { cont, envs, stack, .. }, _) => {
                    self.emit(Op::Unwind { envs, stack });
                    return self.emit(Op::Jump(cont));
                }
                (Ctx::Case { exit, base, envs, .. }, Leave::Ctrl(Ctrl::Break)) => {
                    self.emit(Op::Unwind { envs, stack: base });
                    self.emit(Op::Null);
                    return self.emit(Op::Jump(exit));
                }
                (Ctx::Case { next, base, envs, .. }, Leave::Ctrl(k)) => {
                    self.emit(Op::Unwind { envs, stack: base + 3 });
                    if k == Ctrl::Fallthrough {
                        self.emit(Op::SetFt(base));
                    }
                    return self.emit(Op::Jump(next));
                }
                // `return` проходит `switch` насквозь
                (Ctx::Case { .. }, Leave::Ret) => {}
            }
        }
    }

    fn stmt(&mut self, s: &'a Stmt) {
        let h = self.stack;
        match s {
            Stmt::Block(b) => self.block(b),
            Stmt::Let { name, val, .. } => {
                self.expr(val);
                let id = self.sym(name);
                self.emit(Op::Let(id));
            }
            Stmt::Fn { name, func } => {
                let f = self.func(func);
                let id = self.sym(name);
                self.emit(Op::DeclFn(id, f));
            }
            Stmt::Assign { name, val } => {
                self.expr(val);
                let id = self.sym(name);
                self.emit(Op::Store(id));
            }
            Stmt::Return(e) => {
                self.expr(e);
                self.leave(Leave::Ret);
                self.stack = h + 1;
            }
            Stmt::Break | Stmt::Continue | Stmt::Fallthrough => {
                let k = match s {
                    Stmt::Break => Ctrl::Break,
                    Stmt::Continue => Ctrl::Continue,
                    _ => Ctrl::Fallthrough,
                };
                self.leave(Leave::Ctrl(k));
                self.stack = h + 1;
            }
            Stmt::If { cond, then, els } => {
                let (l_else, l_end) = (self.label(), self.label());
                self.expr(cond);
                self.emit(Op::JumpIfNot(l_else));
                self.block(then);
                self.emit(Op::Jump(l_end));
                self.place(l_else);
                self.stack = h;
                match els {
                    Some(e) => self.stmt(e),
                    None => self.emit(Op::Null),
                }
                self.place(l_end);
            }
            Stmt::While { cond, body } => {
                let (cont, end) = (self.label(), self.label());
                self.place(cont);
                self.expr(cond);
                self.emit(Op::JumpIfNot(end));
                self.ctx.push(Ctx::Loop { cont, brk: end, envs: self.envs, stack: h });
                self.block(body);
                self.ctx.pop();
                self.emit(Op::Pop);
                self.emit(Op::Jump(cont));
                self.place(end);
                self.stack = h;
                self.emit(Op::Null);
            }
            Stmt::For { init, cond, post, body } => {
                self.emit(Op::Enter);
                self.envs += 1;
                if let Some(i) = init {
                    self.guarded(i);
                }
                let (top, post_l, end) = (self.label(), self.label(), self.label());
                self.place(top);
                if let Some(c) = cond {
                    self.expr(c);
                    self.emit(Op::JumpIfNot(end));
                }
                self.ctx.push(Ctx::Loop { cont: post_l, brk: end, envs: self.envs, stack: h });
                self.block(body);
                self.ctx.pop();
                self.emit(Op::Pop);
                self.place(post_l);
                if let Some(p) = post {
                    self.guarded(p);
                }
                self.emit(Op::Jump(top));
                self.place(end);
                self.stack = h;
                self.emit(Op::Exit);
                self.envs -= 1;
                self.emit(Op::Null);
            }
            Stmt::Switch { cond, cases, default } => {
                let d = self.envs;
                match cond {
                    Some(c) => self.expr(c),
                    None => self.emit(Op::Null),
                }
                self.emit(Op::SwitchCond);
                let end = self.label();
                let mut next = self.label();
                for (ce, body) in cases.iter() {
                    self.place(next);
                    self.stack = h + 3;
                    let miss = self.label();
                    self.expr(ce);
                    self.emit(Op::CaseTest { base: h, miss });
                    self.ctx.push(Ctx::Case { next: miss, exit: end, base: h, envs: d });
                    self.block(body);
                    self.ctx.pop();
                    self.emit(Op::Slide(3));
                    self.emit(Op::Jump(end));
                    next = miss;
                }
                self.place(next);
                self.stack = h + 3;
                let dflt = self.label();
                self.emit(Op::SwitchTail { base: h, dflt });
                self.emit(Op::Null);
                self.emit(Op::Jump(end));
                self.place(dflt);
                self.stack = h;
                match default {
                    Some(b) => self.block(b),
                    None => self.emit(Op::Null),
                }
                self.place(end);
                self.stack = h + 1;
            }
            Stmt::Expr(e) => self.expr(e),
        }
        debug_assert_eq!(self.stack, h + 1, "statement leaves one value");
    }

    /// `init` и `post` у `for`: ошибка в них молча пропускается.
    fn guarded(&mut self, s: &'a Stmt) {
        let h = self.stack;
        let l = self.label();
        self.emit(Op::TryBegin(l));
        self.stmt(s);
        self.emit(Op::Pop);
        self.emit(Op::TryEnd);
        self.place(l);
        self.stack = h;
    }

    fn expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Int(i) => self.konst(Val::Num(Num::int(*i))),
            Expr::Float(f) => self.konst(Val::Num(Num::float(*f))),
            Expr::Str(s) => self.konst(Val::Str(s.trim_matches('"').into())),
            Expr::Lambda(func) => {
                let f = self.func(func);
                self.emit(Op::Lambda(f));
            }
            Expr::Ident(name) => {
                let id = self.sym(name);
                self.emit(Op::Load(id));
            }
            Expr::Unary { op, right } => {
                self.expr(right);
                self.emit(Op::Unary(*op));
            }
            Expr::Binary { op, left, right } => {
                self.expr(left);
                self.expr(right);
                self.emit(Op::Binary(*op));
            }
            Expr::Call { fun, args } => {
                self.expr(fun);
                let skip = self.label();
                let n = args.len() as u32;
                self.emit(Op::CallPrep { n, skip });
                for (i, a) in args.iter().enumerate() {
                    self.expr(a);
                    self.emit(Op::CallArg(i as u32));
                }
                self.emit(Op::Call(n));
                self.place(skip);
            }
            Expr::Action { char, action, params } => {
                // у gcsim действие — вызов `execute_action(персонаж, действие, параметры)`
                self.emit(Op::ActCheck);
                for v in params.values() {
                    self.expr(v);
                }
                let keys = params.keys().cloned().collect();
                self.code.acts.push(ActCode { char: char.clone(), action: Action::from_gcsl(*action), keys });
                let i = self.code.acts.len() as u32 - 1;
                self.emit(Op::Act(i));
            }
            Expr::Field(path) => {
                self.code.paths.push(path.clone());
                let i = self.code.paths.len() as u32 - 1;
                self.emit(Op::Field(i));
            }
            Expr::Map(m) => {
                for v in m.values() {
                    self.expr(v);
                }
                self.code.keys.push(m.keys().cloned().collect());
                let i = self.code.keys.len() as u32 - 1;
                self.emit(Op::MakeMap(i));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Исполнение

const NO_ENV: u32 = u32::MAX;
const NO_FUNC: u32 = u32::MAX;
const MAX_FRAMES: usize = 100_000;

#[derive(Clone)]
struct EnvNode {
    parent: u32,
    vars: Vec<(u32, Val)>,
}

#[derive(Clone)]
struct Frame {
    ret: u32,
    envs: Vec<u32>,
    base: u32,
    func: u32,
}

/// Ловушка ошибок для `init` и `post` у `for`: куда вернуться.
#[derive(Clone)]
struct Catch {
    frames: u32,
    envs: u32,
    stack: u32,
    pc: u32,
}

crate::canon_struct!(EnvNode { parent, vars });
crate::canon_struct!(Frame { ret, envs, base, func });
crate::canon_struct!(Catch { frames, envs, stack, pc });

enum Yield {
    Action(ActionEval),
    End,
}

/// Состояние программы между действиями.
#[derive(Clone)]
pub struct Vm {
    code: Arc<Code>,
    pc: u32,
    stack: Vec<Val>,
    frames: Vec<Frame>,
    envs: Vec<EnvNode>,
    catches: Vec<Catch>,
    /// Действие после смены персонажа (`execute_action` шлёт оба подряд).
    pending: Option<ActionEval>,
    pub done: bool,
    gc_at: usize,
}

impl Canon for Vm {
    /// Окружения — в порядке обхода от корней, поэтому вид не зависит от истории их создания.
    fn canon(&self, w: &mut Words) {
        let mut v = self.clone();
        v.gc();
        let Vm { code, pc, stack, frames, envs, catches, pending, done, gc_at: _ } = &v;
        w.word(Arc::as_ptr(code) as usize as u64);
        pc.canon(w);
        stack.canon(w);
        frames.canon(w);
        envs.canon(w);
        catches.canon(w);
        pending.canon(w);
        done.canon(w);
    }
}

impl Vm {
    pub fn new(code: Arc<Code>) -> Vm {
        let global = EnvNode { parent: NO_ENV, vars: code.bif_syms.iter().map(|&(s, b)| (s, Val::Bif(b))).collect() };
        Vm {
            code,
            pc: 0,
            stack: Vec::new(),
            frames: vec![Frame { ret: 0, envs: vec![0], base: 0, func: NO_FUNC }],
            envs: vec![global],
            catches: Vec::new(),
            pending: None,
            done: false,
            gc_at: 256,
        }
    }

    /// Программа до следующего действия; `None` — программа кончилась.
    pub fn resume(&mut self, sim: &mut Sim) -> R<Option<ActionEval>> {
        if let Some(a) = self.pending.take() {
            return Ok(Some(a));
        }
        if self.done {
            return Ok(None);
        }
        loop {
            match self.op(sim) {
                Ok(None) => {}
                Ok(Some(Yield::Action(a))) => {
                    if self.envs.len() >= self.gc_at {
                        self.gc();
                        self.gc_at = (self.envs.len() * 2).max(256);
                    }
                    return Ok(Some(a));
                }
                Ok(Some(Yield::End)) => {
                    self.done = true;
                    return Ok(None);
                }
                Err(e) => {
                    let Some(c) = self.catches.pop() else { return Err(e) };
                    self.frames.truncate(c.frames as usize);
                    self.frames.last_mut().unwrap().envs.truncate(c.envs as usize);
                    self.stack.truncate(c.stack as usize);
                    self.pc = c.pc;
                }
            }
        }
    }

    fn frame(&self) -> &Frame {
        self.frames.last().unwrap()
    }
    fn frame_mut(&mut self) -> &mut Frame {
        self.frames.last_mut().unwrap()
    }
    fn env(&self) -> u32 {
        *self.frame().envs.last().unwrap()
    }
    fn pop(&mut self) -> Val {
        self.stack.pop().unwrap()
    }
    fn push(&mut self, v: Val) {
        self.stack.push(v);
    }
    fn split(&mut self, n: usize) -> Vec<Val> {
        self.stack.split_off(self.stack.len() - n)
    }
    fn sym(&self, s: u32) -> &str {
        &self.code.syms[s as usize]
    }

    /// Окружение и номер переменной с этим именем по цепочке окружений.
    fn find(&self, s: u32) -> Option<(usize, usize)> {
        let mut e = self.env();
        while e != NO_ENV {
            let n = &self.envs[e as usize];
            if let Some(i) = n.vars.iter().position(|(k, _)| *k == s) {
                return Some((e as usize, i));
            }
            e = n.parent;
        }
        None
    }
    fn has_own(&self, s: u32) -> bool {
        self.envs[self.env() as usize].vars.iter().any(|(k, _)| *k == s)
    }
    fn new_env(&mut self, parent: u32) -> u32 {
        self.envs.push(EnvNode { parent, vars: Vec::new() });
        self.envs.len() as u32 - 1
    }

    fn ret(&mut self, v: Val) {
        let f = self.frames.pop().unwrap();
        self.stack.truncate(f.base as usize);
        self.push(v);
        self.pc = f.ret;
    }

    fn op(&mut self, sim: &mut Sim) -> R<Option<Yield>> {
        let op = self.code.ops[self.pc as usize];
        self.pc += 1;
        match op {
            Op::Const(i) => {
                let v = self.code.consts[i as usize].clone();
                self.push(v);
            }
            Op::Nil => self.push(Val::Nil),
            Op::Null => self.push(Val::Null),
            Op::Load(s) => match self.find(s) {
                Some((e, i)) => {
                    let v = self.envs[e].vars[i].1.clone();
                    self.push(v);
                }
                None => return Err(format!("variable {} does not exist", self.sym(s))),
            },
            Op::Let(s) => {
                let v = self.pop();
                if self.has_own(s) {
                    return Err(format!("variable {} already exists; cannot redeclare", self.sym(s)));
                }
                let e = self.env() as usize;
                self.envs[e].vars.push((s, v));
                self.push(Val::Null);
            }
            Op::Store(s) => {
                let v = self.pop();
                let Some((e, i)) = self.find(s) else {
                    return Err(format!("variable {} does not exist", self.sym(s)));
                };
                self.envs[e].vars[i].1 = v.clone();
                self.push(v);
            }
            Op::DeclFn(s, func) => {
                if self.has_own(s) {
                    return Err(format!("function {} already exists; cannot redeclare", self.sym(s)));
                }
                let e = self.env();
                self.envs[e as usize].vars.push((s, Val::Fun { func, env: e }));
                self.push(Val::Null);
            }
            Op::Lambda(func) => {
                let env = self.env();
                self.push(Val::Fun { func, env });
            }
            Op::Unary(o) => {
                let r = self.pop();
                self.push(Val::Num(un(o, &r)?));
            }
            Op::Binary(o) => {
                let r = self.pop();
                let l = self.pop();
                self.push(Val::Num(bin(o, &l, &r)?));
            }
            Op::Pop => {
                self.pop();
            }
            Op::Slide(n) => {
                let v = self.pop();
                let l = self.stack.len() - n as usize;
                self.stack.truncate(l);
                self.push(v);
            }
            Op::Jump(t) => self.pc = t,
            Op::JumpIfNot(t) => {
                if !self.pop().truthy() {
                    self.pc = t;
                }
            }
            Op::Enter => {
                let e = self.new_env(self.env());
                self.frame_mut().envs.push(e);
            }
            Op::Exit => {
                self.frame_mut().envs.pop();
            }
            Op::Unwind { envs, stack } => {
                let base = self.frame().base;
                self.frame_mut().envs.truncate(envs as usize);
                self.stack.truncate((base + stack) as usize);
            }
            Op::Return => {
                let v = self.pop();
                self.ret(v);
            }
            Op::FnEnd => {
                let v = self.pop();
                let number = self.code.funcs[self.frame().func as usize].number;
                let r = match v {
                    Val::Null if number => Val::Num(Num::int(0)),
                    Val::Null => Val::Null,
                    Val::Num(n) if number => Val::Num(n),
                    other => return Err(format!("fn returned an invalid type; got {}", other.inspect()?)),
                };
                self.ret(r);
            }
            Op::FnCtrl(k) => return Err(format!("fn returned an invalid type; got {}", k.name())),
            Op::End => return Ok(Some(Yield::End)),
            Op::CallPrep { n, skip } => match self.stack.last().unwrap() {
                Val::Fun { func, .. } => {
                    if n as usize != self.code.funcs[*func as usize].args.len() {
                        return Err("unmatched number of params for fn".into());
                    }
                }
                Val::Bif(b) => match *b {
                    Bif::F => {
                        self.pop();
                        self.push(Val::Num(Num::int(sim.f as i64)));
                        self.pc = skip;
                    }
                    Bif::Rand | Bif::RandNorm => {
                        return Err("rand and randnorm are not supported: ananke takes every branch instead".into());
                    }
                    Bif::ExecuteAction => return Err("execute_action with numeric keys is not supported yet".into()),
                    Bif::KillTarget | Bif::IsTargetDead => {
                        if !sim.flags.damage_mode {
                            return Err("damage mode is not activated".into());
                        }
                        return Err("kill_target and is_target_dead are not supported yet".into());
                    }
                    Bif::SetOnTick => return Err("set_on_tick is not supported yet".into()),
                    Bif::Print => {}
                    Bif::Type => {
                        if n != 1 {
                            return Err("invalid number of params for type".into());
                        }
                    }
                    b => {
                        let t = bif_types(b);
                        if n as usize != t.len() {
                            return Err(format!("invalid number of params (expected {}, got {n})", t.len()));
                        }
                    }
                },
                _ => return Err("invalid function call".into()),
            },
            Op::CallArg(i) => {
                let l = self.stack.len();
                let v = &self.stack[l - 1];
                if let Val::Bif(b) = &self.stack[l - 2 - i as usize] {
                    if *b == Bif::Print {
                        v.inspect()?;
                    } else if let Some(t) = bif_types(*b).get(i as usize) {
                        let vt = v.typ()?;
                        if vt != *t {
                            return Err(format!("argument #{} should evaluate to {t}, got {vt}", i + 1));
                        }
                    }
                }
            }
            Op::Call(n) => {
                let args = self.split(n as usize);
                match self.pop() {
                    Val::Fun { func, env } => {
                        if self.frames.len() >= MAX_FRAMES {
                            return Err("stack overflow: calls are nested too deep".into());
                        }
                        let local = self.new_env(env);
                        let code = self.code.clone();
                        for (&name, v) in code.funcs[func as usize].args.iter().zip(args) {
                            let vars = &mut self.envs[local as usize].vars;
                            match vars.iter_mut().find(|(k, _)| *k == name) {
                                Some(x) => x.1 = v,
                                None => vars.push((name, v)),
                            }
                        }
                        let base = self.stack.len() as u32;
                        self.frames.push(Frame { ret: self.pc, envs: vec![local], base, func });
                        self.pc = code.funcs[func as usize].entry;
                    }
                    Val::Bif(b) => return self.bif(sim, b, args),
                    _ => unreachable!("callee checked in CallPrep"),
                }
            }
            Op::ActCheck => match self.find(self.code.exec_sym) {
                None => return Err("variable execute_action does not exist".into()),
                Some((e, i)) => {
                    if !matches!(self.envs[e].vars[i].1, Val::Bif(Bif::ExecuteAction)) {
                        return Err("redefined execute_action is not supported yet".into());
                    }
                }
            },
            Op::Act(i) => {
                let code = self.code.clone();
                let a = &code.acts[i as usize];
                let vals = self.split(a.keys.len());
                let mut params = Params::new();
                for (k, v) in a.keys.iter().zip(vals.iter()) {
                    let Val::Num(n) = v else {
                        return Err(format!("map params should evaluate to a number, got {}", v.inspect()?));
                    };
                    params.insert(k.clone(), go_f2i(n.to_f()) as i32 as i64);
                }
                let key = char_key(&a.char).unwrap_or(&a.char);
                let Some(c) = sim.char_index(key) else {
                    return Err(format!("can't execute action: {key} is not on this team"));
                };
                self.push(Val::Null);
                let act = ActionEval { char: c, action: a.action, param: params, place: Place(Some(i)) };
                if c != sim.player.active {
                    self.pending = Some(act);
                    return Ok(Some(Yield::Action(ActionEval { char: c, action: Action::Swap, param: Params::new(), place: Place(None) })));
                }
                return Ok(Some(Yield::Action(act)));
            }
            Op::Field(i) => {
                let v = match field(sim, &self.code.paths[i as usize])? {
                    Value::Bool(b) => Val::Num(bton(b)),
                    Value::Int(i) => Val::Num(Num::int(i)),
                    Value::Float(f) => Val::Num(Num::float(f)),
                };
                self.push(v);
            }
            Op::MakeMap(i) => {
                let code = self.code.clone();
                let keys = &code.keys[i as usize];
                let vals = self.split(keys.len());
                self.push(Val::Map(Arc::new(keys.iter().cloned().zip(vals).collect())));
            }
            Op::TryBegin(t) => {
                let c = Catch {
                    frames: self.frames.len() as u32,
                    envs: self.frame().envs.len() as u32,
                    stack: self.stack.len() as u32,
                    pc: t,
                };
                self.catches.push(c);
            }
            Op::TryEnd => {
                self.catches.pop();
            }
            Op::SwitchCond => {
                let v = match self.pop() {
                    Val::Null => Val::Null,
                    Val::Num(n) => Val::Num(n),
                    o => return Err(format!("switch condition does not evaluate to a number, got {}", o.inspect()?)),
                };
                self.push(v);
                self.push(Val::Num(Num::int(0)));
                self.push(Val::Num(Num::int(0)));
            }
            Op::CaseTest { base, miss } => {
                let c = match self.pop() {
                    Val::Num(n) => n,
                    o => {
                        return Err(format!("switch case condition does not evaluate to a number, got {}", o.inspect()?));
                    }
                };
                let b = (self.frame().base + base) as usize;
                let hit = match &self.stack[b] {
                    Val::Num(v) => c.to_f() == v.to_f(),
                    _ => c.truthy(),
                };
                if hit || self.stack[b + 1].truthy() {
                    self.stack[b + 2] = Val::Num(Num::int(1));
                } else {
                    self.pc = miss;
                }
            }
            Op::SetFt(base) => {
                let b = (self.frame().base + base) as usize;
                self.stack[b + 1] = Val::Num(Num::int(1));
            }
            Op::SwitchTail { base, dflt } => {
                let b = (self.frame().base + base) as usize;
                let (ft, found) = (self.stack[b + 1].truthy(), self.stack[b + 2].truthy());
                self.stack.truncate(b);
                if !found || ft {
                    self.pc = dflt;
                }
            }
        }
        Ok(None)
    }

    fn enemy_index(sim: &Sim, o: &Val, what: &str) -> R<usize> {
        let idx = num(o).to_i();
        let n = sim.combat.enemies.len() as i64;
        if idx < 1 || idx > n {
            return Err(format!("index for {what} is invalid, should be between 1 and {n}, got {idx}"));
        }
        Ok(idx as usize - 1)
    }

    /// Встроенная функция с уже проверенными аргументами; результат — на стек.
    fn bif(&mut self, sim: &mut Sim, b: Bif, a: Vec<Val>) -> R<Option<Yield>> {
        let v = match b {
            Bif::Print => Val::Null,
            Bif::Wait | Bif::Delay => {
                self.push(Val::Null);
                let f = num(&a[0]).to_i();
                if f < 0 {
                    return Ok(None);
                }
                let action = if b == Bif::Wait { Action::Wait } else { Action::Delay };
                let mut param = Params::new();
                param.insert("f".into(), f as i32 as i64);
                return Ok(Some(Yield::Action(ActionEval { char: sim.player.active, action, param, place: Place(None) })));
            }
            Bif::Type => Val::Str(a[0].typ()?.into()),
            Bif::SetPlayerPos => {
                sim.set_player_pos(pt(num(&a[0]).to_f(), num(&a[1]).to_f()));
                sim.player_dir_to_closest_enemy();
                Val::Num(bton(true))
            }
            Bif::SetParticleDelay => {
                let Val::Str(name) = &a[0] else { unreachable!() };
                let delay = num(&a[1]).to_i();
                let Some(key) = char_key(name) else {
                    return Err(format!("set_particle_delay first argument {name} is not a valid character"));
                };
                let Some(c) = sim.char_index(key) else {
                    return Err(format!("set_particle_delay: {name} is not on this team"));
                };
                sim.chars[c].particle_delay = delay as i32;
                Val::Null
            }
            Bif::PickUpCrystallize => {
                let Val::Str(name) = &a[0] else { unreachable!() };
                let ele = match &**name {
                    "any" => None,
                    n => Some(names::Element::from_name(n).map(Element::from_gcsl).ok_or_else(|| format!("pick_up_crystallize argument element {n} is not a valid element"))?),
                };
                Val::Num(bton(sim.pick_up_shard(ele)))
            }
            Bif::SetStartingVerdantDew => {
                let n = num(&a[0]).to_i();
                if !(0..=3).contains(&n) {
                    return Err(format!("invald value for set_starting_verdant_dew, expected integer between 0-3, got {n}"));
                }
                if sim.f > 1 {
                    return Err(format!("cannot call set_starting_verdant_dew after frame 1, got frame {}", sim.f));
                }
                sim.player.dew.verdant = n;
                Val::Null
            }
            Bif::SetSwapIcd => {
                let f = num(&a[0]).to_i();
                if f < 0 {
                    return Err(format!("invald value for set_swap_icd, expected non-negative integer, got {f}"));
                }
                sim.player.swap_icd = f as i32;
                Val::Null
            }
            Bif::SetDefaultTarget => {
                let i = Self::enemy_index(sim, &a[0], "set_default_target")?;
                sim.combat.default_target = sim.combat.enemies[i].base.key;
                sim.player_dir_to_closest_enemy();
                Val::Null
            }
            Bif::SetTargetPos => {
                let i = Self::enemy_index(sim, &a[0], "set_default_target")?;
                let p = pt(num(&a[1]).to_f(), num(&a[2]).to_f());
                sim.combat.enemies[i].base.hitbox.set_pos(p);
                sim.player_dir_to_closest_enemy();
                Val::Null
            }
            Bif::Movement => {
                let f = num(&a[0]).to_f();
                if f < 0.0 {
                    return Err(format!("invalid value for movement, expected non-negative number, got {f}"));
                }
                sim.emit(Ev::Movement, &mut Args::Movement(f));
                Val::Null
            }
            Bif::IsEven => Val::Num(bton(num(&a[0]).to_i() % 2 == 0)),
            Bif::Sin | Bif::Cos | Bif::Asin | Bif::Acos => {
                let v = num(&a[0]).to_f();
                Val::Num(Num::float(match b {
                    Bif::Sin => v.sin(),
                    Bif::Cos => v.cos(),
                    Bif::Asin => v.asin(),
                    _ => v.acos(),
                }))
            }
            _ => unreachable!("handled in CallPrep"),
        };
        self.push(v);
        Ok(None)
    }

    /// Сборка мусора: живые окружения — по порядку обхода от корней (глобальное, окружения
    /// кадров, значения на стеке), остальные убираются, номера переписываются.
    fn gc(&mut self) {
        let mut map = vec![NO_ENV; self.envs.len()];
        let mut order: Vec<u32> = Vec::new();
        let mut work: Vec<u32> = Vec::new();
        let mut roots = vec![0];
        for f in self.frames.iter() {
            roots.extend(f.envs.iter().copied());
        }
        for v in self.stack.iter() {
            v.envs(&mut roots);
        }
        for r in roots {
            work.push(r);
            while let Some(e) = work.pop() {
                if map[e as usize] != NO_ENV {
                    continue;
                }
                map[e as usize] = order.len() as u32;
                order.push(e);
                let n = &self.envs[e as usize];
                let mut kids = Vec::new();
                for (_, v) in n.vars.iter() {
                    v.envs(&mut kids);
                }
                if n.parent != NO_ENV {
                    kids.push(n.parent);
                }
                work.extend(kids.into_iter().rev());
            }
        }
        let mut envs: Vec<EnvNode> = order.iter().map(|&e| self.envs[e as usize].clone()).collect();
        for n in envs.iter_mut() {
            if n.parent != NO_ENV {
                n.parent = map[n.parent as usize];
            }
            n.vars.iter_mut().for_each(|(_, v)| v.remap(&map));
        }
        self.envs = envs;
        for f in self.frames.iter_mut() {
            f.envs.iter_mut().for_each(|e| *e = map[*e as usize]);
        }
        self.stack.iter_mut().for_each(|v| v.remap(&map));
    }
}

fn num(o: &Val) -> Num {
    match o {
        Val::Num(n) => *n,
        _ => unreachable!(),
    }
}

/// Бой вместе с программой ротации. Состояние — данные: копия на границе кадра доигрывает бой
/// так же, как оригинал, а канонический вид ([`Canon`]) у равных состояний один.
#[derive(Clone)]
pub struct Fight {
    pub sim: Sim,
    pub vm: Vm,
    /// Конец боя уже обработан.
    closed: bool,
    /// Свободный выбор действий вместо программы ([`super::choose`]).
    pub free: Option<super::choose::Free>,
    /// Сборка ротации из кусочков вместо программы ([`super::pieces`]).
    pub plan: Option<super::pieces::Plan>,
}

crate::canon_struct!(Fight { sim, vm, closed, free, plan });

impl Fight {
    /// How many actions stand in the text of the program; [`super::run::Place`] counts them from 0.
    pub fn actions(&self) -> usize {
        self.vm.code.acts.len()
    }

    pub fn new(mut sim: Sim, prog: &Block) -> Fight {
        sim.begin();
        Fight { sim, vm: Vm::new(compile(prog)), closed: false, free: None, plan: None }
    }

    /// Бой до границы кадра ([`Step::Frame`], дальше — [`Fight::frame`]) или до конца
    /// ([`Step::End`]); программа получает ход, когда бою нужно действие.
    pub fn to_boundary(&mut self) -> SimResult<Step> {
        loop {
            match self.sim.run_phases()? {
                Step::Await => {
                    let next = if self.free.is_some() {
                        self.choose()?
                    } else if self.plan.is_some() {
                        self.next_piece_action()?
                    } else {
                        self.vm.resume(&mut self.sim)?
                    };
                    // бой в заданное число ротаций кончается вместо смены, открывшей бы следующую
                    let next = next.filter(|a| !self.sim.beyond_limit(a));
                    self.sim.input(next)?;
                }
                Step::Frame => return Ok(Step::Frame),
                Step::End => {
                    if !self.closed {
                        self.closed = true;
                        if self.vm.done {
                            self.sim.emit0(Ev::SimEndedSuccessfully);
                        }
                    }
                    return Ok(Step::End);
                }
            }
        }
    }

    pub fn frame(&mut self) -> SimResult<()> {
        self.sim.frame()
    }

    /// Бой с текущего места до конца.
    pub fn run(&mut self) -> SimResult<()> {
        while self.to_boundary()? == Step::Frame {
            self.frame()?;
        }
        Ok(())
    }

    /// Играет ещё один кусок программы с места, где бою нужно действие, и останавливается, когда
    /// бою нужно следующее, а кусок кончился. Копия боя здесь — узел дерева ротаций: продолжить её
    /// другим куском — то же, что сыграть с начала программу из этих кусков. `false` — бой кончился
    /// раньше (предел ротаций или кадр `cap`).
    pub fn extend(&mut self, code: Arc<Code>, cap: i32) -> SimResult<bool> {
        self.vm = Vm::new(code);
        loop {
            match self.sim.run_phases()? {
                Step::Await => {
                    let Some(a) = self.vm.resume(&mut self.sim)? else { return Ok(true) };
                    if self.sim.beyond_limit(&a) {
                        return Ok(false);
                    }
                    self.sim.input(Some(a))?;
                }
                Step::Frame if self.sim.f >= cap => return Ok(false),
                Step::Frame => self.frame()?,
                Step::End => return Ok(false),
            }
        }
    }

    /// Хеш канонического вида.
    pub fn canon_hash(&self) -> u64 {
        let mut w = Words::default();
        self.canon(&mut w);
        w.hash64()
    }
}

impl Vm {
    /// Живые и ещё не собранные окружения (для проверки сборки мусора).
    pub fn env_count(&self) -> usize {
        self.envs.len()
    }
    /// Сборка мусора сейчас (для проверки: ход программы от неё не зависит).
    pub fn collect(&mut self) {
        self.gc();
    }
}

// ---------------------------------------------------------------------------------------------
// Условия `.a.b.c`

/// Условие `.a.b.c`.
fn field(sim: &mut Sim, f: &[String]) -> R<Value> {
    let need = |n: usize, what: &str| -> R<()> {
        if f.len() < n {
            return Err(format!(
                "bad {what} condition; invalid num of fields; expecting at least {n}; got {}",
                f.len()
            ));
        }
        Ok(())
    };
    Ok(match f[0].as_str() {
        "debuff" => {
            need(4, "debuff")?;
            let e = enemy(sim, &f[2])?;
            let en = &sim.combat.enemies[e];
            let active = |want_def: bool| {
                mods::find_active(&en.mods, &f[3], sim.f).is_some_and(|i| match en.mods[i].kind {
                    Kind::Def { .. } => want_def,
                    Kind::Resist { .. } => !want_def,
                    _ => false,
                })
            };
            match f[1].as_str() {
                "def" => Value::Bool(active(true)),
                "res" => Value::Bool(active(false)),
                t => return Err(format!("bad debuff condition: invalid type {t}")),
            }
        }
        "element" => {
            need(3, "element")?;
            let e = enemy(sim, &f[1])?;
            let m = match f[2].as_str() {
                "burning" => AuraMod::Burning,
                "electro" => AuraMod::Electro,
                "pyro" => AuraMod::Pyro,
                "cryo" => AuraMod::Cryo,
                "hydro" => AuraMod::Hydro,
                "dendro" => AuraMod::Dendro,
                "quicken" => AuraMod::Quicken,
                "frozen" => AuraMod::Frozen,
                "geo" => AuraMod::Geo,
                x => return Err(format!("bad element condition: invalid element {x}")),
            };
            let d = sim.aura_dur(TargetRef::Enemy(e), m);
            if m != AuraMod::Burning && d < ZERO_DUR {
                Value::Float(0.0)
            } else {
                Value::Float(d)
            }
        }
        "tags" => {
            need(3, "tags")?;
            let e = enemy(sim, &f[1])?;
            Value::Int(sim.combat.enemies[e].base.tags.get(&f[2]).copied().unwrap_or(0))
        }
        "status" => {
            need(2, "status")?;
            Value::Int(sim.status_duration(&f[1]) as i64)
        }
        "stam" => Value::Float(sim.player.stam),
        "state" => Value::Int(sim.current_state() as i64),
        "action" => {
            let Some(a) = f.get(1) else {
                return Err("panic: index out of range".to_string());
            };
            match action_from_name(a) {
                Some(a) => Value::Int(a as i64),
                None => return Err(format!("bad action condition: invalid action {a}")),
            }
        }
        "previous-action" => Value::Int(sim.player.last_action.typ as i64),
        "airborne" => Value::Bool(sim.player.airborne != super::player::Airborne::Grounded),
        "dew" => Value::Int(sim.player.dew.total()),
        "verdant-dew" => Value::Int(sim.player.dew.verdant),
        "moonridge-dew" => Value::Int(sim.player.dew.moonridge),
        "construct" | "gadgets" | "keys" | "previous-char" => {
            return Err(format!("condition .{} is not supported yet", f[0]));
        }
        name => match char_key(name) {
            Some(key) => char_field(sim, key, f)?,
            None => return Err(format!("invalid character {name} in character condition")),
        },
    })
}

fn enemy(sim: &Sim, t: &str) -> R<usize> {
    let s = t.strip_prefix('t').unwrap_or(t);
    let Ok(i) = s.parse::<i64>() else {
        return Err(format!("invalid target {s}"));
    };
    if i < 0 || i as usize >= sim.combat.enemies.len() {
        return Err(format!("invalid target {i}"));
    }
    Ok(i as usize)
}

fn char_field(sim: &mut Sim, key: &str, f: &[String]) -> R<Value> {
    if f.len() < 2 {
        return Err(format!("bad character condition; invalid num of fields; expecting at least 2; got {}", f.len()));
    }
    let Some(c) = sim.char_index(key) else {
        return Err(format!("character {key} not in team when evaluating condition"));
    };
    let typ = f[1].as_str();
    // энергия при распределении ветвит бой: чтение — через бой, а не поле
    if typ == "energy" {
        return Ok(Value::Float(sim.energy_value(c)));
    }
    let ch = &sim.chars[c];
    let need3 = || -> R<&str> {
        match f.get(2) {
            Some(s) => Ok(s.as_str()),
            None => Err(format!("bad character {typ} condition; invalid num of fields; expecting at least 3; got 2")),
        }
    };
    if let Some(act) = action_from_name(typ) {
        let t = match f.get(2) {
            Some(s) => s.as_str(),
            None => {
                return Err("bad character ability condition; invalid num of fields; expecting at least 3; got 2"
                    .to_string());
            }
        };
        let active = sim.player.active == c;
        return Ok(match t {
            "cd" => match act {
                Action::Swap => Value::Int(sim.player.swap_cd as i64),
                Action::Dash => {
                    if active && sim.player.dash_lockout {
                        Value::Int((sim.player.dash_cd_expiration - sim.f) as i64)
                    } else if !active && ch.dash_lockout {
                        Value::Int(ch.remaining_dash_cd as i64)
                    } else {
                        Value::Int(0)
                    }
                }
                _ => Value::Int(sim.char_cooldown(c, act) as i64),
            },
            "charge" => Value::Int(sim.char_charges(c, act) as i64),
            "ready" => {
                if act == Action::Swap {
                    Value::Bool(sim.player.swap_cd == 0 || active)
                } else {
                    let kit = ch.kit;
                    Value::Bool(kit.action_ready(sim, c, act, &Params::new()).0)
                }
            }
            t => return Err(format!("bad character ability condition: invalid type {t}")),
        });
    }
    Ok(match typ {
        "cons" => Value::Int(ch.cons),
        "energymax" => Value::Float(ch.energy_max),
        "hp" => Value::Float((ch.hp_ratio * sim.char_max_hp(c)).pin()),
        "hpmax" => Value::Float(sim.char_max_hp(c).pin()),
        "hpratio" => Value::Float(ch.hp_ratio.pin()),
        "normal" => Value::Int(ch.next_normal_counter()),
        "onfield" => Value::Bool(sim.player.active == c),
        "status" | "mods" => Value::Int(ch.status_duration(need3()?, sim.f) as i64),
        "infusion" => {
            need3()?;
            Value::Bool(false)
        }
        "tags" => Value::Int(ch.tag(need3()?)),
        "stats" => {
            let s = need3()?;
            let Some(i) = STATS.iter().position(|&x| x == s) else {
                return Err(format!("invalid stat key {s} in character stat condition"));
            };
            Value::Float(sim.char_stat(c, i).pin())
        }
        "bol" => Value::Float((ch.hp_debt * sim.char_max_hp(c)).pin()),
        "bolratio" => Value::Float(ch.hp_debt.pin()),
        "sets" => {
            let s = need3()?;
            let Some(set) = TABLES.sets.get(s) else {
                return Err(format!("invalid set key {s} in character set condition"));
            };
            Value::Float(ch.sets.get(set).copied().unwrap_or(0) as f64)
        }
        "id" | "weapon" => return Err(format!("condition .{key}.{typ} is not supported yet")),
        _ => return ch.kit.condition(sim, c, &f[1..]),
    })
}

fn action_from_name(s: &str) -> Option<Action> {
    match s {
        "wait" => Some(Action::Wait),
        "delay" => Some(Action::Delay),
        _ => names::Action::from_name(s).map(Action::from_gcsl),
    }
}
