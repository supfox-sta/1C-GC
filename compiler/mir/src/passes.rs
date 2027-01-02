use super::*;
use Terminator::*;
use std::collections::{HashSet, VecDeque};
impl Terminator {
    fn edges(&self) -> Vec<usize> {
        match *self {
            Jump(a) => vec![a],
            Branch(_, a, b) => vec![a, b],
            _ => vec![],
        }
    }
}
impl Constant {
    fn ty(&self) -> Ty {
        match self {
            Self::Int(_) => Ty::Integer,
            Self::Bool(_) => Ty::Boolean,
            Self::Float(_) => Ty::Float,
            Self::Text(_) => Ty::String,
        }
    }
}
fn invalid(span: &Span) -> Error {
    Error {
        code: "E0404",
        message: "Ошибка MIR: тип, переход, сигнатура или неинициализированное значение",
        span: span.clone(),
    }
}
impl MirModule {
    pub fn validate(&self) -> Result<(), Error> {
        if !self
            .functions
            .get(self.entry)
            .is_some_and(|f| f.params == 0 && f.result == Ty::Void)
        {
            return Err(invalid(&(0..0)));
        }
        for f in &self.functions {
            let err = || invalid(&f.span);
            if f.blocks.is_empty()
                || f.params > f.locals.len()
                || !f.locals.iter().all(|&t| scalar(t))
                || !matches!(f.result, Ty::Void | Ty::Boolean | Ty::Integer | Ty::Float)
            {
                return Err(err());
            }
            let mut incoming = vec![None; f.blocks.len()];
            incoming[0] = Some((0..f.params).collect::<HashSet<_>>());
            let mut queue = VecDeque::from([0]);
            // Meet by intersection. A back edge can remove definitions from an earlier visit.
            while let Some(i) = queue.pop_front() {
                let bb = &f.blocks[i];
                let mut defs = incoming[i].clone().unwrap();
                defs.extend(bb.instructions.iter().filter_map(|s| s.dst));
                for j in bb.end.as_ref().ok_or_else(err)?.edges() {
                    if j == 0 || j >= incoming.len() {
                        return Err(err());
                    }
                    if let Some(old) = &mut incoming[j] {
                        let n = old.len();
                        old.retain(|d| defs.contains(d));
                        if old.len() == n {
                            continue;
                        }
                    } else {
                        incoming[j] = Some(defs.clone())
                    }
                    queue.push_back(j)
                }
            }
            for (bb, mut defs) in f.blocks.iter().zip(incoming) {
                for s in &bb.instructions {
                    let bad = || invalid(&s.span);
                    let read = |x: usize| {
                        f.locals
                            .get(x)
                            .copied()
                            .filter(|_| defs.as_ref().is_none_or(|d| d.contains(&x)))
                            .ok_or_else(bad)
                    };
                    use Ty::*;
                    let t = match &s.op {
                        Op::Const(c) => c.ty(),
                        Op::Copy(x) => read(*x)?,
                        Op::Cast(x) if read(*x)? == Integer => Float,
                        Op::Print(x) => {
                            read(*x)?;
                            Void
                        }
                        Op::Unary(op, x) => match (op, read(*x)?) {
                            (U::Not, Boolean) => Boolean,
                            (U::Minus | U::Plus, t @ (Integer | Float)) => t,
                            _ => return Err(bad()),
                        },
                        Op::Binary(op, x, y) => {
                            let t = read(*x)?;
                            if t != read(*y)? {
                                return Err(bad());
                            }
                            match (op, t) {
                                (B::Equal | B::NotEqual, Integer | Float | Boolean)
                                | (
                                    B::Less | B::LessEqual | B::Greater | B::GreaterEqual,
                                    Integer | Float,
                                ) => Boolean,
                                (B::Add | B::Subtract | B::Multiply, Integer | Float)
                                | (B::Divide, Float)
                                | (B::Remainder, Integer) => t,
                                _ => return Err(bad()),
                            }
                        }
                        Op::Call(id, args) => {
                            let g = self.functions.get(*id).ok_or_else(bad)?;
                            if g.params != args.len() || g.params > g.locals.len() {
                                return Err(bad());
                            }
                            for (&arg, &param) in args.iter().zip(&g.locals) {
                                if read(arg)? != param {
                                    return Err(bad());
                                }
                            }
                            g.result
                        }
                        _ => return Err(bad()),
                    };
                    if let Some(x) = s.dst {
                        if f.locals.get(x) != Some(&t) {
                            return Err(bad());
                        }
                        if let Some(d) = &mut defs {
                            d.insert(x);
                        }
                    } else if t != Void {
                        return Err(bad());
                    }
                }
                let defined = |x: usize, t| {
                    f.locals.get(x) == Some(&t) && defs.as_ref().is_none_or(|d| d.contains(&x))
                };
                let end = bb.end.as_ref().ok_or_else(err)?;
                if end.edges().iter().any(|&j| j == 0 || j >= f.blocks.len()) {
                    return Err(err());
                }
                match end {
                    Return(Some(x)) if !defined(*x, f.result) => return Err(err()),
                    Return(None) if f.result != Ty::Void => return Err(err()),
                    Branch(x, _, _) if !defined(*x, Ty::Boolean) => return Err(err()),
                    Unreachable if defs.is_some() => return Err(err()),
                    _ => {}
                }
            }
        }
        Ok(())
    }
    pub fn optimize(&mut self) -> Result<(), Error> {
        self.validate()?;
        for f in &mut self.functions {
            for bb in &mut f.blocks {
                let mut known = HashMap::new();
                for ins in &mut bb.instructions {
                    if let Some(d) = ins.dst {
                        let value = fold(&ins.op, &known);
                        if let Some(v) = value {
                            ins.op = Op::Const(v.clone());
                            known.insert(d, v);
                        } else {
                            known.remove(&d);
                        }
                    }
                }
                if let Some(Branch(x, t, n)) = bb.end
                    && let Some(Constant::Bool(b)) = known.get(&x)
                {
                    bb.end = Some(Jump(if *b { t } else { n }))
                }
            }
            let mut stack = vec![0];
            let mut live = HashSet::new();
            while let Some(i) = stack.pop() {
                if live.insert(i) {
                    stack.extend(f.blocks[i].end.as_ref().unwrap().edges())
                }
            }
            let mut map = vec![0; f.blocks.len()];
            let mut i = 0;
            f.blocks.retain(|_| {
                let keep = live.contains(&i);
                i += 1;
                keep
            });
            for (j, &old) in (0..map.len())
                .filter(|i| live.contains(i))
                .collect::<Vec<_>>()
                .iter()
                .enumerate()
            {
                map[old] = j
            }
            for bb in &mut f.blocks {
                match bb.end.as_mut().unwrap() {
                    Jump(x) => *x = map[*x],
                    Branch(_, a, b) => {
                        *a = map[*a];
                        *b = map[*b]
                    }
                    _ => {}
                }
            }
        }
        self.validate()
    }
}
fn fold(op: &Op, k: &HashMap<usize, Constant>) -> Option<Constant> {
    use Constant::*;
    Some(match op {
        Op::Const(c) => c.clone(),
        Op::Copy(x) => k.get(x)?.clone(),
        Op::Unary(U::Not, x) => {
            let Bool(v) = k.get(x)? else { return None };
            Bool(!v)
        }
        Op::Binary(op, x, y) => {
            let (&Int(a), &Int(b)) = (k.get(x)?, k.get(y)?) else {
                return None;
            };
            match op {
                B::Add => Int(a.wrapping_add(b)),
                B::Subtract => Int(a.wrapping_sub(b)),
                B::Multiply => Int(a.wrapping_mul(b)),
                B::Equal => Bool(a == b),
                B::NotEqual => Bool(a != b),
                B::Less => Bool(a < b),
                B::LessEqual => Bool(a <= b),
                B::Greater => Bool(a > b),
                B::GreaterEqual => Bool(a >= b),
                _ => return None,
            }
        }
        _ => return None,
    })
}
