use crate::ast::{Expr, Program, Stmt};
use crate::ir::{BinaryOp, IRFunction, IRProgram, Instruction, Label, Register, UnaryOp, Value};
use crate::lexer::Token;
use crate::types::Type;

pub struct IRGenerator {
    next_register: Register,
    next_label: Label,
    instructions: Vec<Instruction>,
    functions: Vec<IRFunction>,
}

impl IRGenerator {
    pub fn new() -> Self {
        Self {
            next_register: 0,
            next_label: 0,
            instructions: Vec::new(),
            functions: Vec::new(),
        }
    }

    fn register(&mut self) -> Register {
        let register = self.next_register;
        self.next_register += 1;
        register
    }

    fn label(&mut self) -> Label {
        let label = self.next_label;
        self.next_label += 1;
        label
    }

    fn emit(&mut self, instruction: Instruction) {
        self.instructions.push(instruction);
    }

    pub fn generate(&mut self, program: &Program) -> Result<IRProgram, String> {
        self.next_register = 0;
        self.next_label = 0;
        self.instructions.clear();
        self.functions.clear();

        for statement in &program.statements {
            self.generate_statement(statement)?;
        }

        self.emit(Instruction::Halt);

        Ok(IRProgram {
            functions: std::mem::take(&mut self.functions),
            instructions: std::mem::take(&mut self.instructions),
        })
    }

    fn generate_block(&mut self, body: &[Stmt]) -> Result<Vec<Instruction>, String> {
        let previous = std::mem::take(&mut self.instructions);

        let result = body
            .iter()
            .try_for_each(|stmt| self.generate_statement(stmt));

        let generated = std::mem::replace(&mut self.instructions, previous);

        result?;

        Ok(generated)
    }

    fn generate_statement(&mut self, statement: &Stmt) -> Result<(), String> {
        match statement {
            Stmt::Let { name, value } => {
                let value = self.generate_expression(value)?;

                self.emit(Instruction::Store {
                    name: name.clone(),
                    value,
                });
            }

            Stmt::Assign { target, value } => {
                let value = self.generate_expression(value)?;

                match target {
                    Expr::Identifier(name) => {
                        self.emit(Instruction::Store {
                            name: name.clone(),
                            value,
                        });
                    }

                    Expr::Index { object, index } => {
                        let array = self.generate_expression(object)?;

                        let index = self.generate_expression(index)?;

                        self.emit(Instruction::ArrayStore {
                            array,
                            index,
                            value,
                        });
                    }

                    _ => {
                        return Err("IR: Invalid assignment target".to_string());
                    }
                }
            }

            Stmt::Expression(expr) => {
                self.generate_expression(expr)?;
            }

            Stmt::Function {
                name,
                parameters,
                body,
            } => {
                let mut instructions = self.generate_block(body)?;

                if !matches!(instructions.last(), Some(Instruction::Return { .. })) {
                    instructions.push(Instruction::Return { value: None });
                }

                let function = IRFunction {
                    name: name.clone(),
                    parameters: parameters.clone(),
                    return_type: Type::Unknown,
                    instructions,
                };

                self.functions.push(function);
            }

            Stmt::Return(value) => {
                let value = match value {
                    Some(expr) => Some(self.generate_expression(expr)?),

                    None => None,
                };

                self.emit(Instruction::Return { value });
            }

            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let condition = self.generate_expression(condition)?;

                let true_label = self.label();
                let false_label = self.label();
                let end_label = self.label();

                self.emit(Instruction::Branch {
                    condition,
                    true_label,
                    false_label,
                });

                self.emit(Instruction::Label(true_label));

                for stmt in then_branch {
                    self.generate_statement(stmt)?;
                }

                self.emit(Instruction::Jump { target: end_label });

                self.emit(Instruction::Label(false_label));

                if let Some(branch) = else_branch {
                    for stmt in branch {
                        self.generate_statement(stmt)?;
                    }
                }

                self.emit(Instruction::Label(end_label));
            }

            Stmt::While { condition, body } => {
                let start_label = self.label();
                let body_label = self.label();
                let end_label = self.label();

                self.emit(Instruction::Label(start_label));

                let condition = self.generate_expression(condition)?;

                self.emit(Instruction::Branch {
                    condition,
                    true_label: body_label,
                    false_label: end_label,
                });

                self.emit(Instruction::Label(body_label));

                for stmt in body {
                    self.generate_statement(stmt)?;
                }

                self.emit(Instruction::Jump {
                    target: start_label,
                });

                self.emit(Instruction::Label(end_label));
            }

            Stmt::For {
                variable,
                iterable,
                body,
            } => {
                self.generate_for_loop(variable, iterable, body)?;
            }

            Stmt::ParallelFor {
                variable,
                iterable,
                body,
            } => match iterable {
                Expr::Range { start, end } => {
                    let start = self.generate_expression(start)?;

                    let end = self.generate_expression(end)?;

                    let body = self.generate_block(body)?;

                    self.emit(Instruction::ParallelFor {
                        variable: variable.clone(),
                        start,
                        end,
                        body,
                    });
                }

                _ => {
                    return Err("IR: Parallel loops currently require a range".to_string());
                }
            },

            Stmt::Gpu { body } => {
                let body = self.generate_block(body)?;

                self.emit(Instruction::GpuBlock { body });
            }

            Stmt::Model { name, .. } => {
                return Err(format!("IR: Model '{}' requires the AI backend", name));
            }

            Stmt::Tensor { name, value } => match value {
                Some(expr) => {
                    let value = self.generate_expression(expr)?;

                    self.emit(Instruction::Store {
                        name: name.clone(),
                        value,
                    });
                }

                None => {
                    return Err(format!("IR: Tensor '{}' requires an initial value", name));
                }
            },
        }

        Ok(())
    }

    fn generate_for_loop(
        &mut self,
        variable: &str,
        iterable: &Expr,
        body: &[Stmt],
    ) -> Result<(), String> {
        let (start, end) = match iterable {
            Expr::Range { start, end } => (
                self.generate_expression(start)?,
                self.generate_expression(end)?,
            ),

            _ => {
                return Err("IR: For loops currently require a range".to_string());
            }
        };

        let start_label = self.label();
        let body_label = self.label();
        let end_label = self.label();

        self.emit(Instruction::Store {
            name: variable.to_string(),
            value: start,
        });

        self.emit(Instruction::Label(start_label));

        let current = self.register();

        self.emit(Instruction::Load {
            dest: current,
            name: variable.to_string(),
        });

        let comparison = self.register();

        self.emit(Instruction::Binary {
            dest: comparison,
            operator: BinaryOp::Less,
            left: Value::Register(current),
            right: end,
        });

        self.emit(Instruction::Branch {
            condition: Value::Register(comparison),
            true_label: body_label,
            false_label: end_label,
        });

        self.emit(Instruction::Label(body_label));

        for stmt in body {
            self.generate_statement(stmt)?;
        }

        let increment = self.register();

        self.emit(Instruction::Binary {
            dest: increment,
            operator: BinaryOp::Add,
            left: Value::Register(current),
            right: Value::Integer(1),
        });

        self.emit(Instruction::Store {
            name: variable.to_string(),
            value: Value::Register(increment),
        });

        self.emit(Instruction::Jump {
            target: start_label,
        });

        self.emit(Instruction::Label(end_label));

        Ok(())
    }

    fn generate_expression(&mut self, expr: &Expr) -> Result<Value, String> {
        match expr {
            Expr::Integer(value) => Ok(Value::Integer(*value)),

            Expr::Float(value) => Ok(Value::Float(*value)),

            Expr::Boolean(value) => Ok(Value::Boolean(*value)),

            Expr::String(value) => Ok(Value::String(value.clone())),

            Expr::Identifier(name) => {
                let dest = self.register();

                self.emit(Instruction::Load {
                    dest,
                    name: name.clone(),
                });

                Ok(Value::Register(dest))
            }

            Expr::Binary {
                left,
                operator,
                right,
            } => {
                let left = self.generate_expression(left)?;

                let right = self.generate_expression(right)?;

                let dest = self.register();

                if *operator == Token::MatMul {
                    self.emit(Instruction::MatrixMultiply { dest, left, right });
                } else {
                    let operator = Self::binary_operator(operator)?;

                    self.emit(Instruction::Binary {
                        dest,
                        operator,
                        left,
                        right,
                    });
                }

                Ok(Value::Register(dest))
            }

            Expr::Unary { operator, operand } => {
                let operand = self.generate_expression(operand)?;

                let dest = self.register();

                let operator = match operator {
                    Token::Minus => UnaryOp::Negate,
                    Token::Plus => UnaryOp::Positive,
                    Token::Not => UnaryOp::Not,

                    _ => {
                        return Err(format!("IR: Unsupported unary operator {:?}", operator));
                    }
                };

                self.emit(Instruction::Unary {
                    dest,
                    operator,
                    operand,
                });

                Ok(Value::Register(dest))
            }

            Expr::Call { name, arguments } => {
                let mut values = Vec::with_capacity(arguments.len());

                for argument in arguments {
                    values.push(self.generate_expression(argument)?);
                }

                if name == "print" {
                    self.emit(Instruction::Print { values });

                    return Ok(Value::Void);
                }

                let dest = self.register();

                self.emit(Instruction::Call {
                    dest: Some(dest),
                    name: name.clone(),
                    arguments: values,
                });

                Ok(Value::Register(dest))
            }

            Expr::Array(values) => {
                let mut elements = Vec::with_capacity(values.len());

                for value in values {
                    elements.push(self.generate_expression(value)?);
                }

                let dest = self.register();

                self.emit(Instruction::ArrayCreate { dest, elements });

                Ok(Value::Register(dest))
            }

            Expr::Index { object, index } => {
                let array = self.generate_expression(object)?;

                let index = self.generate_expression(index)?;

                let dest = self.register();

                self.emit(Instruction::ArrayLoad { dest, array, index });

                Ok(Value::Register(dest))
            }

            Expr::Range { .. } => Err("IR: Standalone ranges are not supported yet".to_string()),
        }
    }

    fn binary_operator(token: &Token) -> Result<BinaryOp, String> {
        match token {
            Token::Plus => Ok(BinaryOp::Add),
            Token::Minus => Ok(BinaryOp::Subtract),
            Token::Multiply => Ok(BinaryOp::Multiply),
            Token::Divide => Ok(BinaryOp::Divide),
            Token::Modulo => Ok(BinaryOp::Modulo),
            Token::Power => Ok(BinaryOp::Power),

            Token::EqualEqual => Ok(BinaryOp::Equal),
            Token::NotEqual => Ok(BinaryOp::NotEqual),

            Token::Greater => Ok(BinaryOp::Greater),
            Token::Less => Ok(BinaryOp::Less),

            Token::GreaterEqual => Ok(BinaryOp::GreaterEqual),

            Token::LessEqual => Ok(BinaryOp::LessEqual),

            Token::And => Ok(BinaryOp::And),
            Token::Or => Ok(BinaryOp::Or),

            Token::MatMul => Ok(BinaryOp::MatMul),

            _ => Err(format!("IR: Unsupported binary operator {:?}", token)),
        }
    }
}
