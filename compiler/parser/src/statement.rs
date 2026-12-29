use super::{Kind, Parser, Result};
use enterprise_ast::{
    ElseBranch, ElseIfBranch, ExpressionKind, Parameter, Statement, StatementKind as S,
};

impl Parser<'_> {
    pub(super) fn statement(&mut self, depth: usize) -> Result<Statement> {
        self.check_depth(depth)?;
        let start = self.here().start;
        let routine = matches!(self.keyword(), "процедура" | "функция");
        if routine && depth != 0 {
            return Err(self.error(
                "P0021",
                "Вложенное объявление подпрограммы",
                "Вынесите объявление на уровень модуля.",
            ));
        }
        let kind = match self.keyword() {
            "процедура" | "функция" => self.routine(depth + 1)?,
            "перем" => {
                self.pos += 1;
                S::VariableDeclaration { name: self.name()? }
            }
            "возврат" => {
                self.pos += 1;
                let value = if self.kind() == Some(Kind::Semicolon) {
                    None
                } else {
                    Some(self.expression(depth + 1)?)
                };
                S::ReturnStatement { value }
            }
            "если" => self.conditional(depth + 1)?,
            "пока" | "для" => self.loop_statement(depth + 1)?,
            "прервать" => {
                self.pos += 1;
                S::BreakStatement
            }
            "продолжить" => {
                self.pos += 1;
                S::ContinueStatement
            }
            _ => {
                let target = self.pratt(0, depth + 1, true)?;
                if self.take(Kind::Equal) {
                    if !matches!(
                        target.kind,
                        ExpressionKind::Identifier { .. }
                            | ExpressionKind::MemberAccess { .. }
                            | ExpressionKind::IndexAccess { .. }
                    ) {
                        let mut error = self.error(
                            "P0012",
                            "Недопустимая цель присваивания",
                            "Слева укажите переменную, свойство или элемент коллекции.",
                        );
                        error.span = target.span;
                        return Err(error);
                    }
                    S::Assignment {
                        target,
                        value: self.expression(depth + 1)?,
                    }
                } else {
                    S::ExpressionStatement { expression: target }
                }
            }
        };
        if !self.take(Kind::Semicolon) && !routine {
            self.report(self.error(
                "P0004",
                "Ожидалась точка с запятой",
                "Добавьте «;» после инструкции.",
            ));
        }
        Ok(Statement {
            span: self.span(start),
            kind,
        })
    }

    fn routine(&mut self, depth: usize) -> Result<S> {
        let function = self.keyword() == "функция";
        self.pos += 1;
        let name = self.name()?;
        let mut parameters = Vec::new();
        let parameter_error = |parser: &Self| {
            parser.error(
                "P0014",
                "Некорректный список параметров",
                "Укажите имена через запятую в круглых скобках.",
            )
        };
        if !self.take(Kind::LeftParen) {
            return Err(parameter_error(self));
        }
        if !self.take(Kind::RightParen) {
            loop {
                let name = self.name().map_err(|_| parameter_error(self))?;
                parameters.push(Parameter {
                    span: name.span.clone(),
                    name,
                });
                if self.take(Kind::RightParen) {
                    break;
                }
                if !self.take(Kind::Comma) {
                    return Err(parameter_error(self));
                }
            }
        }
        let export = self.eat("экспорт");
        let body = self.block(
            depth,
            &["конецфункции", "конецпроцедуры", "функция", "процедура"],
        );
        if function {
            if !self.eat("конецфункции") {
                return Err(self.error(
                    "P0008",
                    "Незавершённая функция",
                    "Добавьте «КонецФункции».",
                ));
            }
            Ok(S::FunctionDeclaration {
                name,
                parameters,
                export,
                body,
            })
        } else {
            if !self.eat("конецпроцедуры") {
                return Err(self.error(
                    "P0009",
                    "Незавершённая процедура",
                    "Добавьте «КонецПроцедуры».",
                ));
            }
            Ok(S::ProcedureDeclaration {
                name,
                parameters,
                export,
                body,
            })
        }
    }

    fn condition(&mut self, depth: usize) -> Result<enterprise_ast::Expression> {
        let condition = self.expression(depth)?;
        if !self.eat("тогда") {
            return Err(self.error(
                "P0016",
                "После условия ожидалось «Тогда»",
                "Вставьте «Тогда» перед телом ветви.",
            ));
        }
        Ok(condition)
    }

    fn conditional(&mut self, depth: usize) -> Result<S> {
        const STOPS: &[&str] = &[
            "иначеесли",
            "иначе",
            "конецесли",
            "конеццикла",
            "конецфункции",
            "конецпроцедуры",
        ];
        self.pos += 1;
        let condition = self.condition(depth)?;
        let body = self.block(depth, STOPS);
        let mut else_if = Vec::new();
        while self.keyword() == "иначеесли" {
            let start = self.here().start;
            self.pos += 1;
            let condition = self.condition(depth)?;
            let body = self.block(depth, STOPS);
            else_if.push(ElseIfBranch {
                condition,
                body,
                span: self.span(start),
            });
        }
        let start = self.here().start;
        let otherwise = if self.eat("иначе") {
            let body = self.block(depth, STOPS);
            Some(ElseBranch {
                body,
                span: self.span(start),
            })
        } else {
            None
        };
        if !self.eat("конецесли") {
            return Err(self.error("P0011", "Незавершённое условие", "Добавьте «КонецЕсли;»."));
        }
        Ok(S::IfStatement {
            condition,
            body,
            else_if,
            otherwise,
        })
    }

    fn loop_statement(&mut self, depth: usize) -> Result<S> {
        let counter = if self.eat("для") {
            let variable = self.name()?;
            if !self.take(Kind::Equal) {
                return Err(self.error(
                    "P0017",
                    "Ожидалось начальное значение счётчика",
                    "После имени укажите «=» и выражение.",
                ));
            }
            let start = self.expression(depth)?;
            if !self.eat("по") {
                return Err(self.error(
                    "P0018",
                    "Ожидалось «По»",
                    "Добавьте верхнюю границу цикла после «По».",
                ));
            }
            Some((variable, start))
        } else {
            self.pos += 1;
            None
        };
        let condition = self.expression(depth)?;
        if !self.eat("цикл") {
            return Err(self.error("P0019", "Ожидалось «Цикл»", "Вставьте «Цикл» перед телом."));
        }
        let body = self.block(
            depth,
            &[
                "конеццикла",
                "конецесли",
                "иначе",
                "иначеесли",
                "конецфункции",
                "конецпроцедуры",
            ],
        );
        if !self.eat("конеццикла") {
            return Err(self.error("P0010", "Незавершённый цикл", "Добавьте «КонецЦикла;»."));
        }
        Ok(match counter {
            Some((variable, start)) => S::ForStatement {
                variable,
                start,
                end: condition,
                body,
            },
            None => S::WhileStatement { condition, body },
        })
    }
}
