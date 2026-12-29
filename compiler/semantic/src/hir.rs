//! Typed high-level representation. IDs index the owning Analysis.
use enterprise_ast::{BinaryOp, UnaryOp};
use enterprise_diagnostics::Span;
use serde::Serialize;

/// Symbol index in one compilation.
pub type SymbolId = usize;
/// Module (0) or routine scope.
pub type ScopeId = usize;

/// Static and internal types.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub enum Type {
    Integer,
    Float,
    Boolean,
    String,
    Undefined,
    Void,
    Unknown,
    Error,
}
impl Type {
    pub(crate) fn numeric(self) -> bool {
        matches!(self, Self::Integer | Self::Float)
    }
    pub(crate) fn concrete(self) -> bool {
        !matches!(self, Self::Error | Self::Unknown | Self::Void)
    }
}

/// Resolved module. Routine signatures include parameter IDs and result type.
#[derive(Debug, Serialize)]
pub struct Program {
    pub body: Vec<Statement>,
    pub routines: Vec<Routine>,
}
/// A callable and its body.
#[derive(Debug, Serialize)]
pub struct Routine {
    pub id: SymbolId,
    pub parameters: Vec<(SymbolId, Type)>,
    pub result: Type,
    pub body: Vec<Statement>,
    pub span: Span,
}
/// A typed instruction at a source location.
#[derive(Debug, Serialize)]
pub struct Statement {
    pub span: Span,
    pub ty: Type,
    pub op: Instruction,
}
/// Structured control flow before MIR.
#[derive(Debug, Serialize)]
pub enum Instruction {
    Declare(SymbolId),
    Assign(SymbolId, Expr),
    Evaluate(Expr),
    Return(Option<Expr>),
    If {
        branches: Vec<(Expr, Vec<Statement>)>,
        otherwise: Vec<Statement>,
    },
    While(Expr, Vec<Statement>),
    For(SymbolId, Expr, Expr, Vec<Statement>),
    Break,
    Continue,
}
/// Resolved expression. Grouping has already been applied.
#[derive(Debug, Serialize)]
pub struct Expr {
    pub span: Span,
    pub ty: Type,
    pub op: Value,
}
/// Constants, references, conversions and operations.
#[derive(Debug, Serialize)]
pub enum Value {
    Integer(i64),
    Float(f64),
    Boolean(bool),
    String(String),
    Undefined,
    Load(SymbolId),
    CastFloat(Box<Expr>),
    Unary(UnaryOp, Box<Expr>),
    Binary(BinaryOp, Box<Expr>, Box<Expr>),
    Call(SymbolId, Vec<Expr>),
    Invalid,
}
impl Expr {
    pub(crate) fn widen(self, to: Type) -> Self {
        if self.ty == Type::Integer && to == Type::Float {
            Self {
                span: self.span.clone(),
                ty: to,
                op: Value::CastFloat(Box::new(self)),
            }
        } else {
            self
        }
    }
}
