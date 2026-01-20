# Sanskrit Programming Language: Project Status

## ✅ Completed (Sanskrit v2)

### Core Syntax
- [x] Variable Declarations: `अस्तु` (let) and `भवतु` (var).
- [x] Block Scoping: `आरम्भ` (Begin) and `समाप्त` (End).
- [x] Control Flow: `यदि` (if), `तर्हि` (then), `अन्यथा` (else), `यावत्` (while).
- [x] Punctuator: `।` (Purnaviram) as statement terminator.

### Functions
- [x] Sanskrit Keyword: `कर्म` (Karma).
- [x] Multiple arguments and return types.
- [x] **Recursion**: Fully supported (verified with Factorial).
- [x] **Return Statement**: `फलम्` (Phalam).
- [x] Calling Convention: System V AMD64 ABI (x86_64).

### Data Structures
- [x] **Structs**: `संरचना` (Sanrachana).
- [x] Field layout on stack.
- [x] Member Access: `.` (Dot notation).
- [x] Constructor-like initialization.

### Modern Features
- [x] **Ownership Checker**: 
  - `अंक` (Int) is **Copy**.
  - `सूत्र` (String) is **Move**.
  - `संरचना` (Struct) is **Move**.
- [x] **Pattern Matching**: `विचारय` (Vicharay) with literals and `_` wildcard.

### Math
- [x] Full Arithmetic: `+`, `-`, `*`, `/` (Signed i64).
- [x] Comparisons: `>`, `<`, `=` (Equals).

---

## 🛠️ To Be Done (Roadmap)

### Priority 1: Language completeness
- [x] **Enums / Variant Types**: Defined with `प्रकार` (Prakar).
- [x] **Arrays / Slices**: `खंड` (Khanda) for contiguous memory.
- [x] **Input/Output**: Add `पठ` (read) and file IO intrinsics.

### Priority 2: Developer Experience
- [x] **Type Inference**: Remove the need for explicit `: अंक` everywhere.
- [ ] **Error Messages**: More descriptive Sanskrit error messages.

### Priority 3: The Ultimate Goal
- [x] **Modules**: Support importing from other `.skt` files.

- [ ] **Self-Hosting**: Re-writing the compiler in Sanskrit itself!
- [ ] **Optimizing Codegen**: Better register allocation.

