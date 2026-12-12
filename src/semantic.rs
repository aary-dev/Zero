use crate::ast::{Expr, Program, Stmt};
use std::collections::{HashMap, HashSet};

pub struct SemanticAnalyzer {
    scopes: Vec<HashSet<String>>,
    functions: HashMap<String, usize>,
    errors: Vec<String>,
    function_depth: usize,
}

impl SemanticAnalyzer {
    pub fn new() -> Self {
        Self {
            scopes: vec![HashSet::new()],
            functions: HashMap::new(),
            errors: Vec::new(),
            function_depth: 0,
        }
    }

    fn error(&mut self, message: String) {
        self.errors.push(message);
    }

    fn enter_scope(&mut self) {
        self.scopes.push(HashSet::new());
    }

    fn exit_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: &str) {
        let scope = self.scopes.last_mut().unwrap();

        if !scope.insert(name.to_string()) {
            self.error(format!(
                "E001: Variable '{}' already declared in this scope",
                name
            ));
        }
    }

    fn is_defined(&self, name: &str) -> bool {
        self.scopes.iter().rev().any(|scope| scope.contains(name))
    }

    pub fn analyze(&mut self, program: &Program) -> Result<(), Vec<String>> {
        self.scopes.clear();
        self.scopes.push(HashSet::new());
        self.functions.clear();
        self.errors.clear();
        self.function_depth = 0;

        for statement in &program.statements {
            if let Stmt::Function {
                name, parameters, ..
            } = statement
            {
                if name == "print" || self.functions.contains_key(name) {
                    self.error(format!("E002: Function '{}' already defined", name));
                } else {
                    self.functions.insert(name.clone(), parameters.len());
                }
            }
        }

        for statement in &program.statements {
            self.check_statement(statement);
        }

        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(std::mem::take(&mut self.errors))
        }
    }

    fn check_block(&mut self, statements: &[Stmt]) {
        self.enter_scope();

        for statement in statements {
            self.check_statement(statement);
        }

        self.exit_scope();
    }

    fn check_statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Let { name, value } => {
                self.check_expression(value);
                self.declare(name);
            }

            Stmt::Assign { target, value } => {
                self.check_expression(value);

                match target {
                    Expr::Identifier(name) => {
                        if !self.is_defined(name) {
                            self.declare(name);
                        }
                    }

                    Expr::Index { object, index } => {
                        self.check_expression(object);
                        self.check_expression(index);
                    }

                    _ => {
                        self.error("E003: Invalid assignment target".to_string());
                    }
                }
            }

            Stmt::Expression(expr) => {
                self.check_expression(expr);
            }

            Stmt::Function {
                name,
                parameters,
                body,
            } => {
                if self.scopes.len() != 1 {
                    self.error(format!("E004: Nested function '{}' is not supported", name));
                    return;
                }

                self.enter_scope();
                self.function_depth += 1;

                for parameter in parameters {
                    self.declare(parameter);
                }

                for statement in body {
                    self.check_statement(statement);
                }

                self.function_depth -= 1;
                self.exit_scope();
            }

            Stmt::Return(value) => {
                if self.function_depth == 0 {
                    self.error("E005: Return outside a function".to_string());
                }

                if let Some(expr) = value {
                    self.check_expression(expr);
                }
            }

            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                self.check_expression(condition);

                self.check_block(then_branch);

                if let Some(branch) = else_branch {
                    self.check_block(branch);
                }
            }

            Stmt::For {
                variable,
                iterable,
                body,
            }
            | Stmt::ParallelFor {
                variable,
                iterable,
                body,
            } => {
                self.check_expression(iterable);

                self.enter_scope();

                self.declare(variable);

                for statement in body {
                    self.check_statement(statement);
                }

                self.exit_scope();
            }

            Stmt::While { condition, body } => {
                self.check_expression(condition);
                self.check_block(body);
            }

            Stmt::Gpu { body } => {
                self.check_block(body);
            }

            Stmt::Model { name, body } => {
                self.declare(name);
                self.check_block(body);
            }

            Stmt::Tensor { name, value } => {
                if let Some(expr) = value {
                    self.check_expression(expr);
                }

                self.declare(name);
            }
        }
    }

    fn check_expression(&mut self, expr: &Expr) {
        match expr {
            Expr::Integer(_) | Expr::Float(_) | Expr::String(_) | Expr::Boolean(_) => {}

            Expr::Identifier(name) => {
                if !self.is_defined(name) {
                    self.error(format!("E006: Undefined variable '{}'", name));
                }
            }

            Expr::Binary { left, right, .. } => {
                self.check_expression(left);
                self.check_expression(right);
            }

            Expr::Unary { operand, .. } => {
                self.check_expression(operand);
            }

            Expr::Call { name, arguments } => {
                for argument in arguments {
                    self.check_expression(argument);
                }

                if name == "print" {
                    return;
                }

                match self.functions.get(name).copied() {
                    Some(expected) => {
                        if arguments.len() != expected {
                            self.error(format!(
                                "E007: Function '{}' expects {} arguments, received {}",
                                name,
                                expected,
                                arguments.len()
                            ));
                        }
                    }

                    None => {
                        self.error(format!("E008: Undefined function '{}'", name));
                    }
                }
            }

            Expr::Index { object, index } => {
                self.check_expression(object);
                self.check_expression(index);
            }

            Expr::Array(values) => {
                for value in values {
                    self.check_expression(value);
                }
            }

            Expr::Range { start, end } => {
                self.check_expression(start);
                self.check_expression(end);
            }
        }
    }
}
