use super::{Builtin, Category::*, Pass, State, SymbolId};
use crate::hir::{Expr, Type, Type::*, Value as V};
use enterprise_ast::{BinaryOp as B, Expression, ExpressionKind as E, UnaryOp as U};
use enterprise_diagnostics::Span;

impl Pass<'_> {
    pub(super) fn constrain(&mut self, expr: &mut Expr, ty: Type) {
        if let V::Load(id) = expr.op
            && expr.ty == Unknown
            && self.symbols[id].category == Parameter
            && ty.concrete()
        {
            self.symbols[id].ty = ty;
            expr.ty = ty;
        }
    }

    pub(super) fn expr(&mut self, e: &Expression, state: &State, discard: bool) -> Expr {
        let span = &e.span;
        let (ty, op) = match &e.kind {
            E::IntegerLiteral { value } => (Integer, V::Integer(*value)),
            E::FloatLiteral { value } => (Float, V::Float(*value)),
            E::StringLiteral { value } => (String, V::String(value.clone())),
            E::BooleanLiteral { value } => (Boolean, V::Boolean(*value)),
            E::UndefinedLiteral => (Undefined, V::Undefined),
            E::GroupedExpression { expression } => return self.expr(expression, state, discard),
            E::Identifier { name } => {
                if let Some(id) = self.resolve(name, span) {
                    if !matches!(self.symbols[id].category, Variable | Parameter) {
                        self.issue("S0004", span, "Укажите аргументы вызова", Some(id));
                        (Error, V::Invalid)
                    } else if !state.contains(&id) {
                        self.issue(
                            "S0013",
                            span,
                            format!("«{name}» может быть не инициализирована"),
                            Some(id),
                        );
                        (Error, V::Invalid)
                    } else {
                        (self.symbols[id].ty, V::Load(id))
                    }
                } else {
                    (Error, V::Invalid)
                }
            }
            E::UnaryExpression { operator, operand } => {
                let mut v = self.expr(operand, state, false);
                if *operator == U::Not {
                    self.constrain(&mut v, Boolean);
                }
                let ty = if v.ty.concrete()
                    && !(if *operator == U::Not {
                        v.ty == Boolean
                    } else {
                        v.ty.numeric()
                    }) {
                    self.issue("S0004", span, "Несовместимый тип унарного операнда", None);
                    Error
                } else {
                    v.ty
                };
                (ty, V::Unary(*operator, Box::new(v)))
            }
            E::BinaryExpression {
                left,
                operator,
                right,
            } => {
                let mut a = self.expr(left, state, false);
                let mut b = self.expr(right, state, false);
                let t = self.binary(*operator, &mut a, &mut b, span);
                let common = if *operator == B::Divide || a.ty == Float || b.ty == Float {
                    Float
                } else {
                    Integer
                };
                (
                    t,
                    V::Binary(
                        *operator,
                        Box::new(a.widen(common)),
                        Box::new(b.widen(common)),
                    ),
                )
            }
            E::FunctionCall { callee, arguments } => {
                let args = arguments
                    .iter()
                    .map(|arg| self.expr(arg, state, false))
                    .collect();
                if let E::Identifier { name } = &callee.kind {
                    if let Some(id) = self.resolve(name, &callee.span) {
                        self.call(id, args, span, discard)
                    } else {
                        (Error, V::Invalid)
                    }
                } else {
                    let inner = self.expr(callee, state, false);
                    if inner.ty != Error {
                        self.issue("S0004", span, "Вызов требует имени подпрограммы", None);
                    }
                    (Error, V::Invalid)
                }
            }
            E::NewExpression { name, arguments } => {
                for arg in arguments {
                    self.expr(arg, state, false);
                }
                self.issue(
                    "S0001",
                    &name.span,
                    format!("Неизвестный тип «{}»", name.name),
                    None,
                );
                (Error, V::Invalid)
            }
            E::IndexAccess { object, .. } | E::MemberAccess { object, .. } => {
                let obj = self.expr(object, state, false);
                if let E::IndexAccess { index, .. } = &e.kind {
                    self.expr(index, state, false);
                }
                if obj.ty != Error {
                    self.issue(
                        "S0004",
                        span,
                        "Индексы и свойства для этого типа не поддерживаются",
                        None,
                    );
                }
                (Error, V::Invalid)
            }
        };
        Expr {
            span: span.clone(),
            ty,
            op,
        }
    }

    fn resolve(&mut self, name: &str, span: &Span) -> Option<SymbolId> {
        let id = self.lookup(name);
        if let Some(i) = id {
            self.symbols[i].references.push(span.clone());
            self.read.insert(i);
        } else {
            self.issue(
                "S0001",
                span,
                format!("Неизвестный идентификатор «{name}»"),
                None,
            );
        }
        id
    }

    fn binary(&mut self, op: B, a: &mut Expr, b: &mut Expr, span: &Span) -> Type {
        use B::*;
        if a.ty == Error || b.ty == Error {
            return Error;
        }
        if matches!(op, And | Or) {
            self.constrain(a, Boolean);
            self.constrain(b, Boolean);
        } else if op == Remainder {
            self.constrain(a, Integer);
            self.constrain(b, Integer);
        } else {
            self.constrain(a, b.ty);
            self.constrain(b, a.ty);
        }
        let (x, y) = (a.ty, b.ty);
        if x == Unknown || y == Unknown {
            return Unknown;
        }
        let numeric = x.numeric() && y.numeric();
        match op {
            And | Or if x == Boolean && y == Boolean => Boolean,
            Equal | NotEqual if numeric || x == y => Boolean,
            Less | Greater | LessEqual | GreaterEqual if numeric || x == String && y == String => {
                Boolean
            }
            Add if x == String && y == String => String,
            Remainder if x == Integer && y == Integer => Integer,
            Add | Subtract | Multiply | Divide if numeric => {
                if x == Float || y == Float || op == Divide {
                    Float
                } else {
                    Integer
                }
            }
            _ => {
                self.issue(
                    "S0004",
                    span,
                    format!("Операция {op:?} несовместима с {x:?} и {y:?}"),
                    None,
                );
                Error
            }
        }
    }

    fn call(&mut self, id: SymbolId, mut args: Vec<Expr>, span: &Span, discard: bool) -> (Type, V) {
        let Some(arity) = self.symbols[id].arity else {
            self.issue(
                "S0004",
                span,
                "Значение не является подпрограммой",
                Some(id),
            );
            return (Error, V::Invalid);
        };
        if arity != args.len() {
            self.issue(
                "S0005",
                span,
                format!("Ожидалось аргументов: {arity}, получено: {}", args.len()),
                Some(id),
            );
            return (Error, V::Invalid);
        }
        let mut ty = self.symbols[id].ty;
        match self.symbols[id].builtin {
            Some(Builtin::Min | Builtin::Max) => {
                ty = Integer;
                for arg in &args {
                    if arg.ty == Float {
                        ty = Float;
                    } else if arg.ty.concrete() && !arg.ty.numeric() {
                        self.issue("S0006", &arg.span, "Ожидалось число", None);
                        return (Error, V::Invalid);
                    } else if !arg.ty.concrete() {
                        return (arg.ty, V::Invalid);
                    }
                }
                args = args.into_iter().map(|a| a.widen(ty)).collect();
            }
            Some(Builtin::Number) => {
                if matches!(args[0].ty, Boolean | Undefined) {
                    self.issue(
                        "S0006",
                        &args[0].span,
                        "Число принимает число или строку",
                        None,
                    );
                    ty = Error;
                }
            }
            Some(_) => {}
            None => {
                for (i, arg) in args.iter_mut().enumerate() {
                    let pid = self.symbols[id].parameters[i];
                    let expected = self.symbols[pid].ty;
                    if arg.ty.concrete()
                        && (expected == Unknown || expected == Integer && arg.ty == Float)
                    {
                        self.symbols[pid].ty = arg.ty;
                    } else if expected.concrete() {
                        self.constrain(arg, expected);
                        if arg.ty.concrete()
                            && arg.ty != expected
                            && !(arg.ty == Integer && expected == Float)
                        {
                            self.issue(
                                "S0006",
                                &arg.span,
                                format!("Ожидался {expected:?}, получен {:?}", arg.ty),
                                Some(pid),
                            );
                            ty = Error;
                        }
                    }
                }
                args = args
                    .into_iter()
                    .zip(&self.symbols[id].parameters)
                    .map(|(a, &p)| a.widen(self.symbols[p].ty))
                    .collect();
            }
        }
        if ty == Void && !discard {
            self.issue("S0008", span, "Процедура не возвращает значение", Some(id));
            ty = Error;
        }
        if args.iter().any(|a| a.ty == Error) {
            ty = Error;
        }
        (ty, V::Call(id, args))
    }
}
