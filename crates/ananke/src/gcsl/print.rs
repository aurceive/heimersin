//! Канонический вид разбора, общий с эталоном `gcsimref parse`: программа — S-выражение,
//! описание — JSON. Дробные числа — биты f64 в шестнадцатеричном виде, чтобы сравнение было точным.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde_json::{Map, Value, json};

use super::ast::{BinOp, Block, Expr, Func, Stmt, Type, UnOp};
use super::config::{Config, Stats};
use super::names::{STATS, hex};

/// Программа как S-выражение.
pub fn sexpr(b: &Block) -> String {
    let mut s = String::new();
    block(&mut s, b);
    s
}

fn block(s: &mut String, b: &Block) {
    s.push_str("(block");
    for st in &b.0 {
        s.push(' ');
        stmt(s, st);
    }
    s.push(')');
}

fn stmt(s: &mut String, st: &Stmt) {
    match st {
        Stmt::Block(b) => block(s, b),
        Stmt::Assign { name, val } => {
            write!(s, "(assign {name} ").unwrap();
            expr(s, val);
            s.push(')');
        }
        Stmt::Let { name, ty, val } => {
            write!(s, "(let {name} ").unwrap();
            typ(s, ty);
            s.push(' ');
            expr(s, val);
            s.push(')');
        }
        Stmt::Return(e) => {
            s.push_str("(return ");
            expr(s, e);
            s.push(')');
        }
        Stmt::Break => s.push_str("(break)"),
        Stmt::Continue => s.push_str("(continue)"),
        Stmt::Fallthrough => s.push_str("(fallthrough)"),
        Stmt::If { cond, then, els } => {
            s.push_str("(if ");
            expr(s, cond);
            s.push(' ');
            block(s, then);
            if let Some(e) = els {
                s.push(' ');
                stmt(s, e);
            }
            s.push(')');
        }
        Stmt::Switch {
            cond,
            cases,
            default,
        } => {
            s.push_str("(switch ");
            match cond {
                Some(c) => expr(s, c),
                None => s.push('_'),
            }
            for (c, b) in cases {
                s.push_str(" (case ");
                expr(s, c);
                s.push(' ');
                block(s, b);
                s.push(')');
            }
            if let Some(b) = default {
                s.push_str(" (default ");
                block(s, b);
                s.push(')');
            }
            s.push(')');
        }
        Stmt::Fn { name, func: f } => {
            write!(s, "(fn {name} ").unwrap();
            func(s, f);
            s.push(')');
        }
        Stmt::While { cond, body } => {
            s.push_str("(while ");
            expr(s, cond);
            s.push(' ');
            block(s, body);
            s.push(')');
        }
        Stmt::For {
            init,
            cond,
            post,
            body,
        } => {
            s.push_str("(for ");
            match init {
                Some(i) => stmt(s, i),
                None => s.push('_'),
            }
            s.push(' ');
            match cond {
                Some(c) => expr(s, c),
                None => s.push('_'),
            }
            s.push(' ');
            match post {
                Some(p) => stmt(s, p),
                None => s.push('_'),
            }
            s.push(' ');
            block(s, body);
            s.push(')');
        }
        Stmt::Expr(e) => expr(s, e),
    }
}

fn map(s: &mut String, m: &BTreeMap<String, Expr>) {
    s.push_str("(map");
    for (k, v) in m {
        write!(s, " {k}=").unwrap();
        expr(s, v);
    }
    s.push(')');
}

fn expr(s: &mut String, e: &Expr) {
    match e {
        Expr::Int(i) => write!(s, "(i {i})").unwrap(),
        Expr::Float(f) => write!(s, "(f {})", hex(*f)).unwrap(),
        Expr::Str(v) => write!(s, "(s {}:{v})", v.len()).unwrap(),
        Expr::Ident(v) => s.push_str(v),
        Expr::Field(path) => {
            s.push_str("(field");
            for p in path {
                s.push(' ');
                s.push_str(p);
            }
            s.push(')');
        }
        Expr::Call { fun, args } => {
            s.push_str("(call ");
            expr(s, fun);
            for a in args {
                s.push(' ');
                expr(s, a);
            }
            s.push(')');
        }
        Expr::Action {
            char,
            action,
            params,
        } => {
            write!(s, "(action {char} {} ", action.name()).unwrap();
            map(s, params);
            s.push(')');
        }
        Expr::Unary { op, right } => {
            s.push_str(match op {
                UnOp::Not => "(not ",
                UnOp::Neg => "(sub ",
            });
            expr(s, right);
            s.push(')');
        }
        Expr::Binary { op, left, right } => {
            let name = match op {
                BinOp::And => "and",
                BinOp::Or => "or",
                BinOp::Eq => "eq",
                BinOp::Ne => "ne",
                BinOp::Gt => "gt",
                BinOp::Ge => "ge",
                BinOp::Lt => "lt",
                BinOp::Le => "le",
                BinOp::Add => "add",
                BinOp::Sub => "sub",
                BinOp::Mul => "mul",
                BinOp::Div => "div",
            };
            write!(s, "({name} ").unwrap();
            expr(s, left);
            s.push(' ');
            expr(s, right);
            s.push(')');
        }
        Expr::Map(m) => map(s, m),
        Expr::Lambda(f) => {
            s.push_str("(lambda ");
            func(s, f);
            s.push(')');
        }
    }
}

fn func(s: &mut String, f: &Func) {
    s.push('(');
    for (i, (name, ty)) in f.args.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        write!(s, "({name} ").unwrap();
        typ(s, ty);
        s.push(')');
    }
    s.push_str(") ");
    typ(s, &f.result);
    s.push(' ');
    block(s, &f.body);
}

fn typ(s: &mut String, t: &Type) {
    match t {
        Type::Number => s.push_str("number"),
        Type::String => s.push_str("string"),
        Type::Map => s.push_str("map"),
        Type::Fn { args, result } => {
            s.push_str("(fntype (");
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    s.push(' ');
                }
                typ(s, a);
            }
            s.push_str(") ");
            typ(s, result);
            s.push(')');
        }
    }
}

/// Ненулевые характеристики.
fn stats(v: &Stats) -> Value {
    let mut m = Map::new();
    for (i, x) in v.iter().enumerate() {
        if *x != 0.0 {
            m.insert(STATS[i].to_string(), json!(hex(*x)));
        }
    }
    Value::Object(m)
}

/// Пустые параметры — null, как у эталона.
fn params(p: &BTreeMap<String, i64>) -> Value {
    if p.is_empty() { Value::Null } else { json!(p) }
}

fn pos(p: &[f64; 3]) -> Value {
    json!([hex(p[0]), hex(p[1]), hex(p[2])])
}

/// Описание как JSON.
pub fn config(c: &Config) -> Value {
    let chars: Vec<Value> = c
        .characters
        .iter()
        .map(|ch| {
            json!({
                "key": ch.key,
                "element": ch.element.name(),
                "level": ch.level,
                "max_level": ch.max_level,
                "cons": ch.cons,
                "talents": ch.talents,
                "params": params(&ch.params),
                "weapon": {
                    "key": ch.weapon.key, "refine": ch.weapon.refine, "level": ch.weapon.level,
                    "max_level": ch.weapon.max_level, "params": params(&ch.weapon.params),
                },
                "sets": ch.sets,
                "set_params": ch.set_params.iter().filter(|(_, v)| !v.is_empty()).collect::<BTreeMap<_, _>>(),
                "stats": stats(&ch.stats),
                "stats_by_label": ch.stats_by_label.iter().map(|(k, v)| (k.clone(), stats(v))).collect::<Map<_, _>>(),
                "random_substats": ch.random_substats.as_ref().map(|r| json!({
                    "rarity": r.rarity, "sand": r.sand.name(), "goblet": r.goblet.name(), "circlet": r.circlet.name(),
                })),
                "react_bonus": ch.react_bonus.iter().filter(|(_, v)| **v != 0.0).map(|(k, v)| (k.to_string(), json!(hex(*v)))).collect::<Map<_, _>>(),
            })
        })
        .collect();
    let targets: Vec<Value> = c
        .targets
        .iter()
        .map(|t| {
            json!({
                "level": t.level,
                "hp": hex(t.hp),
                "resist": t.resist.iter().filter(|(_, v)| **v != 0.0).map(|(k, v)| (k.name().to_string(), json!(hex(*v)))).collect::<Map<_, _>>(),
                "pos": pos(&t.pos),
                "particle_threshold": hex(t.particle_threshold),
                "particle_drop_count": hex(t.particle_drop_count),
                "particle_element": t.particle_element.name(),
                "freeze_resist": hex(t.freeze_resist),
                "monster_name": t.monster_name,
                "modified": t.modified,
            })
        })
        .collect();
    let s = &c.settings;
    let d = &s.delays;
    let mut errors = c.errors.clone();
    errors.sort();
    json!({
        "characters": if chars.is_empty() { Value::Null } else { json!(chars) },
        "initial_char": c.initial_char,
        "targets": if targets.is_empty() { Value::Null } else { json!(targets) },
        "player_pos": pos(&c.player_pos),
        "energy": {
            "active": c.energy.active, "once": c.energy.once, "start": c.energy.start,
            "end": c.energy.end, "amount": c.energy.amount,
        },
        "hurt": {
            "active": c.hurt.active, "once": c.hurt.once, "start": c.hurt.start, "end": c.hurt.end,
            "min": hex(c.hurt.min), "max": hex(c.hurt.max), "element": c.hurt.element.name(),
        },
        "settings": {
            "damage_mode": s.damage_mode, "hitlag": s.hitlag, "defhalt": s.defhalt,
            "ignore_burst_energy": s.ignore_burst_energy, "iterations": s.iterations,
            "duration": hex(s.duration), "workers": s.workers,
            "delays": [d.skill, d.burst, d.attack, d.charge, d.aim, d.dash, d.jump, d.swap],
        },
        "errors": errors,
    })
}
