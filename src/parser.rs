use crate::ast::{Expr, Program, Stmt};
use crate::lexer::Token;

pub struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            position: 0,
        }
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.position).unwrap_or(&Token::Eof)
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();

        if token != Token::Eof {
            self.position += 1;
        }

        token
    }

    fn check(&self, token: &Token) -> bool {
        self.peek() == token
    }

    fn consume(&mut self, token: Token) -> bool {
        if self.check(&token) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: Token) -> Result<(), String> {
        if self.check(&token) {
            self.advance();
            Ok(())
        } else {
            Err(format!(
                "Expected {:?}, found {:?} at token {}",
                token,
                self.peek(),
                self.position
            ))
        }
    }

    fn identifier(&mut self) -> Result<String, String> {
        match self.advance() {
            Token::Identifier(name) => Ok(name),

            other => Err(format!("Expected identifier, found {:?}", other)),
        }
    }

    pub fn parse(&mut self) -> Result<Program, String> {
        let mut statements = Vec::new();

        while !self.check(&Token::Eof) {
            if self.consume(Token::Semicolon) {
                continue;
            }

            statements.push(self.statement()?);
        }

        Ok(Program { statements })
    }

    fn statement(&mut self) -> Result<Stmt, String> {
        let statement = match self.peek() {
            Token::Let => self.let_statement()?,
            Token::Fn => self.function()?,
            Token::If => self.if_statement()?,
            Token::For => self.for_statement(false)?,
            Token::Par => self.for_statement(true)?,
            Token::While => self.while_statement()?,
            Token::Return => self.return_statement()?,
            Token::Gpu => self.gpu_statement()?,
            Token::Model => self.model_statement()?,
            Token::Tensor => self.tensor_statement()?,

            _ => self.expression_statement()?,
        };

        self.consume(Token::Semicolon);

        Ok(statement)
    }

    fn block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect(Token::LeftBrace)?;

        let mut statements = Vec::new();

        while !self.check(&Token::RightBrace) {
            if self.check(&Token::Eof) {
                return Err("Expected closing brace '}'".to_string());
            }

            if self.consume(Token::Semicolon) {
                continue;
            }

            statements.push(self.statement()?);
        }

        self.expect(Token::RightBrace)?;

        Ok(statements)
    }

    fn let_statement(&mut self) -> Result<Stmt, String> {
        self.expect(Token::Let)?;

        let name = self.identifier()?;

        self.expect(Token::Equal)?;

        let value = self.expression()?;

        Ok(Stmt::Let { name, value })
    }

    fn expression_statement(&mut self) -> Result<Stmt, String> {
        let target = self.expression()?;

        if self.consume(Token::Equal) {
            if !matches!(&target, Expr::Identifier(_) | Expr::Index { .. }) {
                return Err("Invalid assignment target".to_string());
            }

            let value = self.expression()?;

            return Ok(Stmt::Assign { target, value });
        }

        Ok(Stmt::Expression(target))
    }

    fn function(&mut self) -> Result<Stmt, String> {
        self.expect(Token::Fn)?;

        let name = self.identifier()?;

        self.expect(Token::LeftParen)?;

        let mut parameters = Vec::new();

        if !self.check(&Token::RightParen) {
            loop {
                parameters.push(self.identifier()?);

                if !self.consume(Token::Comma) {
                    break;
                }
            }
        }

        self.expect(Token::RightParen)?;

        let body = if self.consume(Token::Arrow) {
            let value = self.expression()?;

            vec![Stmt::Return(Some(value))]
        } else {
            self.block()?
        };

        Ok(Stmt::Function {
            name,
            parameters,
            body,
        })
    }

    fn return_statement(&mut self) -> Result<Stmt, String> {
        self.expect(Token::Return)?;

        if self.check(&Token::Semicolon)
            || self.check(&Token::RightBrace)
            || self.check(&Token::Eof)
        {
            return Ok(Stmt::Return(None));
        }

        let value = self.expression()?;

        Ok(Stmt::Return(Some(value)))
    }

    fn if_statement(&mut self) -> Result<Stmt, String> {
        self.expect(Token::If)?;

        let condition = self.expression()?;

        let then_branch = self.block()?;

        let else_branch = if self.consume(Token::Else) {
            if self.check(&Token::If) {
                Some(vec![self.if_statement()?])
            } else {
                Some(self.block()?)
            }
        } else {
            None
        };

        Ok(Stmt::If {
            condition,
            then_branch,
            else_branch,
        })
    }

    fn for_statement(&mut self, parallel: bool) -> Result<Stmt, String> {
        self.advance();

        let variable = self.identifier()?;

        self.expect(Token::In)?;

        let iterable = self.expression()?;

        let body = self.block()?;

        if parallel {
            Ok(Stmt::ParallelFor {
                variable,
                iterable,
                body,
            })
        } else {
            Ok(Stmt::For {
                variable,
                iterable,
                body,
            })
        }
    }

    fn while_statement(&mut self) -> Result<Stmt, String> {
        self.expect(Token::While)?;

        let condition = self.expression()?;

        let body = self.block()?;

        Ok(Stmt::While { condition, body })
    }

    fn gpu_statement(&mut self) -> Result<Stmt, String> {
        self.expect(Token::Gpu)?;

        let body = self.block()?;

        Ok(Stmt::Gpu { body })
    }

    fn model_statement(&mut self) -> Result<Stmt, String> {
        self.expect(Token::Model)?;

        let name = self.identifier()?;

        let body = self.block()?;

        Ok(Stmt::Model { name, body })
    }

    fn tensor_statement(&mut self) -> Result<Stmt, String> {
        self.expect(Token::Tensor)?;

        let name = self.identifier()?;

        let value = if self.consume(Token::Equal) {
            Some(self.expression()?)
        } else {
            None
        };

        Ok(Stmt::Tensor { name, value })
    }

    fn expression(&mut self) -> Result<Expr, String> {
        self.parse_precedence(0)
    }

    fn precedence(token: &Token) -> Option<u8> {
        match token {
            Token::Range => Some(1),

            Token::Or => Some(2),
            Token::And => Some(3),

            Token::EqualEqual | Token::NotEqual => Some(4),

            Token::Greater | Token::Less | Token::GreaterEqual | Token::LessEqual => Some(5),

            Token::Plus | Token::Minus => Some(6),

            Token::Multiply | Token::Divide | Token::Modulo | Token::MatMul => Some(7),

            Token::Power => Some(8),

            _ => None,
        }
    }

    fn parse_precedence(&mut self, min_precedence: u8) -> Result<Expr, String> {
        let mut left = self.unary()?;

        while let Some(precedence) = Self::precedence(self.peek()) {
            if precedence < min_precedence {
                break;
            }

            let operator = self.advance();

            let next_precedence = if operator == Token::Power {
                precedence
            } else {
                precedence + 1
            };

            let right = self.parse_precedence(next_precedence)?;

            left = if operator == Token::Range {
                Expr::Range {
                    start: Box::new(left),
                    end: Box::new(right),
                }
            } else {
                Expr::Binary {
                    left: Box::new(left),
                    operator,
                    right: Box::new(right),
                }
            };
        }

        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        if self.check(&Token::Minus) || self.check(&Token::Not) || self.check(&Token::Plus) {
            let operator = self.advance();

            let operand = self.parse_precedence(8)?;

            return Ok(Expr::Unary {
                operator,
                operand: Box::new(operand),
            });
        }

        self.postfix()
    }

    fn postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.primary()?;

        while self.consume(Token::LeftBracket) {
            let index = self.expression()?;

            self.expect(Token::RightBracket)?;

            expr = Expr::Index {
                object: Box::new(expr),
                index: Box::new(index),
            };
        }

        Ok(expr)
    }

    fn primary(&mut self) -> Result<Expr, String> {
        let position = self.position;

        let token = self.advance();

        match token {
            Token::Integer(value) => Ok(Expr::Integer(value)),

            Token::Float(value) => Ok(Expr::Float(value)),

            Token::String(value) => Ok(Expr::String(value)),

            Token::True => Ok(Expr::Boolean(true)),

            Token::False => Ok(Expr::Boolean(false)),

            Token::Identifier(name) => {
                if self.consume(Token::LeftParen) {
                    self.function_call(name)
                } else {
                    Ok(Expr::Identifier(name))
                }
            }

            Token::LeftParen => {
                let expr = self.expression()?;

                self.expect(Token::RightParen)?;

                Ok(expr)
            }

            Token::LeftBracket => self.array(),

            other => Err(format!(
                "Unexpected token {:?} at token {}",
                other, position
            )),
        }
    }

    fn function_call(&mut self, name: String) -> Result<Expr, String> {
        let mut arguments = Vec::new();

        if !self.check(&Token::RightParen) {
            loop {
                arguments.push(self.expression()?);

                if !self.consume(Token::Comma) {
                    break;
                }
            }
        }

        self.expect(Token::RightParen)?;

        Ok(Expr::Call { name, arguments })
    }

    fn array(&mut self) -> Result<Expr, String> {
        let mut values = Vec::new();

        if !self.check(&Token::RightBracket) {
            loop {
                values.push(self.expression()?);

                if !self.consume(Token::Comma) {
                    break;
                }
            }
        }

        self.expect(Token::RightBracket)?;

        Ok(Expr::Array(values))
    }
}
