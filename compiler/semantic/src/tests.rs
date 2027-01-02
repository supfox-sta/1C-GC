use super::*;
use hir::{Instruction, Type::*, Value};

fn run(src: &str) -> Analysis {
    let l = enterprise_lexer::lex(src);
    assert!(l.errors.is_empty());
    let p = enterprise_parser::parse(&l.tokens, src.len());
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    analyze(&p.program)
}
fn ok(src: &str) -> Analysis {
    let a = run(src);
    assert!(a.hir.is_some(), "{:?}", a.diagnostics);
    a
}
fn code(src: &str, c: &str) {
    let a = run(src);
    assert!(
        a.diagnostics.iter().any(|d| d.code == c),
        "{src} {:?}",
        a.diagnostics
    );
}
#[test]
fn resolution() {
    let a = ok("Здоровье=5; Сообщить(ЗДОРОВЬЕ);");
    let s = &a.symbols[5];
    assert_eq!(s.normalized, "здоровье");
    assert_eq!(s.ty, Integer);
    assert_eq!(s.references.len(), 1);
    let Instruction::Evaluate(v) = &a.hir.unwrap().body[1].op else {
        panic!()
    };
    let Value::Call(_, args) = &v.op else {
        panic!()
    };
    assert!(matches!(args[0].op, Value::Load(5)));
}
#[test]
fn shadow() {
    let a = ok("X=1; Процедура П() Перем X; X=Истина; Сообщить(X); КонецПроцедуры");
    let xs: Vec<_> = a
        .symbols
        .iter()
        .filter(|s| s.name == "X")
        .map(|s| (s.scope, s.ty))
        .collect();
    assert_eq!(xs, [(0, Integer), (1, Boolean)]);
    code("Перем Имя; Перем имя;", "S0002");
    code("Процедура П(X,x) КонецПроцедуры", "S0002");
}
#[test]
fn numeric_cast() {
    let a = ok("X=1/2; X=3; Y=Мин(1,2.5);");
    assert_eq!(a.symbols[5].ty, Float);
    let Instruction::Assign(_, v) = &a.hir.unwrap().body[0].op else {
        panic!()
    };
    let Value::Binary(_, a, b) = &v.op else {
        panic!()
    };
    assert!(matches!(a.op, Value::CastFloat(_)) && matches!(b.op, Value::CastFloat(_)));
}
#[test]
fn operators() {
    let a = ok(r#"X="а"+"б"; Y=Не Ложь И Истина Или 2<3; Z=Неопределено;"#);
    assert_eq!(
        (a.symbols[5].ty, a.symbols[6].ty, a.symbols[7].ty),
        (String, Boolean, Undefined)
    );
    code("X=1; X=Истина;", "S0003");
    code("X=1+Ложь;", "S0004");
}
#[test]
fn calls() {
    let a = ok("X=Сложить(1,2); Функция Сложить(A,B) Возврат A+B; КонецФункции");
    let f = &a.hir.unwrap().routines[0];
    assert_eq!(f.result, Integer);
    assert_eq!(f.parameters, [(6, Integer), (7, Integer)]);
    code("Сообщить();", "S0005");
    code("Макс(1,Ложь);", "S0006");
    code("X=Сообщить(1);", "S0008");
    code("Процедура Ф(A) КонецПроцедуры Ф(1); Ф(Ложь);", "S0006");
}
#[test]
fn paths() {
    code("Если Истина Тогда X=1; КонецЕсли; Сообщить(X);", "S0013");
    ok("Если Истина Тогда X=1; Иначе X=2; КонецЕсли; Сообщить(X);");
    code("Пока Истина Цикл X=1; КонецЦикла; Сообщить(X);", "S0013");
    code("Если 1 Тогда КонецЕсли;", "S0009");
    code("Для К=1 По Истина Цикл КонецЦикла;", "S0009");
    ok("Для К=1 По 10 Цикл Если К=1 Тогда Продолжить; КонецЕсли; Прервать; КонецЦикла;");
}
#[test]
fn exits() {
    code("Прервать;", "S0010");
    code("Продолжить;", "S0011");
    code("Возврат;", "S0012");
    code("Процедура П() Возврат 1; КонецПроцедуры", "S0012");
    code("Функция Ф() КонецФункции", "S0015");
    code(
        "Функция Ф() Если Истина Тогда Возврат 1; Иначе Возврат Ложь; КонецЕсли; КонецФункции",
        "S0007",
    );
    code("Функция Ф() Возврат 1; Сообщить(1); КонецФункции", "W0001");
}
#[test]
fn inferred_return_type_is_reflected_in_hir() {
    let a = ok("Функция Значение() Возврат 1; КонецФункции");
    let routine = &a.hir.unwrap().routines[0];
    let Instruction::Return(Some(value)) = &routine.body[0].op else {
        panic!()
    };
    assert_eq!(routine.result, Integer);
    assert_eq!(value.ty, Integer);
}
#[test]
fn unsupported_assignment_target_is_diagnosed() {
    code("Мир.Позиция = 10;", "S0003");
}
#[test]
fn recursion() {
    code(
        "Функция Ф() Возврат Б(); КонецФункции Функция Б() Возврат Ф(); КонецФункции",
        "S0014",
    );
    let a = ok("Функция Ф(X) Если X=0 Тогда Возврат 0; КонецЕсли; Возврат Ф(X-1); КонецФункции");
    assert_eq!(a.symbols[5].ty, Integer);
}
#[test]
fn recovery() {
    let a = run("X=Нет+1; Сообщить(X); Мир.Создать();");
    assert_eq!(
        a.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>(),
        ["S0001", "S0001"]
    );
    assert!(a.hir.is_none());
}
