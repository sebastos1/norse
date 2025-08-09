use crate::error::*;
use crate::tokens::*;

pub fn tokenize(input: &str, diag: &mut DiagList) -> Vec<Token> {
    let mut tokenizer = Tokenizer::new(input, diag);
    std::iter::from_fn(|| {
        let (token_type, position) = tokenizer.read_token();
        if token_type == TokenType::Eof {
            None
        } else {
            Some(Token {
                token_type,
                position,
            })
        }
    })
    .collect()
}

struct Tokenizer<'a> {
    input: Vec<char>,
    char_pos: usize,
    debug_pos: Position,
    tokens: std::collections::HashMap<&'static str, TokenType>, // cache token map
    diag: &'a mut DiagList,
}

impl<'a> Tokenizer<'a> {
    fn new(input: &str, diag: &'a mut DiagList) -> Self {
        Tokenizer {
            input: input.chars().collect(),
            char_pos: 0,
            debug_pos: Position { line: 1, column: 1 },
            tokens: token_map(),
            diag,
        }
    }

    fn next(&mut self) {
        if let Some(char) = self.current() {
            if *char == '\n' {
                self.debug_pos.line += 1;
                self.debug_pos.column = 1;
            } else {
                self.debug_pos.column += 1;
            }
        }
        self.char_pos += 1;
    }

    fn current(&self) -> Option<&char> {
        self.input.get(self.char_pos)
    }

    fn read_token(&mut self) -> (TokenType, Position) {
        let mut position = self.debug_pos.clone();
        let mut token_type = TokenType::Eof;

        while let Some(&char) = self.current() {
            if char.is_whitespace() {
                self.next();
                continue;
            }

            position = self.debug_pos.clone();

            // two wide tokens
            if !char.is_alphanumeric() {
                if let Some(&next_char) = self.input.get(self.char_pos + 1) {
                    let two_char = format!("{}{}", char, next_char);

                    if two_char == "//" {
                        self.next();
                        self.next();
                        while let Some(&char) = self.current() {
                            if char == '\n' {
                                break;
                            }
                            self.next();
                        }
                        continue;
                    }

                    if two_char == "/*" {
                        self.next();
                        self.next();
                        while let Some(&char) = self.current() {
                            if char == '*' && self.input.get(self.char_pos + 1) == Some(&'/') {
                                self.next();
                                self.next();
                                break;
                            }
                            self.next();
                        }
                        continue;
                    }

                    if let Some(token) = self.tokens.get(two_char.as_str()) {
                        token_type = token.clone();
                        self.next();
                        self.next();
                        break;
                    }
                }
            }

            // strings
            if char == '"' {
                let start_debug_pos = self.debug_pos.clone();
                self.next();
                let mut string_value = String::new();
                let mut string_completed = false;

                while let Some(&char) = self.current() {
                    if char == '\n' {
                        break;
                    }

                    if char == '"' {
                        self.next();
                        string_completed = true;
                        break;
                    }
                    string_value.push(char);
                    self.next();
                }

                if !string_completed {
                    self.diag
                        .error("Unterminated string literal", Some(start_debug_pos));
                }
                token_type = TokenType::Literal(Literal::String(string_value));
                break;
            }

            // negative numbers
            if char == '-' {
                if let Some(&next_char) = self.input.get(self.char_pos + 1) {
                    if next_char.is_ascii_digit() {
                        self.next();
                        let mut var = String::from("-");
                        
                        while let Some(&char) = self.current() {
                            if char.is_ascii_digit() {
                                var.push(char);
                                self.next();
                            } else {
                                break;
                            }
                        }
                        
                        match var.parse() {
                            Ok(num) => token_type = TokenType::Literal(Literal::Number(num)),
                            Err(_) => {
                                self.diag.error(
                                    &format!("Invalid negative number: '{}'", var),
                                    Some(self.debug_pos.clone()),
                                );
                                token_type = TokenType::Literal(Literal::Number(0));
                            }
                        }
                        break;
                    }
                }
            }

            if char.is_alphanumeric() || char == '_' {
                let mut var = String::new();

                while let Some(&char) = self.current() {
                    if char.is_alphanumeric() || char == '_' {
                        var.push(char);
                        self.next();
                    } else {
                        break;
                    }
                }

                if var.chars().all(|char| char.is_ascii_digit()) {
                    match var.parse() {
                        Ok(num) => token_type = TokenType::Literal(Literal::Number(num)),
                        Err(_) => {
                            self.diag.error(
                                &format!("Invalid number (probably too big): '{}'", var),
                                Some(self.debug_pos.clone()),
                            );
                            token_type = TokenType::Literal(Literal::Number(0));
                        }
                    }
                    break;
                }

                if let Some(token) = self.tokens.get(var.as_str()) {
                    if let TokenType::Literal(Literal::Bool(bool_variant)) = token {
                        token_type = TokenType::Literal(Literal::Bool(bool_variant.clone()));
                        break;
                    }
                    token_type = token.clone();
                    break;
                }

                token_type = TokenType::Literal(Literal::Var(var));
                break;
            }

            let char_string = char.to_string();
            if let Some(token) = self.tokens.get(char_string.as_str()) {
                let token = token.clone();
                self.next();
                token_type = token;
                break;
            }

            self.diag.warn(
                &format!("Unexpected character: '{}'", char),
                Some(self.debug_pos.clone()),
            );
            self.next();
        }

        (token_type, position)
    }
}
