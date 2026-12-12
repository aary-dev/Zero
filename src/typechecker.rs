use crate::ast::{Expr, Program, Stmt};
use crate::lexer::Token;
use crate::types::Type;
use std::collections::HashMap;

pub struct TypeChecker {
    scopes: Vec<HashMap<String, Type>>,
    functions: HashMap<String, Type>,
    errors: Vec<String>,
    return_types: Vec<Type>,
}

impl TypeChecker {
    pub fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
            functions: HashMap::new(),
            errors: Vec::new(),
            return_types: Vec::new(),
        }
    }

    fn error(&mut self, message: String) {
        self.errors.push(message);
    }

    fn enter_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn exit_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: &str, ty: Type) {
        self.scopes.last_mut().unwrap().insert(name.to_string(), ty);
    }

    fn lookup(&self, name: &str) -> Option<Type> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).cloned())
    }

    pub fn globals(&self) -> &HashMap<String, Type> {
        &self.scopes[0]
    }

    pub fn check(&mut self, program: &Program) -> Result<(), Vec<String>> {
        self.scopes.clear();
        self.scopes.push(HashMap::new());
        self.functions.clear();
        self.errors.clear();
        self.return_types.clear();

        for statement in &program.statements {
            if let Stmt::Function {
                name, parameters, ..
            } = statement
            {
                self.functions.insert(
                    name.clone(),
                    Type::Function {
                        parameters: vec![Type::Unknown; parameters.len()],
                        return_type: Box::new(Type::Unknown),
                    },
                );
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

    fn check_block(&mut self, body: &[Stmt]) {
        self.enter_scope();

        for statement in body {
            self.check_statement(statement);
        }

        self.exit_scope();
    }

    fn check_statement(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Let { name, value } => {
                let ty = self.infer(value);
                self.declare(name, ty);
            }

            Stmt::Assign { target, value } => {
                let value_type = self.infer(value);

                match target {
                    Expr::Identifier(name) => {
                        if let Some(existing) = self.lookup(name) {
                            if !existing.compatible_with(&value_type) {
                                self.error(format!(
                                    "E101: Cannot assign {} to '{}' of type {}",
                                    value_type, name, existing
                                ));
                            }
                        } else {
                            self.declare(name, value_type);
                        }
                    }

                    Expr::Index { .. } => {
                        let target_type = self.infer(target);

                        if !target_type.compatible_with(&value_type) {
                            self.error(format!(
                                "E102: Expected {}, received {}",
                                target_type, value_type
                            ));
                        }
                    }

                    _ => {
                        self.error("E103: Invalid assignment target".to_string());
                    }
                }
            }

            Stmt::Expression(expr) => {
                self.infer(expr);
            }

            Stmt::Function {
                name,
                parameters,
                body,
            } => {
                self.enter_scope();

                for parameter in parameters {
                    self.declare(parameter, Type::Unknown);
                }

                self.return_types.clear();

                for statement in body {
                    self.check_statement(statement);
                }

                let return_type = self.return_types.first().cloned().unwrap_or(Type::Void);

                let inconsistent = self
                    .return_types
                    .iter()
                    .any(|ty| !return_type.compatible_with(ty));

                if inconsistent {
                    self.error(format!("E104: Inconsistent return types in '{}'", name));
                }

                self.functions.insert(
                    name.clone(),
                    Type::Function {
                        parameters: vec![Type::Unknown; parameters.len()],
                        return_type: Box::new(return_type),
                    },
                );

                self.return_types.clear();

                self.exit_scope();
            }

            Stmt::Return(value) => {
                let ty = match value {
                    Some(expr) => self.infer(expr),
                    None => Type::Void,
                };

                self.return_types.push(ty);
            }

            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let condition_type = self.infer(condition);

                if !condition_type.compatible_with(&Type::Bool) {
                    self.error(format!(
                        "E105: If condition must be bool, found {}",
                        condition_type
                    ));
                }

                self.check_block(then_branch);

                if let Some(branch) = else_branch {
                    self.check_block(branch);
                }
            }

            Stmt::While { condition, body } => {
                let condition_type = self.infer(condition);

                if !condition_type.compatible_with(&Type::Bool) {
                    self.error(format!(
                        "E106: While condition must be bool, found {}",
                        condition_type
                    ));
                }

                self.check_block(body);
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
                let variable_type = match iterable {
                    Expr::Range { start, end } => {
                        let start_ty = self.infer(start);
                        let end_ty = self.infer(end);

                        if (!start_ty.is_integer() && start_ty != Type::Unknown)
                            || (!end_ty.is_integer() && end_ty != Type::Unknown)
                        {
                            self.error("E107: Range requires integers".to_string());
                        }

                        Type::I64
                    }

                    _ => match self.infer(iterable) {
                        Type::Array { element, .. } => *element,

                        Type::Unknown => Type::Unknown,

                        other => {
                            self.error(format!("E108: Cannot iterate over {}", other));

                            Type::Unknown
                        }
                    },
                };

                self.enter_scope();

                self.declare(variable, variable_type);

                for statement in body {
                    self.check_statement(statement);
                }

                self.exit_scope();
            }

            Stmt::Gpu { body } => {
                self.check_block(body);
            }

            Stmt::Model { name, body } => {
                self.declare(name, Type::Unknown);
                self.check_block(body);
            }

            Stmt::Tensor { name, value } => {
                let ty = match value {
                    Some(expr) => self.infer(expr),
                    None => Type::Unknown,
                };

                self.declare(name, ty);
            }
        }
    }

    fn infer(&mut self, expr: &Expr) -> Type {
        match expr {
            Expr::Integer(_) => Type::I64,
            Expr::Float(_) => Type::F64,
            Expr::String(_) => Type::Str,
            Expr::Boolean(_) => Type::Bool,

            Expr::Identifier(name) => self.lookup(name).unwrap_or(Type::Unknown),

            Expr::Binary {
                left,
                operator,
                right,
            } => {
                let left_type = self.infer(left);
                let right_type = self.infer(right);

                self.binary_type(&left_type, operator, &right_type)
            }

            Expr::Unary { operator, operand } => {
                let ty = self.infer(operand);

                if ty == Type::Unknown {
                    return Type::Unknown;
                }

                match operator {
                    Token::Minus | Token::Plus => {
                        if ty.is_numeric() {
                            ty
                        } else {
                            self.error(format!("E109: Invalid numeric operation on {}", ty));

                            Type::Unknown
                        }
                    }

                    Token::Not => {
                        if ty != Type::Bool {
                            self.error(format!("E110: Logical NOT requires bool, found {}", ty));
                        }

                        Type::Bool
                    }

                    _ => Type::Unknown,
                }
            }

            Expr::Call { name, arguments } => {
                for argument in arguments {
                    self.infer(argument);
                }

                if name == "print" {
                    return Type::Void;
                }

                match self.functions.get(name) {
                    Some(Type::Function { return_type, .. }) => (**return_type).clone(),

                    _ => Type::Unknown,
                }
            }

            Expr::Array(values) => {
                let mut element_type = Type::Unknown;

                for value in values {
                    let current = self.infer(value);

                    if element_type == Type::Unknown {
                        element_type = current;
                    } else if !element_type.compatible_with(&current) {
                        self.error(format!(
                            "E111: Array contains both {} and {}",
                            element_type, current
                        ));
                    }
                }

                Type::Array {
                    element: Box::new(element_type),
                    length: values.len(),
                }
            }

            Expr::Index { object, index } => {
                let object_type = self.infer(object);
                let index_type = self.infer(index);

                if !index_type.is_integer() && index_type != Type::Unknown {
                    self.error(format!(
                        "E112: Array index must be an integer, found {}",
                        index_type
                    ));
                }

                match object_type {
                    Type::Array { element, length } => {
                        if let Expr::Integer(i) = index.as_ref()
                            && (*i < 0 || *i as usize >= length)
                        {
                            self.error(format!(
                                "E113: Index {} outside array length {}",
                                i, length
                            ));
                        }

                        *element
                    }

                    Type::Unknown => Type::Unknown,

                    other => {
                        self.error(format!("E114: Cannot index type {}", other));

                        Type::Unknown
                    }
                }
            }

            Expr::Range { start, end } => {
                let a = self.infer(start);
                let b = self.infer(end);

                if (!a.is_integer() && a != Type::Unknown)
                    || (!b.is_integer() && b != Type::Unknown)
                {
                    self.error("E107: Range requires integers".to_string());
                }

                Type::Unknown
            }
        }
    }

    fn binary_type(&mut self, left: &Type, operator: &Token, right: &Type) -> Type {
        if *left == Type::Unknown || *right == Type::Unknown {
            return Type::Unknown;
        }

        match operator {
            Token::Plus
            | Token::Minus
            | Token::Multiply
            | Token::Divide
            | Token::Modulo
            | Token::Power => {
                if *operator == Token::Plus && *left == Type::Str && *right == Type::Str {
                    return Type::Str;
                }

                if left.is_numeric() && right.is_numeric() {
                    if left.is_float() || right.is_float() {
                        Type::F64
                    } else {
                        Type::I64
                    }
                } else {
                    self.error(format!(
                        "E115: Cannot apply {:?} to {} and {}",
                        operator, left, right
                    ));

                    Type::Unknown
                }
            }

            Token::EqualEqual | Token::NotEqual => {
                if left != right && !(left.is_numeric() && right.is_numeric()) {
                    self.error(format!("E116: Cannot compare {} and {}", left, right));
                }

                Type::Bool
            }

            Token::Greater | Token::Less | Token::GreaterEqual | Token::LessEqual => {
                if !left.is_numeric() || !right.is_numeric() {
                    self.error(format!(
                        "E117: Ordered comparison requires numbers, found {} and {}",
                        left, right
                    ));
                }

                Type::Bool
            }

            Token::And | Token::Or => {
                if *left != Type::Bool || *right != Type::Bool {
                    self.error("E118: Logical operators require booleans".to_string());
                }

                Type::Bool
            }

            Token::MatMul => self.matrix_multiply_type(left, right),

            _ => Type::Unknown,
        }
    }

    fn matrix_info(ty: &Type) -> Option<(usize, usize, Type)> {
        match ty {
            Type::Array { element, length } => match element.as_ref() {
                Type::Array {
                    element: inner,
                    length: columns,
                } if inner.is_numeric() => Some((*length, *columns, (**inner).clone())),

                _ => None,
            },

            Type::Tensor { element, shape } if shape.len() == 2 && element.is_numeric() => {
                Some((shape[0], shape[1], (**element).clone()))
            }

            _ => None,
        }
    }

    fn matrix_multiply_type(&mut self, left: &Type, right: &Type) -> Type {
        let a = Self::matrix_info(left);
        let b = Self::matrix_info(right);

        match (a, b) {
            (Some((rows_a, cols_a, type_a)), Some((rows_b, cols_b, type_b))) => {
                if cols_a != rows_b {
                    self.error(format!(
                        "E119: Cannot multiply {}x{} by {}x{}",
                        rows_a, cols_a, rows_b, cols_b
                    ));

                    return Type::Unknown;
                }

                let element = if type_a == type_b {
                    type_a
                } else if type_a.is_float() || type_b.is_float() {
                    Type::F64
                } else {
                    Type::I64
                };

                Type::Tensor {
                    element: Box::new(element),
                    shape: vec![rows_a, cols_b],
                }
            }

            _ => {
                self.error(format!(
                    "E120: Matrix multiplication requires two numeric matrices, found {} and {}",
                    left, right
                ));

                Type::Unknown
            }
        }
    }
}
