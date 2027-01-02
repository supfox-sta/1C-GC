//! Windows x64 COFF backend.
use cranelift_codegen::{
    ir::{self, AbiParam, InstBuilder, Value, types::*},
    isa,
    settings::{self, Configurable},
    verify_function,
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{DataDescription, FuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use enterprise_mir::*;
use std::collections::HashMap;
pub const TARGET: &str = "x86_64-pc-windows-msvc";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn module(release: bool) -> Result<ObjectModule> {
    let mut flags = settings::builder();
    flags.set("opt_level", if release { "speed" } else { "none" })?;
    let isa = isa::lookup(TARGET.parse().map_err(|_| "invalid triple")?)?
        .finish(settings::Flags::new(flags))?;
    Ok(ObjectModule::new(ObjectBuilder::new(
        isa,
        "enterprise",
        cranelift_module::default_libcall_names(),
    )?))
}
pub fn available() -> bool {
    module(false).is_ok()
}
fn declare(
    m: &mut ObjectModule,
    name: &str,
    l: Linkage,
    args: &[ir::Type],
    ret: &[ir::Type],
) -> Result<FuncId> {
    let mut s = m.make_signature();
    s.params.extend(args.iter().copied().map(AbiParam::new));
    s.returns.extend(ret.iter().copied().map(AbiParam::new));
    Ok(m.declare_function(name, l, &s)?)
}
fn types(t: Ty) -> &'static [ir::Type] {
    match t {
        Ty::Integer => &[I64],
        Ty::Float => &[F64],
        Ty::Boolean => &[I32],
        Ty::String => &[I64, I64],
        Ty::Void => &[],
        _ => unreachable!(),
    }
}
fn call(m: &mut ObjectModule, b: &mut FunctionBuilder, id: FuncId, args: &[Value]) -> Vec<Value> {
    let rf = m.declare_func_in_func(id, b.func);
    let i = b.ins().call(rf, args);
    b.inst_results(i).to_vec()
}
fn symbol(i: usize) -> String {
    format!("ebsl_fn_{i}")
}
#[derive(Clone, Copy)]
struct ErrorSite {
    function: FuncId,
    line: usize,
    column: usize,
}
/// Convert source byte offsets to one-based positions without reparsing text.
pub fn compile(
    p: &MirModule,
    release: bool,
    position: impl Fn(usize) -> (usize, usize),
) -> Result<(Vec<u8>, String)> {
    p.validate().map_err(|e| e.message)?;
    let mut m = module(release)?;
    let mut dump = String::new();
    let mut strings = HashMap::new();
    let init = declare(&mut m, "ee_runtime_init", Linkage::Import, &[], &[I32])?;
    let shutdown = declare(&mut m, "ee_runtime_shutdown", Linkage::Import, &[], &[I32])?;
    let error = declare(
        &mut m,
        "ee_runtime_error_at",
        Linkage::Import,
        &[I32, I64, I64],
        &[],
    )?;
    let mut ids = vec![];
    for (i, f) in p.functions.iter().enumerate() {
        let args = f.locals[..f.params]
            .iter()
            .flat_map(|&t| types(t).iter().copied())
            .collect::<Vec<_>>();
        ids.push(declare(
            &mut m,
            &symbol(i),
            Linkage::Local,
            &args,
            types(f.result),
        )?);
    }
    let main = declare(&mut m, "main", Linkage::Export, &[I32, I64], &[I32])?;
    for (idx, id) in ids.iter().copied().chain([main]).enumerate() {
        let mut ctx = m.make_context();
        ctx.func.signature = m.declarations().get_function_decl(id).signature.clone();
        let mut fc = FunctionBuilderContext::new();
        let mut b = FunctionBuilder::new(&mut ctx.func, &mut fc);
        if id == main {
            let start = b.create_block();
            b.append_block_params_for_function_params(start);
            b.switch_to_block(start);
            let status = call(&mut m, &mut b, init, &[])[0];
            fail_if(
                &mut m,
                &mut b,
                ErrorSite {
                    function: error,
                    line: 0,
                    column: 0,
                },
                status,
                5,
            );
            call(&mut m, &mut b, ids[p.entry], &[]);
            let rc = call(&mut m, &mut b, shutdown, &[]);
            b.ins().return_(&rc);
        } else {
            let f = &p.functions[idx];
            let vars = f
                .locals
                .iter()
                .map(|&t| {
                    types(t)
                        .iter()
                        .map(|&ty| b.declare_var(ty))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let blocks = f
                .blocks
                .iter()
                .map(|_| b.create_block())
                .collect::<Vec<_>>();
            b.append_block_params_for_function_params(blocks[0]);
            for (i, bb) in f.blocks.iter().enumerate() {
                b.switch_to_block(blocks[i]);
                if i == 0 {
                    for (&var, v) in vars[..f.params]
                        .iter()
                        .flatten()
                        .zip(b.block_params(blocks[0]).to_vec())
                    {
                        b.def_var(var, v)
                    }
                }
                let load = |b: &mut FunctionBuilder, x: usize| {
                    vars[x].iter().map(|&v| b.use_var(v)).collect::<Vec<_>>()
                };
                for ins in &bb.instructions {
                    let values = match &ins.op {
                        Op::Const(Constant::Text(s)) => {
                            let data = if let Some(&v) = strings.get(s) {
                                v
                            } else {
                                let data = m.declare_anonymous_data(false, false)?;
                                let mut d = DataDescription::new();
                                d.define(
                                    if s.is_empty() {
                                        vec![0]
                                    } else {
                                        s.as_bytes().to_vec()
                                    }
                                    .into_boxed_slice(),
                                );
                                m.define_data(data, &d)?;
                                strings.insert(s, data);
                                data
                            };
                            let gv = m.declare_data_in_func(data, b.func);
                            vec![
                                b.ins().global_value(I64, gv),
                                b.ins().iconst(I64, s.len() as i64),
                            ]
                        }
                        Op::Print(x) => {
                            let ty = f.locals[*x];
                            let name = match ty {
                                Ty::Integer => "ee_print_i64",
                                Ty::Float => "ee_print_f64",
                                Ty::Boolean => "ee_print_bool",
                                Ty::String => "ee_print_string",
                                _ => unreachable!(),
                            };
                            let print = declare(&mut m, name, Linkage::Import, types(ty), &[])?;
                            let args = load(&mut b, *x);
                            call(&mut m, &mut b, print, &args)
                        }
                        Op::Const(Constant::Int(n)) => vec![b.ins().iconst(I64, *n)],
                        Op::Const(Constant::Float(n)) => vec![b.ins().f64const(*n)],
                        Op::Const(Constant::Bool(n)) => vec![b.ins().iconst(I32, *n as i64)],
                        Op::Copy(x) => load(&mut b, *x),
                        Op::Cast(x) => {
                            let a = load(&mut b, *x)[0];
                            vec![b.ins().fcvt_from_sint(F64, a)]
                        }
                        Op::Call(id, args) => {
                            let args = args
                                .iter()
                                .flat_map(|&x| load(&mut b, x))
                                .collect::<Vec<_>>();
                            call(&mut m, &mut b, ids[*id], &args)
                        }
                        Op::Unary(op, x) => {
                            let a = load(&mut b, *x)[0];
                            vec![match op {
                                U::Not => b.ins().bxor_imm(a, 1),
                                U::Plus => a,
                                U::Minus if f.locals[*x] == Ty::Float => b.ins().fneg(a),
                                U::Minus => b.ins().ineg(a),
                            }]
                        }
                        Op::Binary(op, x, y) => {
                            let a = load(&mut b, *x)[0];
                            let z = load(&mut b, *y)[0];
                            let (line, column) = position(ins.span.start);
                            vec![binary(
                                &mut m,
                                &mut b,
                                ErrorSite {
                                    function: error,
                                    line,
                                    column,
                                },
                                *op,
                                a,
                                z,
                                f.locals[*x] == Ty::Float,
                            )]
                        }
                    };
                    if let Some(dst) = ins.dst {
                        for (&var, v) in vars[dst].iter().zip(values) {
                            b.def_var(var, v)
                        }
                    }
                }
                match bb.end.as_ref().ok_or("open block")? {
                    Terminator::Return(v) => {
                        let args = v.map(|x| load(&mut b, x)).unwrap_or_default();
                        b.ins().return_(&args);
                    }
                    Terminator::Jump(x) => {
                        b.ins().jump(blocks[*x], &[]);
                    }
                    Terminator::Branch(x, t, f) => {
                        let v = load(&mut b, *x)[0];
                        b.ins().brif(v, blocks[*t], &[], blocks[*f], &[]);
                    }
                    Terminator::Unreachable => {
                        b.ins().trap(ir::TrapCode::unwrap_user(1));
                    }
                }
            }
        }
        b.seal_all_blocks();
        b.finalize();
        verify_function(&ctx.func, m.isa()).map_err(|e| e.to_string())?;
        dump.push_str(&format!(
            "; {}\n{}",
            if id == main {
                "main".into()
            } else {
                symbol(idx)
            },
            ctx.func.display()
        ));
        m.define_function(id, &mut ctx)?;
    }
    Ok((m.finish().emit()?, dump))
}
fn binary(
    m: &mut ObjectModule,
    b: &mut FunctionBuilder,
    error: ErrorSite,
    op: B,
    a: Value,
    z: Value,
    float: bool,
) -> Value {
    use B::*;
    use ir::condcodes::{FloatCC as F, IntCC as I};
    if matches!(op, Divide | Remainder) {
        let zero = if float {
            let v = b.ins().f64const(0.0);
            b.ins().fcmp(F::Equal, z, v)
        } else {
            b.ins().icmp_imm(I::Equal, z, 0)
        };
        fail_if(m, b, error, zero, 1);
    }
    let v = match (op, float) {
        (Add, false) => b.ins().iadd(a, z),
        (Subtract, false) => b.ins().isub(a, z),
        (Multiply, false) => b.ins().imul(a, z),
        (Remainder, false) => return b.ins().srem(a, z),
        (Add, true) => b.ins().fadd(a, z),
        (Subtract, true) => b.ins().fsub(a, z),
        (Multiply, true) => b.ins().fmul(a, z),
        (Divide, true) => b.ins().fdiv(a, z),
        _ => {
            let (ic, fc) = match op {
                Equal => (I::Equal, F::Equal),
                NotEqual => (I::NotEqual, F::NotEqual),
                Greater => (I::SignedGreaterThan, F::GreaterThan),
                Less => (I::SignedLessThan, F::LessThan),
                GreaterEqual => (I::SignedGreaterThanOrEqual, F::GreaterThanOrEqual),
                LessEqual => (I::SignedLessThanOrEqual, F::LessThanOrEqual),
                _ => unreachable!(),
            };
            let v = if float {
                b.ins().fcmp(fc, a, z)
            } else {
                b.ins().icmp(ic, a, z)
            };
            return b.ins().uextend(I32, v);
        }
    };
    if float {
        let max = b.ins().f64const(f64::MAX);
        let abs = b.ins().fabs(v);
        let overflow = b.ins().fcmp(F::GreaterThan, abs, max);
        fail_if(m, b, error, overflow, 4)
    }
    v
}
fn fail_if(
    m: &mut ObjectModule,
    b: &mut FunctionBuilder,
    error: ErrorSite,
    test: Value,
    code: i64,
) {
    let bad = b.create_block();
    let ok = b.create_block();
    b.ins().brif(test, bad, &[], ok, &[]);
    b.switch_to_block(bad);
    let c = b.ins().iconst(I32, code);
    let line = b.ins().iconst(I64, error.line as i64);
    let column = b.ins().iconst(I64, error.column as i64);
    call(m, b, error.function, &[c, line, column]);
    b.ins().trap(ir::TrapCode::unwrap_user(1));
    b.switch_to_block(ok);
}

#[test]
fn names() {
    assert_eq!(symbol(0), "ebsl_fn_0");
    assert_ne!(symbol(0), symbol(1));
}
