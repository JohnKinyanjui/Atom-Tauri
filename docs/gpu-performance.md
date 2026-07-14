# GPU / rendering performance

Last updated: 2026-07-14

## What we enable

| Layer | Mechanism |
| --- | --- |
| WebView2 (Windows) | `additionalBrowserArgs` keeps default wry UI disables **and** turns on GPU rasterization, zero-copy, and blocklist ignore |
| Hybrid laptops | Exported `NvOptimusEnablement` / `AmdPowerXpressRequestHighPerformance` prefer the discrete GPU |
| WebView env | `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` set at process start if unset |
| Focus | Background throttling policy `disabled` so the editor is not suspended while using dialogs |
| Frontend | `translateZ(0)` + `contain` on tree, CodeMirror scroller, panels for compositor layers |

## Config location

- `src-tauri/tauri.conf.json` → `app.windows[0].additionalBrowserArgs`
- `src-tauri/tauri.conf.json` → `app.windows[0].backgroundThrottling: "disabled"`
- `src-tauri/src/main.rs` → dual-GPU exports + env default
- `src/styles/global.css` + `CodeEditor.svelte` → layer promotion

## Verify on Windows

1. Launch Atom Tauri.
2. Open `edge://gpu` is not available inside WebView2; instead open DevTools (if enabled) and check `chrome://gpu` is not exposed either.
3. Practical check: scroll a large file and the project tree — scrolling should stay smooth without main-thread jank from full-frame repaints.
4. Task Manager → Atom process → GPU engine column should show activity while scrolling/editing.

## Icon theme loading (Material and similar)

Path-based packs ship ~1000+ SVGs. Atom now:

1. Awaits only **priority** icons (folder/file defaults + common extensions).
2. Streams the rest in idle **chunks of ~80** with a store revision after each chunk.
3. Preloads icons for a directory’s children **as soon as the folder expands** (not on a second click).
4. Resolves Material-style `./../icons/name.svg` paths against the theme JSON directory and the package `icons/` folder.
5. Uses case-insensitive path containment on Windows (`\\?\` safe).

## Caveats

- GPU does **not** speed up Rust filesystem scans, LSP servers, or extension host JS — those remain CPU/IO bound.
- `--ignore-gpu-blocklist` can crash on broken drivers; if WebView fails to start, remove that flag from `tauri.conf.json` and `main.rs`.
- Overusing `will-change` can waste VRAM; we use modest `transform`/`contain` only on heavy surfaces.
