use colored::*;
use crate::tokens::Position;

#[derive(Debug, Clone, PartialEq)]
pub enum DiagnosticLevel {
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub level: DiagnosticLevel,
    pub message: String,
    pub position: Option<Position>,
    pub help: Option<String>,
}

impl Diagnostic {
    pub fn error(message: &str, position: Option<Position>) -> Self {
        Diagnostic {
            level: DiagnosticLevel::Error,
            message: message.to_string(),
            position,
            help: None,
        }
    }

    pub fn warning(message: &str, position: Option<Position>) -> Self {
        Diagnostic {
            level: DiagnosticLevel::Warning,
            message: message.to_string(),
            position,
            help: None,
        }
    }

    // pub fn with_help(mut self, help: &str) -> Self {
    //     self.help = Some(help.to_string());
    //     self
    // }

    pub fn show(&self, source: &str) -> String {
        let (error_type, color) = match self.level {
            DiagnosticLevel::Warning => ("Warning", Color::Yellow),
            DiagnosticLevel::Error => ("Error", Color::Red),
        };


        match &self.position {
            Some(pos) => {
                let mut result = show_diagnostic(error_type, &self.message, pos, source, color);
                if let Some(help) = &self.help {
                    result.push_str(&format!("\n{} {}", "help:".cyan().bold(), help));
                }
                result
            }
            None => {
                let mut result = format!("{}: {}", error_type.color(color).bold(), self.message);
                if let Some(help) = &self.help {
                    result.push_str(&format!("\n{} {}", "help:".cyan().bold(), help));
                }
                result
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiagList {
    pub diagnostics: Vec<Diagnostic>,
}

impl DiagList {
    pub fn new() -> Self {
        DiagList {
            diagnostics: Vec::new(),
        }
    }

    pub fn add(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }

    pub fn show(&self, source: &str) -> String {
        let mut diagnostics = self.diagnostics.clone();
        diagnostics.sort_by(|a, b| {
            match (&a.position, &b.position) {
                (Some(pos_a), Some(pos_b)) => {
                    pos_a.line.cmp(&pos_b.line)
                        .then(pos_a.column.cmp(&pos_b.column))
                }
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }
        });

        diagnostics.iter()
            .map(|d| d.show(source))
            .collect::<Vec<String>>()
            .join("\n")
    }

    pub fn error(&mut self, message: &str, position: Option<Position>) {
        self.add(Diagnostic::error(message, position));
    }

    pub fn warn(&mut self, message: &str, position: Option<Position>) {
        self.add(Diagnostic::warning(message, position));
    }

    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(|d| matches!(d.level, DiagnosticLevel::Error))
    }

    pub fn check_errors(&self, source: &str) -> Result<(), String> {
        if self.has_errors() {
            Err(self.show(source))
        } else {
            Ok(())
        }
    }
}

#[derive(Debug)]
pub struct RuntimeError {
    pub message: String,
    pub position: Option<Position>,
}

impl RuntimeError {
    pub fn show(&self, source: &str) -> String {
        match &self.position {
            Some(pos) => show_diagnostic("Runtime error", &self.message, pos, source, Color::Red),
            None => format!("Runtime error: {}", self.message),
        }
    }
}

fn show_diagnostic(error_type: &str, message: &str, position: &Position, source: &str, color: Color) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let line_idx = position.line.saturating_sub(1);
    
    if line_idx >= lines.len() {
        return format!("{} at {}:{}: {}", 
            error_type.red().bold(), 
            position.line, 
            position.column, 
            message
        );
    }
    
    let line = lines[line_idx];
    let col = position.column.saturating_sub(1);
    
    format!(
        "{} at {}:{}: {}\n{} | {}\n{} | {}{}",
        error_type.color(color).bold(),
        position.line.to_string().blue(),
        position.column.to_string().blue(),
        message,
        position.line.to_string().blue(),
        line,
        " ".repeat(position.line.to_string().len()).blue(),
        " ".repeat(col),
        "^".red().bold()
    )
}