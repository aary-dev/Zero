use crate::ast::{Expr, Program, Stmt};
use crate::lexer::Token;
use std::collections::HashMap;

pub struct Optimizer {
    pub constants_folded: usize,
    pub constants_propagated: usize,

    constants: HashMap<String, Expr>,
}

impl Optimizer {
    pub fn new() -> Self {
        Self {
            constants_folded: 0,
            constants_propagated: 0,
            constants: HashMap::new(),
        }
    }

    pub fn optimize(&mut self, program: &mut Program) {
        self.constants_folded = 0;
        self.constants_propagated = 0;
        self.constants.clear();

        self.optimize_block(&mut program.statements);
    }

    fn optimize_block(&mut self, statements: &mut [Stmt]) {
        for statement in statements {
            self.optimize_statement(statement);
        }
    }

    fn remember(&mut self, name: &str, value: &Expr) {
        match value {
            Expr::Integer(_) | Expr::Float(_) | Expr::Boolean(_) | Expr::String(_) => {
                self.constants.insert(name.to_string(), value.clone());
            }

            _ => {
                self.constants.remove(name);
            }
        }
    }

    fn invalidate(&mut self) {
        self.constants.clear();
    }

    fn optimize_statement(&mut self, statement: &mut Stmt) {
        match statement {
            Stmt::Let { name, value } => {
                self.optimize_expression(value);
                self.remember(name, value);
            }

            Stmt::Assign { target, value } => {
                self.optimize_expression(value);

                match target {
                    Expr::Identifier(name) => {
                        self.remember(name, value);
                    }

                    Expr::Index { index, .. } => {
                        self.optimize_expression(index);
                        self.invalidate();
                    }

                    _ => {
                        self.invalidate();
                    }
                }
            }

            Stmt::Expression(expr) => {
                self.optimize_expression(expr);
            }

            Stmt::Function { body, .. } => {
                let previous = std::mem::take(&mut self.constants);

                self.optimize_block(body);

                self.constants = previous;
            }

            Stmt::Return(value) => {
                if let Some(expr) = value {
                    self.optimize_expression(expr);
                }
            }

            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                self.optimize_expression(condition);

                let previous = self.constants.clone();

                self.optimize_block(then_branch);

                self.constants = previous;

                if let Some(branch) = else_branch {
                    self.optimize_block(branch);
                }

                self.invalidate();
            }

            Stmt::For { iterable, body, .. } | Stmt::ParallelFor { iterable, body, .. } => {
                self.optimize_expression(iterable);

                self.invalidate();

                self.optimize_block(body);

                self.invalidate();
            }

            Stmt::While { condition, body } => {
                self.invalidate();

                self.optimize_expression(condition);

                self.optimize_block(body);

                self.invalidate();
            }

            Stmt::Gpu { body } => {
                self.invalidate();

                self.optimize_block(body);

                self.invalidate();
            }

            Stmt::Model { body, .. } => {
                self.invalidate();

                self.optimize_block(body);

                self.invalidate();
            }

            Stmt::Tensor { name, value } => {
                if let Some(expr) = value {
                    self.optimize_expression(expr);
                }

                self.constants.remove(name);
            }
        }
    }

    fn optimize_expression(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Identifier(name) => {
                if let Some(value) = self.constants.get(name).cloned() {
                    *expr = value;

                    self.constants_propagated += 1;
                }
            }

            Expr::Binary {
                left,
                operator,
                right,
            } => {
                self.optimize_expression(left);
                self.optimize_expression(right);

                if let Some(result) = Self::fold_binary(left, operator, right) {
                    *expr = result;
                    self.constants_folded += 1;
                }
            }

            Expr::Unary { operator, operand } => {
                self.optimize_expression(operand);

                if let Some(result) = Self::fold_unary(operator, operand) {
                    *expr = result;
                    self.constants_folded += 1;
                }
            }

            Expr::Call { name, arguments } => {
                for argument in arguments {
                    self.optimize_expression(argument);
                }

                if name != "print" {
                    self.invalidate();
                }
            }

            Expr::Array(values) => {
                for value in values {
                    self.optimize_expression(value);
                }
            }

            Expr::Index { object, index } => {
                self.optimize_expression(object);
                self.optimize_expression(index);
            }

            Expr::Range { start, end } => {
                self.optimize_expression(start);
                self.optimize_expression(end);
            }

            Expr::Integer(_) | Expr::Float(_) | Expr::Boolean(_) | Expr::String(_) => {}
        }
    }

    fn fold_integers(a: i64, operator: &Token, b: i64) -> Option<Expr> {
        match operator {
            Token::Plus => a.checked_add(b).map(Expr::Integer),

            Token::Minus => a.checked_sub(b).map(Expr::Integer),

            Token::Multiply => a.checked_mul(b).map(Expr::Integer),

            Token::Divide => a.checked_div(b).map(Expr::Integer),

            Token::Modulo => a.checked_rem(b).map(Expr::Integer),

            Token::Power => {
                let exponent = u32::try_from(b).ok()?;

                a.checked_pow(exponent).map(Expr::Integer)
            }

            Token::EqualEqual => Some(Expr::Boolean(a == b)),

            Token::NotEqual => Some(Expr::Boolean(a != b)),

            Token::Greater => Some(Expr::Boolean(a > b)),

            Token::Less => Some(Expr::Boolean(a < b)),

            Token::GreaterEqual => Some(Expr::Boolean(a >= b)),

            Token::LessEqual => Some(Expr::Boolean(a <= b)),

            _ => None,
        }
    }

    fn fold_floats(a: f64, operator: &Token, b: f64) -> Option<Expr> {
        if !a.is_finite() || !b.is_finite() {
            return None;
        }

        let result = match operator {
            Token::Plus => a + b,
            Token::Minus => a - b,
            Token::Multiply => a * b,

            Token::Divide if b != 0.0 => a / b,

            Token::Modulo if b != 0.0 => a % b,

            Token::EqualEqual => {
                return Some(Expr::Boolean(a == b));
            }

            Token::NotEqual => {
                return Some(Expr::Boolean(a != b));
            }

            Token::Greater => {
                return Some(Expr::Boolean(a > b));
            }

            Token::Less => {
                return Some(Expr::Boolean(a < b));
            }

            Token::GreaterEqual => {
                return Some(Expr::Boolean(a >= b));
            }

            Token::LessEqual => {
                return Some(Expr::Boolean(a <= b));
            }

            _ => return None,
        };

        if result.is_finite() {
            Some(Expr::Float(result))
        } else {
            None
        }
    }

    fn fold_binary(left: &Expr, operator: &Token, right: &Expr) -> Option<Expr> {
        match (left, right) {
            (Expr::Integer(a), Expr::Integer(b)) => Self::fold_integers(*a, operator, *b),

            (Expr::Float(a), Expr::Float(b)) => Self::fold_floats(*a, operator, *b),

            (Expr::Boolean(a), Expr::Boolean(b)) => match operator {
                Token::And => Some(Expr::Boolean(*a && *b)),

                Token::Or => Some(Expr::Boolean(*a || *b)),

                Token::EqualEqual => Some(Expr::Boolean(a == b)),

                Token::NotEqual => Some(Expr::Boolean(a != b)),

                _ => None,
            },

            (Expr::String(a), Expr::String(b)) => match operator {
                Token::Plus => Some(Expr::String(format!("{}{}", a, b))),

                Token::EqualEqual => Some(Expr::Boolean(a == b)),

                Token::NotEqual => Some(Expr::Boolean(a != b)),

                _ => None,
            },

            _ => None,
        }
    }

    fn fold_unary(operator: &Token, operand: &Expr) -> Option<Expr> {
        match (operator, operand) {
            (Token::Minus, Expr::Integer(value)) => value.checked_neg().map(Expr::Integer),

            (Token::Minus, Expr::Float(value)) => Some(Expr::Float(-value)),

            (Token::Plus, Expr::Integer(value)) => Some(Expr::Integer(*value)),

            (Token::Plus, Expr::Float(value)) => Some(Expr::Float(*value)),

            (Token::Not, Expr::Boolean(value)) => Some(Expr::Boolean(!value)),

            _ => None,
        }
    }
}
