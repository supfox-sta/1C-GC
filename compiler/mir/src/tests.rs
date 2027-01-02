use super::*;
fn sample() -> MirModule {
    let ins = |dst, op| Instruction {
        dst: Some(dst),
        op,
        span: 0..1,
    };
    let end = || BasicBlock {
        instructions: vec![],
        end: Some(Terminator::Return(None)),
    };
    MirModule {
        entry: 0,
        functions: vec![MirFunction {
            name: "test".into(),
            params: 0,
            result: Ty::Void,
            locals: vec![Ty::Integer, Ty::Integer, Ty::Boolean],
            span: 0..1,
            blocks: vec![
                BasicBlock {
                    instructions: vec![
                        ins(0, Op::Const(Constant::Int(1))),
                        ins(1, Op::Binary(B::Add, 0, 0)),
                        ins(2, Op::Binary(B::Less, 0, 1)),
                    ],
                    end: Some(Terminator::Branch(2, 1, 2)),
                },
                end(),
                end(),
            ],
        }],
    }
}
#[test]
fn fold_and_prune() {
    let mut p = sample();
    p.optimize().unwrap();
    let blocks = &p.functions[0].blocks;
    assert_eq!(blocks.len(), 2);
    assert!(matches!(
        blocks[0].instructions[1].op,
        Op::Const(Constant::Int(2))
    ));
    assert!(matches!(blocks[0].end, Some(Terminator::Jump(1))))
}
#[test]
fn reject_invalid_cfg() {
    for term in [
        None,
        Some(Terminator::Jump(9)),
        Some(Terminator::Branch(0, 1, 2)),
        Some(Terminator::Return(Some(0))),
    ] {
        let mut p = sample();
        p.functions[0].blocks[0].end = term;
        assert!(p.validate().is_err())
    }
}
#[test]
fn reject_invalid_reads() {
    for op in [
        Op::Copy(1),
        Op::Call(9, vec![]),
        Op::Call(0, vec![0]),
        Op::Copy(8),
    ] {
        let mut p = sample();
        p.functions[0].blocks[0].instructions[0].op = op;
        assert!(p.validate().is_err())
    }
}
