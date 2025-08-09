use super::*;

impl<'a> Parser<'a> {
    // precedence (low to high): OR -> AND -> Unary -> EQs -> Additive -> Multiplicative -> Atomic
    pub(super) fn expression(&mut self) -> Expr {

        // dont keep expressing expressions when expressing panicking expressions
        if self.panicking {
            return Expr {
                expr_type: ExprType::Null,
                position: self.current_position(),
            };
        }

        self.logical_or()
    }

    pub(super) fn binary(&mut self, mut next_level: impl FnMut(&mut Self) -> Expr, ops: &[Op]) -> Expr {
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

    pub(super) fn logical_or(&mut self) -> Expr {
        self.binary(|p| p.logical_and(), &[Op::Or])
    }

    pub(super) fn logical_and(&mut self) -> Expr {
        self.binary(|p| p.unary(), &[Op::And])
    }

    pub(super) fn unary(&mut self) -> Expr {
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

    pub(super) fn comparison(&mut self) -> Expr {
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

    pub(super) fn addition(&mut self) -> Expr {
        self.binary(|p| p.multiplication(), &[Op::Add, Op::Subtract])
    }

    pub(super) fn multiplication(&mut self) -> Expr {
        self.binary(|p| p.atom(), &[Op::Multiply, Op::Divide, Op::Modulo])
    }

    pub(super) fn atom(&mut self) -> Expr {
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
                                parser.panic(
                                    "Expected string or identifier as map key",
                                    Some(parser.current_position()),
                                );
                                return None;
                            }
                        };

                        if !parser.consume(TokenType::Delim(Delim::Colon)) {
                            parser.panic(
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
                return Expr {
                    expr_type: ExprType::Null,
                    position: pos,
                };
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