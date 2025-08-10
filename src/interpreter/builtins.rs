use super::*;

impl<'a> Interpreter<'a> {
    fn eval_max(&mut self, args: Vec<Expr>) -> EvalResult {
        let mut values = Vec::new();
        for arg in args {
            match self.eval_expr(arg) {
                EvalResult::Success(val) => values.push(val),
                EvalResult::Failure(err) => return EvalResult::Failure(err),
            }
        }

        let has_float = values.iter().any(|v| matches!(v, Value::Float(_)));

        if has_float {
            let max = values
                .into_iter()
                .filter_map(|v| match v {
                    Value::Integer(n) => Some(n as f64),
                    Value::Float(n) => Some(n),
                    _ => None,
                })
                .fold(f64::NEG_INFINITY, f64::max);
            EvalResult::success(Value::Float(max))
        } else {
            let max = values
                .into_iter()
                .filter_map(|v| match v {
                    Value::Integer(n) => Some(n),
                    _ => None,
                })
                .max()
                .unwrap_or(0);
            EvalResult::success(Value::Integer(max))
        }
    }

    pub(super) fn eval_call(&mut self, name: String, args: Vec<Expr>, pos: Position) -> EvalResult {
        match name.as_str() {
            "print" => {
                if args.is_empty() {
                    return EvalResult::success(Value::Null);
                }
                self.eval_expr(args[0].clone()).and_then(|val| {
                    println!("{}", value_to_string(val));
                    EvalResult::success(Value::Null)
                })
            }
            "input" => {
                let mut input = String::new();
                match std::io::stdin().read_line(&mut input) {
                    Ok(_) => EvalResult::success(Value::String(input.trim().to_string())),
                    Err(_) => EvalResult::failure("Failed to read input", pos),
                }
            }
            "max" => self.eval_max(args),

            // clear screen
            "clear" => {
                print!("\x1b[2J\x1b[H");
                EvalResult::success(Value::Null)
            }

            // temporary array mutability builtin
            "array_set" => {
                let array_result = self.eval_expr(args[0].clone());
                let index_result = self.eval_expr(args[1].clone());
                let value_result = self.eval_expr(args[2].clone());
                
                array_result.combine_with(index_result, |arr_val, idx_val| {
                    value_result.and_then(|new_val| {
                        match (arr_val, idx_val) {
                            (Value::Array(mut arr), Value::Integer(idx)) => {
                                if idx < 0 || idx as usize >= arr.len() {
                                    EvalResult::failure(&format!("Array index {} out of bounds", idx), pos)
                                } else {
                                    arr[idx as usize] = new_val;
                                    EvalResult::success(Value::Array(arr))
                                }
                            }
                            _ => EvalResult::failure("array_set requires array and integer index", pos)
                        }
                    })
                })
            }

            _ => self.eval_user_function(name, args, pos),
        }
    }

}