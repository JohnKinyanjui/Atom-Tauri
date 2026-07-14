# VS Code API compatibility

Audit date: 2026-07-12

## Scope and evidence rule

Atom Tauri runs Node `main` entry points in an **isolated extension host** after workspace trust (see `docs/extension-host.md`). The webview never executes package code. The host exposes a **small** `vscode` shim; most API families remain unsupported and throw.

| API | Status | Existing internal analogue | Missing compatibility contract |
| --- | --- | --- | --- |
| `vscode.commands` | Partial | Host register/execute + palette bridge | Argument typing, when-clauses, contributed menus, full disposal edge cases. |
| `vscode.window` | Partial | show*Message + output channel logs | Actions/progress UI, editors, status bar, tree/webview providers, terminals. |
| `vscode.workspace` | Partial | folders + getConfiguration defaults | Text documents, FS/watchers, configuration write-through, edits, multi-root. |
| `vscode.languages` | Unsupported | Native LSP client and diagnostics | Provider registration/lifecycle for completion, hover, definition, diagnostics, formatting, etc. |
| `vscode.extensions` | Partial | Inventory records in host | Activation promises, dependency graph, export contracts, change events. |
| `vscode.env` | Unsupported | None | App/platform/session/clipboard/URI-opening/telemetry contracts. |
| `vscode.Uri` | Unsupported | String paths and local URI conversion | Immutable URI class, parse/file/joinPath/revive/serialization behavior. |
| `Position`, `Range`, `Selection`, `Location` | Unsupported | Plain LSP-shaped objects | Constructors, validation, comparison, immutability, JSON conversion. |
| `Diagnostic` | Unsupported | LSP diagnostics rendered in editor/problems dock | Extension-owned collections, events, related info, tags, disposal. |
| `TextEdit`, `WorkspaceEdit` | Unsupported | Save-time LSP edit application | Versioned atomic multi-file edits, create/delete/rename operations, rejection semantics. |
| `EventEmitter`, `Disposable` | Unsupported | Command disposer callbacks | Host-side lifecycle/event semantics and leak-safe teardown. |
| `CancellationToken` | Unsupported | Request timeout only | Cancellation propagation and `$ /cancelRequest`. |
| `TextDocument`, `TextEditor` | Unsupported | `EditorDocument` store and CodeMirror | Versioned snapshots, dirty/save state, selections/options, edit transactions and events. |
| `TreeDataProvider` | Unsupported | Project tree component | Registration, refresh events, tree items, commands, reveal, drag/drop. |
| `Webview`, `WebviewViewProvider` | Unsupported | None | Isolated content, CSP/resource rewriting, messaging, lifecycle, state. |
| `Terminal` | Unsupported | None | PTY lifecycle, shell integration, pseudoterminal, events. |
| `tasks` | Unsupported | None | Providers, execution, problem matchers, events. |
| `debug` | Unsupported | None | DAP sessions, adapters, configurations, breakpoints, events. |
| `scm` | Unsupported | Static status-bar branch label | SCM providers, resource states, input box, commands, decorations. |
| `authentication` | Unsupported | None | Session providers, consent, secrets. |
| `notebooks` | Unsupported | None | Notebook documents/editors/controllers/serializers. |
| `tests` | Unsupported | None | Test controllers/items/runs/profiles/results. |
| `chat` | Unsupported | None | Participants, requests, responses, follow-ups, history. |
| `lm` | Unsupported | None | Model selection, messages, tool calls, consent/quota. |

## Declarative extension points

These are manifest contributions, not runtime APIs.

| Contribution | Status | Evidence |
| --- | --- | --- |
| Color themes | Supported | Rust include/JSONC tests; frontend maps workbench colors and token rules; Packages UI reports Supported. |
| File icon themes | Supported | Font (Seti) and path/SVG/PNG icons apply in the project tree; bulk asset loading. Product icons still absent. |
| Languages | Supported | Extension/filename/first-line detection drives open-file language IDs. |
| TextMate grammars | Supported | `vscode-textmate` + Oniguruma highlight open files. Injection/embedded budgets still shallow. |
| Language configuration | Partial | Discovered; only a subset drives editor behavior. |
| Snippets | Unsupported | Parsed for diagnostics; not expanded in the editor. |
| Commands | Unsupported | Parsed and clearly reported unsupported; never executed. |
| Configuration | Unsupported | Presence is diagnosed; schema is not registered in Settings. |
| Keybindings/menus/views/debuggers/tasks/etc. | Unsupported | Not represented in the normalized contribution DTO. |

## First executable-host contract

Before any API becomes “partial,” the project needs an isolated process, authenticated/bounded framing, extension identity/version in every request, activation/deactivation, deterministic disposal, versioned documents, expected-version edits, crash recovery, logging, workspace trust, and explicit unsupported-method errors. The first target should be commands + workspace text documents/configuration + window messages + disposables, tested with a self-owned fixture extension.
