//! Дерево программы ротации.

use std::collections::BTreeMap;

use super::names::Action;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Block(pub Vec<Stmt>);

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Block(Block),
    Assign {
        name: String,
        val: Expr,
    },
    Let {
        name: String,
        ty: Type,
        val: Expr,
    },
    Return(Expr),
    Break,
    Continue,
    Fallthrough,
    /// `els` — либо [`Stmt::If`], либо [`Stmt::Block`].
    If {
        cond: Expr,
        then: Block,
        els: Option<Box<Stmt>>,
    },
    Switch {
        cond: Option<Expr>,
        cases: Vec<(Expr, Block)>,
        default: Option<Block>,
    },
    Fn {
        name: String,
        func: Func,
    },
    While {
        cond: Expr,
        body: Block,
    },
    /// `init` — [`Stmt::Let`] или [`Stmt::Assign`], `post` — [`Stmt::Assign`].
    For {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        post: Option<Box<Stmt>>,
        body: Block,
    },
    Expr(Expr),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Not,
    Neg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    And,
    Or,
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(i64),
    Float(f64),
    /// Строка как в исходнике: с кавычками и экранированием (так хранит gcsim).
    Str(String),
    Ident(String),
    /// `.a.b.c` — путь без точек.
    Field(Vec<String>),
    Call {
        fun: Box<Expr>,
        args: Vec<Expr>,
    },
    /// Действие персонажа: ключ персонажа, действие, параметры.
    Action {
        char: String,
        action: Action,
        params: BTreeMap<String, Expr>,
    },
    Unary {
        op: UnOp,
        right: Box<Expr>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Map(BTreeMap<String, Expr>),
    Lambda(Func),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Func {
    pub args: Vec<(String, Type)>,
    pub result: Type,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Number,
    String,
    Map,
    Fn { args: Vec<Type>, result: Box<Type> },
}
