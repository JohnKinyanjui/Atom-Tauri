# VS Code theme compatibility

Audit date: 2026-07-12

## Verified loader behavior

Rust tests verify JSONC/JSON5 parsing, relative `include`, nested color merge/override, token-rule concatenation, and include-cycle rejection. Theme files are constrained to the extension root, 5 MB each, and include depth 8. The frontend production build verifies the adapter compiles; a packaged restart/apply test was not run in this audit.

## Workbench color mapping

| Area | Status | Mapped IDs |
| --- | --- | --- |
| Editor core | Partial | `editor.background`, `editor.foreground`, cursor, selection, line highlight, gutter. |
| Line numbers | Full for current UI | Inactive and active foreground. |
| Sidebar/tree | Partial | Sidebar background/foreground; selection reuses Atom semantic variables rather than all VS Code list/tree IDs. |
| Panels/docks | Partial | `panel.background`; borders/title/section variants missing. |
| Status bar | Partial | Base background only. Foreground, debugging/no-folder states, borders, hover missing. |
| Title/menu | Partial | Active title background only; inactive/foreground/border/menu-specific IDs missing. |
| Tabs/editor groups | Partial | Active/inactive/tab-strip backgrounds. Foregrounds, borders, hover, modified, group borders missing. |
| Inputs/dropdowns | Partial | Background and input foreground; borders, placeholders, validation states missing. |
| Lists | Partial | Active selection and hover background only. Foregrounds, inactive selection, focus, filter widget missing. |
| Widgets/hover/suggest | Partial | Base backgrounds only. Borders, foregrounds, selected rows, links, code block colors missing. |
| Focus | Partial | `focusBorder` maps to the Atom accent. |
| Buttons/badges | Missing | No dedicated VS Code mapping. |
| Notifications | Missing | Current toast uses hard-coded error colors. |
| Terminal | Missing | No terminal UI or ANSI palette mapping. |
| Git decorations | Missing | No Git model or decoration mapping. |
| Diff/merge | Missing | No diff editor mapping. |
| Debug | Missing | No debug surface mapping. |
| Testing | Missing | No testing surface mapping. |
| Chat/AI | Missing | No chat surface mapping. |
| High contrast | Partial/unproven | A high-contrast JSON theme can load, but contrast borders and HC-specific behavior are not mapped/tested. |
| Light themes | Partial/unproven | Color values can apply; visual/contrast/icon-variant behavior is not tested. |

Exactly 22 VS Code color IDs are mapped directly in `src/lib/extensions/themes.ts`. When `editor.background` exists, the adapter derives several Atom chrome variables from sidebar/tab/editor colors to keep the whole workbench coherent.

## Syntax colors

| Feature | Status | Notes |
| --- | --- | --- |
| `tokenColors` scopes | Partial, working | Most-specific prefix match, foreground, italic, and bold are applied. |
| TextMate scope decorations | Partial, working | Installed/bundled grammar scopes resolve through the active rules. |
| Default token rule | Partial | Falls back to Atom One Dark categories. |
| Background per token | Parsed but ignored | `settings.background` is present in the type but not applied. |
| Underline/strikethrough font styles | Missing | Only italic and bold are mapped. |
| Semantic token colors | Missing | No LSP semantic token pipeline. |

## Persistence and fallback

The selected theme resource ID is stored in localStorage and restored after extension inventory refresh. “Restore default” removes it and reinstates Atom One Dark. This is implemented but not proven across a true packaged process restart in this audit. A missing/corrupt selected theme currently lacks a last-known-good persisted fallback transaction.

## Next tests

Add self-owned dark/light/high-contrast fixtures with exact CSS-variable and token snapshots; then exercise one popular theme from install through apply and true restart. Add mappings by Atom semantic surface rather than injecting VS Code CSS, preserving Atom's shape and spacing.
