//! Recursive-descent statements and Pratt expressions over Enterprise BSL tokens.
use enterprise_ast::{Block, Identifier, Module, Program};
use enterprise_diagnostics::{Diagnostic, Span};
use enterprise_lexer::{Kind, Token};

mod expression;
mod statement;

const MAX_ERRORS: usize = 64;

#[cfg(test)]
mod tests;

/// Partial syntax tree and all recoverable syntax errors, in source order.
pub struct Output {
    pub program: Program,
    pub errors: Vec<Diagnostic>,
}

/// Parse a token stream returned by the lexer. Pass the original UTF-8 byte length
/// to place EOF diagnostics after trailing comments and whitespace.
pub fn parse(tokens: &[Token<'_>], source_len: usize) -> Output {
    let mut parser = Parser {
        tokens: tokens
            .iter()
            .filter(|t| t.kind != Kind::Comment)
            .map(|token| Item {
                token,
                keyword: if token.kind == Kind::Keyword {
                    token.text.to_lowercase()
                } else {
                    String::new()
                },
            })
            .collect(),
        pos: 0,
        source_len,
        errors: Vec::new(),
    };
    let body = parser.block(0, &[]);
    let module = Module {
        body,
        span: 0..source_len,
    };
    Output {
        program: Program {
            module,
            span: 0..source_len,
        },
        errors: parser.errors,
    }
}

struct Item<'a> {
    token: &'a Token<'a>,
    keyword: String,
}

struct Parser<'a> {
    tokens: Vec<Item<'a>>,
    pos: usize,
    source_len: usize,
    errors: Vec<Diagnostic>,
}

type Result<T> = std::result::Result<T, Diagnostic>;

impl<'a> Parser<'a> {
    fn token(&self) -> Option<&'a Token<'a>> {
        self.tokens.get(self.pos).map(|i| i.token)
    }
    fn keyword(&self) -> &str {
        self.tokens.get(self.pos).map_or("", |t| t.keyword.as_str())
    }
    fn kind(&self) -> Option<Kind> {
        self.token().map(|t| t.kind)
    }
    fn take(&mut self, kind: Kind) -> bool {
        if self.kind() == Some(kind) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn eat(&mut self, word: &str) -> bool {
        if self.keyword() == word {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn here(&self) -> Span {
        self.token()
            .map_or(self.source_len..self.source_len, |t| t.span.clone())
    }
    fn span(&self, start: usize) -> Span {
        let end = self
            .tokens
            .get(..self.pos)
            .and_then(|items| items.last())
            .map_or(start, |i| i.token.span.end);
        start..end.max(start)
    }
    fn error(&self, code: &'static str, message: &'static str, hint: &'static str) -> Diagnostic {
        Diagnostic {
            code,
            message,
            hint,
            span: self.here(),
        }
    }
    fn report(&mut self, d: Diagnostic) {
        if self.errors.len() < MAX_ERRORS
            && self.errors.last().is_none_or(|last| last.span != d.span)
        {
            self.errors.push(d);
        }
    }
    fn name(&mut self) -> Result<Identifier> {
        if let Some(t) = self.token().filter(|t| t.kind == Kind::Identifier) {
            self.pos += 1;
            Ok(Identifier {
                name: t.text.into(),
                span: t.span.clone(),
            })
        } else {
            Err(self.error(
                "P0005",
                "Ожидался идентификатор",
                "Укажите имя, не совпадающее с ключевым словом.",
            ))
        }
    }
    fn check_depth(&self, depth: usize) -> Result<()> {
        if depth >= 32 {
            Err(self.error(
                "P0015",
                "Превышена допустимая глубина конструкции",
                "Разделите выражение или блок на части.",
            ))
        } else {
            Ok(())
        }
    }
    fn block(&mut self, depth: usize, stops: &[&str]) -> Block {
        let start = self.here().start;
        let mut statements = Vec::new();
        while self.errors.len() < MAX_ERRORS
            && self.token().is_some()
            && !stops.contains(&self.keyword())
        {
            let before = self.pos;
            match self.statement(depth) {
                Ok(stmt) => statements.push(stmt),
                Err(d) => {
                    self.report(d);
                    // A terminator belongs to the enclosing block. Otherwise skip
                    // through a semicolon, retaining a following statement keyword.
                    if self.pos == before && self.take(Kind::Semicolon) {
                        continue;
                    }
                    if self.pos == before {
                        self.pos += 1;
                    }
                    while self.token().is_some() && !stops.contains(&self.keyword()) {
                        if self.take(Kind::Semicolon)
                            || matches!(
                                self.keyword(),
                                "перем"
                                    | "функция"
                                    | "процедура"
                                    | "если"
                                    | "пока"
                                    | "для"
                                    | "возврат"
                                    | "прервать"
                                    | "продолжить"
                            )
                        {
                            break;
                        }
                        self.pos += 1;
                    }
                }
            }
        }
        Block {
            statements,
            span: self.span(start),
        }
    }
}
