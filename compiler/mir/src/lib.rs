//! Typed, non-SSA control flow. Block and local indices belong to a single function.
pub use enterprise_ast::{BinaryOp as B, UnaryOp as U};
use enterprise_diagnostics::Span;
pub use enterprise_semantic::hir::Type as Ty;
use enterprise_semantic::{
    Analysis, Builtin, Category,
    hir::{self, Instruction as I, Value as V},
};
use std::collections::HashMap;
mod passes;
pub type LocalId = usize;
pub type BlockId = usize;
pub type FunctionId = usize;
#[derive(Debug)]
pub struct MirModule {
    pub functions: Vec<MirFunction>,
    pub entry: FunctionId,
}
#[derive(Debug)]
pub struct MirFunction {
    pub name: String,
    pub params: usize,
    pub result: Ty,
    pub locals: Vec<Ty>,
    pub blocks: Vec<BasicBlock>,
    pub span: Span,
}
#[derive(Debug, Default)]
pub struct BasicBlock {
    pub instructions: Vec<Instruction>,
    pub end: Option<Terminator>,
}
#[derive(Debug)]
pub struct Instruction {
    pub dst: Option<LocalId>,
    pub op: Op,
    pub span: Span,
}
#[derive(Debug, Clone)]
pub enum Constant {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
}
#[derive(Debug, Clone)]
pub enum Op {
    Const(Constant),
    Copy(LocalId),
    Cast(LocalId),
    Unary(U, LocalId),
    Binary(B, LocalId, LocalId),
    Call(FunctionId, Vec<LocalId>),
    Print(LocalId),
}
#[derive(Debug, Clone)]
pub enum Terminator {
    Return(Option<LocalId>),
    Jump(BlockId),
    Branch(LocalId, BlockId, BlockId),
    Unreachable,
}
#[derive(Debug)]
pub struct Error {
    pub code: &'static str,
    pub span: Span,
    pub message: &'static str,
}
fn unsupported(span: Span) -> Error {
    Error {
        code: "E0401",
        span,
        message: "Конструкция или тип пока не поддерживается нативным backend",
    }
}

pub fn lower(a: &Analysis) -> Result<MirModule, Error> {
    let h = a.hir.as_ref().ok_or_else(|| unsupported(0..0))?;
    if let Some(s) = h.body.first() {
        return Err(unsupported(s.span.clone()));
    }
    let ids: HashMap<_, _> = h
        .routines
        .iter()
        .enumerate()
        .map(|(i, r)| (r.id, i))
        .collect();
    let mut entry = None;
    let mut functions = vec![];
    for r in &h.routines {
        let sym = &a.symbols[r.id];
        if sym.normalized == "главная" {
            if entry.is_some()
                || !sym.export
                || !r.parameters.is_empty()
                || sym.category != Category::Procedure
            {
                return Err(Error {
                    code: "E0402",
                    span: r.span.clone(),
                    message: "Ожидается единственная Процедура Главная() Экспорт",
                });
            }
            entry = Some(functions.len());
        }
        if !matches!(r.result, Ty::Integer | Ty::Boolean | Ty::Float | Ty::Void)
            || r.parameters.iter().any(|(_, t)| !scalar(*t))
        {
            return Err(unsupported(r.span.clone()));
        }
        let mut l = Lower {
            a,
            ids: &ids,
            vars: HashMap::new(),
            current: 0,
            loops: vec![],
            f: MirFunction {
                name: sym.name.clone(),
                params: r.parameters.len(),
                result: r.result,
                locals: vec![],
                blocks: vec![BasicBlock::default()],
                span: r.span.clone(),
            },
        };
        for &(id, ty) in &r.parameters {
            l.var(id, ty);
        }
        l.body(&r.body)?;
        l.finish(if r.result == Ty::Void {
            Terminator::Return(None)
        } else {
            Terminator::Unreachable
        });
        functions.push(l.f);
    }
    let entry = entry.ok_or(Error {
        code: "E0403",
        span: 0..0,
        message: "Нет точки входа Главная() Экспорт",
    })?;
    Ok(MirModule { functions, entry })
}
fn scalar(t: Ty) -> bool {
    matches!(t, Ty::Integer | Ty::Float | Ty::Boolean | Ty::String)
}
struct Lower<'a> {
    a: &'a Analysis,
    ids: &'a HashMap<usize, usize>,
    vars: HashMap<usize, usize>,
    current: usize,
    loops: Vec<(usize, usize)>,
    f: MirFunction,
}
impl Lower<'_> {
    fn local(&mut self, t: Ty) -> usize {
        self.f.locals.push(t);
        self.f.locals.len() - 1
    }
    fn var(&mut self, id: usize, t: Ty) -> usize {
        if let Some(&v) = self.vars.get(&id) {
            return v;
        }
        let v = self.local(t);
        self.vars.insert(id, v);
        v
    }
    fn finish(&mut self, t: Terminator) {
        self.f.blocks[self.current].end.get_or_insert(t);
    }
    fn emit(&mut self, dst: Option<usize>, op: Op, span: Span) {
        self.f.blocks[self.current]
            .instructions
            .push(Instruction { dst, op, span })
    }
    fn block(&mut self) -> usize {
        self.f.blocks.push(BasicBlock::default());
        self.f.blocks.len() - 1
    }
    fn go(&mut self, to: usize) {
        self.finish(Terminator::Jump(to));
        self.current = to;
    }
    fn expr(&mut self, e: &hir::Expr) -> Result<Option<usize>, Error> {
        if !scalar(e.ty) && e.ty != Ty::Void {
            return Err(unsupported(e.span.clone()));
        }
        let dst = (e.ty != Ty::Void).then(|| self.local(e.ty));
        let op = match &e.op {
            V::Integer(n) => Op::Const(Constant::Int(*n)),
            V::Float(n) => Op::Const(Constant::Float(*n)),
            V::Boolean(n) => Op::Const(Constant::Bool(*n)),
            V::Load(id) => Op::Copy(
                *self
                    .vars
                    .get(id)
                    .ok_or_else(|| unsupported(e.span.clone()))?,
            ),
            V::CastFloat(x) => Op::Cast(self.value(x)?),
            V::Unary(op, x) => Op::Unary(*op, self.value(x)?),
            V::Binary(op @ (B::And | B::Or), x, y) => {
                let left = self.value(x)?;
                self.emit(dst, Op::Copy(left), x.span.clone());
                let right = self.block();
                let join = self.block();
                let (yes, no) = if *op == B::And {
                    (right, join)
                } else {
                    (join, right)
                };
                self.finish(Terminator::Branch(left, yes, no));
                self.current = right;
                let v = self.value(y)?;
                self.emit(dst, Op::Copy(v), y.span.clone());
                self.go(join);
                return Ok(dst);
            }
            V::Binary(op, x, y) if x.ty != Ty::String => {
                Op::Binary(*op, self.value(x)?, self.value(y)?)
            }
            V::Call(id, args) if self.ids.contains_key(id) => Op::Call(
                self.ids[id],
                args.iter()
                    .map(|arg| self.value(arg))
                    .collect::<Result<_, _>>()?,
            ),
            V::String(s) => Op::Const(Constant::Text(s.clone())),
            V::Call(id, args) if matches!(self.a.symbols[*id].builtin, Some(Builtin::Print)) => {
                Op::Print(self.value(&args[0])?)
            }
            _ => return Err(unsupported(e.span.clone())),
        };
        self.emit(dst, op, e.span.clone());
        Ok(dst)
    }
    fn value(&mut self, e: &hir::Expr) -> Result<usize, Error> {
        self.expr(e)?.ok_or_else(|| unsupported(e.span.clone()))
    }
    fn body(&mut self, body: &[hir::Statement]) -> Result<(), Error> {
        use Terminator::*;
        for s in body {
            if self.f.blocks[self.current].end.is_some() {
                break;
            }
            let span = s.span.clone();
            match &s.op {
                I::Declare(_) => {}
                I::Assign(id, e) => {
                    let v = self.value(e)?;
                    let local = self.var(*id, e.ty);
                    self.emit(Some(local), Op::Copy(v), span)
                }
                I::Return(e) => {
                    let v = e.as_ref().map(|x| self.value(x)).transpose()?;
                    self.finish(Return(v))
                }
                I::Break | I::Continue => {
                    let &(end, next) =
                        self.loops.last().ok_or_else(|| unsupported(span.clone()))?;
                    self.finish(Jump(if matches!(s.op, I::Break) { end } else { next }))
                }
                I::If {
                    branches,
                    otherwise,
                } => {
                    let join = self.block();
                    for (cond, inside) in branches {
                        let c = self.value(cond)?;
                        let yes = self.block();
                        let no = self.block();
                        self.finish(Branch(c, yes, no));
                        self.current = yes;
                        self.body(inside)?;
                        self.finish(Jump(join));
                        self.current = no;
                    }
                    self.body(otherwise)?;
                    self.go(join)
                }
                I::While(cond, inside) => {
                    let head = self.block();
                    let yes = self.block();
                    let end = self.block();
                    self.go(head);
                    let c = self.value(cond)?;
                    self.finish(Branch(c, yes, end));
                    self.current = yes;
                    self.loops.push((end, head));
                    self.body(inside)?;
                    self.loops.pop();
                    self.finish(Jump(head));
                    self.current = end;
                }
                I::For(id, start, limit, inside) => {
                    let a = self.value(start)?;
                    let z = self.value(limit)?;
                    let counter = self.var(*id, Ty::Integer);
                    self.emit(Some(counter), Op::Copy(a), span.clone());
                    let test = self.local(Ty::Boolean);
                    let yes = self.block();
                    let step = self.block();
                    let inc = self.block();
                    let end = self.block();
                    self.emit(
                        Some(test),
                        Op::Binary(B::LessEqual, counter, z),
                        span.clone(),
                    );
                    self.finish(Branch(test, yes, end));
                    self.current = yes;
                    self.loops.push((end, step));
                    self.body(inside)?;
                    self.loops.pop();
                    self.go(step);
                    // Test before increment to avoid wrapping at i64::MAX.
                    self.emit(Some(test), Op::Binary(B::Less, counter, z), span.clone());
                    self.finish(Branch(test, inc, end));
                    self.current = inc;
                    let one = self.local(Ty::Integer);
                    self.emit(Some(one), Op::Const(Constant::Int(1)), span.clone());
                    self.emit(Some(counter), Op::Binary(B::Add, counter, one), span);
                    self.finish(Jump(yes));
                    self.current = end;
                }
                I::Evaluate(e) => {
                    self.expr(e)?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
