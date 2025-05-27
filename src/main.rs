mod error;
mod tokens;
mod parser;
mod tokenizer;
mod interpreter;
mod preprocessor;
use crate::error::*;

fn main() {
    // read from input file
    let input = match std::fs::read_to_string("input.no") {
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
        eprintln!("TOKENIZER: {}", diagnostics.show(&input));
    }
    let mut diagnostics = DiagList::new();

    println!("\nTokens: {:?}", tokens.iter().map(|t| &t.token_type).collect::<Vec<&crate::tokens::TokenType>>());

    // STEP 2: preprocess
    let cleaned_tokens = crate::preprocessor::preprocess(tokens, &mut diagnostics);

    if diagnostics.check_errors(&input).is_err() {
        eprintln!("PREPROCESSOR: {}", diagnostics.show(&input));
    }
    let mut diagnostics = DiagList::new();
    println!("\nProcessed Tokens: {:?}", cleaned_tokens.iter().map(|t| &t.token_type).collect::<Vec<&crate::tokens::TokenType>>());

    // STEP 3: parse
    let program = crate::parser::parse(cleaned_tokens, &mut diagnostics);

    if diagnostics.check_errors(&input).is_err() {
        eprintln!("PARSER: {}", diagnostics.show(&input));
    }
    let mut diagnostics = DiagList::new();
    println!("\n{:?}", program);

    // STEP 4: interpret
    crate::interpreter::run(&mut diagnostics, program);

    if diagnostics.check_errors(&input).is_err() {
        eprintln!("RUNTIME: {}", diagnostics.show(&input));
    }
}
