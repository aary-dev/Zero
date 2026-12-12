use crate::ir::{IRProgram, Instruction, Value};
use std::collections::HashSet;

pub struct DeadStoreEliminator {
    pub stores_removed: usize,
}

impl DeadStoreEliminator {
    pub fn new() -> Self {
        Self { stores_removed: 0 }
    }

    pub fn optimize(&mut self, program: &mut IRProgram) {
        self.stores_removed = 0;

        if !program.functions.is_empty() {
            return;
        }

        if !Self::is_supported(&program.instructions) {
            return;
        }

        self.optimize_block(&mut program.instructions);
    }

    fn is_supported(instructions: &[Instruction]) -> bool {
        instructions.iter().all(|instruction| match instruction {
            Instruction::Store { value, .. } => Self::is_scalar(value),

            Instruction::Load { .. } => true,

            Instruction::Binary { left, right, .. } => {
                Self::is_scalar(left) && Self::is_scalar(right)
            }

            Instruction::Unary { operand, .. } => Self::is_scalar(operand),

            Instruction::Print { values } => values.iter().all(Self::is_scalar),

            Instruction::Halt => true,

            _ => false,
        })
    }

    fn is_scalar(value: &Value) -> bool {
        matches!(
            value,
            Value::Integer(_)
                | Value::Float(_)
                | Value::Boolean(_)
                | Value::String(_)
                | Value::Register(_)
        )
    }

    fn optimize_block(&mut self, instructions: &mut Vec<Instruction>) {
        let mut live_variables = HashSet::new();

        let mut retained = Vec::with_capacity(instructions.len());

        for instruction in instructions.drain(..).rev() {
            match &instruction {
                Instruction::Load { name, .. } => {
                    live_variables.insert(name.clone());
                }

                Instruction::Store { name, .. } if !live_variables.remove(name) => {
                    self.stores_removed += 1;
                    continue;
                }

                _ => {}
            }

            retained.push(instruction);
        }

        retained.reverse();

        *instructions = retained;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_unused_store() {
        let mut program = IRProgram::new();

        program.emit(Instruction::Store {
            name: "x".to_string(),
            value: Value::Integer(100),
        });

        program.emit(Instruction::Print {
            values: vec![Value::Integer(100)],
        });

        program.emit(Instruction::Halt);

        let mut optimizer = DeadStoreEliminator::new();

        optimizer.optimize(&mut program);

        assert_eq!(optimizer.stores_removed, 1);
        assert_eq!(program.instruction_count(), 2);
    }

    #[test]
    fn preserves_used_store() {
        let mut program = IRProgram::new();

        program.emit(Instruction::Store {
            name: "x".to_string(),
            value: Value::Integer(100),
        });

        program.emit(Instruction::Load {
            dest: 0,
            name: "x".to_string(),
        });

        program.emit(Instruction::Print {
            values: vec![Value::Register(0)],
        });

        program.emit(Instruction::Halt);

        let mut optimizer = DeadStoreEliminator::new();

        optimizer.optimize(&mut program);

        assert_eq!(optimizer.stores_removed, 0);
        assert_eq!(program.instruction_count(), 4);
    }

    #[test]
    fn removes_overwritten_store() {
        let mut program = IRProgram::new();

        program.emit(Instruction::Store {
            name: "x".to_string(),
            value: Value::Integer(10),
        });

        program.emit(Instruction::Store {
            name: "x".to_string(),
            value: Value::Integer(20),
        });

        program.emit(Instruction::Load {
            dest: 0,
            name: "x".to_string(),
        });

        program.emit(Instruction::Print {
            values: vec![Value::Register(0)],
        });

        program.emit(Instruction::Halt);

        let mut optimizer = DeadStoreEliminator::new();

        optimizer.optimize(&mut program);

        assert_eq!(optimizer.stores_removed, 1);

        assert!(matches!(
            &program.instructions[0],
            Instruction::Store {
                value: Value::Integer(20),
                ..
            }
        ));
    }
}
