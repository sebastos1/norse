use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn execute_line(&mut self, line: Line) -> ControlFlow {
        match line.line_type {
            LineType::FunctionDef { .. } => ControlFlow::None,
            LineType::Noop => ControlFlow::None,

            LineType::Import { module, items } => {
                match self.load_module(&module) {
                    Ok(module_program) => {
                        for item in items {
                            let import_name = item.alias.as_ref().unwrap_or(&item.name);
                            if !self.import_function(&module_program, &item.name, import_name) {
                                self.diag.error(
                                    &format!(
                                        "Function '{}' not found in module '{}'",
                                        item.name, module
                                    ),
                                    Some(line.position.clone()),
                                );
                            }
                        }
                    }
                    Err(err) => self.diag.error(
                        &format!("Failed to load module '{}': {}", module, err),
                        Some(line.position),
                    ),
                }
                ControlFlow::None
            }

            LineType::Declare { name, type_name, value } => match self.eval_expr(value) {
                EvalResult::Success(val) => {
                    let explicit_type = if let Some(type_name) = type_name {
                        if let Some(expected_type) = Type::from_string(&type_name) {
                            if !val.matches_type(&expected_type) {
                                self.diag.error(
                                    &format!(
                                        "Type mismatch: expected {}, got {}",
                                        type_name,
                                        format!("{:?}", val.get_type()).to_lowercase()
                                    ),
                                    Some(line.position),
                                );
                            }
                            Some(expected_type)
                        } else {
                            self.diag.error(
                                &format!("Unknown type '{}'", type_name),
                                Some(line.position),
                            );
                            None
                        }
                    } else {
                        None
                    };

                    self.set_variable(name, val, explicit_type);
                    ControlFlow::None
                }
                EvalResult::Failure(Value::Error(err)) => {
                    self.diag.error(&err.message, Some(err.position));
                    ControlFlow::None
                }
                EvalResult::Failure(other_val) => {
                    self.diag.error(
                        &format!("Cannot assign failed value: {}", value_to_string(other_val)),
                        Some(line.position),
                    );
                    ControlFlow::None
                }
            },

            LineType::Reassign { name, value } => match self.eval_expr(value) {
                EvalResult::Success(val) => {
                    if !self.update_variable(&name, val) {
                        if self.get_variable(&name).is_some() {
                            self.diag.error(
                                &format!("Cannot assign to variable '{}': type mismatch", name),
                                Some(line.position),
                            );
                        } else {
                            self.diag.error(
                                &format!("Variable '{}' not declared", name),
                                Some(line.position),
                            );
                        }
                    }
                    ControlFlow::None
                }
                EvalResult::Failure(Value::Error(err)) => {
                    self.diag.error(&err.message, Some(err.position));
                    ControlFlow::None
                }
                EvalResult::Failure(other_val) => {
                    self.diag.error(
                        &format!("Cannot assign failed value: {}", value_to_string(other_val)),
                        Some(line.position),
                    );
                    ControlFlow::None
                }
            },

            LineType::Break => ControlFlow::Break,
            LineType::Continue => ControlFlow::Continue,

            LineType::Return { value } => match self.eval_expr(value) {
                EvalResult::Success(val) => ControlFlow::Return(EvalResult::Success(val)),
                EvalResult::Failure(err) => ControlFlow::Return(EvalResult::Failure(err)),
            },

            LineType::Call(expr) => match self.eval_expr(expr) {
                EvalResult::Success(_) => ControlFlow::None,
                EvalResult::Failure(Value::Error(err)) => {
                    self.diag.error(&err.message, Some(err.position));
                    ControlFlow::None
                }
                EvalResult::Failure(other_val) => {
                    self.diag.error(
                        &format!("Unhandled failure: {}", value_to_string(other_val)),
                        Some(line.position),
                    );
                    ControlFlow::None
                }
            },

            LineType::Fail { value } => match self.eval_expr(value) {
                EvalResult::Success(val) => ControlFlow::Return(EvalResult::Failure(val)),
                EvalResult::Failure(err) => ControlFlow::Return(EvalResult::Failure(err)),
            },

            LineType::If { condition, then_block, else_block } => match self.eval_expr(condition) {
                EvalResult::Success(cond) => {
                    if self.is_truthy(cond) {
                        self.execute_block(then_block)
                    } else if let Some(block) = else_block {
                        self.execute_block(block)
                    } else {
                        ControlFlow::None
                    }
                }
                EvalResult::Failure(Value::Error(err)) => {
                    self.diag.error(
                        &format!("Condition failed: {}", err.message),
                        Some(err.position),
                    );
                    ControlFlow::None
                }
                EvalResult::Failure(other_val) => {
                    self.diag.error(
                        &format!("Condition failed: {}", value_to_string(other_val)),
                        Some(line.position),
                    );
                    ControlFlow::None
                }
            },

            LineType::While { condition, body } => {
                loop {
                    match self.eval_expr(condition.clone()) {
                        EvalResult::Success(cond_val) => {
                            if !self.is_truthy(cond_val) {
                                break;
                            }

                            match self.execute_block_unscoped(body.clone()) {
                                ControlFlow::Break => break,
                                ControlFlow::Continue => continue,
                                ControlFlow::Return(result) => return ControlFlow::Return(result),
                                ControlFlow::None => {}
                            }
                        }
                        EvalResult::Failure(Value::Error(err)) => {
                            self.diag.error(
                                &format!("While condition failed: {}", err.message),
                                Some(err.position),
                            );
                            break;
                        }
                        EvalResult::Failure(other_val) => {
                            self.diag.error(
                                &format!("While condition failed: {}", value_to_string(other_val)),
                                Some(line.position),
                            );
                            break;
                        }
                    }
                }
                ControlFlow::None
            }

            LineType::For {
                var_name,
                iterable,
                body,
            } => match self.eval_expr(iterable) {
                EvalResult::Success(iterable_value) => {
                    self.execute_for_loop(var_name, iterable_value, body, line.position)
                }
                EvalResult::Failure(Value::Error(err)) => {
                    self.diag.error(
                        &format!("For loop iterable failed: {}", err.message),
                        Some(err.position),
                    );
                    ControlFlow::None
                }
                EvalResult::Failure(other_val) => {
                    self.diag.error(
                        &format!("For loop iterable failed: {}", value_to_string(other_val)),
                        Some(line.position),
                    );
                    ControlFlow::None
                }
            },
        }
    }

    pub(super) fn execute_for_loop(
        &mut self,
        var: String,
        iterable_value: Value,
        body: Block,
        line_pos: Position,
    ) -> ControlFlow {
        self.push_scope();
        let result = match iterable_value {
            Value::Array(arr) => {
                for item in arr {
                    self.set_variable(var.clone(), item, None);
                    let result = self.execute_block_unscoped(body.clone());
                    match result {
                        ControlFlow::Break => break,
                        ControlFlow::Continue => continue,
                        ControlFlow::Return(result) => return ControlFlow::Return(result),
                        ControlFlow::None => {}
                    }
                }
                ControlFlow::None
            }
            Value::Map(map) => {
                for (key, _value) in map {
                    self.set_variable(var.clone(), Value::String(key), None);
                    let result = self.execute_block_unscoped(body.clone());
                    match result {
                        ControlFlow::Break => break,
                        ControlFlow::Continue => continue,
                        ControlFlow::Return(result) => return ControlFlow::Return(result),
                        ControlFlow::None => {}
                    }
                }
                ControlFlow::None
            }
            Value::String(s) => {
                let chars: Vec<char> = s.chars().collect();
                for ch in chars {
                    self.set_variable(var.clone(), Value::String(ch.to_string()), None);
                    let result = self.execute_block_unscoped(body.clone());
                    match result {
                        ControlFlow::Break => break,
                        ControlFlow::Continue => continue,
                        ControlFlow::Return(result) => return ControlFlow::Return(result),
                        ControlFlow::None => {}
                    }
                }
                ControlFlow::None
            }
            _ => {
                self.diag.error(
                    "Can only iterate over arrays, strings, and maps",
                    Some(line_pos),
                );
                ControlFlow::None
            }
        };

        self.pop_scope();
        result
    }

    pub(super) fn execute_block(&mut self, block: Block) -> ControlFlow {
        self.push_scope();

        let mut result = ControlFlow::None;
        for line in block.lines {
            match self.execute_line(line) {
                ControlFlow::None => continue,
                other => {
                    result = other;
                    break;
                }
            }
        }

        self.pop_scope();
        result
    }

    pub(super) fn execute_block_unscoped(&mut self, block: Block) -> ControlFlow {
        let mut result = ControlFlow::None;
        for line in block.lines {
            match self.execute_line(line) {
                ControlFlow::None => continue,
                other => {
                    result = other;
                    break;
                }
            }
        }
        result
    }
}