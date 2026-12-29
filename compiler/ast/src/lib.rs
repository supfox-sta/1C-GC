//! Typed Enterprise BSL syntax. All ranges refer to UTF-8 bytes in one source.
use enterprise_diagnostics::Span;
use serde::Serialize;

/// Root of a single-file compilation.
#[derive(Debug, Serialize)]
#[serde(tag = "kind")]
pub struct Program {
    pub module: Module,
    pub span: Span,
}

/// Source unit with declarations and executable statements in source order.
#[derive(Debug, Serialize)]
#[serde(tag = "kind")]
pub struct Module {
    pub body: Block,
    pub span: Span,
}

/// Statements between delimiters, excluding the delimiters.
#[derive(Debug, Serialize)]
#[serde(tag = "kind")]
pub struct Block {
    pub statements: Vec<Statement>,
    pub span: Span,
}

/// A named declaration or property, with its original spelling.
#[derive(Debug, Serialize)]
#[serde(tag = "kind")]
pub struct Identifier {
    pub name: String,
    pub span: Span,
}

/// One formal parameter.
#[derive(Debug, Serialize)]
#[serde(tag = "kind")]
pub struct Parameter {
    pub name: Identifier,
    pub span: Span,
}

/// A conditional continuation, including its body.
#[derive(Debug, Serialize)]
#[serde(tag = "kind")]
pub struct ElseIfBranch {
    pub condition: Expression,
    pub body: Block,
    pub span: Span,
}

/// Fallback branch.
#[derive(Debug, Serialize)]
#[serde(tag = "kind")]
pub struct ElseBranch {
    pub body: Block,
    pub span: Span,
}

/// Common location wrapper. JSON embeds the node's fields next to its span.
#[derive(Debug, Serialize)]
pub struct Node<T> {
    pub span: Span,
    #[serde(flatten)]
    pub kind: T,
}

/// One declaration or instruction.
pub type Statement = Node<StatementKind>;

/// Declarations and statements can be matched exhaustively by later passes.
#[derive(Debug, Serialize)]
#[serde(tag = "kind")]
pub enum StatementKind {
    VariableDeclaration {
        name: Identifier,
    },
    ProcedureDeclaration {
        name: Identifier,
        parameters: Vec<Parameter>,
        export: bool,
        body: Block,
    },
    FunctionDeclaration {
        name: Identifier,
        parameters: Vec<Parameter>,
        export: bool,
        body: Block,
    },
    Assignment {
        target: Expression,
        value: Expression,
    },
    ExpressionStatement {
        expression: Expression,
    },
    ReturnStatement {
        value: Option<Expression>,
    },
    IfStatement {
        condition: Expression,
        body: Block,
        else_if: Vec<ElseIfBranch>,
        otherwise: Option<ElseBranch>,
    },
    WhileStatement {
        condition: Expression,
        body: Block,
    },
    ForStatement {
        variable: Identifier,
        start: Expression,
        end: Expression,
        body: Block,
    },
    BreakStatement,
    ContinueStatement,
}

/// An expression with its source range.
pub type Expression = Node<ExpressionKind>;

impl Expression {
    /// Visit immediate expression operands in source order, including call arguments.
    pub fn for_each_child<'a>(&'a self, mut visit: impl FnMut(&'a Expression)) {
        use ExpressionKind::*;
        match &self.kind {
            BinaryExpression { left, right, .. } => {
                visit(left);
                visit(right);
            }
            UnaryExpression { operand, .. } => visit(operand),
            FunctionCall { callee, arguments } => {
                visit(callee);
                arguments.iter().for_each(visit);
            }
            MemberAccess { object, .. } => visit(object),
            IndexAccess { object, index } => {
                visit(object);
                visit(index);
            }
            GroupedExpression { expression } => visit(expression),
            NewExpression { arguments, .. } => arguments.iter().for_each(visit),
            Identifier { .. }
            | IntegerLiteral { .. }
            | FloatLiteral { .. }
            | StringLiteral { .. }
            | BooleanLiteral { .. }
            | UndefinedLiteral => {}
        }
    }
}

/// Expressions preserve explicit grouping and do not resolve names or types.
#[derive(Debug, Serialize)]
#[serde(tag = "kind")]
pub enum ExpressionKind {
    IntegerLiteral {
        value: i64,
    },
    FloatLiteral {
        value: f64,
    },
    StringLiteral {
        value: String,
    },
    BooleanLiteral {
        value: bool,
    },
    UndefinedLiteral,
    Identifier {
        name: String,
    },
    BinaryExpression {
        left: Box<Expression>,
        operator: BinaryOp,
        right: Box<Expression>,
    },
    UnaryExpression {
        operator: UnaryOp,
        operand: Box<Expression>,
    },
    FunctionCall {
        callee: Box<Expression>,
        arguments: Vec<Expression>,
    },
    MemberAccess {
        object: Box<Expression>,
        member: Identifier,
    },
    IndexAccess {
        object: Box<Expression>,
        index: Box<Expression>,
    },
    GroupedExpression {
        expression: Box<Expression>,
    },
    NewExpression {
        name: Identifier,
        arguments: Vec<Expression>,
    },
}

/// Unary operators with canonical JSON spelling.
#[derive(Debug, Serialize, PartialEq, Eq, Copy, Clone)]
pub enum UnaryOp {
    #[serde(rename = "+")]
    Plus,
    #[serde(rename = "-")]
    Minus,
    #[serde(rename = "Не")]
    Not,
}

/// Binary operators with canonical JSON spelling.
#[derive(Debug, Serialize, PartialEq, Eq, Copy, Clone)]
pub enum BinaryOp {
    #[serde(rename = "+")]
    Add,
    #[serde(rename = "-")]
    Subtract,
    #[serde(rename = "*")]
    Multiply,
    #[serde(rename = "/")]
    Divide,
    #[serde(rename = "%")]
    Remainder,
    #[serde(rename = "=")]
    Equal,
    #[serde(rename = "<>")]
    NotEqual,
    #[serde(rename = ">")]
    Greater,
    #[serde(rename = "<")]
    Less,
    #[serde(rename = ">=")]
    GreaterEqual,
    #[serde(rename = "<=")]
    LessEqual,
    #[serde(rename = "И")]
    And,
    #[serde(rename = "Или")]
    Or,
}
