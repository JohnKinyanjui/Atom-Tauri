'use strict';

const vscode = require('vscode');

/**
 * @param {import('vscode').ExtensionContext} context
 */
function activate(context) {
  const disposable = vscode.commands.registerCommand('atomHello.sayHello', async () => {
    const folder = vscode.workspace.workspaceFolders?.[0]?.name ?? 'no folder';
    await vscode.window.showInformationMessage(
      `Hello from the Atom extension host! Workspace: ${folder}`,
    );
    return { ok: true, folder };
  });
  context.subscriptions.push(disposable);
  const channel = vscode.window.createOutputChannel('Atom Hello');
  channel.appendLine('atom-hello-command activated');
  context.subscriptions.push(channel);
}

function deactivate() {}

module.exports = { activate, deactivate };
