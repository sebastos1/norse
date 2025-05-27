use std::collections::HashMap;
use crate::parser::*;
use crate::tokens::*;
use crate::error::*;

pub fn run(diag: &mut DiagList, program: Program) {
    let mut interpreter = crate::interpreter::Interpreter::new(diag);
    interpreter.run(program);
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(i32),
    String(String),
    Array(Vec<Value>),
    Map(HashMap<String, Value>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlFlow {
    None,
    Break,
    Continue,
    Return(Value),
}

pub struct Interpreter<'a> {
    variables: HashMap<String, Value>,
    functions: HashMap<String, (Vec<String>, Block)>, // (params, body)
    diag: &'a mut DiagList,
}

impl<'a> Interpreter<'a> {
    pub fn new(diag: &'a mut DiagList) -> Self {
        Interpreter {
            variables: HashMap::new(),
            functions: HashMap::new(),
            diag: diag
        }
    }

    pub fn run(&mut self, program: Program) {
        for line in program.lines {
            match self.execute_line(line) {
                ControlFlow::Return(_) => break,  // top-level return exits
                ControlFlow::Break | ControlFlow::Continue => {
                    self.diag.error("Break/continue outside of loop", None);
                }
                ControlFlow::None => {}
            }
        }
    }

    fn execute_line(&mut self, line: Line) -> ControlFlow {
        // println!("🔹 Executing: {:?}", line);
        match line.line_type {
            LineType::Noop => ControlFlow::None,
            LineType::Assign { name, value } => {
                let val = self.eval_expr(value);
                self.variables.insert(name, val);
                ControlFlow::None
            }
            LineType::Break => ControlFlow::Break,
            LineType::Continue => ControlFlow::Continue,
            LineType::Return { value } => {
                let val = self.eval_expr(value);
                ControlFlow::Return(val)
            }
            LineType::Call(expr) => {
                self.eval_expr(expr);
                ControlFlow::None
            }
            LineType::FunctionDef { name, params, body } => {
                self.functions.insert(name, (params, body));
                ControlFlow::None
            }
            LineType::If { condition, then_block, else_block } => {
                let cond = self.eval_expr(condition);
                if self.is_truthy(cond) {
                    self.execute_block(then_block)
                } else if let Some(block) = else_block {
                    self.execute_block(block)
                } else {
                    ControlFlow::None
                }
            }
            LineType::While { condition, body } => {
                loop {
                    let cond_val = self.eval_expr(condition.clone());
                    if !self.is_truthy(cond_val) {
                        break
                    }
                    
                    match self.execute_block(body.clone()) {
                        ControlFlow::Break => break,
                        ControlFlow::Continue => continue,
                        ControlFlow::Return(val) => return ControlFlow::Return(val),
                        ControlFlow::None => {}
                    }
                }
                ControlFlow::None
            }
            LineType::For { var, iterable, body } => {
                let iterable_value = self.eval_expr(iterable);
                
                match iterable_value {
                    Value::Array(arr) => {
                        let saved_var = self.variables.get(&var).cloned();
                        
                        for item in arr {
                            self.variables.insert(var.clone(), item);
                            
                            match self.execute_block(body.clone()) {
                                ControlFlow::Break => break,
                                ControlFlow::Continue => continue,
                                ControlFlow::Return(val) => {
                                    if let Some(saved) = saved_var {
                                        self.variables.insert(var, saved);
                                    } else {
                                        self.variables.remove(&var);
                                    }
                                    return ControlFlow::Return(val);
                                }
                                ControlFlow::None => {}
                            }
                        }
                        
                        if let Some(saved) = saved_var {
                            self.variables.insert(var, saved);
                        } else {
                            self.variables.remove(&var);
                        }
                        
                        ControlFlow::None
                    }
                    Value::Map(map) => {
                        let saved_var = self.variables.get(&var).cloned();
                        
                        for (key, _value) in map {
                            self.variables.insert(var.clone(), Value::String(key));
                            
                            match self.execute_block(body.clone()) {
                                ControlFlow::Break => break,
                                ControlFlow::Continue => continue,
                                ControlFlow::Return(val) => {
                                    if let Some(saved) = saved_var {
                                        self.variables.insert(var, saved);
                                    } else {
                                        self.variables.remove(&var);
                                    }
                                    return ControlFlow::Return(val);
                                }
                                ControlFlow::None => {}
                            }
                        }
                        
                        if let Some(saved) = saved_var {
                            self.variables.insert(var, saved);
                        } else {
                            self.variables.remove(&var);
                        }
                        
                        ControlFlow::None
                    }
                    Value::String(s) => {
                        let saved_var = self.variables.get(&var).cloned();
                        
                        for ch in s.chars() {
                            self.variables.insert(var.clone(), Value::String(ch.to_string()));
                            
                            match self.execute_block(body.clone()) {
                                ControlFlow::Break => break,
                                ControlFlow::Continue => continue,
                                ControlFlow::Return(val) => {
                                    if let Some(saved) = saved_var {
                                        self.variables.insert(var, saved);
                                    } else {
                                        self.variables.remove(&var);
                                    }
                                    return ControlFlow::Return(val);
                                }
                                ControlFlow::None => {}
                            }
                        }
                        
                        if let Some(saved) = saved_var {
                            self.variables.insert(var, saved);
                        } else {
                            self.variables.remove(&var);
                        }
                        
                        ControlFlow::None
                    }
                    _ => {
                        self.diag.error("Can only iterate over arrays, strings, and maps", Some(line.position));
                        ControlFlow::None
                    },
                }
            }
        }
    }

    fn execute_block(&mut self, block: Block) -> ControlFlow {
        for line in block.lines {
            match self.execute_line(line) {
                ControlFlow::None => continue,
                other => return other,
            }
        }
        ControlFlow::None
    }

    fn eval_expr(&mut self, expr: Expr) -> Value {
        let pos = expr.position.clone();
        match expr.expr_type {
            ExprType::Null => Value::Null,
            ExprType::Bool(b) => {
                let rust_bool = match b {
                    Bool::True => true,
                    Bool::False => false,
                };
                Value::Bool(rust_bool)
            },
            ExprType::Number(n) => Value::Number(n),
            ExprType::String(s) => Value::String(s),
            ExprType::Var(name) => {
                self.variables.get(&name).cloned().unwrap_or_else(|| {
                    self.diag.error(&format!("Undefined variable '{}'", name), Some(pos));
                    Value::Null
                })
            }
            ExprType::Call { name, args } => {
                // Built-in functions
                match name.as_str() {
                    "print" => {
                        if !args.is_empty() {
                            let val = self.eval_expr(args[0].clone());
                            println!("{}", self.value_to_string(val));
                        }
                        Value::Null
                    }
                    "input" => {
                        let mut input = String::new();
                        std::io::stdin().read_line(&mut input).unwrap();
                        Value::String(input.trim().to_string())
                    }
                    "max" => {
                        let vals: Vec<Value> = args.into_iter()
                            .map(|arg| self.eval_expr(arg))
                            .collect();
                        
                        let max = vals.into_iter()
                            .filter_map(|v| match v { Value::Number(n) => Some(n), _ => None })
                            .max()
                            .unwrap_or(0);
                        Value::Number(max)
                    }
                    _ => {
                        // user defined
                        if let Some((params, body)) = self.functions.get(&name).cloned() {
                            self.call_function(params, body, args, pos)
                        } else {
                            self.diag.error(&format!("Undefined function '{}'", name), Some(pos));
                            Value::Null
                        }
                    }
                }
            }
            ExprType::Calc { left, op, right } => {
                let l = self.eval_expr(*left);
                let r = self.eval_expr(*right);
                self.apply_calc(l, op, r, pos)
            }
            ExprType::Comp { left, op, right } => {
                let l = self.eval_expr(*left);
                let r = self.eval_expr(*right);
                self.apply_comp(l, op, r, pos)
            }
            ExprType::Array(elements) => {
                let values: Vec<Value> = elements.into_iter()
                    .map(|elem| self.eval_expr(elem))
                    .collect();
                Value::Array(values)
            }
            ExprType::Map(pairs) => {
                let mut map = HashMap::new();
                for (key, value_expr) in pairs {
                    let value = self.eval_expr(value_expr);
                    map.insert(key, value);
                }
                Value::Map(map)
            }
            ExprType::Index { array, index } => {
                let arr_val = self.eval_expr(*array);
                let idx_val = self.eval_expr(*index);
                
                match (arr_val, idx_val) {
                    (Value::Array(arr), Value::Number(idx)) => {
                        if idx < 0 || idx as usize >= arr.len() {
                            self.diag.error(&format!("Array index {} out of bounds", idx), Some(pos));
                            Value::Null
                        } else {
                            arr[idx as usize].clone()
                        }
                    }
                    (Value::Map(map), Value::String(key)) => {
                        map.get(&key).cloned().unwrap_or(Value::Null)
                    }
                    (Value::String(s), Value::Number(idx)) => {
                        let chars: Vec<char> = s.chars().collect();
                        if idx < 0 || idx as usize >= chars.len() {
                            self.diag.error(&format!("String index {} out of bounds", idx), Some(pos));
                            Value::Null
                        } else {
                            Value::String(chars[idx as usize].to_string())
                        }
                    }
                    _ => {
                        self.diag.error("Invalid indexing operation", Some(pos));
                        Value::Null
                    }
                }
            }
        }
    }

    fn call_function(&mut self, params: Vec<String>, body: Block, args: Vec<Expr>, call_pos: Position) -> Value {
        if params.len() != args.len() {
            self.diag.error(&format!("Expected {} arguments, got {}", params.len(), args.len()), Some(call_pos));
            return Value::Null;
        }

        let saved_vars = self.variables.clone();

        for (param, arg) in params.iter().zip(args) {
            let val = self.eval_expr(arg);
            self.variables.insert(param.clone(), val);
        }

        let result = match self.execute_block(body) {
            ControlFlow::Return(val) => val,
            ControlFlow::Break | ControlFlow::Continue => {
                self.variables = saved_vars;
                self.diag.error("Break/continue not allowed in function", Some(call_pos));
                return Value::Null;
            }
            ControlFlow::None => Value::Null,
        };

        self.variables = saved_vars;
        result
    }

    fn apply_calc(&mut self, left: Value, op: Op, right: Value, call_pos: Position) -> Value {
        match (&left, &op, &right) {
            (Value::Number(a), Op::Add, Value::Number(b)) => Value::Number(a + b),
            (Value::Number(a), Op::Subtract, Value::Number(b)) => Value::Number(a - b),
            (Value::Number(a), Op::Multiply, Value::Number(b)) => Value::Number(a * b),
            (Value::Number(a), Op::Divide, Value::Number(b)) => {
                if *b == 0 { 
                    self.diag.error("Division by zero", Some(call_pos));
                    return Value::Null;
                }
                Value::Number(a / b)
            }
            (Value::Number(a), Op::Modulo, Value::Number(b)) => {
                if *b == 0 { 
                    self.diag.error("Modulo by zero", Some(call_pos));
                    return Value::Null;
                }
                Value::Number(a % b)
            }
            
            // Logical operations
            (Value::Bool(a), Op::And, Value::Bool(b)) => Value::Bool(*a && *b),
            (Value::Bool(a), Op::Or, Value::Bool(b)) => Value::Bool(*a || *b),
            (Value::Bool(a), Op::Not, _) => Value::Bool(!*a),
            
            // String concatenation
            (Value::String(a), Op::Add, Value::String(b)) => Value::String(a.to_owned() + &b),
            (Value::String(a), Op::Add, Value::Number(b)) => Value::String(a.to_owned() + &b.to_string()),
            
            _ => {
                self.diag.error(&format!("Invalid calc operation: {:?} {:?} {:?}", left, op, right), Some(call_pos));
                Value::Null
            }
        }
    }
    
    fn apply_comp(&mut self, left: Value, op: Comp, right: Value, call_pos: Position) -> Value {
        match (&left, &op, &right) {
            (Value::Number(a), Comp::Equals, Value::Number(b)) => Value::Bool(a == b),
            (Value::Number(a), Comp::NotEquals, Value::Number(b)) => Value::Bool(a != b),
            (Value::Number(a), Comp::Less, Value::Number(b)) => Value::Bool(a < b),
            (Value::Number(a), Comp::LessOrEq, Value::Number(b)) => Value::Bool(a <= b),
            (Value::Number(a), Comp::Larger, Value::Number(b)) => Value::Bool(a > b),
            (Value::Number(a), Comp::LargerOrEq, Value::Number(b)) => Value::Bool(a >= b),
            
            // String comparisons
            (Value::String(a), Comp::Equals, Value::String(b)) => Value::Bool(a == b),
            (Value::String(a), Comp::NotEquals, Value::String(b)) => Value::Bool(a != b),

            (Value::Bool(a), Comp::Equals, Value::Bool(b)) => Value::Bool(a == b),
            (Value::Bool(a), Comp::NotEquals, Value::Bool(b)) => Value::Bool(a != b),
            
            _ => {
                self.diag.error(&format!("Invalid comparison: {:?} {:?} {:?}", left, op, right), Some(call_pos));
                Value::Bool(false)
            }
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