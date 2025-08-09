use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn eval_max(&mut self, args: Vec<Expr>) -> EvalResult {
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
            _ => self.eval_user_function(name, args, pos),
        }
    }

}