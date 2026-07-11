# VS Code-Compatible Packages and Themes Implementation Plan

**Intent:** Let Atom Tauri install and use VS Code-compatible themes, language packages, and eventually executable extensions while keeping Atom's workspace, menus, tabs, tree view, command palette, and visual identity.
**Current Behavior:** Atom Tauri has a hard-coded One Dark UI, a CodeMirror JavaScript grammar, and an in-memory command registry. It cannot discover or load VS Code extension manifests.
**Expected Outcome:** Atom Tauri owns its UI and editor model while a compatibility subsystem reads a tested subset of standard VS Code extension packages and exposes supported contributions through stable internal contracts.
**Target-Perspective Output:** A user can install a VSIX or extension folder, select its color theme, open a file using its declared language and TextMate grammar, and see unsupported capabilities clearly reported rather than silently failing.
**Truth Owner:** Rust owns installed-extension inventory, filesystem safety, extraction, validation, enablement state, and process lifecycle. TypeScript owns presentation and adapts normalized contributions into the Atom UI and CodeMirror.
**Contract Boundary:** Versioned DTO envelopes with `schemaVersion`, stable diagnostic codes/severity, and versioned Tauri events. Rust exposes validated resources by opaque resource ID; the frontend never reads arbitrary extension paths and extensions never mutate Svelte stores directly.
**Cutover:** Replace hard-coded theme/grammar/command arrays incrementally with registry-backed data. Keep Atom-compatible defaults registered as built-ins through the same registry.
**Displaced Path:** Hard-coded One Dark token colors, extension-to-grammar conditionals, and the static command list are deleted or demoted as their registry-backed equivalents land.
**Value Density:** Themes and declarative language support deliver broad Marketplace compatibility without first recreating the entire VS Code extension API.
**Acceptance Evidence:** From a packaged Tauri build, install a fixture VSIX, select its theme in the Atom command palette, reopen the app and retain it, then open supported fixture files and verify TextMate highlighting and language status.
**Evidence Lane:** Rust unit tests for scanning/security, TypeScript contract tests, fixture VSIX integration tests, and a packaged-app visual/interaction smoke test.
**Kill Criteria:** No second manifest parser in the frontend; no direct dependency on VS Code workbench UI; no executable extension marked compatible until required API calls pass contract tests; remove `atomTheme`, `oneDarkHighlight`, `javascript(...)`, and the closed `Grammar` union when registry paths become default.
**Architecture Slice:** VSIX/folder -> Rust scanner and normalized manifest -> contribution registry -> Atom adapters -> Svelte/CodeMirror UI. Executable code later runs in a separate Node process communicating through a versioned RPC protocol.
**Plan Review Gate:** Requires PRE review before execution.

## Architecture map

### Upstream references (read-only)

- `../../../../vscode/src/vs/platform/extensions/common/extensions.ts`: extension manifest and identifier concepts.
- `../../../../vscode/src/vs/platform/extensions/common/extensionValidator.ts`: engine and manifest validation behavior.
- `../../../../vscode/src/vs/platform/extensionManagement/node/extensionsScannerService.ts`: installed-extension scanning reference.
- `../../../../vscode/src/vs/workbench/services/themes/browser/workbenchThemeService.ts`: theme contribution loading reference.
- `../../../../vscode/src/vs/workbench/services/themes/common/colorThemeData.ts`: color/token theme resolution reference.
- `../../../../vscode/src/vs/workbench/services/textMate/common/TMGrammars.ts`: grammar contribution shape.
- `../../../../vscode/src/vs/workbench/api/common/extHost.api.impl.ts`: eventual executable API surface reference, not an initial port target.
- `../../../../vscode/extensions/theme-defaults/package.json`: declarative theme fixture/reference.
- `../../../../vscode/extensions/javascript/package.json`: languages and grammars fixture/reference.

VS Code is a reference implementation and fixture source. Its Electron workbench is not copied into Atom Tauri.

### Files to create

- `src-tauri/src/extensions/mod.rs`: orchestration and public command boundary.
- `src-tauri/src/extensions/manifest.rs`: supported `package.json` schema and normalization.
- `src-tauri/src/extensions/scanner.rs`: extension-folder discovery and deterministic inventory.
- `src-tauri/src/extensions/vsix.rs`: safe VSIX inspection/extraction with traversal and size defenses.
- `src-tauri/src/extensions/store.rs`: enablement, selected theme, and installed metadata persistence.
- `src-tauri/src/extensions/themes.rs`: JSON theme loading, include resolution, and normalized colors/token rules.
- `src-tauri/src/extensions/languages.rs`: language, grammar, snippets, and configuration contributions.
- `src/lib/extensions/contracts.ts`: frontend DTO mirror.
- `src/lib/extensions/registry.ts`: normalized contribution stores and lookup.
- `src/lib/extensions/themes.ts`: Atom CSS variable and CodeMirror theme adapter.
- `src/lib/extensions/languages.ts`: file-to-language resolution and TextMate adapter.
- `src/lib/extensions/tokenization.ts`: `vscode-textmate`, Oniguruma WASM lifecycle, line-state cache, and CodeMirror decorations.
- `src/components/ThemePicker.svelte`: Atom-styled theme selection surface.
- `tests/fixtures/extensions/`: minimal unpacked and VSIX compatibility fixtures.

Later executable-extension slice:

- `extension-host/`: a separate Node package/process.
- `src-tauri/src/extensions/host.rs`: lifecycle, stdio/RPC transport, crash and timeout handling.
- `src/lib/extensions/apiBridge.ts`: supported UI-side API endpoints.

### Files to modify

- `src-tauri/src/lib.rs`: register extension state and Tauri commands.
- `src-tauri/Cargo.toml`: narrowly scoped ZIP, hashing, and persistence dependencies.
- `src/lib/models.ts`: replace closed grammar union with language identifiers.
- `src/lib/state.ts`: selected theme/language registry state.
- `src/lib/commands.ts`: registry-backed commands and theme selection command.
- `src/components/CodeEditor.svelte`: dynamically reconfigure language/token/theme extensions.
- `src/components/StatusBar.svelte`: report active language from registry.
- `src/styles/theme.css`: fallback tokens only; runtime variables become authoritative.
- `src/App.svelte`: initialize registries and expose install/select actions.

### Files to avoid

- Do not modify the cloned `vscode/` or original `atom/` repository.
- Do not transplant `vscode/src/vs/workbench` or Electron-specific extension-host code into Tauri.
- Do not load extension JavaScript inside the Tauri webview or Rust process.
- Do not promise Microsoft Marketplace access; registry endpoint and distribution terms are a separate product/legal decision.
- Do not redistribute fixtures copied from `vscode/extensions`; use self-owned minimal fixtures and keep upstream files as read-only references.

### Read and write paths

- Read: configured built-in directory plus application-data extension directory -> Rust scanner -> normalized inventory DTO -> frontend registry -> Atom UI adapters.
- Write: VSIX bytes/path -> Rust validation -> staging directory -> atomic rename into extension store -> persisted enablement record -> inventory-change event.
- Settings: Rust persistence is authoritative for installed/enabled extensions and chosen theme; project/user editor settings can later use the same configuration registry.

## Compatibility levels

Every extension receives an explicit capability report:

1. `declarative-theme`: color themes and file icon themes (color themes first).
2. `declarative-language`: languages, TextMate grammars, language configuration, snippets.
3. `web-extension`: `browser` entry point, only after a Web Worker API host exists.
4. `node-extension`: `main` entry point, only in the isolated Node extension host.
5. `unsupported`: contribution/API requirements outside the implemented contract, with reasons.

Compatibility is capability-based, not a single misleading compatible/incompatible boolean.

## PRE review amendments (authoritative)

These constraints refine the tasks below and must be satisfied before execution. Where older task wording conflicts, this section wins.

### Capability reporting

Compatibility is a set of independent capability results, each carrying `supported`, `partial`, or `unsupported` plus stable reason codes. The first milestone supports only `color-theme`, `language-detection`, and `textmate-grammar`. File/product icon themes and snippets are unsupported. Language configuration is partial only for adapters that are actually implemented; comments, brackets, auto-closing pairs, surrounding pairs, and word patterns are evaluated separately from indentation and folding. Parsing commands/configuration never marks them executable.

### Identity, persistence, and resources

- Identity keys normalize to lowercase `publisher.name`; display case is retained. Inventory records semantic version, target platform, prerelease status, content hash, source, and enabled version. Embedded Atom built-ins are lowest precedence; downgrade/overwrite requires an explicit operation.
- Rust owns a versioned store beneath Tauri application data using locking, same-volume staging, temporary-write + flush + replace, last-known-good backup, corruption quarantine, and Windows-safe rollback. Disabling/removing the active theme atomically persists Atom One Dark.
- Install accepts only a VSIX chosen through the native dialog; workspace `AllowedRoots` confer no install authority. Rust returns normalized data or validated, size-limited resource content addressed by opaque IDs.
- Built-ins are embedded Atom resources registered through the same normalized registry, not scanned from the cloned repositories.

### Package trust and extraction

Installation never executes package code. Reject absolute, drive, UNC, NUL, overlong, traversal, duplicate, and case-colliding archive paths; symlinks/reparse points; unexpected layouts; excessive entry counts, per-entry/total compressed or uncompressed sizes, and compression ratios. Require `extension/package.json`, resource containment, hashes, interruption cleanup, and explicit overwrite/downgrade handling. Theme includes have containment, cycle/depth/count/size limits. Use JSONC-aware parsing where VS Code accepts it. Support valid `package.nls*.json` or report a localization fallback diagnostic.

Package trust (safe bounded parsing) is distinct from workspace code-execution trust. No `main` or `browser` entry point runs in this milestone.

### Tokenization architecture decision

CodeMirror cannot consume VS Code TextMate grammars directly. Before language integration, add a blocking task that:

1. Uses frontend `vscode-textmate` plus bundled `vscode-oniguruma` WASM under Tauri CSP.
2. Initializes WASM once and fetches grammar content only through Rust opaque resource IDs.
3. Resolves scope dependencies, injections, and embedded languages through the normalized registry.
4. Retains TextMate rule-stack state per line and converts scoped token ranges into CodeMirror decorations.
5. Tokenizes incrementally with viewport priority, cancellable background work, and line/file/time/memory budgets.
6. Falls back to readable plain text with a diagnostic after missing grammar, invalid grammar, WASM, or budget failure.

Verification must assert exact scoped spans, embedded/injection behavior, edit invalidation, cancellation, large-line fallback, and initialization failure. Task 4 cannot begin until this proof passes.

### Executable host document contract

Before an executable host is implemented, freeze the document RPC model: the frontend owns URI, monotonic version, dirty/save state, active-editor state, full snapshots, and incremental change events. Extension edits carry an expected version and are atomically rejected if stale. The host uses bounded authenticated framing, a pinned bundled Node runtime, sanitized environment/CWD, output/message/time limits, native-module rejection, process-tree termination, and default-denied filesystem/network/child-process access until mediated APIs exist.

### Exact cutovers and fallback

- Theme cutover removes/demotes `atomTheme`, `oneDarkHighlight`, and authoritative hard-coded editor theme values only after Atom One Dark is registered through the new registry.
- Language cutover removes `javascript(...)`, extension conditionals, and the closed `Grammar` union only after registry detection/tokenization is default.
- Static commands remain until contributed command execution semantics exist.
- A broken extension must never prevent startup or opening a document; retain last-known-good theme and plain-text editor fallbacks.

### Evidence gate

Use self-owned fixtures. Negative evidence covers malformed JSONC, include cycles, missing grammars, oversized/high-ratio archives, traversal, collisions, duplicate identity, disabled active theme, corrupt store, and host crash when that phase begins. Add a frontend test runner before claiming frontend tests. A packaged Windows build must record build command/artifact, fixture hashes, application-data location, steps, logs, screenshots, and a true process restart. Set budgets for startup scan, theme apply, tokenization, memory, and archive processing before production readiness.

The first milestone is deliberately limited to local VSIX installation, color themes, language detection, and TextMate syntax highlighting. Anything broader is reported as unsupported or implemented but unproven.

## Execution tasks

### Task 1: Freeze the compatibility contract

**Scope:** Create Rust manifest DTOs and matching TypeScript interfaces for identity, engines, entry points, activation events, themes, languages, grammars, commands, configuration, and capability diagnostics.
**Allowed files:** New contract/manifest files and focused tests only.
**Expected output:** One versioned normalized schema; unknown manifest fields are tolerated and preserved only where needed for diagnostics.
**Verification:** `cargo test extensions::manifest`; frontend type-check.
**Acceptance evidence:** Parse fixture theme, language, and executable manifests into stable snapshots with capability reports.
**Parallel:** No; all later tasks depend on it.

### Task 2: Build secure discovery and installation

**Scope:** Scan unpacked extension folders and install VSIX archives using staging, canonical paths, duplicate resolution, archive size/count limits, and ZIP traversal rejection.
**Allowed files:** Rust extension scanner/VSIX/store modules, Cargo dependencies, fixtures.
**Expected output:** Deterministic inventory and safe install/uninstall/enable/disable commands.
**Verification:** Rust unit and integration tests including malicious archive fixtures.
**Acceptance evidence:** Install a fixture VSIX, restart, rediscover it, disable it, and reject `../` archive entries.
**Parallel:** Can overlap Task 3 only after Task 1.

### Task 3: Load VS Code color themes into Atom UI

**Scope:** Resolve theme JSON and `include`, normalize workbench colors and TextMate token rules, map known VS Code color IDs into semantic Atom CSS variables, and preserve Atom layout/shape/typography.
**Allowed files:** Theme Rust module, frontend theme adapter, theme CSS, picker, registry initialization.
**Expected output:** Themes change colors and syntax only; they do not replace Atom components or inject arbitrary CSS.
**Verification:** Theme parser tests, mapping snapshots, frontend build, visual smoke fixture.
**Acceptance evidence:** Switch between Atom One Dark and a VS Code fixture theme without losing Atom's menu/tab/tree/status-bar UX; selection survives restart.
**Parallel:** After Task 1; may overlap Task 2.

### Task 4: Add declarative language and TextMate support

**Scope:** Register filename/extension/first-line language matching, load TextMate grammars and language configuration, and connect token scopes to selected theme rules.
**Allowed files:** Language Rust module, frontend language adapter, editor/status state, CodeMirror integration, fixtures.
**Expected output:** Language packages contribute syntax highlighting without executing extension JavaScript.
**Verification:** Resolver unit tests and fixture integration tests for JavaScript, Rust, JSON, and Markdown.
**Acceptance evidence:** Opening fixture files selects the contributed language and produces expected scoped token classes/colors.
**Parallel:** After Tasks 1 and 3 contract portions.

### Task 5: Add an Atom-style package manager surface

**Scope:** Installed/enabled/disabled lists, local VSIX installation, capability badges, diagnostics, uninstall, and reload prompts, presented using Atom UX.
**Allowed files:** New package settings components, command registrations, extension registry APIs.
**Expected output:** Users understand exactly which parts of each extension work.
**Verification:** Frontend component tests and packaged-app interaction smoke test.
**Acceptance evidence:** Install, disable, enable, inspect diagnostics, and uninstall the fixture without leaving the Atom interface.
**Parallel:** After Task 2.

### Task 6: Design and implement the executable extension host MVP

**Scope:** Separate Node process, JSON-RPC framing, activation, cancellation/timeouts, log routing, crash isolation, workspace trust, and a deliberately small VS Code API subset: commands, workspace text documents/configuration, window messages, and disposables.
**Allowed files:** New `extension-host/`, Rust host lifecycle, API bridge, contract tests.
**Expected output:** One curated fixture extension activates and registers a command without code execution in the webview.
**Verification:** Host protocol tests, crash/restart test, activation integration test, packaged-app smoke test.
**Acceptance evidence:** A fixture command extension activates, appears in Atom's command palette, edits or reads the active document through the bridge, and is terminated cleanly.
**Parallel:** No; begin only after declarative compatibility is stable.

### Task 7: Expand APIs by measured demand

**Scope:** Add API families only against selected real-world extension fixtures and published compatibility targets. Candidate order: diagnostics, completion/hover/definition, file system/watchers, status bar, tasks/terminal, webviews, debug.
**Allowed files:** Extension host and adapters for one API family at a time.
**Expected output:** A published compatibility matrix backed by executable tests.
**Verification:** Contract tests derived from each targeted extension plus regression suite.
**Acceptance evidence:** Each newly marked-compatible extension completes its primary user workflow.
**Parallel:** API families may overlap only when their protocol/state ownership does not overlap.

## Product and security decisions required before Task 6

- Bundle a Node runtime or require a system Node installation. Bundling is the predictable product choice.
- Define workspace trust and restricted mode before third-party JavaScript runs.
- Decide extension acquisition source. Local VSIX support is safe to implement first; Marketplace/Open VSX integration is separate.
- Define API/version branding. Report an Atom compatibility version and VS Code API compatibility range honestly.
- Define native module policy. Initial policy should reject or quarantine extensions requiring native Node modules.

## Final acceptance gate

The milestone is complete only when a packaged Atom Tauri build demonstrates local VSIX installation, persistent theme selection, contributed language highlighting, clear capability diagnostics, restart persistence, and no regression to Atom's established workspace UI. If only unit/build evidence exists, report the milestone as **implemented but unproven**.
