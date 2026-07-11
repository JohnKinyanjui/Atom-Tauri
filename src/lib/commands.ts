import type { AtomCommand } from './models';

export const commands: AtomCommand[] = [
  { id: 'application:open-folder', label: 'Application: Open Folder', category: 'Application', keybinding: 'Ctrl+Shift+O' },
  { id: 'core:save', label: 'Core: Save', category: 'Core', keybinding: 'Ctrl+S' },
  { id: 'pane:close', label: 'Pane: Close Active Item', category: 'Pane', keybinding: 'Ctrl+W' },
  { id: 'tree-view:toggle', label: 'Tree View: Toggle', category: 'Tree View', keybinding: 'Ctrl+\\' },
  { id: 'command-palette:toggle', label: 'Command Palette: Toggle', category: 'Command Palette', keybinding: 'Ctrl+Shift+P' },
  { id: 'window:reload', label: 'Window: Reload', category: 'Window', keybinding: 'Ctrl+Alt+R' },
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
