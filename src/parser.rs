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
        var: String,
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
            // println!("PANICKING PANICKING!!!!!!!!!!!");
            self.diag.error(message, position);
            self.panic_sync();
        }
    }

    fn warn(&mut self, message: &str, position: Option<Position>) {
        if !self.panicking {
            self.diag.warn(message, position);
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
        self.panicking = true;

        // sync to semicolon, blocks, or relevant keywords (might be covered by semicolons already?)
        while let Some(token) = self.current() {
            match token {
                TokenType::Delim(Delim::Semicolon) => {
                    self.next();
                    self.panicking = false;
                    return;
                }

                TokenType::Delim(Delim::RightCurly) => {
                    self.panicking = false;
                    return; // don't consume }
                }

                TokenType::Kw(
                    Kw::Set | Kw::If | Kw::While | Kw::For | Kw::Function | Kw::Return,
                ) => {
                    self.panicking = false;
                    return;
                }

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

        self.panic(
            &format!("Unmatched closing '{}'", closer_char),
            Some(self.current_position()),
        );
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
                // self.panic_sync();
                "undefined".to_string() // return placeholder
            }
        }
    }

    fn curly_block(&mut self) -> Block {
        if !self.consume(TokenType::Delim(Delim::LeftCurly)) {
            self.warn("Expected { for block", Some(self.current_position()));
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
                    let token = token.clone();
                    self.next();
                    self.panic(
                        &format!("Unexpected token: {}", token.display()),
                        Some(self.current_position()),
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

    fn reassign(&mut self) -> LineType {
        let name = self.variable();
        let pos = self.current_position();

        match self.current() {
            Some(TokenType::Assign(Assign::To)) => {
                self.next();
                let value = self.expression();
                LineType::Reassign { name, value }
            }

            Some(TokenType::Assign(Assign::AddEq)) => {
                self.next();
                let right = self.expression();
                // x += 5 becomes x = x + 5
                let value = self.compound_assign(&name, Op::Add, right, pos);
                LineType::Reassign { name, value }
            }

            Some(TokenType::Assign(Assign::MinusEq)) => {
                self.next();
                let right = self.expression();
                // x -= 5 becomes x = x - 5
                let value = self.compound_assign(&name, Op::Subtract, right, pos);
                LineType::Reassign { name, value }
            }

            Some(TokenType::Assign(Assign::PlusOne)) => {
                self.next();
                // x++ becomes x = x + 1
                let one = Expr {
                    expr_type: ExprType::Integer(1),
                    position: pos.clone(),
                };
                let value = self.compound_assign(&name, Op::Add, one, pos);
                LineType::Reassign { name, value }
            }

            Some(TokenType::Assign(Assign::MinusOne)) => {
                self.next();
                // x-- becomes x = x - 1
                let one = Expr {
                    expr_type: ExprType::Integer(1),
                    position: pos.clone(),
                };
                let value = self.compound_assign(&name, Op::Subtract, one, pos);
                LineType::Reassign { name, value }
            }

            _ => {
                self.panic(
                    "Expected assignment operator after variable name",
                    Some(self.current_position()),
                );
                LineType::Noop
            }
        }
    }

    fn compound_assign(&self, name: &str, op: Op, right: Expr, pos: Position) -> Expr {
        let var_expr = Expr {
            expr_type: ExprType::Var(name.to_string()),
            position: pos.clone(),
        };
        Expr {
            expr_type: ExprType::Calc {
                left: Box::new(var_expr),
                op,
                right: Box::new(right),
            },
            position: pos,
        }
    }

    fn import_statement(&mut self) -> LineType {
        self.consume(TokenType::Kw(Kw::Use));
        let module = self.variable(); // "math"
        self.consume(TokenType::Delim(Delim::Colon));
        let items = self.comma_list(|parser| {
            let name = parser.variable();
            let alias = if parser.consume_if(TokenType::Kw(Kw::As)) {
                Some(parser.variable())
            } else {
                None
            };
            Some(Import { name, alias })
        });
        LineType::Import { module, items }
    }

    fn for_statement(&mut self) -> LineType {
        self.consume(TokenType::Kw(Kw::For));
        let var = self.variable();

        if !self.consume_if(TokenType::Kw(Kw::In)) {
            self.panic(
                "Expected 'in' after for variable",
                Some(self.current_position()),
            );
            return LineType::Noop;
        }

        let iterable = self.expression();
        let body = self.curly_block();
        LineType::For {
            var,
            iterable,
            body,
        }
    }

    fn function_def(&mut self) -> LineType {
        self.consume(TokenType::Kw(Kw::Function));

        // funksjon?
        let failable = self.consume_if(TokenType::Delim(Delim::Question));

        // test
        let name = self.variable();

        // (
        if !self.consume_if(TokenType::Delim(Delim::LeftParen)) {
            self.panic(
                "Expected '(' after function name",
                Some(self.current_position()),
            );
            return LineType::Noop;
        }

        // x: Integer, y: String
        let params = self.parameter_list();

        // )
        if !self.consume_if(TokenType::Delim(Delim::RightParen)) {
            self.panic(
                "Expected ')' after parameters",
                Some(self.current_position()),
            );
            return LineType::Noop;
        }

        // gir/-> Type
        let (return_type, error_type) = if self.consume_if(TokenType::Delim(Delim::Arrow)) {
            let ret_type = Some(self.variable());

            // or/? -> Error
            let err_type = if self.consume_if(TokenType::Op(Op::Or))
                || self.consume_if(TokenType::Delim(Delim::Question))
            {
                Some(self.variable())
            } else {
                None
            };

            (ret_type, err_type)
        } else {
            (None, None)
        };

        let body = self.curly_block();
        LineType::FunctionDef {
            name,
            params,
            return_type,
            error_type,
            failable,
            body,
        }
    }

    // todo
    fn parameter_list(&mut self) -> Vec<Parameter> {
        let mut params = Vec::new();

        while !matches!(
            self.current(),
            Some(TokenType::Delim(Delim::RightParen))
                | Some(TokenType::Delim(Delim::LeftCurly))
                | None
        ) {
            let param_name = self.variable();

            // Check for optional type annotation: param: Type
            let param_type = if self.consume_if(TokenType::Delim(Delim::Colon)) {
                Some(self.variable())
            } else {
                None
            };

            params.push(Parameter {
                name: param_name,
                param_type,
            });

            if self.consume_if(TokenType::Delim(Delim::Comma)) {
                continue;
            } else {
                break;
            }
        }

        params
    }

    fn return_statement(&mut self) -> LineType {
        self.consume(TokenType::Kw(Kw::Return));

        let value = if matches!(
            self.current(),
            Some(TokenType::Delim(Delim::Semicolon))
                | Some(TokenType::Delim(Delim::RightCurly))
                | Some(TokenType::Eof)
                | None
        ) {
            Expr {
                expr_type: ExprType::Null,
                position: self.current_position(),
            }
        } else {
            self.expression()
        };

        LineType::Return { value }
    }

    fn fail_statement(&mut self) -> LineType {
        self.consume(TokenType::Kw(Kw::Fail));

        let value = if matches!(
            self.current(),
            Some(TokenType::Delim(Delim::Semicolon))
                | Some(TokenType::Delim(Delim::RightCurly))
                | Some(TokenType::Eof)
                | None
        ) {
            Expr {
                expr_type: ExprType::String("Function failed".to_string()),
                position: self.current_position(),
            }
        } else {
            self.expression()
        };

        LineType::Fail { value }
    }

    fn while_statement(&mut self) -> LineType {
        self.consume(TokenType::Kw(Kw::While));

        let condition = if self.current() == Some(&TokenType::Delim(Delim::LeftCurly)) {
            self.panic(
                "Missing condition in while loop, assuming 'true'",
                Some(self.current_position()),
            );
            Expr {
                expr_type: ExprType::Bool(Bool::True),
                position: self.current_position(),
            }
        } else {
            self.expression()
        };

        let body = self.curly_block();
        LineType::While { condition, body }
    }

    fn if_statement(&mut self) -> LineType {
        self.consume(TokenType::Kw(Kw::If));

        let condition = if self.current() == Some(&TokenType::Delim(Delim::LeftCurly)) {
            self.panic("Expected condition.", Some(self.current_position()));
            Expr {
                expr_type: ExprType::Bool(Bool::True),
                position: self.current_position(),
            }
        } else {
            self.expression()
        };

        let then_block = self.curly_block();

        let else_block = if self.consume_if(TokenType::Kw(Kw::Else)) {
            Some(self.curly_block())
        } else {
            None
        };

        LineType::If {
            condition,
            then_block,
            else_block,
        }
    }

    // assigns the value to the variable
    fn assign(&mut self) -> LineType {
        self.consume(TokenType::Kw(Kw::Set));
        let name = self.variable();

        // Check for optional type annotation: sett x: Type = value
        let type_name = if self.consume_if(TokenType::Delim(Delim::Colon)) {
            Some(self.variable()) // Parse type name as identifier
        } else {
            None
        };

        if !self.consume_if(TokenType::Assign(Assign::To)) {
            self.panic(
                "Expected '=' after variable name",
                Some(self.current_position()),
            );
            return LineType::Noop;
        }

        let value = self.expression();
        LineType::Declare {
            name,
            type_name,
            value,
        }
    }

    // precedence (low to high): OR -> AND -> Unary -> EQs -> Additive -> Multiplicative -> Atomic
    fn expression(&mut self) -> Expr {
        self.logical_or()
    }

    // magic, dont worry about it
    fn binary(&mut self, mut next_level: impl FnMut(&mut Self) -> Expr, ops: &[Op]) -> Expr {
        let mut left = next_level(self);

        while let Some(TokenType::Op(op)) = self.current() {
            if !ops.contains(op) {
                break;
            }

            let pos = self.current_position();
            let op = op.clone();
            self.next();
            let right = next_level(self);

            left = Expr {
                expr_type: ExprType::Calc {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                position: pos,
            };
        }

        left
    }

    fn logical_or(&mut self) -> Expr {
        self.binary(|p| p.logical_and(), &[Op::Or])
    }

    fn logical_and(&mut self) -> Expr {
        self.binary(|p| p.unary(), &[Op::And])
    }

    fn unary(&mut self) -> Expr {
        let pos = self.current_position();

        let expr_type = match self.current() {
            Some(TokenType::Op(Op::Not)) => {
                self.next();
                let expr = self.unary();
                ExprType::Calc {
                    left: Box::new(expr),
                    op: Op::Not,
                    right: Box::new(Expr {
                        expr_type: ExprType::Null,
                        position: pos.clone(),
                    }),
                }
            }
            Some(TokenType::Op(Op::Subtract)) => {
                self.next();
                let expr = self.unary();
                ExprType::Calc {
                    left: Box::new(Expr {
                        expr_type: ExprType::Null,
                        position: pos.clone(),
                    }),
                    op: Op::Subtract,
                    right: Box::new(expr),
                }
            }
            _ => return self.comparison(),
        };

        Expr {
            expr_type,
            position: pos,
        }
    }

    fn comparison(&mut self) -> Expr {
        let mut left = self.addition();

        while let Some(TokenType::Comp(comp)) = self.current() {
            let pos = self.current_position();
            let comp = comp.clone();
            self.next();
            let right = self.addition();
            left = Expr {
                expr_type: ExprType::Comp {
                    left: Box::new(left),
                    op: comp,
                    right: Box::new(right),
                },
                position: pos,
            };
        }

        left
    }

    fn addition(&mut self) -> Expr {
        self.binary(|p| p.multiplication(), &[Op::Add, Op::Subtract])
    }

    fn multiplication(&mut self) -> Expr {
        self.binary(|p| p.atom(), &[Op::Multiply, Op::Divide, Op::Modulo])
    }

    fn atom(&mut self) -> Expr {
        let pos = self.current_position();

        let Some(token) = self.current() else {
            self.panic("Expected expression, found EOF", Some(pos.clone()));
            return Expr {
                expr_type: ExprType::Null,
                position: pos,
            };
        };

        let expr_type = match token {
            TokenType::Literal(Literal::Bool(bool)) => {
                let bool = bool.clone();
                self.next();
                ExprType::Bool(bool)
            }
            TokenType::Literal(Literal::Number(n)) => {
                let value = *n;
                self.next();

                if self.current() == Some(&TokenType::Delim(Delim::Dot)) {
                    let next = self.tokens.get(self.position + 1).map(|t| &t.token_type);
                    if let Some(TokenType::Literal(Literal::Number(decimal_part))) = next {
                        let decimal = *decimal_part;
                        self.next();
                        self.next();

                        // Convert decimal part (e.g., 5 becomes 0.5, 25 becomes 0.25)
                        let decimal_places = decimal.to_string().len() as f64;
                        let mut value = value as f64;
                        value += decimal as f64 / 10_f64.powf(decimal_places);

                        return Expr {
                            expr_type: ExprType::Float(value),
                            position: pos,
                        };
                    }
                }

                ExprType::Integer(value)
            }
            TokenType::Literal(Literal::String(string)) => {
                let value = string.clone();
                self.next();
                ExprType::String(value)
            }
            TokenType::Literal(Literal::Var(name)) => {
                let name = name.clone();
                self.next();

                // function
                if self.current() == Some(&TokenType::Delim(Delim::LeftParen)) {
                    if self.current() == Some(&TokenType::Delim(Delim::LeftParen)) {
                        // Parse function call inline
                        self.consume(TokenType::Delim(Delim::LeftParen));
                        let args = if self.consume_if(TokenType::Delim(Delim::RightParen)) {
                            Vec::new()
                        } else {
                            let args = self.comma_list(|parser| Some(parser.expression()));
                            self.consume(TokenType::Delim(Delim::RightParen));
                            args
                        };
                        ExprType::Call { name, args }
                    } else {
                        ExprType::Var(name)
                    }
                } else {
                    ExprType::Var(name)
                }
            }
            TokenType::Delim(Delim::LeftParen) => {
                self.consume(TokenType::Delim(Delim::LeftParen));
                let expr = self.expression();
                self.consume(TokenType::Delim(Delim::RightParen));
                return expr;
            }
            TokenType::Delim(Delim::LeftSquare) => {
                self.consume(TokenType::Delim(Delim::LeftSquare));

                let elements = if self.consume_if(TokenType::Delim(Delim::RightSquare)) {
                    Vec::new()
                } else {
                    let elements = self.comma_list(|parser| Some(parser.expression()));
                    self.consume(TokenType::Delim(Delim::RightSquare));
                    elements
                };

                ExprType::Array(elements)
            }
            TokenType::Delim(Delim::LeftCurly) => {
                self.consume(TokenType::Delim(Delim::LeftCurly));

                let pairs = if self.consume_if(TokenType::Delim(Delim::RightCurly)) {
                    Vec::new()
                } else {
                    let pairs = self.comma_list(|parser| {
                        let key = match parser.current() {
                            Some(TokenType::Literal(Literal::String(s))) => {
                                let key = s.clone();
                                parser.next();
                                key
                            }
                            Some(TokenType::Literal(Literal::Var(s))) => {
                                let key = s.clone();
                                parser.next();
                                key
                            }
                            _ => {
                                parser.diag.error(
                                    "Expected string or identifier as map key",
                                    Some(parser.current_position()),
                                );
                                return None;
                            }
                        };

                        if !parser.consume(TokenType::Delim(Delim::Colon)) {
                            parser.diag.error(
                                "Expected ':' after map key",
                                Some(parser.current_position()),
                            );
                            return None;
                        }
                        let value = parser.expression();
                        Some((key, value))
                    });
                    self.consume(TokenType::Delim(Delim::RightCurly));
                    pairs
                };

                ExprType::Map(pairs)
            }
            _ => {
                self.panic(
                    &format!("Expected expression, found {}", token.display()),
                    Some(pos.clone()),
                );
                self.next(); // bad token
                ExprType::Null
            }
        };

        // indexing
        let mut expr = Expr {
            expr_type,
            position: pos,
        };
        while self.consume_if(TokenType::Delim(Delim::LeftSquare)) {
            let index = self.expression();
            self.consume(TokenType::Delim(Delim::RightSquare));
            expr = Expr {
                expr_type: ExprType::Index {
                    array: Box::new(expr),
                    index: Box::new(index),
                },
                position: self.current_position(),
            };
        }

        // error handling
        if self.current() == Some(&TokenType::Kw(Kw::Catch)) {
            let catch_pos = self.current_position();
            self.next();

            let error_var = if matches!(self.current(), Some(TokenType::Literal(Literal::Var(_)))) {
                if let Some(next_token) = self.tokens.get(self.position + 1) {
                    if next_token.token_type == TokenType::Delim(Delim::LeftCurly) {
                        Some(self.variable())
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };

            let body = self.curly_block();
            expr = Expr {
                expr_type: ExprType::OrHandle {
                    expr: Box::new(expr),
                    error_var,
                    body,
                },
                position: catch_pos,
            };
        }

        expr
    }
}
