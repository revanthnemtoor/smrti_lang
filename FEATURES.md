# Smrti Language - Planned Features

This document outlines the roadmap for extending the Smrti language, focusing on Panini-style grammar, high-level abstractions, and standard library features.

## 1. Control Flow & Grammar

### Range Loops (Vibhakti-based)
Utilize Sanskrit case endings to define ranges naturally.
*   **Syntax:** `variable: start-tah end-paryantam { ... }`
*   **Meaning:** Iterate `variable` from `start` (Ablative: "from") up to `end` (Paryantam: "limit/until").
*   **Example:**
    ```smrti
    i: 0-tah 10-paryantam {
        i vada;
    }
    // Prints 0, 1, ... 9
    ```
*   **Status:** In Progress (Session Goal).

### Error Handling (Yadi Dosha)
Panini-style error checking without complex try/catch blocks.
*   **Syntax:**
    ```smrti
    man result = file_open("data.txt");
    yadi dosha {
        "Error opening file" vada;
        viram; // or return
    }
    ```
*   **Implementation:** Using a global thread-local error register or status flag set by syscall wrappers.

### "Using" / Instrumental Case
Resource management or method chaining using the Instrumental case (`-ena`/`-en`).
*   **Syntax:** `resource-ena action`
*   **Example:**
    ```smrti
    file-ena "Hello"-likha; // Write "Hello" using file
    ```

## 2. Standard Library & Types

### String Manipulation (Sutra)
Extending the immutable string literal to a dynamic string type.
*   **Concatenation:** `str1 + str2` (Allocates new string)
*   **Length:** `str.length()` or `len(str)`
*   **Indexing:** `str[i]` (Returns `Akshar`/Char)

### Dynamic Arrays (Pravaha)
Resizable arrays (Vectors) backed by a heap allocator.
*   **Syntax:** `Pravaha[Type]`
*   **Methods:** `push(val)`, `pop()`, `len()`
*   **Allocator:** Requires implementing `malloc`/`free` or a bump allocator with reset capabilities.

### File I/O Wrapper
Safe wrapper around raw syscalls.
*   **Struct:** `Sanrachana File { fd: Ank }`
*   **Methods:** `open`, `read`, `write`, `close`.

## 3. Advanced Features

### Namespaces / Modules
Organizing code beyond simple file imports.
*   **Syntax:** `Khanda Math { ... }` (Module Math)
*   **Access:** `Math.sin(x)`

### Generic Functions
Allowing functions to operate on multiple types (e.g., `min`, `max`, `print`).
*   **Syntax:** `sutra min<T>(a: T, b: T) -> T`

### Generational Garbage Collection
Moving beyond manual memory management or bump allocation to a safe, automatic GC, likely using a mark-and-sweep approach compatible with the `heap_ptr`.
