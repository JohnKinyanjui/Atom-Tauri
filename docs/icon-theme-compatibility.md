# Icon theme compatibility

Last updated: 2026-07-14

## Supported contribution shape

| Feature | Status | Notes |
| --- | --- | --- |
| `contributes.iconThemes` | Working | Scanned from builtin and installed extensions. |
| JSONC theme document | Working | Loaded through the extension theme loader. |
| Font icon themes (Seti) | Working | `fonts[]` + `fontCharacter`/`fontColor` inject `@font-face` and render glyphs in the project tree. |
| Path/SVG/PNG icons | Working | `iconPath` assets load as data URLs; bulk `read_extension_assets` warms all definitions on apply. |
| `file` / `fileExtensions` / `fileNames` | Working | Used for file rows. |
| `folder` / `folderExpanded` / folder names | Working when present | Seti does not define folder glyphs; CSS folder placeholders remain. |
| `languageIds` | Missing | Not mapped yet. |
| Light / high-contrast variants | Missing | Dark associations only. |
| Product icon themes | Missing | Not implemented. |
| Font inheritance / multi-font faces | Partial | Multiple theme fonts load; default face is used when `fontId` is omitted. |

## Performance notes

- Icon theme apply loads fonts first so glyphs are available immediately.
- Path-based themes batch-load icon assets in one Rust spawn_blocking call.
- Extension inventory is cached by directory fingerprint so repeated Packages opens do not rescan all builtins.
- Project tree no longer requires a click to refresh icons once the theme store updates.
