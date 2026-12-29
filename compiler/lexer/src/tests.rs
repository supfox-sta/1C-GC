use super::{
    Kind::{self, *},
    lex,
};

fn check(input: &str, expected: &[Kind]) {
    let out = lex(input);
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    for token in &out.tokens {
        assert_eq!(token.text, &input[token.span.clone()]);
    }
    assert_eq!(
        out.tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn words() {
    check(
        "еСЛи _Игрок2 Тогда X = иСтИнА Или Ложь Неопределено Если2",
        &[
            Keyword, Identifier, Keyword, Identifier, Equal, Boolean, Keyword, Boolean, Undefined,
            Identifier,
        ],
    );
}
#[test]
fn numbers() {
    check(
        "0 -42 12.30 1.foo",
        &[Integer, Minus, Integer, Float, Integer, Dot, Identifier],
    );
}
#[test]
fn punctuation() {
    check(
        "+ - * / % = < > <= >= <> () [],.;:",
        &[
            Plus,
            Minus,
            Star,
            Slash,
            Percent,
            Equal,
            Less,
            Greater,
            LessEqual,
            GreaterEqual,
            NotEqual,
            LeftParen,
            RightParen,
            LeftBracket,
            RightBracket,
            Comma,
            Dot,
            Semicolon,
            Colon,
        ],
    );
}
#[test]
fn quotes_and_comments() {
    check(
        "\"\" \"Привет \"\"мир\"\" //\" // текст\r\nX",
        &[String, String, Comment, Identifier],
    );
}
#[test]
fn recovery() {
    let out = lex("Я🙂 \"abc\r\nВозврат @");
    assert_eq!(out.errors.len(), 3);
    assert_eq!(out.errors[0].span, 2..6);
    assert_eq!(out.errors[1].span, 7..11);
    assert_eq!(out.tokens[1].text, "Возврат");
    assert_eq!(out.errors[2].code, "E0001");
}
#[test]
fn eof() {
    check("", &[]);
    check("\u{feff} \t\r\n", &[]);
    check("//", &[Comment]);
    assert_eq!(lex("\"").errors[0].code, "E0002");
}
