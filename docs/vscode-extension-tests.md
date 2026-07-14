# VS Code extension test matrix

Audit date: 2026-07-12

## Test legend

- **Passed**: an automated fixture or observed workflow completed in this audit.
- **Implemented, unproven**: code exists and builds, but the end-to-end native/restart workflow was not executed.
- **Unsupported by design**: the extension requires executable code and no isolated host exists.
- **Not tested**: no compatibility claim is made.

## Executed fixtures and checks

| Fixture/workflow | Install | Activate/apply | Main result | Evidence |
| --- | --- | --- | --- | --- |
| Self-owned minimal theme/language manifest | N/A (unpacked scanner fixture) | Declarative scan | Passed | Rust manifest/scanner tests normalize identity, inventory supported contributions, and diagnose invalid manifests/localization. |
| Self-owned minimal VSIX | Passed | Declarative inventory after extraction | Passed | Rust round-trip test installs to the extension store and uninstalls. |
| Malicious traversal VSIX | Rejected | N/A | Passed | Regression test returns `VSIX_PATH_INVALID` and verifies no outside file was written. |
| Case-colliding VSIX | Rejected | N/A | Passed | Regression test returns `VSIX_DUPLICATE_PATH`. |
| JSONC theme with include | N/A | Theme load | Passed | Rust test verifies inherited colors, override precedence, and token-rule concatenation. |
| Theme include cycle | N/A | Rejected | Passed | Rust test returns `THEME_INCLUDE_CYCLE`. |
| Browser workbench/package UI | N/A | UI navigation | Passed with browser limitation | Packages menu and Settings render. Inventory cannot run without Tauri IPC and reports a browser-only error. |

## Real extension categories

No popular third-party extension was installed and exercised from download through a true native process restart during this audit. The following table is deliberately conservative.

| Category | Current expected route | Audit status | Primary blocker |
| --- | --- | --- | --- |
| Color themes | Declarative | Implemented, unproven end-to-end | Need named real themes, visual snapshots, restart persistence. |
| Icon themes | Declarative | Implemented, unproven end-to-end | Need Material/Seti-style fixtures; fonts and variants missing. |
| Language grammar packs | Declarative | Implemented, unproven end-to-end | Need exact token span/injection/embedded-language tests. |
| Snippet packs | Declarative | Unsupported | Snippet registry/completion missing. |
| Formatters | Node/web extension API | Unsupported by design | No extension host or `languages.registerDocumentFormattingEditProvider`. |
| Linters | Node/web extension API | Unsupported by design | No host, diagnostics API, process/task mediation. |
| Git tools | Node/web extension API + SCM | Unsupported by design | No host or SCM API. |
| Docker/database/Markdown tools | Usually Node + commands/tree/webview/terminal | Unsupported by design | Multiple missing APIs and webviews. |
| Testing tools | Node + tests/tasks | Unsupported by design | No testing API or task execution. |
| Debuggers | Node + DAP/debug contribution | Unsupported by design | No extension host or debug subsystem. |
| Productivity command extensions | Node/web commands/window/workspace | Unsupported by design | First host milestone. |
| AI extensions | Node/web + chat/lm/webviews/auth | Unsupported by design | No host, chat/LM, authentication, or secrets. |
| Remote development | Node + authority/transport/filesystem/terminal | Unsupported by design | No remote model or trust boundary. |

## Required next real-extension suite

Use legally redistributable or locally downloaded packages, record exact IDs/versions/SHA-256, and test in a disposable application-data directory. First candidates should cover one theme, one image icon theme, one icon-font theme, one grammar-only language pack, and one snippet-only pack. Executable targets must wait for the isolated host and should begin with self-owned command/document fixtures before popular extensions.

Each result must record install, activation, primary workflow, restart, logs, missing API reason codes, memory/startup delta, and cleanup. A successful scan alone is not activation compatibility.
