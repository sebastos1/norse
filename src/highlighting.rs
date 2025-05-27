#![allow(unused)]
use std::fs;
use serde_json::json;
mod tokens;
use tokens::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("🎨 Generating VSCode TextMate syntax highlighting...");
    
    // Get all token mappings
    let kw_map = Kw::mappings();
    let op_map = Op::mappings();
    let comp_map = Comp::mappings();
    let assign_map = Assign::mappings();
    let bool_map = Bool::mappings();
    let comp_word_map = CompWord::mappings();
    
    // Collect all aliases
    let mut keywords = Vec::new();
    let mut operators = Vec::new();
    let mut comparisons = Vec::new();
    let mut assignments = Vec::new();
    let mut comp_words = Vec::new();
    let mut booleans = Vec::new();
    
    for (aliases, _) in &kw_map { keywords.extend(aliases.clone()); }
    for (aliases, _) in &op_map { operators.extend(aliases.clone()); }
    for (aliases, _) in &comp_map { comparisons.extend(aliases.clone()); }
    for (aliases, _) in &assign_map { assignments.extend(aliases.clone()); }
    for (aliases, _) in &comp_word_map { comp_words.extend(aliases.clone()); }
    for (aliases, _) in &bool_map { booleans.extend(aliases.clone()); }
    
    // Create regex patterns (escape special chars)
    let escape_regex = |s: &str| s.replace("*", "\\*").replace("+", "\\+").replace("?", "\\?");
    
    let keywords_pattern = keywords.iter().map(|k| escape_regex(k)).collect::<Vec<_>>().join("|");
    let booleans_pattern = booleans.iter().map(|b| escape_regex(b)).collect::<Vec<_>>().join("|");
    let operators_pattern = operators.iter().map(|o| escape_regex(o)).collect::<Vec<_>>().join("|");
    let comparisons_pattern = comparisons.iter().map(|c| escape_regex(c)).collect::<Vec<_>>().join("|");
    let assignments_pattern = assignments.iter().map(|a| escape_regex(a)).collect::<Vec<_>>().join("|");
    let comp_words_pattern = comp_words.iter().map(|w| escape_regex(w)).collect::<Vec<_>>().join("|");
    
    // Generate TextMate grammar
    fs::create_dir_all("highlight/syntaxes")?;
    
    let grammar = json!({
        "$schema": "https://raw.githubusercontent.com/martinring/tmlanguage/master/tmlanguage.json",
        "name": "No",
        "scopeName": "source.no",
        "patterns": [
            {"include": "#comments"},
            {"include": "#strings"},
            {"include": "#numbers"},
            {"include": "#keywords"},
            {"include": "#booleans"},
            {"include": "#operators"}
        ],
        "repository": {
            "comments": {
                "patterns": [{
                    "name": "comment.line.double-slash.no",
                    "match": "//.*$"
                }]
            },
            "strings": {
                "patterns": [{
                    "name": "string.quoted.double.no",
                    "begin": "\"",
                    "end": "\""
                }]
            },
            "numbers": {
                "patterns": [{
                    "name": "constant.numeric.no",
                    "match": "\\b\\d+\\b"
                }]
            },
            "keywords": {
                "patterns": [{
                    "name": "keyword.control.no",
                    "match": format!("\\b({})\\b", keywords_pattern)
                }]
            },
            "booleans": {
                "patterns": [{
                    "name": "constant.language.boolean.no",
                    "match": format!("\\b({})\\b", booleans_pattern)
                }]
            },
            "operators": {
                "patterns": [
                    {
                        "name": "keyword.operator.assignment.no",
                        "match": format!("({})", assignments_pattern)
                    },
                    {
                        "name": "keyword.operator.comparison.no",
                        "match": format!("({})", comparisons_pattern)
                    },
                    {
                        "name": "keyword.operator.logical.no",
                        "match": format!("({})", comp_words_pattern)
                    },
                    {
                        "name": "keyword.operator.arithmetic.no",
                        "match": format!("({})", operators_pattern)
                    }
                ]
            }
        }
    });
    
    fs::write("highlight/syntaxes/no.tmLanguage.json", serde_json::to_string_pretty(&grammar)?)?;
    
    // Generate package.json
    let package = json!({
        "name": "no-lang",
        "displayName": "no Programming Language",
        "version": "0.0.1",
        "engines": { "vscode": "^1.60.0" },
        "categories": ["Programming Languages"],
        "contributes": {
            "languages": [{
                "id": "no",
                "aliases": ["No"],
                "extensions": [".no"]
            }],
            "grammars": [{
                "language": "no",
                "scopeName": "source.no",
                "path": "./syntaxes/no.tmLanguage.json"
            }]
        }
    });
    
    fs::write("highlight/package.json", serde_json::to_string_pretty(&package)?)?;
    
    println!("✅ Generated VSCode extension:");
    println!("   - package.json");
    println!("   - syntaxes/no.tmLanguage.json");
    println!();
    println!("🔧 To install: cp -r . ~/.vscode/extensions/no-lang/");
    
    Ok(())
}