use std::collections::HashSet;
use std::rc::Rc;
use std::cell::RefCell;
use crate::ast::*;
use crate::lexer::{Lexer, Token, TokenType};

pub struct Parser<'a> {
    lexer: Lexer<'a>,
    current_token: Token,
    pub imported_files: Rc<RefCell<HashSet<String>>>,
}

impl<'a> Parser<'a> {
    pub fn new(mut lexer: Lexer<'a>) -> Self {
        let current_token = lexer.next_token();
        Self {
            lexer,
            current_token,
            imported_files: Rc::new(RefCell::new(HashSet::new())),
        }
    }

    pub fn with_imports(mut lexer: Lexer<'a>, imports: Rc<RefCell<HashSet<String>>>) -> Self {
        let current_token = lexer.next_token();
        Self {
            lexer,
            current_token,
            imported_files: imports,
        }
    }

    fn eat(&mut self, token_type: TokenType) {
        if std::mem::discriminant(&self.current_token.kind) == std::mem::discriminant(&token_type) {
            self.current_token = self.lexer.next_token();
        } else {
            // Very basic error reporting for prototype
            panic!("Expected {:?}, got {:?} at {}:{}", token_type, self.current_token.kind, self.current_token.line, self.current_token.column);
        }
    }

    fn peek_token(&self) -> Option<TokenType> {
        let mut clone = self.lexer.clone();
        Some(clone.next_token().kind)
    }

    pub fn parse_program(&mut self) -> Program {
        let mut functions = Vec::new();
        let mut structs = Vec::new();
        let mut enums = Vec::new();
        let mut globals = Vec::new();
        let mut namespaces = Vec::new();
        
        while self.current_token.kind != TokenType::EndOfFile {
            match self.current_token.kind {
                TokenType::KeywordKarma | TokenType::KeywordSutra => {
                   functions.push(self.parse_function());
                },
                TokenType::KeywordSanrachana => {
                    structs.push(self.parse_struct_decl());
                },
                TokenType::KeywordPrakar => {
                    enums.push(self.parse_enum_decl());
                },
                TokenType::KeywordKhanda => {
                    // Check if array type or Namespace
                    // "Khanda Name {" -> Namespace
                    // "Khanda[" -> Array Type (Not top level usually)
                    if self.peek_token() == Some(TokenType::LBracket) {
                         panic!("Unexpected array type at top level");
                    }
                    namespaces.push(self.parse_namespace());
                },
                TokenType::KeywordImport => {
                    self.parse_import(&mut functions, &mut structs, &mut enums, &mut globals);
                },
                TokenType::KeywordMan => {
                    globals.push(self.parse_var_decl());
                },
                _ => {
                     panic!("Unexpected token at toplevel: {:?}. Expected 'Karma', 'Sanrachana', 'Prakar', 'Aayat', 'Khanda', or 'Man'.", self.current_token.kind);
                }
            }
        }
        Program { functions, structs, enums, globals, namespaces }
    }

    fn parse_namespace(&mut self) -> NamespaceDecl {
        self.eat(TokenType::KeywordKhanda);
        let name = match &self.current_token.kind {
            TokenType::Identifier(s) => s.clone(),
            _ => panic!("Expected namespace name"),
        };
        self.eat(TokenType::Identifier("".to_string()));

        let mut functions = Vec::new();
        let mut structs = Vec::new();
        let mut enums = Vec::new();

        let end_token = if self.current_token.kind == TokenType::KeywordArambh {
            self.eat(TokenType::KeywordArambh);
            TokenType::KeywordSamapt
        } else {
            self.eat(TokenType::LBrace);
            TokenType::RBrace
        };

        while self.current_token.kind != end_token && self.current_token.kind != TokenType::EndOfFile {
             match self.current_token.kind {
                TokenType::KeywordKarma | TokenType::KeywordSutra => {
                   let mut func = self.parse_function();
                   // Mangle name: Namespace_Func
                   func.name = format!("{}_{}", name, func.name);
                   functions.push(func);
                },
                TokenType::KeywordSanrachana => {
                    let mut s = self.parse_struct_decl();
                    s.name = format!("{}_{}", name, s.name);
                    structs.push(s);
                },
                TokenType::KeywordPrakar => {
                    let mut e = self.parse_enum_decl();
                    e.name = format!("{}_{}", name, e.name);
                    enums.push(e);
                },
                _ => panic!("Only Functions, Structs, and Enums allowed in Namespace currently"),
             }
        }
        self.eat(end_token);

        NamespaceDecl { name, functions, structs, enums }
    }

    fn parse_import(&mut self, functions: &mut Vec<Function>, structs: &mut Vec<StructDecl>, enums: &mut Vec<EnumDecl>, globals: &mut Vec<Statement>) {
        self.eat(TokenType::KeywordImport);
        
        let path = if let TokenType::StringLit(s) = &self.current_token.kind {
            s.clone()
        } else {
            panic!("Expected file path string after 'आयात'");
        };
        self.eat(TokenType::StringLit("".to_string()));
        self.eat(TokenType::Purnaviram);
        
        // Canonicalize path (simple version)
        let abs_path = std::fs::canonicalize(&path).unwrap_or_else(|_| std::path::PathBuf::from(&path));
        println!("DEBUG: Reading file: {:?}", abs_path);
        let path_str = abs_path.to_string_lossy().to_string();

        if self.imported_files.borrow().contains(&path_str) {
            // println!("Already imported: {}", path_str);
            return;
        }
        self.imported_files.borrow_mut().insert(path_str.clone());

        // Read file
        println!("Importing: {}", path);
        let content = std::fs::read_to_string(&path).expect("Failed to read imported file");
        
        // Parse imported content
        let lexer = Lexer::new(&content);
        let mut parser = Parser::with_imports(lexer, Rc::clone(&self.imported_files));
        let program = parser.parse_program();
        
        // Merge ASTs
        functions.extend(program.functions);
        structs.extend(program.structs);
        enums.extend(program.enums);
        globals.extend(program.globals);
    }

    fn parse_function(&mut self) -> Function {
        // Eat Karma OR Sutra
        if self.current_token.kind == TokenType::KeywordSutra {
             self.eat(TokenType::KeywordSutra);
        } else {
             self.eat(TokenType::KeywordKarma);
        }
        
        // Name
         let name = match &self.current_token.kind {
             TokenType::Identifier(s) => {
                 let n = s.clone();
                 self.eat(TokenType::Identifier("".to_string()));
                 if n == "मुख्यम्" || n == "मुख्य" || n == "main" {
                     "Mukhyam".to_string()
                 } else {
                     n
                 }
             },
             _ => panic!("Expected function name"),
         };

        let args = if self.current_token.kind == TokenType::LParen {
             self.eat(TokenType::LParen);
             let a = self.parse_args();
             self.eat(TokenType::RParen);
             a
        } else {
             Vec::new() // No args for simple sutra
        };

        // Optional Return Type parsing ( -> Type OR Phalam Type? )
        // User didn't strictly specify function signature syntax, but existing was `-> Type`.
        // Let's stick to Arrow `->` for visual clarity, unless requested.
        // Or maybe `Phalam Type`?  "Karma Name(...) Phalam Type".
        // Let's assume `->` for now to minimize friction, or allow Phalam.
        // Let's check for Arrow OR Phalam.
        
        let return_type = if self.current_token.kind == TokenType::Arrow {
            self.eat(TokenType::Arrow);
            self.parse_type()
        } else if self.current_token.kind == TokenType::KeywordPhalam {
             self.eat(TokenType::KeywordPhalam);
             self.parse_type()
        } else {
            Type::Void
        };

        // Check for Colon (Panini++)
        if self.current_token.kind == TokenType::Colon {
            self.eat(TokenType::Colon);
        }

        let body = self.parse_block();

        Function {
            name,
            args,
            return_type,
            body
        }
    }

    fn parse_struct_decl(&mut self) -> StructDecl {
         self.eat(TokenType::KeywordSanrachana);
         
         let name = match &self.current_token.kind {
             TokenType::Identifier(s) => s.clone(),
             _ => panic!("Expected struct name"),
         };
         self.eat(TokenType::Identifier("".to_string()));
         
         // Struct Body (Fields)
         let mut fields = Vec::new();
         
         // Support { } OR Arambh..Samapt
         let end_token = if self.current_token.kind == TokenType::KeywordArambh {
             self.eat(TokenType::KeywordArambh);
             TokenType::KeywordSamapt
         } else {
             self.eat(TokenType::LBrace);
             TokenType::RBrace
         };

         while self.current_token.kind != end_token && self.current_token.kind != TokenType::EndOfFile {
             // Parse Field: name: Type .
             let field_name = match &self.current_token.kind {
                 TokenType::Identifier(s) => s.clone(),
                 _ => panic!("Expected field name"),
             };
             self.eat(TokenType::Identifier("".to_string()));
             
             self.eat(TokenType::Colon);
             let typ = self.parse_type();
             
             // Allow Comma or Purnaviram
             if self.current_token.kind == TokenType::Comma {
                 self.eat(TokenType::Comma);
             } else if self.current_token.kind == TokenType::Purnaviram {
                 self.eat(TokenType::Purnaviram);
             } 
             // Optional trailing checking if we allow newlines without separators? 
             // For now, strict Comma or Purnaviram.
             
             fields.push(FuncArg { name: field_name, typ }); // Reusing FuncArg
         }
         self.eat(end_token);
         
         StructDecl { name, fields }
    }

    fn parse_enum_decl(&mut self) -> EnumDecl {
        self.eat(TokenType::KeywordPrakar);
        
        let name = match &self.current_token.kind {
            TokenType::Identifier(s) => s.clone(),
            _ => panic!("Expected enum name"),
        };
        self.eat(TokenType::Identifier("".to_string()));
        
        let mut variants = Vec::new();
        
        let end_token = if self.current_token.kind == TokenType::KeywordArambh {
            self.eat(TokenType::KeywordArambh);
            TokenType::KeywordSamapt
        } else {
            self.eat(TokenType::LBrace);
            TokenType::RBrace
        };
        
        while self.current_token.kind != end_token && self.current_token.kind != TokenType::EndOfFile {
            let variant_name = match &self.current_token.kind {
                TokenType::Identifier(s) => s.clone(),
                _ => panic!("Expected variant name"),
            };
            self.eat(TokenType::Identifier("".to_string()));
            
            let mut types = Vec::new();
            if self.current_token.kind == TokenType::LParen {
                self.eat(TokenType::LParen);
                while self.current_token.kind != TokenType::RParen && self.current_token.kind != TokenType::EndOfFile {
                    types.push(self.parse_type());
                    if self.current_token.kind == TokenType::Comma {
                        self.eat(TokenType::Comma);
                    }
                }
                self.eat(TokenType::RParen);
            }
            
            variants.push(Variant { name: variant_name, types });
            
            if self.current_token.kind == TokenType::Comma || self.current_token.kind == TokenType::Purnaviram {
                self.eat(self.current_token.kind.clone());
            }
        }
        
        self.eat(end_token);
        
        EnumDecl { name, variants }
    }

    fn parse_args(&mut self) -> Vec<FuncArg> {
        let mut args = Vec::new();
        if self.current_token.kind != TokenType::RParen {
            loop {
                let name = match &self.current_token.kind {
                    TokenType::Identifier(s) => s.clone(),
                    _ => panic!("Expected argument name"),
                };
                self.eat(TokenType::Identifier("".to_string()));
                // Optional type annotation syntax? For now assume `name`
                // Wait, syntax in walkthrough was: `योग(अ: संख्या)`
                // Let's implement that.
                
                // Oops, in my lexer I didn't enforce name:Type explicitly in logic, 
                // but let's look for colon.
                if let TokenType::Colon = self.current_token.kind {
                    self.eat(TokenType::Colon);
                    let typ = self.parse_type();
                    args.push(FuncArg { name, typ });
                } else {
                    // Default to Int for now if missing
                     args.push(FuncArg { name, typ: Type::Int });
                }

                if self.current_token.kind == TokenType::Comma {
                    self.eat(TokenType::Comma);
                } else {
                    break;
                }
            }
        }
        args
    }

    fn parse_type(&mut self) -> Type {
        let mut base_type = self.parse_base_type();
        
        // Optional Minus (for English suffixes like -asya)
        if self.current_token.kind == TokenType::Minus {
             if let Some(TokenType::Vibhakti(VibhaktiCase::Genitive)) = self.peek_token() {
                 self.eat(TokenType::Minus);
             }
        }

        // Check for Suffix (Reference)
        if let TokenType::Vibhakti(VibhaktiCase::Genitive) = self.current_token.kind {
            self.eat(self.current_token.kind.clone());
            base_type = Type::Reference(Box::new(base_type));
        }
        
        base_type
    }

    fn parse_base_type(&mut self) -> Type {
        let kind = self.current_token.kind.clone();
        println!("DEBUG: parse_base_type token: {:?}", kind);
        match kind {
            TokenType::TypeAnk => {
                self.eat(TokenType::TypeAnk);
                Type::Int
            },
            TokenType::TypeSutra => {
                self.eat(TokenType::TypeSutra);
                Type::String
            },
            TokenType::TypeDashansh => {
                self.eat(TokenType::TypeDashansh);
                Type::Float
            },
            TokenType::TypeShunya => {
                self.eat(TokenType::TypeShunya);
                Type::Void
            },
            TokenType::Identifier(name) => {
                 self.eat(TokenType::Identifier("".to_string()));
                 
                 // Check if it's actually Khanda (Lexer issue workaround)
                 if name == "khanda" || name == "Khanda" {
                     self.eat(TokenType::LBracket);
                     let inner_type = self.parse_type();
                     self.eat(TokenType::Colon);
                     let size_token = self.current_token.kind.clone();
                     let size = if let TokenType::Number(s) = size_token {
                         let en_val = s.replace('०', "0").replace('१', "1").replace('२', "2").replace('३', "3").replace('४', "4").replace('५', "5").replace('६', "6").replace('७', "7").replace('८', "8").replace('९', "9");
                         en_val.parse::<usize>().unwrap_or(0)
                     } else {
                         panic!("Expected array size in खंड type");
                     };
                     self.eat(TokenType::Number("".to_string()));
                     self.eat(TokenType::RBracket);
                     Type::Array(Box::new(inner_type), size)
                 } else {
                     // Fallback for romanized
                      match name.to_lowercase().as_str() {
                          "int" | "ank" => Type::Int,
                          "float" | "dashansh" => Type::Float,
                          "string" | "str" | "sutra" => Type::String,
                          "void" => Type::Void,
                          "reference" => {
                              if self.current_token.kind == TokenType::LessThan {
                                  self.eat(TokenType::LessThan);
                                  let inner = self.parse_type();
                                  self.eat(TokenType::GreaterThan);
                                  Type::Reference(Box::new(inner))
                              } else {
                                  Type::Reference(Box::new(Type::Int))
                              }
                          },
                           _ => Type::Custom(name),
                      }
                 }
            },
            TokenType::KeywordKhanda => {
                self.eat(TokenType::KeywordKhanda);
                self.eat(TokenType::LBracket);
                let inner_type = self.parse_type();
                self.eat(TokenType::Colon);
                let size_token = self.current_token.kind.clone();
                let size = if let TokenType::Number(s) = size_token {
                    let en_val = s.replace('०', "0").replace('१', "1").replace('२', "2").replace('३', "3").replace('४', "4").replace('५', "5").replace('६', "6").replace('७', "7").replace('८', "8").replace('९', "9");
                    en_val.parse::<usize>().unwrap_or(0)
                } else {
                    panic!("Expected array size in खंड type");
                };
                self.eat(TokenType::Number("".to_string()));
                self.eat(TokenType::RBracket);
                Type::Array(Box::new(inner_type), size)
            },
            _ => panic!("Unknown type: {:?}", self.current_token.kind),
        }
    }

    fn parse_block(&mut self) -> Block {
        // Support { } OR Arambh ... Samapt
        if self.current_token.kind == TokenType::LBrace {
            self.eat(TokenType::LBrace);
            let mut statements = Vec::new();
            while self.current_token.kind != TokenType::RBrace && self.current_token.kind != TokenType::EndOfFile {
                statements.push(self.parse_statement());
            }
            self.eat(TokenType::RBrace);
            Block { statements }
        } else if self.current_token.kind == TokenType::KeywordArambh {
            self.eat(TokenType::KeywordArambh);
            let mut statements = Vec::new();
            while self.current_token.kind != TokenType::KeywordSamapt && self.current_token.kind != TokenType::EndOfFile {
                statements.push(self.parse_statement());
            }
            self.eat(TokenType::KeywordSamapt);
            Block { statements }
        } else {
             // Implicit start for Panini syntax (Sutra name: ... Iti)
             let mut statements = Vec::new();
             while self.current_token.kind != TokenType::KeywordIti && self.current_token.kind != TokenType::EndOfFile {
                 statements.push(self.parse_statement());
             }
             if self.current_token.kind == TokenType::KeywordIti {
                 self.eat(TokenType::KeywordIti);
                 if self.current_token.kind == TokenType::Purnaviram {
                     self.eat(TokenType::Purnaviram); // Optional period after Iti
                 }
             }
             Block { statements }
        }
    }



    fn parse_statement(&mut self) -> Statement {
        // Match reference to avoid partial move issue
        let token_kind = self.current_token.kind.clone();
        match token_kind {
            TokenType::KeywordAstu | TokenType::KeywordBhavatu | TokenType::KeywordMan => {
                // Astu name: Type = val;
                self.parse_var_decl()
            },
            TokenType::KeywordPhalam | TokenType::KeywordPratyaya => {
                self.eat(token_kind);
                let value = if matches!(self.current_token.kind, TokenType::Purnaviram | TokenType::Semicolon) {
                    Expression::Number(0)
                } else {
                    self.parse_panini_sentence(&[TokenType::Purnaviram, TokenType::Semicolon])
                };
                if self.current_token.kind == TokenType::Purnaviram { self.eat(TokenType::Purnaviram); }
                else { self.eat(TokenType::Semicolon); }
                Statement::Return(value)
            },
            TokenType::KeywordVada => {
                self.eat(token_kind);
                let args = if matches!(self.current_token.kind, TokenType::Purnaviram | TokenType::Semicolon) {
                     vec![]
                } else {
                     vec![self.parse_panini_sentence(&[TokenType::Purnaviram, TokenType::Semicolon])]
                };
                if self.current_token.kind == TokenType::Purnaviram { self.eat(TokenType::Purnaviram); }
                else { self.eat(TokenType::Semicolon); }
                Statement::ExpressionStmt(Expression::FunctionCall {
                    name: "print".to_string(),
                    args,
                })
            },
            TokenType::KeywordSaha => {
                self.parse_saha_block()
            },
            TokenType::KeywordYadi => {
                // Yadi (Expression) Tarhi { Block } Anyatha { Block }
                self.eat(TokenType::KeywordYadi);
                
                // Allow (condition) or just condition
                let has_paren = self.current_token.kind == TokenType::LParen;
                if has_paren { self.eat(TokenType::LParen); }
                let condition = self.parse_expression();
                if has_paren { self.eat(TokenType::RParen); }
                
                // Expect 'Tarhi' (Then)
                if self.current_token.kind == TokenType::KeywordTarhi {
                    self.eat(TokenType::KeywordTarhi);
                }
                
                // Optional Colon before block
                if self.current_token.kind == TokenType::Colon {
                    self.eat(TokenType::Colon);
                }

                let then_branch = self.parse_block();
                
                let else_branch = if self.current_token.kind == TokenType::KeywordAnyatha {
                    self.eat(TokenType::KeywordAnyatha);
                    // Optional Colon before else block?
                    if self.current_token.kind == TokenType::Colon {
                        self.eat(TokenType::Colon);
                    }
                    Some(self.parse_block())
                } else {
                    None
                };
                
                Statement::If { condition, then_branch, else_branch }
            },
            TokenType::KeywordYavat => {
                // Yavat (Condition) { Block }
                self.eat(TokenType::KeywordYavat);
                // condition
                let has_paren = self.current_token.kind == TokenType::LParen;
                if has_paren { self.eat(TokenType::LParen); }
                let condition = self.parse_expression();
                if has_paren { self.eat(TokenType::RParen); }
                
                // Optional Colon
                if self.current_token.kind == TokenType::Colon {
                    self.eat(TokenType::Colon);
                }

                let body = self.parse_block();
                Statement::While { condition, body }
            },
            TokenType::KeywordVicharaya => {
                self.parse_match()
            },
            TokenType::KeywordViram => {
                self.eat(TokenType::KeywordViram);
                if self.current_token.kind == TokenType::Purnaviram { self.eat(TokenType::Purnaviram); }
                else { self.eat(TokenType::Semicolon); }
                Statement::Break
            },
            TokenType::KeywordAnuvart => {
                self.eat(TokenType::KeywordAnuvart);
                if self.current_token.kind == TokenType::Purnaviram { self.eat(TokenType::Purnaviram); }
                else { self.eat(TokenType::Semicolon); }
                Statement::Continue
            },
            TokenType::KeywordArambh | TokenType::LBrace => {
                Statement::Block(self.parse_block())
            },
            TokenType::Identifier(_) => {
                // Check if this is a Range Loop: "i: 0-tah 10-paryantam"
                // OR just an Assignment: "i = 10" or "i.x = 10"

                // Lookahead to distinguish
                let mut is_range_loop = false;
                if let TokenType::Identifier(_var_name) = &self.current_token.kind {
                     if self.peek_token() == Some(TokenType::Colon) {
                         is_range_loop = true;
                     }
                }

                if is_range_loop {
                    if let TokenType::Identifier(var_name) = self.current_token.kind.clone() {
                        self.eat(TokenType::Identifier(var_name.clone()));
                        self.eat(TokenType::Colon);
                        
                        // Parse Start Expression
                        let start_expr = self.parse_expression();

                        // Verify Start has -tah suffix (Ablative)
                        if let Expression::Suffixed { expr: _, vibhakti } = &start_expr {
                            if *vibhakti != VibhaktiCase::Ablative {
                                panic!("Range loop start must use -tah (Ablative) suffix");
                            }
                        } else {
                            panic!("Range loop start must use -tah suffix");
                        }

                        let end_expr = self.parse_expression();
                        self.eat(TokenType::Minus);
                        self.eat(TokenType::KeywordParyantam);

                        let body = self.parse_block();

                        let inner_start = if let Expression::Suffixed { expr, .. } = start_expr {
                            *expr
                        } else {
                            start_expr
                        };

                        return Statement::RangeLoop {
                            variable: var_name,
                            start: inner_start,
                            end: end_expr,
                            body
                        };
                    } else {
                        unreachable!();
                    }
                }
                
                self.parse_generic_statement_logic()
            },
            _ => {
                self.parse_generic_statement_logic()
            }
        }
    }

    fn parse_generic_statement_logic(&mut self) -> Statement {
        let mut exprs = Vec::new();
        while self.current_token.kind != TokenType::Purnaviram && self.current_token.kind != TokenType::Semicolon && self.current_token.kind != TokenType::EndOfFile {
            if self.current_token.kind == TokenType::Equals {
                self.eat(TokenType::Equals);
                let value = self.parse_panini_sentence(&[TokenType::Purnaviram, TokenType::Semicolon]);
                if self.current_token.kind == TokenType::Purnaviram { self.eat(TokenType::Purnaviram); }
                else { self.eat(TokenType::Semicolon); }
                
                // If we have an ArrayIndex or Identifier on the left
                if let Some(lhs) = exprs.pop() {
                    match lhs {
                        Expression::ArrayIndex { array, index } => {
                            // Hack: If array is Identifier, get name
                            if let Expression::Identifier(name) = *array {
                                return Statement::ArrayAssignment { array: name, index: *index, value };
                            }
                            panic!("LHS of array assignment must be an identifier-based array");
                        },
                        Expression::Identifier(name) => {
                            return Statement::Assignment { name, value };
                        },
                        Expression::MemberAccess { object, member } => {
                            if let Expression::Identifier(name) = *object {
                                return Statement::MemberAssignment { object: name, member, value };
                            }
                            panic!("LHS of member assignment must be an identifier");
                        },
                        _ => panic!("Invalid assignment target"),
                    }
                }
                panic!("Assignment without target");
            }
            if self.current_token.kind == TokenType::KeywordVada {
                self.eat(TokenType::KeywordVada);
                if self.current_token.kind == TokenType::Purnaviram { self.eat(TokenType::Purnaviram); }
                else { self.eat(TokenType::Semicolon); }
                return Statement::ExpressionStmt(Expression::FunctionCall {
                    name: "print".to_string(),
                    args: exprs,
                });
            }
            if self.current_token.kind == TokenType::KeywordPratyaya {
                self.eat(TokenType::KeywordPratyaya);
                if self.current_token.kind == TokenType::Purnaviram { self.eat(TokenType::Purnaviram); }
                else { self.eat(TokenType::Semicolon); }
                let val = exprs.pop().unwrap_or(Expression::Number(0));
                return Statement::Return(val);
            }
            exprs.push(self.parse_expression());
        }

        if self.current_token.kind == TokenType::Purnaviram { self.eat(TokenType::Purnaviram); }
        else { self.eat(TokenType::Semicolon); }
        if exprs.is_empty() { return Statement::Block(crate::ast::Block { statements: vec![] }); }

        if let Some(last) = exprs.pop() {
            if let Expression::Identifier(name) = last {
                    return Statement::ExpressionStmt(Expression::FunctionCall { name, args: exprs });
            } else if let Expression::FunctionCall { name, args } = last {
                    let mut new_args = exprs;
                    new_args.extend(args);
                    return Statement::ExpressionStmt(Expression::FunctionCall { name, args: new_args });
            } else {
                    return Statement::ExpressionStmt(last);
            }
        }
        unreachable!()
    }

    fn parse_match(&mut self) -> Statement {
        self.eat(TokenType::KeywordVicharaya);
        let target = self.parse_expression();
        
        let mut arms = Vec::new();
        
        // Support { } or Arambh ... Samapt
        let end_token = if self.current_token.kind == TokenType::LBrace {
            self.eat(TokenType::LBrace);
            TokenType::RBrace
        } else if self.current_token.kind == TokenType::KeywordArambh {
            self.eat(TokenType::KeywordArambh);
            TokenType::KeywordSamapt
        } else {
            panic!("Expected {{ or Arambh after match target");
        };
        
        while self.current_token.kind != end_token && self.current_token.kind != TokenType::EndOfFile {
            let pattern = match self.current_token.kind.clone() {
                TokenType::Underscore => {
                    self.eat(TokenType::Underscore);
                    MatchPattern::Underscore
                },
                TokenType::Identifier(name) => {
                    self.eat(TokenType::Identifier("".to_string()));
                    if self.current_token.kind == TokenType::LParen {
                        self.eat(TokenType::LParen);
                        let mut bindings = Vec::new();
                        while self.current_token.kind != TokenType::RParen && self.current_token.kind != TokenType::EndOfFile {
                            if let TokenType::Identifier(b_name) = &self.current_token.kind {
                                bindings.push(b_name.clone());
                                self.eat(TokenType::Identifier("".to_string()));
                            } else {
                                panic!("Expected binding name in variant pattern");
                            }
                            if self.current_token.kind == TokenType::Comma {
                                self.eat(TokenType::Comma);
                            }
                        }
                        self.eat(TokenType::RParen);
                        MatchPattern::Variant { enum_name: None, variant_name: name, bindings }
                    } else if self.current_token.kind == TokenType::Dot {
                        // Enum.Variant(bindings)
                        self.eat(TokenType::Dot);
                        if let TokenType::Identifier(v_name) = self.current_token.kind.clone() {
                            self.eat(TokenType::Identifier("".to_string()));
                            let mut bindings = Vec::new();
                            if self.current_token.kind == TokenType::LParen {
                                self.eat(TokenType::LParen);
                                while self.current_token.kind != TokenType::RParen && self.current_token.kind != TokenType::EndOfFile {
                                    if let TokenType::Identifier(b_name) = &self.current_token.kind {
                                        bindings.push(b_name.clone());
                                        self.eat(TokenType::Identifier("".to_string()));
                                    }
                                    if self.current_token.kind == TokenType::Comma {
                                        self.eat(TokenType::Comma);
                                    }
                                }
                                self.eat(TokenType::RParen);
                            }
                            MatchPattern::Variant { enum_name: Some(name), variant_name: v_name, bindings }
                        } else {
                            panic!("Expected variant name after '.' in pattern");
                        }
                    } else {
                        MatchPattern::Variant { enum_name: None, variant_name: name, bindings: Vec::new() }
                    }
                },
                _ => {
                    let expr = self.parse_expression();
                    MatchPattern::Literal(expr)
                }
            };
            
            self.eat(TokenType::Arrow);
            let body = self.parse_statement();
            // Optional Purnaviram after arm?
            if self.current_token.kind == TokenType::Purnaviram {
                 self.eat(TokenType::Purnaviram);
            }
            
            arms.push(MatchArm { pattern, body });
        }
        
        self.eat(end_token);
        Statement::Match { target, arms }
    }

    fn parse_saha_block(&mut self) -> Statement {
        self.eat(TokenType::KeywordSaha);
        if self.current_token.kind == TokenType::Colon {
             self.eat(TokenType::Colon);
        }
        
        let mut statements = Vec::new();
        while self.current_token.kind != TokenType::KeywordIti && self.current_token.kind != TokenType::EndOfFile {
             statements.push(self.parse_statement());
        }
        self.eat(TokenType::KeywordIti);
        
        Statement::SahaBlock { statements }
    }

    fn parse_expression(&mut self) -> Expression {
        self.parse_expression_with_precedence(0)
    }

    fn parse_expression_with_precedence(&mut self, min_precedence: i32) -> Expression {
        let mut lhs = self.parse_unary();
        
        loop {
            let kind = self.current_token.kind.clone();
            
            // Handle Minus/Suffix specifically (tightest binding)
            if kind == TokenType::Minus {
                 let peek = self.peek_token();

                 // STOP if next is Paryantam (it's handled by Statement parser)
                 if peek == Some(TokenType::KeywordParyantam) {
                     break;
                 }

                 if let Some(TokenType::Vibhakti(case)) = peek {
                     self.eat(TokenType::Minus);
                     self.eat(TokenType::Vibhakti(case.clone()));
                     
                     let suffixed_expr = Expression::Suffixed {
                         expr: Box::new(lhs.clone()),
                         vibhakti: case.clone(),
                     };
                     
                     // Transform Object-ena Method call
                     if case == VibhaktiCase::Instrumental {
                         // We are looking for the 'Verb' (Function) following the instrument.
                         // Pattern 1: obj-ena func (Identifier)
                         // Pattern 2: obj-ena Namespace.func (Identifier . Identifier)

                         // Note: current_token is now the token AFTER Vibhakti (because we ate Vibhakti).
                         // Wait, self.eat(Vibhakti) advances current_token.
                         // So current_token IS the next token.

                         if let TokenType::Identifier(name1) = self.current_token.kind.clone() {
                             let peek = self.peek_token();
                             if peek == Some(TokenType::Dot) {
                                  // Namespace.Func pattern
                                  self.eat(TokenType::Identifier("".to_string())); // Eat Namespace
                                  self.eat(TokenType::Dot); // Eat Dot
                                  if let TokenType::Identifier(name2) = self.current_token.kind.clone() {
                                      self.eat(TokenType::Identifier("".to_string())); // Eat Func
                                      let mangled_name = format!("{}_{}", name1, name2);
                                      lhs = Expression::FunctionCall {
                                          name: mangled_name,
                                          args: vec![lhs],
                                      };
                                      continue;
                                  } else {
                                      panic!("Expected function name after dot in instrumental call");
                                  }
                             } else if peek == Some(TokenType::LParen) ||
                                       peek == Some(TokenType::Semicolon) ||
                                       peek == Some(TokenType::Purnaviram) ||
                                       matches!(peek, Some(TokenType::Vibhakti(_))) ||
                                       matches!(peek, Some(TokenType::KeywordIti)) {
                                  // It is likely just a function call `func(obj-ena)` or `func` is the verb.
                                  // But if peek is LParen, it's `func(...)`.
                                  // Does `obj-ena func(...)` mean `func(obj, ...)`?
                                  // Or does it mean `obj` is passed to `func`?
                                  // Usually `obj-ena func` -> `func(obj)`.

                                  self.eat(TokenType::Identifier("".to_string()));
                                  lhs = Expression::FunctionCall {
                                      name: name1,
                                      args: vec![lhs],
                                  };
                                  continue;
                             } else {
                                  // Ambiguous case.
                                  // If next token is another identifier? `obj-ena func1 func2`?
                                  // We eagerly consume `func1` as the verb.
                                  self.eat(TokenType::Identifier("".to_string()));
                                  lhs = Expression::FunctionCall {
                                      name: name1,
                                      args: vec![lhs],
                                  };
                                  continue;
                             }
                         }
                     }

                     if case == VibhaktiCase::Genitive {
                         let mut is_member = false;
                         if let TokenType::Identifier(_) = &self.current_token.kind {
                             let peek2 = self.peek_token();
                             if peek2 != Some(TokenType::Minus) && 
                                peek2 != Some(TokenType::Vibhakti(VibhaktiCase::Genitive)) && 
                                peek2 != Some(TokenType::Semicolon) && 
                                peek2 != Some(TokenType::Purnaviram) && 
                                peek2 != Some(TokenType::KeywordIti) && 
                                peek2 != Some(TokenType::EndOfFile) && 
                                peek2 != None {
                                 is_member = true;
                             }
                         }

                         if is_member {
                             if let TokenType::Identifier(member_name) = &self.current_token.kind {
                                 let member = member_name.clone();
                                 self.eat(TokenType::Identifier("".to_string()));
                                 lhs = Expression::MemberAccess {
                                     object: Box::new(lhs),
                                     member,
                                 };
                                 continue;
                             }
                         }
                     }
                     lhs = suffixed_expr;
                     continue;
                 }
            }

            // Other Postfix ops
            match kind {
                TokenType::LBracket => {
                    self.eat(TokenType::LBracket);
                    let index = self.parse_expression();
                    self.eat(TokenType::RBracket);
                    lhs = Expression::ArrayIndex {
                        array: Box::new(lhs),
                        index: Box::new(index),
                    };
                    continue;
                }
                TokenType::Dot => {
                    self.eat(TokenType::Dot);
                    let member = match &self.current_token.kind {
                        TokenType::Identifier(s) => s.clone(),
                        _ => panic!("Expected member name after '.'"),
                    };
                    self.eat(TokenType::Identifier("".to_string()));
                    
                    if self.current_token.kind == TokenType::LParen {
                        self.eat(TokenType::LParen);
                        let mut args = Vec::new();
                        while self.current_token.kind != TokenType::RParen && self.current_token.kind != TokenType::EndOfFile {
                            args.push(self.parse_expression());
                            if self.current_token.kind == TokenType::Comma {
                                self.eat(TokenType::Comma);
                            }
                        }
                        self.eat(TokenType::RParen);
                        
                        let enum_name = match &lhs {
                            Expression::Identifier(name) => name.clone(),
                            _ => panic!("Enum variant must be prefixed by enum identifier"),
                        };
                        
                        lhs = Expression::EnumVariant { enum_name, variant_name: member, args };
                    } else {
                        lhs = Expression::MemberAccess { object: Box::new(lhs), member };
                    }
                    continue;
                }
                _ => {}
            }
            let precedence = match kind {
                TokenType::DoubleEquals | TokenType::NotEquals | 
                TokenType::LessThan | TokenType::LessThanEquals | 
                TokenType::GreaterThan | TokenType::GreaterThanEquals => 10,
                TokenType::Plus | TokenType::Minus => 20,
                TokenType::Multiply | TokenType::Divide | TokenType::Modulo => 30,
                _ => 0,
            };
            
            if precedence <= min_precedence {
                break;
            }
            
            self.eat(kind.clone());
            let op = match kind {
                TokenType::Plus => BinaryOperator::Add,
                TokenType::Minus => BinaryOperator::Subtract,
                TokenType::Multiply => BinaryOperator::Multiply,
                TokenType::Divide => BinaryOperator::Divide,
                TokenType::Modulo => BinaryOperator::Modulo,
                TokenType::DoubleEquals => BinaryOperator::DoubleEquals,
                TokenType::NotEquals => BinaryOperator::NotEquals,
                TokenType::LessThan => BinaryOperator::LessThan,
                TokenType::LessThanEquals => BinaryOperator::LessThanEquals,
                TokenType::GreaterThan => BinaryOperator::GreaterThan,
                TokenType::GreaterThanEquals => BinaryOperator::GreaterThanEquals,
                _ => unreachable!(),
            };
            
            let rhs = self.parse_expression_with_precedence(precedence);
            lhs = Expression::BinaryOp {
                left: Box::new(lhs),
                op,
                right: Box::new(rhs),
            };
        }
        lhs
    }

    fn parse_primary_inner(&mut self) -> Expression {
        match self.current_token.kind.clone() {
            TokenType::Number(val) => {
                self.current_token = self.lexer.next_token();
                let en_val = val.replace('०', "0").replace('१', "1").replace('२', "2").replace('३', "3").replace('४', "4").replace('५', "5").replace('६', "6").replace('७', "7").replace('८', "8").replace('९', "9");
                if en_val.contains('.') {
                    Expression::Float(en_val.parse().unwrap_or(0.0))
                } else {
                    Expression::Number(en_val.parse().unwrap_or(0))
                }
            },
            TokenType::StringLit(s) => {
                 self.current_token = self.lexer.next_token();
                 Expression::StringLit(s)
            },
            TokenType::KeywordVada => {
                 self.eat(TokenType::KeywordVada);
                 Expression::Identifier("vada".to_string())
            },
            TokenType::KeywordDosha => {
                 self.eat(TokenType::KeywordDosha);
                 Expression::Dosha
            },
            TokenType::Identifier(name) => {
                self.eat(TokenType::Identifier("".to_string()));
                if self.current_token.kind == TokenType::LParen {
                    self.eat(TokenType::LParen);
                    let mut args = Vec::new();
                    while self.current_token.kind != TokenType::RParen && self.current_token.kind != TokenType::EndOfFile {
                        args.push(self.parse_expression());
                        if self.current_token.kind == TokenType::Comma {
                            self.eat(TokenType::Comma);
                        }
                    }
                    self.eat(TokenType::RParen);
                    Expression::FunctionCall { name, args }
                } else {
                    Expression::Identifier(name)
                }
            },
            TokenType::LBracket => {
                self.eat(TokenType::LBracket);
                let first = self.parse_expression();
                if self.current_token.kind == TokenType::Semicolon {
                    self.eat(TokenType::Semicolon);
                    let size_token = self.current_token.kind.clone();
                    let size = if let TokenType::Number(s) = size_token {
                         let en_val = s.replace('०', "0").replace('१', "1").replace('२', "2").replace('३', "3").replace('४', "4").replace('५', "5").replace('६', "6").replace('७', "7").replace('८', "8").replace('९', "9");
                         en_val.parse::<usize>().unwrap_or(0)
                    } else { 0 };
                    self.eat(TokenType::Number("".to_string()));
                    self.eat(TokenType::RBracket);
                    Expression::ArrayInit(vec![first; size])
                } else {
                    let mut elements = vec![first];
                    while self.current_token.kind != TokenType::RBracket && self.current_token.kind != TokenType::EndOfFile {
                        if self.current_token.kind == TokenType::Comma { self.eat(TokenType::Comma); }
                        if self.current_token.kind == TokenType::RBracket { break; }
                        elements.push(self.parse_expression());
                    }
                    self.eat(TokenType::RBracket);
                    Expression::ArrayInit(elements)
                }
            },
            TokenType::LParen => {
                self.eat(TokenType::LParen);
                let expr = self.parse_expression();
                self.eat(TokenType::RParen);
                expr
            },
            TokenType::KeywordPath => {
                self.eat(TokenType::KeywordPath);
                self.eat(TokenType::LParen);
                self.eat(TokenType::RParen);
                Expression::Read
            },
            _ => panic!("Unexpected expression token at {:?}: {:?}", self.current_token.line, self.current_token.kind),
        }
    }

    fn parse_unary(&mut self) -> Expression {
        match self.current_token.kind.clone() {
            TokenType::Ampersand => {
                self.eat(TokenType::Ampersand);
                let target = self.parse_postfix();
                Expression::Suffixed {
                    expr: Box::new(target),
                    vibhakti: VibhaktiCase::Genitive,
                }
            },
            TokenType::Minus => {
                self.eat(TokenType::Minus);
                let val = self.parse_unary();
                let left = if matches!(val, Expression::Float(_)) {
                    Expression::Float(0.0)
                } else {
                    Expression::Number(0)
                };
                Expression::BinaryOp {
                    left: Box::new(left),
                    op: BinaryOperator::Subtract,
                    right: Box::new(val),
                }
            },
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Expression {
        let mut lhs = self.parse_primary_inner();
        loop {
            let kind = self.current_token.kind.clone();
            
            // Handle Minus/Suffix specifically (tightest binding)
            if kind == TokenType::Minus {
                 let peek = self.peek_token();
                 if let Some(TokenType::Vibhakti(case)) = peek {
                     self.eat(TokenType::Minus);
                     self.eat(TokenType::Vibhakti(case.clone()));
                     
                     let suffixed_expr = Expression::Suffixed {
                         expr: Box::new(lhs.clone()),
                         vibhakti: case.clone(),
                     };
                     
                     if case == VibhaktiCase::Genitive {
                         let mut is_member = false;
                         if let TokenType::Identifier(_) = &self.current_token.kind {
                             let peek2 = self.peek_token();
                             if peek2 != Some(TokenType::Minus) && 
                                peek2 != Some(TokenType::Vibhakti(VibhaktiCase::Genitive)) && 
                                peek2 != Some(TokenType::Semicolon) && 
                                peek2 != Some(TokenType::Purnaviram) && 
                                peek2 != Some(TokenType::KeywordIti) && 
                                peek2 != Some(TokenType::EndOfFile) && 
                                peek2 != None {
                                 is_member = true;
                             }
                         }

                         if is_member {
                             if let TokenType::Identifier(member_name) = &self.current_token.kind {
                                 let member = member_name.clone();
                                 self.eat(TokenType::Identifier("".to_string()));
                                 lhs = Expression::MemberAccess {
                                     object: Box::new(lhs),
                                     member,
                                 };
                                 continue;
                             }
                         }
                     }
                     lhs = suffixed_expr;
                     continue;
                 }
            }

            match kind {
                TokenType::LBracket => {
                    self.eat(TokenType::LBracket);
                    let index = self.parse_expression();
                    self.eat(TokenType::RBracket);
                    lhs = Expression::ArrayIndex {
                        array: Box::new(lhs),
                        index: Box::new(index),
                    };
                    continue;
                }
                TokenType::Dot => {
                    self.eat(TokenType::Dot);
                    let member = match &self.current_token.kind {
                        TokenType::Identifier(s) => s.clone(),
                        _ => panic!("Expected member name after '.'"),
                    };
                    self.eat(TokenType::Identifier("".to_string()));
                    
                    if self.current_token.kind == TokenType::LParen {
                        self.eat(TokenType::LParen);
                        let mut args = Vec::new();
                        while self.current_token.kind != TokenType::RParen && self.current_token.kind != TokenType::EndOfFile {
                            args.push(self.parse_expression());
                            if self.current_token.kind == TokenType::Comma {
                                self.eat(TokenType::Comma);
                            }
                        }
                        self.eat(TokenType::RParen);
                        
                        let enum_name = match &lhs {
                            Expression::Identifier(name) => name.clone(),
                            _ => { 
                                 // Fallback to function call if not enum
                                 lhs = Expression::FunctionCall { name: member, args };
                                 continue;
                            }
                        };
                        
                        lhs = Expression::EnumVariant { enum_name, variant_name: member, args };
                    } else {
                        lhs = Expression::MemberAccess { object: Box::new(lhs), member };
                    }
                    continue;
                }
                _ => break,
            }
        }
        lhs
    }

    fn parse_var_decl(&mut self) -> Statement {
        let token_kind = self.current_token.kind.clone();
        // let is_mutable = matches!(token_kind, TokenType::KeywordBhavatu | TokenType::KeywordMan);
        self.eat(token_kind);
        
        let name = match &self.current_token.kind {
            TokenType::Identifier(s) => s.clone(),
             _ => panic!("Expected variable name, found {:?}", self.current_token.kind),
        };
        self.eat(TokenType::Identifier("".to_string()));
        
        let typ = if self.current_token.kind == TokenType::Colon {
            self.eat(TokenType::Colon);
            self.parse_type()
        } else {
            Type::Infer
        };

        let value = if self.current_token.kind == TokenType::Equals {
            self.eat(TokenType::Equals);
            let val = self.parse_panini_sentence(&[TokenType::Purnaviram, TokenType::Semicolon]);
            val
        } else {
            Expression::Number(0) // Default dummy value
        };

        if self.current_token.kind == TokenType::Purnaviram { self.eat(TokenType::Purnaviram); }
        else { self.eat(TokenType::Semicolon); }
        
        Statement::VarDecl { name, typ, value }
    }

    fn parse_panini_sentence(&mut self, terminators: &[TokenType]) -> Expression {
        let mut exprs = Vec::new();
        while !terminators.contains(&self.current_token.kind) && self.current_token.kind != TokenType::EndOfFile {
             // Check for specific Panini keywords that break a sentence
             match self.current_token.kind {
                 TokenType::KeywordPhalam | TokenType::KeywordPratyaya | 
                 TokenType::KeywordAstu | TokenType::KeywordBhavatu | TokenType::KeywordMan |
                 TokenType::KeywordIti | TokenType::KeywordTarhi | TokenType::KeywordAnyatha => break,
                 _ => {}
             }
             exprs.push(self.parse_expression());
        }

        if exprs.is_empty() {
             panic!("Expected expression at line {}, column {}", self.current_token.line, self.current_token.column);
        }

        // Fold exprs into FunctionCall (SOV)
        if let Some(last) = exprs.pop() {
            if let Expression::Identifier(func_name) = last {
                 if exprs.is_empty() {
                     // Lone identifier in a "sentence" context
                     // If it has parens, parse_expression already handled it.
                     // Here it's just `x;`. Return as identifier.
                     return Expression::Identifier(func_name);
                 }
                 return Expression::FunctionCall {
                     name: func_name,
                     args: exprs,
                 };
            } else if let Expression::FunctionCall { name, args } = last {
                 let mut reordered_args = exprs;
                 reordered_args.extend(args);
                 return Expression::FunctionCall { name, args: reordered_args };
            } else if let Expression::MemberAccess { object, member } = last {
                 // Handle "Math.sq" as the Verb in SOV
                 if let Expression::Identifier(ns) = *object {
                     let mangled_name = format!("{}_{}", ns, member);
                     return Expression::FunctionCall {
                         name: mangled_name,
                         args: exprs,
                     };
                 } else {
                     panic!("Member access on non-identifier in SOV position");
                 }
            } else {
                 if exprs.is_empty() {
                     return last;
                 } else {
                     panic!("Dangling expressions before non-function call: {:?}", last);
                 }
            }
        }
        unreachable!()
    }
}
