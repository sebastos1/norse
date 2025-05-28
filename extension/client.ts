import * as vscode from 'vscode';
import * as path from 'path';
import { LanguageClient, LanguageClientOptions, ServerOptions } from 'vscode-languageclient/node';

let client: LanguageClient;

export function activate(context: vscode.ExtensionContext) {
    console.log('🚀 Norwegian extension activating...');

    const serverPath = path.join(context.extensionPath, 'dist', 'lsp');
    console.log('📍 Looking for LSP at:', serverPath);

    // Check if file exists
    const fs = require('fs');
    if (!fs.existsSync(serverPath)) {
        console.error('❌ LSP binary not found at:', serverPath);
        vscode.window.showErrorMessage('Norwegian LSP server not found!');
        return;
    }

    console.log('✅ LSP binary found, starting...');

    const serverOptions: ServerOptions = {
        command: serverPath,
        args: []
    };

    const clientOptions: LanguageClientOptions = {
        documentSelector: [{ scheme: 'file', language: 'no' }],
        outputChannel: vscode.window.createOutputChannel('Norwegian LSP')
    };

    client = new LanguageClient(
        'no-language-server',
        'Norwegian Language Server',
        serverOptions,
        clientOptions
    );

    console.log('📡 Starting LSP client...');
    client.start();
    console.log('🎉 LSP client started');

    // Register run commands
    const runCommand = vscode.commands.registerCommand('no-lang.run', () => {
        runNorwegianFile(false);
    });

    const runDebugCommand = vscode.commands.registerCommand('no-lang.runDebug', () => {
        runNorwegianFile(true);
    });

    context.subscriptions.push(runCommand, runDebugCommand);
}

function runNorwegianFile(debugMode: boolean = false) {
    const activeEditor = vscode.window.activeTextEditor;
    if (!activeEditor || !activeEditor.document.fileName.endsWith('.no')) {
        vscode.window.showErrorMessage('No active Norwegian file');
        return;
    }

    const filePath = activeEditor.document.fileName;
    activeEditor.document.save().then(() => {
        const terminal = vscode.window.createTerminal('Norwegian Runner');
        terminal.show();

        const norsePath = path.join(vscode.extensions.getExtension('sebastos1.no-lang')!.extensionPath, 'dist', 'norse');
        const debugFlag = debugMode ? "--debug " : "";
        terminal.sendText(`"${norsePath}" ${debugFlag}"${filePath}"`);
    });
}

export function deactivate(): Thenable<void> | undefined {
    return client?.stop();
}