use super::{Category::*, Pass, State, SymbolId};
use crate::hir::{Expr, Instruction as I, Statement, Type::*};
use enterprise_ast::{Block, Expression, ExpressionKind as E, StatementKind as S};
use enterprise_diagnostics::Span;

impl Pass<'_> {
    fn condition(&mut self, e: &Expression, state: &State) -> Expr {
        let mut v = self.expr(e, state, false);
        self.constrain(&mut v, Boolean);
        if v.ty.concrete() && v.ty != Boolean {
            self.issue("S0009", &e.span, "Условие должно иметь тип Булево", None);
        }
        v
    }

    fn assign(&mut self, name: &str, span: &Span, value: &mut Expr, state: &mut State) -> SymbolId {
        let id = self
            .lookup(name)
            .unwrap_or_else(|| self.declare(name, Some(span.clone()), Variable, Unknown));
        if !matches!(self.symbols[id].category, Variable | Parameter) {
            self.issue(
                "S0003",
                span,
                "Нельзя присвоить значение подпрограмме",
                Some(id),
            );
            return id;
        }
        let ty = self.symbols[id].ty;
        self.constrain(value, ty);
        if ty == Unknown {
            self.symbols[id].ty = value.ty;
        } else if ty.concrete()
            && value.ty.concrete()
            && ty != value.ty
            && !(ty == Float && value.ty == Integer)
        {
            self.issue(
                "S0003",
                &value.span,
                format!("«{name}» имеет тип {ty:?}, присваивается {:?}", value.ty),
                Some(id),
            );
        }
        if self.symbols[id].declaration.as_ref() != Some(span) {
            self.symbols[id].references.push(span.clone());
        }
        state.insert(id);
        id
    }

    fn loop_body(&mut self, body: &Block, mut state: State) -> Vec<Statement> {
        self.loops += 1;
        let result = self.block(body, &mut state).0;
        self.loops -= 1;
        result
    }

    pub(super) fn block(&mut self, block: &Block, state: &mut State) -> (Vec<Statement>, bool) {
        let mut out = vec![];
        let mut falls = true;
        for stmt in &block.statements {
            let span = &stmt.span;
            if matches!(
                stmt.kind,
                S::FunctionDeclaration { .. } | S::ProcedureDeclaration { .. }
            ) {
                continue;
            }
            if !falls {
                self.issue("W0001", span, "Недостижимая инструкция", None);
            }
            let mut ty = Void;
            let op = match &stmt.kind {
                S::VariableDeclaration { name } => {
                    I::Declare(self.declare(&name.name, Some(name.span.clone()), Variable, Unknown))
                }
                S::Assignment { target, value } => {
                    let mut v = self.expr(value, state, false);
                    if let E::Identifier { name } = &target.kind {
                        let id = self.assign(name, &target.span, &mut v, state);
                        ty = self.symbols[id].ty;
                        I::Assign(id, v.widen(ty))
                    } else {
                        self.expr(target, state, false);
                        self.issue(
                            "S0003",
                            &target.span,
                            "Присваивание свойствам и индексам пока не поддерживается",
                            None,
                        );
                        ty = Error;
                        I::Evaluate(v)
                    }
                }
                S::ExpressionStatement { expression } => {
                    I::Evaluate(self.expr(expression, state, true))
                }
                S::ReturnStatement { value } => {
                    let mut val = value.as_ref().map(|e| self.expr(e, state, false));
                    if let Some(id) = self.scopes[self.scope].owner {
                        if self.symbols[id].category == Procedure {
                            if val.is_some() {
                                self.issue(
                                    "S0012",
                                    span,
                                    "Процедура не может возвращать значение",
                                    Some(id),
                                );
                            }
                        } else if let Some(v) = val {
                            let prior = self.returns.get(&id).copied().unwrap_or(Unknown);
                            if prior.concrete()
                                && v.ty.concrete()
                                && prior != v.ty
                                && !(prior.numeric() && v.ty.numeric())
                            {
                                self.issue("S0007", span, "Несовместимые типы возврата", Some(id));
                            }
                            if v.ty.concrete() && !(prior == Float && v.ty == Integer) {
                                self.returns.insert(id, v.ty);
                            }
                            ty = self.symbols[id].ty;
                            val = Some(v.widen(ty));
                        } else {
                            self.issue("S0015", span, "Функция должна вернуть значение", Some(id));
                        }
                    } else {
                        self.issue("S0012", span, "Возврат вне подпрограммы", None);
                    }
                    falls = false;
                    I::Return(val)
                }
                S::BreakStatement | S::ContinueStatement => {
                    let br = matches!(stmt.kind, S::BreakStatement);
                    if self.loops == 0 {
                        self.issue(
                            if br { "S0010" } else { "S0011" },
                            span,
                            "Управление циклом вне цикла",
                            None,
                        );
                    }
                    falls = false;
                    if br { I::Break } else { I::Continue }
                }
                S::IfStatement {
                    condition,
                    body,
                    else_if,
                    otherwise,
                } => {
                    let mut paths = Vec::new();
                    let mut branches = vec![];
                    for (c, b) in std::iter::once((condition, body))
                        .chain(else_if.iter().map(|b| (&b.condition, &b.body)))
                    {
                        let test = self.condition(c, state);
                        let mut inner = state.clone();
                        let (code, open) = self.block(b, &mut inner);
                        if open {
                            paths.push(inner);
                        }
                        branches.push((test, code));
                    }
                    let otherwise = if let Some(b) = otherwise {
                        let mut inner = state.clone();
                        let (code, open) = self.block(&b.body, &mut inner);
                        if open {
                            paths.push(inner);
                        }
                        code
                    } else {
                        paths.push(state.clone());
                        vec![]
                    };
                    if let Some(mut merged) = paths.pop() {
                        for path in paths {
                            merged.retain(|id| path.contains(id));
                        }
                        *state = merged;
                    } else {
                        falls = false;
                    }
                    I::If {
                        branches,
                        otherwise,
                    }
                }
                S::WhileStatement { condition, body } => I::While(
                    self.condition(condition, state),
                    self.loop_body(body, state.clone()),
                ),
                S::ForStatement {
                    variable,
                    start,
                    end,
                    body,
                } => {
                    let mut a = self.expr(start, state, false);
                    let mut b = self.expr(end, state, false);
                    for v in [&mut a, &mut b] {
                        self.constrain(v, Integer);
                        if v.ty.concrete() && v.ty != Integer {
                            self.issue("S0009", &v.span, "Граница Для должна быть целой", None);
                        }
                    }
                    let mut inner = state.clone();
                    let id = self.assign(&variable.name, &variable.span, &mut a, &mut inner);
                    if self.symbols[id].ty == Float {
                        self.issue(
                            "S0009",
                            &variable.span,
                            "Счётчик должен быть целым",
                            Some(id),
                        );
                    }
                    self.read.insert(id);
                    I::For(id, a, b, self.loop_body(body, inner))
                }
                _ => continue,
            };
            out.push(Statement {
                span: span.clone(),
                ty,
                op,
            });
        }
        (out, falls)
    }
}
