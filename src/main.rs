mod lexer;
mod ast;
mod parser;
mod codegen;
mod checker;

use std::env;
use std::fs;
use crate::lexer::Lexer;
use crate::parser::Parser;
use crate::checker::OwnershipChecker;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        println!("Usage: {} <filename.smrti>", args[0]);
        return;
    }

    let filename = &args[1];
    let contents = fs::read_to_string(filename).expect("Something went wrong reading the file");

    println!("Compiling file: {}", filename);
    println!("--------------------------------");

    let lexer = Lexer::new(&contents);
    
    // DEBUG: Print Tokens
    if std::env::var("TheDEBUG").is_ok() {
        let mut debug_lexer = Lexer::new(&contents);
        loop {
            let token = debug_lexer.next_token();
            println!("{:?}", token);
            if token.kind == crate::lexer::TokenType::EndOfFile { break; }
        }
    }

    let mut parser = Parser::new(lexer);
    
    let mut program = parser.parse_program();

    // Semantic Check
    let mut checker = OwnershipChecker::new();
    checker.check_program(&mut program);
    if !checker.errors.is_empty() {
        println!("Ownership Errors:");
        for err in checker.errors {
            println!("- {}", err);
        }
        std::process::exit(1);
    }
    
    // Generate Code
    let mut codegen = crate::codegen::CodeGenerator::new();
    let asm = codegen.generate(&program);

    println!("Generated Assembly:");
    println!("--------------------------------");
    println!("{}", asm);
    
    fs::write("out.asm", asm).expect("Unable to write output assembly");
    println!("\nWritten to out.asm");
}
