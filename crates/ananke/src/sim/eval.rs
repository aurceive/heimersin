//! Исполнение программы gcsl, как у gcsim: программа идёт, пока не встретит действие; действие
//! уходит в бой, и бой идёт до места, где ему нужно следующее. Бой кончился — программа
//! останавливается. Значения, области видимости и проверки — те же, что у gcsim (в том числе
//! его странности: `return` внутри цикла цикл не прерывает, ошибки в `init` и `post` у `for`
//! молча пропускаются).

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use super::character::Value;
use super::event::{Args, Ev};
use super::geom::pt;
use super::mods::{self, Kind};
use super::run::ActionEval;
use super::types::{Action, AuraMod, Params, TargetRef, ZERO_DUR};
use super::{Sim, SimResult};
use crate::gcsl::ast::{BinOp, Block, Expr, Func, Stmt, Type, UnOp};
use crate::gcsl::names::{self, STATS, TABLES};

#[derive(Clone, Copy)]
struct Num {
    i: i64,
    f: f64,
    float: bool,
}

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ctrl {
    Break,
    Continue,
    Fallthrough,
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

struct FuncVal<'p> {
    func: &'p Func,
    env: Rc<Env<'p>>,
}

/// Значение. `Nil` — пустой результат (пустой блок), у gcsim это nil, а не null.
#[derive(Clone)]
enum Obj<'p> {
    Nil,
    Null,
    Num(Num),
    Str(Rc<str>),
    Fun(Rc<FuncVal<'p>>),
    Bif(Bif),
    Map(Rc<BTreeMap<String, Obj<'p>>>),
    Ret(Box<Obj<'p>>),
    Ctrl(Ctrl),
}

impl Obj<'_> {
    fn typ(&self) -> Result<&'static str, String> {
        Ok(match self {
            Obj::Nil => return Err("panic: nil value".into()),
            Obj::Null => "null",
            Obj::Num(_) => "number",
            Obj::Str(_) => "string",
            Obj::Fun(_) => "function",
            Obj::Bif(_) => "builtin_function",
            Obj::Map(_) => "map",
            Obj::Ret(_) => "return",
            Obj::Ctrl(_) => "control",
        })
    }
    fn inspect(&self) -> Result<String, String> {
        Ok(match self {
            Obj::Nil => return Err("panic: nil value".into()),
            Obj::Null => "null".into(),
            Obj::Num(n) if n.float => go_float(n.f),
            Obj::Num(n) => n.i.to_string(),
            Obj::Str(s) => s.to_string(),
            Obj::Fun(_) => "function".into(),
            Obj::Bif(_) => "built-in function".into(),
            Obj::Map(m) => {
                let mut s = String::from("[");
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 {
                        s += ", ";
                    }
                    s += &format!("{k} = {}", v.inspect()?);
                }
                s + "]"
            }
            Obj::Ret(r) => r.inspect()?,
            Obj::Ctrl(Ctrl::Break) => "break".into(),
            Obj::Ctrl(Ctrl::Continue) => "continue".into(),
            Obj::Ctrl(Ctrl::Fallthrough) => "fallthrough".into(),
        })
    }
    fn truthy(&self) -> bool {
        match self {
            Obj::Num(n) => n.truthy(),
            Obj::Str(_) => true,
            _ => false,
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

type Var<'p> = Rc<RefCell<Obj<'p>>>;

struct Env<'p> {
    parent: Option<Rc<Env<'p>>>,
    vars: RefCell<HashMap<String, Var<'p>>>,
}

impl<'p> Env<'p> {
    fn new(parent: Option<Rc<Env<'p>>>) -> Rc<Env<'p>> {
        Rc::new(Env { parent, vars: RefCell::new(HashMap::new()) })
    }
    fn get(&self, s: &str) -> Result<Var<'p>, String> {
        if let Some(v) = self.vars.borrow().get(s) {
            return Ok(v.clone());
        }
        match &self.parent {
            Some(p) => p.get(s),
            None => Err(format!("variable {s} does not exist")),
        }
    }
    fn has_own(&self, s: &str) -> bool {
        self.vars.borrow().contains_key(s)
    }
    fn set(&self, s: &str, o: Obj<'p>) {
        self.vars.borrow_mut().insert(s.to_string(), Rc::new(RefCell::new(o)));
    }
}

enum Stop {
    /// Бой кончился (или упал — тогда ошибка в `Eval::sim_err`).
    Terminated,
    Err(String),
}

impl From<String> for Stop {
    fn from(s: String) -> Stop {
        Stop::Err(s)
    }
}

type R<T> = Result<T, Stop>;

struct Eval<'s> {
    sim: &'s mut Sim,
    sim_err: Option<String>,
}

/// Бой по программе: от первого кадра до конца.
pub fn run(sim: &mut Sim, prog: &Block) -> SimResult<()> {
    sim.start()?;
    if !sim.run.awaiting {
        return Ok(());
    }
    let mut e = Eval { sim, sim_err: None };
    let global = Env::new(None);
    for (name, b) in BIFS {
        global.set(name, Obj::Bif(b));
    }
    match e.block(prog, &global) {
        Ok(_) => e.sim.finish(),
        Err(Stop::Terminated) => match e.sim_err.take() {
            Some(err) => Err(err),
            None => Ok(()),
        },
        Err(Stop::Err(err)) => Err(err),
    }
}

/// Двоичная операция над значениями — та же, что при свёртке констант в разборе.
fn bin(op: BinOp, l: &Obj, r: &Obj) -> Result<Num, String> {
    let c = |o: &Obj| -> Result<Expr, String> {
        match o {
            Obj::Num(n) if n.float => Ok(Expr::Float(n.f)),
            Obj::Num(n) => Ok(Expr::Int(n.i)),
            Obj::Str(_) => Ok(Expr::Str(String::new())),
            o => Err(format!(
                "binary expression does not evaluate to a comparable variable, got {} ",
                o.inspect()?
            )),
        }
    };
    let e = Expr::Binary { op, left: Box::new(c(l)?), right: Box::new(c(r)?) };
    const_num(&e)
}

fn un(op: UnOp, r: &Obj) -> Result<Num, String> {
    let right = match r {
        Obj::Num(n) if n.float => Expr::Float(n.f),
        Obj::Num(n) => Expr::Int(n.i),
        Obj::Str(_) => Expr::Str(String::new()),
        o => {
            return Err(format!(
                "unary expression does not evaluate to a comparable variable, got {} ",
                o.inspect()?
            ));
        }
    };
    const_num(&Expr::Unary { op, right: Box::new(right) })
}

fn const_num(e: &Expr) -> Result<Num, String> {
    match crate::gcsl::parse::eval_const(e)? {
        Expr::Int(i) => Ok(Num::int(i)),
        Expr::Float(f) => Ok(Num::float(f)),
        _ => unreachable!(),
    }
}

fn char_key(name: &str) -> Option<&'static str> {
    TABLES.chars.get(name).map(|s| s.as_str())
}

impl<'s> Eval<'s> {
    fn block<'p>(&mut self, b: &'p Block, env: &Rc<Env<'p>>) -> R<Obj<'p>> {
        let scope = Env::new(Some(env.clone()));
        let mut last = Obj::Nil;
        for s in b.0.iter() {
            let v = self.stmt(s, &scope)?;
            if matches!(v, Obj::Ret(_) | Obj::Ctrl(_)) {
                return Ok(v);
            }
            last = v;
        }
        Ok(last)
    }

    fn stmt<'p>(&mut self, s: &'p Stmt, env: &Rc<Env<'p>>) -> R<Obj<'p>> {
        match s {
            Stmt::Block(b) => self.block(b, env),
            Stmt::Let { name, val, .. } => {
                let res = self.expr(val, env)?;
                if env.has_own(name) {
                    return Err(format!("variable {name} already exists; cannot redeclare").into());
                }
                env.set(name, res);
                Ok(Obj::Null)
            }
            Stmt::Fn { name, func } => {
                if env.has_own(name) {
                    return Err(format!("function {name} already exists; cannot redeclare").into());
                }
                let f = FuncVal { func, env: Env::new(Some(env.clone())) };
                env.set(name, Obj::Fun(Rc::new(f)));
                Ok(Obj::Null)
            }
            Stmt::Assign { name, val } => {
                let res = self.expr(val, env)?;
                let v = env.get(name)?;
                *v.borrow_mut() = res.clone();
                Ok(res)
            }
            Stmt::Return(e) => Ok(Obj::Ret(Box::new(self.expr(e, env)?))),
            Stmt::Break => Ok(Obj::Ctrl(Ctrl::Break)),
            Stmt::Continue => Ok(Obj::Ctrl(Ctrl::Continue)),
            Stmt::Fallthrough => Ok(Obj::Ctrl(Ctrl::Fallthrough)),
            Stmt::If { cond, then, els } => {
                if self.expr(cond, env)?.truthy() {
                    self.block(then, env)
                } else if let Some(e) = els {
                    self.stmt(e, env)
                } else {
                    Ok(Obj::Null)
                }
            }
            Stmt::While { cond, body } => {
                loop {
                    if !self.expr(cond, env)?.truthy() {
                        break;
                    }
                    if let Obj::Ctrl(Ctrl::Break) = self.block(body, env)? {
                        break;
                    }
                }
                Ok(Obj::Null)
            }
            Stmt::For { init, cond, post, body } => {
                let scope = Env::new(Some(env.clone()));
                if let Some(i) = init {
                    if let Err(Stop::Terminated) = self.stmt(i, &scope) {
                        return Err(Stop::Terminated);
                    }
                }
                loop {
                    if let Some(c) = cond {
                        if !self.expr(c, &scope)?.truthy() {
                            break;
                        }
                    }
                    if let Obj::Ctrl(Ctrl::Break) = self.block(body, &scope)? {
                        break;
                    }
                    if let Some(p) = post {
                        if let Err(Stop::Terminated) = self.stmt(p, &scope) {
                            return Err(Stop::Terminated);
                        }
                    }
                }
                Ok(Obj::Null)
            }
            Stmt::Switch { cond, cases, default } => {
                let c = match cond {
                    Some(c) => self.expr(c, env)?,
                    None => Obj::Null,
                };
                let v = match c {
                    Obj::Null => None,
                    Obj::Num(n) => Some(n),
                    o => {
                        return Err(format!(
                            "switch condition does not evaluate to a number, got {}",
                            o.inspect()?
                        )
                        .into());
                    }
                };
                let mut ft = false;
                let mut found = false;
                for (ce, body) in cases.iter() {
                    let c = match self.expr(ce, env)? {
                        Obj::Num(n) => n,
                        o => {
                            return Err(format!(
                                "switch case condition does not evaluate to a number, got {}",
                                o.inspect()?
                            )
                            .into());
                        }
                    };
                    let hit = match v {
                        None => c.truthy(),
                        Some(v) => c.to_f() == v.to_f(),
                    };
                    if hit || ft {
                        found = true;
                        match self.block(body, env)? {
                            Obj::Ctrl(Ctrl::Fallthrough) => ft = true,
                            Obj::Ctrl(Ctrl::Break) => return Ok(Obj::Null),
                            Obj::Ctrl(Ctrl::Continue) => {}
                            res => return Ok(res),
                        }
                    }
                }
                if !found || ft {
                    return match default {
                        None => Ok(Obj::Null),
                        Some(d) => self.block(d, env),
                    };
                }
                Ok(Obj::Null)
            }
            Stmt::Expr(e) => self.expr(e, env),
        }
    }

    fn expr<'p>(&mut self, e: &'p Expr, env: &Rc<Env<'p>>) -> R<Obj<'p>> {
        Ok(match e {
            Expr::Int(i) => Obj::Num(Num::int(*i)),
            Expr::Float(f) => Obj::Num(Num::float(*f)),
            Expr::Str(s) => Obj::Str(s.trim_matches('"').into()),
            Expr::Lambda(func) => Obj::Fun(Rc::new(FuncVal { func, env: Env::new(Some(env.clone())) })),
            Expr::Ident(name) => env.get(name)?.borrow().clone(),
            Expr::Unary { op, right } => {
                let r = self.expr(right, env)?;
                Obj::Num(un(*op, &r)?)
            }
            Expr::Binary { op, left, right } => {
                let l = self.expr(left, env)?;
                let r = self.expr(right, env)?;
                Obj::Num(bin(*op, &l, &r)?)
            }
            Expr::Call { fun, args } => {
                let f = self.expr(fun, env)?;
                self.call(f, args, env)?
            }
            Expr::Action { char, action, params } => {
                // у gcsim действие — вызов `execute_action(персонаж, действие, параметры)`
                let f = env.get("execute_action")?.borrow().clone();
                let Obj::Bif(Bif::ExecuteAction) = f else {
                    return Err("redefined execute_action is not supported yet".to_string().into());
                };
                let mut p = BTreeMap::new();
                for (k, v) in params.iter() {
                    p.insert(k.clone(), self.expr(v, env)?);
                }
                let key = char_key(char).unwrap_or(char);
                self.execute_action(key, Action::from_gcsl(*action), &p)?;
                Obj::Null
            }
            Expr::Field(path) => match self.field(path)? {
                Value::Bool(b) => Obj::Num(bton(b)),
                Value::Int(i) => Obj::Num(Num::int(i)),
                Value::Float(f) => Obj::Num(Num::float(f)),
            },
            Expr::Map(m) => {
                let mut r = BTreeMap::new();
                for (k, v) in m.iter() {
                    r.insert(k.clone(), self.expr(v, env)?);
                }
                Obj::Map(Rc::new(r))
            }
        })
    }

    fn call<'p>(&mut self, f: Obj<'p>, args: &'p [Expr], env: &Rc<Env<'p>>) -> R<Obj<'p>> {
        let fv = match f {
            Obj::Bif(b) => return self.bif(b, args, env),
            Obj::Fun(fv) => fv,
            _ => return Err("invalid function call".to_string().into()),
        };
        if args.len() != fv.func.args.len() {
            return Err("unmatched number of params for fn".to_string().into());
        }
        let local = Env::new(Some(fv.env.clone()));
        for (i, (name, _)) in fv.func.args.iter().enumerate() {
            let p = self.expr(&args[i], env)?;
            local.set(name, p);
        }
        let number = matches!(fv.func.result, Type::Number);
        match self.block(&fv.func.body, &local)? {
            Obj::Ret(r) => Ok(*r),
            Obj::Null if number => Ok(Obj::Num(Num::int(0))),
            Obj::Null => Ok(Obj::Null),
            Obj::Num(n) if number => Ok(Obj::Num(n)),
            res => Err(format!("fn returned an invalid type; got {}", res.inspect()?).into()),
        }
    }

    fn args<'p>(&mut self, args: &'p [Expr], env: &Rc<Env<'p>>, types: &[&str]) -> R<Vec<Obj<'p>>> {
        if args.len() != types.len() {
            return Err(format!("invalid number of params (expected {}, got {})", types.len(), args.len()).into());
        }
        let mut out = Vec::with_capacity(types.len());
        for (i, t) in types.iter().enumerate() {
            let o = self.expr(&args[i], env)?;
            if o.typ()? != *t {
                return Err(format!("argument #{} should evaluate to {t}, got {}", i + 1, o.typ()?).into());
            }
            out.push(o);
        }
        Ok(out)
    }

    fn send(&mut self, a: ActionEval) -> R<()> {
        if let Err(e) = self.sim.exec_action(Some(a)) {
            self.sim_err = Some(e);
            return Err(Stop::Terminated);
        }
        if !self.sim.run.awaiting {
            return Err(Stop::Terminated);
        }
        Ok(())
    }

    fn execute_action(&mut self, key: &str, action: Action, p: &BTreeMap<String, Obj>) -> R<()> {
        let mut params = Params::new();
        for (k, v) in p.iter() {
            let Obj::Num(n) = v else {
                return Err(format!("map params should evaluate to a number, got {}", v.inspect()?).into());
            };
            params.insert(k.clone(), go_f2i(n.to_f()) as i32 as i64);
        }
        let Some(c) = self.sim.char_index(key) else {
            return Err(format!("can't execute action: {key} is not on this team").into());
        };
        if c != self.sim.player.active {
            self.send(ActionEval { char: c, action: Action::Swap, param: Params::new() })?;
        }
        self.send(ActionEval { char: c, action, param: params })
    }

    fn num(o: &Obj) -> Num {
        match o {
            Obj::Num(n) => *n,
            _ => unreachable!(),
        }
    }

    fn enemy_index(&self, o: &Obj, what: &str) -> R<usize> {
        let idx = Self::num(o).to_i();
        let n = self.sim.combat.enemies.len() as i64;
        if idx < 1 || idx > n {
            return Err(format!("index for {what} is invalid, should be between 1 and {n}, got {idx}").into());
        }
        Ok(idx as usize - 1)
    }

    fn bif<'p>(&mut self, b: Bif, args: &'p [Expr], env: &Rc<Env<'p>>) -> R<Obj<'p>> {
        let f1 = |o: &Obj| Obj::Num(Num::float(Self::num(o).to_f()));
        Ok(match b {
            Bif::F => Obj::Num(Num::int(self.sim.f as i64)),
            Bif::Rand | Bif::RandNorm => {
                return Err("rand and randnorm are not supported: ananke takes every branch instead".to_string().into());
            }
            Bif::Print => {
                for a in args {
                    self.expr(a, env)?.inspect()?;
                }
                Obj::Null
            }
            Bif::Wait | Bif::Delay => {
                let o = self.args(args, env, &["number"])?;
                let f = Self::num(&o[0]).to_i();
                if f < 0 {
                    return Ok(Obj::Null);
                }
                let action = if b == Bif::Wait { Action::Wait } else { Action::Delay };
                let mut param = Params::new();
                param.insert("f".into(), f as i32 as i64);
                let active = self.sim.player.active;
                self.send(ActionEval { char: active, action, param })?;
                Obj::Null
            }
            Bif::Type => {
                if args.len() != 1 {
                    return Err("invalid number of params for type".to_string().into());
                }
                let t = self.expr(&args[0], env)?;
                Obj::Str(t.typ()?.into())
            }
            Bif::ExecuteAction => {
                return Err("execute_action with numeric keys is not supported yet".to_string().into());
            }
            Bif::SetPlayerPos => {
                let o = self.args(args, env, &["number", "number"])?;
                let p = pt(Self::num(&o[0]).to_f(), Self::num(&o[1]).to_f());
                self.sim.set_player_pos(p);
                self.sim.player_dir_to_closest_enemy();
                Obj::Num(bton(true))
            }
            Bif::SetParticleDelay => {
                let o = self.args(args, env, &["string", "number"])?;
                let Obj::Str(name) = &o[0] else { unreachable!() };
                let delay = Self::num(&o[1]).to_i();
                let Some(key) = char_key(name) else {
                    return Err(format!("set_particle_delay first argument {name} is not a valid character").into());
                };
                let Some(c) = self.sim.char_index(key) else {
                    return Err(format!("set_particle_delay: {name} is not on this team").into());
                };
                self.sim.chars[c].particle_delay = delay as i32;
                Obj::Null
            }
            Bif::SetSwapIcd => {
                let o = self.args(args, env, &["number"])?;
                let f = Self::num(&o[0]).to_i();
                if f < 0 {
                    return Err(format!("invald value for set_swap_icd, expected non-negative integer, got {f}").into());
                }
                self.sim.player.swap_icd = f as i32;
                Obj::Null
            }
            Bif::SetDefaultTarget => {
                let o = self.args(args, env, &["number"])?;
                let i = self.enemy_index(&o[0], "set_default_target")?;
                self.sim.combat.default_target = self.sim.combat.enemies[i].base.key;
                self.sim.player_dir_to_closest_enemy();
                Obj::Null
            }
            Bif::SetTargetPos => {
                let o = self.args(args, env, &["number", "number", "number"])?;
                let i = self.enemy_index(&o[0], "set_default_target")?;
                let p = pt(Self::num(&o[1]).to_f(), Self::num(&o[2]).to_f());
                self.sim.combat.enemies[i].base.hitbox.set_pos(p);
                self.sim.player_dir_to_closest_enemy();
                Obj::Null
            }
            Bif::KillTarget | Bif::IsTargetDead => {
                if !self.sim.flags.damage_mode {
                    return Err("damage mode is not activated".to_string().into());
                }
                return Err("kill_target and is_target_dead are not supported yet".to_string().into());
            }
            Bif::PickUpCrystallize => return Err("pick_up_crystallize is not supported yet".to_string().into()),
            Bif::SetStartingVerdantDew => {
                return Err("set_starting_verdant_dew is not supported yet".to_string().into());
            }
            Bif::Movement => {
                let o = self.args(args, env, &["number"])?;
                let f = Self::num(&o[0]).to_f();
                if f < 0.0 {
                    return Err(format!("invalid value for movement, expected non-negative number, got {f}").into());
                }
                self.sim.emit(Ev::Movement, &mut Args::Movement(f));
                Obj::Null
            }
            Bif::IsEven => {
                let o = self.args(args, env, &["number"])?;
                Obj::Num(bton(Self::num(&o[0]).to_i() % 2 == 0))
            }
            Bif::Sin | Bif::Cos | Bif::Asin | Bif::Acos => {
                let o = self.args(args, env, &["number"])?;
                let v = Self::num(&o[0]).to_f();
                let r = match b {
                    Bif::Sin => v.sin(),
                    Bif::Cos => v.cos(),
                    Bif::Asin => v.asin(),
                    _ => v.acos(),
                };
                let _ = f1;
                Obj::Num(Num::float(r))
            }
            Bif::SetOnTick => return Err("set_on_tick is not supported yet".to_string().into()),
        })
    }

    /// Условие `.a.b.c`.
    fn field(&self, f: &[String]) -> R<Value> {
        let sim = &*self.sim;
        let need = |n: usize, what: &str| -> R<()> {
            if f.len() < n {
                return Err(format!(
                    "bad {what} condition; invalid num of fields; expecting at least {n}; got {}",
                    f.len()
                )
                .into());
            }
            Ok(())
        };
        Ok(match f[0].as_str() {
            "debuff" => {
                need(4, "debuff")?;
                let e = self.enemy(&f[2])?;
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
                    t => return Err(format!("bad debuff condition: invalid type {t}").into()),
                }
            }
            "element" => {
                need(3, "element")?;
                let e = self.enemy(&f[1])?;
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
                    x => return Err(format!("bad element condition: invalid element {x}").into()),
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
                let e = self.enemy(&f[1])?;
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
                    return Err("panic: index out of range".to_string().into());
                };
                match action_from_name(a) {
                    Some(a) => Value::Int(a as i64),
                    None => return Err(format!("bad action condition: invalid action {a}").into()),
                }
            }
            "previous-action" => Value::Int(sim.player.last_action.typ as i64),
            "airborne" => Value::Bool(sim.player.airborne != super::player::Airborne::Grounded),
            "construct" | "gadgets" | "dew" | "verdant-dew" | "moonridge-dew" | "keys" | "previous-char" => {
                return Err(format!("condition .{} is not supported yet", f[0]).into());
            }
            name => match char_key(name) {
                Some(key) => self.char_field(key, f)?,
                None => return Err(format!("invalid character {name} in character condition").into()),
            },
        })
    }

    fn enemy(&self, t: &str) -> R<usize> {
        let s = t.strip_prefix('t').unwrap_or(t);
        let Ok(i) = s.parse::<i64>() else {
            return Err(format!("invalid target {s}").into());
        };
        if i < 0 || i as usize >= self.sim.combat.enemies.len() {
            return Err(format!("invalid target {i}").into());
        }
        Ok(i as usize)
    }

    fn char_field(&self, key: &str, f: &[String]) -> R<Value> {
        let sim = &*self.sim;
        if f.len() < 2 {
            return Err(format!("bad character condition; invalid num of fields; expecting at least 2; got {}", f.len()).into());
        }
        let Some(c) = sim.char_index(key) else {
            return Err(format!("character {key} not in team when evaluating condition").into());
        };
        let ch = &sim.chars[c];
        let typ = f[1].as_str();
        let need3 = || -> R<&str> {
            match f.get(2) {
                Some(s) => Ok(s.as_str()),
                None => Err(format!("bad character {typ} condition; invalid num of fields; expecting at least 3; got 2").into()),
            }
        };
        if let Some(act) = action_from_name(typ) {
            let t = match f.get(2) {
                Some(s) => s.as_str(),
                None => {
                    return Err("bad character ability condition; invalid num of fields; expecting at least 3; got 2"
                        .to_string()
                        .into());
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
                        Value::Bool(ch.kit.action_ready(sim, c, act, &Params::new()).0)
                    }
                }
                t => return Err(format!("bad character ability condition: invalid type {t}").into()),
            });
        }
        Ok(match typ {
            "cons" => Value::Int(ch.cons),
            "energy" => Value::Float(ch.energy),
            "energymax" => Value::Float(ch.energy_max),
            "hp" => Value::Float(ch.hp_ratio * sim.char_max_hp(c)),
            "hpmax" => Value::Float(sim.char_max_hp(c)),
            "hpratio" => Value::Float(ch.hp_ratio),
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
                    return Err(format!("invalid stat key {s} in character stat condition").into());
                };
                Value::Float(sim.char_stat(c, i))
            }
            "bol" => Value::Float(ch.hp_debt),
            "bolratio" => Value::Float(ch.hp_debt / sim.char_max_hp(c)),
            "sets" => {
                let s = need3()?;
                let Some(set) = TABLES.sets.get(s) else {
                    return Err(format!("invalid set key {s} in character set condition").into());
                };
                Value::Float(ch.sets.get(set).copied().unwrap_or(0) as f64)
            }
            "id" | "weapon" => return Err(format!("condition .{key}.{typ} is not supported yet").into()),
            _ => return Ok(ch.kit.condition(sim, c, &f[1..])?),
        })
    }
}

fn action_from_name(s: &str) -> Option<Action> {
    match s {
        "wait" => Some(Action::Wait),
        "delay" => Some(Action::Delay),
        _ => names::Action::from_name(s).map(Action::from_gcsl),
    }
}
