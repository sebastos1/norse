mod error;
mod interpreter;
mod parser;
mod tokenizer;
mod tokens;
use crate::error::*;

use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        eprintln!("Usage: {} [--debug] <file.no>", args[0]);
        std::process::exit(1);
    }

    let (debug_mode, filename) = if args.len() == 3 && args[1] == "--debug" {
        (true, &args[2])
    } else if args.len() == 2 {
        (false, &args[1])
    } else {
        eprintln!("Usage: {} [--debug] <file.no>", args[0]);
        std::process::exit(1);
    };

    // read from input file
    let input = match std::fs::read_to_string(filename) {
        Ok(content) => content,
        Err(e) => {
            eprintln!("Error reading file '{}': {}", filename, e);
            std::process::exit(1);
        }
    };
    if debug_mode {
        println!("Input: {}", input);
    }

    let mut diagnostics = DiagList::new();

    // tokenize
    let tokens = crate::tokenizer::tokenize(&input, &mut diagnostics);

    if diagnostics.check_errors(&input).is_err() {
        eprintln!("TOKENIZER: {}", diagnostics.show(&input));
    }
    let mut diagnostics = DiagList::new();
    if debug_mode {
        println!(
            "\nTokens: {:?}",
            tokens
                .iter()
                .map(|t| &t.token_type)
                .collect::<Vec<&crate::tokens::TokenType>>()
        );
    }

    // parse
    let program = crate::parser::parse(tokens, &mut diagnostics);
    if diagnostics.check_errors(&input).is_err() {
        eprintln!("PARSER: {}", diagnostics.show(&input));
        std::process::exit(1);
    }
    let mut diagnostics = DiagList::new();
    if debug_mode {
        println!("\n{:?}", program);
    }

    // interpret
    crate::interpreter::run(&mut diagnostics, program);
    if diagnostics.check_errors(&input).is_err() {
        eprintln!("RUNTIME: {}", diagnostics.show(&input));
        std::process::exit(1);
    }
}
