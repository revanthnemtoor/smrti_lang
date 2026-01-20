use crate::ast::*;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
enum VarState {
    Owned(Type),    // Variable holds value of Type
    Moved(Type),    // Value moved out (cannot use)
}

pub struct OwnershipChecker {
    // Map variable name -> State
    scopes: Vec<HashMap<String, VarState>>,
    pub structs: HashMap<String, StructDecl>,
    pub enums: HashMap<String, EnumDecl>,
    pub functions: HashMap<String, Function>,
    pub errors: Vec<String>,
}

impl OwnershipChecker {
    pub fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()], // Global/Top scope
            structs: HashMap::new(),
            enums: HashMap::new(),
            functions: HashMap::new(),
            errors: Vec::new(),
        }
    }

    fn enter_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn exit_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare_var(&mut self, name: &str, typ: Type) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), VarState::Owned(typ));
        }
    }

    fn get_var_state(&self, name: &str) -> Option<&VarState> {
        // Look from inner to outer scope
        for scope in self.scopes.iter().rev() {
            if let Some(state) = scope.get(name) {
                return Some(state);
            }
        }
        None
    }

    fn move_var(&mut self, name: &str) {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(state) = scope.get(name) {
                 match state {
                     VarState::Owned(typ) => {
                         // Check if Copy
                         if should_copy(typ) {
                             return; // Don't move
                         }
                         // Else Move
                         let t = typ.clone(); // Clone type to store in Moved
                         scope.insert(name.to_string(), VarState::Moved(t));
                         return;
                     },
                     _ => return,
                 }
            }
        }
    }


    pub fn check_program(&mut self, program: &mut Program) {
        for s in &program.structs {
            self.structs.insert(s.name.clone(), s.clone());
        }
        for e in &program.enums {
            self.enums.insert(e.name.clone(), e.clone());
        }

        // Register Namespace contents
        for ns in &program.namespaces {
            for s in &ns.structs {
                self.structs.insert(s.name.clone(), s.clone());
            }
            for e in &ns.enums {
                self.enums.insert(e.name.clone(), e.clone());
            }
        }

        for global in &program.globals {
            if let Statement::VarDecl { name, typ, value } = global {
                // Infer type for checker validation if needed?
                // For now, assume explicit type or infer simple.
                // We should really check expression too, but skipping for prototype speed.
                // Just register name.
                let actual_type = if *typ == Type::Infer {
                    // Quick hack inference for numbers
                    match value {
                        Expression::Number(_) => Type::Int,
                        Expression::Float(_) => Type::Float,
                         Expression::StringLit(_) => Type::String,
                        _ => Type::Int
                    }
                } else {
                    typ.clone()
                };
                self.declare_var(name, actual_type);
            }
        }

        for func in &mut program.functions {
            self.functions.insert(func.name.clone(), func.clone());
        }

        // Register Namespace functions
        for ns in &mut program.namespaces {
             for func in &mut ns.functions {
                 self.functions.insert(func.name.clone(), func.clone());
             }
        }

        for func in &mut program.functions {
            self.check_function(func);
        }

        // Check Namespace functions
        for ns in &mut program.namespaces {
             for func in &mut ns.functions {
                 self.check_function(func);
             }
        }
    }

    fn check_function(&mut self, func: &mut Function) {
        self.enter_scope();
        // Args are owned
        for arg in &func.args {
            self.declare_var(&arg.name, arg.typ.clone());
        }

        self.check_block(&mut func.body);
        self.exit_scope();
    }

    fn check_block(&mut self, block: &mut Block) {
        for stmt in &mut block.statements {
            self.check_statement(stmt);
        }
    }

    fn check_statement(&mut self, stmt: &mut Statement) {
        match stmt {
            Statement::VarDecl { name, typ, value } => {
                self.check_expression(value); // RHS evaluated first
                
                let declared_type = if *typ == Type::Infer {
                     // Infer type from value !
                     // Since check_expression doesn't return type, we need a helper or just trust for now.
                     // But wait, check_expression modifies state (e.g. moves).
                     // We need to know the type to store in `scopes`.
                     // Since we don't have a full type-checker helper that returns type, 
                     // we have to inspect `value`.
                     self.infer_expression_type(value)
                } else {
                    typ.clone()
                };

                self.declare_var(name, declared_type);
            },
            Statement::Assignment { name, value } => {
                self.check_expression(value);
                // Assignment re-initializes? 
                // In Rust, x = y; moves y. x becomes Owned.
                // If x was moved, it's now valid again? Yes.
                
                // Check if target exists
                if self.get_var_state(name).is_some() {
                    // Reset to Owned, but in the correct scope.
                    // Simplified: just declare again (shadow logic/overwrite) 
                    // or find and update.
                     for scope in self.scopes.iter_mut().rev() {
                        if let Some(state) = scope.get(name) {
                            // Extract type from current state (Owned or Moved)
                            let typ = match state {
                                VarState::Owned(t) => t.clone(),
                                VarState::Moved(t) => t.clone(),
                            };
                            scope.insert(name.to_string(), VarState::Owned(typ));
                            break;
                        }
                    }
                } else {
                     self.errors.push(format!("Assignment to undefined variable: {}", name));
                }
            },
            Statement::ExpressionStmt(expr) => {
                self.check_expression(expr);
            },
            Statement::If { condition, then_branch, else_branch } => {
                self.check_expression(condition);
                
                // Branches have their own scopes
                // BUT moves in branches affect parent scope? 
                // Rust Example: if true { drop(x) } -> x is moved conditionally? 
                // This is hard. "Maybe Moved".
                // For this prototype:
                // We will treat branches as separate scopes for declaration, 
                // but MOVES propagate?
                // Let's keep it simple: Blocks enter scopes.
                
                self.enter_scope();
                self.check_block(then_branch);
                self.exit_scope(); // Vars declared inside die here. 
                // But if 'x' from outer scope was moved inside, it stays moved?
                // Our simple implementation does not rollback state on scope exit (except dropping locals).
                // So if we Move outer var inside block, it remains moved. This is correct for Must-Move.
                // Tracking conditional move errors is advanced. skipping for now.
                
                if let Some(else_b) = else_branch {
                    self.enter_scope();
                    self.check_block(else_b);
                    self.exit_scope();
                }
            },
            Statement::While { condition, body } => {
                self.check_expression(condition);
                self.enter_scope();
                self.check_block(body);
                self.exit_scope();
            },
            Statement::RangeLoop { variable, start, end, body } => {
                self.check_expression(start);
                let start_type = self.infer_expression_type(start);
                if start_type != Type::Int {
                    self.errors.push(format!("Range loop start must be Int, got {:?}", start_type));
                }

                self.check_expression(end);
                let end_type = self.infer_expression_type(end);
                if end_type != Type::Int {
                    self.errors.push(format!("Range loop end must be Int, got {:?}", end_type));
                }

                self.enter_scope();
                self.declare_var(variable, Type::Int);
                self.check_block(body);
                self.exit_scope();
            },
            Statement::Match { target, arms } => {
                self.check_expression(target);
                for arm in arms {
                    self.enter_scope();
                    match &mut arm.pattern {
                        MatchPattern::Literal(expr) => {
                            self.check_expression(expr);
                        },
                        MatchPattern::Underscore => {},
                        MatchPattern::Variant { enum_name, variant_name, bindings } => {
                            // Find the enum and variant to get types
                            // If enum_name is None, we'd need to lookup variant globally (not implemented yet)
                            // For now, assume we'd have enough info or simple inference.
                            // Let's look for any enum that has this variant.
                            let mut found_types = None;
                            if let Some(e_name) = enum_name {
                                if let Some(e_decl) = self.enums.get(e_name) {
                                    for v in &e_decl.variants {
                                        if v.name == *variant_name {
                                            found_types = Some(v.types.clone());
                                            break;
                                        }
                                    }
                                }
                            } else {
                                // Search all enums
                                for e_decl in self.enums.values() {
                                    for v in &e_decl.variants {
                                        if v.name == *variant_name {
                                            found_types = Some(v.types.clone());
                                            break;
                                        }
                                    }
                                    if found_types.is_some() { break; }
                                }
                            }

                            if let Some(types) = found_types {
                                if types.len() == bindings.len() {
                                    for (i, b_name) in bindings.iter().enumerate() {
                                        self.declare_var(b_name, types[i].clone());
                                    }
                                } else {
                                    self.errors.push(format!("Variant {} expects {} arguments, got {}", variant_name, types.len(), bindings.len()));
                                }
                            } else {
                                self.errors.push(format!("Unknown variant: {}", variant_name));
                            }
                        }
                    }
                    self.check_statement(&mut arm.body);
                    self.exit_scope();
                }
            },
            Statement::Return(expr) => {
                self.check_expression(expr);
            },
            Statement::ArrayAssignment { array, index, value } => {
                if let Some(state) = self.get_var_state(array) {
                    match state {
                        VarState::Owned(t) => {
                            if let Type::Array(_, _) = t {
                                self.check_expression(index);
                                self.check_expression(value);
                            } else if let Type::Reference(inner) = t {
                                if let Type::Array(_, _) = **inner {
                                    self.check_expression(index);
                                    self.check_expression(value);
                                } else if matches!(**inner, Type::Int | Type::Float) {
                                    // ALLOW indexing on Reference(Int/Float) as a pointer/array
                                    self.check_expression(index);
                                    self.check_expression(value);
                                } else {
                                    self.errors.push(format!("Variable {} is not an array (Type: {:?})", array, t));
                                }
                            } else {
                                self.errors.push(format!("Variable {} is not an array (Type: {:?})", array, t));
                            }
                        },
                        VarState::Moved(_) => self.errors.push(format!("Use of moved variable: {}", array)),
                    }
                } else {
                    self.errors.push(format!("Use of undefined variable: {}", array));
                }
            },
            Statement::Block(block) => {
                self.enter_scope();
                self.check_block(block);
                self.exit_scope();
            },
            Statement::Break => {
                // Should check if inside loop, but skip for now
            },
            Statement::Continue => {
                // TODO: Check if inside loop?
            },
            Statement::MemberAssignment { object, member, value } => {
                // 1. Check object
                let struct_name = if let Some(state) = self.get_var_state(object) {
                    match state {
                        VarState::Owned(t) => {
                             let mut actual_type = t;
                             // Recursively unwrap references
                             while let Type::Reference(inner) = actual_type {
                                 actual_type = &**inner;
                             }
                             if let Type::Custom(name) = actual_type {
                                 name.clone()
                             } else {
                                  self.errors.push(format!("Variable {} is not a struct (Type: {:?})", object, state));
                                  return;
                             }
                        },
                        VarState::Moved(_) => {
                            self.errors.push(format!("Assigning to member of moved variable: {}", object));
                            return;
                        },
                    }
                } else {
                    self.errors.push(format!("Use of undefined variable: {}", object));
                    return;
                };
                
                // 2. Check Member and Type
                if let Some(s) = self.structs.get(&struct_name) {
                    let field_type = s.fields.iter().find(|f| f.name == *member).map(|f| f.typ.clone());
                    
                    if let Some(_ft) = field_type {
                        // TODO: Check value type matches field type
                        // self.check_expression_type(value, &ft); // if we had that helper
                        self.check_expression(value);
                    } else {
                         self.errors.push(format!("Field {} not found in struct {}", member, struct_name));
                    }
                } else {
                    self.errors.push(format!("Unknown struct type: {}", struct_name));
                }
            },
            Statement::SahaBlock { statements } => {
                // Check parallel tasks. 
                // Each task is independent? Or shared scope?
                // Saha implies shared memory.
                // We check them sequentially for correctness, but logic is parallel.
                self.enter_scope();
                for stmt in statements {
                    self.check_statement(stmt);
                }
                self.exit_scope();
            }
        }
    }

    fn check_expression(&mut self, expr: &mut Expression) {
        self.check_expression_param(expr, true);
    }

    fn check_expression_param(&mut self, expr: &mut Expression, should_move: bool) {
        match expr {
            Expression::Identifier(name) => {
                // Usage of variable
                match self.get_var_state(name) {
                    Some(VarState::Owned(_)) => {
                        // Logic moved to move_var (check Copy)
                        if should_move {
                             self.move_var(name);
                        }
                    },
                    Some(VarState::Moved(_)) => {
                        self.errors.push(format!("Use of moved value: {}", name));
                    },
                    None => {
                        // Check if it's a known variant name (global lookup)
                        if self.enums.values().any(|e| e.variants.iter().any(|v| &v.name == name)) {
                            return;
                        }
                        self.errors.push(format!("Use of undefined variable: {}", name));
                    },

                }
            },
            Expression::BinaryOp { left, op, right } => {
                // If Equals, we treat operands as borrowed (for Strings/Structs)
                // If Equals, we treat operands as borrowed (for Strings/Structs)
                if matches!(op, BinaryOperator::Equals) {
                     self.check_expression_param(left, false);
                     self.check_expression_param(right, false);
                } else if matches!(op, BinaryOperator::Subtract) {
                     // Check for Panini Suffix "Var - Suffix"
                     // If Right is Identifier(m/ena/etc), ignore it.
                     let is_suffix = if let Expression::Identifier(name) = &**right {
                         matches!(name.as_str(), "म्" | "एन" | "तः" | "सह" | "सु")
                     } else {
                         false
                     };
                     
                     if is_suffix {
                         self.check_expression_param(left, true);
                         // Ignore right
                     } else {
                         self.check_expression_param(left, true);
                         self.check_expression_param(right, true);
                     }
                } else {
                    self.check_expression_param(left, true);
                    self.check_expression_param(right, true);
                }
            },
            Expression::FunctionCall { name, args } => {
                // 1. Separate Output (Dative) from Inputs
                let mut inputs = Vec::new();
                let mut output_target = None;
                
                // Take args to process
                let all_args = std::mem::take(args);
                for arg in all_args {
                     if let Expression::Suffixed { expr: _, vibhakti: VibhaktiCase::Dative } = &arg {
                         if output_target.is_some() { panic!("Function call cannot have multiple return targets (Dative args)"); }
                         // Unwrap suffix to get target Lvalue
                         output_target = Some(arg.clone()); 
                     } else {
                         inputs.push(arg);
                     }
                }
                
                // 2. Attempt Intention-Based Reordering (Free Word Order) on INPUTS
                // Use a block to limit the lifetime of the immutable borrow of self.functions
                let func_metadata = self.functions.get(name).map(|f| f.args.len());
                let mut final_args = Vec::new();

                if let Some(expected_args_count) = func_metadata {
                    let mut reordered_args = vec![None; expected_args_count];
                    let mut unmatched_args = Vec::new();

                    for arg in inputs {
                        let mut index = None;
                        if let Expression::Suffixed { ref vibhakti, .. } = arg {
                            index = match vibhakti {
                                VibhaktiCase::Accusative => Some(0),
                                VibhaktiCase::Instrumental => Some(1),
                                VibhaktiCase::Ablative => Some(2),
                                VibhaktiCase::Locative => Some(3),
                                _ => None,
                            };
                        }

                        if let Some(i) = index {
                            if i < reordered_args.len() {
                                if reordered_args[i].is_some() {
                                    panic!("Duplicate argument for Role Index {} (Vibhakti Collision)", i);
                                }
                                reordered_args[i] = Some(arg);
                            } else {
                                // Argument mapped to slot that doesn't exist in function?
                                // Still unmatched? Or Error?
                                // Treat as unmatched for now (might be extra arg error later).
                                unmatched_args.push(arg);
                            }
                        } else {
                            unmatched_args.push(arg);
                        }
                    }

                    // Fill remaining slots with unmatched positional args
                    let mut unmatched_iter = unmatched_args.into_iter();
                    for i in 0..reordered_args.len() {
                        if reordered_args[i].is_none() {
                            if let Some(arg) = unmatched_iter.next() {
                                reordered_args[i] = Some(arg);
                            }
                        }
                    }
                    
                    // Collect back into final_args
                    for opt in reordered_args {
                        if let Some(a) = opt {
                            final_args.push(a);
                        }
                    }
                    // Any leftover unmatched?
                    for a in unmatched_iter {
                        final_args.push(a);
                    }
                } else {
                    final_args = inputs;
                }

                // 3. Original ownership/exists checks for INPUTS
                for arg in &mut final_args {
                    // Check expression but override move semantics for Intrinsics
                    // If function name starts with "file_" or "net_", treat args as Borrows
                    if name.starts_with("file_") || name.starts_with("net_") {
                        // Check without consuming
                         self.check_expression_param(arg, false); 
                    } else {
                        self.check_expression(arg);
                    }
                }
                
                // 4. Validate Output Target
                if let Some(target_suffixed) = output_target {
                    if let Expression::Suffixed { expr: target, .. } = &target_suffixed {
                        match **target {
                             Expression::Identifier(_) | Expression::ArrayIndex{..} | Expression::MemberAccess{..} => {
                                 // Valid LValue
                                 // TODO: Check Type Compatibility with Function Return
                             },
                             _ => panic!("Return target must be a variable/lvalue"),
                        }
                    }
                    // Append Dative Target back to args so Codegen sees it
                    final_args.push(target_suffixed);
                }
                
                // Update AST
                *args = final_args;
            },
            Expression::StructInit { fields, .. } => {
                for field_expr in fields {
                    self.check_expression(field_expr);
                }
            },
            Expression::MemberAccess { object, member } => {
                // For member access, we check if the object is available
                // but we don't necessarily MOVE it if we're just reading a field.
                if let Expression::Identifier(name) = &**object {
                    if let Some(e_decl) = self.enums.get(name) {
                        // Static enum access. Check if variant exists.
                        if e_decl.variants.iter().any(|v| &v.name == member) {
                            return;
                        } else {
                            self.errors.push(format!("Variant {} not found in enum {}", member, name));
                            return;
                        }
                    }
                    match self.get_var_state(name) {
                        Some(VarState::Owned(t)) => {
                             let mut actual_type = t;
                             // Recursively unwrap references
                             while let Type::Reference(inner) = actual_type {
                                 actual_type = &**inner;
                             }
                             
                             if let Type::Custom(s_name) = actual_type {
                                 // Check field existence
                                 if let Some(s) = self.structs.get(s_name) {
                                     if !s.fields.iter().any(|f| &f.name == member) {
                                         self.errors.push(format!("Field {} does not exist on struct {}", member, s_name));
                                     }
                                 }
                             } else {
                                  println!("DEBUG: Match FAILED. actual_type is: {:?}", actual_type);
                                  self.errors.push(format!("Variable {} is not a struct (Type: {:?})", name, t));
                             }
                        },
                        Some(VarState::Moved(_)) => {
                            self.errors.push(format!("Use of member of moved value: {}", name));
                        },
                        None => {
                             self.errors.push(format!("Use of undefined variable: {}", name));
                        },
                    }
                } else {
                    self.check_expression(object);
                }
            },
            Expression::EnumVariant { args, .. } => {
                for arg in args {
                    self.check_expression(arg);
                }
            },
            Expression::ArrayInit(elements) => {
                for e in elements {
                    self.check_expression(e);
                }
            },
             Expression::Dosha => {},
            Expression::ArrayIndex { array, index } => {
                if let Expression::Identifier(name) = &**array {
                    if let Some(state) = self.get_var_state(name) {
                        match state {
                            VarState::Owned(t) => {
                                if let Type::Array(_, _) = t {
                                    // Valid
                                } else if let Type::Reference(inner) = t {
                                    if let Type::Array(_, _) = **inner {
                                        // Valid
                                    } else if matches!(**inner, Type::Int | Type::Float) {
                                        // ALLOW indexing on Reference(Int/Float)
                                    } else {
                                        self.errors.push(format!("Variable {} is not an array", name));
                                    }
                                } else {
                                     self.errors.push(format!("Variable {} is not an array", name));
                                }
                            },
                            VarState::Moved(_) => {
                                self.errors.push(format!("Use of moved array: {}", name));
                            },
                        }
                    } else {
                        self.errors.push(format!("Use of undefined variable: {}", name));
                    }
                } else {
                    self.check_expression(array);
                }
                self.check_expression(index);
            },
            Expression::Read => {},
             Expression::Suffixed { expr: inner, vibhakti } => {
                 if matches!(vibhakti, VibhaktiCase::Genitive) {
                     self.check_expression_param(inner, false);
                 } else {
                     self.check_expression(inner);
                 }
             },
            _ => {}
        }
    }

    fn infer_expression_type(&self, expr: &Expression) -> Type {
        match expr {
            Expression::Number(_) => Type::Int,
            Expression::Float(_) => Type::Float,
            Expression::StringLit(_) => Type::String,
            Expression::Identifier(name) => {
                if let Some(state) = self.get_var_state(name) {
                    match state {
                        VarState::Owned(t) => t.clone(),
                        VarState::Moved(t) => t.clone(),
                    }
                } else if self.enums.contains_key(name) {
                     Type::Custom(name.clone())
                } else {
                     Type::Void 
                }
            },
            Expression::BinaryOp { left, op, right } => {
                 // Check Panini Suffix Logic
                 if matches!(op, BinaryOperator::Subtract) {
                     if let Expression::Identifier(name) = &**right {
                         if matches!(name.as_str(), "म्" | "एन" | "तः" | "सह" | "सु") {
                             return self.infer_expression_type(left);
                         }
                     }
                 }
                 let lt = self.infer_expression_type(left);
                 let rt = self.infer_expression_type(right);

                 // String Concatenation Inference
                 if lt == Type::String && rt == Type::String && matches!(op, BinaryOperator::Add) {
                     return Type::String;
                 }

                 if lt == Type::Float || rt == Type::Float {
                     match op {
                         BinaryOperator::DoubleEquals | BinaryOperator::NotEquals | 
                         BinaryOperator::GreaterThan | BinaryOperator::LessThan |
                         BinaryOperator::GreaterThanEquals | BinaryOperator::LessThanEquals => Type::Int,
                         _ => Type::Float
                     }
                 } else {
                     Type::Int
                 }
            },
            Expression::StructInit { name, .. } => Type::Custom(name.clone()),
            Expression::EnumVariant { enum_name, .. } => Type::Custom(enum_name.clone()),
            Expression::FunctionCall { name, .. } => {
                if self.structs.contains_key(name) {
                    Type::Custom(name.clone())
                } else if name == "avyuha_navam" || name == "अव्यूह_नवम्" {
                    Type::Array(Box::new(Type::Int), 0)
                } else if let Some(func) = self.functions.get(name) {
                    func.return_type.clone()
                } else if name == "Read" || name == "पठ" || name == "Path" {
                    Type::String
                } else {
                    Type::Int // Default/Intrinsic or Unknown
                }
            },
            Expression::ArrayInit(elements) => {
                if let Some(first) = elements.first() {
                    let inner = self.infer_expression_type(first);
                    Type::Array(Box::new(inner), elements.len())
                } else {
                    Type::Void
                }
            },
             Expression::ArrayIndex { array, .. } => {
                let mut arr_type = self.infer_expression_type(array);
                if let Type::Reference(inner) = arr_type {
                    arr_type = *inner;
                }
                if let Type::Array(inner, _) = arr_type {
                    *inner
                } else {
                    Type::Void
                }
            },
             Expression::Read => Type::String,
             Expression::Dosha => Type::Int,
             Expression::MemberAccess { object, member } => {
                 let mut obj_type = self.infer_expression_type(object);
                 if let Type::Reference(inner) = obj_type {
                     obj_type = *inner;
                 }

                 if let Type::Custom(name) = obj_type {
                     if let Some(s) = self.structs.get(&name) {
                         for f in &s.fields {
                             if f.name == *member {
                                 return f.typ.clone();
                             }
                         }
                     }
                 } else if let Type::Void = obj_type {
                     // Maybe it's a Namespace Access (Static)?
                     if let Expression::Identifier(ns_name) = &**object {
                         // Check namespaces? We don't track them in Checker yet explicitly?
                         // We track functions.
                         // Checker assumes functions are global.
                         // But if we have Namespace_Func, we can return type if we find it.
                         // This part is tricky without a Namespace Table in Checker.
                         // For now, return Void or Int?
                     }
                 }
                 Type::Void
             },
             Expression::Await(expr) => self.infer_expression_type(expr),
             Expression::Suffixed { expr, .. } => self.infer_expression_type(expr),
        }
    }
}

fn should_copy(typ: &Type) -> bool {
    match typ {
        Type::Int | Type::Float | Type::Void | Type::String => true,
        Type::Custom(_) => false, // Structs move by default
        Type::Array(_, _) => false,
        Type::Reference(_) => true, // References (pointers) are Copy
        Type::Infer => false,
    }
}
