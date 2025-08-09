use super::*;

impl<'a> Parser<'a> {
    // assigns the value to the variable
    pub(super) fn assign(&mut self) -> LineType {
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

    pub(super) fn reassign(&mut self) -> LineType {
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

    pub(super) fn compound_assign(&self, name: &str, op: Op, right: Expr, pos: Position) -> Expr {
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

    pub(super) fn import_statement(&mut self) -> LineType {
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

    pub(super) fn for_statement(&mut self) -> LineType {
        self.consume(TokenType::Kw(Kw::For));
        let var_name = self.variable();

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
            var_name,
            iterable,
            body,
        }
    }

    pub(super) fn function_def(&mut self) -> LineType {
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

    pub(super) fn parameter_list(&mut self) -> Vec<Parameter> {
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

    pub(super) fn return_statement(&mut self) -> LineType {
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

    pub(super) fn fail_statement(&mut self) -> LineType {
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

    pub(super) fn while_statement(&mut self) -> LineType {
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

    pub(super) fn if_statement(&mut self) -> LineType {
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
            if self.current() == Some(&TokenType::Kw(Kw::If)) {
                Some(Block { lines: vec![Line { line_type: self.if_statement(), position: self.current_position() }] })
            } else {
                Some(self.curly_block())
            }
        } else {
            None
        };

        LineType::If {
            condition,
            then_block,
            else_block,
        }
    }
}