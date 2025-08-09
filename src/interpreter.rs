use crate::error::*;
use crate::parser::*;
use crate::tokens::*;
use std::collections::HashMap;

pub fn run(diag: &mut DiagList, program: Program) {
    let mut interpreter = crate::interpreter::Interpreter::new(diag);
    interpreter.run(program);
}

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Null,
    Bool(bool),
    Float(f64),
    Integer(i32),
    String(String),
    Array(Vec<Value>),
    Map(HashMap<String, Value>),
    Error(Error),
}

impl Value {
    fn as_number(&self) -> Option<f64> {
        match self {
            Value::Integer(n) => Some(*n as f64),
            Value::Float(n) => Some(*n),
            _ => None,
        }
    }

    fn promote_numbers(left: &Value, right: &Value) -> Option<(f64, f64, bool)> {
        // Returns (left_f64, right_f64, should_result_be_int)
        match (left, right) {
            (Value::Integer(_), Value::Integer(_)) => {
                Some((left.as_number()?, right.as_number()?, true))
            }
            _ => Some((left.as_number()?, right.as_number()?, false)),
        }
    }

    fn get_type(&self) -> Type {
        match self {
            Value::Integer(_) => Type::Integer,
            Value::Float(_) => Type::Float,
            Value::String(_) => Type::String,
            Value::Bool(_) => Type::Bool,
            Value::Array(_) => Type::Array,
            Value::Map(_) => Type::Map,
            Value::Null => Type::Null,
            Value::Error(_) => Type::Error,
        }
    }

    fn matches_type(&self, expected_type: &Type) -> bool {
        self.get_type() == *expected_type
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Error {
    message: String,
    position: Position,
    // todo
}

// couldn't go long without this one huh
#[derive(Debug, Clone, PartialEq)]
enum Type {
    Null,
    Bool,
    Float,
    Integer,
    String,
    Array,
    Map,
    Error,
}

impl Type {
    fn from_string(type_name: &str) -> Option<Type> {
        match type_name {
            "Integer" => Some(Type::Integer),
            "Float" => Some(Type::Float),
            "String" => Some(Type::String),
            "Bool" => Some(Type::Bool),
            "Array" => Some(Type::Array),
            "Map" => Some(Type::Map),
            "Error" => Some(Type::Error),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
struct Variable {
    value: Value,
    var_type: Type,
}

#[derive(Debug, Clone)]
struct Function {
    params: Vec<Parameter>,
    return_type: Option<Type>,
    error_type: Option<Type>,
    is_failable: bool,
    body: Block,
}

#[derive(Debug, Clone, PartialEq)]
enum EvalResult {
    Success(Value),
    Failure(Value),
}

impl EvalResult {
    fn success(val: Value) -> Self {
        EvalResult::Success(val)
    }

    fn failure(msg: &str, pos: Position) -> Self {
        EvalResult::Failure(Value::Error(Error {
            message: msg.to_string(),
            position: pos,
        }))
    }

    // Helper to unwrap success values, propagating failures
    fn and_then<F>(self, f: F) -> EvalResult
    where
        F: FnOnce(Value) -> EvalResult,
    {
        match self {
            EvalResult::Success(val) => f(val),
            EvalResult::Failure(err) => EvalResult::Failure(err),
        }
    }

    fn combine_with<F>(self, other: EvalResult, f: F) -> EvalResult
    where
        F: FnOnce(Value, Value) -> EvalResult,
    {
        match (self, other) {
            (EvalResult::Success(a), EvalResult::Success(b)) => f(a, b),
            (EvalResult::Failure(err), _) | (_, EvalResult::Failure(err)) => {
                EvalResult::Failure(err)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum ControlFlow {
    None,
    Break,
    Continue,
    Return(EvalResult),
}

struct Interpreter<'a> {
    scopes: Vec<HashMap<String, Variable>>,
    functions: HashMap<String, Function>, // (params, body)
    diag: &'a mut DiagList,
}

impl<'a> Interpreter<'a> {
    fn new(diag: &'a mut DiagList) -> Self {
        let mut interpreter = Interpreter {
            scopes: Vec::new(),
            functions: HashMap::new(),
            diag,
        };
        // global scope
        interpreter.push_scope();
        interpreter
    }

    // scope management
    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        // don't pop global
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    // start from the inner scope
    fn get_variable(&self, name: &str) -> Option<Variable> {
        for scope in self.scopes.iter().rev() {
            if let Some(var) = scope.get(name) {
                return Some(var.clone());
            }
        }
        None
    }

    // set a variable in the innermost scope
    fn set_variable(&mut self, name: String, value: Value, explicit_type: Option<Type>) {
        if let Some(current_scope) = self.scopes.last_mut() {
            let var_type = explicit_type.unwrap_or_else(|| value.get_type());
            current_scope.insert(name, Variable { value, var_type });
        }
    }

    // updates variable in the scope where it's defined
    fn update_variable(&mut self, name: &str, new_value: Value) -> bool {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(var) = scope.get_mut(name) {
                if !new_value.matches_type(&var.var_type) {
                    return false; // Type mismatch
                }
                var.value = new_value;
                return true;
            }
        }
        false
    }

    fn run(&mut self, program: Program) {
        // collect functions. whole ass extra pass for that
        for line in &program.lines {
            if let LineType::FunctionDef {
                name,
                params,
                return_type,
                error_type,
                failable,
                body,
            } = &line.line_type
            {
                let parsed_return_type = return_type
                    .as_ref()
                    .and_then(|type_name| Type::from_string(type_name));
                let parsed_error_type = error_type
                    .as_ref()
                    .and_then(|type_name| Type::from_string(type_name));

                self.functions.insert(
                    name.clone(),
                    Function {
                        params: params.clone(),
                        return_type: parsed_return_type,
                        error_type: parsed_error_type,
                        is_failable: *failable,
                        body: body.clone(),
                    },
                );
            }
        }

        for line in program.lines {
            if matches!(line.line_type, LineType::FunctionDef { .. }) {
                continue;
            }

            match self.execute_line(line) {
                ControlFlow::Return(EvalResult::Success(_)) => break, // top-level return exits
                ControlFlow::Return(EvalResult::Failure(Value::Error(err))) => {
                    self.diag.error(
                        &format!("Unhandled failure at top level: {}", err.message),
                        Some(err.position),
                    );
                    break;
                }
                ControlFlow::Return(EvalResult::Failure(other_val)) => {
                    self.diag.error(
                        &format!(
                            "Unhandled failure at top level: {}",
                            value_to_string(other_val)
                        ),
                        None,
                    );
                    break;
                }
                ControlFlow::Break | ControlFlow::Continue => {
                    self.diag.error("Break/continue outside of loop", None);
                }
                ControlFlow::None => {}
            }
        }
    }

    // load a module by name, no ext needed
    fn load_module(&mut self, module_name: &str) -> Result<Program, String> {
        let path = format!("{}.no", module_name);
        let content = std::fs::read_to_string(&path)
            .map_err(|e| format!("Could not read file '{}': {}", path, e))?;

        let mut diag = crate::error::DiagList::new();
        let tokens = crate::tokenizer::tokenize(&content, &mut diag);
        if diag.has_errors() {
            return Err(format!(
                "Tokenization errors in '{}': {}",
                path,
                diag.show(&content)
            ));
        }

        let processed = crate::preprocessor::preprocess(tokens, &mut diag);
        if diag.has_errors() {
            return Err(format!(
                "Preprocessing errors in '{}': {}",
                path,
                diag.show(&content)
            ));
        }

        let program = crate::parser::parse(processed, &mut diag);
        if diag.has_errors() {
            return Err(format!(
                "Parse errors in '{}': {}",
                path,
                diag.show(&content)
            ));
        }

        Ok(program)
    }

    // load just a function from a module
    fn import_function(
        &mut self,
        module_program: &Program,
        function_name: &str,
        import_name: &str,
    ) -> bool {
        for line in &module_program.lines {
            if let LineType::FunctionDef {
                name,
                params,
                return_type,
                error_type,
                failable,
                body,
            } = &line.line_type
            {
                if name == function_name {
                    let parsed_return_type = return_type
                        .as_ref()
                        .and_then(|type_name| Type::from_string(type_name));
                    let parsed_error_type = error_type
                        .as_ref()
                        .and_then(|type_name| Type::from_string(type_name));

                    self.functions.insert(
                        import_name.to_string(),
                        Function {
                            params: params.clone(),
                            return_type: parsed_return_type,
                            error_type: parsed_error_type,
                            is_failable: *failable,
                            body: body.clone(),
                        },
                    );
                    return true;
                }
            }
        }
        false
    }

    fn execute_line(&mut self, line: Line) -> ControlFlow {
        match line.line_type {
            LineType::FunctionDef { .. } => unreachable!(),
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

            LineType::Declare {
                name,
                type_name,
                value,
            } => match self.eval_expr(value) {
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
                        self.diag.error(
                            &format!("Variable '{}' not declared", name),
                            Some(line.position),
                        );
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

            LineType::If {
                condition,
                then_block,
                else_block,
            } => match self.eval_expr(condition) {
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

                            match self.execute_block(body.clone()) {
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
                var,
                iterable,
                body,
            } => match self.eval_expr(iterable) {
                EvalResult::Success(iterable_value) => {
                    self.execute_for_loop(var, iterable_value, body, line.position)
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

    fn execute_for_loop(
        &mut self,
        var: String,
        iterable_value: Value,
        body: Block,
        line_pos: Position,
    ) -> ControlFlow {
        match iterable_value {
            Value::Array(arr) => {
                for item in arr {
                    self.push_scope();
                    self.set_variable(var.clone(), item, None);

                    let result = self.execute_block(body.clone());
                    self.pop_scope();

                    match result {
                        ControlFlow::Break => break,
                        ControlFlow::Continue => continue,
                        ControlFlow::Return(result) => return ControlFlow::Return(result),
                        ControlFlow::None => {}
                    }
                }
            }
            Value::Map(map) => {
                for (key, _value) in map {
                    self.push_scope();
                    self.set_variable(var.clone(), Value::String(key), None);

                    let result = self.execute_block(body.clone());
                    self.pop_scope();

                    match result {
                        ControlFlow::Break => break,
                        ControlFlow::Continue => continue,
                        ControlFlow::Return(result) => return ControlFlow::Return(result),
                        ControlFlow::None => {}
                    }
                }
            }
            Value::String(s) => {
                // FIX: Collect chars first to avoid lifetime issues
                let chars: Vec<char> = s.chars().collect();
                for ch in chars {
                    self.push_scope();
                    self.set_variable(var.clone(), Value::String(ch.to_string()), None);

                    let result = self.execute_block(body.clone());
                    self.pop_scope();

                    match result {
                        ControlFlow::Break => break,
                        ControlFlow::Continue => continue,
                        ControlFlow::Return(result) => return ControlFlow::Return(result),
                        ControlFlow::None => {}
                    }
                }
            }
            _ => {
                self.diag.error(
                    "Can only iterate over arrays, strings, and maps",
                    Some(line_pos),
                );
            }
        }
        ControlFlow::None
    }

    fn execute_block(&mut self, block: Block) -> ControlFlow {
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

    fn eval_expr(&mut self, expr: Expr) -> EvalResult {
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

    fn eval_index(&mut self, array_expr: Expr, index_expr: Expr, pos: Position) -> EvalResult {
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

    fn eval_call(&mut self, name: String, args: Vec<Expr>, pos: Position) -> EvalResult {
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
                std::io::stdin().read_line(&mut input).unwrap();
                EvalResult::success(Value::String(input.trim().to_string()))
            }
            "max" => self.eval_max(args),
            _ => self.eval_user_function(name, args, pos),
        }
    }

    fn eval_array(&mut self, elements: Vec<Expr>) -> EvalResult {
        let mut values = Vec::new();
        for elem in elements {
            match self.eval_expr(elem) {
                EvalResult::Success(val) => values.push(val),
                EvalResult::Failure(err) => return EvalResult::Failure(err),
            }
        }
        EvalResult::success(Value::Array(values))
    }

    fn eval_map(&mut self, pairs: Vec<(String, Expr)>) -> EvalResult {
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

    fn eval_user_function(&mut self, name: String, args: Vec<Expr>, pos: Position) -> EvalResult {
        // Evaluate all args first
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

    fn call_function(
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

        // Save current scopes and start fresh for function
        let saved_scopes = std::mem::take(&mut self.scopes);
        self.push_scope();

        // Type check and bind parameters
        for (param, arg_value) in function.params.iter().zip(arg_values) {
            if let Some(ref param_type_name) = param.param_type {
                if let Some(expected_type) = Type::from_string(param_type_name) {
                    if !arg_value.matches_type(&expected_type) {
                        self.scopes = saved_scopes; // FIX: Don't use 'mut' anymore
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

        // Execute function body
        let result = match self.execute_block(function.body) {
            ControlFlow::Return(EvalResult::Success(val)) => {
                // Success return - check return type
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
                // Failure return - check error type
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
                // Falling off end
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

        // Restore original scopes
        self.scopes = saved_scopes;
        result
    }

    fn apply_calc(&mut self, left: Value, op: Op, right: Value, pos: Position) -> EvalResult {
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
                    match op {
                        Op::Divide if b == 0.0 => EvalResult::failure("Division by zero", pos),
                        Op::Modulo if b == 0.0 => EvalResult::failure("Modulo by zero", pos),
                        Op::Divide => EvalResult::success(Value::Float(a / b)),

                        Op::Add | Op::Subtract | Op::Multiply | Op::Modulo => {
                            let result = match op {
                                Op::Add => a + b,
                                Op::Subtract => a - b,
                                Op::Multiply => a * b,
                                Op::Modulo => a % b,
                                _ => unreachable!(),
                            };

                            if keep_int && result.fract() == 0.0 {
                                EvalResult::success(Value::Integer(result as i32))
                            } else {
                                EvalResult::success(Value::Float(result))
                            }
                        }
                        _ => self.apply_non_numeric_calc(left, op, right, pos),
                    }
                } else {
                    self.apply_non_numeric_calc(left, op, right, pos)
                }
            }
        }
    }

    fn apply_non_numeric_calc(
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
            (Value::String(a), Op::Add, Value::Integer(b)) => {
                Value::String(a.to_owned() + &b.to_string())
            }
            (Value::String(a), Op::Add, Value::Float(b)) => {
                Value::String(a.to_owned() + &b.to_string())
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

    fn apply_comp(&mut self, left: Value, op: Comp, right: Value, pos: Position) -> EvalResult {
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

    fn is_truthy(&self, val: Value) -> bool {
        match val {
            Value::Bool(b) => b,
            Value::Integer(n) => n != 0,
            Value::Float(n) => n != 0.0,
            Value::String(s) => !s.is_empty(),
            Value::Null => false,
            Value::Array(arr) => !arr.is_empty(),
            Value::Map(map) => !map.is_empty(),
            Value::Error(_) => false,
        }
    }
}

fn value_to_string(val: Value) -> String {
    match val {
        Value::Integer(n) => n.to_string(),
        Value::Float(n) => n.to_string(),
        Value::String(s) => s,
        Value::Bool(b) => b.to_string(),
        Value::Array(arr) => {
            let elements: Vec<String> = arr.into_iter().map(value_to_string).collect();
            format!("[{}]", elements.join(", "))
        }
        Value::Map(map) => {
            let pairs: Vec<String> = map
                .into_iter()
                .map(|(k, v)| format!("{}: {}", k, value_to_string(v)))
                .collect();
            format!("{{{}}}", pairs.join(", "))
        }
        Value::Null => "null".to_string(),
        Value::Error(err) => format!("Error: {}", err.message),
    }
}
