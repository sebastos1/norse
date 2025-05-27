use std::collections::HashMap;
use crate::parser::*;
use crate::tokens::*;
use crate::error::*;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(i32),
    String(String),
    Bool(bool),
    Array(Vec<Value>),
    Map(HashMap<String, Value>),
    Null,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlFlow {
    None,
    Return(Value),
    Break,
    Continue,
}

pub struct Interpreter {
    variables: HashMap<String, Value>,
    functions: HashMap<String, (Vec<String>, Block)>, // (params, body)
}

impl Interpreter {
    pub fn new() -> Self {
        Interpreter {
            variables: HashMap::new(),
            functions: HashMap::new(),
        }
    }

    pub fn run(&mut self, program: Program) -> Result<(), RuntimeError> {
        for line in program.lines {
            match self.execute_line(line)? {
                ControlFlow::Return(_) => break,  // Top-level return exits program
                ControlFlow::Break | ControlFlow::Continue => {
                    return Err(self.runtime_error("Break/continue outside of loop", None));
                }
                ControlFlow::None => {}
            }
        }
        Ok(())
    }

    fn runtime_error(&self, message: &str, position: Option<Position>) -> RuntimeError {
        RuntimeError {
            message: message.to_string(),
            position,
        }
    }

    fn execute_line(&mut self, line: Line) -> Result<ControlFlow, RuntimeError> {
        // println!("🔹 Executing: {:?}", line);
        match line {
            Line::Assign { name, value } => {
                let val = self.eval_expr(value)?;
                self.variables.insert(name, val);
                Ok(ControlFlow::None)
            }
            Line::Break => Ok(ControlFlow::Break),
            Line::Continue => Ok(ControlFlow::Continue),
            Line::Return { value } => {
                let val = self.eval_expr(value)?;
                Ok(ControlFlow::Return(val))
            }
            Line::Call(expr) => {
                self.eval_expr(expr)?;
                Ok(ControlFlow::None)
            }
            Line::FunctionDef { name, params, body } => {
                self.functions.insert(name, (params, body));
                Ok(ControlFlow::None)
            }
            Line::If { condition, then_block, else_block } => {
                let cond = self.eval_expr(condition)?;
                if self.is_truthy(cond) {
                    self.execute_block(then_block)
                } else if let Some(block) = else_block {
                    self.execute_block(block)
                } else {
                    Ok(ControlFlow::None)
                }
            }
            Line::While { condition, body } => {
                loop {
                    let cond_val = self.eval_expr(condition.clone())?;
                    if !self.is_truthy(cond_val) {
                        break
                    }
                    
                    match self.execute_block(body.clone())? {
                        ControlFlow::Break => break,
                        ControlFlow::Continue => continue,
                        ControlFlow::Return(val) => return Ok(ControlFlow::Return(val)),
                        ControlFlow::None => {}
                    }
                }
                Ok(ControlFlow::None)
            }
            Line::For { var, iterable, body } => {
                let iterable_value = self.eval_expr(iterable)?;
                
                match iterable_value {
                    Value::Array(arr) => {
                        let saved_var = self.variables.get(&var).cloned();
                        
                        for item in arr {
                            self.variables.insert(var.clone(), item);
                            
                            match self.execute_block(body.clone())? {
                                ControlFlow::Break => break,
                                ControlFlow::Continue => continue,
                                ControlFlow::Return(val) => {
                                    // Restore variable before returning
                                    if let Some(saved) = saved_var {
                                        self.variables.insert(var, saved);
                                    } else {
                                        self.variables.remove(&var);
                                    }
                                    return Ok(ControlFlow::Return(val));
                                }
                                ControlFlow::None => {}
                            }
                        }
                        
                        // Restore variable
                        if let Some(saved) = saved_var {
                            self.variables.insert(var, saved);
                        } else {
                            self.variables.remove(&var);
                        }
                        
                        Ok(ControlFlow::None)
                    }
                    Value::Map(map) => {  // Add this case!
                        let saved_var = self.variables.get(&var).cloned();
                        
                        for (key, _value) in map {  // Iterate over keys by default
                            self.variables.insert(var.clone(), Value::String(key));
                            
                            match self.execute_block(body.clone())? {
                                ControlFlow::Break => break,
                                ControlFlow::Continue => continue,
                                ControlFlow::Return(val) => {
                                    if let Some(saved) = saved_var {
                                        self.variables.insert(var, saved);
                                    } else {
                                        self.variables.remove(&var);
                                    }
                                    return Ok(ControlFlow::Return(val));
                                }
                                ControlFlow::None => {}
                            }
                        }
                        
                        if let Some(saved) = saved_var {
                            self.variables.insert(var, saved);
                        } else {
                            self.variables.remove(&var);
                        }
                        
                        Ok(ControlFlow::None)
                    }
                    Value::String(s) => {
                        let saved_var = self.variables.get(&var).cloned();
                        
                        for ch in s.chars() {
                            self.variables.insert(var.clone(), Value::String(ch.to_string()));
                            
                            match self.execute_block(body.clone())? {
                                ControlFlow::Break => break,
                                ControlFlow::Continue => continue,
                                ControlFlow::Return(val) => {
                                    if let Some(saved) = saved_var {
                                        self.variables.insert(var, saved);
                                    } else {
                                        self.variables.remove(&var);
                                    }
                                    return Ok(ControlFlow::Return(val));
                                }
                                ControlFlow::None => {}
                            }
                        }
                        
                        if let Some(saved) = saved_var {
                            self.variables.insert(var, saved);
                        } else {
                            self.variables.remove(&var);
                        }
                        
                        Ok(ControlFlow::None)
                    }
                    _ => Err(self.runtime_error("Can only iterate over arrays, strings, and maps", None)),
                }
            }
            Line::Noop => Ok(ControlFlow::None),
        }
    }

    fn execute_block(&mut self, block: Block) -> Result<ControlFlow, RuntimeError> {
        for line in block.lines {
            match self.execute_line(line)? {
                ControlFlow::None => continue,
                other => return Ok(other),
            }
        }
        Ok(ControlFlow::None)
    }

    fn eval_expr(&mut self, expr: Expr) -> Result<Value, RuntimeError> {
        match expr.expr_type {
            ExprType::Null => Ok(Value::Null),
            ExprType::Bool(b) => {
                let rust_bool = match b {
                    Bool::True => true,
                    Bool::False => false,
                };
                Ok(Value::Bool(rust_bool))
            },
            ExprType::Number(n) => Ok(Value::Number(n)),
            ExprType::String(s) => Ok(Value::String(s)),
            ExprType::Var(name) => {
                self.variables.get(&name)
                    .cloned()
                    .ok_or_else(|| self.runtime_error(format!("Undefined variable '{}'", name).as_str(), Some(expr.position)))
            }
            ExprType::Call { name, args } => {
                // Built-in functions
                match name.as_str() {
                    "print" => {
                        if !args.is_empty() {
                            let val = self.eval_expr(args[0].clone())?;
                            println!("{}", self.value_to_string(val));
                        }
                        Ok(Value::Null)
                    }
                    "input" => {
                        let mut input = String::new();
                        std::io::stdin().read_line(&mut input).unwrap();
                        Ok(Value::String(input.trim().to_string()))
                    }
                    "max" => {
                        let vals: Result<Vec<_>, _> = args.into_iter()
                            .map(|arg| self.eval_expr(arg))
                            .collect();
                        let vals = vals?;
                        
                        let max = vals.into_iter()
                            .filter_map(|v| match v { Value::Number(n) => Some(n), _ => None })
                            .max()
                            .unwrap_or(0);
                        Ok(Value::Number(max))
                    }
                    _ => {
                        // user defined
                        if let Some((params, body)) = self.functions.get(&name).cloned() {
                            self.call_function(params, body, args, expr.position)
                        } else {
                            Err(self.runtime_error(format!("Undefined function '{}'", name).as_str(), Some(expr.position)))
                        }
                    }
                }
            }
            ExprType::Calc { left, op, right } => {
                let l = self.eval_expr(*left)?;
                let r = self.eval_expr(*right)?;
                self.apply_calc(l, op, r, expr.position)
            }
            ExprType::Comp { left, op, right } => {
                let l = self.eval_expr(*left)?;
                let r = self.eval_expr(*right)?;
                self.apply_comp(l, op, r, expr.position)
            }
            ExprType::Array(elements) => {
                let values: Result<Vec<_>, _> = elements.into_iter()
                    .map(|elem| self.eval_expr(elem))
                    .collect();
                Ok(Value::Array(values?))
            }
            ExprType::Map(pairs) => {
                let mut map = HashMap::new();
                for (key, value_expr) in pairs {
                    let value = self.eval_expr(value_expr)?;
                    map.insert(key, value);
                }
                Ok(Value::Map(map))
            }
            ExprType::Index { array, index } => {
                let arr_val = self.eval_expr(*array)?;
                let idx_val = self.eval_expr(*index)?;
                
                match (arr_val, idx_val) {
                    (Value::Array(arr), Value::Number(idx)) => {
                        if idx < 0 || idx as usize >= arr.len() {
                            Err(RuntimeError {
                                message: format!("Array index {} out of bounds", idx),
                                position: Some(expr.position),
                            })
                        } else {
                            Ok(arr[idx as usize].clone())
                        }
                    }
                    (Value::Map(map), Value::String(key)) => {  // Add this case!
                        Ok(map.get(&key).cloned().unwrap_or(Value::Null))
                    }
                    (Value::String(s), Value::Number(idx)) => {
                        let chars: Vec<char> = s.chars().collect();
                        if idx < 0 || idx as usize >= chars.len() {
                            Err(RuntimeError {
                                message: format!("String index {} out of bounds", idx),
                                position: Some(expr.position),
                            })
                        } else {
                            Ok(Value::String(chars[idx as usize].to_string()))
                        }
                    }
                    _ => Err(RuntimeError {
                        message: "Invalid indexing operation".to_string(),
                        position: Some(expr.position),
                    })
                }
            }
        }
    }

    fn call_function(&mut self, params: Vec<String>, body: Block, args: Vec<Expr>, call_pos: Position) -> Result<Value, RuntimeError> {
        if params.len() != args.len() {
            return Err(self.runtime_error(format!("Expected {} arguments, got {}", params.len(), args.len()).as_str(), Some(call_pos)));
        }

        let saved_vars = self.variables.clone();

        for (param, arg) in params.iter().zip(args) {
            let val = self.eval_expr(arg)?;
            self.variables.insert(param.clone(), val);
        }

        let result = match self.execute_block(body)? {
            ControlFlow::Return(val) => val,
            ControlFlow::Break | ControlFlow::Continue => {
                self.variables = saved_vars;
                return Err(self.runtime_error("Break/continue not allowed in function", Some(call_pos)));
            }
            ControlFlow::None => Value::Null,
        };

        self.variables = saved_vars;
        Ok(result)
    }

    fn apply_calc(&self, left: Value, op: Op, right: Value, call_pos: Position) -> Result<Value, RuntimeError> {
        match (&left, &op, &right) {
            (Value::Number(a), Op::Add, Value::Number(b)) => Ok(Value::Number(a + b)),
            (Value::Number(a), Op::Subtract, Value::Number(b)) => Ok(Value::Number(a - b)),
            (Value::Number(a), Op::Multiply, Value::Number(b)) => Ok(Value::Number(a * b)),
            (Value::Number(a), Op::Divide, Value::Number(b)) => {
                if *b == 0 { return Err(self.runtime_error("Division by 0", Some(call_pos))); }
                Ok(Value::Number(a / b))
            }
            (Value::Number(a), Op::Modulo, Value::Number(b)) => {
                if *b == 0 { return Err(self.runtime_error("Modulo by 0", Some(call_pos))); }
                Ok(Value::Number(a % b))
            }
            
            // Logical operations
            (Value::Bool(a), Op::And, Value::Bool(b)) => Ok(Value::Bool(*a && *b)),
            (Value::Bool(a), Op::Or, Value::Bool(b)) => Ok(Value::Bool(*a || *b)),
            (Value::Bool(a), Op::Not, _) => Ok(Value::Bool(!*a)),
            
            // String concatenation
            (Value::String(a), Op::Add, Value::String(b)) => Ok(Value::String(a.to_owned() + &b)),
            (Value::String(a), Op::Add, Value::Number(b)) => Ok(Value::String(a.to_owned() + &b.to_string())),
            
            _ => Err(self.runtime_error(format!("Invalid calc operation: {:?} {:?} {:?}", left, op, right).as_str(), Some(call_pos))),
        }
    }
    
    fn apply_comp(&self, left: Value, op: Comp, right: Value, call_pos: Position) -> Result<Value, RuntimeError> {
        match (&left, &op, &right) {
            (Value::Number(a), Comp::Equals, Value::Number(b)) => Ok(Value::Bool(a == b)),
            (Value::Number(a), Comp::NotEquals, Value::Number(b)) => Ok(Value::Bool(a != b)),
            (Value::Number(a), Comp::Less, Value::Number(b)) => Ok(Value::Bool(a < b)),
            (Value::Number(a), Comp::LessOrEq, Value::Number(b)) => Ok(Value::Bool(a <= b)),
            (Value::Number(a), Comp::Larger, Value::Number(b)) => Ok(Value::Bool(a > b)),
            (Value::Number(a), Comp::LargerOrEq, Value::Number(b)) => Ok(Value::Bool(a >= b)),
            
            // String comparisons
            (Value::String(a), Comp::Equals, Value::String(b)) => Ok(Value::Bool(a == b)),
            (Value::String(a), Comp::NotEquals, Value::String(b)) => Ok(Value::Bool(a != b)),

            (Value::Bool(a), Comp::Equals, Value::Bool(b)) => Ok(Value::Bool(a == b)),
            (Value::Bool(a), Comp::NotEquals, Value::Bool(b)) => Ok(Value::Bool(a != b)),
            
            _ => Err(self.runtime_error(format!("Invalid comparison: {:?} {:?} {:?}", left, op, right).as_str(), Some(call_pos))),
        }
    }

    fn is_truthy(&self, val: Value) -> bool {
        match val {
            Value::Bool(b) => b,
            Value::Number(n) => n != 0,
            Value::String(s) => !s.is_empty(),
            Value::Null => false,
            Value::Array(arr) => !arr.is_empty(),
            Value::Map(map) => !map.is_empty(), 
        }
    }

    fn value_to_string(&self, val: Value) -> String {
        match val {
            Value::Number(n) => n.to_string(),
            Value::String(s) => s,
            Value::Bool(b) => b.to_string(),
            Value::Array(arr) => {
                let elements: Vec<String> = arr.into_iter()
                    .map(|v| self.value_to_string(v))
                    .collect();
                format!("[{}]", elements.join(", "))
            }
            Value::Map(map) => {
                let pairs: Vec<String> = map.into_iter()
                    .map(|(k, v)| format!("{}: {}", k, self.value_to_string(v)))
                    .collect();
                format!("{{{}}}", pairs.join(", "))
            }
            Value::Null => "null".to_string(),
        }
    }
}