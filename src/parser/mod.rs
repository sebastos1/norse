mod statements;
mod expressions;

use crate::error::*;
use crate::tokens::*;

pub fn parse(tokens: Vec<Token>, diag: &mut DiagList) -> Program {
    let mut parser = Parser::new(tokens, diag);
    parser.program()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub line_type: LineType,
    pub position: Position,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LineType {
    Noop,
    Break,
    Continue,
    Call(Expr),
    Return {
        value: Expr,
    },
    Fail {
        value: Expr,
    },
    Declare {
        name: String,
        value: Expr,
        type_name: Option<String>,
    },
    Reassign {
        name: String,
        value: Expr,
    },
    While {
        condition: Expr,
        body: Block,
    },
    Import {
        module: String,
        items: Vec<Import>,
    },
    For {
        var_name: String,
        iterable: Expr,
        body: Block,
    },
    FunctionDef {
        name: String,
        params: Vec<Parameter>,
        return_type: Option<String>,
        body: Block,

        // failable functions
        failable: bool,
        error_type: Option<String>,
    },
    If {
        condition: Expr,
        then_block: Block,
        else_block: Option<Block>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    pub name: String,
    pub param_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    pub name: String,
    pub alias: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub lines: Vec<Line>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub expr_type: ExprType,
    pub position: Position,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprType {
    Null,
    Bool(Bool),
    Var(String),
    Integer(i32),
    Float(f64),
    String(String),
    Array(Vec<Expr>),
    Map(Vec<(String, Expr)>),
    Call {
        name: String,
        args: Vec<Expr>,
    },
    Index {
        array: Box<Expr>,
        index: Box<Expr>,
    },
    Calc {
        left: Box<Expr>,
        op: Op,
        right: Box<Expr>,
    },
    Comp {
        left: Box<Expr>,
        op: Comp,
        right: Box<Expr>,
    },
    OrHandle {
        expr: Box<Expr>,
        error_var: Option<String>,
        body: Block,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub lines: Vec<Line>,
}

struct Parser<'a> {
    tokens: Vec<Token>,
    position: usize,
    diag: &'a mut DiagList,
    delim_stack: Vec<(Delim, Position)>,
    panicking: bool,
}

impl<'a> Parser<'a> {
    fn new(tokens: Vec<Token>, diag: &'a mut DiagList) -> Self {
        Parser {
            tokens,
            position: 0,
            diag,
            delim_stack: Vec::new(),
            panicking: false,
        }
    }

    fn panic(&mut self, message: &str, position: Option<Position>) {
        if !self.panicking {
            self.diag.error(message, position);
            self.panicking = true;
            self.panic_sync();
        }
    }

    // converts the list of tokens into a list of lines
    fn program(&mut self) -> Program {
        let mut lines = Vec::new();

        while self.current() != Some(&TokenType::Eof) && self.current().is_some() {
            if self.consume_if(TokenType::Delim(Delim::Semicolon)) {
                continue;
            }

            lines.push(self.line());
        }

        for (delim, pos) in &self.delim_stack {
            let delimiter_name = match delim {
                Delim::LeftCurly => "block",
                Delim::LeftParen => "parentheses",
                Delim::LeftSquare => "array",
                _ => unreachable!(),
            };
            self.diag
                .error(&format!("Unclosed {}", delimiter_name), Some(pos.clone()));
        }

        Program { lines }
    }

    fn panic_sync(&mut self) {
        while let Some(token) = self.current() {
            match token {
                TokenType::Delim(Delim::Semicolon) => {
                    self.next();
                    self.panicking = false;
                    return;
                }
                TokenType::Delim(Delim::RightCurly | Delim::LeftCurly) |
                TokenType::Kw(Kw::Set | Kw::If | Kw::While | Kw::For | Kw::Function | Kw::Return) |
                TokenType::Eof => {
                    self.panicking = false;
                    return;
                }
                _ => self.next(),
            }
        }
        self.panicking = false;
    }

    fn next(&mut self) {
        self.position += 1;
    }

    fn current(&self) -> Option<&TokenType> {
        self.tokens
            .get(self.position)
            .map(|token| &token.token_type)
    }

    fn current_position(&self) -> Position {
        if let Some(token) = self.tokens.get(self.position) {
            token.position.clone()
        } else if let Some(last_token) = self.tokens.last() {
            // at eof
            last_token.position.clone()
        } else {
            // no tokens
            Position { line: 1, column: 1 }
        }
    }

    fn closing_delim(&mut self, expected_opener: Delim, closer_char: &str) {
        if let Some((top_delim, _)) = self.delim_stack.last() {
            if *top_delim == expected_opener {
                self.delim_stack.pop();
                return;
            }
        }

        self.panic(&format!("Unmatched closing '{}'", closer_char), Some(self.current_position()));
    }

    fn consume(&mut self, expected: TokenType) -> bool {
        if self.current() != Some(&expected) {
            return false;
        }

        match expected {
            // track opening delimiters
            TokenType::Delim(Delim::LeftCurly) => self
                .delim_stack
                .push((Delim::LeftCurly, self.current_position())),
            TokenType::Delim(Delim::LeftParen) => self
                .delim_stack
                .push((Delim::LeftParen, self.current_position())),
            TokenType::Delim(Delim::LeftSquare) => self
                .delim_stack
                .push((Delim::LeftSquare, self.current_position())),

            // close delimiters or check for unmatched
            TokenType::Delim(Delim::RightCurly) => self.closing_delim(Delim::LeftCurly, "}"),
            TokenType::Delim(Delim::RightParen) => self.closing_delim(Delim::LeftParen, ")"),
            TokenType::Delim(Delim::RightSquare) => self.closing_delim(Delim::LeftSquare, "]"),
            _ => {}
        }
        self.next();
        true
    }

    fn consume_if(&mut self, expected: TokenType) -> bool {
        if self.current() == Some(&expected) {
            self.consume(expected);
            true
        } else {
            false
        }
    }

    fn variable(&mut self) -> String {
        match self.current() {
            Some(TokenType::Literal(Literal::Var(name))) => {
                let name = name.clone();
                self.consume(TokenType::Literal(Literal::Var(name.clone())));
                name
            }
            _ => {
                self.diag
                    .error("Expected variable name", Some(self.current_position()));
                "undefined".to_string() // return placeholder
            }
        }
    }

    fn curly_block(&mut self) -> Block {
        if !self.consume(TokenType::Delim(Delim::LeftCurly)) {
        }
        let block = self.block();
        self.consume(TokenType::Delim(Delim::RightCurly));
        block
    }

    fn comma_list<T>(&mut self, parse_item: fn(&mut Self) -> Option<T>) -> Vec<T> {
        let mut items = Vec::new();

        if let Some(first_item) = parse_item(self) {
            items.push(first_item);
            while self.consume_if(TokenType::Delim(Delim::Comma)) {
                if let Some(item) = parse_item(self) {
                    items.push(item);
                } else {
                    // Skip to next comma or end
                    while let Some(token) = self.current() {
                        if matches!(
                            token,
                            TokenType::Delim(Delim::Comma)
                                | TokenType::Delim(Delim::RightParen)
                                | TokenType::Delim(Delim::RightSquare)
                                | TokenType::Delim(Delim::RightCurly)
                        ) {
                            break;
                        }
                        self.next();
                    }
                }
            }
        }

        items
    }

    fn block(&mut self) -> Block {
        let mut lines = Vec::new();

        // keep going until block enders
        while !matches!(
            self.current(),
            Some(TokenType::Delim(Delim::RightCurly)) | Some(TokenType::Eof) | None
        ) {
            self.consume_if(TokenType::Delim(Delim::Semicolon));

            if matches!(
                self.current(),
                Some(TokenType::Delim(Delim::RightCurly)) | Some(TokenType::Eof) | None
            ) {
                break;
            }

            lines.push(self.line());
        }

        Block { lines }
    }

    // identifies the type of statement based on first token
    fn line(&mut self) -> Line {
        let pos = self.current_position();
        let mut line_type = LineType::Noop;
        if let Some(token) = self.current() {
            line_type = match token {
                TokenType::Kw(Kw::Set) => self.assign(),
                TokenType::Kw(Kw::If) => self.if_statement(),
                TokenType::Kw(Kw::For) => self.for_statement(),
                TokenType::Kw(Kw::Use) => self.import_statement(),
                TokenType::Kw(Kw::While) => self.while_statement(),
                TokenType::Kw(Kw::Function) => self.function_def(),
                TokenType::Kw(Kw::Return) => self.return_statement(),
                TokenType::Kw(Kw::Fail) => self.fail_statement(),
                TokenType::Kw(Kw::Break) => {
                    self.next();
                    LineType::Break
                }
                TokenType::Kw(Kw::Continue) => {
                    self.next();
                    LineType::Continue
                }
                TokenType::Literal(Literal::Var(_)) => {
                    if let Some(next_token) = self.tokens.get(self.position + 1) {
                        if matches!(next_token.token_type, TokenType::Assign(_)) {
                            self.reassign()
                        } else {
                            LineType::Call(self.expression())
                        }
                    } else {
                        LineType::Call(self.expression())
                    }
                }
                _ => {
                    let bad_token_pos = self.current_position();
                    let token = token.clone();
                    self.next();
                    self.panic(
                        &format!("Unexpected token: {}", token.display()),
                        Some(bad_token_pos),
                    );
                    LineType::Noop
                }
            }
        }

        Line {
            line_type,
            position: pos,
        }
    }
}
