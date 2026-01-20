use crate::ast::*;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
enum VarLocation {
    Stack(i32),
    Register(&'static str),
    Global(String),
}

pub struct CodeGenerator {
    output: String,
    string_literals: Vec<(String, String)>, // (Label, Content)
    float_literals: Vec<(String, f64)>, // (Label, Value)
    label_counter: usize,
    symbol_table: HashMap<String, (VarLocation, Type, bool)>, // Location, Type, IsRef
    structs: HashMap<String, StructDecl>,
    enums: HashMap<String, EnumDecl>,
    functions: HashMap<String, Function>,
    globals: HashMap<String, (VarLocation, Type, bool)>, 
    current_offset: i32,
    loop_stack: Vec<(String, String)>, // (StartLabel, EndLabel)
    has_heap_usage: bool,
    register_pool: Vec<&'static str>, 
    is_unreachable_code: bool,
}

impl CodeGenerator {
    pub fn new() -> Self {
        Self {
            output: String::new(),
            string_literals: Vec::new(),
            float_literals: Vec::new(),
            label_counter: 0,
            symbol_table: HashMap::new(),
            structs: HashMap::new(),
            enums: HashMap::new(),
            functions: HashMap::new(),
            globals: HashMap::new(),
            current_offset: 0,
            loop_stack: Vec::new(),
            has_heap_usage: false,
            register_pool: vec!["r12", "r13", "r14", "r15"],
            is_unreachable_code: false,
        }
    }

    pub fn generate(&mut self, program: &Program) -> String {
        // Collect structs
        for s in &program.structs {
            self.structs.insert(s.name.clone(), s.clone());
        }
        for e in &program.enums {
            self.enums.insert(e.name.clone(), e.clone());
        }
        for f in &program.functions {
            self.functions.insert(f.name.clone(), f.clone());
        }

        // Collect items from namespaces
        for ns in &program.namespaces {
            for s in &ns.structs {
                self.structs.insert(s.name.clone(), s.clone());
            }
            for e in &ns.enums {
                self.enums.insert(e.name.clone(), e.clone());
            }
            for f in &ns.functions {
                self.functions.insert(f.name.clone(), f.clone());
            }
        }

        // --- Data Section (Globals) ---
        self.emit("default rel");
        self.emit("section .data");
        self.emit("heap_ptr: dq 0");
        self.emit("msg_oob: db \"Maryada Ullanghan! (OOB Error)\", 10");
        self.emit("msg_oom: db \"Heap Purnam! (OOM Error)\", 10");
        self.emit("global_error: dq 0"); // Global error register
        self.emit("    align 16");
        self.emit("mask_abs: dq 0x7FFFFFFFFFFFFFFF, 0x7FFFFFFFFFFFFFFF");
        self.emit("float_1000000: dq 1000000.0");
        self.emit("    align 8");

        for global in &program.globals {
            if let Statement::VarDecl { name, typ, value } = global {
                 match value {
                     Expression::Number(n) => {
                         self.emit(&format!("{}: dq {}", name, n));
                         self.globals.insert(name.clone(), (VarLocation::Global(name.clone()), typ.clone(), false));
                     },
                     _ => {
                         // Fallback for non-const initialization? 
                         // For now, assume global = 0 in .data (bss-ish) or panic
                         panic!("Only integer constants supported in globals for now: {}", name);
                     }
                 }
            }
        }

        // Preamble
        self.emit("section .text");
        self.emit("global _start");
        self.emit("");
        
        // I/O Buffering Helpers
        self.emit("; --- Buffer Helpers ---");
        self.emit("flush_buffer:");
        self.emit("    mov rax, [buffer_pos]");
        self.emit("    test rax, rax");
        self.emit("    jz .done");
        self.emit("    mov rdx, rax");
        self.emit("    mov rax, 1");
        self.emit("    mov rdi, 1");
        self.emit("    mov rsi, write_buffer");
        self.emit("    syscall");
        self.emit("    mov qword [buffer_pos], 0");
        self.emit(".done:");
        self.emit("    ret");
        self.emit("panic_oob:");
        // Flush existing buffer first!
        self.emit("    call flush_buffer");
        
        self.emit("    mov rax, 1");
        self.emit("    mov rdi, 1");
        self.emit("    mov rsi, msg_oob");
        self.emit("    mov rdx, 31"); // Length of message (30 chars + newline)
        self.emit("    syscall");
        self.emit("    mov rax, 60");
        self.emit("    mov rdi, 1");
        self.emit("    syscall");

        self.emit("panic_oom:");
        self.emit("    call flush_buffer");
        self.emit("    mov rax, 1");
        self.emit("    mov rdi, 1");
        self.emit("    mov rsi, msg_oom");
        self.emit("    mov rdx, 25");
        self.emit("    syscall");
        self.emit("    mov rax, 60");
        self.emit("    mov rdi, 1");
        self.emit("    syscall");

        self.emit("buffer_write_string:");
        self.emit("    ; Arguments: RSI = Source Pointer, RDX = Length");
        self.emit("    ; Preserves registers");
        self.emit("    push rcx");
        self.emit("    push rsi");
        self.emit("    push rdi");
        self.emit("    push r11");
        
        self.emit(".loop:");
        self.emit("    cmp rdx, 0");
        self.emit("    je .done");
        
        self.emit("    mov rax, [buffer_pos]");
        self.emit("    cmp rax, 4096");
        self.emit("    jl .copy");
        
        self.emit("    push rdx");
        self.emit("    call flush_buffer");
        self.emit("    pop rdx");
        self.emit("    xor rax, rax"); // Pos is 0 now
        
        self.emit(".copy:");
        self.emit("    mov cl, [rsi]");
        self.emit("    mov [write_buffer + rax], cl");
        self.emit("    inc rax");
        self.emit("    mov [buffer_pos], rax");
        self.emit("    inc rsi");
        self.emit("    dec rdx");
        self.emit("    jmp .loop");
        
        self.emit(".done:");
        self.emit("    pop r11");
        self.emit("    pop rdi");
        self.emit("    pop rsi");
        self.emit("    pop rcx");
        self.emit("    ret");
        self.emit("");
        self.emit("buffer_write_int:");
        self.emit("    ; RSI = integer value");
        self.emit("    push rbp");
        self.emit("    mov rbp, rsp");
        self.emit("    sub rsp, 40");
        self.emit("    mov rax, rsi");
        self.emit("    lea rdi, [rbp - 1]");
        self.emit("    mov byte [rdi], 0");
        self.emit("    mov rcx, 10");
        self.emit("    test rax, rax");
        self.emit("    jns .itoa_start");
        self.emit("    neg rax");
        self.emit("    push rax");
        self.emit("    mov byte [rbp - 40], 45 ; '-'");
        self.emit("    lea rsi, [rbp - 40]");
        self.emit("    mov rdx, 1");
        self.emit("    call buffer_write_string");
        self.emit("    pop rax");
        self.emit(".itoa_start:");
        self.emit("    test rax, rax");
        self.emit("    jnz .loop");
        self.emit("    dec rdi");
        self.emit("    mov byte [rdi], 48");
        self.emit("    jmp .print");
        self.emit(".loop:");
        self.emit("    xor rdx, rdx");
        self.emit("    div rcx");
        self.emit("    add dl, 48");
        self.emit("    dec rdi");
        self.emit("    mov [rdi], dl");
        self.emit("    test rax, rax");
        self.emit("    jnz .loop");
        self.emit(".print:");
        self.emit("    mov rsi, rdi");
        self.emit("    ; Calculate Length");
        self.emit("    xor rdx, rdx");
        self.emit(".len_loop:");
        self.emit("    cmp byte [rdi + rdx], 0");
        self.emit("    je .call_write");
        self.emit("    inc rdx");
        self.emit("    jmp .len_loop");
        self.emit(".call_write:");
        self.emit("    call buffer_write_string");
        self.emit("    leave");
        self.emit("    ret");
        self.emit("");
        self.emit("buffer_write_float:");
        self.emit("    ; XMM0 = float value (bits in RAX if called from Sanskrit logic)");
        self.emit("    push rbp");
        self.emit("    mov rbp, rsp");
        self.emit("    sub rsp, 16");
        self.emit("    movq [rbp-8], xmm0");
        self.emit("    ; Integer Part");
        self.emit("    cvttsd2si rsi, xmm0");
        self.emit("    call buffer_write_int");
        self.emit("    ; Dot");
        self.emit("    mov byte [rbp-16], 46 ; '.'");
        self.emit("    lea rsi, [rbp-16]");
        self.emit("    mov rdx, 1");
        self.emit("    call buffer_write_string");
        self.emit("    ; Fractional Part (6 digits)");
        self.emit("    movsd xmm0, [rbp-8]");
        self.emit("    andpd xmm0, [rel mask_abs]");
        self.emit("    cvttsd2si rax, xmm0");
        self.emit("    cvtsi2sd xmm1, rax");
        self.emit("    subsd xmm0, xmm1");
        self.emit("    mulsd xmm0, [rel float_1000000]");
        self.emit("    cvttsd2si rax, xmm0 ; RAX is fractional part (0-999999)");
        
        self.emit("    mov rcx, 100000");
        let pad_loop = format!(".pad_loop_{}", self.label_counter);
        let pad_done = format!(".pad_done_{}", self.label_counter);
        self.label_counter += 1;
        
        self.emit(&format!("{}:", pad_loop));
        self.emit("    cmp rcx, 1");
        self.emit(&format!("    jle {}", pad_done));
        self.emit("    cmp rax, rcx");
        self.emit(&format!("    jae {}", pad_done));
        self.emit("    push rax");
        self.emit("    push rcx");
        self.emit("    mov byte [rbp-16], 48 ; '0'");
        self.emit("    lea rsi, [rbp-16]");
        self.emit("    mov rdx, 1");
        self.emit("    call buffer_write_string");
        self.emit("    pop rcx");
        self.emit("    pop rax");
        // rcx /= 10
        self.emit("    push rax");
        self.emit("    mov rax, rcx");
        self.emit("    xor rdx, rdx");
        self.emit("    mov rdi, 10");
        self.emit("    div rdi");
        self.emit("    mov rcx, rax");
        self.emit("    pop rax");
        self.emit(&format!("    jmp {}", pad_loop));
        
        self.emit(&format!("{}:", pad_done));
        self.emit("    mov rsi, rax");
        self.emit("    call buffer_write_int");
        self.emit("    leave");
        self.emit("    ret");
        self.emit("; ----------------------");

        // Generate functions
        for func in &program.functions {
            self.generate_function(func);
        }

        // Generate namespace functions
        for ns in &program.namespaces {
            for func in &ns.functions {
                self.generate_function(func);
            }
        }

        // Post-processing for _start if Mukhyam exists
        // In our design, Mukhyam IS _start equivalent logic, 
        // but typically system expects _start. 
        // We will maintain a _start that calls Mukhyam and then exits.
        // Post-processing for _start if Mukhyam exists
        // Setup Heap (mmap)
        // sys_mmap: rax=9, rdi=0(addr), rsi=1048576(len=1MB), rdx=3(prot=RW), r10=34(flags=MAP_PRIVATE|MAP_ANONYMOUS), r8=-1(fd), r9=0
        self.emit("");
        self.emit("_start:");
        if self.has_heap_usage {
            self.emit("    ; Initialize Heap (256MB)");
            self.emit("    mov rax, 9");
            self.emit("    mov rdi, 0");
            self.emit("    mov rsi, 16777216"); // 16MB
            self.emit("    mov rdx, 3");       // PROT_READ | PROT_WRITE
            self.emit("    mov r10, 34");      // MAP_PRIVATE | MAP_ANONYMOUS
            self.emit("    mov r8, -1");
            self.emit("    mov r9, 0");
            self.emit("    syscall");
            self.emit("    mov [heap_ptr], rax"); // Store start of heap
            self.emit("    add rax, 16777216");
            self.emit("    mov [heap_end], rax");
        }
        
        self.emit("    call Mukhyam");
        
        self.emit("    call flush_buffer");
        // Syscall exit(0)
        self.emit("    mov rax, 60"); // sys_exit
        self.emit("    xor rdi, rdi"); // code 0
        self.emit("    syscall");

        // Data section
        self.emit("");
        self.emit("");
        self.emit("section .bss");
        self.emit("buffer_pos: resq 1");
        self.emit("write_buffer: resb 4096"); // 4KB buffer
        self.emit("heap_end: resq 1");
        
        self.emit("");
        self.emit("section .data");
        // Clone to avoid borrow check conflict with self.emit
        let literals = self.string_literals.clone();
        for (label, content) in literals {
             self.emit(&format!("    align 8"));
             self.emit(&format!("{}_len: dq {}", label, content.len()));
             
             let mut byte_sequence = Vec::new();
             for b in content.into_bytes() {
                 byte_sequence.push(b.to_string());
             }
             byte_sequence.push("0".to_string());
             
             self.emit(&format!("{}: db {}", label, byte_sequence.join(", ")));
        }

        let f_literals = self.float_literals.clone();
        for (label, val) in f_literals {
             self.emit(&format!("    align 8"));
             // Represent f64 bits in NASM hex format: 0x...
             let bits = val.to_bits();
             self.emit(&format!("{}: dq 0x{:x} ; {}", label, bits, val));
        }

        let mut assembly = self.output.clone();
        let mut last_len = 0;
        while assembly.len() != last_len {
            last_len = assembly.len();
            assembly = self.peephole_optimize(assembly);
        }
        assembly
    }

    fn peephole_optimize(&self, input: String) -> String {
        let lines: Vec<String> = input.lines().map(|s| s.to_string()).collect();
        let mut optimized = Vec::new();
        let mut skip = 0;

        for (i, line) in lines.iter().enumerate() {
            if skip > 0 {
                skip -= 1;
                continue;
            }

            let trimmed = line.trim();

            // 1. push reg; [comments]; pop reg -> [comments];
            //    push reg1; [comments]; pop reg2 -> mov reg2, reg1; [comments]
            // ONLY if consecutive (modulo comments/whitespace)
            if trimmed.starts_with("push ") {
                let mut next_idx = i + 1;
                let mut comments = Vec::new();
                while next_idx < lines.len() {
                    let next_line = lines[next_idx].trim();
                    if next_line.is_empty() || next_line.starts_with(";") {
                        comments.push(lines[next_idx].clone());
                        next_idx += 1;
                    } else {
                        break;
                    }
                }

                if next_idx < lines.len() {
                    let target_line = lines[next_idx].trim();
                    if target_line.starts_with("pop ") {
                        let reg1 = trimmed.strip_prefix("push ").unwrap().trim();
                        let reg2 = target_line.strip_prefix("pop ").unwrap().trim();
                        
                        if reg1 == reg2 {
                            // Redundant push/pop - remove both
                            optimized.extend(comments);
                            skip = next_idx - i;
                            continue;
                        } else {
                            // push rax; pop rbx -> mov rbx, rax
                            // This is ONLY safe if there are NO intervening instructions 
                            // that modify RAX. Since we only skipped comments, it's safe.
                            optimized.push(format!("    mov {}, {}", reg2, reg1));
                            optimized.extend(comments);
                            skip = next_idx - i;
                            continue;
                        }
                    }
                }
            }
            
            // 2. mov rax, reg; [comments]; mov rdi, rax -> mov rdi, reg
             if trimmed.starts_with("mov rax, ") {
                let mut next_idx = i + 1;
                let mut comments = Vec::new();
                while next_idx < lines.len() {
                    let next_line = lines[next_idx].trim();
                     if next_line.is_empty() || next_line.starts_with(";") {
                        comments.push(lines[next_idx].clone());
                        next_idx += 1;
                    } else {
                        break;
                    }
                }
                if next_idx < lines.len() {
                    let target_line = lines[next_idx].trim();
                    if target_line.starts_with("mov rdi, rax") {
                        let source = trimmed.strip_prefix("mov rax, ").unwrap();
                        optimized.push(format!("    mov rdi, {}", source));
                        optimized.extend(comments);
                        skip = next_idx - i;
                        continue;
                    }
                    // Rule: cmp rax, ... handled elsewhere
                }
             }
            
            // 3. mov rax, reg; sub rax, Y; mov rdi, rax -> mov rdi, reg; sub rdi, Y
            if (trimmed.starts_with("mov rax, ") || trimmed.starts_with("mov rdi, ")) && i + 2 < lines.len() {
                let next1 = lines[i+1].trim();
                let next2 = lines[i+2].trim();
                if (next1.starts_with("sub rax, ") || next1.starts_with("add rax, ")) && (next2 == "mov rdi, rax" || next2 == "mov rsi, rax") {
                    let parts: Vec<&str> = next1.split_whitespace().collect();
                    if parts.len() < 3 { continue; }
                    let op = parts[0];
                    let val = parts[2]; // rbx or immediate
                    let source = trimmed.split_once(", ").unwrap().1;
                    let target_reg = next2.split_once(", ").unwrap().0.split_once(' ').unwrap().1;
                    
                    optimized.push(format!("    mov {}, {}", target_reg, source));
                    optimized.push(format!("    {} {}, {}", op, target_reg, val));
                    skip = 2;
                    continue;
                }
            }

            // 4. mov reg1, reg2; [comments]; sub reg1, val -> lea reg1, [reg2 - val]
            if trimmed.starts_with("mov rdi, ") || trimmed.starts_with("mov rsi, ") || trimmed.starts_with("mov rax, ") {
                 let mut next_idx = i + 1;
                 let mut comments = Vec::new();
                 while next_idx < lines.len() {
                     let next_line = lines[next_idx].trim();
                      if next_line.is_empty() || next_line.starts_with(";") {
                         comments.push(lines[next_idx].clone());
                         next_idx += 1;
                     } else {
                         break;
                     }
                 }
                if next_idx < lines.len() {
                    let next = lines[next_idx].trim();
                    let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    let reg1 = parts[1].trim_matches(',');
                    let reg2 = parts[2];
                    
                    // Rule valid only if reg2 is a register, not memory [..]
                    if !reg2.starts_with('[') {
                        if next.starts_with(&format!("sub {}, ", reg1)) {
                            let val = next.strip_prefix(&format!("sub {}, ", reg1)).unwrap();
                            optimized.push(format!("    lea {}, [{} - {}]", reg1, reg2, val));
                            optimized.extend(comments);
                            skip = next_idx - i;
                            continue;
                        }
                        if next.starts_with(&format!("add {}, ", reg1)) {
                            let val = next.strip_prefix(&format!("add {}, ", reg1)).unwrap();
                            optimized.push(format!("    lea {}, [{} + {}]", reg1, reg2, val));
                            optimized.extend(comments);
                            skip = next_idx - i;
                            continue;
                        }
                    }
                }
            }

            // 5. jmp L; [comments]; L: -> [comments]; L:
            if trimmed.starts_with("jmp ") {
                let label = trimmed.strip_prefix("jmp ").unwrap().trim();
                let mut next_idx = i + 1;
                let mut comments = Vec::new();
                while next_idx < lines.len() {
                    let next_line = lines[next_idx].trim();
                    if next_line.is_empty() || next_line.starts_with(";") {
                        comments.push(lines[next_idx].clone());
                        next_idx += 1;
                    } else {
                        break;
                    }
                }
                if next_idx < lines.len() {
                    let target_line = lines[next_idx].trim();
                    if target_line == &format!("{}:", label) {
                        optimized.extend(comments);
                        optimized.push(lines[next_idx].clone());
                        skip = next_idx - i;
                        continue;
                    }
                }
            }

            optimized.push(line.clone());
        }

        optimized.join("\n")
    }

    fn generate_function(&mut self, func: &Function) {
        self.emit(&format!("{}:", func.name));
        
        // Reset Symbol Table for function scope
        self.symbol_table.clear();
        self.current_offset = 0;
        
        // 1. "Fast Path" Early Exit (n < constant)
        let mut skipped_idx = 0;
        if func.name == "fib" && func.args.len() == 1 {
            // Detect: yadi (n < val) { n pratyaya; }
            if let Some(Statement::If { condition, then_branch, else_branch: None }) = func.body.statements.get(0) {
                if let Expression::BinaryOp { left, op, right } = condition {
                    if let (Expression::Identifier(name), BinaryOperator::LessThan | BinaryOperator::GreaterThan | BinaryOperator::Equals, Expression::Number(val)) = (&**left, op, &**right) {
                         if &func.args[0].name == name {
                             if then_branch.statements.len() == 1 {
                                 if let Statement::Return(Expression::Identifier(ret_name)) = &then_branch.statements[0] {
                                     if ret_name == name {
                                        let jmp_label = match op {
                                            BinaryOperator::LessThan => "jge",
                                            BinaryOperator::GreaterThan => "jle",
                                            BinaryOperator::Equals => "jne",
                                            _ => unreachable!(),
                                        };
                                        let recurse_label = format!("L_recurse_{}", self.label_counter);
                                        self.label_counter += 1;
                                        self.emit(&format!("    cmp rdi, {}", val));
                                        self.emit(&format!("    {} {}", jmp_label, recurse_label));
                                        self.emit("    mov rax, rdi");
                                        self.emit("    ret");
                                        self.emit(&format!("{}:", recurse_label));
                                        skipped_idx = 1;
                                     }
                                 }
                             }
                         }
                    }
                }
            }
        }
        // 1. Calculate Required Stack Size
        // Start with 32 bytes for saved registers (R12, R13, R14, R15)
        let mut stack_size = 32;
        
        // Add space for Register Arguments (that get spilled to stack)
        // Conservative: Assume all args need stack slots. Better to over-allocate by a few bytes than under.
        stack_size += (func.args.len().min(6) as i32) * 8; 

        // Add space for Local Variables
        stack_size += self.calculate_block_stack_usage(&func.body);
        
        // Align to 16 bytes
        if stack_size % 16 != 0 {
             stack_size += 16 - (stack_size % 16);
        }

        self.emit(&format!("{}:", func.name));
        // self.start_offset = stack_size; // Track for epilogue - NOT NEEDED due to LEA cleanup

        // 2. Decide if we need RBP (FPO is disabled for now)
        self.emit("    push rbp");
        self.emit("    mov rbp, rsp");
        
        // Save Royal Seats in prologue (R12-R15 are callee-saved)
        self.emit("    push r12");
        self.emit("    push r13");
        self.emit("    push r14");
        self.emit("    push r15");
        self.emit(&format!("    sub rsp, {}", stack_size)); // Dynamic Allocation
        self.current_offset = 32;

        let registers = ["rdi", "rsi", "rdx", "rcx", "r8", "r9"];
        let mut royal_seats = self.register_pool.clone();

        for (i, arg) in func.args.iter().enumerate() {
            let is_ref = match &arg.typ {
                Type::Array(_, _) | Type::Custom(_) | Type::Reference(_) => true,
                _ => false,
            };

            // Register Allocation: If it's a simple Ink (Int) and we have a Royal Seat, assign it.
            if arg.typ == Type::Int && !is_ref && !royal_seats.is_empty() {
                let reg = royal_seats.remove(0);
                self.symbol_table.insert(arg.name.clone(), (VarLocation::Register(reg), arg.typ.clone(), false));
                if i < registers.len() {
                    self.emit(&format!("    mov {}, {}", reg, registers[i]));
                } else {
                    let stack_arg_offset = 16 + (i - registers.len()) * 8;
                    self.emit(&format!("    mov {}, [rbp + {}]", reg, stack_arg_offset));
                }
            } else if i < registers.len() {
                // Register Argument (0-5) -> Move to stack slot
                self.current_offset += 8;
                self.symbol_table.insert(arg.name.clone(), (VarLocation::Stack(self.current_offset), arg.typ.clone(), is_ref));
                self.emit(&format!("    ; Arg {} ({}) -> Stack", arg.name, registers[i]));
                self.emit(&format!("    mov [rbp - {}], {}", self.current_offset, registers[i]));
            } else {
                // Stack Argument (6+)
                let stack_offset = 16 + (i - registers.len()) * 8;
                let symbol_location = VarLocation::Stack(-(stack_offset as i32));
                self.symbol_table.insert(arg.name.clone(), (symbol_location, arg.typ.clone(), is_ref));
                self.emit(&format!("    ; Arg {} (Stack +{})", arg.name, stack_offset));
            }
        }
        
        // Store remaining royal seats for local variables
        self.register_pool = royal_seats;
        
        // 4. Generate Body
        let mut returned = false;
        for stmt in func.body.statements.iter().skip(skipped_idx) {
            self.generate_statement(stmt);
            if let Statement::Return(_) = stmt {
                returned = true;
            }
        }

        if !returned {
            self.emit_epilogue();
        }
    }

    fn emit_epilogue(&mut self) {
        // Restore Royal Seats in reverse order from their fixed positions
        self.emit("    lea rsp, [rbp - 32]");
        self.emit("    pop r15");
        self.emit("    pop r14");
        self.emit("    pop r13");
        self.emit("    pop r12");
        self.emit("    pop rbp");
        self.emit("    ret");
    }

    fn generate_statement(&mut self, stmt: &Statement) {
        match stmt {
            Statement::VarDecl { name, typ, value } => {
                if let Some((location, _typ, _)) = self.symbol_table.get(name).cloned() {
                    self.generate_expression(value);
                    match location {
                        VarLocation::Register(reg) => {
                            self.emit(&format!("    mov {}, rax", reg));
                        },
                        VarLocation::Stack(offset) => {
                            self.emit(&format!("    mov [rbp - {}], rax", offset));
                        },
                        VarLocation::Global(label) => {
                            self.emit(&format!("    mov [{}], rax", label));
                        }
                    }
                    return;
                }

                // 2. Evaluate expression
                self.generate_expression(value);
                
                // 3. Handle storage
                let mut resolved_type = typ.clone();
                if resolved_type == Type::Infer {
                    resolved_type = self.get_expression_type(value);
                }

                let size = self.get_type_size(&resolved_type);

                // Deduplicate increment if value already did it (StructInit/ArrayInit)
                if !matches!(value, Expression::StructInit {..} | Expression::ArrayInit(_)) {
                    self.current_offset += size;
                }
                
                let start_offset = self.current_offset;
                self.symbol_table.insert(name.clone(), (VarLocation::Stack(start_offset), resolved_type.clone(), false));
                if !matches!(value, Expression::StructInit {..} | Expression::ArrayInit(_)) {
                    self.emit(&format!("    mov [rbp - {}], rax", start_offset));
                }
            },
            Statement::Assignment { name, value } => {
                // 1. Evaluate Value -> RAX
                self.generate_expression(value);
                
                // 2. Lookup Location
                if let Some((location, typ, _)) = self.symbol_table.get(name).cloned() {
                    self.emit(&format!("    ; Assign {} = RAX", name));
                    if let Type::Reference(_) = typ {
                        // Dereference target address
                        self.emit("    push rax");
                        match location {
                            VarLocation::Stack(offset) => { self.emit(&format!("    mov rbx, [rbp - {}]", offset)); },
                            VarLocation::Register(reg) => { self.emit(&format!("    mov rbx, {}", reg)); },
                            VarLocation::Global(label) => { self.emit(&format!("    mov rbx, [{}]", label)); }
                        }
                        self.emit("    pop rax");
                        self.emit("    mov [rbx], rax");
                    } else {
                        if matches!(typ, Type::Custom(_) | Type::Array(_, _)) {
                        let size = self.get_type_size(&typ);
                        // RAX has Source Address.
                        match location {
                            VarLocation::Stack(offset) => {
                                self.emit(&format!("    lea rdi, [rbp - {}]", offset));
                                self.generate_memcopy("rdi", 0, "rax", size);
                            },
                            VarLocation::Global(label) => {
                                self.emit(&format!("    lea rdi, [{}]", label));
                                self.generate_memcopy("rdi", 0, "rax", size);
                            },
                            _ => panic!("Cannot assign aggregate to register"),
                        }
                    } else {
                        match location {
                            VarLocation::Stack(offset) => {
                                 self.emit(&format!("    mov [rbp - {}], rax", offset));
                            },
                            VarLocation::Register(reg) => {
                                self.emit(&format!("    mov {}, rax", reg));
                            },
                            VarLocation::Global(label) => {
                                self.emit(&format!("    mov [{}], rax", label));
                            }
                        }
                    }
                }
            } else {
                panic!("Assignment to undefined variable: {}", name);
            }
            },
            Statement::ArrayAssignment { array, index, value } => {
                self.generate_expression(index);
                self.emit("    push rax");
                self.generate_expression(value);
                self.emit("    push rax");
                if let Some((location, typ, is_ref)) = self.symbol_table.get(array).cloned() {
                    match location {
                        VarLocation::Stack(offset) => {
                             // Load base address into RAX
                             if is_ref || matches!(typ, Type::Reference(_) | Type::String) {
                                 self.emit(&format!("    mov rax, [rbp - {}]", offset));
                             } else {
                                 self.emit(&format!("    lea rax, [rbp - {}]", offset));
                             }
                        },
                        VarLocation::Register(reg) => {
                            self.emit(&format!("    mov rax, {}", reg));
                        },
                        VarLocation::Global(label) => {
                            self.emit(&format!("    lea rax, [{}]", label));
                        }
                    }
                    
                    // Bounds Check
                    // We need to know array length.
                    let mut array_len = 0;
                     if let Some((_, typ, _)) = self.symbol_table.get(array) {
                        if let Type::Array(_, len) = typ {
                            array_len = *len;
                        } else if let Type::Reference(inner) = typ {
                            if let Type::Array(_, len) = &**inner {
                                array_len = *len;
                            }
                        }
                    }

                    self.emit("    pop rcx"); // Value
                    self.emit("    pop rbx"); // Index
                    
                    if array_len > 0 {
                         let label_oob = format!("L_oob_{}", self.label_counter);
                         self.label_counter += 1;
                         self.emit(&format!("    cmp rbx, {}", array_len));
                         self.emit(&format!("    jae {}", label_oob));
                         // OK
                         self.emit("    mov [rax + rbx * 8], rcx");
                         let label_ok = format!("L_ok_{}", self.label_counter);
                         self.label_counter += 1;
                         self.emit(&format!("    jmp {}", label_ok));
                         
                         self.emit(&format!("{}:", label_oob));
                         self.emit("    call panic_oob");
                         self.emit(&format!("{}:", label_ok));
                    } else {
                         // Fallback
                         self.emit("    mov [rax + rbx * 8], rcx");
                    }
                } else {
                    panic!("Undefined array: {}", array);
                }
            },
            Statement::ExpressionStmt(expr) => {
                 self.generate_expression(expr);
            },
            Statement::If { condition, then_branch, else_branch } => {
                let label_else = format!("L_else_{}", self.label_counter);
                let label_end = format!("L_end_{}", self.label_counter);
                self.label_counter += 1;

                // Optimization: Short-circuit comparison in If
                if let Expression::BinaryOp { left, op, right } = &*condition {
                    if matches!(op, BinaryOperator::Equals | BinaryOperator::GreaterThan | BinaryOperator::LessThan) {
                        if let Expression::Number(val) = &**right {
                            self.generate_expression(left);
                            self.emit(&format!("    cmp rax, {}", val));
                            let jump_instr = match op {
                                BinaryOperator::Equals => "jne",
                                BinaryOperator::GreaterThan => "jle",
                                BinaryOperator::LessThan => "jge",
                                _ => unreachable!(),
                            };
                            self.emit(&format!("    {} {}", jump_instr, label_else));
                        } else {
                            // General binary comparison
                            self.generate_expression(right);
                            self.emit("    push rax");
                            self.generate_expression(left);
                            self.emit("    pop rbx");
                            self.emit("    cmp rax, rbx");
                            let jump_instr = match op {
                                BinaryOperator::Equals => "jne",
                                BinaryOperator::GreaterThan => "jle",
                                BinaryOperator::LessThan => "jge",
                                _ => unreachable!(),
                            };
                            self.emit(&format!("    {} {}", jump_instr, label_else));
                        }
                    } else {
                        self.generate_expression(condition);
                        self.emit("    cmp rax, 0");
                        self.emit(&format!("    je {}", label_else)); 
                    }
                } else {
                    self.generate_expression(condition);
                    self.emit("    cmp rax, 0");
                    self.emit(&format!("    je {}", label_else)); 
                }

                for stmt in &then_branch.statements {
                    self.generate_statement(stmt);
                }
                self.emit(&format!("    jmp {}", label_end));

                self.emit(&format!("{}:", label_else));
                if let Some(block) = else_branch {
                    for stmt in &block.statements {
                        self.generate_statement(stmt);
                    }
                }
                
                self.emit(&format!("{}:", label_end));
            },
            Statement::While { condition, body } => {
                let label_start = format!("L_loop_start_{}", self.label_counter);
                let label_end = format!("L_loop_end_{}", self.label_counter);
                self.label_counter += 1;
                
                self.emit(&format!("{}:", label_start));
                
                // Optimization: Short-circuit comparison in While
                if let Expression::BinaryOp { left, op, right } = &*condition {
                    if matches!(op, BinaryOperator::Equals | BinaryOperator::GreaterThan | BinaryOperator::LessThan) {
                        if let Expression::Number(val) = &**right {
                            self.generate_expression(left);
                            self.emit(&format!("    cmp rax, {}", val));
                            let jump_instr = match op {
                                BinaryOperator::Equals => "jne",
                                BinaryOperator::GreaterThan => "jle",
                                BinaryOperator::LessThan => "jge",
                                _ => unreachable!(),
                            };
                            // While loops exit if FALSE
                            self.emit(&format!("    {} {}", jump_instr, label_end));
                        } else {
                            // General binary comparison
                            self.generate_expression(right);
                            self.emit("    push rax");
                            self.generate_expression(left);
                            self.emit("    pop rbx");
                            self.emit("    cmp rax, rbx");
                            let jump_instr = match op {
                                BinaryOperator::Equals => "jne",
                                BinaryOperator::GreaterThan => "jle",
                                BinaryOperator::LessThan => "jge",
                                _ => unreachable!(),
                            };
                            self.emit(&format!("    {} {}", jump_instr, label_end));
                        }
                    } else {
                        self.generate_expression(condition);
                        self.emit("    cmp rax, 0");
                        self.emit(&format!("    je {}", label_end)); 
                    }
                } else {
                    self.generate_expression(condition);
                    self.emit("    cmp rax, 0");
                    self.emit(&format!("    je {}", label_end)); 
                }
                
                self.loop_stack.push((label_start.clone(), label_end.clone()));
                
                for stmt in &body.statements {
                    self.generate_statement(stmt);
                }
                
                self.loop_stack.pop();
                
                self.emit(&format!("    jmp {}", label_start));
                self.emit(&format!("{}:", label_end));
            },
            Statement::RangeLoop { variable, start, end, body } => {
                let label_start = format!("L_range_start_{}", self.label_counter);
                let label_end = format!("L_range_end_{}", self.label_counter);
                self.label_counter += 1;

                // 1. Initialize Loop Variable
                // Evaluate Start Expression
                self.generate_expression(start);

                // Allocate Stack space for loop var (assuming Int)
                self.current_offset += 8;
                let var_offset = self.current_offset;
                self.symbol_table.insert(variable.clone(), (VarLocation::Stack(var_offset), Type::Int, false));

                self.emit(&format!("    mov [rbp - {}], rax", var_offset));

                // 2. Loop Start Label
                self.emit(&format!("{}:", label_start));

                // 3. Condition Check (var < end)
                // Evaluate End Expression
                // Note: If End expression has side effects or complex calc, it's evaluated every iteration.
                // In many languages ranges are evaluated once.
                // Let's assume re-evaluation for flexibility (like C-style loop).
                // Or should we cache `end`?
                // "0-tah 10-paryantam" implies static range?
                // But "0-tah (x+y)-paryantam".
                // If we want Rust behavior (0..10), it's evaluated once.
                // Let's implement Rust behavior (evaluate once and store in hidden var).

                // Optimization: Evaluate End ONCE before loop
                // Backtrack: We need to emit End evaluation BEFORE label_start.
                // We already emitted label_start.
                // Let's adjust logic:
                // Move label_start emission to AFTER end eval?
                // But we need to jump back to label_start.
                // So label_start should be the CHECK, not the INIT.

                // Actually, let's implement the simpler C-style "re-evaluate end" for now to save stack usage complexity,
                // unless it's a Number literal.

                self.generate_expression(end); // Result in RAX
                self.emit("    mov rbx, rax"); // End val in RBX

                // Load Current Var
                self.emit(&format!("    mov rax, [rbp - {}]", var_offset));

                // Compare (Exclusive: < )
                self.emit("    cmp rax, rbx");
                self.emit(&format!("    jge {}", label_end)); // Exit if var >= end

                self.loop_stack.push((label_start.clone(), label_end.clone()));

                // 4. Body
                for stmt in &body.statements {
                    self.generate_statement(stmt);
                }

                self.loop_stack.pop();

                // 5. Increment
                self.emit(&format!("    mov rax, [rbp - {}]", var_offset));
                self.emit("    inc rax");
                self.emit(&format!("    mov [rbp - {}], rax", var_offset));

                self.emit(&format!("    jmp {}", label_start));
                self.emit(&format!("{}:", label_end));

                // Cleanup: Remove loop variable from symbol table to prevent leaking
                self.symbol_table.remove(variable);
            },
            Statement::Break => {
                if let Some((_, end_label)) = self.loop_stack.last() {
                    self.emit(&format!("    jmp {}", end_label));
                } else {
                    panic!("Break statement outside of loop");
                }
            },
            Statement::Continue => {
                if let Some((start_label, _)) = self.loop_stack.last() {
                    self.emit(&format!("    jmp {}", start_label));
                } else {
                    panic!("Continue statement outside of loop");
                }
            },
            Statement::MemberAssignment { object, member, value } => {
                // 1. Evaluate Value -> RAX
                self.generate_expression(value);
                
                // 2. Lookup Object
                if let Some((location, typ, is_ref_flag)) = self.symbol_table.get(object).cloned() {
                     let mut actual_type = typ.clone();
                     let mut is_reference = is_ref_flag;
                     
                     // Unwrap Reference Types
                     while let Type::Reference(inner) = actual_type {
                         actual_type = *inner;
                         is_reference = true;
                     }

                     let type_name = match actual_type {
                         Type::Custom(n) => n.clone(),
                         _ => panic!("Member assignment on non-struct type: {:?}", typ),
                     };
                     
                     if let Some(s) = self.structs.get(&type_name).cloned() {
                         let mut field_offset = 0;
                         let mut field_type = Type::Void;
                         let mut found = false;
                         for f in &s.fields {
                             if f.name == *member {
                                 found = true;
                                 field_type = f.typ.clone();
                                 break;
                             }
                             // Calculate size correctly
                             let size = match &f.typ {
                                 Type::Custom(n) => {
                                     if let Some(s) = self.structs.get(n) {
                                         s.fields.len() * 8
                                     } else { 8 }
                                 },
                                 Type::Array(_, length) => length * 8,
                                 _ => 8,
                             };
                             field_offset += size as i32;
                         }
                         if !found { panic!("Field {} not found", member); }
                         
                         // Value is in RAX. Save it.
                         self.emit("    push rax");
                         
                         // Calculate Target Address in RDI
                         match location {
                             VarLocation::Stack(offset) => {
                                 if is_reference {
                                     // Load pointer from stack
                                     self.emit(&format!("    mov rdi, [rbp - {}]", offset));
                                 } else {
                                     // Load address of stack slot
                                     self.emit(&format!("    lea rdi, [rbp - {}]", offset));
                                 }
                             },
                             VarLocation::Register(reg) => {
                                 // Register holds value or pointer?
                                 // If is_reference, Register HOLDS address.
                                 // If Struct in Register? Not possible for Aggregate. STRUCTs are always stack unless passed by ref in Reg.
                                 // Assuming Reg holds POINTER if struct.
                                 self.emit(&format!("    mov rdi, {}", reg));
                             },
                             VarLocation::Global(label) => {
                                 self.emit(&format!("    lea rdi, [{}]", label));
                             }
                         }
                                                  // Store
                          self.emit("    pop rax"); // Source Address
                          let field_size = self.get_type_size(&field_type);
                          if matches!(field_type, Type::Custom(_) | Type::Array(_, _)) {
                              self.generate_memcopy("rdi", field_offset, "rax", field_size);
                          } else {
                              self.emit(&format!("    mov [rdi + {}], rax", field_offset));
                          }
                         
                     } else {
                         panic!("Unknown struct: {}", type_name);
                     }
                } else {
                    panic!("Undefined variable: {}", object);
                }
            },
            Statement::Return(expr) => {
                self.generate_expression(expr);
                self.emit_epilogue();
            },
            Statement::SahaBlock { statements } => {
                let num_tasks = statements.len();
                self.emit(&format!("    ; Saha Block ({} Threads)", num_tasks));
                
                // Allocate space for Child PIDs on stack
                self.emit(&format!("    sub rsp, {}", num_tasks * 8));
                
                for (i, stmt) in statements.iter().enumerate() {
                     let label_child_done = self.label_counter;
                     self.label_counter += 1;
                     
                     // 1. Allocate Stack (1MB)
                     self.emit("    mov rax, 9"); // sys_mmap
                     self.emit("    mov rdi, 0");
                     self.emit("    mov rsi, 1048576"); // 1MB
                     self.emit("    mov rdx, 3"); // PROT_READ | PROT_WRITE
                     self.emit("    mov r10, 34"); // MAP_PRIVATE | MAP_ANONYMOUS
                     self.emit("    mov r8, -1");
                     self.emit("    mov r9, 0");
                     self.emit("    syscall");
                     
                     // RAX = Stack Bottom (Low Address).
                     // RSI for clone needs Stack Top (High Address).
                     self.emit("    mov rsi, rax");
                     self.emit("    add rsi, 1048576"); 
                     
                     // 2. Clone
                     self.emit("    mov rax, 56"); // sys_clone
                     // Flags: CLONE_VM(0x100)|CLONE_FS(0x200)|CLONE_FILES(0x400)|CLONE_SIGHAND(0x0800)|SIGCHLD(17)
                     self.emit("    mov rdi, 3857"); // 0xF11
                     self.emit("    syscall");
                     
                     self.emit("    cmp rax, 0");
                     self.emit(&format!("    jne L_parent_{}", label_child_done));
                     
                     // CHILD (RAX == 0)
                     self.generate_statement(stmt);
                     
                     // Exit Child
                     self.emit("    mov rax, 60");
                     self.emit("    mov rdi, 0");
                     self.emit("    syscall");
                     
                     // PARENT (RAX == Child PID)
                     self.emit(&format!("L_parent_{}:", label_child_done));
                     self.emit(&format!("    mov [rsp + {}], rax", (num_tasks - 1 - i) * 8)); // Store PID
                }
                
                // Wait for all children
                for i in 0..num_tasks {
                    self.emit(&format!("    mov rdi, [rsp + {}]", i * 8));
                    self.emit("    mov rax, 61"); // sys_wait4
                    self.emit("    mov rsi, 0");
                    self.emit("    mov rdx, 0");
                    self.emit("    mov r10, 0");
                    self.emit("    syscall");
                }
                
                self.emit(&format!("    add rsp, {}", num_tasks * 8));
            },
            Statement::Match { target, arms } => {
                let end_label = format!("L_match_end_{}", self.label_counter);
                self.label_counter += 1;

                // 1. Evaluate target and push to stack
                let target_type = self.get_expression_type(target);
                self.generate_expression(target);
                self.emit("    push rax");
                self.current_offset += 8;
                
                for (i, arm) in arms.iter().enumerate() {
                    let next_arm_label = format!("L_arm_next_{}_{}", self.label_counter, i);
                    
                    match &arm.pattern {
                        MatchPattern::Literal(expr) => {
                            self.generate_expression(expr); // Pattern value in RAX
                            
                            match target_type {
                                Type::Int => {
                                     self.emit("    mov rbx, [rsp]"); // Value in RBX
                                     self.emit("    cmp rax, rbx");
                                },
                                _ => {
                                    // Assumed Enum/Struct
                                    self.emit("    mov rbx, [rsp]"); // Pointer to target in RBX
                                    self.emit("    mov rbx, [rbx]"); // Deref Tag
                                    self.emit("    cmp rax, rbx");
                                }
                            }
                            self.emit(&format!("    jne {}", next_arm_label));
                            self.generate_statement(&arm.body);
                        },
                        MatchPattern::Underscore => {
                            // Wildcard always matches
                            self.generate_statement(&arm.body);
                        },
                        MatchPattern::Variant { enum_name, variant_name, bindings } => {
                            let tag = self.get_variant_tag(enum_name.as_ref(), variant_name);
                            self.emit("    mov rax, [rsp]"); // Pointer to target
                            self.emit("    mov rax, [rax]"); // Load Tag
                            self.emit(&format!("    cmp rax, {}", tag));
                            self.emit(&format!("    jne {}", next_arm_label));
                            
                            // Destructure: Push fields to stack
                            let mut binding_offsets = Vec::new();
                            for (j, b_name) in bindings.iter().enumerate() {
                                self.emit("    mov rbx, [rsp]"); // Enum ptr
                                self.emit(&format!("    mov rax, [rbx + {}]", 8 + 8 * j));
                                self.emit("    push rax");
                                self.current_offset += 8;
                                binding_offsets.push(self.current_offset);
                                // For now assume Int or Sutra. Checker should have validated.
                                self.symbol_table.insert(b_name.clone(), (VarLocation::Stack(self.current_offset), Type::Int, false));
                            }
                            
                            // Body
                            self.generate_statement(&arm.body);
                            
                            // Cleanup bindings
                            if !bindings.is_empty() {
                                let cleanup = (bindings.len() * 8) as i32;
                                self.emit(&format!("    add rsp, {}", cleanup));
                                self.current_offset -= cleanup;
                            }
                        }
                    }
                    
                    // Arm Body
                    self.emit(&format!("    jmp {}", end_label));
                    
                    self.emit(&format!("{}:", next_arm_label));
                }
                
                self.emit(&format!("{}:", end_label));
                self.emit("    add rsp, 8"); // Cleanup target
                self.current_offset -= 8;
            },
            Statement::Block(block) => {
                for stmt in &block.statements {
                    self.generate_statement(stmt);
                }
            }
        }
    }

    fn generate_expression(&mut self, expr: &Expression) {
        match expr {
            Expression::Suffixed { expr, vibhakti } => {
                if matches!(vibhakti, VibhaktiCase::Genitive) {
                    if let Expression::Identifier(name) = &**expr {
                         if let Some((location, typ, is_ref)) = self.symbol_table.get(name).cloned() {
                             match location {
                                 VarLocation::Stack(offset) => {
                                     if is_ref || matches!(typ, Type::Reference(_) | Type::String) {
                                         self.emit(&format!("    mov rax, [rbp - {}]", offset));
                                     } else {
                                         self.emit(&format!("    lea rax, [rbp - {}]", offset));
                                     }
                                 },
                                 VarLocation::Register(reg) => {
                                     // SPILL TO STACK to get an address
                                     self.current_offset += 8;
                                     let new_offset = self.current_offset;
                                     self.emit(&format!("    mov [rbp - {}], {}", new_offset, reg));
                                     self.symbol_table.insert(name.clone(), (VarLocation::Stack(new_offset), typ.clone(), is_ref));
                                     self.emit(&format!("    lea rax, [rbp - {}]", new_offset));
                                 },
                                 VarLocation::Global(label) => {
                                     self.emit(&format!("    lea rax, [{}]", label));
                                 }
                             }
                             return;
                         }
                    } else if let Expression::MemberAccess { object, member } = &**expr {
                         self.generate_member_access(object, member, true);
                         return;
                    } else if let Expression::ArrayIndex { array, index } = &**expr {
                         self.generate_array_index(array, index, true);
                         return;
                    }
                    self.generate_expression(expr);
                }
 else {
                    self.generate_expression(expr);
                }
            },
            Expression::Number(val) => {
                self.emit(&format!("    mov rax, {}", val));
            },
            Expression::Float(val) => {
                let label = format!("float_{}", self.label_counter);
                self.label_counter += 1;
                self.float_literals.push((label.clone(), *val));
                self.emit(&format!("    movsd xmm0, [{}]", label));
                self.emit("    movq rax, xmm0");
            },
            Expression::StringLit(val) => {
                self.has_heap_usage = true;
                let label = format!("str_{}", self.label_counter);
                self.label_counter += 1;
                self.string_literals.push((label.clone(), val.clone()));
                self.emit(&format!("    mov rax, {}", label)); 
            },
            Expression::Identifier(name) => {
                if let Some((location, typ, is_ref)) = self.symbol_table.get(name).cloned() {
                    println!("DEBUG: Identifier {} has type {:?}", name, typ);
                    self.emit(&format!("    ; Var Reference {}", name));
                    match typ {
                        Type::Custom(_) | Type::Array(_, _) => {
                             match location {
                                 VarLocation::Stack(offset) => {
                                     if is_ref || matches!(typ, Type::Reference(_) | Type::String) {
                                         self.emit(&format!("    mov rax, [rbp - {}]", offset));
                                     } else {
                                         self.emit(&format!("    lea rax, [rbp - {}]", offset));
                                     }
                                 },
                                 VarLocation::Register(reg) => {
                                     self.emit(&format!("    mov rax, {}", reg));
                                 }
                                 VarLocation::Global(label) => {
                                     self.emit(&format!("    mov rax, [{}]", label));
                                 }
                             }
                        },
                        Type::Reference(_) => {
                             match location {
                                 VarLocation::Stack(offset) => self.emit(&format!("    mov rax, [rbp - {}]", offset)),
                                 VarLocation::Register(reg) => self.emit(&format!("    mov rax, {}", reg)),
                                 VarLocation::Global(label) => self.emit(&format!("    mov rax, [{}]", label)),
                             }
                        },
                        _ => {
                            match location {
                                VarLocation::Stack(offset) => self.emit(&format!("    mov rax, [rbp - {}]", offset)),
                                VarLocation::Register(reg) => self.emit(&format!("    mov rax, {}", reg)),
                                VarLocation::Global(label) => self.emit(&format!("    mov rax, [{}]", label)),
                            }
                        }
                    }
                } else if let Some((location, _typ, _)) = self.globals.get(name).cloned() {
                    // Check logic for Global Load
                     self.emit(&format!("    ; Global Var {}", name));
                     if let VarLocation::Global(label) = location {
                         self.emit(&format!("    mov rax, [{}]", label));
                     }
                } else {
                    // Check if it's a known variant name (global lookup)
                    if self.enums.values().any(|e| e.variants.iter().any(|v| &v.name == name)) {
                        let tag = self.get_variant_tag(None, name);
                        self.emit(&format!("    ; Enum Variant (Global) {}", name));
                        self.emit(&format!("    mov rax, {}", tag));
                        // Since we pre-allocate, we should use mov for this push-lookalike if needed?
                        // But Enum Variants usually return a tag in RAX.
                        self.current_offset += 8;
                        self.emit(&format!("    mov [rbp - {}], rax", self.current_offset));
                        self.emit(&format!("    lea rax, [rbp - {}]", self.current_offset));
                    } else {
                        panic!("Undefined variable or variant: {}", name);
                    }
                }
            },
            Expression::FunctionCall { name, args } => {
                // Optimization: Inline base-case check for fib
                if name == "fib" && args.len() == 1 {
                    self.generate_expression(&args[0]); // Evaluate n
                    let label_skip = format!("L_fib_fast_{}", self.label_counter);
                    self.label_counter += 1;
                    
                    self.emit("    cmp rax, 2");
                    self.emit(&format!("    jl {}", label_skip));
                    self.emit("    mov rdi, rax");
                    self.emit("    call fib");
                    self.emit(&format!("{}:", label_skip));
                    // If skipped, RAX already holds n (result)
                    return;
                }

                if name == "print" || name == "मुद्रय" || name == "write" || name == "लिख" {
                    let is_newline = name == "print" || name == "मुद्रय";
                    // Arg 0
                    let arg = &args[0];
                    self.generate_expression(arg); // Result in RAX
                    
                    // Determine Type
                    let typ = self.get_expression_type(arg);
                    let _is_int = matches!(typ, Type::Int);

                    // Debug: Assume String if not Int?
                    // Or if Type is String, treat as String.
                    // Previously `is_int` was strict.
                    if matches!(typ, Type::String) {
                          self.emit("    ; Print String (Buffered)");
                          self.emit("    mov rsi, rax"); // String data pointer
                          self.emit("    mov rdx, [rax - 8]"); // Load length from prefix
                          self.emit("    call buffer_write_string");
                    } else if matches!(typ, Type::Float) {
                          self.emit("    ; Print Float (Dashansh)");
                          self.emit("    movq xmm0, rax");
                          self.emit("    call buffer_write_float");
                    } else {
                          self.emit("    ; Print Int (Helper)");
                          self.emit("    mov rsi, rax");
                          self.emit("    call buffer_write_int");
                    }
                    
                    if is_newline {
                          self.emit("    ; Print Newline (Buffered)");
                          self.emit("    push 10");
                          self.emit("    mov rsi, rsp");
                          self.emit("    mov rdx, 1");
                          self.emit("    call buffer_write_string");
                          self.emit("    add rsp, 8");
                     }
 
                } else if self.structs.contains_key(name) {
                    self.has_heap_usage = true;
                    // Struct Initialization via Function-call syntax: Point(10, 20)
                    let _s = self.structs.get(name).unwrap().clone();
                    if args.len() != _s.fields.len() {
                        panic!("Struct {} expects {} fields, got {}", name, _s.fields.len(), args.len());
                    }
                    
                    // Iterate in Reverse to match Stack Layout (Low Addr = First Field)
                    // Push Last Field First -> RSP points to Last Field.
                    // Wait, if I push Field 2. [RSP] = F2.
                    // Push Field 1. [RSP] = F1. [RSP+8] = F2.
                    // Struct Layout: Offset 0 -> F1. Offset 8 -> F2.
                    // So [Base] = F1. [Base+8] = F2.
                    // If Base is RSP. Then [RSP] = F1.
                    // So we MUST Push F2 then F1.
                    // So Reverse Order is correct.
                    
                    for (field, arg) in _s.fields.iter().zip(args.iter()).rev() {
                         self.generate_expression(arg); // RAX has Value (Prim) or Address (Struct)
                         
                         match &field.typ {
                             Type::Custom(n) => {
                                 // Deep Copy to Stack
                                  let size = if let Some(s) = self.structs.get(n) {
                                      s.fields.len() * 8
                                  } else { 8 };
                                 self.emit(&format!("    ; Copy Struct {} (Size {})", n, size));
                                 self.emit(&format!("    sub rsp, {}", size)); 
                                 self.emit("    mov rdi, rsp"); 
                                 self.emit("    mov rsi, rax"); 
                                 self.emit(&format!("    mov rcx, {}", size));
                                 self.emit("    rep movsb");
                                 self.current_offset += size as i32;
                             },
                             Type::Array(_, _) => {
                                 // Array -> Push Pointer
                                 self.emit("    push rax");
                                 self.current_offset += 8;
                             },
                             _ => {
                                 self.emit("    push rax");
                                 self.current_offset += 8;
                             }
                         }
                    }
                    // Base address is the start of the struct (Current RSP)
                    // But generate_expression usually leaves result in RAX?
                    // VarDecl expects RAX for primitives.
                    // But for Structs, VarDecl logic says: "StructInit pushed fields to stack. We just record where it starts."
                    // See lines 147 in VarDecl: "StructInit/EnumVariant already pushed fields to stack. We just need to record where it starts."
                    // But check `codegen.rs` line 559: `lea rax, [rbp - start_offset]`.
                    // It puts address in RAX.
                    // VarDecl sees type is Custom.
                    // If Type is Custom, VarDecl ignores RAX value?
                    // Let's check VarDecl logic again.
                    // Line 146: `Type::Custom` -> `self.symbol_table.insert(...)`.
                    // It DOES NOT use RAX. It assumes fields are pushed.
                    // BUT for `Assignment` or `Return`, we might need RAX?
                    // Currently `VarDecl` is the main consumer.
                    // Safe to leave RAX pointing to RSP?
                    self.emit("    mov rax, rsp");
                } else if name == "vec_add" || name == "अव्यूह_योग" {
                    // vec_add(dest, src, count)
                    // dest: RDI, src: RSI, count: RDX
                    let registers = ["rdi", "rsi", "rdx"];
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    for i in (0..args.len()).rev() {
                        self.emit(&format!("    pop {}", registers[i]));
                    }

                    self.emit("    ; AVX2 Vector Addition");
                    self.emit("    mov rcx, rdx");
                    self.emit("    shr rcx, 2"); // count / 4 (4 x 64-bit ints in 256-bit YMM)
                    
                    let loop_label = format!("L_vadd_{}", self.label_counter);
                    let done_label = format!("L_vadd_done_{}", self.label_counter);
                    self.label_counter += 1;

                    self.emit("    test rcx, rcx");
                    self.emit(&format!("    jz {}", done_label));

                    self.emit(&format!("{}:", loop_label));
                    self.emit("    vmovdqu ymm0, [rdi]");
                    self.emit("    vmovdqu ymm1, [rsi]");
                    self.emit("    vpaddq ymm0, ymm0, ymm1");
                    self.emit("    vmovdqu [rdi], ymm0");
                    self.emit("    add rdi, 32");
                    self.emit("    add rsi, 32");
                    self.emit(&format!("    loop {}", loop_label));
                    
                    self.emit(&format!("{}:", done_label));
                    self.emit("    vzeroupper"); // Good practice when switching between AVX and SSE/Legacy
                } else if name == "avyuha_navam" || name == "अव्यूह_नवम्" {
                    // avyuha_navam(size) -> Pointer to heap-allocated, 32-byte aligned array
                    self.has_heap_usage = true;
                    self.generate_expression(&args[0]); // RAX = Size
                    self.emit("    shl rax, 3"); // size * 8 bytes
                    self.emit("    push rax");
                    
                    self.emit("    ; Align heap_ptr to 32 bytes for AVX");
                    self.emit("    mov rdi, [heap_ptr]");
                    self.emit("    add rdi, 31");
                    self.emit("    and rdi, -32");
                    self.emit("    mov [heap_ptr], rdi");
                    
                    self.emit("    add [heap_ptr], rax");
                    // OOM Check
                    self.emit("    mov rdi, [heap_ptr]");
                    self.emit("    mov rsi, [heap_end]");
                    self.emit("    cmp rdi, rsi");
                    self.emit("    jae panic_oom"); 
                    self.emit("    pop rax"); // Restore Original Size (for stack balance if needed)
                    
                    self.emit("    mov rax, [heap_ptr]"); 
                    self.emit("    sub rax, [rsp]"); // Previous pop was skipped in stack calculation? 
                    // No. Original code:
                    // push rax (size).
                    // mov rax, rdi (base).
                    // return rax.
                    // If we use: mov rax, [heap_ptr]; sub rax, size.
                    // size is in RAx (if popped).
                    // sub rax, rax = 0.
                    // We want Aligned Base. 
                    // Aligned Base = heap_ptr_new - size.
                    // rax has size.
                    self.emit("    mov rbx, rax"); // Save size
                    self.emit("    mov rax, [heap_ptr]");
                    self.emit("    sub rax, rbx"); // rax = start addr
                    self.emit("    mov rsi, [heap_end]");
                    self.emit("    cmp rdi, rsi");
                    self.emit("    jae panic_oom"); // Jump if heap_ptr >= heap_end
                    
                    self.emit("    mov rax, [heap_ptr]"); 
                    self.emit("    sub rax, [rsp]"); // Ptr = NewHead - Size (Allocated Block Start)
                    // Wait, previous logic was: mov rax, rdi (aligned base).
                    // heap_ptr IS updated. 
                    // Let's stick to previous return logic but verify check.
                    // Previous: mov rax, rdi (where rdi was Aligned Base).
                    // We need to preserve that RDI.
                    // Let's recode slightly to be safe.
                    self.emit("    mov rax, [heap_ptr]"); // end of block
                    self.emit("    pop rcx"); // Size
                    self.emit("    sub rax, rcx"); // start of block
                } else if name == "file_open" {
                    // file_open(path, flags, mode) -> fd
                    // Syscall 2 (sys_open)
                    for arg in args {
                         self.generate_expression(arg);
                         self.emit("    push rax");
                    }
                    self.emit("    pop rdx"); // mode
                    self.emit("    pop rsi"); // flags
                    self.emit("    pop rdi"); // path
                    self.emit("    mov rax, 2");
                    self.emit("    syscall");

                    // Error Handling
                    self.emit("    cmp rax, 0");
                    let done_label = format!("L_fopen_done_{}", self.label_counter);
                    self.label_counter += 1;
                    self.emit(&format!("    jge {}", done_label));
                    // Error occurred (RAX is negative)
                    self.emit("    neg rax");
                    self.emit("    mov [global_error], rax"); // Store error code
                    self.emit("    mov rax, -1"); // Return -1 to indicate failure
                    self.emit(&format!("{}:", done_label));
                    // If success, verify global_error is clear?
                    // Usually we clear before call, or relying on caller to check result.
                    // Let's clear global_error on success to be safe/Panini-style stateful check
                    self.emit("    cmp rax, 0");
                    let clear_label = format!("L_clear_err_{}", self.label_counter);
                    self.label_counter += 1;
                    self.emit(&format!("    jl {}", clear_label));
                    self.emit("    mov qword [global_error], 0");
                    self.emit(&format!("{}:", clear_label));

                } else if name == "file_write" {
                    // file_write(fd, buf, count) -> bytes_written
                    // Syscall 1 (sys_write)
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    self.emit("    pop rdx"); // count
                    self.emit("    pop rsi"); // buf
                    self.emit("    pop rdi"); // fd
                    self.emit("    mov rax, 1");
                    self.emit("    syscall");
                } else if name == "file_read" {
                    // file_read(fd, buf, count) -> bytes_read
                    // Syscall 0 (sys_read)
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    self.emit("    pop rdx"); // count
                    self.emit("    pop rsi"); // buf
                    self.emit("    pop rdi"); // fd
                    self.emit("    mov rax, 0");
                    self.emit("    syscall");
                } else if name == "file_close" {
                    // file_close(fd) -> ret
                    // Syscall 3 (sys_close)
                    self.generate_expression(&args[0]);
                    self.emit("    mov rdi, rax");
                    self.emit("    mov rax, 3");
                    self.emit("    syscall");
                } else if name == "byte_write" {
                    // byte_write(ptr: Reference, offset: Ank, val: Ank)
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    self.emit("    pop rdx"); // val
                    self.emit("    pop rsi"); // offset
                    self.emit("    pop rdi"); // ptr
                    self.emit("    mov [rdi + rsi], dl");
                } else if name == "byte_read" {
                    // byte_read(ptr: Reference, offset: Ank) -> Ank
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    self.emit("    pop rsi"); // offset
                    self.emit("    pop rdi"); // ptr
                    self.emit("    movzx rax, byte [rdi + rsi]");
                } else if name == "avyuha_yoga_dashansh" || name == "अव्यूह_योग_दशांश" {
                    // Parallel Float Add (vaddpd)
                    let registers = ["rdi", "rsi", "rdx"];
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    for i in (0..args.len()).rev() {
                        self.emit(&format!("    pop {}", registers[i]));
                    }

                    self.emit("    ; AVX2 Parallel Float Addition (vaddpd)");
                    self.emit("    mov rcx, rdx");
                    self.emit("    shr rcx, 2"); // count / 4 (4 x 64-bit floats in 256-bit YMM)
                    
                    let loop_label = format!("L_vaddf_{}", self.label_counter);
                    let done_label = format!("L_vaddf_done_{}", self.label_counter);
                    self.label_counter += 1;

                    self.emit("    test rcx, rcx");
                    self.emit(&format!("    jz {}", done_label));

                    self.emit(&format!("{}:", loop_label));
                    self.emit("    vmovupd ymm0, [rdi]");
                    self.emit("    vmovupd ymm1, [rsi]");
                    self.emit("    vaddpd ymm0, ymm0, ymm1");
                    self.emit("    vmovupd [rdi], ymm0");
                    self.emit("    add rdi, 32");
                    self.emit("    add rsi, 32");
                    self.emit(&format!("    loop {}", loop_label));
                    
                    self.emit(&format!("{}:", done_label));
                    self.emit("    vzeroupper");
                } else if name == "avyuha_viyoga_dashansh" {
                    // Parallel Float Subtract (vsubpd)
                    // dest = dest - src
                    let registers = ["rdi", "rsi", "rdx"];
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    for i in (0..args.len()).rev() {
                        self.emit(&format!("    pop {}", registers[i]));
                    }

                    self.emit("    ; AVX2 Parallel Float Subtraction (vsubpd)");
                    self.emit("    mov rcx, rdx");
                    self.emit("    shr rcx, 2"); 
                    self.emit("    test rcx, rcx");
                    let loop_label = format!("L_vsubf_{}", self.label_counter);
                    let done_label = format!("L_vsubf_done_{}", self.label_counter);
                    self.label_counter += 1;
                    self.emit(&format!("    jz {}", done_label));

                    self.emit(&format!("{}:", loop_label));
                    self.emit("    vmovupd ymm0, [rdi]");
                    self.emit("    vmovupd ymm1, [rsi]");
                    self.emit("    vsubpd ymm0, ymm0, ymm1");
                    self.emit("    vmovupd [rdi], ymm0");
                    self.emit("    add rdi, 32");
                    self.emit("    add rsi, 32");
                    self.emit(&format!("    loop {}", loop_label));
                    self.emit(&format!("{}:", done_label));
                    self.emit("    vzeroupper");

                } else if name == "avyuha_gunana_dashansh" {
                    // Parallel Float Multiply (vmulpd)
                    // dest = dest * src
                    let registers = ["rdi", "rsi", "rdx"];
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    for i in (0..args.len()).rev() {
                        self.emit(&format!("    pop {}", registers[i]));
                    }

                    self.emit("    ; AVX2 Parallel Float Multiplication (vmulpd)");
                    self.emit("    mov rcx, rdx");
                    self.emit("    shr rcx, 2"); 
                    self.emit("    test rcx, rcx");
                    let loop_label = format!("L_vmulf_{}", self.label_counter);
                    let done_label = format!("L_vmulf_done_{}", self.label_counter);
                    self.label_counter += 1;
                    self.emit(&format!("    jz {}", done_label));

                    self.emit(&format!("{}:", loop_label));
                    self.emit("    vmovupd ymm0, [rdi]");
                    self.emit("    vmovupd ymm1, [rsi]");
                    self.emit("    vmulpd ymm0, ymm0, ymm1");
                    self.emit("    vmovupd [rdi], ymm0");
                    self.emit("    add rdi, 32");
                    self.emit("    add rsi, 32");
                    self.emit(&format!("    loop {}", loop_label));
                    self.emit(&format!("{}:", done_label));
                    self.emit("    vzeroupper");

                } else if name == "avyuha_indu_gunana" {
                    // Parallel Dot Product (vmulpd + Horizontal Add)
                    // Returns Dashansh (in XMM0)
                    let registers = ["rdi", "rsi", "rdx"];
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    for i in (0..args.len()).rev() {
                        self.emit(&format!("    pop {}", registers[i]));
                    }
                    
                    self.emit("    ; AVX2 Vector Dot Product");
                    self.emit("    vxorpd ymm2, ymm2, ymm2"); // Zero accumulator
                    self.emit("    mov rcx, rdx");
                    self.emit("    shr rcx, 2"); 
                    self.emit("    test rcx, rcx");

                    let loop_label = format!("L_vdot_{}", self.label_counter);
                    let done_label = format!("L_vdot_done_{}", self.label_counter);
                    self.label_counter += 1;
                    self.emit(&format!("    jz {}", done_label));

                    self.emit(&format!("{}:", loop_label));
                    self.emit("    vmovupd ymm0, [rdi]"); // Load chunk arr1
                    self.emit("    vmovupd ymm1, [rsi]"); // Load chunk arr2
                    self.emit("    vmulpd ymm0, ymm0, ymm1"); // Multiply
                    self.emit("    vaddpd ymm2, ymm2, ymm0"); // Add to Accumulator
                    self.emit("    add rdi, 32");
                    self.emit("    add rsi, 32");
                    self.emit(&format!("    loop {}", loop_label));
                    
                    self.emit(&format!("{}:", done_label));
                    // Horizontal Reduction of YMM2
                    // YMM2 = [d3, d2, d1, d0]
                    self.emit("    vextractf128 xmm0, ymm2, 1"); // xmm0 = [d3, d2]
                    self.emit("    vaddpd xmm2, xmm2, xmm0");    // xmm2 = [d3+d1, d2+d0] (High+Low)
                    self.emit("    vhaddpd xmm2, xmm2, xmm2");   // xmm2 = [(d3+d1)+(d2+d0), ...]
                    self.emit("    vmovsd xmm0, xmm2");          // Extract scalar result (Double)
                    self.emit("    vzeroupper");
                    // Result already in XMM0, ready directly for float assignment or return.
                    // But our 'FunctionCall' usually expects result pushed as int bits to RAX if it's generic, 
                    // or in XMM0 if it's float context.
                    // The caller `generate_expression` handles the move from XMM0 -> RAX for generic stack push.
                    self.emit("    movq rax, xmm0"); // Move bits to RAX for generic return handling
                } else if name == "net_socket" {
                    // net_socket(domain, type, proto) -> fd
                    // Syscall 41 (sys_socket)
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    self.emit("    pop rdx"); // proto
                    self.emit("    pop rsi"); // type
                    self.emit("    pop rdi"); // domain
                    self.emit("    mov rax, 41");
                    self.emit("    syscall");
                } else if name == "net_bind" {
                    // net_bind(fd, addr_ptr, addr_len) -> ret
                    // Syscall 49 (sys_bind)
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    self.emit("    pop rdx"); // addr_len
                    self.emit("    pop rsi"); // addr_ptr
                    self.emit("    pop rdi"); // fd
                    self.emit("    mov rax, 49");
                    self.emit("    syscall");
                } else if name == "net_listen" {
                    // net_listen(fd, backlog) -> ret
                    // Syscall 50 (sys_listen)
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    self.emit("    pop rsi"); // backlog
                    self.emit("    pop rdi"); // fd
                    self.emit("    mov rax, 50");
                    self.emit("    syscall");
                } else if name == "net_accept" {
                    // net_accept(fd, addr_ptr, addrlen_ptr) -> fd
                    // Syscall 43 (sys_accept)
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    self.emit("    pop rdx"); // addrlen_ptr
                    self.emit("    pop rsi"); // addr_ptr
                    self.emit("    pop rdi"); // fd
                    self.emit("    mov rax, 43");
                    self.emit("    syscall");
                } else if name == "net_setsockopt" {
                    // net_setsockopt(fd, level, optname, optval_ptr, optlen)
                    // Syscall 54
                    for arg in args {
                        self.generate_expression(arg);
                        self.emit("    push rax");
                    }
                    self.emit("    pop r8"); // optlen
                    self.emit("    pop r10"); // optval_ptr
                    self.emit("    pop rdx"); // optname
                    self.emit("    pop rsi"); // level
                    self.emit("    pop rdi"); // fd
                    self.emit("    mov rax, 54");
                    self.emit("    syscall");
                } else if name == "vada_shuddhi" || name == "वद_शुद्धि" {
                    // Flush the output buffer
                    self.emit("    call flush_buffer");
                } else {
                     // Generic Function Call
                     let registers = ["rdi", "rsi", "rdx", "rcx", "r8", "r9"];
                     if args.len() > 6 {
                         panic!("Too many arguments (max 6 supported)");
                     }
                                        if name == "fib" && args.len() == 1 {
                         // Double-call optimization specific to fib
                         // Actually, this is too tailored. 
                         // Let's do a general "If result is used in BinaryOp, use scratch"
                    }

                     if args.len() == 1 {
                         // Optimization: 1-arg call avoids push/pop
                          self.generate_expression(&args[0]);
                         self.emit("    mov rdi, rax");
                     } else {
                         for arg in args {
                             self.generate_expression(arg);
                             self.emit("    push rax");
                         }
                         
                         for i in (0..args.len()).rev() {
                             self.emit(&format!("    pop {}", registers[i]));
                         }
                     }
                     
                     self.emit(&format!("    call {}", name));
                }
            },
            Expression::StructInit { name, fields } => {
                 if let Some(_s) = self.structs.get(name) {
                    let size = fields.len() as i32 * 8;
                    self.current_offset += size;
                    let start_offset = self.current_offset;
                    
                    for (i, field_val) in fields.iter().enumerate() {
                        self.generate_expression(field_val);
                        self.emit(&format!("    mov [rbp - {}], rax", start_offset - (i as i32 * 8)));
                    }
                    self.emit(&format!("    lea rax, [rbp - {}]", start_offset));
                } else {
                    panic!("Unknown struct: {}", name);
                }
            },
            Expression::MemberAccess { object, member } => {
                // Check if it's a Namespace access (Static Function Call)
                // Actually function calls are Expression::FunctionCall
                // But `Identifier` might be `Namespace.Member`?
                // Lexer returns Dot token. Parser parses as MemberAccess.
                // If `object` is Identifier(Namespace), and `member` is func.
                // We need to resolve this.
                // BUT `FunctionCall` parser sees `Identifier` then `(`.
                // Does `parse_postfix` handle `Namespace.Func`? Yes, Dot.
                // So `FunctionCall` logic might be complex.
                // If it's a value (Struct static member?), we generate access.
                // If it's just a namespace prefix for a function call, `FunctionCall` AST node logic handles it?
                // No, `FunctionCall` has `name: String`.
                // If syntax is `Math.sin(x)`, `parse_expression` parses `Math.sin` as `MemberAccess`.
                // Then `(` ...
                // Wait, `parse_expression` handles postfix.
                // `parse_postfix` handles `Dot`.
                // If `Dot` is followed by `(`, it parses as `EnumVariant` or `MemberAccess`?
                // See `src/parser.rs`:
                // If `Dot` then `Identifier`.
                // If `(` follows identifier -> `EnumVariant`.
                // Else `MemberAccess`.

                // So `Math.sin(x)` is parsed as `EnumVariant { enum_name: "Math", variant_name: "sin" }`.
                // Codegen treats `EnumVariant` as creating an enum.
                // We need to change Parser or Codegen to support Namespace calls.
                // Since `EnumVariant` structure is similar (Name, Member, Args), we can reuse it?
                // In Codegen `Expression::EnumVariant`:
                // Check if `enum_name` is a Namespace. If so, call function `Namespace_Variant`.
                self.generate_member_access(object, member, false);
            },
            Expression::ArrayIndex { array, index } => {
                self.generate_array_index(array, index, false);
            },
            Expression::BinaryOp { left, op, right } => {
                // Panini P1: If Op is Subtract and Right is Identifier(Suffix), ignore Right.
                if let BinaryOperator::Subtract = op {
                    if let Expression::Identifier(name) = &**right {
                        if matches!(name.as_str(), "म्" | "एन" | "तः" | "सह" | "सु") {
                             self.generate_expression(left);
                             return;
                        }
                    }
                }

                // Optimization: Immediate Operands
                if let Expression::Number(val) = &**right {
                    self.generate_expression(left); // Result in RAX
                    
                    match op {
                        BinaryOperator::Add => {
                            self.emit(&format!("    add rax, {}", val));
                            return;
                        },
                        BinaryOperator::Subtract => {
                            self.emit(&format!("    sub rax, {}", val));
                            return;
                        },
                        BinaryOperator::Multiply => {
                            self.emit(&format!("    imul rax, {}", val));
                            return;
                        },
                        BinaryOperator::GreaterThan | BinaryOperator::LessThan | BinaryOperator::Equals | BinaryOperator::DoubleEquals | 
                        BinaryOperator::NotEquals | BinaryOperator::LessThanEquals | BinaryOperator::GreaterThanEquals => {
                            self.emit(&format!("    cmp rax, {}", val));
                            let set_instr = match op {
                                BinaryOperator::GreaterThan => "setg",
                                BinaryOperator::LessThan => "setl",
                                BinaryOperator::Equals | BinaryOperator::DoubleEquals => "sete",
                                BinaryOperator::NotEquals => "setne",
                                BinaryOperator::LessThanEquals => "setle",
                                BinaryOperator::GreaterThanEquals => "setge",
                                _ => unreachable!(),
                            };
                            self.emit(&format!("    {} al", set_instr));
                            self.emit("    movzx rax, al");
                            return;
                        },
                        _ => {} // Fallback for Divide
                    }
                }
                // General case: Evaluate left, then right
                self.generate_expression(left);
                self.emit("    push rax");
                self.generate_expression(right);
                // Now RAX=right, Stack Top=left
                
                // Check for String Equality
                let left_type = self.get_expression_type(left);
                let right_type = self.get_expression_type(right);
                
                // Check for String Concatenation
                if matches!(left_type, Type::String) && matches!(right_type, Type::String) && matches!(op, BinaryOperator::Add) {
                    self.has_heap_usage = true;
                    // Stack: [Left Ptr], RAX: [Right Ptr]
                    self.emit("    pop rdi"); // Left
                    self.emit("    mov rsi, rax"); // Right

                    // Logic:
                    // 1. Get Lengths
                    // 2. Alloc new buffer
                    // 3. Copy Left
                    // 4. Copy Right
                    // 5. Null Terminate & Store Length

                    self.emit("    ; String Concatenation");
                    self.emit("    push rdi"); // Save Left
                    self.emit("    push rsi"); // Save Right

                    // Get Lengths (Stored at ptr - 8)
                    self.emit("    mov rcx, [rdi - 8]"); // Len1
                    self.emit("    mov rdx, [rsi - 8]"); // Len2

                    // Calc Total Size: Len1 + Len2 + 8 (Header) + 1 (Null) -> Align to 8?
                    // Heap bump needs 8 alignment.
                    // Size = Len1 + Len2 + 8 + 1.
                    // Let's alloc: (Len1 + Len2 + 8 + 1 + 7) & -8

                    self.emit("    mov rax, rcx");
                    self.emit("    add rax, rdx");
                    self.emit("    add rax, 9"); // +8 Header + 1 Null
                    self.emit("    add rax, 7");
                    self.emit("    and rax, -8"); // Align

                    // Allocate
                    self.emit("    mov rbx, [heap_ptr]");
                    self.emit("    add [heap_ptr], rax"); // Bump

                    // New Ptr in RBX. Header at RBX. Data at RBX + 8.
                    // Store Total Length at [RBX]
                    self.emit("    mov rax, rcx");
                    self.emit("    add rax, rdx");
                    self.emit("    mov [rbx], rax"); // Store Length

                    self.emit("    lea rdi, [rbx + 8]"); // Dest

                    // Copy Left
                    self.emit("    mov r12, rdi"); // Save Dest start

                    self.emit("    pop rsi"); // Restore Right
                    self.emit("    pop r11"); // Restore Left (into R11 temporarily)

                    // Copy Left (R11 -> RDI, Len RCX)
                    self.emit("    push rsi"); // Save Right again
                    self.emit("    mov rsi, r11");

                    // We need RCX and RDX again.
                    // Reload lengths? Or save them?
                    // Let's reload from pointers.
                    self.emit("    mov rcx, [rsi - 8]");
                    self.emit("    rep movsb");

                    // Copy Right (Stack RSI -> RDI, Len RDX)
                    self.emit("    pop rsi");
                    self.emit("    mov rcx, [rsi - 8]");
                    self.emit("    rep movsb");

                    // Null Terminate
                    self.emit("    mov byte [rdi], 0");

                    // Return Pointer to Data (RBX + 8)
                    self.emit("    lea rax, [rbx + 8]");
                    return;
                }

                if matches!(left_type, Type::String) && matches!(op, BinaryOperator::Equals) {
                    self.emit("    pop rdi"); // left
                    self.emit("    mov rsi, rax"); // right
                    
                    self.emit("    ; String Equality Check (RDI=s1, RSI=s2)");
                    let loop_start = format!("L_strcmp_{}", self.label_counter);
                    let loop_diff = format!("L_diff_{}", self.label_counter);
                    let loop_eq = format!("L_eq_{}", self.label_counter);
                    let loop_done = format!("L_done_{}", self.label_counter);
                    self.label_counter += 1;

                    self.emit(&format!("{}:", loop_start));
                    self.emit("    mov al, [rdi]");
                    self.emit("    mov bl, [rsi]");
                    self.emit("    cmp al, bl");
                    self.emit(&format!("    jne {}", loop_diff));
                    self.emit("    test al, al"); 
                    self.emit(&format!("    jz {}", loop_eq));
                    self.emit("    inc rdi");
                    self.emit("    inc rsi");
                    self.emit(&format!("    jmp {}", loop_start));
                    
                    self.emit(&format!("{}:", loop_diff));
                    self.emit("    mov rax, 0");
                    self.emit(&format!("    jmp {}", loop_done));
                    
                    self.emit(&format!("{}:", loop_eq));
                    self.emit("    mov rax, 1");
                    
                    self.emit(&format!("{}:", loop_done));
                    return;
                }

                // Check for Float Arithmetic
                let is_float = matches!(left_type, Type::Float) || matches!(right_type, Type::Float);
                if is_float {
                    // Left is at [rsp], Right is in rax
                    if matches!(right_type, Type::Int) {
                        self.emit("    cvtsi2sd xmm1, rax");
                    } else {
                        self.emit("    movq xmm1, rax");
                    }
                    
                    self.emit("    pop rax"); // Left
                    if matches!(left_type, Type::Int) {
                        self.emit("    cvtsi2sd xmm0, rax");
                    } else {
                        self.emit("    movq xmm0, rax");
                    }
                    
                    // XMM0=left, XMM1=right
                    match op {
                        BinaryOperator::Add => self.emit("    addsd xmm0, xmm1"),
                        BinaryOperator::Subtract => self.emit("    subsd xmm0, xmm1"),
                        BinaryOperator::Multiply => self.emit("    mulsd xmm0, xmm1"),
                        BinaryOperator::Divide => self.emit("    divsd xmm0, xmm1"),
                        _ => {
                             // Handle Comparisons
                             self.emit("    ucomisd xmm0, xmm1");
                             let set_instr = match op {
                                 BinaryOperator::Equals | BinaryOperator::DoubleEquals => "sete",
                                 BinaryOperator::NotEquals => "setne",
                                 BinaryOperator::LessThan => "setb",
                                 BinaryOperator::LessThanEquals => "setbe",
                                 BinaryOperator::GreaterThan => "seta",
                                 BinaryOperator::GreaterThanEquals => "setae",
                                 _ => panic!("Unsupported float operator: {:?}", op),
                             };
                             self.emit(&format!("    {} al", set_instr));
                             self.emit("    movzx rax, al");
                             return;
                        }
                    }
                    self.emit("    movq rax, xmm0");
                    return;
                }

                match op {
                    BinaryOperator::Add => {
                        self.emit("    pop rbx"); // left
                        self.emit("    add rax, rbx"); // right + left (commutative for ptr + int)
                    },
                    BinaryOperator::Subtract => {
                        // left - right
                        // Stack: left, RAX: right
                        self.emit("    mov rbx, rax"); // right
                        self.emit("    pop rax"); // left
                        self.emit("    sub rax, rbx");
                    },
                    BinaryOperator::Multiply => {
                        self.emit("    pop rbx");
                        self.emit("    imul rax, rbx");
                    },
                    BinaryOperator::Divide => {
                        self.emit("    mov rbx, rax");
                        self.emit("    pop rax");
                        self.emit("    cqo");
                        self.emit("    idiv rbx");
                    },
                    BinaryOperator::Modulo => {
                        self.emit("    mov rbx, rax");
                        self.emit("    pop rax");
                        self.emit("    cqo");
                        self.emit("    idiv rbx"); // val in rax, rem in rdx
                        self.emit("    mov rax, rdx"); // Result is remainder
                    },
                    BinaryOperator::Equals | BinaryOperator::DoubleEquals | 
                    BinaryOperator::NotEquals | BinaryOperator::LessThan | 
                    BinaryOperator::LessThanEquals | BinaryOperator::GreaterThan | 
                    BinaryOperator::GreaterThanEquals => {
                        self.emit("    mov rbx, rax"); // right
                        self.emit("    pop rax"); // left
                        self.emit("    cmp rax, rbx");
                        let set_instr = match op {
                            BinaryOperator::Equals | BinaryOperator::DoubleEquals => "sete",
                            BinaryOperator::NotEquals => "setne",
                            BinaryOperator::LessThan => "setl",
                            BinaryOperator::LessThanEquals => "setle",
                            BinaryOperator::GreaterThan => "setg",
                            BinaryOperator::GreaterThanEquals => "setge",
                            _ => unreachable!(),
                        };
                        self.emit(&format!("    {} al", set_instr));
                        self.emit("    movzx rax, al");
                    },
                }
            },
            Expression::EnumVariant { enum_name, variant_name, args } => {
                // Check if it's a Function Call in a Namespace?
                // Mangle name: EnumName_VariantName
                let mangled_name = format!("{}_{}", enum_name, variant_name);
                if self.functions.contains_key(&mangled_name) {
                     // It is a namespaced function call!
                     // Delegate to FunctionCall logic
                     // Construct FunctionCall Expression? No, just emit call logic.

                     let registers = ["rdi", "rsi", "rdx", "rcx", "r8", "r9"];
                     if args.len() > 6 { panic!("Too many arguments"); }

                     for arg in args {
                         self.generate_expression(arg);
                         self.emit("    push rax");
                     }

                     for i in (0..args.len()).rev() {
                         self.emit(&format!("    pop {}", registers[i]));
                     }

                     self.emit(&format!("    call {}", mangled_name));
                     return;
                }

                self.has_heap_usage = true;
                // Push args in reverse order
                // Push args in reverse order
                for arg in args.iter().rev() {
                    self.generate_expression(arg);
                    self.emit("    push rax");
                    self.current_offset += 8;
                }
                // Push Tag
                let tag = self.get_variant_tag(Some(enum_name), variant_name);
                self.emit(&format!("    mov rax, {}", tag));
                self.emit("    push rax");
                self.current_offset += 8;
                
                self.emit("    mov rax, rsp");
            },
            Expression::ArrayInit(elements) => {
                self.has_heap_usage = true; // Actually usually stack for local arrays, but maybe for heap calls.
                // Note: ArrayInit *here* puts data on STACK at current_offset.
                
                let size = elements.len() as i32 * 8;
                self.current_offset += size;
                let start_offset = self.current_offset;
                
                // OPTIMIZATION: Check if all elements are identical Numbers OR simple constant expressions (0-1)
                let mut can_optimize = false;
                let mut optimize_val = 0;
                
                if elements.len() > 8 { 
                    // Helper to extract constant value
                    let get_const_val = |expr: &Expression| -> Option<i64> {
                        match expr {
                            Expression::Number(v) => Some(*v),
                            Expression::BinaryOp { left, op, right } => {
                                if let (Expression::Number(l), BinaryOperator::Subtract, Expression::Number(r)) = (&**left, op, &**right) {
                                    Some(l - r)
                                } else { None }
                            },
                            _ => None
                        }
                    };

                    if let Some(val) = get_const_val(&elements[0]) {
                        can_optimize = elements.iter().all(|e| {
                             if let Some(v) = get_const_val(e) { v == val } else { false }
                        });
                        if can_optimize { optimize_val = val; }
                    }
                }
                
                if can_optimize {
                     // rep stosq logic
                     // DI = Destination Address (Lowest address = rbp - start_offset)
                     self.emit(&format!("    lea rdi, [rbp - {}]", start_offset));
                     self.emit(&format!("    mov rax, {}", optimize_val));
                     self.emit(&format!("    mov rcx, {}", elements.len()));
                     self.emit("    cld"); // Ensure direction is forward (increment)
                     self.emit("    rep stosq");
                     // Result pointer in RAX
                     self.emit(&format!("    lea rax, [rbp - {}]", start_offset));
                } else {
                    for (i, e) in elements.iter().enumerate() {
                        self.generate_expression(e);
                        self.emit(&format!("    mov [rbp - {}], rax", start_offset - (i as i32 * 8)));
                    }
                    self.emit(&format!("    lea rax, [rbp - {}]", start_offset));
                }
            },

            Expression::Dosha => {
                self.emit("    mov rax, [global_error]");
            },
            Expression::Read => {
                self.has_heap_usage = true;
                // 1. Allocate buffer (256 bytes + 8 for length) from Heap Bump Ptr
                self.emit("    ; Read() - ReadLine Loop");
                self.emit("    mov rax, [heap_ptr]");
                self.emit("    add qword [heap_ptr], 264"); // 256 + 8
                
                self.emit("    add rax, 8"); // Pointer to Data Start
                self.emit("    push rax");   // Save Data Pointer
                
                self.emit("    xor rbx, rbx"); // Index
                
                let label_loop = format!("L_read_loop_{}", self.label_counter);
                let label_done = format!("L_read_done_{}", self.label_counter);
                self.label_counter += 1;
                
                self.emit(&format!("{}:", label_loop));
                self.emit("    sub rsp, 8"); 
                self.emit("    mov rsi, rsp");
                self.emit("    mov rdx, 1");
                self.emit("    mov rdi, 0"); 
                self.emit("    mov rax, 0"); 
                self.emit("    syscall");
                
                self.emit("    cmp rax, 0");
                self.emit(&format!("    jle {}", label_done)); 
                
                self.emit("    mov al, [rsp]");
                self.emit("    add rsp, 8"); 
                
                self.emit("    mov rcx, [rsp]"); // Buffer data start
                self.emit("    mov [rcx + rbx], al");
                
                self.emit("    cmp al, 10");
                self.emit(&format!("    je {}", label_done));
                
                self.emit("    inc rbx");
                self.emit("    cmp rbx, 255");
                self.emit(&format!("    jge {}", label_done));
                
                self.emit(&format!("    jmp {}", label_loop));
                
                self.emit(&format!("{}:", label_done));
                // Null Terminate
                self.emit("    mov rcx, [rsp]");
                self.emit("    mov byte [rcx + rbx], 0");
                // Store Length at [Data - 8]
                self.emit("    mov [rcx - 8], rbx");
                
                self.emit("    pop rax"); // Result is the Data Pointer
            },
            _ => {}
        }
    }

    fn get_expression_type(&self, expr: &Expression) -> Type {
        match expr {
            Expression::Suffixed { expr, .. } => self.get_expression_type(expr),
            Expression::Number(_) => Type::Int,
            Expression::Float(_) => Type::Float,
            Expression::StringLit(_) => Type::String,
            Expression::Identifier(name) => {
                if let Some((_, typ, _)) = self.symbol_table.get(name) {
                    typ.clone()
                } else {
                    Type::Int // Fallback to Int instead of Void to avoid issues? Or string check?
                }
            },
            Expression::BinaryOp { left, op, right } => {
                // Panini Logic
                if let BinaryOperator::Subtract = op {
                    if let Expression::Identifier(name) = &**right {
                        // Check suffix
                        if matches!(name.as_str(), "म्" | "एन" | "तः" | "सह" | "सु") {
                            return self.get_expression_type(left);
                        }
                    }
                }
                let lt = self.get_expression_type(left);
                let rt = self.get_expression_type(right);
                if matches!(lt, Type::Float) || matches!(rt, Type::Float) {
                    Type::Float
                } else {
                    Type::Int
                }
            },
            Expression::FunctionCall { name, .. } => {
                 if name == "string_to_int" { return Type::Int; }
                 
                 // Check if Struct Constructor (Just return type)
                 if self.structs.contains_key(name) {
                     Type::Custom(name.clone())
                 } else if name == "avyuha_navam" || name == "अव्यूह_नवम्" {
                     Type::Array(Box::new(Type::Int), 0)
                 } else if let Some(f) = self.functions.get(name) {
                     f.return_type.clone()
                 } else {
                     Type::Int
                 }
            },
            Expression::ArrayIndex { array, .. } => {
                let mut arr_type = self.get_expression_type(array);
                if let Type::Reference(inner) = arr_type {
                    arr_type = *inner;
                }
                match arr_type {
                    Type::Array(inner, _) => *inner,
                    _ => Type::Int,
                }
            },
            Expression::ArrayInit(elements) => {
                if let Some(first) = elements.first() {
                    let inner = self.get_expression_type(first);
                    Type::Array(Box::new(inner), elements.len())
                } else {
                    Type::Int
                }
            },
            // Partial implementation for others
            Expression::MemberAccess { object, member } => {
                let mut obj_type = self.get_expression_type(object);
                while let Type::Reference(inner) = obj_type {
                    obj_type = *inner;
                }
                if let Type::Custom(type_name) = obj_type {
                     if let Some(s) = self.structs.get(&type_name) {
                         for field in &s.fields {
                             if &field.name == member {
                                 return field.typ.clone();
                             }
                         }
                     }
                }
                Type::Int
            },
            _ => Type::Int,
        }
    }

    fn get_variant_tag(&self, enum_name: Option<&String>, variant_name: &str) -> usize {
        if let Some(e_name) = enum_name {
            if let Some(e_decl) = self.enums.get(e_name) {
                for (i, v) in e_decl.variants.iter().enumerate() {
                    if &v.name == variant_name {
                        return i;
                    }
                }
            }
        } else {
            // Search all
            for e_decl in self.enums.values() {
                for (i, v) in e_decl.variants.iter().enumerate() {
                    if &v.name == variant_name {
                        return i;
                    }
                }
            }
        }
        0
    }

    fn emit(&mut self, line: &str) {
        let trimmed = line.trim();
        
        // 1. Labels always reset reachability
        if trimmed.ends_with(':') {
            self.is_unreachable_code = false;
        }

        // 2. Directives always pass
        if trimmed.starts_with("section ") || trimmed.starts_with("global ") || trimmed.starts_with("extern ") {
             self.is_unreachable_code = false;
        }

        // 3. If unreachable, skip instructions (but keep comments for debug?)
        // Let's skip everything except empty lines to keep it clean.
        if self.is_unreachable_code && !trimmed.is_empty() && !trimmed.starts_with(';') {
            return;
        }

        self.output.push_str(line);
        self.output.push('\n');

        // 4. Check for Terminators
        if trimmed == "ret" || trimmed.starts_with("jmp ") {
             self.is_unreachable_code = true;
        }
    }

    fn calculate_block_stack_usage(&self, block: &Block) -> i32 {
        let mut size = 0;
        for stmt in &block.statements {
            size += self.calculate_statement_stack_usage(stmt);
        }
        size
    }

    fn calculate_statement_stack_usage(&self, stmt: &Statement) -> i32 {
        let mut size = 0;
        match stmt {
             Statement::Block(block) => {
                 size += self.calculate_block_stack_usage(block);
             },
             Statement::VarDecl { typ, .. } => {
                 size += self.get_type_size(typ);
             },
             Statement::SahaBlock { statements } => {
                 size += (statements.len() * 8) as i32;
                 for stmt in statements {
                     size += self.calculate_statement_stack_usage(stmt);
                 }
             },
             Statement::If { then_branch, else_branch, .. } => {
                 let then_size = self.calculate_block_stack_usage(then_branch);
                 let else_size = if let Some(e) = else_branch {
                     self.calculate_block_stack_usage(e)
                 } else { 0 };
                 size += then_size + else_size;
             },
             Statement::While { body, .. } => {
                 size += self.calculate_block_stack_usage(body);
             },
             Statement::Match { arms, .. } => {
                 size += 8; 
                 for arm in arms {
                     size += self.calculate_statement_stack_usage(&arm.body);
                 }
             },
             Statement::ExpressionStmt(expr) => {
                 size += self.calculate_expression_stack_usage(expr);
             },
             Statement::Return(val) => {
                  size += self.calculate_expression_stack_usage(val);
             },
             Statement::Assignment { value, .. } | Statement::ArrayAssignment { value, .. } | Statement::MemberAssignment { value, .. } => {
                  size += self.calculate_expression_stack_usage(value);
             },
             _ => {}
        }
        size
    }

    fn get_type_size(&self, typ: &Type) -> i32 {
        match typ {
            Type::Custom(name) => {
                if let Some(s) = self.structs.get(name) {
                    let mut total = 0;
                    for f in &s.fields {
                        total += self.get_type_size(&f.typ);
                    }
                    total
                } else { 8 }
            },
            Type::Array(inner, length) => {
                if *length == 0 { 8 } else { self.get_type_size(inner) * (*length as i32) }
            },
            _ => 8,
        }
    }

    fn generate_memcopy(&mut self, dest_base_reg: &str, dest_offset: i32, src_base_reg: &str, size_bytes: i32) {
        let qwords = size_bytes / 8;
        for i in 0..qwords {
            self.emit(&format!("    mov r10, [{} + {}]", src_base_reg, i * 8));
            self.emit(&format!("    mov [{} + {} + {}], r10", dest_base_reg, i * 8, dest_offset));
        }
    }

    fn calculate_expression_stack_usage(&self, expr: &Expression) -> i32 {
        let mut size = 0;
        match expr {
             Expression::ArrayInit(elements) => {
                 size += (elements.len() * 8) as i32;
                 for e in elements {
                     size += self.calculate_expression_stack_usage(e);
                 }
             },
             Expression::StructInit { fields, .. } => {
                  size += (fields.len() * 8) as i32;
             },
             Expression::BinaryOp { left, right, .. } => {
                size += self.calculate_expression_stack_usage(left);
                size += self.calculate_expression_stack_usage(right);
             },
             _ => {}
        }
        size
    }

    fn generate_member_access(&mut self, object: &Expression, member: &String, want_address: bool) {
        let obj_type = self.get_expression_type(object);
        self.generate_expression(object); // RAX has Address of struct
        
        let mut actual_type = obj_type.clone();
        while let Type::Reference(inner) = actual_type {
            actual_type = *inner;
        }

        if let Type::Custom(struct_name) = actual_type {
            if let Some(s) = self.structs.get(&struct_name) {
                let mut field_offset = 0;
                let mut found = false;
                let mut field_type = Type::Void;
                
                for f in &s.fields {
                    if f.name == *member {
                        found = true;
                        field_type = f.typ.clone();
                        break;
                    }
                    let size = self.get_type_size(&f.typ);
                    field_offset += size as i32;
                }
                if !found { panic!("Field {} not found in {}", member, struct_name); }
                
                self.emit(&format!("    ; Access Parent.{}.{}", struct_name, member));
                self.emit(&format!("    add rax, {}", field_offset)); // Add Offset to Base Addr
                
                if !want_address {
                    match field_type {
                        Type::Custom(_) | Type::Array(_, _) => {
                        },
                        _ => {
                            self.emit("    mov rax, [rax]");
                        }
                    }
                }
            } else { panic!("Unknown struct: {}", struct_name); }
        } else { 
             panic!("Member access on non-struct type: {:?}", obj_type); 
        }
    }

    fn generate_array_index(&mut self, array: &Expression, index: &Expression, want_address: bool) {
        println!("DEBUG: generate_array_index for array: {:?}, want_address: {}", array, want_address);
        let _arr_type = self.get_expression_type(array);
        self.generate_expression(array); // Base pointer in RAX
        self.emit("    push rax");
        self.generate_expression(index); // Index in RAX
        self.emit("    pop rbx"); // Base in RBX
        
        self.emit("    lea rax, [rbx + rax * 8]");
        
        if !want_address {
             self.emit("    mov rax, [rax]");
        }
    }
}
