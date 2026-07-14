# Original Atom feature migration matrix

Audit date: 2026-07-12
Last updated: 2026-07-14

Reference behavior comes from the sibling original Atom core, especially `workspace.js`, `pane.js`, `dock.js`, `command-registry.js`, `package-manager.js`, and `theme-manager.js`. Status describes behavior, not visual resemblance.

| Atom area | Status | Atom Tauri behavior | Remaining depth |
| --- | --- | --- | --- |
| Application/workbench shell | Mostly working | Compact menu, project tree, tab strip, editor, status bar, settings overlay. | Multi-window/workspace lifecycle and focus context. |
| Workspace lifecycle | Partial | One selected project root, recursive pane axes, open documents, modified buffers, and active pane are serialized/restored. | Openers, URI handlers, generalized pane-item registry, multi-root, packaged restart evidence. |
| Pane model | Mostly working | Nested horizontal/vertical axes, split commands, focused panes, shared live buffers, resizable ratios, close/collapse, and safe last-reference close semantics. | Arbitrary item lifecycle beyond text editors. |
| Pane item model | Partial | File documents have path/content/grammar/modified. | URI contract, title/icon/tooltips, save/should-prompt/destroy, serialization, custom items. |
| Dock model | Partial UI | Problems and project Output are shared workspace-level resizable bottom panels with persisted height/open state. | Unified left/right/bottom dock state, pane containers, item tabs/toggles, and focus lifecycle. |
| Tabs | Mostly working | Activate, modified marker, close controls, close-side/others/saved/all, reopen closed, reveal in tree, copy path, drag reorder/move, and unsaved Save/Discard/Cancel confirmation. | Preview/pending tabs and pinning. |
| Tree view | Mostly working | Lazy hierarchy reads, expand/select/loading state, icons, resize, reveal-active-file. | Filesystem watching, CRUD, VCS decorations, drag/drop. |
| Text buffers | Partial | In-memory UTF-8 string and CodeMirror history with shared document references across panes. | File watching/conflict handling, encoding/EOL, checkpoints, large files. |
| File save | Partial | Existing file save, format-on-save, and flushed same-directory atomic replacement. | Save-as, new buffers, autosave, external-change/conflict UI. |
| Commands | Partial | Command registry/palette, browser-tested `Ctrl+Shift+P`, quick open, Run/Stop, and core shortcuts. | DOM-target bubbling/context, selector matching, enablement, service commands, contributed commands. |
| Keymaps | Partial | Hard-coded shortcuts listed in settings, including pane chords and tab navigation. | User keymap files, selectors, specificity, conflict resolver, platform variants. |
| Menus/context menus | Partial | File/Edit/Packages and fuller tab context menu. | Full Atom menus, dynamic state, tree/editor contexts, package contributions. |
| Config/settings hierarchy | Partial | LocalStorage core/editor values and settings UI. | Defaults/user/project/language scopes, schema registry, observation, migrations, file persistence. |
| Package management | Mostly working declarative | VSIX/Open VSX install, scan, diagnostics, uninstall, packages/themes UI. | Activation/deactivation, enablement, dependencies, services, updates, safe executable host. |
| Theme activation | Mostly working | Atom One Dark fallback plus VS Code color/syntax themes. | Atom UI/syntax package loading, transactional persistence, complete color coverage. |
| Grammar loading | Mostly working | Bundled/installed TextMate grammars via Oniguruma. | Injection/embedded/budget tests, language config depth, grammar selector UI. |
| Service consumption/provision | Missing | None. | Versioned service registry and package lifecycle binding. |
| Notifications | UI only | One dismissible error toast. | Notification manager, actions, progress, logs/history, DND. |
| Status bar services | Partial | Language, issue count, and project-aware Run/Stop are real. | Service slots, Git/cursor/encoding/EOL state, package-provided tiles. |
| Project management | Partial | Folder picker and SQLite recents. | Multiple paths, add/remove folder, reopen state, project config, CLI URI handling. |
| Session restoration | Mostly working foundation | Project, pane axes, tabs, active pane, sidebar width, dock open/height, cursor positions, and bounded unsaved buffer text restore. | Missing-file recovery UI, window geometry, packaged restart test. |
| Git integration | Placeholder | Static status labels only. | Repository model, status/diff/decorations/stage/commit/push/pull. |
| Welcome screen | Partial | Polished empty state with open-folder shortcut. | Guide/recent projects/changelog/safe mode. |
| Settings view | Mostly working UI | Core/editor/keybindings/packages/themes/install/servers/update navigation. | Behavior wiring, schema contributions, package detail pages, conflicts, profiles. |
| Find/replace | Partial | CodeMirror buffer find/replace shortcuts via editor defaults. | Atom-styled buffer UI, selection scopes, history, result navigation, project search. |
| Project search/fuzzy finder | Partial | `Ctrl+P` quick open indexes project files in Rust with heavy-directory skips. | Live refresh, ignored-path settings, symbols finder, project text search. |
| Drag and drop | Partial | Tabs reorder within a pane and move between panes. | Tree files/folders, docks. |
| URI/openers | Partial | File URIs from LSP definitions/references are converted. | General URI opener registry and package pane items. |

## Architectural cutover recommendation

The serializable pane axis model, shared Problems/Output docks, quick open index, and session extras are in place. Next workspace priorities are multi-root, generalized pane items, external file change detection, and packaged restart evidence before terminal/SCM are added as dock items.
