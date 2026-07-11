# Goal: VS Code-Compatible Packages and Themes

Use Krypton Execution to execute `docs/goals/vscode-extension-compatibility/PLAN.md`.

Core rules:
- Treat PLAN.md as the source plan.
- Preserve intent, ownership, contract, cutover, evidence, and kill criteria.
- Keep Atom Tauri's UI and editor ownership; VS Code compatibility is an adapter/runtime boundary, not a VS Code workbench transplant.
- Do not add a new dominant path without deleting, redirecting, demoting, or shimming the displaced path.
- Start with declarative themes and languages; executable extensions require an isolated host.
- Capture acceptance evidence from the target perspective.
- Say "implemented but unproven" if that evidence cannot be captured.
