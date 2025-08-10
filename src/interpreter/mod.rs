mod execution;
mod evaluation;
mod builtins;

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
}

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
    functions: HashMap<String, Function>,
    diag: &'a mut DiagList,
}

impl<'a> Interpreter<'a> {
    fn new(diag: &'a mut DiagList) -> Self {
        let mut interpreter = Interpreter {
            scopes: Vec::new(),
            functions: HashMap::new(),
            diag,
        };
        interpreter.push_scope();
        interpreter
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        // don't pop global
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    fn set_variable(&mut self, name: String, value: Value, explicit_type: Option<Type>) {
        if let Some(current_scope) = self.scopes.last_mut() {
            let var_type = explicit_type.unwrap_or_else(|| value.get_type());
            current_scope.insert(name, Variable { value, var_type });
        }
    }

    fn update_variable(&mut self, name: &str, new_value: Value) -> bool {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(var) = scope.get_mut(name) {
                let type_compatible = new_value.matches_type(&var.var_type) || 
                    (matches!(var.var_type, Type::Integer) && matches!(new_value.get_type(), Type::Float));
                
                if !type_compatible {
                    return false;
                }
                
                if matches!(var.var_type, Type::Integer) && matches!(new_value.get_type(), Type::Float) {
                    var.var_type = Type::Float;
                }
                
                var.value = new_value;
                return true;
            }
        }
        false
    }

    fn get_variable(&self, name: &str) -> Option<Variable> {
        for scope in self.scopes.iter().rev() {
            if let Some(var) = scope.get(name) {
                return Some(var.clone());
            }
        }
        None
    }

    fn run(&mut self, program: Program) {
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
                ControlFlow::Return(EvalResult::Success(_)) => break,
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

        let program = crate::parser::parse(tokens, &mut diag);
        if diag.has_errors() {
            return Err(format!(
                "Parse errors in '{}': {}",
                path,
                diag.show(&content)
            ));
        }

        Ok(program)
    }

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