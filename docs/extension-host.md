# Node extension host (MVP)

Last updated: 2026-07-14

## What it is

Atom Tauri runs package `main` entry points in an **isolated Node.js child process**, never inside the Tauri webview or the Rust process.

```text
Svelte UI  --Tauri commands/events-->  Rust ExtensionHostManager
                                              |
                                              | stdin/stdout JSON-RPC
                                              v
                                       extension-host/bootstrap.js
                                              |
                                              | require('vscode') -> controlled shim
                                              v
                                       extension main.activate(context)
```

## Security model

| Control | Behavior |
| --- | --- |
| Workspace trust | Host will not start until trust is enabled (Settings → Extension Host, or localStorage `atom.workspaceTrust.v1=trusted`). |
| Process isolation | Separate Node process; killed with process tree on stop. |
| Native modules | `.node` addons are rejected at load time. |
| Path escape | Extension `main` must resolve inside the extension folder. |
| API surface | Unsupported `vscode.*` APIs throw `AtomUnsupportedApiError` instead of silently succeeding. |
| Environment | Child env is cleared except PATH / temp / SystemRoot. |

## Supported vscode API (MVP)

- `vscode.commands.registerCommand` / `executeCommand` / `getCommands`
- `vscode.window.showInformationMessage` / `showWarningMessage` / `showErrorMessage`
- `vscode.window.createOutputChannel` (logs to host log events)
- `vscode.window.withProgress` (no-op progress reporter)
- `vscode.workspace.workspaceFolders` / `getConfiguration` (read defaults only)
- `vscode.Uri.file` / `parse`
- `vscode.Disposable` / `EventEmitter`
- `vscode.extensions.getExtension` / `all` (inventory only)
- `vscode.env` basics (`appName`, clipboard stubs)

Everything else (languages providers, FS, webviews, debug, SCM, terminals, …) is **unsupported** and throws.

## How to use

1. Install a package that declares `"main"` (VSIX / Open VSX / copy fixture folder into the app extensions store).
2. Open **Settings → Extension Host**.
3. Enable **Trust this workspace for extension execution**.
4. Click **Start / Restart Host** (or reopen the folder after trust is saved).
5. Run contributed commands from the Command Palette (`Ctrl+Shift+P`).

### Fixture

`tests/fixtures/extensions/atom-hello-command` registers `atomHello.sayHello` and shows a message via the host.

Copy that folder into the user extensions store (Tauri app data `extensions/`), or package it as a VSIX, then trust + start the host.

## Verification

```sh
# Host protocol without Tauri
node scripts/extension-host.smoke.mjs

# Rust path safety
cd src-tauri && cargo test host::
```

## Honest limitations

This is an **MVP**, not full VS Code compatibility. Real Marketplace extensions that depend on large API surfaces will activate partially or fail with clear unsupported errors. Expand APIs one family at a time against fixtures.