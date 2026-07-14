# LSP compatibility matrix

Audit date: 2026-07-12  
Last updated: 2026-07-14

## Protocol capabilities

| Capability | Status | Evidence/limitation |
| --- | --- | --- |
| Initialize/initialized | Implemented, code-reviewed | Sends process/client/root/workspace folder/capabilities and waits for response. No mock-server integration test yet. |
| Shutdown/exit | Missing | Child processes are killed on replacement/drop; graceful LSP shutdown is absent. |
| Diagnostics | Implemented, previously observed | `publishDiagnostics` is emitted to Svelte, mapped by URI, underlined with CodeMirror lint marks, and listed in a resizable Problems dock. |
| Completion | Implemented, code-reviewed | `textDocument/completion` is requested from CodeMirror autocomplete and mapped into labels/details/kinds. Resolve and snippet expansion depth are limited. |
| Completion resolution | Missing | No `completionItem/resolve` path. |
| Hover | Implemented, previously observed | Aggregates hover from matching servers and renders sanitized Markdown. No integration test. |
| Signature help | Missing | Advertised but not requested. |
| Definition | Implemented, previously observed | Ctrl-click and F12 request definition and open authorized target path. Declaration/implementation/type definition are absent. |
| References | Implemented, code-reviewed | `textDocument/references` via Shift+F12 opens the first match and reports the total count. Multi-result picker UI is not yet a dedicated panel. |
| Document/workspace symbols | Missing | Advertised document symbols only; no request/UI. |
| Rename/prepare rename | Partial | `textDocument/rename` via F2 applies workspace edits to open buffers and opens missing files when allowed. Prepare-rename and cross-file auto-save are not implemented. |
| Document formatting | Implemented, code-reviewed | Requested before save and applied client-side. No provider picker/version guard. |
| Range/on-type formatting | Missing | Range advertised but no request path; on-type absent. |
| Code actions/resolve | Missing | Advertised but no request/UI. |
| Code lens | Missing | Not advertised/handled. |
| Semantic tokens | Missing | TextMate highlighting only. |
| Inlay hints | Missing | Not advertised/handled. |
| Folding/selection ranges | Missing | CodeMirror behavior only; no LSP requests. |
| Document highlights/linked editing | Missing | Document highlight advertised but unused; linked editing absent. |
| Call/type hierarchy | Missing | No requests/UI. |
| Workspace edits | Rejected | Client advertises applyEdit but replies `{applied:false}`. This capability advertisement is inaccurate. |
| File operations/watched files | Missing | Dynamic watched-files support is advertised but registration is ignored and no watcher forwards events. |
| Dynamic registration | Placeholder | Registration/unregistration requests receive `null`; registrations are not stored/applied. |
| Progress/server messages | Partial | Messages are emitted generically; there is no progress or actionable message UI. |
| Server commands | Missing | No `workspace/executeCommand`. |
| Cancellation | Missing | Requests time out, but `$ /cancelRequest` is not sent. |
| Document sync | Partial | `didOpen`, full-text `didChange`, `didSave`, `didClose`; no incremental changes or negotiated sync mode. |
| Configuration changes | Partial | Sends an initial `didChangeConfiguration` and answers `workspace/configuration`; settings changes are not forwarded continuously. |
| Multiple workspace folders | Partial | Initialize includes one folder and answers workspace folder requests; no add/remove folder events. |
| Multiple servers per language | Implemented | Matching installed definitions all attach; hover combines results and request-first is used for definition/formatting. |

## Server matrix

“Detected” is a real shell lookup performed during this audit. “Workflow tested” requires an editor-to-server integration run in the native app; none was run in this audit.

| Language | Server definition | Detected locally | Workflow tested this audit | Current coverage |
| --- | --- | --- | --- | --- |
| Go | `gopls` | Yes | No | Diagnostics/hover/definition/format via common client. |
| Rust | `rust-analyzer` | Yes | No | Diagnostics/hover/definition/format via common client. |
| JavaScript/TypeScript | `typescript-language-server --stdio` | No | No | Definition exists; installer available through npm. |
| Python | `pyright-langserver --stdio` | No | No | Definition exists; installer available through npm. |
| Svelte | `svelteserver --stdio` | No | No | Definition exists; installer available through npm. |
| C/C++/Objective-C | `clangd` | No | No | Definition exists; Windows installer uses winget/LLVM. |
| Java | None | No | No | Missing. |
| C# | None | No | No | Missing. |
| PHP | None | No | No | Missing. |
| Ruby | None | No | No | Missing. |
| HTML/CSS/JSON/YAML/Markdown | None | No | No | Syntax grammars exist, LSP does not. |
| Vue | No matching server definition | No | No | Frontend recognizes the language ID, backend has no server. |

## Immediate corrections

First add a deterministic mock LSP server test for framing, initialization, diagnostics, requests, timeout, crash, and shutdown. Then make advertised capabilities match implemented request paths. Add features vertically—request, Rust DTO, frontend state, CodeMirror UI, cancellation, and tests—rather than merely adding capability flags.
