# Atom Tauri

Atom Tauri is a modern, lightweight reimagining of the Atom editor, built with Rust, Tauri, Svelte, and CodeMirror.

It keeps the familiar, calm experience of Atom—the project tree, tabs, command palette, package settings, themes, and editor layout—while replacing the old Electron-heavy runtime with a native Rust core. The goal is not to turn Atom into a different editor. The goal is to preserve what made it pleasant, make it faster, and let it participate in the modern VS Code extension ecosystem where that compatibility makes sense.

> I miss the simple days.
>
> Atom felt approachable. You could open a folder, edit your code, install a package, and shape the editor into your own space without the tool getting in your way. Atom Tauri is motivated by the desire to bring back that simplicity—with a smaller, faster, native foundation that can keep moving forward.

## What it is

Atom Tauri is an independent editor project inspired by the original Atom experience. It is not an official GitHub Atom release and is not affiliated with GitHub.

## Early days

Atom Tauri has only just started. The editor is already usable for projects, themes, packages, and language tooling, but the UI and compatibility layer are actively evolving. Expect rough edges while the foundation becomes stronger.

### Screenshots

![Atom Tauri project workspace](screenshots/screenshot-1.png)

![Atom Tauri editor](screenshots/screenshot-2.png)

![Atom Tauri packages and settings](screenshots/screenshot-3.png)

The application is split into two main layers:

- A Rust and Tauri backend for filesystem access, projects, SQLite persistence, extension installation, language-server processes, and other native work.
- A Svelte and CodeMirror frontend for the Atom-style interface and editing experience.

## Current capabilities

- Open existing folders from disk and browse their project tree.
- Load large project trees lazily so folders such as `node_modules` do not freeze the workbench.
- Open, edit, save, and manage files in tabs.
- Split the workspace right or down into nested Atom-style panes while sharing live buffers safely.
- Resize split dividers, close panes, and drag tabs within or between panes.
- Restore the last project, pane layout, tabs, active pane, sidebar width, dock visibility/heights, cursor positions, and bounded unsaved buffers after restart.
- Recent-project history stored in SQLite.
- Atom-inspired menus, settings, command palette, status bar, and resizable panels.
- Reliable `Ctrl+Shift+P` command palette access even while the editor has focus.
- `Ctrl+P` quick open for project files, with Rust-side indexing that skips heavy directories.
- Right-click tab actions for close, close others/saved/left/right/all, reopen closed, reveal in tree, copy path, and split.
- Keyboard coverage for close (`Ctrl+W`), tab cycle (`Ctrl+Tab`), reopen closed (`Ctrl+Shift+T`), definition (`F12`), references (`Shift+F12`), and rename (`F2`).
- Real-time LSP diagnostics, error underlines, hover documentation, completion, go-to-definition, find-references, and rename.
- LSP formatting on save and save notifications for lint refreshes.
- One-click installation and detection of supported language servers.
- Secure local VSIX installation and package uninstall.
- Search and install extensions directly from the Open VSX Registry.
- VS Code-compatible language and TextMate grammar contributions.
- VS Code-compatible color themes applied across the editor and workbench.
- VS Code-compatible file icon themes in the project tree.
- Bundled language and theme extensions for a useful first-run experience.
- Project-aware Run controls for Flutter, Dart, Rust, Go, and npm projects, with streamed output and process stopping.

## Honest status

Atom Tauri is early-stage. Validated product completeness is roughly **46%** based on tested capabilities in `docs/migration-audit.md`. It is useful for real folders, editing, packages, themes, and core language tooling, but it is not yet a complete daily-driver replacement for Atom or VS Code.

## Running projects

When the project root contains a supported manifest, Atom Tauri adds a play button to the status bar. Flutter is detected from `pubspec.yaml`; Dart, Cargo, Go modules, and npm `dev`/`start` scripts are also recognized.

- Click the status-bar play button or press `Ctrl+F5` to run.
- Press `Shift+F5` or click the stop button to terminate the process tree.
- Build and runtime output appears in the resizable bottom Output dock.

## Extension compatibility

Atom Tauri reads the standard VS Code `package.json` contribution model. Declarative extension features are the current focus:

- Languages and filename detection
- TextMate grammars
- Color themes
- File icon themes
- Language configuration metadata

Extensions that depend on the full VS Code JavaScript extension-host API are only **partially** compatible. Declarative contributions (themes, icons, languages, grammars) work without running package code. Packages that declare a Node `main` can run in an **isolated extension host** after **workspace trust** is enabled (Settings → Extension Host). Only a small `vscode` API subset is available (commands, window messages, basic workspace data). Unsupported APIs throw clear errors. See `docs/extension-host.md`.

## Language support

The editor includes immediate syntax support for common languages such as Rust, Go, JavaScript, TypeScript, Python, C, C++, JSON, Markdown, HTML, CSS, Java, PHP, SQL, XML, YAML, Shell, and Svelte.

Installed VS Code-compatible packages can contribute additional file associations and TextMate grammars. Supported language servers provide diagnostics, navigation, hover information, and formatting.

## Development

### Prerequisites

- Rust and Cargo
- Node.js
- pnpm
- The platform prerequisites required by Tauri 2

### Install dependencies

```sh
pnpm install
```

### Run the desktop application

```sh
pnpm tauri dev
```

If `pnpm tauri dev` is not available through your shell, use:

```sh
pnpm exec tauri dev
```

### Build the frontend

```sh
pnpm build
```

### Build the desktop application

```sh
pnpm tauri build
```

### GPU acceleration

Atom Tauri enables WebView2 hardware acceleration on Windows:

- Chromium GPU rasterization / zero-copy flags via `additionalBrowserArgs`
- Discrete-GPU preference on NVIDIA Optimus / AMD switchable graphics
- CSS layer promotion for the editor, tree, and scroll panels

If the UI falls back to software rendering (rare driver blocklists), update GPU drivers or remove the blocklist flag carefully. Background throttling is disabled so the editor keeps compositing when focus moves within the app.

### Run frontend unit tests

```sh
pnpm test
```

### Run Rust tests

```sh
cd src-tauri
cargo test
```

## Project structure

```text
src/                         Svelte application and CodeMirror editor
src/components/              Atom-style interface components
src/lib/extensions/          Extension registry, themes, icons, and tokenization
src/styles/                  Workbench and syntax theme variables
src-tauri/src/               Rust native application core
src-tauri/src/extensions/    VSIX, marketplace, manifest, and theme handling
src-tauri/builtin-extensions Bundled declarative extensions
```

## Direction

The long-term direction is straightforward: keep the Atom user experience recognizable, move performance-sensitive and privileged work into Rust, and adopt useful parts of the VS Code ecosystem without losing Atom's personality.

Simple to open. Pleasant to use. Powerful when you need it.

## License

MIT
# Atom-Tauri
