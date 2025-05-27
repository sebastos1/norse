use std::fs;

mod tokens;
mod tokenizer;
mod parser;
mod interpreter;
mod error;
mod preprocessor;

use crate::error::*;


fn main() {
    // read from input file
    let input = match fs::read_to_string("input.no") {
        Ok(content) => content,
        Err(e) => {
            eprintln!("Error reading file '{}'", e);
            std::process::exit(1);
        }
    };
    println!("Input: {}", input);

    let mut diagnostics = DiagList::new();

    // STEP 1: tokenize
    let tokens = crate::tokenizer::tokenize(&input, &mut diagnostics);

    if diagnostics.check_errors(&input).is_err() {
        eprintln!("{}", diagnostics.show(&input));
        std::process::exit(1);
    }

    println!("\nTokens: {:?}", tokens.iter().map(|t| &t.token_type).collect::<Vec<&crate::tokens::TokenType>>());

    // STEP 2: preprocess
    let cleaned_tokens = crate::preprocessor::preprocess(tokens, &mut diagnostics);

    if diagnostics.check_errors(&input).is_err() {
        eprintln!("{}", diagnostics.show(&input));
        std::process::exit(1);
    }
    println!("\nProcessed Tokens: {:?}", cleaned_tokens.iter().map(|t| &t.token_type).collect::<Vec<&crate::tokens::TokenType>>());

    // STEP 3: parse
    println!("\nParsing...");
    let program = crate::parser::parse(cleaned_tokens, &mut diagnostics);
    println!("Parsed successfully!");

    if diagnostics.check_errors(&input).is_err() {
        eprintln!("{}", diagnostics.show(&input));
        std::process::exit(1);
    }
    println!("\n{:?}", program);

    // STEP 4: interpret
    let mut interpreter = crate::interpreter::Interpreter::new();
    let result = match interpreter.run(program) {
        Ok(result) => result,
        Err(e) => {
            eprintln!("{}", e.show(&input));
            std::process::exit(1);
        }
    };
    println!("{:?}", result);
}
