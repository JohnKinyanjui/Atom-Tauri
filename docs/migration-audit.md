# Atom Tauri migration audit

Audit date: 2026-07-12  
Last updated: 2026-07-14  
Audited revision: local `main` worktree  
Scope: `atom-tauri`, with the sibling `atom` and `vscode` trees used as read-only references.

## Evidence and method

This report distinguishes verified behavior from code inspection and from untested intent.

- `npm run check` / `pnpm run check`: passed with 0 errors and 0 warnings.
- `pnpm run build`: passed; Vite transformed 191 modules. Primary JavaScript chunk is about 1,019 KB (340 KB gzip) and Oniguruma WASM is 473.15 KB.
- `pnpm test`: passed (7 pane-ops unit tests for split/remove/resize/reorder/move/close/cycle/history).
- `cargo test`: passed with 13 tests, including VSIX traversal/collision, theme include/cycle, atomic save, shallow directory listing, project file indexing skip rules, and Flutter runner detection.
- Browser smoke tests previously verified the menu bar, empty workspace, status bar, Packages menu, Settings navigation, installed-packages empty state, `Ctrl+Shift+P` opening a focused command palette, and Split Right rendering two editor regions. Native dialogs, Tauri IPC, file access, LSP processes, runners, and packaged restart persistence cannot be proven from the browser smoke test.
- Static inventory: recursive pane axes, shared docks, Open VSX/VSIX, bundled declarative extensions, and project runners are present.
- Local executable discovery: `gopls` and `rust-analyzer` are present. TypeScript Language Server, Pyright, Svelte Language Server, and clangd may be absent from PATH.
- Original Atom references inspected: `src/workspace.js`, `src/pane.js`, `src/dock.js`, `src/command-registry.js`, `src/package-manager.js`, and `src/theme-manager.js`.
- VS Code references inspected: extension scanning/management, extension activation tests, extension-host API tests, command registry, and built-in declarative extension manifests.

## Completion estimate

The validated estimate is **46% complete**. This is a product-completeness estimate, not a line-count estimate. Pane finish work, LSP completion/references/rename, and external-change detection on focus account for the move from the prior 39% audited baseline.

| Area | Weight | Earned | Basis |
| --- | ---: | ---: | --- |
| Core editor/file safety | 15 | 11 | Atomic existing-file save, dirty-tab guards, and focus-time external change detection with conflict prompt work; no create/rename/delete, save-as, encoding model, or continuous watch. |
| Atom workspace model/UI | 15 | 12 | Recursive axes, shared buffers, resizable dividers, close pane, tab drag/reorder between and within panes, reopen closed, quick open, fuller tab context menu, and expanded session restore work; generalized pane items and multi-root remain. |
| Declarative extensions/themes/icons | 15 | 10 | Secure local VSIX, Open VSX, themes, icon themes, languages, and TextMate grammars exist; persistence/enablement and compatibility depth are incomplete. |
| LSP/editor intelligence | 15 | 10 | Six server definitions; diagnostics, hover, definition, formatting, completion, references, and rename (workspace edits into buffers) exist; code actions/symbols/semantic tokens remain incomplete. |
| Extension host/VS Code API | 15 | 1 | Manifest contract exists, but executable extensions are deliberately rejected and no host/API bridge exists. |
| Modern developer surfaces | 15 | 4 | Problems and Output docks plus allowlisted project runners exist; terminal, SCM, debug, testing, and chat are missing. |
| Reliability/performance/platform/release | 10 | 5 | Rust boundaries, async blocking work, lazy directories, bounded session data, process-tree cleanup, and 13 tests exist; no packaged smoke suite, telemetry budgets, Linux/macOS evidence, or crash recovery. |
| **Total** | **100** | **53 raw capability points; 46 after proof/risk discount** | Native restart restoration and packaged behavior remain unproven. |

## System status

| System | Classification | Evidence and limitation |
| --- | --- | --- |
| Tauri configuration | Mostly working | Tauri 2 desktop shell, CSP, bundle resources, icons, native dialog permission, and Windows dimensions exist. Product metadata is still generic and platform packaging was not run. |
| Rust backend | Mostly working | Filesystem boundary, SQLite, extensions, marketplace, installers, project file index, and LSP are implemented. `lib.rs` is oversized and mixes orchestration with command logic. |
| Frontend architecture | Partially working | Svelte 5 stores/components are clear, but `App.svelte` and `SettingsView.svelte` own too many responsibilities and there is no router/service boundary. |
| Editor engine | Mostly working | CodeMirror 6 editing, diagnostics, hover, completion, Ctrl-click definition, TextMate decorations, and format-on-save exist. Rename, code actions, multi-cursor contract, and large-file mode are incomplete. |
| Workspace model | Mostly working | One folder/root plus recursive horizontal/vertical pane axes, active-pane focus, shared document references, resizable ratios, close/collapse, tab move/reorder, and workspace-level bottom docks work. Multiple roots and arbitrary pane items remain. |
| File explorer | Mostly working | Folder selection, lazy one-level directory reads, expand/collapse, selection, loading feedback, icons, and reveal-active-file work. Create/rename/delete/watch refresh/drag/drop are missing. |
| File load/save | Partially working | UTF-8 files up to 5 MB and same-directory atomic replacement for existing files work behind allowed roots. No new file, save-as, binary/encoding/EOL preservation, external-change handling, or autosave. |
| Tabs | Mostly working | Activate/close, modified indicator, close left/right/others/saved/all, reopen closed, reveal in tree, copy path, drag reorder/move, and Save/Discard/Cancel guard exist. No preview tabs or pinning. |
| Panes/splits | Mostly working | Recursive pane-axis state, Split Right/Down, active focus, live shared-buffer synchronization, resizable dividers, close pane, and tab transfer work. Custom pane items remain. |
| Commands | Partially working | In-memory registry and command palette exist. `Ctrl+Shift+P`, `Ctrl+P` quick open, pane/tab/run shortcuts are capture-phase. No selector/context propagation, enablement, or contributed commands. |
| Keybindings | Partially working | Core Atom-style shortcuts are hard-coded and listed in settings. User keymap parsing, selectors, conflicts, and platform overrides are missing. |
| Menus | Partially working | File/Edit/View/Packages dropdowns work; Selection/Find/Help are placeholders. No native menu synchronization or contributed menu items. |
| Context menus | Partially working | Fuller tab context menu exists. Editor/tree/workspace context menus and contribution points are missing. |
| Settings | Mostly working UI | Atom-style sections and localStorage-backed core/editor settings exist. Many settings are not connected to behavior; scopes, project settings, schema contributions, validation, and sync are missing. |
| Color themes | Mostly working | VS Code JSONC/include and TextMate token rules load; workbench color IDs map to Atom variables. Semantic/terminal/diff/debug/chat/high-contrast depth is missing. |
| Icon themes | Mostly working | Seti font themes load via `@font-face` and render immediately; path-based themes bulk-load assets; extension inventory is fingerprint-cached. Language IDs, light/HC variants, and product icons remain. |
| Syntax highlighting | Mostly working | Bundled and installed TextMate grammars use `vscode-textmate`/Oniguruma with a generic fallback. Injection/embedded behavior and incremental budget/cancellation are not covered by tests. |
| LSP integration | Partially working | Initialize, full sync, diagnostics, hover, definition, completion, references, formatting, save, configuration requests, and multiple servers per language are present. Rename, symbols, code actions, semantic tokens, and inlay hints remain. Some unsupported capabilities are still advertised. |
| Extension installation | Mostly working | Native VSIX selection, bounded extraction, Open VSX download, hash verification, inventory, diagnostics, and uninstall exist. No atomic versioned store, enable/disable, upgrade policy, dependency resolution, or signing/trust UI. |
| Extension activation | Partial MVP | Isolated Node host activates trusted `main` entry points (`onStartupFinished` / `onCommand`). Browser entry points still unsupported. Smoke: `node scripts/extension-host.smoke.mjs`. |
| Extension APIs/host | Partial MVP | JSON-RPC host with commands, window messages, folders/config stubs, Uri/Disposable/EventEmitter; native modules blocked; workspace trust required. Most `vscode.*` APIs still throw. |
| Git/source control | Placeholder | Status bar contains static-looking branch/ahead values; no repository discovery, diff, staging, commit, decorations, or SCM provider. |
| Terminal | Missing | No PTY backend or terminal UI. |
| Find/search | Partial | CodeMirror find (`Ctrl+F` via basic setup) exists. Project search and Atom-style find UI are missing. |
| Debugging | Missing | No DAP client, debug configuration, breakpoints, variables, console, or contributed debugger support. |
| Testing | Missing | No test explorer/protocol. Only project development tests exist. |
| Chat/AI | Missing | No provider, chat dock, context assembly, tool approvals, diff review, or VS Code chat/LM APIs. |
| Session restoration | Mostly working foundation | Last project, recursive pane layout, tab paths, active pane, sidebar width, dock open/height, cursor positions, and modified buffer contents are stored with a 4 MB cap and restored after root authorization. Window geometry, missing-file UI, and native restart evidence remain. |
| Window state | Missing | Fixed startup dimensions only; position/maximized/fullscreen/multi-window state is not persisted. |
| Notifications | UI only | One dismissible error toast and a static status icon exist; no notification model, history, actions, progress, deduplication, or DND. |
| Status bar | Partially working | Language, issue count, and project-aware Run/Stop are connected. Branch/ahead/cursor/indent/encoding/EOL/notification controls are static placeholders. |
| Package management | Mostly working UI | Installed packages/themes, marketplace search, VSIX install, server install, diagnostics, uninstall, apply theme/icon, and default restore surfaces exist. Enable/disable/update/dependencies/reload lifecycle are incomplete. |
| Performance | Partially working | Rust file/directory/extension/project-index work runs on blocking workers; project folders are lazy; grammar/icon caching and limits exist. Repeated full-document LSP sync, monolithic Settings/App components, and the ~1 MB main chunk are measurable risks. |
| Project running/output | Partially working | Root manifests detect Flutter/Dart, Rust, Go, and npm dev/start runners; explicit Run streams bounded output into a resizable dock and Stop terminates the process tree. Device/task selection, debug, input, problem matchers, and persisted configurations are missing. |
| Platform support | Partially working | Path normalization and Windows installer discovery are explicit. Only Windows was inspected; clangd installation is Windows-only and macOS/Linux packaged behavior is untested. |

## Existing architectures

### Theme architecture

Rust scans `contributes.themes`, registers opaque resource IDs, bounds and contains reads, parses JSON5/JSONC, follows relative includes with a depth/cycle guard, and merges token rules. The frontend maps selected VS Code workbench colors to Atom CSS variables and builds a CodeMirror `HighlightStyle`; the selected resource ID is stored in localStorage. Atom One Dark remains the fallback. This architecture should be extended, not replaced.

Capability reporting now marks color themes, file icon themes, language detection, and TextMate grammars as Supported; language configuration remains Partial; snippets/commands/configuration schemas and Node/web entry points remain Unsupported.

### Icon-theme architecture

Rust registers theme documents and serves contained, size-limited image assets as data URLs. The frontend resolves filename/extension/folder/root mappings, caches assets, preloads visible states, and persists the selected resource ID. It currently ignores `fontCharacter`, `fontColor`, `languageIds`, theme variants, inheritance, and product icons.

### LSP architecture

`LspManager` owns one child process per server ID, stdio JSON-RPC framing, pending request channels, open-document snapshots, and Tauri event emission. Six server definitions cover Go, Rust, JavaScript/TypeScript, Python, Svelte, and C-family. Documents use full-text `didChange`; requests exposed to the frontend are formatting, definition, hover, completion, and references. Processes are force-killed on replacement/drop rather than gracefully shut down.

The client still advertises some capabilities without full frontend request paths (rename, code actions, symbols, signature help). That over-advertising should be removed or completed because servers may alter behavior based on client capabilities.

### Extension architecture

The current system is declarative only: manifest normalization, capability reports, secure VSIX extraction, Open VSX acquisition, scanner/resource registry, color themes, icon themes, languages, and grammars. JavaScript entry points are not run. There is no extension dependency graph, enablement store, activation event resolver, isolated host, API versioning, permissions, or RPC bridge.

### VS Code API compatibility

There is currently **no executable `vscode` module/API compatibility layer**. Similar editor capabilities (commands, documents, diagnostics, terminal-shaped settings) are internal application code, not extension-facing VS Code APIs. Every API family in the requested list is therefore unsupported for executable extensions; see `vscode-api-compatibility.md`.

## Atom UI migration status

The shell captures Atom's compact menu, tabs, tree, command palette, quick open, settings layout, One Dark lineage, status strip, and package-manager tone. The original Atom's deeper contract is not yet present: multi-root workspace, generalized pane items, dock containers with item tabs, and selector-aware command dispatch.

## Modern feature migration status

Problems/diagnostics and project Output are meaningful dock-like surfaces. Project-aware Run/Stop supports Flutter/Dart, Rust, Go, and npm dev/start commands. Extensions/settings are substantial. A real terminal, debug console, SCM, testing, remote explorer, accounts/profiles, chat, inline AI, and agent tooling are still missing.

## Data-loss and correctness risks

1. External file modifications are checked on window focus via `stat_text_file` and auto-reload clean buffers; dirty buffers prompt Keep Local / Reload. Continuous filesystem watching is still absent.
2. Format-on-save applies edits without validating document version or overlapping edit ranges.
3. Session restoration is bounded and implemented but has not passed a true packaged restart test; window geometry remains absent.
4. Definition/reference targets outside the root are added to the allowed-root set as files, broadening authorization state in a way that deserves a narrower capability model.

Resolved during recent work: closing modified tabs uses Save/Discard/Cancel; atomic save; recursive panes with resize/close/drag; closed-tab reopen; dock height/open and cursor session fields; quick open file index.

## Security risks

1. Positive: executable extensions are not run in the UI or Rust process.
2. Positive: VSIX traversal, symlink, size, entry-count, compression-ratio, and case-collision defenses exist and now have focused regression tests for traversal/collision.
3. The extension store is not versioned/locked/transactional and has no corruption quarantine or last-known-good metadata.
4. Open VSX downloads rely on TLS and SHA-256 computed after download, but there is no trusted publisher/signature policy.
5. SVG icon assets are returned as image data URLs. Browser image rendering is safer than injecting markup, but SVG behavior and CSP should receive hostile-fixture testing.
6. LSP servers are trusted native processes with workspace access and a broadly inherited environment; there is no workspace trust/restricted mode.
7. Future extension-host work must bundle/pin Node, reject native modules initially, sanitize environment/CWD, bound messages/output/time, and terminate process trees.

## Recommended implementation order

1. Add external-change detection and version-checked format/save edits; the unsaved-close and atomic-save portions are complete.
2. Expand frontend tests beyond pane-ops; add fixtures for theme mapping, icon resolution, language detection, and config persistence.
3. ~~Finish the pane-axis model with resizable dividers, close/collapse, tab drag/drop, dock persistence.~~ Done for core paths; packaged restart evidence and multi-root remain.
4. Add file create/rename/delete/save-as and project tree watch refresh; lazy loading is complete.
5. Correct manifest capability reports to reflect tested adapters, and add enable/disable/versioned extension-store persistence.
6. Expand theme/icon matrices and hostile fixtures; cover semantic tokens and icon fonts only when adapters exist.
7. Narrow remaining LSP advertised capabilities, then add rename, code actions, document/workspace symbols, signature help, semantic tokens, inlay hints, and workspace edits in vertical slices. Completion and references request paths are now present.
8. Extend the runner/output slice with Flutter device selection and launch configurations, then implement terminal and real Git/SCM through Atom-style docks.
9. Freeze the document/version/edit RPC contract, workspace trust model, and bundled-Node decision.
10. Build the isolated extension-host MVP with commands, documents, configuration, messages, disposables, crash isolation, logging, and clear unsupported errors.
11. Expand APIs only against selected real extension fixtures.
12. Add debug/testing and then chat/AI with reviewable diffs and command approval.
13. Set startup, scan, tokenization, memory, and archive budgets; code-split the ~1 MB frontend chunk.
14. Add packaged Windows restart evidence, then macOS/Linux CI and smoke coverage.

## Major replacement decisions

No working subsystem was replaced during this audit cycle. Pane/dock/session work evolved the existing state model. LSP completion/references extended the existing manager rather than introducing a parallel client.
