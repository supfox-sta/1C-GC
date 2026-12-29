use super::{Kind as K, Parser, Result};
use enterprise_ast::{BinaryOp as B, Expression, ExpressionKind as E, UnaryOp as U};

// Each child has already passed this bound on return from its own Pratt call.
// Check the completed tree as a grouped prefix can hide a long iterative chain.
fn height(expr: &Expression) -> usize {
    let mut max_child = 0;
    expr.for_each_child(|child| max_child = max_child.max(height(child)));
    max_child + 1
}

impl Parser<'_> {
    pub(super) fn expression(&mut self, depth: usize) -> Result<Expression> {
        self.pratt(0, depth, false)
    }

    fn infix(&self) -> Option<(B, u8)> {
        Some(match self.kind()? {
            K::Keyword if self.keyword() == "или" => (B::Or, 1),
            K::Keyword if self.keyword() == "и" => (B::And, 2),
            K::Equal => (B::Equal, 4),
            K::NotEqual => (B::NotEqual, 4),
            K::Greater => (B::Greater, 4),
            K::Less => (B::Less, 4),
            K::GreaterEqual => (B::GreaterEqual, 4),
            K::LessEqual => (B::LessEqual, 4),
            K::Plus => (B::Add, 5),
            K::Minus => (B::Subtract, 5),
            K::Star => (B::Multiply, 6),
            K::Slash => (B::Divide, 6),
            K::Percent => (B::Remainder, 6),
            _ => return None,
        })
    }

    pub(super) fn pratt(
        &mut self,
        min: u8,
        mut depth: usize,
        assignment: bool,
    ) -> Result<Expression> {
        self.check_depth(depth)?;
        let base = depth;
        let start = self.here().start;
        let mut left = self.prefix(depth + 1)?;
        loop {
            if assignment && self.kind() == Some(K::Equal) {
                break;
            }
            let kind = match self.kind() {
                Some(K::LeftParen) => {
                    self.check_depth(depth + 1)?;
                    self.pos += 1;
                    E::FunctionCall {
                        callee: Box::new(left),
                        arguments: self.arguments(depth + 1)?,
                    }
                }
                Some(K::Dot) => {
                    self.check_depth(depth + 1)?;
                    self.pos += 1;
                    E::MemberAccess {
                        object: Box::new(left),
                        member: self.name()?,
                    }
                }
                Some(K::LeftBracket) => {
                    self.check_depth(depth + 1)?;
                    self.pos += 1;
                    let index = Box::new(self.expression(depth + 1)?);
                    if !self.take(K::RightBracket) {
                        return Err(self.error(
                            "P0007",
                            "Ожидалась закрывающая квадратная скобка",
                            "Добавьте «]» после индекса.",
                        ));
                    }
                    E::IndexAccess {
                        object: Box::new(left),
                        index,
                    }
                }
                _ => {
                    let Some((operator, bp)) = self.infix() else {
                        break;
                    };
                    if bp < min {
                        break;
                    }
                    self.pos += 1;
                    let right = Box::new(self.pratt(bp + 1, depth + 1, assignment)?);
                    E::BinaryExpression {
                        left: Box::new(left),
                        operator,
                        right,
                    }
                }
            };
            // Iterative chains also increase the depth of the owned tree.
            depth += 1;
            left = Expression {
                span: self.span(start),
                kind,
            };
        }
        if depth != base {
            self.check_depth(base + height(&left) - 1)?;
        }
        Ok(left)
    }

    fn prefix(&mut self, depth: usize) -> Result<Expression> {
        let Some(token) = self.token() else {
            return Err(self.error("P0003", "Неожиданный конец файла", "Завершите выражение."));
        };
        let start = token.span.start;
        let word = self.keyword();
        let kind = match token.kind {
            K::Minus | K::Plus | K::Keyword if token.kind != K::Keyword || word == "не" => {
                let operator = match token.kind {
                    K::Plus => U::Plus,
                    K::Minus => U::Minus,
                    _ => U::Not,
                };
                self.pos += 1;
                let operand =
                    Box::new(self.pratt(if operator == U::Not { 3 } else { 7 }, depth, false)?);
                E::UnaryExpression { operator, operand }
            }
            K::Keyword if word == "новый" => {
                self.pos += 1;
                let name = self.name()?;
                let arguments = if self.take(K::LeftParen) {
                    self.arguments(depth)?
                } else {
                    Vec::new()
                };
                E::NewExpression { name, arguments }
            }
            K::LeftParen => {
                self.pos += 1;
                let expression = Box::new(self.expression(depth)?);
                self.close()?;
                E::GroupedExpression { expression }
            }
            K::Semicolon | K::RightParen | K::RightBracket | K::Comma => {
                return Err(self.error(
                    "P0006",
                    "Незавершённое выражение",
                    "Укажите операнд перед разделителем.",
                ));
            }
            _ => {
                let atom = self.atom(token.kind, token.text)?;
                self.pos += 1;
                atom
            }
        };
        Ok(Expression {
            span: self.span(start),
            kind,
        })
    }

    fn atom(&self, kind: K, text: &str) -> Result<E> {
        let overflow = || {
            self.error(
                "P0020",
                "Числовой литерал вне диапазона",
                "Используйте целое i64 или конечное число f64.",
            )
        };
        Ok(match kind {
            K::Identifier => E::Identifier { name: text.into() },
            K::Integer => E::IntegerLiteral {
                value: text.parse().map_err(|_| overflow())?,
            },
            K::Float => E::FloatLiteral {
                value: text
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(overflow)?,
            },
            K::String => E::StringLiteral {
                value: text
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .unwrap_or(text)
                    .replace("\"\"", "\""),
            },
            K::Boolean => E::BooleanLiteral {
                value: text.to_lowercase() == "истина",
            },
            K::Undefined => E::UndefinedLiteral,
            _ => {
                return Err(self.error(
                    "P0002",
                    "Неожиданный токен",
                    "Ожидалось выражение или начало инструкции.",
                ));
            }
        })
    }

    fn close(&mut self) -> Result<()> {
        if self.take(K::RightParen) {
            Ok(())
        } else {
            Err(self.error(
                "P0001",
                "Ожидалась закрывающая скобка",
                "Добавьте «)» после выражения.",
            ))
        }
    }

    fn arguments(&mut self, depth: usize) -> Result<Vec<Expression>> {
        let mut args = Vec::new();
        if self.take(K::RightParen) {
            return Ok(args);
        }
        loop {
            if matches!(self.kind(), Some(K::Comma | K::RightParen)) {
                return Err(self.bad_arguments());
            }
            args.push(self.expression(depth)?);
            if !self.take(K::Comma) {
                if matches!(
                    self.kind(),
                    Some(
                        K::Identifier
                            | K::Integer
                            | K::Float
                            | K::Boolean
                            | K::Undefined
                            | K::String
                    )
                ) {
                    return Err(self.bad_arguments());
                }
                self.close()?;
                return Ok(args);
            }
        }
    }
    fn bad_arguments(&self) -> enterprise_diagnostics::Diagnostic {
        self.error(
            "P0013",
            "Некорректный список аргументов",
            "Разделите выражения запятыми без пропусков.",
        )
    }
}
