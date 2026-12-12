use crate::types::Type;

pub type Register = u32;
pub type Label = u32;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Integer(i64),
    Float(f64),
    Boolean(bool),
    String(String),

    Register(Register),
    Void,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Power,

    Equal,
    NotEqual,
    Greater,
    Less,
    GreaterEqual,
    LessEqual,

    And,
    Or,

    MatMul,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Negate,
    Positive,
    Not,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Instruction {
    Store {
        name: String,
        value: Value,
    },

    Load {
        dest: Register,
        name: String,
    },

    Binary {
        dest: Register,
        operator: BinaryOp,
        left: Value,
        right: Value,
    },

    Unary {
        dest: Register,
        operator: UnaryOp,
        operand: Value,
    },

    Call {
        dest: Option<Register>,
        name: String,
        arguments: Vec<Value>,
    },

    Return {
        value: Option<Value>,
    },

    Print {
        values: Vec<Value>,
    },

    Label(Label),

    Jump {
        target: Label,
    },

    Branch {
        condition: Value,
        true_label: Label,
        false_label: Label,
    },

    ArrayCreate {
        dest: Register,
        elements: Vec<Value>,
    },

    ArrayLoad {
        dest: Register,
        array: Value,
        index: Value,
    },

    ArrayStore {
        array: Value,
        index: Value,
        value: Value,
    },

    ParallelFor {
        variable: String,
        start: Value,
        end: Value,
        body: Vec<Instruction>,
    },

    GpuBlock {
        body: Vec<Instruction>,
    },

    MatrixMultiply {
        dest: Register,
        left: Value,
        right: Value,
    },

    Halt,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IRFunction {
    pub name: String,
    pub parameters: Vec<String>,
    pub return_type: Type,
    pub instructions: Vec<Instruction>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IRProgram {
    pub functions: Vec<IRFunction>,
    pub instructions: Vec<Instruction>,
}

impl IRProgram {
    #[cfg(test)]
    pub fn new() -> Self {
        Self {
            functions: Vec::new(),
            instructions: Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn emit(&mut self, instruction: Instruction) {
        self.instructions.push(instruction);
    }

    pub fn instruction_count(&self) -> usize {
        fn count(instructions: &[Instruction]) -> usize {
            instructions
                .iter()
                .map(|instruction| match instruction {
                    Instruction::GpuBlock { body } | Instruction::ParallelFor { body, .. } => {
                        1 + count(body)
                    }

                    _ => 1,
                })
                .sum()
        }

        let main_count = count(&self.instructions);

        let function_count: usize = self
            .functions
            .iter()
            .map(|function| count(&function.instructions))
            .sum();

        main_count + function_count
    }
}
