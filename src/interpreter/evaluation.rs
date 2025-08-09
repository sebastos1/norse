use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn eval_expr(&mut self, expr: Expr) -> EvalResult {
        let pos = expr.position.clone();
        match expr.expr_type {
            ExprType::Null => EvalResult::success(Value::Null),
            ExprType::Bool(b) => EvalResult::success(Value::Bool(b == Bool::True)),
            ExprType::Float(n) => EvalResult::success(Value::Float(n)),
            ExprType::Integer(n) => EvalResult::success(Value::Integer(n)),
            ExprType::String(s) => EvalResult::success(Value::String(s)),

            ExprType::Var(name) => match self.get_variable(&name) {
                Some(variable) => EvalResult::success(variable.value),
                None => EvalResult::failure(&format!("Undefined variable '{}'", name), pos),
            },

            ExprType::Call { name, args } => self.eval_call(name, args, pos),

            ExprType::Calc { left, op, right } => {
                let left_result = self.eval_expr(*left);
                let right_result = self.eval_expr(*right);
                left_result.combine_with(right_result, |l, r| self.apply_calc(l, op, r, pos))
            }

            ExprType::Comp { left, op, right } => {
                let left_result = self.eval_expr(*left);
                let right_result = self.eval_expr(*right);
                left_result.combine_with(right_result, |l, r| self.apply_comp(l, op, r, pos))
            }

            ExprType::Array(elements) => self.eval_array(elements),
            ExprType::Map(pairs) => self.eval_map(pairs),
            ExprType::Index { array, index } => self.eval_index(*array, *index, pos),
            ExprType::OrHandle {
                expr,
                error_var,
                body,
            } => match self.eval_expr(*expr) {
                EvalResult::Success(val) => EvalResult::success(val),
                EvalResult::Failure(error_val) => {
                    self.push_scope();
                    if let Some(var_name) = error_var {
                        self.set_variable(var_name, error_val, None);
                    }
                    let block_result = self.execute_block(body);
                    self.pop_scope();

                    match block_result {
                        ControlFlow::Return(result) => result,
                        ControlFlow::None => EvalResult::success(Value::Null),
                        ControlFlow::Break | ControlFlow::Continue => {
                            EvalResult::failure("Break/continue not allowed in error handler", pos)
                        }
                    }
                }
            },
        }
    }

    pub(super) fn eval_index(&mut self, array_expr: Expr, index_expr: Expr, pos: Position) -> EvalResult {
        let array_result = self.eval_expr(array_expr);
        let index_result = self.eval_expr(index_expr);

        array_result.combine_with(index_result, |arr_val, idx_val| match (arr_val, idx_val) {
            (Value::Array(arr), Value::Integer(idx)) => {
                if idx < 0 || idx as usize >= arr.len() {
                    EvalResult::failure(&format!("Array index {} out of bounds", idx), pos)
                } else {
                    EvalResult::success(arr[idx as usize].clone())
                }
            }
            (Value::Map(map), Value::String(key)) => {
                EvalResult::success(map.get(&key).cloned().unwrap_or(Value::Null))
            }
            (Value::String(s), Value::Integer(idx)) => {
                let chars: Vec<char> = s.chars().collect();
                if idx < 0 || idx as usize >= chars.len() {
                    EvalResult::failure(&format!("String index {} out of bounds", idx), pos)
                } else {
                    EvalResult::success(Value::String(chars[idx as usize].to_string()))
                }
            }
            (Value::Array(_), Value::Float(_)) => {
                EvalResult::failure("Array index must be an integer, not a float", pos)
            }
            (Value::String(_), Value::Float(_)) => {
                EvalResult::failure("String index must be an integer, not a float", pos)
            }
            _ => EvalResult::failure("Invalid indexing operation", pos),
        })
    }

    pub(super) fn eval_array(&mut self, elements: Vec<Expr>) -> EvalResult {
        let mut values = Vec::new();
        for elem in elements {
            match self.eval_expr(elem) {
                EvalResult::Success(val) => values.push(val),
                EvalResult::Failure(err) => return EvalResult::Failure(err),
            }
        }
        EvalResult::success(Value::Array(values))
    }

    pub(super) fn eval_map(&mut self, pairs: Vec<(String, Expr)>) -> EvalResult {
        let mut map = HashMap::new();
        for (key, value_expr) in pairs {
            match self.eval_expr(value_expr) {
                EvalResult::Success(value) => {
                    map.insert(key, value);
                }
                EvalResult::Failure(err) => return EvalResult::Failure(err),
            }
        }
        EvalResult::success(Value::Map(map))
    }

    pub(super) fn eval_user_function(&mut self, name: String, args: Vec<Expr>, pos: Position) -> EvalResult {
        let mut arg_values = Vec::new();
        for arg in args {
            match self.eval_expr(arg) {
                EvalResult::Success(val) => arg_values.push(val),
                EvalResult::Failure(err) => return EvalResult::Failure(err),
            }
        }

        if let Some(function) = self.functions.get(&name).cloned() {
            self.call_function(function, arg_values, pos)
        } else {
            EvalResult::failure(&format!("Undefined function '{}'", name), pos)
        }
    }

    pub(super) fn call_function(
        &mut self,
        function: Function,
        arg_values: Vec<Value>,
        call_pos: Position,
    ) -> EvalResult {
        if function.params.len() != arg_values.len() {
            return EvalResult::failure(
                &format!(
                    "Expected {} arguments, got {}",
                    function.params.len(),
                    arg_values.len()
                ),
                call_pos,
            );
        }

        let saved_scopes = std::mem::take(&mut self.scopes);
        self.push_scope();

        for (param, arg_value) in function.params.iter().zip(arg_values) {
            if let Some(ref param_type_name) = param.param_type {
                if let Some(expected_type) = Type::from_string(param_type_name) {
                    if !arg_value.matches_type(&expected_type) {
                        self.scopes = saved_scopes;
                        return EvalResult::failure(
                            &format!(
                                "Parameter '{}' expects {}, got {}",
                                param.name,
                                param_type_name,
                                format!("{:?}", arg_value.get_type()).to_lowercase()
                            ),
                            call_pos,
                        );
                    }
                }
            }

            let param_type = param
                .param_type
                .as_ref()
                .and_then(|type_name| Type::from_string(type_name))
                .unwrap_or_else(|| arg_value.get_type());

            self.set_variable(param.name.clone(), arg_value, Some(param_type));
        }

        let result = match self.execute_block(function.body) {
            ControlFlow::Return(EvalResult::Success(val)) => {
                if let Some(ref expected_return_type) = function.return_type {
                    if !val.matches_type(expected_return_type) {
                        self.scopes = saved_scopes;
                        return EvalResult::failure(
                            &format!(
                                "Function should return {}, got {}",
                                format!("{:?}", expected_return_type).to_lowercase(),
                                format!("{:?}", val.get_type()).to_lowercase()
                            ),
                            call_pos,
                        );
                    }
                }
                EvalResult::success(val)
            }
            ControlFlow::Return(EvalResult::Failure(val)) => {
                if let Some(ref expected_error_type) = function.error_type {
                    if !val.matches_type(expected_error_type) {
                        self.scopes = saved_scopes;
                        return EvalResult::failure(
                            &format!(
                                "Function should fail with {}, got {}",
                                format!("{:?}", expected_error_type).to_lowercase(),
                                format!("{:?}", val.get_type()).to_lowercase()
                            ),
                            call_pos,
                        );
                    }
                }
                EvalResult::Failure(val)
            }
            ControlFlow::Break | ControlFlow::Continue => {
                self.scopes = saved_scopes;
                return EvalResult::failure("Break/continue not allowed in function", call_pos);
            }
            ControlFlow::None => {
                if function.is_failable {
                    if function.return_type.is_some() {
                        EvalResult::failure("Function failed to return value", call_pos)
                    } else {
                        EvalResult::success(Value::Null)
                    }
                } else {
                    EvalResult::success(Value::Null)
                }
            }
        };

        self.scopes = saved_scopes;
        result
    }

    pub(super) fn apply_calc(&mut self, left: Value, op: Op, right: Value, pos: Position) -> EvalResult {
        match (&left, &op, &right) {
            (Value::Null, Op::Subtract, _) => {
                if let Some(num) = right.as_number() {
                    let result = if matches!(right, Value::Integer(_)) {
                        Value::Integer(-(num as i32))
                    } else {
                        Value::Float(-num)
                    };
                    EvalResult::success(result)
                } else {
                    EvalResult::failure("Cannot negate non-numeric value", pos)
                }
            }
            (_, Op::Not, Value::Null) => EvalResult::success(Value::Bool(!self.is_truthy(left))),
            _ => {
                if let Some((a, b, keep_int)) = Value::promote_numbers(&left, &right) {
                    if matches!(op, Op::Divide | Op::Modulo) && b == 0.0 {
                        let op_name = if matches!(op, Op::Divide) { "Division" } else { "Modulo" };
                        return EvalResult::failure(&format!("{} by zero", op_name), pos);
                    }

                    let result = match op {
                        Op::Add => a + b,
                        Op::Subtract => a - b,
                        Op::Multiply => a * b,
                        Op::Divide => a / b,
                        Op::Modulo => a % b,
                        _ => return self.apply_non_numeric_calc(left, op, right, pos),
                    };

                    if matches!(op, Op::Divide) || !keep_int || result.fract() != 0.0 {
                        EvalResult::success(Value::Float(result))
                    } else {
                        EvalResult::success(Value::Integer(result as i32))
                    }
                } else {
                    self.apply_non_numeric_calc(left, op, right, pos)
                }
            }
        }
    }

    pub(super) fn apply_non_numeric_calc(
        &mut self,
        left: Value,
        op: Op,
        right: Value,
        pos: Position,
    ) -> EvalResult {
        let result = match (&left, &op, &right) {
            (Value::Bool(a), Op::And, Value::Bool(b)) => Value::Bool(*a && *b),
            (Value::Bool(a), Op::Or, Value::Bool(b)) => Value::Bool(*a || *b),
            (Value::Bool(a), Op::Not, _) => Value::Bool(!*a),
            (Value::String(a), Op::Add, Value::String(b)) => Value::String(a.to_owned() + b),
            (Value::String(a), Op::Add, Value::Integer(b)) => { Value::String(a.to_owned() + &b.to_string()) }
            (Value::String(a), Op::Add, Value::Float(b)) => { Value::String(a.to_owned() + &b.to_string()) }
            (Value::String(a), Op::Add, Value::Bool(b)) => { Value::String(a.to_owned() + &b.to_string()) }
            (Value::Bool(a), Op::Add, Value::String(b)) => { Value::String(a.to_string() + b) }
            (Value::Integer(a), Op::Add, Value::String(b)) => { Value::String(a.to_string() + b) }
            (Value::Float(a), Op::Add, Value::String(b)) => { Value::String(a.to_string() + b) }
            (Value::String(a), Op::Add, Value::Null) => { Value::String(a.to_owned() + "null") }
            (Value::Null, Op::Add, Value::String(b)) => { Value::String("null".to_owned() + b) }
            (Value::Array(a), Op::Add, Value::Array(b)) => {
                let mut result = a.clone();
                result.extend_from_slice(&b);
                Value::Array(result)
            }
            _ => {
                return EvalResult::failure(
                    &format!("Invalid operation: {:?} {:?} {:?}", left, op, right),
                    pos,
                );
            }
        };
        EvalResult::success(result)
    }

    pub(super) fn apply_comp(&mut self, left: Value, op: Comp, right: Value, pos: Position) -> EvalResult {
        if let Some((a, b, _)) = Value::promote_numbers(&left, &right) {
            let result = match op {
                Comp::Equals => (a - b).abs() < f64::EPSILON,
                Comp::NotEquals => (a - b).abs() >= f64::EPSILON,
                Comp::Less => a < b,
                Comp::LessOrEq => a <= b,
                Comp::Larger => a > b,
                Comp::LargerOrEq => a >= b,
            };
            EvalResult::success(Value::Bool(result))
        } else {
            let result = match (&left, &op, &right) {
                (Value::String(a), Comp::Equals, Value::String(b)) => Value::Bool(a == b),
                (Value::String(a), Comp::NotEquals, Value::String(b)) => Value::Bool(a != b),
                (Value::Bool(a), Comp::Equals, Value::Bool(b)) => Value::Bool(a == b),
                (Value::Bool(a), Comp::NotEquals, Value::Bool(b)) => Value::Bool(a != b),
                _ => {
                    return EvalResult::failure(
                        &format!("Invalid comparison: {:?} {:?} {:?}", left, op, right),
                        pos,
                    );
                }
            };
            EvalResult::success(result)
        }
    }
}