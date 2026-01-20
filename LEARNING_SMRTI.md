# 🎓 Learning Smrti (स्मृति)

Welcome to **Smrti**, a programming language rooted in Sanskrit vocabulary and Panini's grammar structure. This guide will take you from a beginner to writing complex programs in Smrti.

---

## 1. Introduction

Smrti is a statically-typed, compiled language that combines modern programming concepts with ancient linguistic structures. It compiles to x86_64 assembly for high performance.

### Key Concepts
- **SOV Structure**: Often follows Subject-Object-Verb patterns (e.g., `"Hello" vada` instead of `print("Hello")`).
- **Sanskrit Keywords**: Uses Sanskrit terms for core logic (English aliases are often available).
- **Vibhakti (Case Endings)**: Uses suffixes for range loops and other relationships.

---

## 2. Hello World

Let's start with the classic example.

```smrti
sutra Mukhyam() {
    "Namaste World!" vada;
}
```

- `sutra Mukhyam()`: Defines the main entry point function (like `main()` in C/Rust).
- `"Namaste World!"`: A string literal.
- `vada`: The command to "speak" or print the preceding value.

---

## 3. Variables & Types

Declare variables using `man` (short for *Pramana*/Standard or *Man* as in variable).

```smrti
man age: Ank = 25;              // Integer (Ank)
man pi: Dashansh = 3.14159;     // Float (Dashansh)
man name: Sutra = "Revanth";    // String (Sutra/Vakya)
man is_coding: Bool = satyam;   // Boolean (satyam/mithya)
```

### Basic Types
| Smrti Type | English Equivalent | Description |
| :--- | :--- | :--- |
| `Ank` | `int` | 64-bit Signed Integer |
| `Dashansh` | `float` | 64-bit Floating Point |
| `Sutra` | `string` | String reference |
| `Bool` | `bool` | True/False (`satyam` / `mithya`) |
| `Shunya` | `void` | No return value |

---

## 4. Control Flow

### If-Else (`yadi` ... `anyatha`)
Use `yadi` (if) and `anyatha` (else).

```smrti
man score: Ank = 85;

yadi score > 90 {
    "Excellent" vada;
} anyatha {
    "Good" vada;
}
```

### While Loop (`yavat`)
Use `yavat` (while/as long as).

```smrti
man i: Ank = 0;
yavat i < 5 {
    i vada;
    i = i + 1;
}
```

### Range Loop (Vibhakti Syntax)
Smrti uses Sanskrit grammatical cases (Vibhakti) for ranges:
- **`-tah`**: "From" (Ablative case)
- **`-paryantam`**: "Up to" (ending)

```smrti
// Count from 1 to 10
1-tah 10-paryantam {
    "Counting..." vada;
}

// With an iterator index
i: 0-tah 5-paryantam {
    i vada; // Prints 0, 1, 2, 3, 4
}
```

### Flow Control
- **`viram`**: Break out of a loop.
- **`anuvart`**: Continue to next iteration.

---

## 5. Functions (`sutra` & `karma`)

Functions are defined using `sutra`.

```smrti
// Function definition
sutra add(a: Ank, b: Ank) -> Ank {
    man result: Ank = a + b;
    result pratyaya; // Return (pratyaya)
}

// Main function
sutra Mukhyam() {
    man sum: Ank = add(10, 20);
    sum vada;
}
```

- **`pratyaya`**: Returns a value.

---

## 6. Arrays (`khanda`)

Fixed-size stack arrays.

```smrti
// Declare array of 5 Integers
man numbers: khanda[Ank:5] = [10, 20, 30, 40, 50];

// Access elements
numbers[0] vada; // Prints 10

// Assignment
numbers[1] = 99;
```

---

## 7. Structs (`sanrachana`)

Define custom data structures.

```smrti
sanrachana Point {
    x: Ank,
    y: Ank
}

sutra Mukhyam() {
    // Initialize
    man p: Point = Point { x: 10, y: 20 };
    
    // Access fields
    p.x vada;
}
```

---

## 8. Advanced Features

### Concurrency (`saha`)
Run code blocks concurrently (lightweight threading). "Saha" means "Together".

```smrti
sutra Mukhyam() {
    saha:
        task1();
        task2();
    iti; // End block
}
```

### Error Handling (`dosha`)
Basic mechanism to signal errors.

```smrti
sutra check_value(x: Ank) {
    yadi x < 0 {
        dosha; // Signal error
    }
}
```

### Pattern Matching (`vicharaya`)
*Coming Soon* - Structure to match different values or types.

---

## 9. Heap Memory (Low Level)

For manual memory management, similar to C's `malloc`.

```smrti
// Allocate 100 ints on heap
man arr: Reference<Ank> = avyuha_navam(100);

// Manual read/write
byte_write(arr, 0, 255);
```

---

## 10. Cheat Sheet: Keywords

| Keyword | Meaning |
| :--- | :--- |
| `sutra` | Function / Def |
| `man` | Variable |
| `vada` | Print |
| `yadi` | If |
| `anyatha` | Else |
| `yavat` | While |
| `paryantam`| Until / For |
| `viram` | Break |
| `pratyaya`| Return |
| `sanrachana` | Struct |
| `iti` | End block (optional in brace syntax) |

Happy Coding in **Smrti**! 🙏
