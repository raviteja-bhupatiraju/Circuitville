//! Syntax tree produced by the parser and walked by the interpreter.
use crate::value::Value;
use std::collections::HashSet;
use std::rc::Rc;

pub type Name = Rc<str>;

/// A set of names, hashed with the interpreter's fast hasher (checked on every variable lookup).
pub type NameSet = HashSet<Name, std::hash::BuildHasherDefault<crate::value::FastHasher>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    LShift,
    RShift,
    BitAnd,
    BitOr,
    BitXor,
    MatMul,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Pos,
    Not,
    Invert,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
    NotIn,
    Is,
    IsNot,
}

#[derive(Clone, Debug)]
pub enum ArgKind {
    Pos,
    Star,
    Kw(Name),
    DoubleStar,
}

#[derive(Clone, Debug)]
pub struct Arg {
    pub kind: ArgKind,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub enum FPart {
    Lit(String),
    /// expression, conversion (`r`, `s`, `a`), format spec (itself made of parts)
    Expr(Expr, Option<char>, Vec<FPart>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompKind {
    List,
    Set,
    Dict,
    Gen,
}

#[derive(Clone, Debug)]
pub struct CompFor {
    pub target: Expr,
    pub iter: Expr,
    pub conds: Vec<Expr>,
}

#[derive(Debug)]
pub struct Comp {
    pub kind: CompKind,
    pub elt: Expr,
    pub val: Option<Expr>,
    pub gens: Vec<CompFor>,
}

#[derive(Clone, Debug)]
pub enum Expr {
    Const(Value),
    Name(Name),
    FString(Rc<Vec<FPart>>),
    List(Vec<Expr>),
    Tuple(Vec<Expr>),
    Set(Vec<Expr>),
    /// `None` key means `**mapping`
    Dict(Vec<(Option<Expr>, Expr)>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    Unary(UnOp, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Compare(Box<Expr>, Vec<(CmpOp, Expr)>),
    IfExp(Box<Expr>, Box<Expr>, Box<Expr>),
    Lambda(Rc<FuncDef>),
    Call(Box<Expr>, Vec<Arg>),
    Attr(Box<Expr>, Name),
    Subscript(Box<Expr>, Box<Expr>),
    Slice(Option<Box<Expr>>, Option<Box<Expr>>, Option<Box<Expr>>),
    Comp(Rc<Comp>),
    Starred(Box<Expr>),
}

#[derive(Debug)]
pub struct Param {
    pub name: Name,
    pub default: Option<Expr>,
}

#[derive(Debug)]
pub struct FuncDef {
    pub name: Name,
    pub params: Vec<Param>,
    pub vararg: Option<Name>,
    pub kwonly: Vec<Param>,
    pub kwarg: Option<Name>,
    pub body: Vec<Stmt>,
    pub locals: NameSet,
    pub globals: NameSet,
    pub nonlocals: NameSet,
    pub line: u32,
}

#[derive(Debug)]
pub struct Handler {
    pub ty: Option<Expr>,
    pub name: Option<Name>,
    pub body: Vec<Stmt>,
    pub line: u32,
}

#[derive(Debug)]
pub struct Stmt {
    pub line: u32,
    pub kind: StmtKind,
}

#[derive(Debug)]
pub enum StmtKind {
    Expr(Expr),
    Assign(Vec<Expr>, Expr),
    AugAssign(Expr, BinOp, Expr),
    If(Vec<(Expr, Vec<Stmt>)>, Vec<Stmt>),
    While(Expr, Vec<Stmt>, Vec<Stmt>),
    For(Expr, Expr, Vec<Stmt>, Vec<Stmt>),
    FuncDef(Rc<FuncDef>),
    ClassDef(Name, Vec<Expr>, Vec<Stmt>),
    Return(Option<Expr>),
    Break,
    Continue,
    Pass,
    Global(Vec<Name>),
    Nonlocal(Vec<Name>),
    Import(Vec<(String, Option<Name>)>),
    FromImport(String, Vec<(Name, Option<Name>)>),
    Try(Vec<Stmt>, Vec<Handler>, Vec<Stmt>, Vec<Stmt>),
    With(Vec<(Expr, Option<Expr>)>, Vec<Stmt>),
    Raise(Option<Expr>, Option<Expr>),
    Assert(Expr, Option<Expr>),
    Del(Vec<Expr>),
}
