//! Monomorphic analysis of one Enterprise BSL module.
mod expressions;
pub mod hir;
mod statements;
#[cfg(test)]
mod tests;
use Category::*;
use enterprise_ast::{Block, Program, StatementKind as S};
use enterprise_diagnostics::Span;
use hir::{ScopeId, SymbolId, Type};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// Declaration category. Builtins use constrained signatures instead of user parameters.
#[derive(Debug, Serialize, PartialEq, Eq, Clone, Copy)]
pub enum Category {
    Variable,
    Parameter,
    Function,
    Procedure,
    BuiltinFunction,
    BuiltinProcedure,
}
/// Builtin argument and return rules.
#[derive(Debug, Serialize, Clone, Copy)]
pub enum Builtin {
    Print,
    Text,
    Number,
    Min,
    Max,
}
impl Builtin {
    fn arity(self) -> usize {
        if matches!(self, Self::Min | Self::Max) {
            2
        } else {
            1
        }
    }
}

/// Lexical ownership. Branches share their containing scope.
#[derive(Debug, Serialize)]
pub struct Scope {
    pub id: ScopeId,
    pub parent: Option<ScopeId>,
    pub owner: Option<SymbolId>,
    pub span: Span,
}
/// Cross-reference record. Synthetic declarations have no source range.
#[derive(Debug, Serialize)]
pub struct Symbol {
    pub id: SymbolId,
    pub name: String,
    pub normalized: String,
    pub category: Category,
    pub ty: Type,
    pub scope: ScopeId,
    pub declaration: Option<Span>,
    pub export: bool,
    pub references: Vec<Span>,
    pub parameters: Vec<SymbolId>,
    pub builtin: Option<Builtin>,
    pub arity: Option<usize>,
}
/// Source diagnostic with an optional related declaration.
#[derive(Debug, Serialize)]
pub struct Issue {
    pub code: &'static str,
    pub message: String,
    pub span: Span,
    pub related: Option<Span>,
    pub warning: bool,
}
/// Partial data remains available even when lowering fails.
#[derive(Debug, Serialize)]
pub struct Analysis {
    pub symbols: Vec<Symbol>,
    pub scopes: Vec<Scope>,
    pub diagnostics: Vec<Issue>,
    pub hir: Option<hir::Program>,
}

type State = HashSet<SymbolId>;

fn finalize_returns(mut body: Vec<hir::Statement>, result: Type) -> Vec<hir::Statement> {
    fn statements(body: &mut [hir::Statement], result: Type) {
        for statement in body {
            match &mut statement.op {
                hir::Instruction::Return(Some(value)) => {
                    if result == Type::Float && value.ty == Type::Integer {
                        let inner = std::mem::replace(
                            value,
                            hir::Expr {
                                span: statement.span.clone(),
                                ty: Type::Error,
                                op: hir::Value::Invalid,
                            },
                        );
                        *value = hir::Expr {
                            span: inner.span.clone(),
                            ty: Type::Float,
                            op: hir::Value::CastFloat(Box::new(inner)),
                        };
                    } else {
                        value.ty = result;
                    }
                }
                hir::Instruction::If {
                    branches,
                    otherwise,
                } => {
                    for (_, branch) in branches {
                        statements(branch, result);
                    }
                    statements(otherwise, result);
                }
                hir::Instruction::While(_, nested) | hir::Instruction::For(_, _, _, nested) => {
                    statements(nested, result);
                }
                _ => {}
            }
        }
    }
    statements(&mut body, result);
    body
}

struct Pass<'a> {
    symbols: Vec<Symbol>,
    scopes: Vec<Scope>,
    names: Vec<HashMap<String, SymbolId>>,
    scope: ScopeId,
    issues: Vec<Issue>,
    read: State,
    seed: &'a [Type],
    loops: usize,
    returns: HashMap<SymbolId, Type>,
}

impl<'a> Pass<'a> {
    fn issue(
        &mut self,
        code: &'static str,
        span: &Span,
        message: impl Into<String>,
        id: Option<SymbolId>,
    ) {
        if self.issues.len() < 256
            || (!code.starts_with('W') && self.issues.iter().all(|d| d.warning))
        {
            self.issues.push(Issue {
                code,
                span: span.clone(),
                message: message.into(),
                related: id.and_then(|i| self.symbols[i].declaration.clone()),
                warning: code.starts_with('W'),
            });
        }
    }
    fn lookup(&self, name: &str) -> Option<SymbolId> {
        let key = name.to_lowercase();
        self.names[self.scope]
            .get(&key)
            .or_else(|| self.names[0].get(&key))
            .copied()
    }
    fn declare(
        &mut self,
        name: &str,
        span: Option<Span>,
        category: Category,
        ty: Type,
    ) -> SymbolId {
        let normalized = name.to_lowercase();
        if let Some(id) = self.lookup(name)
            && (self.symbols[id].scope == self.scope || self.symbols[id].category != Variable)
        {
            if let Some(s) = span {
                self.issue(
                    "S0002",
                    &s,
                    format!("Повторное объявление «{name}»"),
                    Some(id),
                );
            }
            return id;
        }
        let id = self.symbols.len();
        self.names[self.scope].insert(normalized.clone(), id);
        let ty = if matches!(category, Parameter | Function) {
            self.seed.get(id).copied().unwrap_or(ty)
        } else {
            ty
        };
        self.symbols.push(Symbol {
            id,
            name: name.into(),
            normalized,
            category,
            ty,
            scope: self.scope,
            declaration: span,
            export: false,
            references: vec![],
            parameters: vec![],
            builtin: None,
            arity: None,
        });
        id
    }
    fn register(&mut self, module: &'a Block) -> Vec<(ScopeId, &'a Block, Span)> {
        use Builtin::*;
        for (name, rule, ty) in [
            ("Сообщить", Print, Type::Void),
            ("Строка", Text, Type::String),
            ("Число", Number, Type::Float),
            ("Мин", Min, Type::Unknown),
            ("Макс", Max, Type::Unknown),
        ] {
            let id = self.declare(
                name,
                None,
                if ty == Type::Void {
                    BuiltinProcedure
                } else {
                    BuiltinFunction
                },
                ty,
            );
            self.symbols[id].builtin = Some(rule);
            self.symbols[id].arity = Some(rule.arity());
        }
        let mut routines = vec![];
        for stmt in &module.statements {
            if let S::FunctionDeclaration {
                name, body, export, ..
            }
            | S::ProcedureDeclaration {
                name, body, export, ..
            } = &stmt.kind
            {
                let function = matches!(stmt.kind, S::FunctionDeclaration { .. });
                let next = self.symbols.len();
                let id = self.declare(
                    &name.name,
                    Some(name.span.clone()),
                    if function { Function } else { Procedure },
                    if function { Type::Unknown } else { Type::Void },
                );
                if id != next {
                    continue;
                }
                self.symbols[id].export = *export;
                let scope = self.scopes.len();
                self.scopes.push(Scope {
                    id: scope,
                    parent: Some(0),
                    owner: Some(id),
                    span: stmt.span.clone(),
                });
                self.names.push(HashMap::new());
                routines.push((scope, body, stmt.span.clone()));
            }
        }
        // Parameters are registered after all module callables to catch conflicts.
        for stmt in &module.statements {
            if let S::FunctionDeclaration { parameters, .. }
            | S::ProcedureDeclaration { parameters, .. } = &stmt.kind
            {
                let Some(scope) = self
                    .scopes
                    .iter()
                    .find(|s| s.owner.is_some() && s.span == stmt.span)
                else {
                    continue;
                };
                self.scope = scope.id;
                let Some(id) = scope.owner else { continue };
                for p in parameters {
                    let pid =
                        self.declare(&p.name.name, Some(p.span.clone()), Parameter, Type::Unknown);
                    if self.symbols[pid].category == Parameter {
                        self.symbols[id].parameters.push(pid);
                    }
                }
                self.symbols[id].arity = Some(self.symbols[id].parameters.len());
                self.scope = 0;
            }
        }
        routines
    }
    fn run(mut self, module: &'a Block) -> Analysis {
        let routines = self.register(module);
        let mut globals = State::new();
        let (body, _) = self.block(module, &mut globals);
        let mut lowered = vec![];
        for (scope, body, span) in routines {
            self.scope = scope;
            let Some(id) = self.scopes[scope].owner else {
                continue;
            };
            let mut state = globals.clone();
            state.extend(&self.symbols[id].parameters);
            let (body, falls) = self.block(body, &mut state);
            if self.symbols[id].category == Function {
                if falls {
                    self.issue(
                        "S0015",
                        &span,
                        "Функция должна вернуть значение на каждом пути",
                        Some(id),
                    );
                }
                if let Some(&ty) = self.returns.get(&id) {
                    self.symbols[id].ty = ty;
                }
            }
            lowered.push(hir::Routine {
                id,
                parameters: self.symbols[id]
                    .parameters
                    .iter()
                    .map(|&p| (p, self.symbols[p].ty))
                    .collect(),
                result: self.symbols[id].ty,
                body: finalize_returns(body, self.symbols[id].ty),
                span,
            });
        }
        for id in 0..self.symbols.len() {
            let s = &self.symbols[id];
            let Some(span) = s.declaration.clone() else {
                continue;
            };
            let name = s.name.clone();
            if s.ty == Type::Unknown
                && (s.category == Parameter
                    || (s.category == Function
                        && !self
                            .issues
                            .iter()
                            .any(|d| !d.warning && d.related.as_ref() == Some(&span))))
            {
                self.issue(
                    "S0014",
                    &span,
                    format!("Не удалось вывести тип «{name}»"),
                    None,
                );
            }
            if matches!(self.symbols[id].category, Parameter | Variable) && !self.read.contains(&id)
            {
                self.issue(
                    if self.symbols[id].category == Parameter {
                        "W0003"
                    } else {
                        "W0002"
                    },
                    &span,
                    format!("«{name}» не используется"),
                    None,
                );
            }
        }
        let hir = self
            .issues
            .iter()
            .all(|d| d.warning)
            .then_some(hir::Program {
                body,
                routines: lowered,
            });
        Analysis {
            symbols: self.symbols,
            scopes: self.scopes,
            diagnostics: self.issues,
            hir,
        }
    }
}

/// Resolve and infer to a bounded fixed point. Calls never recursively analyze a body.
pub fn analyze(program: &Program) -> Analysis {
    let mut seed = vec![];
    for round in 0..64 {
        let mut result = Pass {
            symbols: vec![],
            scopes: vec![Scope {
                id: 0,
                parent: None,
                owner: None,
                span: program.span.clone(),
            }],
            names: vec![HashMap::new()],
            scope: 0,
            issues: vec![],
            read: State::new(),
            seed: &seed,
            loops: 0,
            returns: HashMap::new(),
        }
        .run(&program.module.body);
        let next: Vec<_> = result.symbols.iter().map(|s| s.ty).collect();
        if seed == next {
            return result;
        }
        if round == 63 {
            result.hir = None;
            result.diagnostics.push(Issue {
                code: "S0014",
                message: "Превышен предел вывода типов".into(),
                span: program.span.clone(),
                related: None,
                warning: false,
            });
            return result;
        }
        seed = next;
    }
    unreachable!("bounded iteration always returns")
}
