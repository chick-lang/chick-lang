pub use crate::ast::{BinaryOpKind, UnaryOpKind};
type Identifier = String;
use std::collections::HashMap;

#[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
pub struct VarId(pub usize);

#[derive(Debug, Copy, Clone, Hash, PartialEq, Eq)]
pub struct TypeId(pub usize);

pub type ExprTyped = (Expr, TypeId);

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub statements: Vec<Stmt>,
    pub variables: VarTable,
    pub types: TypeTable,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Block(pub Vec<Stmt>);

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Assign {
        target: VarId,
        op: Option<BinaryOpKind>,
        value: ExprTyped,
    },
    Break,
    Continue,
    Expr(Expr),
    For {
        var: VarId,
        iter: ExprTyped,
        body: Block,
    },
    If {
        cond: ExprTyped,
        body: Block,
        else_branch: Option<Block>,
    },
    Let {
        variable: VarId,
        initiator: Option<Expr>,
    },
    Return(ExprTyped),
    While {
        cond: ExprTyped,
        body: Block,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    BinaryOp {
        left: Box<ExprTyped>,
        op: BinaryOpKind,
        right: Box<ExprTyped>,
    },
    Bool(bool),
    Call {
        calee: Box<ExprTyped>,
        args: Vec<ExprTyped>,
    },
    Char(char),
    F32(f32),
    F64(f64),
    I8(i8),
    I16(i16),
    I32(i32),
    I64(i64),
    I128(i128),
    Function {
        args: Vec<VarId>,
        body: Block,
    },
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    U128(u128),
    UnknownFloat(String),
    UnknownInt(String),
    ShortChar(u8),
    String(String),
    UnaryOp {
        target: Box<ExprTyped>,
        op: UnaryOpKind,
    },
    Variable(VarId),
}

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub enum Type {
    //符号付き整数
    I8,
    I16,
    I32,
    I64,
    I128,
    //符号なし整数
    U8,
    U16,
    U32,
    U64,
    U128,
    //浮動小数点数
    F16,
    F32,
    F64,
    F128,
    //文字
    Char,
    ShortChar,
    //真偽値
    Bool,
    //文字列
    String,
    //関数
    Function {
        args: Vec<(VarId, Type)>,
        result: Box<Type>,
    },
    //何も返さない（戻り値用）
    Void,
    //確定していない場合
    Unknown(usize),
}

impl Type {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "i8" => Some(Type::I8),
            "i16" => Some(Type::I16),
            "i32" => Some(Type::I32),
            "i64" => Some(Type::I64),
            "i128" => Some(Type::I128),
            "u8" => Some(Type::U8),
            "u16" => Some(Type::U16),
            "u32" => Some(Type::U32),
            "u64" => Some(Type::U64),
            "u128" => Some(Type::U128),
            "f16" => Some(Type::F16),
            "f32" => Some(Type::F32),
            "f64" => Some(Type::F64),
            "f128" => Some(Type::F128),
            "char" => Some(Type::Char),
            "short_char" => Some(Type::ShortChar),
            "bool" => Some(Type::Bool),
            "string" => Some(Type::String),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeTable {
    pub types: Vec<Type>,
    pub ids: HashMap<Type, TypeId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VarTable {
    pub vars: Vec<VarInfo>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VarInfo {
    pub name: String,
    pub ty: TypeId,
}
