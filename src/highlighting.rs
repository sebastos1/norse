#![allow(unused)]
use serde_json::{json, to_string_pretty};
mod tokens;
use tokens::*;

fn main() {
    macro_rules! pattern {
        ($mapping_fn:expr) => {
            $mapping_fn().iter()
                .flat_map(|(aliases, _)| aliases.iter())
                .map(|&alias| alias
                    .replace("*", "\\*")
                    .replace("+", "\\+")
                    .replace("|", "\\|"))
                .collect::<Vec<_>>()
                .join("|")
        };
    }
    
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
                    "match": format!("\\b({})\\b", pattern!(Kw::mappings))
                }]
            },
            "booleans": {
                "patterns": [{
                    "name": "constant.language.boolean.no",
                    "match": format!("\\b({})\\b", pattern!(Bool::mappings))
                }]
            },
            "operators": {
                "patterns": [
                    {
                        "name": "keyword.operator.assignment.no",
                        "match": format!("({})", pattern!(Assign::mappings))
                    },
                    {
                        "name": "keyword.operator.comparison.no",
                        "match": format!("({})", pattern!(Comp::mappings))
                    },
                    {
                        "name": "keyword.operator.logical.no",
                        "match": format!("({})", pattern!(CompWord::mappings))
                    },
                    {
                        "name": "keyword.operator.arithmetic.no",
                        "match": format!("({})", pattern!(Op::mappings))
                    }
                ]
            }
        }
    });
    
    std::fs::write("extension/syntaxes/no.tmLanguage.json", to_string_pretty(&grammar).unwrap()).unwrap();
    println!("Generated no.tmLanguage.json");
}