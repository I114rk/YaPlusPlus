use crate::lexer::Pos;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Binary {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Builtin {
    Print,
    Write,
    Input,
    Len,
    Range,
    Push,
    Pop,
    String,
    Number,
    Int,
    Args,
    Abs,
    Sqrt,
    Pow,
    Min,
    Max,
    Round,
    Floor,
    Ceil,
    ReadText,
    WriteText,
    Exists,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Slot {
    Global(usize),
    Local(usize),
}

#[derive(Serialize, Deserialize)]
pub enum Op {
    Number(f64),
    Text(String),
    Bool(bool),
    Null,
    List(usize),
    Load(Slot),
    Store(Slot),
    Index,
    SetIndex,
    Neg,
    Not,
    CheckBool,
    Binary(Binary),
    Drop,
    Jump(usize),
    JumpFalse(usize),
    JumpKeep(bool, usize),
    Call(usize, usize),
    Native(Builtin, usize),
    Return,
}

#[derive(Serialize, Deserialize)]
pub struct Function {
    pub name: String,
    pub slots: usize,
    pub code: Vec<(Pos, Op)>,
}

#[derive(Serialize, Deserialize)]
pub struct Program {
    pub file: String,
    pub globals: usize,
    pub functions: Vec<Function>,
}
