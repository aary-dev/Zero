mod arm64;
mod ast;
mod dead_store;
mod ir;
mod ir_generator;
mod lexer;
mod native;
mod optimizer;
mod parser;
mod semantic;
mod typechecker;
mod types;

use arm64::Arm64Backend;
use dead_store::DeadStoreEliminator;
use ir_generator::IRGenerator;
use lexer::Lexer;
use optimizer::Optimizer;
use parser::Parser;
use semantic::SemanticAnalyzer;
use typechecker::TypeChecker;

use std::env;
use std::fs;
use std::path::Path;
use std::process;
use std::time::Instant;

fn fail(message: &str) -> ! {
    eprintln!("{}", message);
    process::exit(1);
}

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        println!("Zero Compiler v0.1.0");
        println!("Usage: zero <file.zr> [options]");
        println!();
        println!("  -O0       Disable optimisations");
        println!("  -O1       Constant optimisation");
        println!("  -O2       Dead store elimination");
        println!("  --ir      Display IR");
        println!("  --types   Display inferred types");
        println!("  --asm     Generate ARM64 assembly");
        println!("  --run     Build and execute on macOS");
        println!("  --direct  Use original ARM64 emitter");
        println!("  --build   Build native executable");

        process::exit(1);
    }

    let filename = &args[1];

    let mut level: u8 = 0;
    let mut show_ir = false;
    let mut show_types = false;
    let mut build = false;
    let mut direct = false;
    let mut run = false;
    let mut assembly = false;

    for arg in &args[2..] {
        match arg.as_str() {
            "-O0" => level = 0,
            "-O1" => level = 1,
            "-O2" => level = 2,

            "--ir" => show_ir = true,
            "--types" => show_types = true,
            "--asm" => assembly = true,
            "--build" => build = true,
            "--direct" => direct = true,
            "--run" => {
                run = true;
                build = true;
            }

            _ => fail(&format!("Unknown option: {}", arg)),
        }
    }

    if !filename.ends_with(".zr") {
        fail("Expected a .zr file");
    }

    let source =
        fs::read_to_string(filename).unwrap_or_else(|e| fail(&format!("File Error: {}", e)));

    println!("Zero Compiler v0.1.0");
    println!("================================");

    let total_start = Instant::now();

    let start = Instant::now();

    let mut lexer = Lexer::new(&source);

    let tokens = lexer
        .tokenize()
        .unwrap_or_else(|e| fail(&format!("Lexer Error: {}", e)));

    let token_count = tokens.len();
    let lexer_time = start.elapsed();

    let start = Instant::now();

    let mut parser = Parser::new(tokens);

    let mut program = parser
        .parse()
        .unwrap_or_else(|e| fail(&format!("Parser Error: {}", e)));

    let parser_time = start.elapsed();

    let start = Instant::now();

    let mut analyzer = SemanticAnalyzer::new();

    if let Err(errors) = analyzer.analyze(&program) {
        eprintln!("SEMANTIC ANALYSIS FAILED");

        for error in &errors {
            eprintln!("  {}", error);
        }

        fail(&format!("Errors: {}", errors.len()));
    }

    let semantic_time = start.elapsed();

    let start = Instant::now();

    let mut checker = TypeChecker::new();

    if let Err(errors) = checker.check(&program) {
        eprintln!("TYPE CHECKING FAILED");

        for error in &errors {
            eprintln!("  {}", error);
        }

        fail(&format!("Errors: {}", errors.len()));
    }

    let type_time = start.elapsed();

    let start = Instant::now();

    let mut generator = IRGenerator::new();

    let native_input = if !direct && (assembly || build) {
        Some(program.clone())
    } else {
        None
    };
    let baseline = generator
        .generate(&program)
        .unwrap_or_else(|e| fail(&format!("IR Error: {}", e)));

    let before = baseline.instruction_count();

    let baseline_time = start.elapsed();

    let start = Instant::now();

    let mut optimizer = Optimizer::new();

    if level >= 1 {
        optimizer.optimize(&mut program);
    }

    let optimization_time = start.elapsed();

    let start = Instant::now();

    let mut ir_program = if level >= 1 {
        generator
            .generate(&program)
            .unwrap_or_else(|e| fail(&format!("IR Error: {}", e)))
    } else {
        baseline
    };

    let after_o1 = ir_program.instruction_count();

    let ir_time = start.elapsed();

    let start = Instant::now();

    let mut dead_store = DeadStoreEliminator::new();

    if level >= 2 {
        dead_store.optimize(&mut ir_program);
    }

    let dead_store_time = start.elapsed();

    let after = ir_program.instruction_count();

    let frontend_time = total_start.elapsed();

    let backend_start = Instant::now();

    let out = Path::new(filename).with_extension("");
    if out == Path::new(filename) || out.with_extension("s") == out {
        fail("Invalid output path");
    }
    if let Some(input) = native_input {
        if assembly {
            native::build(&input, &out.with_extension("s"), level, true)
                .unwrap_or_else(|e| fail(&e));
        }
        if build {
            native::build(&input, &out, level, false).unwrap_or_else(|e| fail(&e));
        }
        println!("Native backend: Clang / macOS (independent of diagnostic IR)");
    } else if build || assembly {
        let mut backend = Arm64Backend::new();

        let source_path = Path::new(filename);

        let output = source_path.with_extension("");

        let assembly_path = output.with_extension("s");

        if output == source_path || assembly_path == source_path || output == assembly_path {
            fail("Invalid output filename");
        }

        if build {
            backend
                .build(&ir_program, &output)
                .unwrap_or_else(|e| fail(&format!("ARM64 Error: {}", e)));

            println!("Native executable generated");
            println!("Output: {}", output.display());
            println!("Architecture: ARM64");
        } else {
            backend
                .generate(&ir_program)
                .unwrap_or_else(|e| fail(&format!("ARM64 Error: {}", e)));

            backend
                .save_assembly(&assembly_path)
                .unwrap_or_else(|e| fail(&format!("Assembly Error: {}", e)));
        }

        println!("Assembly: {}", assembly_path.display());
    }

    let backend_time = backend_start.elapsed();

    let total_time = total_start.elapsed();

    let removed = before.saturating_sub(after);

    let reduction = if before > 0 {
        removed as f64 / before as f64 * 100.0
    } else {
        0.0
    };

    println!("================================");
    println!("COMPILER STATISTICS");
    println!("================================");

    println!("File: {}", filename);
    println!("Source size: {} bytes", source.len());
    println!("Tokens: {}", token_count);
    println!("Statements: {}", program.statements.len());
    println!("Functions: {}", ir_program.functions.len());

    println!("================================");
    println!("PERFORMANCE");
    println!("================================");

    println!("Lexer:          {:?}", lexer_time);
    println!("Parser:         {:?}", parser_time);
    println!("Semantic:       {:?}", semantic_time);
    println!("Type checker:   {:?}", type_time);
    println!("Baseline IR:    {:?}", baseline_time);
    println!("Optimiser:      {:?}", optimization_time);
    println!("Final IR:       {:?}", ir_time);
    println!("Dead stores:    {:?}", dead_store_time);
    println!("Frontend:       {:?}", frontend_time);

    if build || assembly {
        println!("ARM64 backend:  {:?}", backend_time);
    }

    println!("Total:          {:?}", total_time);

    println!("================================");
    println!("ZERO IR STATISTICS");
    println!("================================");

    println!("Level: O{}", level);

    println!("Constants folded: {}", optimizer.constants_folded);

    println!("Constants propagated: {}", optimizer.constants_propagated);

    println!("Dead stores removed: {}", dead_store.stores_removed);

    println!("Instructions before: {}", before);
    println!("Instructions after O1: {}", after_o1);
    println!("Final instructions: {}", after);
    println!("Instructions removed: {}", removed);
    println!("IR reduction: {:.2}%", reduction);

    if show_types {
        println!("================================");
        println!("INFERRED GLOBAL TYPES");
        println!("================================");

        let mut globals: Vec<_> = checker.globals().iter().collect();

        globals.sort_by(|a, b| a.0.cmp(b.0));

        for (name, ty) in globals {
            match ty.size_bytes() {
                Some(size) => {
                    println!("{:<15} {:<25} {} bytes", name, ty.to_string(), size);
                }

                None => {
                    println!("{:<15} {:<25} unknown size", name, ty.to_string());
                }
            }
        }
    }

    if show_ir {
        println!("================================");
        println!("ZERO INTERMEDIATE REPRESENTATION");
        println!("================================");

        for function in &ir_program.functions {
            println!();
            println!("FUNCTION {}", function.name);
            println!("Parameters: {:?}", function.parameters);

            for (index, instruction) in function.instructions.iter().enumerate() {
                println!("  {:04}  {:?}", index, instruction);
            }
        }

        println!();
        println!("MAIN");

        for (index, instruction) in ir_program.instructions.iter().enumerate() {
            println!("  {:04}  {:?}", index, instruction);
        }
    }

    println!("================================");

    if build {
        println!("NATIVE BUILD SUCCESSFUL");
    } else if assembly {
        println!("ASSEMBLY GENERATION SUCCESSFUL");
    } else {
        println!("IR GENERATION SUCCESSFUL");
    }

    println!("Errors: 0");
    println!("================================");
    if run {
        let exe = out.canonicalize().unwrap_or_else(|e| fail(&e.to_string()));
        let status = std::process::Command::new(exe)
            .status()
            .unwrap_or_else(|e| fail(&e.to_string()));
        process::exit(status.code().unwrap_or(1));
    }
}
