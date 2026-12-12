use crate::ir::{BinaryOp, IRProgram, Instruction, UnaryOp, Value};

use std::collections::HashMap;
use std::fmt::Write;
use std::fs;
use std::path::Path;
use std::process::Command;

pub struct Arm64Backend {
    assembly: String,
    data: String,
    string_counter: usize,
    variables: HashMap<String, usize>,
    registers: HashMap<u32, usize>,
    stack_size: usize,
}

impl Arm64Backend {
    pub fn new() -> Self {
        Self {
            assembly: String::new(),
            data: String::new(),
            string_counter: 0,
            variables: HashMap::new(),
            registers: HashMap::new(),
            stack_size: 0,
        }
    }

    fn emit(&mut self, instruction: &str) {
        self.assembly.push_str(instruction);
        self.assembly.push('\n');
    }

    fn allocate_stack(&mut self) -> usize {
        let offset = self.stack_size;
        self.stack_size += 8;
        offset
    }

    fn allocate_variable(&mut self, name: &str) {
        if !self.variables.contains_key(name) {
            let offset = self.allocate_stack();

            self.variables.insert(name.to_string(), offset);
        }
    }

    fn allocate_register(&mut self, id: u32) {
        if !self.registers.contains_key(&id) {
            let offset = self.allocate_stack();

            self.registers.insert(id, offset);
        }
    }

    fn prepare_stack(&mut self, program: &IRProgram) {
        self.stack_size = 16;

        for instruction in &program.instructions {
            match instruction {
                Instruction::Store { name, .. } => {
                    self.allocate_variable(name);
                }

                Instruction::Load { dest, .. }
                | Instruction::Binary { dest, .. }
                | Instruction::Unary { dest, .. } => {
                    self.allocate_register(*dest);
                }

                _ => {}
            }
        }

        self.stack_size = (self.stack_size + 15) & !15;
    }

    pub fn generate(&mut self, program: &IRProgram) -> Result<String, String> {
        self.assembly.clear();
        self.data.clear();
        self.variables.clear();
        self.registers.clear();

        self.string_counter = 0;

        if !program.functions.is_empty() {
            return Err("Native functions are not supported yet".to_string());
        }

        self.prepare_stack(program);

        if self.stack_size > 4080 {
            return Err("Program exceeds current stack allocation limit".to_string());
        }

        self.emit(".section __TEXT,__text,regular,pure_instructions");
        self.emit(".globl _main");
        self.emit(".p2align 2");
        self.emit("");
        self.emit("_main:");

        self.emit("    stp x29, x30, [sp, #-16]!");
        self.emit("    mov x29, sp");

        self.emit(&format!("    sub sp, sp, #{}", self.stack_size));

        self.emit("");

        for instruction in &program.instructions {
            self.generate_instruction(instruction)?;
        }

        self.emit("    mov w0, #0");

        self.emit(&format!("    add sp, sp, #{}", self.stack_size));

        self.emit("    ldp x29, x30, [sp], #16");
        self.emit("    ret");
        self.emit("");

        self.emit("Lzero_div_error:");
        self.emit("    mov w0, #1");
        self.emit("    bl _exit");
        self.emit("");

        self.emit(".section __TEXT,__cstring,cstring_literals");

        self.emit("Lzero_int_format:");
        self.emit("    .asciz \"%lld\\n\"");

        self.assembly.push_str(&self.data);

        Ok(self.assembly.clone())
    }

    fn load_integer(&mut self, register: &str, value: i64) {
        let bits = value as u64;

        self.emit(&format!("    movz {}, #{}", register, bits & 0xffff));

        for shift in [16, 32, 48] {
            let chunk = (bits >> shift) & 0xffff;

            if chunk != 0 {
                self.emit(&format!(
                    "    movk {}, #{}, lsl #{}",
                    register, chunk, shift
                ));
            }
        }
    }

    fn load_value(&mut self, register: &str, value: &Value) -> Result<(), String> {
        match value {
            Value::Integer(number) => {
                self.load_integer(register, *number);
            }

            Value::Register(id) => {
                let offset = *self
                    .registers
                    .get(id)
                    .ok_or_else(|| format!("Unknown register {}", id))?;

                self.emit(&format!("    ldr {}, [sp, #{}]", register, offset));
            }

            other => {
                return Err(format!("Unsupported runtime value {:?}", other));
            }
        }

        Ok(())
    }

    fn save_register(&mut self, id: u32, source: &str) -> Result<(), String> {
        let offset = *self
            .registers
            .get(&id)
            .ok_or_else(|| format!("Unknown destination register {}", id))?;

        self.emit(&format!("    str {}, [sp, #{}]", source, offset));

        Ok(())
    }

    fn generate_instruction(&mut self, instruction: &Instruction) -> Result<(), String> {
        match instruction {
            Instruction::Store { name, value } => {
                self.load_value("x9", value)?;

                let offset = self.variables[name];

                self.emit(&format!("    str x9, [sp, #{}]", offset));
            }

            Instruction::Load { dest, name } => {
                let offset = *self
                    .variables
                    .get(name)
                    .ok_or_else(|| format!("Unknown variable {}", name))?;

                self.emit(&format!("    ldr x9, [sp, #{}]", offset));

                self.save_register(*dest, "x9")?;
            }

            Instruction::Binary {
                dest,
                operator,
                left,
                right,
            } => {
                self.generate_binary(*dest, operator, left, right)?;
            }

            Instruction::Unary {
                dest,
                operator,
                operand,
            } => {
                self.load_value("x9", operand)?;

                match operator {
                    UnaryOp::Negate => {
                        self.emit("    neg x9, x9");
                    }

                    UnaryOp::Positive => {}

                    UnaryOp::Not => {
                        self.emit("    cmp x9, #0");
                        self.emit("    cset x9, eq");
                    }
                }

                self.save_register(*dest, "x9")?;
            }

            Instruction::Print { values } => {
                self.generate_print(values)?;
            }

            Instruction::Halt => {}

            other => {
                return Err(format!("Unsupported ARM64 instruction {:?}", other));
            }
        }

        Ok(())
    }

    fn generate_binary(
        &mut self,
        dest: u32,
        operator: &BinaryOp,
        left: &Value,
        right: &Value,
    ) -> Result<(), String> {
        self.load_value("x9", left)?;
        self.load_value("x10", right)?;

        match operator {
            BinaryOp::Add => {
                self.emit("    add x11, x9, x10");
            }

            BinaryOp::Subtract => {
                self.emit("    sub x11, x9, x10");
            }

            BinaryOp::Multiply => {
                self.emit("    mul x11, x9, x10");
            }

            BinaryOp::Divide => {
                self.emit("    cbz x10, Lzero_div_error");
                self.emit("    sdiv x11, x9, x10");
            }

            BinaryOp::Modulo => {
                self.emit("    cbz x10, Lzero_div_error");
                self.emit("    sdiv x11, x9, x10");
                self.emit("    msub x11, x11, x10, x9");
            }

            other => {
                return Err(format!("Unsupported binary operation {:?}", other));
            }
        }

        self.save_register(dest, "x11")?;

        Ok(())
    }

    fn generate_print(&mut self, values: &[Value]) -> Result<(), String> {
        if values.is_empty() {
            self.print_string("")?;
            return Ok(());
        }

        if values.len() != 1 {
            return Err("Native printing currently supports one argument".to_string());
        }

        match &values[0] {
            Value::String(text) => {
                self.print_string(text)?;
            }

            Value::Boolean(boolean) => {
                self.print_string(if *boolean { "true" } else { "false" })?;
            }

            value => {
                self.load_value("x9", value)?;

                self.emit("    str x9, [sp]");

                self.emit("    adrp x0, Lzero_int_format@PAGE");

                self.emit("    add x0, x0, Lzero_int_format@PAGEofF");

                self.emit("    bl _printf");
            }
        }

        Ok(())
    }

    fn print_string(&mut self, text: &str) -> Result<(), String> {
        if text.as_bytes().contains(&0) {
            return Err("Embedded null bytes are unsupported".to_string());
        }

        let label = format!("Lzero_string_{}", self.string_counter);

        self.string_counter += 1;

        writeln!(&mut self.data, "{}:", label).unwrap();

        for byte in text.as_bytes() {
            writeln!(&mut self.data, "    .byte {}", byte).unwrap();
        }

        self.data.push_str("    .byte 0\n");

        self.emit(&format!("    adrp x0, {}@PAGE", label));

        self.emit(&format!("    add x0, x0, {}@PAGEofF", label));

        self.emit("    bl _puts");

        Ok(())
    }

    pub fn save_assembly(&self, path: &Path) -> Result<(), String> {
        fs::write(path, &self.assembly).map_err(|error| format!("Assembly write failed: {}", error))
    }

    pub fn build(&mut self, program: &IRProgram, output: &Path) -> Result<(), String> {
        self.generate(program)?;

        let assembly_path = output.with_extension("s");

        self.save_assembly(&assembly_path)?;

        let result = Command::new("clang")
            .arg("-arch")
            .arg("arm64")
            .arg(&assembly_path)
            .arg("-o")
            .arg(output)
            .output()
            .map_err(|error| format!("Failed to launch clang: {}", error))?;

        if !result.status.success() {
            return Err(format!(
                "Native build failed:\n{}",
                String::from_utf8_lossy(&result.stderr)
            ));
        }

        Ok(())
    }
}
