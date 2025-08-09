mod error;
mod parser;
mod preprocessor;
mod tokenizer;
mod tokens;

use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};

struct LSP {
    client: Client,
    completions: Vec<CompletionItem>,
}

impl LSP {
    fn new(client: Client) -> Self {
        Self {
            client,
            completions: Self::extract_completions(),
        }
    }

    fn extract_completions() -> Vec<CompletionItem> {
        let mut completions = Vec::new();
        let token_map = tokens::token_map();

        for (norwegian_word, token_type) in token_map {
            let (kind, detail) = match token_type {
                tokens::TokenType::Kw(_) => (CompletionItemKind::KEYWORD, "keyword"),
                tokens::TokenType::Op(_) => (CompletionItemKind::OPERATOR, "operator"),
                tokens::TokenType::Comp(_) => (CompletionItemKind::OPERATOR, "comparison"),
                tokens::TokenType::Assign(_) => (CompletionItemKind::OPERATOR, "assignment"),
                tokens::TokenType::Literal(tokens::Literal::Bool(_)) => {
                    (CompletionItemKind::VALUE, "boolean")
                }
                _ => continue,
            };

            completions.push(CompletionItem {
                label: norwegian_word.to_string(),
                kind: Some(kind),
                detail: Some(detail.to_string()),
                ..Default::default()
            });
        }

        let builtins = ["print", "input", "max"]; // could extract this too
        for builtin in builtins {
            completions.push(CompletionItem {
                label: builtin.to_string(),
                kind: Some(CompletionItemKind::FUNCTION),
                detail: Some("built-in function".to_string()),
                ..Default::default()
            });
        }

        completions
    }

    fn analyze_document(&self, text: &str) -> Vec<Diagnostic> {
        let mut diag_list = error::DiagList::new();

        let tokens = tokenizer::tokenize(text, &mut diag_list);
        let processed = preprocessor::preprocess(tokens, &mut diag_list);
        let _program = parser::parse(processed, &mut diag_list);

        diag_list
            .diagnostics
            .into_iter()
            .filter_map(|diag| {
                diag.position.map(|pos| Diagnostic {
                    range: Range::new(
                        Position::new((pos.line - 1) as u32, (pos.column - 1) as u32),
                        Position::new((pos.line - 1) as u32, pos.column as u32),
                    ),
                    severity: Some(match diag.level {
                        error::DiagnosticLevel::Error => DiagnosticSeverity::ERROR,
                        error::DiagnosticLevel::Warning => DiagnosticSeverity::WARNING,
                    }),
                    message: diag.message,
                    source: Some("norsk".to_string()),
                    ..Default::default()
                })
            })
            .collect()
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for LSP {
    async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                completion_provider: Some(CompletionOptions::default()),
                ..Default::default()
            },
            ..Default::default()
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.client
            .log_message(MessageType::INFO, "LSP ready")
            .await;
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let diagnostics = self.analyze_document(&params.text_document.text);
        self.client
            .publish_diagnostics(params.text_document.uri, diagnostics, None)
            .await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let text = &params.content_changes[0].text;
        let diagnostics = self.analyze_document(text);
        self.client
            .publish_diagnostics(params.text_document.uri, diagnostics, None)
            .await;
    }

    async fn completion(&self, _: CompletionParams) -> Result<Option<CompletionResponse>> {
        Ok(Some(CompletionResponse::Array(self.completions.clone())))
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }
}

#[tokio::main]
async fn main() {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();
    let (service, socket) = LspService::new(|client| LSP::new(client));
    Server::new(stdin, stdout, socket).serve(service).await;
}
