https://revanthnemtoor.github.io/smrti_docs.github.io/

# Smrti Programming Language (स्मृति)

A statically-typed, compiled programming language based on Sanskrit vocabulary, targeting **x86_64 Linux** via NASM assembly. "Smrti" means "Memory" or "Remembrance", reflecting the language's focus on memory safety and precision.

## 🚀 System Requirements

To build and run the compiler, you need:

- **Linux OS** (x86_64 architecture)
- **Rust Toolchain** (latest stable)
  - Install via rustup: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- **NASM** (Netwide Assembler)
- **Binutils** (specifically `ld` linker)
- **ImageMagick** (optional, for viewing PPM outputs)

### Installing Dependencies (Arch Linux)
```bash
sudo pacman -S rust nasm binutils imagemagick
```

### Installing Dependencies (Ubuntu/Debian)
```bash
sudo apt update
sudo apt install rustc cargo nasm binutils imagemagick
```

## 🛠️ How to Build & Run

1. **Clone the Repository**
   ```bash
   git clone https://github.com/revanthnemtoor/smrti_lang.git
   cd smrti_lang
   ```

2. **Run a Script**
   Use `cargo run` to compile a `.smrti` file to assembly (`out.asm`), and then use the helper script `build_asm.sh` to assemble and link it.

   ```bash
   # 1. Compile Smrti (.smrti) to Assembly (.asm)
   cargo run examples/mandelbrot/mandel_opt.smrti

   # 2. Assemble and Link to native binary
   ./build_asm.sh

   # 3. Execution
   ./hello_world
   ```

   *Note: `build_asm.sh` assumes the output assembly file is named `out.asm` and the resulting binary is `hello_world`.*

## 📖 Language Guide

The language uses a **Subject-Object-Verb (SOV)** sentence structure, inspired by Panini's grammar rules (`Panini Syntax`).

### 1. Variables (`man`)
Declare variables using `man` (mnemonics for Pramana?). Types are strict.
```smrti
man x: Ank = 10;          // Integer (Ank)
man pi: Dashansh = 3.14;  // Float (Dashansh)
man msg: Str = "Namaste"; // String
```

### 2. Output (`vada`)
Print to stdout using `vada`. It follows the value.
```smrti
"Hello World" vada;
x vada;
```

### 3. Control Flow

**If-Else (`yadi` ... `anyatha`)**
```smrti
yadi x > 5 {
    "Greater" vada;
} anyatha {
    "Lesser" vada;
}
```

**Loops (`yavat`)**
```smrti
man i: Ank = 0;
yavat i < 5 {
    i vada;
    i = i + 1;
}
```

**Break & Continue**
- `viram`: Break loop
- `anuvart`: Continue (Skip iteration)

### 4. Memory & Arrays (`khanda`, `avyuha_navam`)

**Stack Arrays**
```smrti
man arr: khanda[Ank:5] = [1, 2, 3, 4, 5];
arr[0] vada;
```

**Heap Allocation (Manual Buffer)**
```smrti
// Allocate 100 units (800 bytes) on heap
man buffer: Reference<Ank> = avyuha_navam(100); 

// Write byte at offset
byte_write(buffer, 0, 255);
```

### 5. File I/O
Native Linux syscall wrappers.
```smrti
man fd: Ank = file_open("output.txt", 577, 420); // Flags & Mode
file_write(fd, "Data", 4);
file_close(fd);
```

### 6. Concurrency (`saha`)
Spawn lightweight threads.
```smrti
saha:
    "Thread 1" vada;
    "Thread 2" vada;
iti;
```

## 📂 Examples

Check the `examples/` directory for code samples:
- **`mandelbrot/`**: High-performance Mandelbrot set generator (0.08s runtime!).
- **`networking/`**: A working HTTP server.
- **`fibonacci/`**: Recursive and Memoized Fibonacci.
- **`panini_syntax/`**: Demos of the SOV grammar features.
