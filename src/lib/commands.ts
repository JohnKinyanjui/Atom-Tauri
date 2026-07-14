import type { AtomCommand } from './models';

export const commands: AtomCommand[] = [
  { id: 'application:open-folder', label: 'Application: Open Folder', category: 'Application', keybinding: 'Ctrl+Shift+O' },
  { id: 'core:save', label: 'Core: Save', category: 'Core', keybinding: 'Ctrl+S' },
  { id: 'fuzzy-finder:toggle-file-finder', label: 'Fuzzy Finder: Toggle File Finder', category: 'Fuzzy Finder', keybinding: 'Ctrl+P' },
  { id: 'pane:close', label: 'Pane: Close Active Item', category: 'Pane', keybinding: 'Ctrl+W' },
  { id: 'pane:show-next-item', label: 'Pane: Show Next Item', category: 'Pane', keybinding: 'Ctrl+Tab' },
  { id: 'pane:show-previous-item', label: 'Pane: Show Previous Item', category: 'Pane', keybinding: 'Ctrl+Shift+Tab' },
  { id: 'pane:split-right', label: 'Pane: Split Right', category: 'Pane', keybinding: 'Ctrl+K Right' },
  { id: 'pane:split-down', label: 'Pane: Split Down', category: 'Pane', keybinding: 'Ctrl+K Down' },
  { id: 'pane:close-pane', label: 'Pane: Close Pane', category: 'Pane' },
  { id: 'pane:reopen-closed-item', label: 'Pane: Reopen Closed Item', category: 'Pane', keybinding: 'Ctrl+Shift+T' },
  { id: 'symbols-view:go-to-declaration', label: 'Symbols: Go To Definition', category: 'Symbols', keybinding: 'F12' },
  { id: 'symbols-view:find-references', label: 'Symbols: Find References', category: 'Symbols', keybinding: 'Shift+F12' },
  { id: 'symbols-view:rename', label: 'Symbols: Rename', category: 'Symbols', keybinding: 'F2' },
  { id: 'tree-view:toggle', label: 'Tree View: Toggle', category: 'Tree View', keybinding: 'Ctrl+\\' },
  { id: 'tree-view:reveal-active-file', label: 'Tree View: Reveal Active File', category: 'Tree View' },
  { id: 'command-palette:toggle', label: 'Command Palette: Toggle', category: 'Command Palette', keybinding: 'Ctrl+Shift+P' },
  { id: 'window:reload', label: 'Window: Reload', category: 'Window', keybinding: 'Ctrl+Alt+R' },
  { id: 'project:run', label: 'Project: Run', category: 'Project', keybinding: 'Ctrl+F5' },
  { id: 'project:stop', label: 'Project: Stop', category: 'Project', keybinding: 'Shift+F5' },
  { id: 'settings-view:open', label: 'Settings View: Open', category: 'Settings View', keybinding: 'Ctrl+,' },
  { id: 'settings-view:show-keybindings', label: 'Settings View: Show Keybindings', category: 'Settings View' },
  { id: 'settings-view:install-packages-and-themes', label: 'Settings View: Install Packages And Themes', category: 'Settings View' },
  { id: 'settings-view:view-installed-packages', label: 'Settings View: View Installed Packages', category: 'Settings View' },
  { id: 'settings-view:view-installed-themes', label: 'Settings View: View Installed Themes', category: 'Settings View' },
  { id: 'settings-view:check-for-package-updates', label: 'Settings View: Check For Package Updates', category: 'Settings View' },
];

type CommandHandler = () => void | Promise<void>;
const handlers = new Map<string, CommandHandler>();

export function registerCommand(id: string, handler: CommandHandler): () => void {
  handlers.set(id, handler);
  return () => handlers.delete(id);
}

export async function dispatchCommand(id: string): Promise<void> {
  await handlers.get(id)?.();
}
