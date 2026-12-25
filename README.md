# Zero (aary fork)

## Getting Started

1. Download and extract the ZIP file.

2. Open Terminal in the folder containing the extracted project. Replace `ZeroV1` with your folder's name if it differs.

   ```sh
   cd ZeroV1
   ```

3. Build the compiler.

   ```sh
   cargo build --release
   ```

4. Create a file called `hello.zr` in the project folder and add this line.

   ```text
   print("Hello, World!")
   ```

5. Compile and run your program.

   ```sh
   ./target/release/zero hello.zr -O2 --run
   ```

## Requirements

- macOS with Apple Silicon
- Rust and Cargo installed
- Apple Command Line Tools

## Supported flags

| Flag | Description |
| --- | --- |
| `--run` | Compile and run |
| `--build` | Create a standalone executable |
| `--asm` | Generate assembly |
| `--ir` | Display intermediate representation |
| `--types` | Display inferred types |
| `-O0` | Disable optimisations |
| `-O1` | Enable basic optimisations |
| `-O2` | Enable additional optimisations |

Zero is an experimental compiled language for Apple Silicon Macs. Its compiler is written in Rust. The default backend translates checked Zero programs into C++20 and invokes Apple Clang to build native executables.

## Try it

Install Rust with Cargo (edition 2024) and the Apple command line tools. From the project root, run the example below.

```sh
cargo run --release -- suite.zr -O2 --run
```

The demo exercises functions, arrays, arithmetic, matrix multiplication and parallel array updates. The executable is saved as `suite`. Build only trusted programs. Build commands can replace same-named outputs.

## Write a program

Save this example as `squares.zr` and run `./target/release/zero squares.zr -O2 --run`.

```text
fn square(n) => n * n
for i in 1..6 {
    print(square(i))
}
```

The upper limit is exclusive. This prints 1, 4, 9, 16 and 25 on separate lines.

## Check the compiler

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
bash verify.sh
```

The verification script runs Rust tests, compares native output at two optimisation levels and checks six intentional errors in `test.zr`. Use `suite.zr` as the starting example. The older `main.zr` includes unsupported model declarations.

## Current limits

- The default native backend uses the checked syntax tree. The separate Zero IR statistics describe the compiler's own passes and do not measure execution speed.
- Use `--direct --build` for the original ARM64 emitter. It supports a smaller set of integer programs.
- Double matrix products use Apple Accelerate. GPU blocks currently fall back to the CPU. Only independent indexed fills in eligible parallel loops use Dispatch.
- Model and tensor declarations cannot yet be executed. Type inference is partial. Define functions before calling them and use parameters and local variables.
